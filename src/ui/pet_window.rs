//! Borderless transparent NSPanel desktop pet window with drag-to-move, scale, click-through, and recenter.
use super::*;
use crate::render::{self, SCENE_H, SCENE_W};
use objc2::DefinedClass;
use std::cell::Cell;

#[derive(Default)]
pub struct CanvasIvars {
    dragging: Cell<bool>,
    drag_offset_x: Cell<f64>,
    drag_offset_y: Cell<f64>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = CanvasIvars]
    pub struct PetCanvasView;

    impl PetCanvasView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: &NSEvent) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            unsafe {
                let bounds = self.bounds();
                with_state(|state| {
                    render::draw_scene(bounds, &state.anim, &state.settings, &state.catalog);
                });
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if event.modifierFlags().contains(NSEventModifierFlags::Control) {
                self.show_context_menu(event);
                return;
            }
            let loc = event.locationInWindow();
            self.ivars().dragging.set(true);
            self.ivars().drag_offset_x.set(loc.x);
            self.ivars().drag_offset_y.set(loc.y);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.show_context_menu(event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            if !self.ivars().dragging.get() {
                return;
            }
            let Some(win) = self.window() else {
                return;
            };
            let mouse = NSEvent::mouseLocation();
            let new_origin = NSPoint::new(
                mouse.x - self.ivars().drag_offset_x.get(),
                mouse.y - self.ivars().drag_offset_y.get(),
            );
            win.setFrameOrigin(new_origin);
            with_state(|state| {
                state.anim.set_dragging(true);
            });
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            if !self.ivars().dragging.replace(false) {
                return;
            }
            let Some(win) = self.window() else {
                return;
            };
            let origin = win.frame().origin;
            with_state(|state| {
                state.anim.set_dragging(false);
                state.settings.position = Some(crate::model::WindowPosition {
                    x: origin.x,
                    y: origin.y,
                });
                state.save_settings();
                state.pet.request_redraw();
            });
        }
    }
);

impl PetCanvasView {
    pub unsafe fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let obj = Self::alloc(mtm).set_ivars(CanvasIvars::default());
        msg_send![super(obj), initWithFrame: frame]
    }

    fn show_context_menu(&self, event: &NSEvent) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let mut built: Option<Retained<NSMenu>> = None;
        with_state(|state| unsafe {
            built = Some(menu::build_app_menu(
                mtm,
                &state.delegate,
                &state.settings,
                &state.catalog,
                state.listener.is_some(),
                state.update_status.available_release(),
            ));
        });
        if let Some(ctx_menu) = built {
            NSMenu::popUpContextMenu_withEvent_forView(&ctx_menu, event, self);
        }
    }
}

pub struct PetWindow {
    pub panel: Retained<NSPanel>,
    pub canvas: Retained<PetCanvasView>,
}

impl PetWindow {
    pub unsafe fn new(mtm: MainThreadMarker, settings: &Settings) -> Self {
        let w = SCENE_W * settings.scale;
        let h = SCENE_H * settings.scale;
        let origin = settings
            .position
            .map(|p| NSPoint::new(p.x, p.y))
            .unwrap_or_else(|| default_origin(mtm, w, h));
        let frame = NSRect::new(origin, NSSize::new(w, h));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setFloatingPanel(true);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        panel.setMovableByWindowBackground(false);

        let canvas = PetCanvasView::new(mtm, NSRect::new(NSPoint::ZERO, NSSize::new(w, h)));
        canvas.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        panel.setContentView(Some(&canvas));

        let pet = Self { panel, canvas };
        pet.apply_window_flags(settings, false);
        pet
    }

    pub unsafe fn apply_window_flags(&self, settings: &Settings, hidden_by_fullscreen: bool) {
        let level = if settings.always_on_top {
            NSFloatingWindowLevel
        } else {
            NSNormalWindowLevel
        };
        self.panel.setLevel(level);
        self.panel.setIgnoresMouseEvents(settings.click_through);
        if settings.show_pet && !hidden_by_fullscreen {
            self.panel.orderFrontRegardless();
        } else {
            self.panel.orderOut(None);
        }
    }

    pub unsafe fn apply_scale(&self, scale: f64) {
        let old = self.panel.frame();
        let new_w = SCENE_W * scale;
        let new_h = SCENE_H * scale;
        // Keep bottom-center anchored while resizing so the keyboard stays planted.
        let cx = old.origin.x + old.size.width * 0.5;
        let new_frame = NSRect::new(
            NSPoint::new(cx - new_w * 0.5, old.origin.y),
            NSSize::new(new_w, new_h),
        );
        self.panel.setFrame_display(new_frame, true);
    }

    pub unsafe fn recenter(&self, mtm: MainThreadMarker, settings: &mut Settings) {
        let size = self.panel.frame().size;
        let origin = default_origin(mtm, size.width, size.height);
        self.panel.setFrameOrigin(origin);
        settings.position = Some(crate::model::WindowPosition {
            x: origin.x,
            y: origin.y,
        });
        settings.show_pet = true;
        self.panel.orderFrontRegardless();
    }

    pub fn request_redraw(&self) {
        self.canvas.setNeedsDisplay(true);
    }
}

fn default_origin(mtm: MainThreadMarker, w: f64, h: f64) -> NSPoint {
    if let Some(screen) = NSScreen::mainScreen(mtm) {
        let vis = screen.visibleFrame();
        NSPoint::new(
            vis.origin.x + vis.size.width - w - 36.0,
            vis.origin.y + 32.0,
        )
    } else {
        NSPoint::new(200.0, 200.0 + h * 0.0)
    }
}
