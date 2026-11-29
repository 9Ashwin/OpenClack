//! Windows system tray icon (`Shell_NotifyIconW`) + shared native Win32 context menu
//! used by both the taskbar tray and right-clicking the desktop pet.

use crate::{
    model::{Catalog, Settings},
    platform::to_wide,
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{HWND, POINT},
        Graphics::Gdi::{
            CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            DIB_RGB_COLORS, HBITMAP,
        },
        UI::{
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFYICONDATAW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu,
                GetCursorPos, SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_CHECKED,
                MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
                TPM_RIGHTBUTTON, WM_APP,
            },
        },
    },
};

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
pub const WM_OPEN_SETTINGS: u32 = WM_APP + 2;

pub const CMD_TOGGLE_SHOW: u16 = 1001;
pub const CMD_OPEN_SETTINGS: u16 = 1002;
pub const CMD_TOGGLE_PAUSE: u16 = 1003;
pub const CMD_TOGGLE_PRIVACY: u16 = 1004;
pub const CMD_TOGGLE_SHOW_DESK: u16 = 1010;
pub const CMD_INSTALL_UPDATE: u16 = 1011;
pub const CMD_TOGGLE_CLICK_THROUGH: u16 = 1005;
pub const CMD_RECENTER: u16 = 1006;
pub const CMD_COPY_DIAG: u16 = 1007;
pub const CMD_QUIT: u16 = 1008;
pub const CMD_BREED_BASE: u16 = 2000;

const TRAY_ICON_PNG: &[u8] = include_bytes!("../../assets/tray-icon.png");

/// Decode embedded `assets/tray-icon.png` into a crisp 32-bit RGBA Win32 `HICON`.
pub fn create_embedded_hicon() -> Option<HICON> {
    let img = image::load_from_memory(TRAY_ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbm_color: HBITMAP =
            CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if !bits.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (src, out) in img.as_raw().chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                out[0] = src[2]; // B
                out[1] = src[1]; // G
                out[2] = src[0]; // R
                out[3] = src[3]; // A
            }
        }
        let mask_bytes = vec![0u8; (w as usize).div_ceil(8) * h as usize];
        let hbm_mask = CreateBitmap(
            w as i32,
            h as i32,
            1,
            1,
            Some(mask_bytes.as_ptr() as *const _),
        );
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        icon
    }
}

pub struct TrayIcon {
    hwnd: HWND,
    icon: Option<HICON>,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let icon = create_embedded_hicon();
        let mut tray = Self {
            hwnd,
            icon,
            added: false,
        };
        tray.add("OpenClack");
        tray
    }

    fn make_nid(&self, tip: &str) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE
                | NIF_TIP
                | if self.icon.is_some() {
                    NIF_ICON
                } else {
                    Default::default()
                },
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: self.icon.unwrap_or_default(),
            ..Default::default()
        };
        let wide = to_wide(tip);
        let copy_len = wide.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&wide[..copy_len]);
        nid
    }

    fn add(&mut self, tip: &str) {
        let nid = self.make_nid(tip);
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                self.added = true;
            }
        }
    }

    pub fn set_tooltip(&self, tip: &str) {
        if !self.added {
            return;
        }
        let nid = self.make_nid(tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = self.make_nid("");
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if let Some(h) = self.icon.take() {
                let _ = DestroyIcon(h);
            }
        }
    }
}

/// Show the shared native popup menu at the current cursor position.
pub unsafe fn show_context_menu(
    hwnd: HWND,
    settings: &Settings,
    catalog: &Catalog,
    update_available: Option<&crate::updater::ReleaseInfo>,
) {
    let en = settings.use_english();
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    let add_str = |m, id: u16, title: &str, checked: bool| {
        let w = to_wide(title);
        let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(m, flags, id as usize, PCWSTR(w.as_ptr()));
    };

    if let Some(rel) = update_available {
        let title = if en {
            format!("✨ Update to v{} (Restart)", rel.version)
        } else {
            format!("✨ 发现新版本 v{} · 一键更新重启", rel.version)
        };
        add_str(menu, CMD_INSTALL_UPDATE, &title, false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    }

    add_str(
        menu,
        CMD_TOGGLE_SHOW,
        if en {
            if settings.show_pet {
                "Hide Pet"
            } else {
                "Show Pet"
            }
        } else {
            "显示 / 隐藏桌宠"
        },
        false,
    );
    add_str(
        menu,
        CMD_OPEN_SETTINGS,
        if en { "Settings…" } else { "设置..." },
        false,
    );

    if let Ok(sub) = CreatePopupMenu() {
        for (idx, cat) in catalog.cats.iter().enumerate() {
            add_str(
                sub,
                CMD_BREED_BASE + idx as u16,
                cat.display_name(en),
                cat.id == settings.breed,
            );
        }
        let sub_title = to_wide(if en {
            "Switch Companion"
        } else {
            "切换桌面伙伴"
        });
        let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(sub_title.as_ptr()));
    }

    add_str(
        menu,
        CMD_TOGGLE_PAUSE,
        if en {
            "Toggle Pause / Resume"
        } else {
            "切换暂停 / 恢复"
        },
        settings.paused,
    );
    add_str(
        menu,
        CMD_TOGGLE_SHOW_DESK,
        if en {
            "Pure Pet Mode (Hide Keyboard & Mouse)"
        } else {
            "纯桌宠模式（隐藏键鼠）"
        },
        !settings.show_desk,
    );
    add_str(
        menu,
        CMD_TOGGLE_PRIVACY,
        if en {
            "Toggle Privacy Mode"
        } else {
            "切换隐私模式"
        },
        settings.privacy_mode,
    );
    add_str(
        menu,
        CMD_TOGGLE_CLICK_THROUGH,
        if en {
            "Toggle Click-Through"
        } else {
            "切换完全穿透"
        },
        settings.click_through,
    );
    add_str(
        menu,
        CMD_RECENTER,
        if en {
            "Reset Pet Position"
        } else {
            "重置桌宠位置"
        },
        false,
    );
    add_str(
        menu,
        CMD_COPY_DIAG,
        if en {
            "Copy Diagnostics"
        } else {
            "复制诊断信息"
        },
        false,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    add_str(
        menu,
        CMD_QUIT,
        if en {
            "Quit OpenClack"
        } else {
            "退出 OpenClack"
        },
        false,
    );

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
}
