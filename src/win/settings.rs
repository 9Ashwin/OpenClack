//! Native Windows 10/11 4-tab Settings window with full feature parity to macOS:
//! 1. Companion & Look (8 realistic cats, codex-pets.net URL/ID import, local import, scale, perspective, handover)
//! 2. Input & Sound (sync status, keyboard style/theme, labels/bubbles, switch & mouse acoustics + volume)
//! 3. Window & Privacy (floating/click-through/fullscreen auto-hide, recenter, privacy mode)
//! 4. Preferences & About (launch at login, language, diagnostics, GitHub & third-party asset notice)

use crate::{
    model::{CatTheme, Catalog, KeyboardStyle, KeyboardTheme, Settings, MAX_SCALE, MIN_SCALE},
    platform::to_wide,
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND},
            Gdi::{
                CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, FillRect, GetStockObject,
                LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor,
                CLEARTYPE_QUALITY, DEFAULT_CHARSET, DEFAULT_GUI_FONT, HBRUSH, HFONT,
                OUT_DEFAULT_PRECIS, PS_SOLID, TRANSPARENT,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW},
                TBM_SETPOS, TBM_SETRANGE, TBS_HORZ, TRACKBAR_CLASSW,
            },
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetClientRect, GetWindowTextLengthW,
                GetWindowTextW, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowTextW,
                ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON,
                CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
                CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, HMENU, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_SETFONT, WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD,
                WS_EX_CLIENTEDGE, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
                WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
};

const TBM_GETPOS: u32 = 0x0400;

pub const TAB_COUNT: usize = 4;

pub const CTRL_TAB_BASE: u16 = 3000;
pub const CTRL_BREED: u16 = 3101;
pub const CTRL_HANDOVER: u16 = 3102;
pub const CTRL_DUEL_VOICE: u16 = 3103;
pub const CTRL_DUEL_TONE: u16 = 3116;
pub const CTRL_DUEL_PREVIEW: u16 = 3117;
pub const CTRL_SCALE: u16 = 3104;
pub const CTRL_PERSPECTIVE: u16 = 3105;
pub const CTRL_AUTO_ROTATE: u16 = 3106;
pub const CTRL_REDUCED_MOTION: u16 = 3107;
pub const CTRL_LANGUAGE: u16 = 3108;
pub const CTRL_SHOW_PET: u16 = 3109;
pub const CTRL_HIDE_FULLSCREEN: u16 = 3110;
pub const CTRL_ADD_TARGET_APP: u16 = 3111;
pub const CTRL_CLEAR_TARGET_APPS: u16 = 3112;
pub const CTRL_ALWAYS_ON_TOP: u16 = 3113;
pub const CTRL_CLICK_THROUGH: u16 = 3114;
pub const CTRL_RECENTER: u16 = 3115;

pub const CTRL_PAUSED: u16 = 3201;
pub const CTRL_KEY_BUBBLES: u16 = 3202;
pub const CTRL_KEY_LABELS: u16 = 3203;
pub const CTRL_KB_SOUND: u16 = 3204;
pub const CTRL_KB_TONE: u16 = 3205;
pub const CTRL_KB_PREVIEW: u16 = 3206;
pub const CTRL_KB_VOLUME: u16 = 3207;
pub const CTRL_MOUSE_SOUND: u16 = 3208;
pub const CTRL_MOUSE_TONE: u16 = 3209;
pub const CTRL_MOUSE_PREVIEW: u16 = 3210;
pub const CTRL_MOUSE_VOLUME: u16 = 3211;
pub const CTRL_KB_STYLE: u16 = 3212;
pub const CTRL_KB_THEME: u16 = 3213;

pub const CTRL_IMPORT_FILE: u16 = 3301;
pub const CTRL_OPEN_CUSTOM_DIR: u16 = 3302;
pub const CTRL_IMPORT_URL: u16 = 3304;
pub const CTRL_OPEN_CODEX_SITE: u16 = 3306;
pub const CTRL_URL_EDIT: u16 = 3307;
pub const CTRL_PRESET_BASE: u16 = 3350;

pub const CTRL_PRIVACY_MODE: u16 = 3401;
pub const CTRL_LAUNCH_LOGIN: u16 = 3402;
pub const CTRL_COPY_DIAG: u16 = 3501;
pub const CTRL_OPEN_REPO: u16 = 3502;
pub const CTRL_QUIT_APP: u16 = 3599;

const WIN_W: f64 = 840.0;
const WIN_H: f64 = 660.0;
const SIDEBAR_W: f64 = 196.0;

pub struct SettingsWindow {
    pub hwnd: HWND,
    pub active_tab: usize,
    pub dpi_scale: f64,
    font_body: HFONT,
    font_bold: HFONT,
    font_title: HFONT,
    font_sub: HFONT,
    win_icon: Option<windows::Win32::UI::WindowsAndMessaging::HICON>,
    bg_brush: HBRUSH,
    sidebar_brush: HBRUSH,
    tab_buttons: Vec<HWND>,
    tab_titles: [String; TAB_COUNT],
    panes: [Vec<HWND>; TAB_COUNT],
    // Live-updated widgets
    pub breed_combo: HWND,
    pub scale_label: HWND,
    pub kb_vol_label: HWND,
    pub mouse_vol_label: HWND,
    pub url_edit: HWND,
    pub custom_status_label: HWND,
    pub targets_label: HWND,
    pub status_label: HWND,
    pub paused_chk: HWND,
    pub privacy_chk: HWND,
    pub show_pet_chk: HWND,
    pub click_through_chk: HWND,
}

impl SettingsWindow {
    pub unsafe fn new(
        wnd_proc: WNDPROC,
        settings: &Settings,
        catalog: &Catalog,
        listener_ok: bool,
    ) -> Result<Self, String> {
        let en = settings.use_english();
        let hinst = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let cls = to_wide("OpenClackSettingsWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wnd_proc,
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let title = if en {
            "OpenClack Settings"
        } else {
            "OpenClack 设置"
        };
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR(to_wide(title).as_ptr()),
            style,
            180,
            110,
            WIN_W as i32,
            WIN_H as i32,
            None,
            None,
            hinst,
            None,
        )
        .map_err(|e| format!("CreateWindowExW settings: {e}"))?;

        // Enable Windows 11 rounded corners when supported (harmless no-op on Windows 10)
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        );

        let win_icon = crate::win::tray::create_embedded_hicon();
        if let Some(ico) = win_icon {
            SendMessageW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::WM_SETICON,
                WPARAM(windows::Win32::UI::WindowsAndMessaging::ICON_BIG as usize),
                LPARAM(ico.0 as isize),
            );
            SendMessageW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::WM_SETICON,
                WPARAM(windows::Win32::UI::WindowsAndMessaging::ICON_SMALL as usize),
                LPARAM(ico.0 as isize),
            );
        }

        let dpi = GetDpiForWindow(hwnd).max(96) as f64;
        let s = dpi / 96.0;
        let px = |v: f64| (v * s).round() as i32;

        // Resize outer window cleanly for current DPI
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            None,
            px(160.0),
            px(90.0),
            px(WIN_W),
            px(WIN_H),
            windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
        );

        let font_name = to_wide("Microsoft YaHei UI");
        let font_body = CreateFontW(
            -px(13.0),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            PCWSTR(font_name.as_ptr()),
        );
        let font_bold = CreateFontW(
            -px(13.0),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            PCWSTR(font_name.as_ptr()),
        );
        let font_title = CreateFontW(
            -px(18.0),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            PCWSTR(font_name.as_ptr()),
        );
        let font_sub = CreateFontW(
            -px(11.5),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            PCWSTR(font_name.as_ptr()),
        );

        let bg_brush = CreateSolidBrush(COLORREF(0x00F8F7F5));
        let sidebar_brush = CreateSolidBrush(COLORREF(0x00F1EFEA));

        let mk_label = |text: &str, x: f64, y: f64, w: f64, h: f64, font: HFONT| -> HWND {
            let hctl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(to_wide("STATIC").as_ptr()),
                PCWSTR(to_wide(text).as_ptr()),
                WS_CHILD | WS_VISIBLE,
                px(x),
                px(y),
                px(w),
                px(h),
                hwnd,
                None,
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(hctl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            hctl
        };
        let mk_btn = |text: &str, x: f64, y: f64, w: f64, h: f64, id: u16| -> HWND {
            let hctl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(to_wide("BUTTON").as_ptr()),
                PCWSTR(to_wide(text).as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                px(x),
                px(y),
                px(w),
                px(h),
                hwnd,
                HMENU(id as usize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(hctl, WM_SETFONT, WPARAM(font_body.0 as usize), LPARAM(1));
            hctl
        };
        let mk_chk = |text: &str, x: f64, y: f64, w: f64, h: f64, checked: bool, id: u16| -> HWND {
            let hctl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(to_wide("BUTTON").as_ptr()),
                PCWSTR(to_wide(text).as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                px(x),
                px(y),
                px(w),
                px(h),
                hwnd,
                HMENU(id as usize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(hctl, WM_SETFONT, WPARAM(font_body.0 as usize), LPARAM(1));
            SendMessageW(
                hctl,
                BM_SETCHECK,
                WPARAM(if checked { 1 } else { 0 }),
                LPARAM(0),
            );
            hctl
        };
        let mk_combo = |x: f64, y: f64, w: f64, id: u16| -> HWND {
            let hctl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(to_wide("COMBOBOX").as_ptr()),
                PCWSTR::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | WS_VSCROLL
                    | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                px(x),
                px(y),
                px(w),
                px(220.0),
                hwnd,
                HMENU(id as usize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(hctl, WM_SETFONT, WPARAM(font_body.0 as usize), LPARAM(1));
            hctl
        };
        let mk_slider = |x: f64, y: f64, w: f64, min: i32, max: i32, val: i32, id: u16| -> HWND {
            let hctl = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                TRACKBAR_CLASSW,
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(TBS_HORZ),
                px(x),
                px(y),
                px(w),
                px(26.0),
                hwnd,
                HMENU(id as usize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            let range = ((max as usize) << 16) | (min as usize & 0xFFFF);
            SendMessageW(hctl, TBM_SETRANGE, WPARAM(1), LPARAM(range as isize));
            SendMessageW(hctl, TBM_SETPOS, WPARAM(1), LPARAM(val as isize));
            hctl
        };

        // ---- Left Sidebar ----
        let _ = mk_label("OpenClack", 58.0, 20.0, 128.0, 24.0, font_title);
        let _ = mk_label(
            if en {
                "Desktop Companion"
            } else {
                "原生键鼠同步桌宠"
            },
            58.0,
            46.0,
            128.0,
            18.0,
            font_sub,
        );
        let tab_names = if en {
            [
                "Companion & Look",
                "Input & Sound",
                "Window & Privacy",
                "Preferences",
            ]
        } else {
            ["伙伴与外观", "键鼠与音效", "窗口与隐私", "偏好与关于"]
        };
        let mut tab_buttons = Vec::new();
        for (i, name) in tab_names.iter().enumerate() {
            let b = mk_btn(
                name,
                14.0,
                84.0 + i as f64 * 40.0,
                168.0,
                32.0,
                CTRL_TAB_BASE + i as u16,
            );
            tab_buttons.push(b);
        }
        let _ = mk_label(
            &format!("v{}", env!("CARGO_PKG_VERSION")),
            18.0,
            WIN_H - 96.0,
            80.0,
            18.0,
            font_sub,
        );
        let _ = mk_btn(
            if en { "Quit" } else { "退出" },
            14.0,
            WIN_H - 72.0,
            168.0,
            28.0,
            CTRL_QUIT_APP,
        );

        let rx = SIDEBAR_W + 24.0;
        let rw = WIN_W - SIDEBAR_W - 56.0;

        // ---- Tab 0: Companion & Look ----
        let mut p0 = Vec::new();
        p0.push(mk_label(
            if en {
                "Companion & Look"
            } else {
                "伙伴与外观"
            },
            rx,
            18.0,
            rw,
            28.0,
            font_title,
        ));
        p0.push(mk_label(
            if en {
                "Current Companion"
            } else {
                "当前伙伴"
            },
            rx,
            58.0,
            140.0,
            22.0,
            font_body,
        ));
        let breed_combo = mk_combo(rx + 148.0, 54.0, rw - 148.0, CTRL_BREED);
        p0.push(breed_combo);

        p0.push(mk_label(
            if en {
                "Curated Realistic Cats (auto-downloads from codex-pets.net on first click)"
            } else {
                "精选写实猫咪（首次点击自动从 codex-pets.net 下载缓存）"
            },
            rx,
            92.0,
            rw,
            18.0,
            font_sub,
        ));
        let presets = CatTheme::predefined_cats();
        let short_zh = [
            "灰白长毛",
            "黑猫小黑",
            "金渐层",
            "狸花猫",
            "布偶猫",
            "大橘猫",
            "三花猫",
            "银渐层",
        ];
        let short_en = [
            "Tuxedo",
            "Black Cat",
            "Golden",
            "Tabby",
            "Ragdoll",
            "Orange",
            "Calico",
            "Silver",
        ];
        let btn_w = (rw - 24.0) / 4.0;
        for idx in 0..presets.len().min(8) {
            let col = (idx % 4) as f64;
            let row = (idx / 4) as f64;
            let label = if en { short_en[idx] } else { short_zh[idx] };
            p0.push(mk_btn(
                label,
                rx + col * (btn_w + 8.0),
                116.0 + row * 34.0,
                btn_w,
                28.0,
                CTRL_PRESET_BASE + idx as u16,
            ));
        }

        // Import row
        p0.push(mk_label(
            if en {
                "Import More Companions (paste codex-pets.net URL or pet ID)"
            } else {
                "导入更多伙伴（粘贴 codex-pets.net 宠物链接或 ID，支持 Ctrl+V）"
            },
            rx,
            196.0,
            rw,
            18.0,
            font_sub,
        ));
        let url_edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            PCWSTR(to_wide("EDIT").as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            px(rx),
            px(218.0),
            px(rw - 94.0),
            px(26.0),
            hwnd,
            HMENU(CTRL_URL_EDIT as usize as *mut _),
            hinst,
            None,
        )
        .unwrap_or_default();
        SendMessageW(
            url_edit,
            WM_SETFONT,
            WPARAM(font_body.0 as usize),
            LPARAM(1),
        );
        p0.push(url_edit);
        p0.push(mk_btn(
            if en { "Import" } else { "导入" },
            rx + rw - 86.0,
            218.0,
            86.0,
            26.0,
            CTRL_IMPORT_URL,
        ));
        p0.push(mk_btn(
            if en {
                "Browse Gallery ↗"
            } else {
                "浏览素材库 ↗"
            },
            rx,
            252.0,
            136.0,
            26.0,
            CTRL_OPEN_CODEX_SITE,
        ));
        p0.push(mk_btn(
            if en {
                "Local File…"
            } else {
                "本地导入..."
            },
            rx + 144.0,
            252.0,
            122.0,
            26.0,
            CTRL_IMPORT_FILE,
        ));
        p0.push(mk_btn(
            if en { "Open Folder" } else { "素材目录" },
            rx + 274.0,
            252.0,
            110.0,
            26.0,
            CTRL_OPEN_CUSTOM_DIR,
        ));
        let custom_status_label = mk_label("", rx, 284.0, rw, 18.0, font_sub);
        p0.push(custom_status_label);

        // Size & Perspective & Handover
        p0.push(mk_label(
            if en { "Pet Size" } else { "桌宠大小" },
            rx,
            316.0,
            110.0,
            22.0,
            font_body,
        ));
        let scale_label = mk_label(
            &format!("{:.0}%", settings.scale * 100.0),
            rx + rw - 56.0,
            316.0,
            56.0,
            22.0,
            font_body,
        );
        p0.push(scale_label);
        p0.push(mk_slider(
            rx + 116.0,
            314.0,
            rw - 180.0,
            (MIN_SCALE * 100.0) as i32,
            (MAX_SCALE * 100.0) as i32,
            (settings.scale * 100.0).round() as i32,
            CTRL_SCALE,
        ));

        p0.push(mk_chk(
            if en {
                "Companion Perspective (flip desk 180° toward companion; default is user view)"
            } else {
                "伙伴视角翻转（默认人的视角：正放键盘 + 右手鼠标；开启后翻转 180° 朝向伙伴）"
            },
            rx,
            352.0,
            rw,
            24.0,
            settings.cat_perspective,
            CTRL_PERSPECTIVE,
        ));
        p0.push(mk_chk(
            if en {
                "Shift Handover Animation (duck-out & paw-wave greeting; typing interrupts)"
            } else {
                "换班接力动画（旧伙伴退场 + 新伙伴探头挥爪打招呼，敲键可随时打断）"
            },
            rx,
            384.0,
            rw,
            24.0,
            settings.handover_animation,
            CTRL_HANDOVER,
        ));
        p0.push(mk_chk(
            if en {
                "Handover Sound Effect (cute CC0 meow for cats; chime for non-cat companions)"
            } else {
                "换班音效（猫咪伙伴默认呆萌喵叫，非猫角色自动切风铃）"
            },
            rx,
            416.0,
            rw,
            24.0,
            settings.duel_voice,
            CTRL_DUEL_VOICE,
        ));
        p0.push(mk_label(
            if en { "Handover Tone" } else { "换班音色" },
            rx,
            450.0,
            120.0,
            22.0,
            font_body,
        ));
        let duel_combo = mk_combo(rx + 126.0, 446.0, rw - 216.0, CTRL_DUEL_TONE);
        for (i, opt) in catalog.duel_tones.iter().enumerate() {
            let w = to_wide(opt.display_label(en));
            SendMessageW(
                duel_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if opt.id == settings.duel_tone {
                SendMessageW(duel_combo, CB_SETCURSEL, WPARAM(i), LPARAM(0));
            }
        }
        p0.push(duel_combo);
        p0.push(mk_btn(
            if en { "Test" } else { "试听" },
            rx + rw - 82.0,
            446.0,
            82.0,
            26.0,
            CTRL_DUEL_PREVIEW,
        ));

        p0.push(mk_label(
            if en {
                "Auto Shift Rotation"
            } else {
                "定时自动轮岗"
            },
            rx,
            486.0,
            140.0,
            22.0,
            font_body,
        ));
        let rot_combo = mk_combo(rx + 148.0, 482.0, 180.0, CTRL_AUTO_ROTATE);
        let rot_items = if en {
            ["Off", "Every 15 min", "Every 30 min", "Every 60 min"]
        } else {
            ["关闭", "每 15 分钟", "每 30 分钟", "每 60 分钟"]
        };
        for it in rot_items {
            let w = to_wide(it);
            SendMessageW(
                rot_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
        }
        let rot_idx = match settings.auto_rotate_minutes {
            15 => 1,
            30 => 2,
            60 => 3,
            _ => 0,
        };
        SendMessageW(rot_combo, CB_SETCURSEL, WPARAM(rot_idx), LPARAM(0));
        p0.push(rot_combo);

        p0.push(mk_chk(
            if en { "Reduced Motion" } else { "减弱动效" },
            rx,
            522.0,
            240.0,
            24.0,
            settings.reduced_motion,
            CTRL_REDUCED_MOTION,
        ));

        // ---- Tab 1: Input & Sound ----
        let mut p1 = Vec::new();
        p1.push(mk_label(
            if en {
                "Input & Sound"
            } else {
                "键鼠与音效"
            },
            rx,
            18.0,
            rw,
            28.0,
            font_title,
        ));
        let status_label = mk_label("", rx, 56.0, rw, 22.0, font_body);
        p1.push(status_label);
        let paused_chk = mk_chk(
            if en {
                "Pause Sync"
            } else {
                "暂停键鼠同步"
            },
            rx,
            84.0,
            220.0,
            24.0,
            settings.paused,
            CTRL_PAUSED,
        );
        p1.push(paused_chk);

        p1.push(mk_label(
            if en { "Keyboard Style" } else { "键盘款式" },
            rx,
            124.0,
            130.0,
            22.0,
            font_body,
        ));
        let style_combo = mk_combo(rx + 136.0, 120.0, rw - 136.0, CTRL_KB_STYLE);
        for (i, st) in KeyboardStyle::ALL.iter().enumerate() {
            let w = to_wide(st.label(en));
            SendMessageW(
                style_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if *st == settings.keyboard_style {
                SendMessageW(style_combo, CB_SETCURSEL, WPARAM(i), LPARAM(0));
            }
        }
        p1.push(style_combo);

        p1.push(mk_label(
            if en {
                "Keyboard Palette"
            } else {
                "键盘配色"
            },
            rx,
            160.0,
            130.0,
            22.0,
            font_body,
        ));
        let theme_combo = mk_combo(rx + 136.0, 156.0, rw - 136.0, CTRL_KB_THEME);
        for (i, th) in KeyboardTheme::ALL.iter().enumerate() {
            let w = to_wide(th.label(en));
            SendMessageW(
                theme_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if *th == settings.keyboard_theme {
                SendMessageW(theme_combo, CB_SETCURSEL, WPARAM(i), LPARAM(0));
            }
        }
        p1.push(theme_combo);

        p1.push(mk_chk(
            if en {
                "Show Keycap Legends"
            } else {
                "显示键帽字符"
            },
            rx,
            196.0,
            220.0,
            24.0,
            settings.show_key_labels,
            CTRL_KEY_LABELS,
        ));
        p1.push(mk_chk(
            if en {
                "Show Floating Key Bubbles"
            } else {
                "显示浮动按键气泡"
            },
            rx + 236.0,
            196.0,
            260.0,
            24.0,
            settings.show_key_bubbles,
            CTRL_KEY_BUBBLES,
        ));

        // Keyboard Audio
        p1.push(mk_chk(
            if en {
                "Keyboard Mechanical Sound"
            } else {
                "机械键盘音效"
            },
            rx,
            242.0,
            240.0,
            24.0,
            settings.keyboard_sound,
            CTRL_KB_SOUND,
        ));
        let kb_combo = mk_combo(rx, 272.0, rw - 92.0, CTRL_KB_TONE);
        for (i, opt) in catalog.keyboard_tones.iter().enumerate() {
            let w = to_wide(opt.display_label(en));
            SendMessageW(
                kb_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if opt.id == settings.keyboard_tone {
                SendMessageW(kb_combo, CB_SETCURSEL, WPARAM(i), LPARAM(0));
            }
        }
        p1.push(kb_combo);
        p1.push(mk_btn(
            if en { "Test" } else { "试听" },
            rx + rw - 82.0,
            272.0,
            82.0,
            26.0,
            CTRL_KB_PREVIEW,
        ));
        p1.push(mk_label(
            if en {
                "Keyboard Volume"
            } else {
                "键盘音量"
            },
            rx,
            310.0,
            110.0,
            22.0,
            font_body,
        ));
        let kb_vol_label = mk_label(
            &format!("{}%", settings.keyboard_volume),
            rx + rw - 52.0,
            310.0,
            52.0,
            22.0,
            font_body,
        );
        p1.push(kb_vol_label);
        p1.push(mk_slider(
            rx + 116.0,
            308.0,
            rw - 176.0,
            0,
            100,
            settings.keyboard_volume as i32,
            CTRL_KB_VOLUME,
        ));

        // Mouse Audio
        p1.push(mk_chk(
            if en {
                "Mouse Click Sound"
            } else {
                "鼠标微动音效"
            },
            rx,
            356.0,
            240.0,
            24.0,
            settings.mouse_sound,
            CTRL_MOUSE_SOUND,
        ));
        let ms_combo = mk_combo(rx, 386.0, rw - 92.0, CTRL_MOUSE_TONE);
        for (i, opt) in catalog.mouse_tones.iter().enumerate() {
            let w = to_wide(opt.display_label(en));
            SendMessageW(
                ms_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if opt.id == settings.mouse_tone {
                SendMessageW(ms_combo, CB_SETCURSEL, WPARAM(i), LPARAM(0));
            }
        }
        p1.push(ms_combo);
        p1.push(mk_btn(
            if en { "Test" } else { "试听" },
            rx + rw - 82.0,
            386.0,
            82.0,
            26.0,
            CTRL_MOUSE_PREVIEW,
        ));
        p1.push(mk_label(
            if en { "Mouse Volume" } else { "鼠标音量" },
            rx,
            424.0,
            110.0,
            22.0,
            font_body,
        ));
        let mouse_vol_label = mk_label(
            &format!("{}%", settings.mouse_volume),
            rx + rw - 52.0,
            424.0,
            52.0,
            22.0,
            font_body,
        );
        p1.push(mouse_vol_label);
        p1.push(mk_slider(
            rx + 116.0,
            422.0,
            rw - 176.0,
            0,
            100,
            settings.mouse_volume as i32,
            CTRL_MOUSE_VOLUME,
        ));
        p1.push(mk_btn(
            if en {
                "Open Sound & Extension Folder"
            } else {
                "打开扩展与音效目录"
            },
            rx,
            468.0,
            210.0,
            28.0,
            CTRL_OPEN_CUSTOM_DIR,
        ));

        // ---- Tab 2: Window & Privacy ----
        let mut p2 = Vec::new();
        p2.push(mk_label(
            if en {
                "Window & Privacy"
            } else {
                "窗口与隐私"
            },
            rx,
            18.0,
            rw,
            28.0,
            font_title,
        ));
        let show_pet_chk = mk_chk(
            if en {
                "Show Desktop Pet"
            } else {
                "显示桌宠窗口"
            },
            rx,
            60.0,
            260.0,
            24.0,
            settings.show_pet,
            CTRL_SHOW_PET,
        );
        p2.push(show_pet_chk);
        p2.push(mk_chk(
            if en {
                "Always on Top"
            } else {
                "窗口置顶悬浮"
            },
            rx,
            92.0,
            260.0,
            24.0,
            settings.always_on_top,
            CTRL_ALWAYS_ON_TOP,
        ));
        let click_through_chk = mk_chk(
            if en {
                "Click-Through (resets on restart so you can always drag it back)"
            } else {
                "鼠标完全穿透（重启后自动恢复，防止无法拖回）"
            },
            rx,
            124.0,
            rw,
            24.0,
            settings.click_through,
            CTRL_CLICK_THROUGH,
        );
        p2.push(click_through_chk);
        p2.push(mk_chk(
            if en {
                "Auto-Hide in Fullscreen Target Apps"
            } else {
                "指定应用全屏时自动隐藏"
            },
            rx,
            156.0,
            rw,
            24.0,
            settings.hide_in_fullscreen,
            CTRL_HIDE_FULLSCREEN,
        ));
        let targets_label = mk_label("", rx, 188.0, rw - 190.0, 22.0, font_sub);
        p2.push(targets_label);
        p2.push(mk_btn(
            if en { "Add .exe…" } else { "添加应用..." },
            rx + rw - 180.0,
            184.0,
            96.0,
            26.0,
            CTRL_ADD_TARGET_APP,
        ));
        p2.push(mk_btn(
            if en { "Clear" } else { "清空" },
            rx + rw - 76.0,
            184.0,
            76.0,
            26.0,
            CTRL_CLEAR_TARGET_APPS,
        ));
        p2.push(mk_btn(
            if en {
                "Reset Pet Position"
            } else {
                "重置桌宠到默认位置"
            },
            rx,
            226.0,
            180.0,
            28.0,
            CTRL_RECENTER,
        ));

        let privacy_chk = mk_chk(
            if en {
                "Privacy Mode (hide key highlights and floating bubbles; read-only Raw Input, zero logging)"
            } else {
                "隐私模式（隐藏键名高亮和浮动气泡；仅只读内存驱动动画，绝不记录或上传任何输入）"
            },
            rx,
            282.0,
            rw,
            28.0,
            settings.privacy_mode,
            CTRL_PRIVACY_MODE,
        );
        p2.push(privacy_chk);

        // ---- Tab 3: Preferences & About ----
        let mut p3 = Vec::new();
        p3.push(mk_label(
            if en {
                "Preferences & About"
            } else {
                "偏好与关于"
            },
            rx,
            18.0,
            rw,
            28.0,
            font_title,
        ));
        p3.push(mk_chk(
            if en {
                "Launch at Windows Startup"
            } else {
                "开机自动启动（写入当前用户启动项）"
            },
            rx,
            60.0,
            rw,
            24.0,
            settings.launch_at_login,
            CTRL_LAUNCH_LOGIN,
        ));
        p3.push(mk_label(
            if en { "Language" } else { "界面语言" },
            rx,
            98.0,
            120.0,
            22.0,
            font_body,
        ));
        let lang_combo = mk_combo(rx + 128.0, 94.0, 180.0, CTRL_LANGUAGE);
        for it in [
            if en { "Follow System" } else { "跟随系统" },
            "简体中文",
            "English",
        ] {
            let w = to_wide(it);
            SendMessageW(
                lang_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
        }
        let lang_idx = match settings.language.as_str() {
            "zh" => 1,
            "en" => 2,
            _ => 0,
        };
        SendMessageW(lang_combo, CB_SETCURSEL, WPARAM(lang_idx), LPARAM(0));
        p3.push(lang_combo);

        p3.push(mk_label(
            &format!("OpenClack {}", env!("CARGO_PKG_VERSION")),
            rx,
            154.0,
            rw,
            26.0,
            font_title,
        ));
        p3.push(mk_label(
            if en {
                "Pure Rust + native Win32 / Direct2D desktop companion. Zero Electron, zero telemetry, MIT open source."
            } else {
                "纯 Rust + 原生 Win32 / Direct2D 打造的轻量开源桌面伙伴。零 Electron 依赖，零数据上传，MIT 协议开源。"
            },
            rx,
            188.0,
            rw,
            40.0,
            font_body,
        ));
        p3.push(mk_label(
            if en {
                "Third-party assets: companion sprites are fetched on demand from codex-pets.net (copyright remains with their respective creators); built-in cat meow uses CC0 audio from Freesound."
            } else {
                "第三方素材声明：预设及在线伙伴图集按需从 codex-pets.net 加载，版权归各原作者所有，本软件不内置分发；内置猫咪音效来自 Freesound CC0 公共领域素材。"
            },
            rx,
            234.0,
            rw,
            46.0,
            font_sub,
        ));
        p3.push(mk_btn(
            if en {
                "Copy Diagnostics"
            } else {
                "复制诊断信息"
            },
            rx,
            296.0,
            150.0,
            28.0,
            CTRL_COPY_DIAG,
        ));
        p3.push(mk_btn(
            if en {
                "GitHub Repository ↗"
            } else {
                "GitHub 开源仓库 ↗"
            },
            rx + 162.0,
            296.0,
            170.0,
            28.0,
            CTRL_OPEN_REPO,
        ));

        let tab_titles: [String; TAB_COUNT] = [
            tab_names[0].to_string(),
            tab_names[1].to_string(),
            tab_names[2].to_string(),
            tab_names[3].to_string(),
        ];
        let mut win = Self {
            hwnd,
            active_tab: 0,
            dpi_scale: s,
            font_body,
            font_bold,
            font_title,
            font_sub,
            win_icon,
            bg_brush,
            sidebar_brush,
            tab_buttons,
            tab_titles,
            panes: [p0, p1, p2, p3],
            breed_combo,
            scale_label,
            kb_vol_label,
            mouse_vol_label,
            url_edit,
            custom_status_label,
            targets_label,
            status_label,
            paused_chk,
            privacy_chk,
            show_pet_chk,
            click_through_chk,
        };
        win.select_tab(0);
        win.sync_dynamic_state(settings, catalog, listener_ok);
        Ok(win)
    }

    pub unsafe fn select_tab(&mut self, tab: usize) {
        let idx = tab.min(TAB_COUNT - 1);
        self.active_tab = idx;
        for (i, &btn) in self.tab_buttons.iter().enumerate() {
            let label = if i == idx {
                format!("▸ {}", self.tab_titles[i])
            } else {
                self.tab_titles[i].clone()
            };
            let _ = SetWindowTextW(btn, PCWSTR(to_wide(&label).as_ptr()));
            let font = if i == idx {
                self.font_bold
            } else {
                self.font_body
            };
            SendMessageW(btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }
        for (i, controls) in self.panes.iter().enumerate() {
            let cmd = if i == idx { SW_SHOW } else { SW_HIDE };
            for &h in controls {
                let _ = ShowWindow(h, cmd);
            }
        }
        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
    }

    pub unsafe fn show(&self) {
        let _ = ShowWindow(self.hwnd, SW_SHOW);
        let _ = SetForegroundWindow(self.hwnd);
    }

    pub unsafe fn hide(&self) {
        let _ = ShowWindow(self.hwnd, SW_HIDE);
    }

    pub unsafe fn set_custom_status(&self, msg: &str) {
        let _ = SetWindowTextW(self.custom_status_label, PCWSTR(to_wide(msg).as_ptr()));
    }

    pub unsafe fn read_url_text(&self) -> String {
        let len = GetWindowTextLengthW(self.url_edit);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let got = GetWindowTextW(self.url_edit, &mut buf);
        String::from_utf16_lossy(&buf[..got as usize])
    }

    pub unsafe fn clear_url_text(&self) {
        let _ = SetWindowTextW(self.url_edit, PCWSTR(to_wide("").as_ptr()));
    }

    pub unsafe fn sync_dynamic_state(
        &self,
        settings: &Settings,
        catalog: &Catalog,
        listener_ok: bool,
    ) {
        let en = settings.use_english();

        // Repopulate companion dropdown
        SendMessageW(self.breed_combo, CB_RESETCONTENT, WPARAM(0), LPARAM(0));
        let mut sel = 0usize;
        for (i, cat) in catalog.cats.iter().enumerate() {
            let w = to_wide(cat.display_name(en));
            SendMessageW(
                self.breed_combo,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(w.as_ptr() as isize),
            );
            if cat.id == settings.breed {
                sel = i;
            }
        }
        SendMessageW(self.breed_combo, CB_SETCURSEL, WPARAM(sel), LPARAM(0));

        let _ = SetWindowTextW(
            self.scale_label,
            PCWSTR(to_wide(&format!("{:.0}%", settings.scale * 100.0)).as_ptr()),
        );
        let _ = SetWindowTextW(
            self.kb_vol_label,
            PCWSTR(to_wide(&format!("{}%", settings.keyboard_volume)).as_ptr()),
        );
        let _ = SetWindowTextW(
            self.mouse_vol_label,
            PCWSTR(to_wide(&format!("{}%", settings.mouse_volume)).as_ptr()),
        );

        let status = if settings.paused {
            if en {
                "Sync Status: Paused"
            } else {
                "同步状态：已暂停"
            }
        } else if listener_ok {
            if en {
                "Sync Status: Active (Windows Raw Input connected)"
            } else {
                "同步状态：已连接（Windows Raw Input 全局实时同步）"
            }
        } else if en {
            "Sync Status: Listener inactive"
        } else {
            "同步状态：监听未启动"
        };
        let _ = SetWindowTextW(self.status_label, PCWSTR(to_wide(status).as_ptr()));

        let targets = if settings.fullscreen_targets.is_empty() {
            if en {
                "No fullscreen target apps configured".to_string()
            } else {
                "暂未添加指定全屏隐藏应用".to_string()
            }
        } else {
            settings
                .fullscreen_targets
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let _ = SetWindowTextW(self.targets_label, PCWSTR(to_wide(&targets).as_ptr()));

        SendMessageW(
            self.paused_chk,
            BM_SETCHECK,
            WPARAM(usize::from(settings.paused)),
            LPARAM(0),
        );
        SendMessageW(
            self.privacy_chk,
            BM_SETCHECK,
            WPARAM(usize::from(settings.privacy_mode)),
            LPARAM(0),
        );
        SendMessageW(
            self.show_pet_chk,
            BM_SETCHECK,
            WPARAM(usize::from(settings.show_pet)),
            LPARAM(0),
        );
        SendMessageW(
            self.click_through_chk,
            BM_SETCHECK,
            WPARAM(usize::from(settings.click_through)),
            LPARAM(0),
        );
    }

    pub unsafe fn paint_background(&self, hdc: windows::Win32::Graphics::Gdi::HDC) {
        let mut rc = RECT::default();
        if GetClientRect(self.hwnd, &mut rc).is_ok() {
            let s = self.dpi_scale;
            let px = |v: f64| (v * s).round() as i32;
            let _ = FillRect(hdc, &rc, self.bg_brush);
            let sb_w = px(SIDEBAR_W);
            let sb = RECT {
                left: 0,
                top: 0,
                right: sb_w,
                bottom: rc.bottom,
            };
            let _ = FillRect(hdc, &sb, self.sidebar_brush);

            // Crisp sidebar divider line
            let div_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00E2E0DA));
            let old_pen = SelectObject(hdc, div_pen);
            let _ = MoveToEx(hdc, sb_w, 0, None);
            let _ = LineTo(hdc, sb_w, rc.bottom);

            // Sunny sky-gold OpenClack brand icon in sidebar header
            if let Some(ico) = self.win_icon {
                let _ = windows::Win32::UI::WindowsAndMessaging::DrawIconEx(
                    hdc,
                    px(16.0),
                    px(22.0),
                    ico,
                    px(34.0),
                    px(34.0),
                    0,
                    None,
                    windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
                );
            }

            // Rounded white cards grouping each tab's controls (matching macOS card hierarchy!)
            let card_brush = CreateSolidBrush(COLORREF(0x00FFFFFF));
            let old_brush = SelectObject(hdc, card_brush);
            let rx = SIDEBAR_W + 14.0;
            let rw = WIN_W - SIDEBAR_W - 36.0;
            let cards: &[(f64, f64)] = match self.active_tab {
                0 => &[(46.0, 140.0), (190.0, 114.0), (308.0, 246.0)],
                1 => &[(48.0, 180.0), (234.0, 270.0)],
                2 => &[(50.0, 214.0), (272.0, 50.0)],
                _ => &[(50.0, 82.0), (144.0, 192.0)],
            };
            for &(cy, ch) in cards {
                let _ = RoundRect(
                    hdc,
                    px(rx),
                    px(cy),
                    px(rx + rw),
                    px(cy + ch),
                    px(14.0),
                    px(14.0),
                );
            }
            let _ = SelectObject(hdc, old_brush);
            let _ = SelectObject(hdc, old_pen);
            let _ = DeleteObject(card_brush);
            let _ = DeleteObject(div_pen);
        }
    }

    /// Capture an offscreen PNG screenshot of this live Win32 Settings window (for CI visual QA).
    pub unsafe fn capture_png(&self, path: &std::path::Path) -> Result<(), String> {
        let mut rc = RECT::default();
        windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut rc)
            .map_err(|e| format!("GetWindowRect: {e}"))?;
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let surf = crate::win::render::LayeredSurface::new(w, h)?;
        let _ = windows::Win32::Storage::Xps::PrintWindow(
            self.hwnd,
            surf.hdc,
            windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2), // PW_RENDERFULLCONTENT
        );
        surf.save_png(path, Some(crate::model::Rgb::from_hex(0xF5F4F0)))
    }

    pub unsafe fn handle_ctlcolor(&self, hdc: windows::Win32::Graphics::Gdi::HDC) -> LRESULT {
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00242424));
        LRESULT(GetStockObject(windows::Win32::Graphics::Gdi::WHITE_BRUSH).0 as isize)
    }

    pub unsafe fn checkbox_checked(hwnd: HWND) -> bool {
        SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 != 0
    }

    pub unsafe fn combo_index(hwnd: HWND) -> Option<usize> {
        let idx = SendMessageW(hwnd, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if idx >= 0 {
            Some(idx as usize)
        } else {
            None
        }
    }

    pub unsafe fn slider_pos(hwnd: HWND) -> i32 {
        SendMessageW(hwnd, TBM_GETPOS, WPARAM(0), LPARAM(0)).0 as i32
    }

    pub unsafe fn destroy(&mut self) {
        if !self.hwnd.0.is_null() {
            let _ = DestroyWindow(self.hwnd);
            self.hwnd = HWND::default();
        }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.font_body);
            let _ = DeleteObject(self.font_bold);
            let _ = DeleteObject(self.font_title);
            let _ = DeleteObject(self.font_sub);
            let _ = DeleteObject(self.bg_brush);
            let _ = DeleteObject(self.sidebar_brush);
            if let Some(ico) = self.win_icon.take() {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(ico);
            }
            let _ = GetStockObject(DEFAULT_GUI_FONT);
        }
    }
}

/// Native Win32 file picker (`GetOpenFileNameW`) for importing pets or choosing fullscreen `.exe` apps.
pub unsafe fn pick_file(
    owner: HWND,
    title: &str,
    filter_pairs: &[(&str, &str)],
) -> Option<std::path::PathBuf> {
    let mut filter_w: Vec<u16> = Vec::new();
    for (desc, pat) in filter_pairs {
        filter_w.extend(desc.encode_utf16());
        filter_w.push(0);
        filter_w.extend(pat.encode_utf16());
        filter_w.push(0);
    }
    filter_w.push(0);

    let title_w = to_wide(title);
    let mut file_buf = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter_w.as_ptr()),
        lpstrFile: windows::core::PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if GetOpenFileNameW(&mut ofn).as_bool() {
        let nul = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        Some(std::path::PathBuf::from(String::from_utf16_lossy(
            &file_buf[..nul],
        )))
    } else {
        None
    }
}
