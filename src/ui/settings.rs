//! Native macOS 4-tab Settings window inspired by T3 Code & Apple frosted-glass aesthetics:
//! 1. Companion & Look (live preview, curated realistic cats, 1-line import, size/handover)
//! 2. Input & Sound (sync status, keyboard style/adaptive theme, bubbles, mechanical audio)
//! 3. Window & Privacy (floating/fullscreen/click-through, privacy mode, macOS permissions)
//! 4. Preferences & About (launch at login, language, diagnostics, open-source info)

use super::*;
use crate::model::{MAX_SCALE, MIN_SCALE};

pub const TAB_COUNT: usize = 4;
pub const CTRL_TAB_BASE: isize = 3000;

pub const CTRL_BREED: isize = 3101;
pub const CTRL_HANDOVER: isize = 3102;
pub const CTRL_DUEL_VOICE: isize = 3103;
pub const CTRL_DUEL_TONE: isize = 3116;
pub const CTRL_DUEL_PREVIEW: isize = 3117;
pub const CTRL_SCALE: isize = 3104;
pub const CTRL_MIRROR: isize = 3105;
pub const CTRL_AUTO_ROTATE: isize = 3106;
pub const CTRL_REDUCED_MOTION: isize = 3107;
pub const CTRL_LANGUAGE: isize = 3108;
pub const CTRL_SHOW_PET: isize = 3109;
pub const CTRL_HIDE_FULLSCREEN: isize = 3110;
pub const CTRL_ADD_TARGET_APP: isize = 3111;
pub const CTRL_CLEAR_TARGET_APPS: isize = 3112;
pub const CTRL_ALWAYS_ON_TOP: isize = 3113;
pub const CTRL_CLICK_THROUGH: isize = 3114;
pub const CTRL_RECENTER: isize = 3115;

pub const CTRL_PAUSED: isize = 3201;
pub const CTRL_KEY_BUBBLES: isize = 3202;
pub const CTRL_KEY_LABELS: isize = 3203;
pub const CTRL_SHOW_DESK: isize = 3220;
pub const CTRL_KB_SOUND: isize = 3204;
pub const CTRL_KB_TONE: isize = 3205;
pub const CTRL_KB_PREVIEW: isize = 3206;
pub const CTRL_KB_VOLUME: isize = 3207;
pub const CTRL_MOUSE_SOUND: isize = 3208;
pub const CTRL_MOUSE_TONE: isize = 3209;
pub const CTRL_MOUSE_PREVIEW: isize = 3210;
pub const CTRL_MOUSE_VOLUME: isize = 3211;
pub const CTRL_KB_STYLE: isize = 3212;
pub const CTRL_KB_THEME: isize = 3213;

pub const CTRL_IMPORT_FILE: isize = 3301;
pub const CTRL_OPEN_CUSTOM_DIR: isize = 3302;
pub const CTRL_IMPORT_URL: isize = 3304;
pub const CTRL_OPEN_CODEX_SITE: isize = 3306;
pub const CTRL_PRESET_BASE: isize = 3350;

pub const CTRL_PRIVACY_MODE: isize = 3401;
pub const CTRL_LAUNCH_LOGIN: isize = 3402;
pub const CTRL_REQ_INPUT_MON: isize = 3403;
pub const CTRL_REPAIR_INPUT_MON: isize = 3404;
pub const CTRL_REQ_ACCESSIBILITY: isize = 3405;

pub const CTRL_COPY_DIAG: isize = 3501;
pub const CTRL_OPEN_REPO: isize = 3502;
pub const CTRL_AUTO_UPDATE: isize = 3503;
pub const CTRL_CHECK_UPDATE: isize = 3504;
pub const CTRL_INSTALL_UPDATE: isize = 3505;
pub const CTRL_QUIT_APP: isize = 3599;

const WIN_W: f64 = 840.0;
const WIN_H: f64 = 640.0;
const SIDEBAR_W: f64 = 212.0;
const CONTENT_W: f64 = WIN_W - SIDEBAR_W;

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct FlippedView;

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    unsafe fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let obj = Self::alloc(mtm);
        msg_send![obj, initWithFrame: frame]
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct CardView;

    impl CardView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let bounds = self.bounds();
            let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(
                    NSPoint::new(0.5, 0.5),
                    NSSize::new(bounds.size.width - 1.0, bounds.size.height - 1.0),
                ),
                12.0,
                12.0,
            );
            NSColor::controlBackgroundColor()
                .colorWithAlphaComponent(0.94)
                .setFill();
            path.fill();
            NSColor::separatorColor()
                .colorWithAlphaComponent(0.30)
                .setStroke();
            path.setLineWidth(0.75);
            path.stroke();
        }
    }
);

impl CardView {
    unsafe fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let obj = Self::alloc(mtm);
        msg_send![obj, initWithFrame: frame]
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    struct SidebarView;

    impl SidebarView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let bounds = self.bounds();
            let line = NSBezierPath::bezierPath();
            line.moveToPoint(NSPoint::new(bounds.size.width - 0.5, 0.0));
            line.lineToPoint(NSPoint::new(bounds.size.width - 0.5, bounds.size.height));
            NSColor::separatorColor()
                .colorWithAlphaComponent(0.28)
                .setStroke();
            line.setLineWidth(0.75);
            line.stroke();
        }
    }
);

impl SidebarView {
    unsafe fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let obj = Self::alloc(mtm);
        msg_send![obj, initWithFrame: frame]
    }
}

define_class!(
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    pub struct SettingsPanelWindow;

    impl SettingsPanelWindow {
        /// Ensure standard macOS Cmd+V/C/X/A/Z/W editing shortcuts always work cleanly inside
        /// Settings NSTextFields even when launched as an LSUIElement menu-bar app.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            let flags = event.modifierFlags()
                & (NSEventModifierFlags::Command
                    | NSEventModifierFlags::Control
                    | NSEventModifierFlags::Option
                    | NSEventModifierFlags::Shift);
            let key = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string().to_ascii_lowercase())
                .unwrap_or_default();

            let mut handled = false;
            if let Some(mtm) = MainThreadMarker::new() {
                let app = NSApplication::sharedApplication(mtm);
                handled = unsafe {
                    match (flags, key.as_str()) {
                        (f, "v") if f == NSEventModifierFlags::Command => {
                            app.sendAction_to_from(sel!(paste:), None, None)
                        }
                        (f, "c") if f == NSEventModifierFlags::Command => {
                            app.sendAction_to_from(sel!(copy:), None, None)
                        }
                        (f, "x") if f == NSEventModifierFlags::Command => {
                            app.sendAction_to_from(sel!(cut:), None, None)
                        }
                        (f, "a") if f == NSEventModifierFlags::Command => {
                            app.sendAction_to_from(sel!(selectAll:), None, None)
                        }
                        (f, "z") if f == NSEventModifierFlags::Command => {
                            app.sendAction_to_from(sel!(undo:), None, None)
                        }
                        (f, "z")
                            if f == (NSEventModifierFlags::Command
                                | NSEventModifierFlags::Shift) =>
                        {
                            app.sendAction_to_from(sel!(redo:), None, None)
                        }
                        (f, "w") if f == NSEventModifierFlags::Command => {
                            self.performClose(None);
                            true
                        }
                        _ => false,
                    }
                };
            }
            if handled {
                true
            } else {
                unsafe { msg_send![super(self), performKeyEquivalent: event] }
            }
        }
    }
);

impl SettingsPanelWindow {
    unsafe fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        style: NSWindowStyleMask,
    ) -> Retained<Self> {
        let obj = Self::alloc(mtm);
        msg_send![
            obj,
            initWithContentRect: frame,
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ]
    }
}

pub struct SettingsWindow {
    pub window: Retained<SettingsPanelWindow>,
    pub active_tab: usize,
    nav_pills: Vec<Retained<FlippedView>>,
    scroll: Retained<NSScrollView>,
    panes: [Retained<FlippedView>; TAB_COUNT],
    // Live-updated controls
    pub sidebar_badge: Retained<NSImageView>,
    pub companion_preview: Retained<NSImageView>,
    pub companion_name_label: Retained<NSTextField>,
    pub companion_meta_label: Retained<NSTextField>,
    pub breed_popup: Retained<NSPopUpButton>,
    pub scale_label: Retained<NSTextField>,
    pub kb_vol_label: Retained<NSTextField>,
    pub mouse_vol_label: Retained<NSTextField>,
    pub targets_label: Retained<NSTextField>,
    pub status_label: Retained<NSTextField>,
    pub input_perm_desc: Retained<NSTextField>,
    pub ax_perm_desc: Retained<NSTextField>,
    pub url_field: Retained<NSTextField>,
    pub custom_status_label: Retained<NSTextField>,
    pub paused_switch: Retained<NSSwitch>,
    pub show_desk_switch: Retained<NSSwitch>,
    pub privacy_switch: Retained<NSSwitch>,
    pub show_pet_switch: Retained<NSSwitch>,
    pub click_through_switch: Retained<NSSwitch>,
    pub update_status_label: Retained<NSTextField>,
    pub install_update_btn: Retained<NSButton>,
}

impl SettingsWindow {
    pub unsafe fn new(
        mtm: MainThreadMarker,
        delegate: &AppDelegate,
        settings: &Settings,
        catalog: &Catalog,
        listener_connected: bool,
    ) -> Self {
        let en = settings.use_english();
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::FullSizeContentView;
        let frame = NSRect::new(NSPoint::new(200.0, 180.0), NSSize::new(WIN_W, WIN_H));
        let window = SettingsPanelWindow::new(mtm, frame, style);
        window.setTitle(&NSString::from_str(if en {
            "OpenClack Settings"
        } else {
            "OpenClack 设置"
        }));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setMovableByWindowBackground(true);
        window.setReleasedWhenClosed(false);
        window.setDelegate(Some(ProtocolObject::from_ref(delegate)));
        window.center();

        let root = FlippedView::new(mtm, NSRect::new(NSPoint::ZERO, NSSize::new(WIN_W, WIN_H)));
        window.setContentView(Some(&root));

        // Left Apple Native Frosted Glass Sidebar (NSVisualEffectView)
        let glass = NSVisualEffectView::initWithFrame(
            NSVisualEffectView::alloc(mtm),
            NSRect::new(NSPoint::ZERO, NSSize::new(SIDEBAR_W, WIN_H)),
        );
        glass.setMaterial(NSVisualEffectMaterial::Sidebar);
        glass.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        glass.setState(NSVisualEffectState::FollowsWindowActiveState);
        root.addSubview(&glass);

        let sidebar = SidebarView::new(
            mtm,
            NSRect::new(NSPoint::ZERO, NSSize::new(SIDEBAR_W, WIN_H)),
        );
        root.addSubview(&sidebar);

        // Fixed brand icon below macOS traffic lights (crisp Retina OpenClack squircle)
        let sidebar_badge = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            NSRect::new(NSPoint::new(16.0, 42.0), NSSize::new(34.0, 34.0)),
        );
        sidebar_badge.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        let active_cat = catalog.cat_by_id(&settings.breed);
        sidebar_badge.setImage(Some(&crate::render::build_tray_icon(active_cat, catalog)));
        sidebar.addSubview(&sidebar_badge);

        add_label(
            mtm,
            &sidebar,
            "OpenClack",
            NSRect::new(NSPoint::new(56.0, 42.0), NSSize::new(138.0, 19.0)),
            14.5,
            true,
            false,
        );
        add_label(
            mtm,
            &sidebar,
            if en {
                "Desktop Companion"
            } else {
                "原生键鼠同步桌宠"
            },
            NSRect::new(NSPoint::new(56.0, 61.0), NSSize::new(142.0, 15.0)),
            11.0,
            false,
            true,
        );

        let tab_specs = if en {
            [
                ("  Companion", "sparkles"),
                ("  Input & Sound", "keyboard"),
                ("  Window & Privacy", "macwindow"),
                ("  Preferences", "gearshape"),
            ]
        } else {
            [
                ("  伙伴与外观", "sparkles"),
                ("  键鼠与音效", "keyboard"),
                ("  窗口与隐私", "macwindow"),
                ("  偏好与关于", "gearshape"),
            ]
        };
        let mut nav_pills = Vec::new();
        for (idx, (title, symbol)) in tab_specs.iter().enumerate() {
            let pill = FlippedView::new(
                mtm,
                NSRect::new(
                    NSPoint::new(14.0, 98.0 + idx as f64 * 38.0),
                    NSSize::new(SIDEBAR_W - 28.0, 34.0),
                ),
            );
            pill.setWantsLayer(true);
            sidebar.addSubview(&pill);

            let btn = NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(delegate),
                Some(sel!(controlAction:)),
                mtm,
            );
            btn.setFrame(NSRect::new(
                NSPoint::new(10.0, 1.0),
                NSSize::new(SIDEBAR_W - 44.0, 32.0),
            ));
            btn.setBordered(false);
            btn.setFocusRingType(NSFocusRingType::None);
            btn.setAlignment(NSTextAlignment::Left);
            btn.setImagePosition(NSCellImagePosition::ImageLeading);
            if let Some(icon) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                None,
            ) {
                btn.setImage(Some(&icon));
            }
            btn.setFont(Some(&NSFont::systemFontOfSize_weight(13.0, 0.14)));
            btn.setTag(CTRL_TAB_BASE + idx as isize);
            pill.addSubview(&btn);
            nav_pills.push(pill);
        }

        // Sidebar footer
        let sep = NSBox::initWithFrame(
            NSBox::alloc(mtm),
            NSRect::new(
                NSPoint::new(14.0, WIN_H - 68.0),
                NSSize::new(SIDEBAR_W - 28.0, 1.0),
            ),
        );
        sep.setBoxType(NSBoxType::Separator);
        sidebar.addSubview(&sep);

        add_label(
            mtm,
            &sidebar,
            "OpenClack",
            NSRect::new(NSPoint::new(18.0, WIN_H - 54.0), NSSize::new(115.0, 18.0)),
            12.5,
            true,
            false,
        );
        add_label(
            mtm,
            &sidebar,
            &format!("v{}", env!("CARGO_PKG_VERSION")),
            NSRect::new(NSPoint::new(18.0, WIN_H - 34.0), NSSize::new(115.0, 16.0)),
            11.0,
            false,
            true,
        );
        let quit_btn = make_button(
            mtm,
            delegate,
            "⏻",
            NSRect::new(
                NSPoint::new(SIDEBAR_W - 44.0, WIN_H - 50.0),
                NSSize::new(30.0, 26.0),
            ),
            CTRL_QUIT_APP,
        );
        quit_btn.setToolTip(Some(&NSString::from_str(if en {
            "Quit OpenClack"
        } else {
            "退出 OpenClack"
        })));
        sidebar.addSubview(&quit_btn);

        // Right scrollable content canvas
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(mtm),
            NSRect::new(NSPoint::new(SIDEBAR_W, 0.0), NSSize::new(CONTENT_W, WIN_H)),
        );
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(true);
        scroll.setBackgroundColor(&NSColor::windowBackgroundColor());
        root.addSubview(&scroll);

        // Build all 4 clean, cohesive panes
        let comp = build_companion_pane(mtm, delegate, settings, catalog, en);
        let inp = build_input_pane(mtm, delegate, settings, catalog, listener_connected, en);
        let wp = build_window_privacy_pane(mtm, delegate, settings, en);
        let prefs = build_preferences_pane(mtm, delegate, settings, en);

        let mut win = Self {
            window,
            active_tab: 0,
            nav_pills,
            scroll,
            panes: [comp.pane, inp.pane, wp.pane, prefs.pane],
            sidebar_badge,
            companion_preview: comp.preview,
            companion_name_label: comp.name_label,
            companion_meta_label: comp.meta_label,
            breed_popup: comp.breed_popup,
            scale_label: comp.scale_label,
            kb_vol_label: inp.kb_vol_label,
            mouse_vol_label: inp.mouse_vol_label,
            targets_label: wp.targets_label,
            status_label: inp.status_label,
            input_perm_desc: wp.input_perm_desc,
            ax_perm_desc: wp.ax_perm_desc,
            url_field: comp.url_field,
            custom_status_label: comp.status_label,
            paused_switch: inp.paused_switch,
            show_desk_switch: inp.show_desk_switch,
            privacy_switch: wp.privacy_switch,
            show_pet_switch: wp.show_pet_switch,
            click_through_switch: wp.click_through_switch,
            update_status_label: prefs.update_status_label,
            install_update_btn: prefs.install_update_btn,
        };
        win.select_tab(0);
        let _ = win.window.makeFirstResponder(None);
        win
    }

    pub unsafe fn select_tab(&mut self, tab: usize) {
        let tab = tab.min(self.panes.len() - 1);
        self.active_tab = tab;
        self.scroll.setDocumentView(Some(&*self.panes[tab]));
        if let Some(clip) = self.scroll.contentView().downcast_ref::<NSClipView>() {
            clip.scrollToPoint(NSPoint::ZERO);
        }
        for (idx, pill) in self.nav_pills.iter().enumerate() {
            if let Some(layer) = pill.layer() {
                let _: () = msg_send![&*layer, setCornerRadius: 9.0f64];
                if idx == tab {
                    let bg = NSColor::controlBackgroundColor()
                        .colorWithAlphaComponent(0.78)
                        .CGColor();
                    let border = NSColor::separatorColor()
                        .colorWithAlphaComponent(0.32)
                        .CGColor();
                    let _: () = msg_send![&*layer, setBackgroundColor: &*bg];
                    let _: () = msg_send![&*layer, setBorderColor: &*border];
                    let _: () = msg_send![&*layer, setBorderWidth: 0.75f64];
                } else {
                    let bg = NSColor::clearColor().CGColor();
                    let _: () = msg_send![&*layer, setBackgroundColor: &*bg];
                    let _: () = msg_send![&*layer, setBorderWidth: 0.0f64];
                }
            }
        }
        let _ = self.window.makeFirstResponder(None);
    }

    pub unsafe fn sync_update_status(&self, status: &crate::updater::UpdateStatus, en: bool) {
        self.update_status_label
            .setStringValue(&NSString::from_str(&status.summary_text(en)));
        if let Some(rel) = status.available_release() {
            let label = if en {
                format!("Update to v{} & Restart", rel.version)
            } else {
                format!("一键更新 v{} 并重启", rel.version)
            };
            self.install_update_btn
                .setTitle(&NSString::from_str(&label));
            self.install_update_btn.setHidden(false);
            self.install_update_btn.setEnabled(true);
        } else {
            self.install_update_btn.setHidden(true);
        }
    }

    pub unsafe fn sync_dynamic_state(
        &self,
        settings: &Settings,
        catalog: &Catalog,
        listener_connected: bool,
    ) {
        let en = settings.use_english();
        let active_cat = catalog.cat_by_id(&settings.breed);

        // Live-update sidebar avatar and hero companion preview card
        self.sidebar_badge
            .setImage(Some(&crate::render::build_tray_icon(active_cat, catalog)));
        self.companion_preview
            .setImage(Some(&crate::render::build_companion_preview(
                active_cat, catalog,
            )));
        self.companion_name_label
            .setStringValue(&NSString::from_str(active_cat.display_name(en)));
        let meta = if !active_cat.author.trim().is_empty() {
            format!("by {}", active_cat.author)
        } else {
            "codex-pets.net".to_string()
        };
        self.companion_meta_label
            .setStringValue(&NSString::from_str(&meta));

        self.scale_label
            .setStringValue(&NSString::from_str(&format!(
                "{}%",
                (settings.scale * 100.0).round() as i32
            )));
        self.kb_vol_label
            .setStringValue(&NSString::from_str(&format!(
                "{}%",
                settings.keyboard_volume
            )));
        self.mouse_vol_label
            .setStringValue(&NSString::from_str(&format!("{}%", settings.mouse_volume)));
        self.paused_switch.setState(switch_state(settings.paused));
        self.show_desk_switch
            .setState(switch_state(settings.show_desk));
        self.privacy_switch
            .setState(switch_state(settings.privacy_mode));
        self.show_pet_switch
            .setState(switch_state(settings.show_pet));
        self.click_through_switch
            .setState(switch_state(settings.click_through));

        let (status_text, status_color) = if settings.paused {
            (
                if en { "● Paused" } else { "● 已暂停" },
                NSColor::secondaryLabelColor(),
            )
        } else if listener_connected {
            (
                if en { "● Connected" } else { "● 已连接" },
                NSColor::systemGreenColor(),
            )
        } else {
            (
                if en {
                    "● Needs Input Monitoring"
                } else {
                    "● 未授权输入监控"
                },
                NSColor::systemOrangeColor(),
            )
        };
        self.status_label
            .setStringValue(&NSString::from_str(status_text));
        self.status_label.setTextColor(Some(&status_color));

        let input_ok = crate::platform::input_monitoring_granted();
        self.input_perm_desc
            .setStringValue(&NSString::from_str(if input_ok {
                if en {
                    "Granted — global keyboard & mouse sync is active."
                } else {
                    "已授权，可实时同步全局键鼠动作。"
                }
            } else if en {
                "Required for global typing & mouse animations."
            } else {
                "未授权，请前往系统设置开启输入监控。"
            }));

        let ax_ok = crate::platform::accessibility_granted();
        self.ax_perm_desc
            .setStringValue(&NSString::from_str(if ax_ok {
                if en {
                    "Granted — enhances password field detection."
                } else {
                    "已授权，可辅助识别密码输入框。"
                }
            } else if en {
                "Optional: helps detect password fields for privacy mode."
            } else {
                "可选，帮助识别密码输入框；也可随时手动开启隐私模式。"
            }));

        let target_summary = if settings.fullscreen_targets.is_empty() {
            if en {
                "No apps added — stays visible in fullscreen."
            } else {
                "未添加应用，全屏时保持显示。"
            }
            .to_string()
        } else {
            let names: Vec<&str> = settings
                .fullscreen_targets
                .iter()
                .map(|a| a.name.as_str())
                .collect();
            if en {
                format!("Auto-hide for: {}", names.join(", "))
            } else {
                format!("全屏隐藏：{}", names.join("、"))
            }
        };
        self.targets_label
            .setStringValue(&NSString::from_str(&target_summary));

        // Sync active companion dropdown
        self.breed_popup.removeAllItems();
        let mut selected_idx = 0usize;
        for (idx, cat) in catalog.cats.iter().enumerate() {
            self.breed_popup
                .addItemWithTitle(&NSString::from_str(cat.display_name(en)));
            if cat.id == settings.breed {
                selected_idx = idx;
            }
        }
        self.breed_popup.selectItemAtIndex(selected_idx as isize);
    }
}

struct CompanionPaneWidgets {
    pane: Retained<FlippedView>,
    preview: Retained<NSImageView>,
    name_label: Retained<NSTextField>,
    meta_label: Retained<NSTextField>,
    breed_popup: Retained<NSPopUpButton>,
    scale_label: Retained<NSTextField>,
    url_field: Retained<NSTextField>,
    status_label: Retained<NSTextField>,
}

struct InputPaneWidgets {
    pane: Retained<FlippedView>,
    status_label: Retained<NSTextField>,
    paused_switch: Retained<NSSwitch>,
    show_desk_switch: Retained<NSSwitch>,
    kb_vol_label: Retained<NSTextField>,
    mouse_vol_label: Retained<NSTextField>,
}

struct WindowPrivacyWidgets {
    pane: Retained<FlippedView>,
    show_pet_switch: Retained<NSSwitch>,
    click_through_switch: Retained<NSSwitch>,
    targets_label: Retained<NSTextField>,
    privacy_switch: Retained<NSSwitch>,
    input_perm_desc: Retained<NSTextField>,
    ax_perm_desc: Retained<NSTextField>,
}

/// Tab 0: Companion & Look (Hero Preview + Curated Realistic Cats + 1-Line Import + Motion & Size)
unsafe fn build_companion_pane(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    settings: &Settings,
    catalog: &Catalog,
    en: bool,
) -> CompanionPaneWidgets {
    let pad = 28.0;
    let card_w = CONTENT_W - pad * 2.0 - 16.0;
    let pane = FlippedView::new(
        mtm,
        NSRect::new(NSPoint::ZERO, NSSize::new(CONTENT_W - 16.0, 882.0)),
    );
    let mut y = 24.0;

    add_page_header(
        mtm,
        &pane,
        if en {
            "Companion & Look"
        } else {
            "伙伴与外观"
        },
        if en {
            "Switch realistic cats, import any Codex Pets companion, or adjust size and handover."
        } else {
            "切换写实猫咪、导入任意 Codex Pets 角色，并调整桌宠大小与换班动效。"
        },
        pad,
        y,
        card_w,
    );
    y += 56.0;

    // Hero Row: Left Live Preview Card (164px) + Right Curated Quick-Switch Card
    let left_w = 164.0;
    let gap = 14.0;
    let right_w = card_w - left_w - gap;
    let hero_h = 186.0;

    let preview_card = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(left_w, hero_h)),
    );
    pane.addSubview(&preview_card);

    let active_cat = catalog.cat_by_id(&settings.breed);
    let preview = NSImageView::initWithFrame(
        NSImageView::alloc(mtm),
        NSRect::new(
            NSPoint::new((left_w - 110.0) * 0.5, 14.0),
            NSSize::new(110.0, 110.0),
        ),
    );
    preview.setImage(Some(&crate::render::build_companion_preview(
        active_cat, catalog,
    )));
    preview_card.addSubview(&preview);

    let name_label = add_centered_label(
        mtm,
        &preview_card,
        active_cat.display_name(en),
        NSRect::new(NSPoint::new(8.0, 132.0), NSSize::new(left_w - 16.0, 20.0)),
        13.0,
        true,
        false,
    );
    let meta_label = add_centered_label(
        mtm,
        &preview_card,
        &format!("by {}", active_cat.author),
        NSRect::new(NSPoint::new(8.0, 154.0), NSSize::new(left_w - 16.0, 16.0)),
        11.0,
        false,
        true,
    );

    // Right Hero Card: Current Companion selector + 8 Curated Realistic Cats
    let picker_card = CardView::new(
        mtm,
        NSRect::new(
            NSPoint::new(pad + left_w + gap, y),
            NSSize::new(right_w, hero_h),
        ),
    );
    pane.addSubview(&picker_card);

    add_label(
        mtm,
        &picker_card,
        if en {
            "Active Companion"
        } else {
            "当前伙伴"
        },
        NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(120.0, 18.0)),
        13.0,
        true,
        false,
    );
    let breed_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(right_w - 208.0, 11.0),
            NSSize::new(192.0, 26.0),
        ),
        CTRL_BREED,
    );
    for (idx, cat) in catalog.cats.iter().enumerate() {
        breed_popup.addItemWithTitle(&NSString::from_str(cat.display_name(en)));
        if cat.id == settings.breed {
            breed_popup.selectItemAtIndex(idx as isize);
        }
    }
    picker_card.addSubview(&breed_popup);

    add_divider(mtm, &picker_card, 48.0, right_w);

    add_label(
        mtm,
        &picker_card,
        if en {
            "Curated Realistic Cats"
        } else {
            "精选写实猫咪"
        },
        NSRect::new(NSPoint::new(16.0, 58.0), NSSize::new(180.0, 16.0)),
        11.5,
        false,
        true,
    );

    let presets = model::CatTheme::predefined_cats();
    let cols = 4usize;
    let bgap = 7.0;
    let bw = (right_w - 32.0 - bgap * (cols as f64 - 1.0)) / cols as f64;
    for (idx, cat) in presets.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let bx = 16.0 + col as f64 * (bw + bgap);
        let by = 82.0 + row as f64 * 34.0;
        let short = if en {
            match cat.id.as_str() {
                "kesha-gray-tuxedo" => "Gray Tux",
                "xiaohei-cat" => "Black Cat",
                "lili-golden-kitten" => "Golden",
                "lihua-cat" => "Tabby",
                "kiki-ragdoll" => "Ragdoll",
                "orange-tabby-cat" => "Ginger",
                "huajuan-calico" => "Calico",
                "marshmallow-cat" => "Silver",
                _ => cat.display_name(true),
            }
        } else {
            match cat.id.as_str() {
                "kesha-gray-tuxedo" => "灰白长毛",
                "xiaohei-cat" => "黑猫小黑",
                "lili-golden-kitten" => "金渐层",
                "lihua-cat" => "狸花猫",
                "kiki-ragdoll" => "布偶猫",
                "orange-tabby-cat" => "大橘猫",
                "huajuan-calico" => "三花猫",
                "marshmallow-cat" => "银渐层",
                _ => cat.display_name(false),
            }
        };
        let btn = make_button(
            mtm,
            delegate,
            short,
            NSRect::new(NSPoint::new(bx, by), NSSize::new(bw, 26.0)),
            CTRL_PRESET_BASE + idx as isize,
        );
        picker_card.addSubview(&btn);
    }

    add_label(
        mtm,
        &picker_card,
        if en {
            "All 8 realistic cats are built-in offline ready (no proxy required)"
        } else {
            "已内置全部 8 款写实猫咪，离线开箱即用，无需联网代理"
        },
        NSRect::new(NSPoint::new(16.0, 156.0), NSSize::new(right_w - 32.0, 16.0)),
        11.0,
        false,
        true,
    );
    y += hero_h + 18.0;

    // Card 2: Unified Import Companion (Website Link + Local File + Custom Folder)
    let import_card = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 128.0)),
    );
    pane.addSubview(&import_card);

    add_label(
        mtm,
        &import_card,
        if en {
            "Import Any Companion"
        } else {
            "导入更多伙伴"
        },
        NSRect::new(NSPoint::new(16.0, 14.0), NSSize::new(220.0, 18.0)),
        13.0,
        true,
        false,
    );

    let url_field = NSTextField::textFieldWithString(ns_string!(""), mtm);
    url_field.setFrame(NSRect::new(
        NSPoint::new(16.0, 42.0),
        NSSize::new(card_w - 122.0, 26.0),
    ));
    url_field.setPlaceholderString(Some(&NSString::from_str(if en {
        "Paste codex-pets.net link or pet ID"
    } else {
        "粘贴 codex-pets.net 宠物链接或 ID"
    })));
    url_field.setTarget(Some(delegate));
    url_field.setAction(Some(sel!(controlAction:)));
    url_field.setTag(CTRL_IMPORT_URL);
    import_card.addSubview(&url_field);

    let dl_btn = make_button(
        mtm,
        delegate,
        if en { "Import" } else { "导入" },
        NSRect::new(NSPoint::new(card_w - 96.0, 42.0), NSSize::new(80.0, 26.0)),
        CTRL_IMPORT_URL,
    );
    import_card.addSubview(&dl_btn);

    let browse_btn = make_button(
        mtm,
        delegate,
        if en {
            "Browse Gallery ↗"
        } else {
            "浏览素材库 ↗"
        },
        NSRect::new(NSPoint::new(16.0, 78.0), NSSize::new(124.0, 26.0)),
        CTRL_OPEN_CODEX_SITE,
    );
    let local_btn = make_button(
        mtm,
        delegate,
        if en {
            "Local File…"
        } else {
            "本地导入…"
        },
        NSRect::new(NSPoint::new(148.0, 78.0), NSSize::new(104.0, 26.0)),
        CTRL_IMPORT_FILE,
    );
    let dir_btn = make_button(
        mtm,
        delegate,
        if en { "Open Folder" } else { "素材目录" },
        NSRect::new(NSPoint::new(260.0, 78.0), NSSize::new(96.0, 26.0)),
        CTRL_OPEN_CUSTOM_DIR,
    );
    import_card.addSubview(&browse_btn);
    import_card.addSubview(&local_btn);
    import_card.addSubview(&dir_btn);

    let status_label = add_label(
        mtm,
        &import_card,
        "",
        NSRect::new(NSPoint::new(368.0, 82.0), NSSize::new(card_w - 384.0, 18.0)),
        11.5,
        false,
        true,
    );
    y += 146.0;

    // Card 3: Display & Handover Motion
    add_section_header(
        mtm,
        &pane,
        if en {
            "Display & Handover"
        } else {
            "大小与换班动效"
        },
        pad,
        y,
    );
    y += 24.0;
    let card_motion = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 390.0)),
    );
    pane.addSubview(&card_motion);

    let mut cy = 10.0;
    // Pet Size
    add_row_title(
        mtm,
        &card_motion,
        if en { "Pet Size" } else { "桌宠大小" },
        None,
        cy,
        160.0,
    );
    let slider = make_slider(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 220.0, cy + 10.0),
            NSSize::new(150.0, 22.0),
        ),
        MIN_SCALE * 100.0,
        MAX_SCALE * 100.0,
        settings.scale * 100.0,
        CTRL_SCALE,
    );
    card_motion.addSubview(&slider);
    let scale_label = add_label(
        mtm,
        &card_motion,
        &format!("{}%", (settings.scale * 100.0).round() as i32),
        NSRect::new(
            NSPoint::new(card_w - 60.0, cy + 12.0),
            NSSize::new(46.0, 18.0),
        ),
        12.5,
        false,
        true,
    );
    cy += 44.0;
    add_divider(mtm, &card_motion, cy, card_w);
    cy += 8.0;

    // Desk perspective (User vs Companion view)
    add_row_title(
        mtm,
        &card_motion,
        if en {
            "Companion Perspective"
        } else {
            "伙伴视角翻转"
        },
        Some(if en {
            "Default: user view (upright keyboard + right mouse); turn on to flip desk toward companion."
        } else {
            "默认人的视角（正放键盘 + 右手鼠标）；开启后键鼠翻转 180° 朝向伙伴。"
        }),
        cy,
        card_w - 80.0,
    );
    card_motion.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 12.0,
        settings.cat_perspective,
        CTRL_MIRROR,
    ));
    cy += 52.0;
    add_divider(mtm, &card_motion, cy, card_w);
    cy += 8.0;

    // Handover animation
    add_row_title(
        mtm,
        &card_motion,
        if en {
            "Shift Handover Animation"
        } else {
            "换班接力动画"
        },
        Some(if en {
            "Smooth duck-out and paw-wave greeting when switching companions (typing interrupts)."
        } else {
            "切换伙伴时播放退场与探头挥爪打招呼动画（敲键可随时打断）。"
        }),
        cy,
        card_w - 80.0,
    );
    card_motion.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 12.0,
        settings.handover_animation,
        CTRL_HANDOVER,
    ));
    cy += 52.0;
    add_divider(mtm, &card_motion, cy, card_w);
    cy += 8.0;

    // Handover sound switch + tone picker + preview button
    add_row_title(
        mtm,
        &card_motion,
        if en {
            "Handover Sound Effect"
        } else {
            "换班音效"
        },
        Some(if en {
            "Cute kitten meow for cats; auto-falls back to chimes for non-cat companions."
        } else {
            "猫咪伙伴默认播放呆萌喵叫，导入非猫角色时自动切换为风铃提示音。"
        }),
        cy,
        card_w - 80.0,
    );
    card_motion.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 12.0,
        settings.duel_voice,
        CTRL_DUEL_VOICE,
    ));
    cy += 48.0;

    add_row_title(
        mtm,
        &card_motion,
        if en { "Handover Tone" } else { "换班音色" },
        None,
        cy,
        150.0,
    );
    let duel_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 252.0, cy + 8.0),
            NSSize::new(172.0, 26.0),
        ),
        CTRL_DUEL_TONE,
    );
    for (idx, opt) in catalog.duel_tones.iter().enumerate() {
        duel_popup.addItemWithTitle(&NSString::from_str(opt.display_label(en)));
        if opt.id == settings.duel_tone {
            duel_popup.selectItemAtIndex(idx as isize);
        }
    }
    card_motion.addSubview(&duel_popup);
    card_motion.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Test" } else { "试听" },
        NSRect::new(
            NSPoint::new(card_w - 72.0, cy + 8.0),
            NSSize::new(56.0, 26.0),
        ),
        CTRL_DUEL_PREVIEW,
    ));
    cy += 44.0;
    add_divider(mtm, &card_motion, cy, card_w);
    cy += 8.0;

    // Auto shift rotation + Reduced motion
    add_row_title(
        mtm,
        &card_motion,
        if en {
            "Auto Shift Rotation"
        } else {
            "定时自动轮岗"
        },
        None,
        cy,
        180.0,
    );
    let rot_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 170.0, cy + 8.0),
            NSSize::new(152.0, 26.0),
        ),
        CTRL_AUTO_ROTATE,
    );
    let rot_items = if en {
        ["Off", "Every 15 min", "Every 30 min", "Every 60 min"]
    } else {
        ["关闭", "每 15 分钟", "每 30 分钟", "每 60 分钟"]
    };
    for it in rot_items {
        rot_popup.addItemWithTitle(&NSString::from_str(it));
    }
    let rot_idx = match settings.auto_rotate_minutes {
        15 => 1,
        30 => 2,
        60 => 3,
        _ => 0,
    };
    rot_popup.selectItemAtIndex(rot_idx);
    card_motion.addSubview(&rot_popup);
    cy += 42.0;
    add_divider(mtm, &card_motion, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card_motion,
        if en { "Reduced Motion" } else { "减弱动效" },
        None,
        cy,
        card_w - 80.0,
    );
    card_motion.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.reduced_motion,
        CTRL_REDUCED_MOTION,
    ));

    CompanionPaneWidgets {
        pane,
        preview,
        name_label,
        meta_label,
        breed_popup,
        scale_label,
        url_field,
        status_label,
    }
}

/// Tab 1: Input & Sound (Sync Status + Keyboard Style/Theme + Bubbles + Audio)
unsafe fn build_input_pane(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    settings: &Settings,
    catalog: &Catalog,
    listener_connected: bool,
    en: bool,
) -> InputPaneWidgets {
    let pad = 28.0;
    let card_w = CONTENT_W - pad * 2.0 - 16.0;
    let pane = FlippedView::new(
        mtm,
        NSRect::new(NSPoint::ZERO, NSSize::new(CONTENT_W - 16.0, 764.0)),
    );
    let mut y = 24.0;

    add_page_header(
        mtm,
        &pane,
        if en {
            "Input & Sound"
        } else {
            "键鼠与音效"
        },
        if en {
            "Customize keyboard style, companion-matched colors, key bubbles, and switch acoustics."
        } else {
            "自定义键盘款式与角色自适配配色、按键气泡，以及机械键盘与鼠标音效。"
        },
        pad,
        y,
        card_w,
    );
    y += 56.0;

    // Card 1: Sync status + Pause toggle
    let card1 = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 56.0)),
    );
    pane.addSubview(&card1);

    add_label(
        mtm,
        &card1,
        if en {
            "Global Input Sync"
        } else {
            "全局键鼠同步"
        },
        NSRect::new(NSPoint::new(16.0, 18.0), NSSize::new(130.0, 18.0)),
        13.0,
        true,
        false,
    );
    let status_label = add_label(
        mtm,
        &card1,
        if listener_connected {
            if en {
                "● Connected"
            } else {
                "● 已连接"
            }
        } else if en {
            "● Needs Input Monitoring"
        } else {
            "● 未授权输入监控"
        },
        NSRect::new(NSPoint::new(150.0, 18.0), NSSize::new(180.0, 18.0)),
        12.5,
        false,
        false,
    );
    add_label(
        mtm,
        &card1,
        if en { "Pause" } else { "暂停" },
        NSRect::new(NSPoint::new(card_w - 102.0, 19.0), NSSize::new(42.0, 18.0)),
        12.5,
        false,
        true,
    );
    let paused_switch = make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        16.0,
        settings.paused,
        CTRL_PAUSED,
    );
    card1.addSubview(&paused_switch);
    y += 74.0;

    // Card 2: Keyboard & Visual Feedback
    add_section_header(
        mtm,
        &pane,
        if en {
            "Keyboard & Visuals"
        } else {
            "键盘外观与按键提示"
        },
        pad,
        y,
    );
    y += 24.0;
    let card2 = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 260.0)),
    );
    pane.addSubview(&card2);

    let mut cy = 10.0;
    add_row_title(
        mtm,
        &card2,
        if en {
            "Show Keyboard & Mouse"
        } else {
            "显示键鼠桌面"
        },
        Some(if en {
            "Turn off for Pure Pet Mode (hides keyboard & mouse, keeps companion reactions)."
        } else {
            "关闭后进入纯桌宠模式，隐藏键鼠仅展示宠物本体（仍响应打字、点击与看鼠标）。"
        }),
        cy,
        card_w - 80.0,
    );
    let show_desk_switch = make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 12.0,
        settings.show_desk,
        CTRL_SHOW_DESK,
    );
    card2.addSubview(&show_desk_switch);
    cy += 50.0;
    add_divider(mtm, &card2, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card2,
        if en { "Keyboard Style" } else { "键盘款式" },
        None,
        cy,
        180.0,
    );
    let kb_style_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 208.0, cy + 8.0),
            NSSize::new(192.0, 26.0),
        ),
        CTRL_KB_STYLE,
    );
    for (idx, style) in model::KeyboardStyle::ALL.iter().enumerate() {
        kb_style_popup.addItemWithTitle(&NSString::from_str(style.label(en)));
        if *style == settings.keyboard_style {
            kb_style_popup.selectItemAtIndex(idx as isize);
        }
    }
    card2.addSubview(&kb_style_popup);
    cy += 44.0;
    add_divider(mtm, &card2, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card2,
        if en {
            "Keyboard Color Theme"
        } else {
            "键盘配色"
        },
        Some(if en {
            "Auto-Match harmonizes keycaps with the active companion."
        } else {
            "默认自动提取当前伙伴主色调，也可指定固定主题。"
        }),
        cy,
        card_w - 220.0,
    );
    let kb_theme_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 208.0, cy + 12.0),
            NSSize::new(192.0, 26.0),
        ),
        CTRL_KB_THEME,
    );
    for (idx, theme) in model::KeyboardTheme::ALL.iter().enumerate() {
        kb_theme_popup.addItemWithTitle(&NSString::from_str(theme.label(en)));
        if *theme == settings.keyboard_theme {
            kb_theme_popup.selectItemAtIndex(idx as isize);
        }
    }
    card2.addSubview(&kb_theme_popup);
    cy += 52.0;
    add_divider(mtm, &card2, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card2,
        if en {
            "Floating Key Bubbles"
        } else {
            "按键浮动气泡"
        },
        None,
        cy,
        card_w - 80.0,
    );
    card2.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.show_key_bubbles,
        CTRL_KEY_BUBBLES,
    ));
    cy += 42.0;
    add_divider(mtm, &card2, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card2,
        if en {
            "Keycap Legends"
        } else {
            "键盘键帽字符"
        },
        None,
        cy,
        card_w - 80.0,
    );
    card2.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.show_key_labels,
        CTRL_KEY_LABELS,
    ));
    y += 278.0;

    // Card 3: Sound Effects
    add_section_header(
        mtm,
        &pane,
        if en { "Sound Effects" } else { "声效反馈" },
        pad,
        y,
    );
    y += 24.0;
    let card3 = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 294.0)),
    );
    pane.addSubview(&card3);

    cy = 10.0;
    add_row_title(
        mtm,
        &card3,
        if en {
            "Keyboard Sound"
        } else {
            "键盘敲击声"
        },
        None,
        cy,
        card_w - 80.0,
    );
    card3.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.keyboard_sound,
        CTRL_KB_SOUND,
    ));
    cy += 42.0;

    add_row_title(
        mtm,
        &card3,
        if en { "Switch Tone" } else { "轴体音色" },
        None,
        cy,
        150.0,
    );
    let kb_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 252.0, cy + 8.0),
            NSSize::new(172.0, 26.0),
        ),
        CTRL_KB_TONE,
    );
    for (idx, opt) in catalog.keyboard_tones.iter().enumerate() {
        kb_popup.addItemWithTitle(&NSString::from_str(opt.display_label(en)));
        if opt.id == settings.keyboard_tone {
            kb_popup.selectItemAtIndex(idx as isize);
        }
    }
    card3.addSubview(&kb_popup);
    card3.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Test" } else { "试听" },
        NSRect::new(
            NSPoint::new(card_w - 72.0, cy + 8.0),
            NSSize::new(56.0, 26.0),
        ),
        CTRL_KB_PREVIEW,
    ));
    cy += 42.0;

    add_row_title(
        mtm,
        &card3,
        if en {
            "Keyboard Volume"
        } else {
            "键盘音量"
        },
        None,
        cy,
        150.0,
    );
    card3.addSubview(&make_slider(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 220.0, cy + 10.0),
            NSSize::new(150.0, 22.0),
        ),
        0.0,
        100.0,
        settings.keyboard_volume as f64,
        CTRL_KB_VOLUME,
    ));
    let kb_vol_label = add_label(
        mtm,
        &card3,
        &format!("{}%", settings.keyboard_volume),
        NSRect::new(
            NSPoint::new(card_w - 60.0, cy + 12.0),
            NSSize::new(46.0, 18.0),
        ),
        12.5,
        false,
        true,
    );
    cy += 44.0;
    add_divider(mtm, &card3, cy, card_w);
    cy += 10.0;

    add_row_title(
        mtm,
        &card3,
        if en {
            "Mouse Click Sound"
        } else {
            "鼠标点击声"
        },
        None,
        cy,
        card_w - 80.0,
    );
    card3.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.mouse_sound,
        CTRL_MOUSE_SOUND,
    ));
    cy += 42.0;

    add_row_title(
        mtm,
        &card3,
        if en { "Mouse Tone" } else { "微动音色" },
        None,
        cy,
        150.0,
    );
    let mouse_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 252.0, cy + 8.0),
            NSSize::new(172.0, 26.0),
        ),
        CTRL_MOUSE_TONE,
    );
    for (idx, opt) in catalog.mouse_tones.iter().enumerate() {
        mouse_popup.addItemWithTitle(&NSString::from_str(opt.display_label(en)));
        if opt.id == settings.mouse_tone {
            mouse_popup.selectItemAtIndex(idx as isize);
        }
    }
    card3.addSubview(&mouse_popup);
    card3.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Test" } else { "试听" },
        NSRect::new(
            NSPoint::new(card_w - 72.0, cy + 8.0),
            NSSize::new(56.0, 26.0),
        ),
        CTRL_MOUSE_PREVIEW,
    ));
    cy += 42.0;

    add_row_title(
        mtm,
        &card3,
        if en { "Mouse Volume" } else { "鼠标音量" },
        None,
        cy,
        150.0,
    );
    card3.addSubview(&make_slider(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 220.0, cy + 10.0),
            NSSize::new(150.0, 22.0),
        ),
        0.0,
        100.0,
        settings.mouse_volume as f64,
        CTRL_MOUSE_VOLUME,
    ));
    let mouse_vol_label = add_label(
        mtm,
        &card3,
        &format!("{}%", settings.mouse_volume),
        NSRect::new(
            NSPoint::new(card_w - 60.0, cy + 12.0),
            NSSize::new(46.0, 18.0),
        ),
        12.5,
        false,
        true,
    );

    InputPaneWidgets {
        pane,
        status_label,
        paused_switch,
        show_desk_switch,
        kb_vol_label,
        mouse_vol_label,
    }
}

/// Tab 2: Window & Privacy (Desktop Window Behavior + Privacy Mode + System Permissions)
unsafe fn build_window_privacy_pane(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    settings: &Settings,
    en: bool,
) -> WindowPrivacyWidgets {
    let pad = 28.0;
    let card_w = CONTENT_W - pad * 2.0 - 16.0;
    let pane = FlippedView::new(
        mtm,
        NSRect::new(NSPoint::ZERO, NSSize::new(CONTENT_W - 16.0, 736.0)),
    );
    let mut y = 24.0;

    add_page_header(
        mtm,
        &pane,
        if en {
            "Window & Privacy"
        } else {
            "窗口与隐私"
        },
        if en {
            "Control desktop floating behavior, fullscreen auto-hide, privacy mode, and macOS access."
        } else {
            "管理桌宠窗口层级、全屏自动隐藏、隐私保护与系统权限。"
        },
        pad,
        y,
        card_w,
    );
    y += 56.0;

    // Card 1: Window Behavior
    add_section_header(
        mtm,
        &pane,
        if en { "Desktop Window" } else { "桌面窗口" },
        pad,
        y,
    );
    y += 24.0;
    let card_win = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 304.0)),
    );
    pane.addSubview(&card_win);

    let mut cy = 10.0;
    add_row_title(
        mtm,
        &card_win,
        if en { "Show Pet" } else { "显示桌宠" },
        None,
        cy,
        card_w - 80.0,
    );
    let show_pet_switch = make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.show_pet,
        CTRL_SHOW_PET,
    );
    card_win.addSubview(&show_pet_switch);
    cy += 42.0;
    add_divider(mtm, &card_win, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card_win,
        if en { "Always on Top" } else { "始终置顶" },
        None,
        cy,
        card_w - 80.0,
    );
    card_win.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.always_on_top,
        CTRL_ALWAYS_ON_TOP,
    ));
    cy += 42.0;
    add_divider(mtm, &card_win, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card_win,
        if en {
            "Click-Through Mode"
        } else {
            "完全穿透"
        },
        Some(if en {
            "Clicks pass straight through the pet (auto-resets on restart)."
        } else {
            "鼠标点击直接穿透桌宠（重启自动恢复，防止无法拖动）。"
        }),
        cy,
        card_w - 80.0,
    );
    let click_through_switch = make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 12.0,
        settings.click_through,
        CTRL_CLICK_THROUGH,
    );
    card_win.addSubview(&click_through_switch);
    cy += 52.0;
    add_divider(mtm, &card_win, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card_win,
        if en {
            "Auto-Hide in Fullscreen Apps"
        } else {
            "指定应用全屏时隐藏"
        },
        None,
        cy,
        card_w - 80.0,
    );
    card_win.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        cy + 8.0,
        settings.hide_in_fullscreen,
        CTRL_HIDE_FULLSCREEN,
    ));
    cy += 40.0;

    let targets_label = add_label(
        mtm,
        &card_win,
        "",
        NSRect::new(
            NSPoint::new(16.0, cy + 4.0),
            NSSize::new(card_w - 196.0, 18.0),
        ),
        11.5,
        false,
        true,
    );
    card_win.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Add App…" } else { "添加应用" },
        NSRect::new(NSPoint::new(card_w - 168.0, cy), NSSize::new(82.0, 24.0)),
        CTRL_ADD_TARGET_APP,
    ));
    card_win.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Clear" } else { "清空" },
        NSRect::new(NSPoint::new(card_w - 78.0, cy), NSSize::new(62.0, 24.0)),
        CTRL_CLEAR_TARGET_APPS,
    ));
    cy += 34.0;
    add_divider(mtm, &card_win, cy, card_w);
    cy += 8.0;

    add_row_title(
        mtm,
        &card_win,
        if en {
            "Reset Pet Position"
        } else {
            "重置桌宠位置"
        },
        None,
        cy,
        card_w - 140.0,
    );
    card_win.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Recenter" } else { "回到默认位置" },
        NSRect::new(
            NSPoint::new(card_w - 122.0, cy + 8.0),
            NSSize::new(106.0, 26.0),
        ),
        CTRL_RECENTER,
    ));
    y += 324.0;

    // Card 2: Privacy Mode
    add_section_header(mtm, &pane, if en { "Privacy" } else { "隐私保护" }, pad, y);
    y += 24.0;
    let card_priv = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 64.0)),
    );
    pane.addSubview(&card_priv);
    add_row_title(
        mtm,
        &card_priv,
        if en { "Privacy Mode" } else { "隐私模式" },
        Some(if en {
            "Hide key names and bubbles; auto-pauses during macOS Secure Input."
        } else {
            "隐藏键名和按键气泡；系统安全输入（密码框）生效时也会自动隐藏。"
        }),
        10.0,
        card_w - 80.0,
    );
    let privacy_switch = make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        20.0,
        settings.privacy_mode,
        CTRL_PRIVACY_MODE,
    );
    card_priv.addSubview(&privacy_switch);
    y += 84.0;

    // Card 3: System Permissions
    add_section_header(
        mtm,
        &pane,
        if en {
            "macOS Permissions"
        } else {
            "系统权限"
        },
        pad,
        y,
    );
    y += 24.0;
    let card_perm = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 126.0)),
    );
    pane.addSubview(&card_perm);

    add_label(
        mtm,
        &card_perm,
        if en {
            "Input Monitoring"
        } else {
            "输入监控"
        },
        NSRect::new(NSPoint::new(16.0, 14.0), NSSize::new(180.0, 18.0)),
        13.0,
        true,
        false,
    );
    let input_perm_desc = add_label(
        mtm,
        &card_perm,
        "",
        NSRect::new(NSPoint::new(16.0, 34.0), NSSize::new(card_w - 220.0, 18.0)),
        11.5,
        false,
        true,
    );
    card_perm.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Authorize" } else { "去授权" },
        NSRect::new(NSPoint::new(card_w - 196.0, 18.0), NSSize::new(78.0, 26.0)),
        CTRL_REQ_INPUT_MON,
    ));
    card_perm.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Repair" } else { "修复授权" },
        NSRect::new(NSPoint::new(card_w - 108.0, 18.0), NSSize::new(92.0, 26.0)),
        CTRL_REPAIR_INPUT_MON,
    ));

    add_divider(mtm, &card_perm, 64.0, card_w);

    add_label(
        mtm,
        &card_perm,
        if en {
            "Accessibility (Optional)"
        } else {
            "辅助功能（可选）"
        },
        NSRect::new(NSPoint::new(16.0, 74.0), NSSize::new(200.0, 18.0)),
        13.0,
        true,
        false,
    );
    let ax_perm_desc = add_label(
        mtm,
        &card_perm,
        "",
        NSRect::new(NSPoint::new(16.0, 94.0), NSSize::new(card_w - 130.0, 18.0)),
        11.5,
        false,
        true,
    );
    card_perm.addSubview(&make_button(
        mtm,
        delegate,
        if en { "Authorize" } else { "去授权" },
        NSRect::new(NSPoint::new(card_w - 108.0, 80.0), NSSize::new(92.0, 26.0)),
        CTRL_REQ_ACCESSIBILITY,
    ));

    WindowPrivacyWidgets {
        pane,
        show_pet_switch,
        click_through_switch,
        targets_label,
        privacy_switch,
        input_perm_desc,
        ax_perm_desc,
    }
}

struct PreferencesPaneHandles {
    pane: Retained<FlippedView>,
    update_status_label: Retained<NSTextField>,
    install_update_btn: Retained<NSButton>,
}

/// Tab 3: Preferences, Software Update & About
unsafe fn build_preferences_pane(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    settings: &Settings,
    en: bool,
) -> PreferencesPaneHandles {
    let pad = 28.0;
    let card_w = CONTENT_W - pad * 2.0 - 16.0;
    let pane = FlippedView::new(
        mtm,
        NSRect::new(NSPoint::ZERO, NSSize::new(CONTENT_W - 16.0, 680.0)),
    );
    let mut y = 24.0;

    add_page_header(
        mtm,
        &pane,
        if en {
            "Preferences & About"
        } else {
            "偏好与关于"
        },
        if en {
            "Startup behavior, automatic updates, display language, and project info."
        } else {
            "启动项、自动检查更新、界面语言与开源说明。"
        },
        pad,
        y,
        card_w,
    );
    y += 56.0;

    // Card 1: General Preferences
    let card_pref = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 158.0)),
    );
    pane.addSubview(&card_pref);

    add_row_title(
        mtm,
        &card_pref,
        if en {
            "Launch at Login"
        } else {
            "开机自启"
        },
        None,
        10.0,
        card_w - 80.0,
    );
    card_pref.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        18.0,
        settings.launch_at_login,
        CTRL_LAUNCH_LOGIN,
    ));
    add_divider(mtm, &card_pref, 54.0, card_w);

    add_row_title(
        mtm,
        &card_pref,
        if en {
            "Check for Updates Automatically"
        } else {
            "启动时自动检查更新"
        },
        None,
        60.0,
        card_w - 80.0,
    );
    card_pref.addSubview(&make_switch(
        mtm,
        delegate,
        card_w - 56.0,
        68.0,
        settings.auto_check_updates,
        CTRL_AUTO_UPDATE,
    ));
    add_divider(mtm, &card_pref, 104.0, card_w);

    add_row_title(
        mtm,
        &card_pref,
        if en { "Language" } else { "界面语言" },
        None,
        110.0,
        160.0,
    );
    let lang_popup = make_popup(
        mtm,
        delegate,
        NSRect::new(
            NSPoint::new(card_w - 170.0, 118.0),
            NSSize::new(152.0, 26.0),
        ),
        CTRL_LANGUAGE,
    );
    for it in [
        if en { "Follow System" } else { "跟随系统" },
        "简体中文",
        "English",
    ] {
        lang_popup.addItemWithTitle(&NSString::from_str(it));
    }
    let lang_idx = match settings.language.as_str() {
        "zh" => 1,
        "en" => 2,
        _ => 0,
    };
    lang_popup.selectItemAtIndex(lang_idx);
    card_pref.addSubview(&lang_popup);
    y += 176.0;

    // Card 2: Software Updates (1-click download & restart)
    add_section_header(
        mtm,
        &pane,
        if en {
            "Software Update"
        } else {
            "软件更新"
        },
        pad,
        y,
    );
    y += 24.0;
    let card_upd = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 92.0)),
    );
    pane.addSubview(&card_upd);
    let update_status_label = add_label(
        mtm,
        &card_upd,
        &crate::updater::UpdateStatus::Idle.summary_text(en),
        NSRect::new(NSPoint::new(16.0, 14.0), NSSize::new(card_w - 32.0, 20.0)),
        12.5,
        false,
        false,
    );
    card_upd.addSubview(&make_button(
        mtm,
        delegate,
        if en {
            "Check for Updates"
        } else {
            "检查更新"
        },
        NSRect::new(NSPoint::new(16.0, 48.0), NSSize::new(124.0, 28.0)),
        CTRL_CHECK_UPDATE,
    ));
    let install_update_btn = make_button(
        mtm,
        delegate,
        if en {
            "Update & Restart"
        } else {
            "一键更新并重启"
        },
        NSRect::new(NSPoint::new(150.0, 48.0), NSSize::new(178.0, 28.0)),
        CTRL_INSTALL_UPDATE,
    );
    install_update_btn.setKeyEquivalent(ns_string!("\r"));
    install_update_btn.setHidden(true);
    card_upd.addSubview(&install_update_btn);
    y += 112.0;

    // Card 3: About
    add_section_header(mtm, &pane, if en { "About" } else { "关于" }, pad, y);
    y += 24.0;
    let card_about = CardView::new(
        mtm,
        NSRect::new(NSPoint::new(pad, y), NSSize::new(card_w, 206.0)),
    );
    pane.addSubview(&card_about);

    add_label(
        mtm,
        &card_about,
        &format!("OpenClack {}", env!("CARGO_PKG_VERSION")),
        NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(260.0, 22.0)),
        15.0,
        true,
        false,
    );
    let desc = add_label(
        mtm,
        &card_about,
        if en {
            "Pure Rust + native macOS AppKit desktop companion. Zero Electron, zero telemetry, MIT open source."
        } else {
            "纯 Rust + 原生 AppKit 打造的轻量开源桌面伙伴。零 Electron 依赖，零数据上传，MIT 协议开源。"
        },
        NSRect::new(NSPoint::new(16.0, 44.0), NSSize::new(card_w - 32.0, 34.0)),
        12.0,
        false,
        true,
    );
    desc.setUsesSingleLineMode(false);
    desc.setLineBreakMode(NSLineBreakMode::ByWordWrapping);

    let third_party = add_label(
        mtm,
        &card_about,
        if en {
            "Third-party assets: bundled and online companion sprites originate from codex-pets.net (copyright remains with their respective creators)."
        } else {
            "第三方素材声明：内置 8 款及在线导入伙伴图集源自 codex-pets.net，版权归各原作者所有。"
        },
        NSRect::new(NSPoint::new(16.0, 82.0), NSSize::new(card_w - 32.0, 42.0)),
        11.0,
        false,
        true,
    );
    third_party.setUsesSingleLineMode(false);
    third_party.setLineBreakMode(NSLineBreakMode::ByWordWrapping);

    add_divider(mtm, &card_about, 134.0, card_w);

    card_about.addSubview(&make_button(
        mtm,
        delegate,
        if en {
            "Copy Diagnostics"
        } else {
            "复制诊断信息"
        },
        NSRect::new(NSPoint::new(16.0, 154.0), NSSize::new(136.0, 26.0)),
        CTRL_COPY_DIAG,
    ));
    card_about.addSubview(&make_button(
        mtm,
        delegate,
        if en {
            "GitHub Repository ↗"
        } else {
            "GitHub 开源仓库 ↗"
        },
        NSRect::new(NSPoint::new(162.0, 154.0), NSSize::new(152.0, 26.0)),
        CTRL_OPEN_REPO,
    ));

    PreferencesPaneHandles {
        pane,
        update_status_label,
        install_update_btn,
    }
}

unsafe fn add_page_header(
    mtm: MainThreadMarker,
    parent: &NSView,
    title: &str,
    subtitle: &str,
    x: f64,
    y: f64,
    width: f64,
) {
    add_label(
        mtm,
        parent,
        title,
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, 26.0)),
        21.0,
        true,
        false,
    );
    add_label(
        mtm,
        parent,
        subtitle,
        NSRect::new(NSPoint::new(x, y + 28.0), NSSize::new(width, 18.0)),
        12.0,
        false,
        true,
    );
}

fn switch_state(on: bool) -> isize {
    if on {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    }
}

unsafe fn add_section_header(mtm: MainThreadMarker, parent: &NSView, text: &str, x: f64, y: f64) {
    add_label(
        mtm,
        parent,
        text,
        NSRect::new(NSPoint::new(x + 2.0, y), NSSize::new(420.0, 18.0)),
        12.0,
        true,
        true,
    );
}

unsafe fn add_row_title(
    mtm: MainThreadMarker,
    parent: &NSView,
    title: &str,
    subtitle: Option<&str>,
    y: f64,
    max_w: f64,
) {
    if let Some(sub) = subtitle {
        add_label(
            mtm,
            parent,
            title,
            NSRect::new(NSPoint::new(16.0, y + 4.0), NSSize::new(max_w, 18.0)),
            13.0,
            true,
            false,
        );
        add_label(
            mtm,
            parent,
            sub,
            NSRect::new(NSPoint::new(16.0, y + 23.0), NSSize::new(max_w, 16.0)),
            11.0,
            false,
            true,
        );
    } else {
        add_label(
            mtm,
            parent,
            title,
            NSRect::new(NSPoint::new(16.0, y + 11.0), NSSize::new(max_w, 18.0)),
            13.0,
            true,
            false,
        );
    }
}

unsafe fn add_divider(mtm: MainThreadMarker, parent: &NSView, y: f64, card_w: f64) {
    let sep = NSBox::initWithFrame(
        NSBox::alloc(mtm),
        NSRect::new(NSPoint::new(16.0, y), NSSize::new(card_w - 32.0, 1.0)),
    );
    sep.setBoxType(NSBoxType::Separator);
    parent.addSubview(&sep);
}

unsafe fn add_label(
    mtm: MainThreadMarker,
    parent: &NSView,
    text: &str,
    frame: NSRect,
    size: f64,
    bold: bool,
    secondary: bool,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    label.setFrame(frame);
    label.setFont(Some(&NSFont::systemFontOfSize_weight(
        size,
        if bold { 0.25 } else { 0.0 },
    )));
    if secondary {
        label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    } else {
        label.setTextColor(Some(&NSColor::labelColor()));
    }
    parent.addSubview(&label);
    label
}

unsafe fn add_centered_label(
    mtm: MainThreadMarker,
    parent: &NSView,
    text: &str,
    frame: NSRect,
    size: f64,
    bold: bool,
    secondary: bool,
) -> Retained<NSTextField> {
    let lbl = add_label(mtm, parent, text, frame, size, bold, secondary);
    lbl.setAlignment(NSTextAlignment::Center);
    lbl
}

unsafe fn make_switch(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    x: f64,
    y: f64,
    on: bool,
    tag: isize,
) -> Retained<NSSwitch> {
    let sw = NSSwitch::initWithFrame(
        NSSwitch::alloc(mtm),
        NSRect::new(NSPoint::new(x, y), NSSize::new(40.0, 24.0)),
    );
    sw.setState(switch_state(on));
    sw.setTarget(Some(delegate));
    sw.setAction(Some(sel!(controlAction:)));
    sw.setTag(tag);
    sw
}

unsafe fn make_popup(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    frame: NSRect,
    tag: isize,
) -> Retained<NSPopUpButton> {
    let pop = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), frame, false);
    pop.setTarget(Some(delegate));
    pop.setAction(Some(sel!(controlAction:)));
    pop.setTag(tag);
    pop
}

unsafe fn make_slider(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    frame: NSRect,
    min: f64,
    max: f64,
    val: f64,
    tag: isize,
) -> Retained<NSSlider> {
    let sl = NSSlider::initWithFrame(NSSlider::alloc(mtm), frame);
    sl.setMinValue(min);
    sl.setMaxValue(max);
    sl.setDoubleValue(val);
    sl.setContinuous(true);
    sl.setTarget(Some(delegate));
    sl.setAction(Some(sel!(controlAction:)));
    sl.setTag(tag);
    sl
}

unsafe fn make_button(
    mtm: MainThreadMarker,
    delegate: &AppDelegate,
    title: &str,
    frame: NSRect,
    tag: isize,
) -> Retained<NSButton> {
    let btn = NSButton::buttonWithTitle_target_action(
        &NSString::from_str(title),
        Some(delegate),
        Some(sel!(controlAction:)),
        mtm,
    );
    btn.setFrame(frame);
    btn.setBezelStyle(NSBezelStyle::Push);
    btn.setTag(tag);
    btn
}
