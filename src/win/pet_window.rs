//! Borderless per-pixel alpha layered Win32 window for the desktop companion.
//! Supports drag-to-move, click-through (`WS_EX_TRANSPARENT`), always-on-top, DPI scaling, and recenter.

use crate::{
    animation::AnimationState,
    model::{Catalog, Settings, WindowPosition},
    platform::to_wide,
    win::render::{WinRenderer, SCENE_H, SCENE_W},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
        Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CreateWindowExW, GetWindowLongPtrW, GetWindowRect, RegisterClassW,
                SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW,
                UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, HWND_NOTOPMOST,
                HWND_TOPMOST, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
                SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, WNDCLASSW,
                WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
};

pub struct PetWindow {
    pub hwnd: HWND,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub dpi_scale: f64,
}

impl PetWindow {
    pub unsafe fn new(wnd_proc: WNDPROC, settings: &Settings) -> Result<Self, String> {
        let hinst = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let cls = to_wide("OpenClackPetWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wnd_proc,
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let hwnd = CreateWindowExW(
            ex_style,
            PCWSTR(cls.as_ptr()),
            PCWSTR(to_wide("OpenClack").as_ptr()),
            WS_POPUP,
            0,
            0,
            320,
            240,
            None,
            None,
            hinst,
            None,
        )
        .map_err(|e| format!("CreateWindowExW pet: {e}"))?;

        let dpi = GetDpiForWindow(hwnd).max(96) as f64;
        let dpi_scale = dpi / 96.0;
        let width = (SCENE_W * settings.scale * dpi_scale).round() as i32;
        let height = (SCENE_H * settings.scale * dpi_scale).round() as i32;
        let (x, y) = if let Some(pos) = settings.position {
            (pos.x.round() as i32, pos.y.round() as i32)
        } else {
            default_origin(width, height, dpi_scale)
        };

        let pet = Self {
            hwnd,
            x,
            y,
            width,
            height,
            dpi_scale,
        };
        pet.apply_window_flags(settings, false);
        Ok(pet)
    }

    pub unsafe fn refresh_dpi(&mut self, scale: f64) {
        let dpi = GetDpiForWindow(self.hwnd).max(96) as f64;
        self.dpi_scale = dpi / 96.0;
        self.apply_scale(scale);
    }

    pub unsafe fn apply_scale(&mut self, scale: f64) {
        let new_w = (SCENE_W * scale * self.dpi_scale).round().max(120.0) as i32;
        let new_h = (SCENE_H * scale * self.dpi_scale).round().max(90.0) as i32;
        // Anchor bottom-center so the keyboard stays planted while resizing
        let old_cx = self.x + self.width / 2;
        let old_bottom = self.y + self.height;
        self.x = old_cx - new_w / 2;
        self.y = old_bottom - new_h;
        self.width = new_w;
        self.height = new_h;
    }

    pub unsafe fn apply_window_flags(&self, settings: &Settings, hidden_by_fullscreen: bool) {
        let mut ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
        ex |= WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
        if settings.click_through {
            ex |= WS_EX_TRANSPARENT.0;
        } else {
            ex &= !WS_EX_TRANSPARENT.0;
        }
        let _ = SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex as isize);

        let z = if settings.always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            self.hwnd,
            z,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );

        if settings.show_pet && !hidden_by_fullscreen {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        } else {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub unsafe fn recenter(&mut self, settings: &mut Settings) {
        let (x, y) = default_origin(self.width, self.height, self.dpi_scale);
        self.x = x;
        self.y = y;
        settings.position = Some(WindowPosition {
            x: x as f64,
            y: y as f64,
        });
        settings.show_pet = true;
        self.apply_window_flags(settings, false);
    }

    pub unsafe fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        let _ = SetWindowPos(
            self.hwnd,
            None,
            self.x,
            self.y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    pub unsafe fn screen_center(&self) -> (f64, f64) {
        let mut r = RECT::default();
        if GetWindowRect(self.hwnd, &mut r).is_ok() {
            (
                (r.left + r.right) as f64 * 0.5,
                (r.top + r.bottom) as f64 * 0.5,
            )
        } else {
            (
                self.x as f64 + self.width as f64 * 0.5,
                self.y as f64 + self.height as f64 * 0.5,
            )
        }
    }

    /// Composite the latest Direct2D frame onto the transparent desktop window via `UpdateLayeredWindow`.
    pub unsafe fn present(
        &self,
        renderer: &mut WinRenderer,
        anim: &AnimationState,
        settings: &Settings,
        catalog: &Catalog,
    ) {
        if let Ok(surf) =
            renderer.render_to_surface(self.width, self.height, anim, settings, catalog)
        {
            let dst_pt = POINT {
                x: self.x,
                y: self.y,
            };
            let size = SIZE {
                cx: surf.width,
                cy: surf.height,
            };
            let src_pt = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst_pt),
                Some(&size),
                surf.hdc,
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }
}

unsafe fn default_origin(w: i32, h: i32, dpi_scale: f64) -> (i32, i32) {
    let mut work = RECT::default();
    if SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut work as *mut RECT as *mut core::ffi::c_void),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    )
    .is_ok()
    {
        let pad_x = (36.0 * dpi_scale).round() as i32;
        let pad_y = (28.0 * dpi_scale).round() as i32;
        (work.right - w - pad_x, work.bottom - h - pad_y)
    } else {
        (900, 500)
    }
}
