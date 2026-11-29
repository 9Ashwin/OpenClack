//! Modern Windows 10/11 Fluent Settings window rendered with Direct2D + DirectWrite
//! (matching macOS Settings' card hierarchy, live companion preview, pill toggles, and sleek sliders)
//! combined with native Win32 EDIT / COMBOBOX controls for full IME, Ctrl+V, and dropdown accessibility.

use crate::{
    model::{
        CatTheme, Catalog, KeyboardStyle, KeyboardTheme, Rgb, Settings, SpriteLayout, MAX_SCALE,
        MIN_SCALE,
    },
    platform::to_wide,
    win::render::LayeredSurface,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F,
                    D2D_RECT_F, D2D_SIZE_U,
                },
                D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_ELLIPSE,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
                D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
                D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
            },
            DirectWrite::{
                DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
                DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_WRAP,
            },
            Dwm::{
                DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DWMWINDOWATTRIBUTE,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                BitBlt, CreateFontW, CreateSolidBrush, DeleteObject, InvalidateRect, SetBkColor,
                SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET, HBRUSH, HDC, HFONT,
                OPAQUE, OUT_DEFAULT_PRECIS, SRCCOPY,
            },
        },
        UI::{
            Controls::Dialogs::{
                GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
            },
            Controls::EM_SETCUEBANNER,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyIcon, DestroyWindow, GetClientRect, GetWindowRect,
                GetWindowTextLengthW, GetWindowTextW, LoadCursorW, RegisterClassW, SendMessageW,
                SetCursor, SetForegroundWindow, SetWindowPos, SetWindowTextW, ShowWindow,
                CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
                CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, HICON, HMENU, ICON_BIG, ICON_SMALL,
                IDC_ARROW, IDC_HAND, SWP_NOZORDER, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE,
                WM_SETFONT, WM_SETICON, WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD,
                WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
                WS_VSCROLL,
            },
        },
    },
};

pub const TAB_COUNT: usize = 4;
const WIN_W: f64 = 860.0;
const WIN_H: f64 = 654.0;
const SIDEBAR_W: f64 = 208.0;

// Native Win32 child control IDs (ONLY combos + URL edit!)
pub const CTRL_BREED: u16 = 2100;
pub const CTRL_URL_EDIT: u16 = 2101;
pub const CTRL_DUEL_TONE: u16 = 2102;
pub const CTRL_AUTO_ROTATE: u16 = 2103;
pub const CTRL_KB_STYLE: u16 = 2104;
pub const CTRL_KB_THEME: u16 = 2105;
pub const CTRL_KB_TONE: u16 = 2106;
pub const CTRL_MOUSE_TONE: u16 = 2107;

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsAction {
    SelectTab(usize),
    SelectPreset(usize),
    ImportUrl,
    OpenCodexSite,
    ImportLocalFile,
    OpenCustomDir,
    SetScale(f64),
    TogglePerspective,
    ToggleHandover,
    ToggleDuelVoice,
    PreviewDuel,
    ToggleReducedMotion,
    TogglePaused,
    ToggleKeyBubbles,
    ToggleKeyLabels,
    ToggleShowDesk,
    ToggleKbSound,
    PreviewKb,
    SetKbVolume(u8),
    ToggleMouseSound,
    PreviewMouse,
    SetMouseVolume(u8),
    ToggleShowPet,
    ToggleAlwaysOnTop,
    TogglePrivacy,
    ToggleClickThrough,
    RecenterPet,
    ToggleHideFullscreen,
    AddTargetApp,
    ClearTargetApps,
    ToggleLaunchAtLogin,
    ToggleAutoUpdate,
    CheckUpdates,
    InstallUpdate,
    SetLanguage(String),
    CopyDiagnostics,
    OpenRepo,
    QuitApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Scale,
    KbVolume,
    MouseVolume,
}

#[derive(Debug, Clone)]
struct HitZone {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    action: SettingsAction,
    slider: Option<SliderKind>,
}

impl HitZone {
    fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

struct CachedThumb {
    bitmap: ID2D1Bitmap,
    layout: SpriteLayout,
    width: u32,
    height: u32,
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    pub active_tab: usize,
    pub dpi_scale: f64,
    #[allow(dead_code)]
    d2d: ID2D1Factory,
    rt: ID2D1DCRenderTarget,
    dwrite: IDWriteFactory,
    text_formats: HashMap<(u32, u8, u8), IDWriteTextFormat>,
    app_icon_bmp: Option<ID2D1Bitmap>,
    thumbs: HashMap<PathBuf, CachedThumb>,
    font_ctrl: HFONT,
    white_brush: HBRUSH,
    win_icon: Option<HICON>,
    // Native Win32 child controls (EDIT + COMBOBOX only)
    breed_combo: HWND,
    url_edit: HWND,
    duel_tone_combo: HWND,
    auto_rotate_combo: HWND,
    kb_style_combo: HWND,
    kb_theme_combo: HWND,
    kb_tone_combo: HWND,
    mouse_tone_combo: HWND,
    // Dynamic UI state
    custom_status: String,
    hit_zones: Vec<HitZone>,
    hover_idx: Option<usize>,
    active_slider: Option<(SliderKind, f64, f64)>,
}

fn c_hex(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

fn d2d_rect(x: f64, y: f64, w: f64, h: f64) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as f32,
        top: y as f32,
        right: (x + w) as f32,
        bottom: (y + h) as f32,
    }
}

fn pt(x: f64, y: f64) -> D2D_POINT_2F {
    D2D_POINT_2F {
        x: x as f32,
        y: y as f32,
    }
}

impl SettingsWindow {
    pub unsafe fn new(
        wnd_proc: WNDPROC,
        settings: &Settings,
        catalog: &Catalog,
    ) -> Result<Self, String> {
        let en = settings.use_english();
        let hinst = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
            .map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let cls = to_wide("OpenClackFluentSettingsWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wnd_proc,
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let title = if en {
            "OpenClack Settings"
        } else {
            "OpenClack 设置"
        };
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls.as_ptr()),
            PCWSTR(to_wide(title).as_ptr()),
            style,
            140,
            80,
            WIN_W as i32,
            WIN_H as i32,
            None,
            None,
            hinst,
            None,
        )
        .map_err(|e| format!("CreateWindowExW settings: {e}"))?;

        // Windows 11 modern rounded corners + seamless soft caption color (harmless no-op on Win10)
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        );
        let caption_col: u32 = 0x00F7F5F4; // BGR for #F4F5F7
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(35), // DWMWA_CAPTION_COLOR
            &caption_col as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&caption_col) as u32,
        );
        let border_col: u32 = 0x00EBE6E4; // BGR for #E4E6EB
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(34), // DWMWA_BORDER_COLOR
            &border_col as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&border_col) as u32,
        );

        let win_icon = crate::win::tray::create_embedded_hicon();
        if let Some(ico) = win_icon {
            SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(ico.0 as isize),
            );
            SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(ico.0 as isize),
            );
        }

        let dpi = GetDpiForWindow(hwnd).max(96) as f64;
        let s = dpi / 96.0;
        let px = |v: f64| (v * s).round() as i32;

        // Compute outer window size so the client area is cleanly WIN_W x WIN_H logical px
        let mut client_rc = RECT::default();
        let mut win_rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut client_rc);
        let _ = GetWindowRect(hwnd, &mut win_rc);
        let nc_w = (win_rc.right - win_rc.left) - (client_rc.right - client_rc.left);
        let nc_h = (win_rc.bottom - win_rc.top) - (client_rc.bottom - client_rc.top);
        let _ = SetWindowPos(
            hwnd,
            None,
            px(140.0),
            px(70.0),
            px(WIN_W) + nc_w,
            px(WIN_H) + nc_h,
            SWP_NOZORDER,
        );

        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
            .map_err(|e| format!("D2D1CreateFactory(settings): {e}"))?;
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = d2d
            .CreateDCRenderTarget(&rt_props)
            .map_err(|e| format!("CreateDCRenderTarget(settings): {e}"))?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
            .map_err(|e| format!("DWriteCreateFactory(settings): {e}"))?;

        let app_icon_bmp =
            load_d2d_bitmap_from_bytes(&rt, include_bytes!("../../assets/app-icon.png"));

        let font_name = to_wide("Microsoft YaHei UI");
        let font_ctrl = CreateFontW(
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
        let white_brush = CreateSolidBrush(COLORREF(0x00FFFFFF));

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
                px(240.0),
                hwnd,
                HMENU(id as usize as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();
            SendMessageW(hctl, WM_SETFONT, WPARAM(font_ctrl.0 as usize), LPARAM(1));
            hctl
        };

        // Native child controls positioned cleanly inside their exact Direct2D card slots:
        let rx = SIDEBAR_W + 26.0;
        let rw = WIN_W - SIDEBAR_W - 52.0; // 600px
        let right_card_x = rx + 184.0;
        let right_card_w = rw - 184.0; // 416px

        // Tab 0 controls
        let breed_combo = mk_combo(right_card_x + right_card_w - 236.0, 96.0, 220.0, CTRL_BREED);
        let url_edit = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(to_wide("EDIT").as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            px(rx + 18.0),
            px(324.0),
            px(rw - 122.0),
            px(28.0),
            hwnd,
            HMENU(CTRL_URL_EDIT as usize as *mut _),
            hinst,
            None,
        )
        .unwrap_or_default();
        SendMessageW(
            url_edit,
            WM_SETFONT,
            WPARAM(font_ctrl.0 as usize),
            LPARAM(1),
        );
        let cue = to_wide(if en {
            "Paste codex-pets.net URL or pet ID (Ctrl+V)"
        } else {
            "粘贴 codex-pets.net 宠物链接或 ID（支持 Ctrl+V）"
        });
        SendMessageW(
            url_edit,
            EM_SETCUEBANNER,
            WPARAM(1),
            LPARAM(cue.as_ptr() as isize),
        );

        let duel_tone_combo = mk_combo(rx + rw - 324.0, 560.0, 184.0, CTRL_DUEL_TONE);
        let auto_rotate_combo = mk_combo(rx + 126.0, 602.0, 148.0, CTRL_AUTO_ROTATE);

        // Tab 1 controls
        let kb_style_combo = mk_combo(rx + rw - 236.0, 178.0, 218.0, CTRL_KB_STYLE);
        let kb_theme_combo = mk_combo(rx + rw - 236.0, 226.0, 218.0, CTRL_KB_THEME);
        let kb_tone_combo = mk_combo(rx + rw - 306.0, 424.0, 210.0, CTRL_KB_TONE);
        let mouse_tone_combo = mk_combo(rx + rw - 306.0, 536.0, 210.0, CTRL_MOUSE_TONE);

        let mut win = Self {
            hwnd,
            active_tab: 0,
            dpi_scale: s,
            d2d,
            rt,
            dwrite,
            text_formats: HashMap::new(),
            app_icon_bmp,
            thumbs: HashMap::new(),
            font_ctrl,
            white_brush,
            win_icon,
            breed_combo,
            url_edit,
            duel_tone_combo,
            auto_rotate_combo,
            kb_style_combo,
            kb_theme_combo,
            kb_tone_combo,
            mouse_tone_combo,
            custom_status: String::new(),
            hit_zones: Vec::new(),
            hover_idx: None,
            active_slider: None,
        };
        win.populate_static_combos(settings, catalog);
        win.sync_dynamic_state(settings, catalog);
        win.select_tab(0);
        Ok(win)
    }

    unsafe fn populate_static_combos(&self, settings: &Settings, catalog: &Catalog) {
        let en = settings.use_english();
        let fill = |combo: HWND, items: &[String], selected: usize| {
            SendMessageW(combo, CB_RESETCONTENT, WPARAM(0), LPARAM(0));
            for item in items {
                let w = to_wide(item);
                SendMessageW(combo, CB_ADDSTRING, WPARAM(0), LPARAM(w.as_ptr() as isize));
            }
            SendMessageW(combo, CB_SETCURSEL, WPARAM(selected), LPARAM(0));
        };

        let duel_items: Vec<String> = catalog
            .duel_tones
            .iter()
            .map(|o| o.display_label(en).to_string())
            .collect();
        let duel_sel = catalog
            .duel_tones
            .iter()
            .position(|o| o.id == settings.duel_tone)
            .unwrap_or(0);
        fill(self.duel_tone_combo, &duel_items, duel_sel);

        let rot_items: Vec<String> = if en {
            vec![
                "Off".into(),
                "Every 15 min".into(),
                "Every 30 min".into(),
                "Every 60 min".into(),
            ]
        } else {
            vec![
                "关闭".into(),
                "每 15 分钟".into(),
                "每 30 分钟".into(),
                "每 60 分钟".into(),
            ]
        };
        let rot_sel = match settings.auto_rotate_minutes {
            15 => 1,
            30 => 2,
            60 => 3,
            _ => 0,
        };
        fill(self.auto_rotate_combo, &rot_items, rot_sel);

        let style_items: Vec<String> = KeyboardStyle::ALL
            .iter()
            .map(|s| s.label(en).to_string())
            .collect();
        let style_sel = KeyboardStyle::ALL
            .iter()
            .position(|&s| s == settings.keyboard_style)
            .unwrap_or(0);
        fill(self.kb_style_combo, &style_items, style_sel);

        let theme_items: Vec<String> = KeyboardTheme::ALL
            .iter()
            .map(|t| t.label(en).to_string())
            .collect();
        let theme_sel = KeyboardTheme::ALL
            .iter()
            .position(|&t| t == settings.keyboard_theme)
            .unwrap_or(0);
        fill(self.kb_theme_combo, &theme_items, theme_sel);

        let kb_items: Vec<String> = catalog
            .keyboard_tones
            .iter()
            .map(|o| o.display_label(en).to_string())
            .collect();
        let kb_sel = catalog
            .keyboard_tones
            .iter()
            .position(|o| o.id == settings.keyboard_tone)
            .unwrap_or(0);
        fill(self.kb_tone_combo, &kb_items, kb_sel);

        let ms_items: Vec<String> = catalog
            .mouse_tones
            .iter()
            .map(|o| o.display_label(en).to_string())
            .collect();
        let ms_sel = catalog
            .mouse_tones
            .iter()
            .position(|o| o.id == settings.mouse_tone)
            .unwrap_or(0);
        fill(self.mouse_tone_combo, &ms_items, ms_sel);
    }

    pub unsafe fn sync_dynamic_state(&self, settings: &Settings, catalog: &Catalog) {
        let en = settings.use_english();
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
        self.request_repaint();
    }

    pub unsafe fn select_tab(&mut self, tab: usize) {
        self.active_tab = tab.min(TAB_COUNT - 1);
        self.hover_idx = None;
        self.active_slider = None;

        let t0 = if self.active_tab == 0 {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let t1 = if self.active_tab == 1 {
            SW_SHOW
        } else {
            SW_HIDE
        };
        for h in [
            self.breed_combo,
            self.url_edit,
            self.duel_tone_combo,
            self.auto_rotate_combo,
        ] {
            let _ = ShowWindow(h, t0);
        }
        for h in [
            self.kb_style_combo,
            self.kb_theme_combo,
            self.kb_tone_combo,
            self.mouse_tone_combo,
        ] {
            let _ = ShowWindow(h, t1);
        }
        self.request_repaint();
    }

    pub unsafe fn request_repaint(&self) {
        // Post WM_PAINT asynchronously so we never re-enter RefCell borrows synchronously.
        let _ = InvalidateRect(self.hwnd, None, false);
    }

    pub unsafe fn show_hwnd(hwnd: HWND) {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = InvalidateRect(hwnd, None, false);
    }

    pub fn url_edit_hwnd(&self) -> HWND {
        self.url_edit
    }

    pub unsafe fn show(&self) {
        Self::show_hwnd(self.hwnd);
    }

    pub unsafe fn hide(&self) {
        let _ = ShowWindow(self.hwnd, SW_HIDE);
    }

    pub unsafe fn set_custom_status(&mut self, msg: &str) {
        self.custom_status = msg.to_string();
        self.request_repaint();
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

    pub unsafe fn handle_ctlcolor(&self, hdc: HDC) -> LRESULT {
        SetBkMode(hdc, OPAQUE);
        SetBkColor(hdc, COLORREF(0x00FFFFFF));
        SetTextColor(hdc, COLORREF(0x001F2328));
        LRESULT(self.white_brush.0 as isize)
    }

    pub unsafe fn combo_index(hwnd: HWND) -> Option<usize> {
        let idx = SendMessageW(hwnd, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        (idx >= 0).then_some(idx as usize)
    }

    pub unsafe fn on_mouse_move(&mut self, client_x: i32, client_y: i32) -> Option<SettingsAction> {
        let lx = client_x as f64 / self.dpi_scale;
        let ly = client_y as f64 / self.dpi_scale;
        if let Some((kind, sx, sw)) = self.active_slider {
            return Some(slider_action(kind, ((lx - sx) / sw).clamp(0.0, 1.0)));
        }
        let next_hover = self.hit_zones.iter().position(|z| z.contains(lx, ly));
        if next_hover != self.hover_idx {
            self.hover_idx = next_hover;
            let _ = InvalidateRect(self.hwnd, None, false);
        }
        None
    }

    pub unsafe fn on_mouse_down(&mut self, client_x: i32, client_y: i32) -> Option<SettingsAction> {
        let lx = client_x as f64 / self.dpi_scale;
        let ly = client_y as f64 / self.dpi_scale;
        for zone in &self.hit_zones {
            if zone.contains(lx, ly) {
                if let Some(kind) = zone.slider {
                    self.active_slider = Some((kind, zone.x, zone.w));
                    SetCapture(self.hwnd);
                    return Some(slider_action(
                        kind,
                        ((lx - zone.x) / zone.w).clamp(0.0, 1.0),
                    ));
                }
                return Some(zone.action.clone());
            }
        }
        None
    }

    pub unsafe fn on_mouse_up(&mut self) {
        if self.active_slider.take().is_some() {
            let _ = ReleaseCapture();
        }
    }

    pub unsafe fn update_cursor(&self) -> bool {
        if self.hover_idx.is_some() || self.active_slider.is_some() {
            if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                SetCursor(cur);
                return true;
            }
        }
        false
    }

    /// Paint the complete anti-aliased Direct2D Fluent UI onto `dst_hdc` via offscreen DIB (zero flicker).
    pub unsafe fn paint(
        &mut self,
        dst_hdc: HDC,
        settings: &Settings,
        catalog: &Catalog,
        listener_ok: bool,
        update_status: &crate::updater::UpdateStatus,
    ) {
        let mut rc = RECT::default();
        if GetClientRect(self.hwnd, &mut rc).is_err() {
            return;
        }
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let Ok(surf) = LayeredSurface::new(w, h) else {
            return;
        };

        // Preload active companion sprite thumbnail if cached
        let active_cat = catalog.cat_by_id(&settings.breed).clone();
        let thumb_path = catalog.custom_image_path(&active_cat);
        if let Some(ref p) = thumb_path {
            self.ensure_thumb(p, active_cat.sprite_layout);
        }

        let bind_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        if self.rt.BindDC(surf.hdc, &bind_rc).is_err() {
            return;
        }

        self.hit_zones.clear();
        let s = self.dpi_scale as f32;
        let scale_mat = windows::Foundation::Numerics::Matrix3x2 {
            M11: s,
            M12: 0.0,
            M21: 0.0,
            M22: s,
            M31: 0.0,
            M32: 0.0,
        };

        self.rt.BeginDraw();
        self.rt.SetTransform(&scale_mat);
        self.rt.Clear(Some(&c_hex(0xF8F9FB, 1.0)));

        self.draw_sidebar(settings);
        match self.active_tab {
            0 => self.draw_tab_companion(settings, &active_cat, thumb_path.as_deref()),
            1 => self.draw_tab_input(settings, listener_ok),
            2 => self.draw_tab_window(settings),
            _ => self.draw_tab_about(settings, update_status),
        }

        if self.rt.EndDraw(None, None).is_err() {
            // Recreate Direct2D DC render target on GPU sleep/resume or driver reset
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            if let Ok(new_rt) = self.d2d.CreateDCRenderTarget(&rt_props) {
                self.rt = new_rt;
                self.thumbs.clear();
                self.app_icon_bmp = load_d2d_bitmap_from_bytes(
                    &self.rt,
                    include_bytes!("../../assets/app-icon.png"),
                );
                let _ = InvalidateRect(self.hwnd, None, false);
            }
            return;
        }
        let _ = BitBlt(dst_hdc, 0, 0, w, h, surf.hdc, 0, 0, SRCCOPY);
    }

    /// Capture an offscreen PNG screenshot of a live Settings HWND (call outside RefCell borrows!).
    pub unsafe fn capture_hwnd_png(hwnd: HWND, path: &Path) -> Result<(), String> {
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &mut rc).map_err(|e| format!("GetWindowRect: {e}"))?;
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let surf = LayeredSurface::new(w, h)?;
        let _ = windows::Win32::Storage::Xps::PrintWindow(
            hwnd,
            surf.hdc,
            windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2), // PW_RENDERFULLCONTENT
        );
        surf.save_png(path, Some(Rgb::from_hex(0xF4F5F7)))
    }

    unsafe fn ensure_thumb(&mut self, path: &Path, layout: SpriteLayout) {
        if self.thumbs.contains_key(path) {
            return;
        }
        let Ok(img) = image::open(path) else {
            return;
        };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return;
        }
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (src, dst) in rgba.as_raw().chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3] as f32 / 255.0;
            dst[0] = (src[2] as f32 * a).round() as u8;
            dst[1] = (src[1] as f32 * a).round() as u8;
            dst[2] = (src[0] as f32 * a).round() as u8;
            dst[3] = src[3];
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        if let Ok(bitmap) = self.rt.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            Some(bgra.as_ptr() as *const core::ffi::c_void),
            w * 4,
            &props,
        ) {
            self.thumbs.insert(
                path.to_path_buf(),
                CachedThumb {
                    bitmap,
                    layout,
                    width: w,
                    height: h,
                },
            );
        }
    }

    unsafe fn draw_sidebar(&mut self, settings: &Settings) {
        let en = settings.use_english();
        // Frosted cool-neutral sidebar surface + crisp 1px divider
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0xF3F4F6, 1.0), None) {
            self.rt
                .FillRectangle(&d2d_rect(0.0, 0.0, SIDEBAR_W, WIN_H), &b);
        }
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0xE2E5EC, 1.0), None) {
            self.rt
                .DrawLine(pt(SIDEBAR_W, 0.0), pt(SIDEBAR_W, WIN_H), &b, 1.0, None);
            self.rt.DrawLine(
                pt(16.0, WIN_H - 68.0),
                pt(SIDEBAR_W - 16.0, WIN_H - 68.0),
                &b,
                1.0,
                None,
            );
        }

        // Sunny sky-gold brand icon + title
        if let Some(ref bmp) = self.app_icon_bmp {
            self.rt.DrawBitmap(
                bmp,
                Some(&d2d_rect(18.0, 22.0, 38.0, 38.0)),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        self.draw_text(
            "OpenClack",
            66.0,
            22.0,
            128.0,
            22.0,
            15.0,
            2,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_text(
            if en {
                "Desktop Companion"
            } else {
                "原生键鼠同步桌宠"
            },
            66.0,
            43.0,
            128.0,
            18.0,
            11.0,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );

        let tabs = if en {
            [
                "Companion & Look",
                "Input & Sound",
                "Window & Privacy",
                "Preferences",
            ]
        } else {
            ["伙伴与外观", "键鼠与音效", "窗口与隐私", "偏好与关于"]
        };
        for (i, label) in tabs.iter().enumerate() {
            let y = 84.0 + i as f64 * 42.0;
            let idx = self.hit_zones.len();
            self.hit_zones.push(HitZone {
                x: 12.0,
                y,
                w: SIDEBAR_W - 24.0,
                h: 36.0,
                action: SettingsAction::SelectTab(i),
                slider: None,
            });
            let active = self.active_tab == i;
            let hovered = self.hover_idx == Some(idx);
            if active {
                self.fill_round_rect(
                    d2d_rect(12.0, y, SIDEBAR_W - 24.0, 36.0),
                    9.0,
                    Some(c_hex(0xFFFFFF, 1.0)),
                    Some((c_hex(0xD5D9E2, 1.0), 1.0)),
                );
                // Fluent left blue accent bar
                self.fill_round_rect(
                    d2d_rect(15.0, y + 9.0, 3.2, 18.0),
                    1.6,
                    Some(c_hex(0x2563EB, 1.0)),
                    None,
                );
            } else if hovered {
                self.fill_round_rect(
                    d2d_rect(12.0, y, SIDEBAR_W - 24.0, 36.0),
                    9.0,
                    Some(c_hex(0xE8EAEF, 1.0)),
                    None,
                );
            }
            self.draw_nav_icon(i, 28.0, y + 18.0, if active { 0x2563EB } else { 0x6B7280 });
            self.draw_text(
                label,
                46.0,
                y,
                SIDEBAR_W - 64.0,
                36.0,
                13.0,
                if active { 1 } else { 0 },
                0,
                if active {
                    c_hex(0x111827, 1.0)
                } else {
                    c_hex(0x4B5563, 1.0)
                },
            );
        }

        // Bottom footer: OpenClack + version + rounded power/quit button
        self.draw_text(
            "OpenClack",
            18.0,
            WIN_H - 54.0,
            110.0,
            20.0,
            12.5,
            2,
            0,
            c_hex(0x1F2937, 1.0),
        );
        self.draw_text(
            &format!("v{}", env!("CARGO_PKG_VERSION")),
            18.0,
            WIN_H - 35.0,
            90.0,
            16.0,
            11.0,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );
        let q_idx = self.hit_zones.len();
        self.hit_zones.push(HitZone {
            x: SIDEBAR_W - 48.0,
            y: WIN_H - 50.0,
            w: 32.0,
            h: 32.0,
            action: SettingsAction::QuitApp,
            slider: None,
        });
        let q_hov = self.hover_idx == Some(q_idx);
        self.fill_round_rect(
            d2d_rect(SIDEBAR_W - 48.0, WIN_H - 50.0, 32.0, 32.0),
            8.0,
            Some(c_hex(if q_hov { 0xE2E5EC } else { 0xE9ECEF }, 1.0)),
            Some((c_hex(0xD8DCE4, 1.0), 1.0)),
        );
        // Clean power symbol
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0x4B5563, 1.0), None) {
            let cx = SIDEBAR_W - 32.0;
            let cy = WIN_H - 34.0;
            let ell = D2D1_ELLIPSE {
                point: pt(cx, cy + 1.0),
                radiusX: 5.8,
                radiusY: 5.8,
            };
            self.rt.DrawEllipse(&ell, &b, 1.5, None);
            self.rt
                .DrawLine(pt(cx, cy - 6.5), pt(cx, cy - 0.5), &b, 1.7, None);
        }
    }

    unsafe fn draw_nav_icon(&self, idx: usize, cx: f64, cy: f64, hex: u32) {
        let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(hex, 1.0), None) else {
            return;
        };
        match idx {
            0 => {
                // Sparkle / Companion diamond
                self.rt
                    .DrawLine(pt(cx, cy - 6.0), pt(cx, cy + 6.0), &b, 1.5, None);
                self.rt
                    .DrawLine(pt(cx - 6.0, cy), pt(cx + 6.0, cy), &b, 1.5, None);
                let ell = D2D1_ELLIPSE {
                    point: pt(cx, cy),
                    radiusX: 2.6,
                    radiusY: 2.6,
                };
                self.rt.FillEllipse(&ell, &b);
            }
            1 => {
                // Keyboard icon
                self.fill_round_rect(
                    d2d_rect(cx - 7.5, cy - 5.0, 15.0, 10.0),
                    2.5,
                    None,
                    Some((c_hex(hex, 1.0), 1.4)),
                );
                self.rt.DrawLine(
                    pt(cx - 4.0, cy + 2.0),
                    pt(cx + 4.0, cy + 2.0),
                    &b,
                    1.4,
                    None,
                );
            }
            2 => {
                // Window / Privacy frame
                self.fill_round_rect(
                    d2d_rect(cx - 7.0, cy - 5.5, 14.0, 11.0),
                    2.5,
                    None,
                    Some((c_hex(hex, 1.0), 1.4)),
                );
                self.rt.DrawLine(
                    pt(cx - 6.5, cy - 1.5),
                    pt(cx + 6.5, cy - 1.5),
                    &b,
                    1.2,
                    None,
                );
            }
            _ => {
                // Gear / Preferences circle
                let outer = D2D1_ELLIPSE {
                    point: pt(cx, cy),
                    radiusX: 5.5,
                    radiusY: 5.5,
                };
                let inner = D2D1_ELLIPSE {
                    point: pt(cx, cy),
                    radiusX: 2.0,
                    radiusY: 2.0,
                };
                self.rt.DrawEllipse(&outer, &b, 1.5, None);
                self.rt.FillEllipse(&inner, &b);
            }
        }
    }

    unsafe fn draw_tab_companion(
        &mut self,
        settings: &Settings,
        active_cat: &CatTheme,
        thumb_path: Option<&Path>,
    ) {
        let en = settings.use_english();
        let rx = SIDEBAR_W + 26.0;
        let rw = WIN_W - SIDEBAR_W - 52.0;

        self.draw_page_header(
            rx,
            if en {
                "Companion & Look"
            } else {
                "伙伴与外观"
            },
            if en {
                "Switch realistic cats, import any Codex Pets character, and tune size & handover."
            } else {
                "切换写实猫咪、导入任意 Codex Pets 角色，并调整桌宠大小与换班动效。"
            },
        );

        // Top-Left Card: Live Companion Preview (exact macOS parity!)
        self.draw_card(rx, 80.0, 172.0, 194.0);
        let av_cx = rx + 86.0;
        let av_cy = 148.0;
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0xEEF0F4, 1.0), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(av_cx, av_cy),
                radiusX: 50.0,
                radiusY: 50.0,
            };
            self.rt.FillEllipse(&ell, &b);
        }
        if let Some(p) = thumb_path {
            if let Some(thumb) = self.thumbs.get(p) {
                let src = match thumb.layout {
                    SpriteLayout::CodexV2 => Some(D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: thumb.width as f32 / 8.0,
                        bottom: thumb.height as f32 / 11.0,
                    }),
                    SpriteLayout::CodexV1 => Some(D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: thumb.width as f32 / 8.0,
                        bottom: thumb.height as f32 / 9.0,
                    }),
                    _ => None,
                };
                self.rt.DrawBitmap(
                    &thumb.bitmap,
                    Some(&d2d_rect(av_cx - 46.0, av_cy - 50.0, 92.0, 100.0)),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    src.as_ref().map(|r| r as *const D2D_RECT_F),
                );
            }
        }
        self.draw_text(
            active_cat.display_name(en),
            rx + 8.0,
            214.0,
            156.0,
            22.0,
            13.0,
            2,
            1,
            c_hex(0x111827, 1.0),
        );
        let author_text = if active_cat.author.is_empty() {
            "OpenClack".to_string()
        } else {
            format!("by {}", active_cat.author)
        };
        self.draw_text(
            &author_text,
            rx + 8.0,
            236.0,
            156.0,
            18.0,
            11.0,
            0,
            1,
            c_hex(0x6B7280, 1.0),
        );

        // Top-Right Card: Companion Picker + 8 Preset Pill Chips
        let rcx = rx + 184.0;
        let rcw = rw - 184.0;
        self.draw_card(rcx, 80.0, rcw, 194.0);
        self.draw_text(
            if en {
                "Active Companion"
            } else {
                "当前伙伴"
            },
            rcx + 18.0,
            96.0,
            140.0,
            24.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_divider(rcx + 16.0, 134.0, rcw - 32.0);
        self.draw_text(
            if en {
                "Curated Realistic Cats"
            } else {
                "精选写实猫咪"
            },
            rcx + 18.0,
            144.0,
            240.0,
            18.0,
            11.5,
            0,
            0,
            c_hex(0x4B5563, 1.0),
        );

        let presets = CatTheme::predefined_cats();
        let chip_w = (rcw - 36.0 - 24.0) / 4.0;
        for (idx, cat) in presets.iter().enumerate() {
            let col = (idx % 4) as f64;
            let row = (idx / 4) as f64;
            let cx = rcx + 18.0 + col * (chip_w + 8.0);
            let cy = 168.0 + row * 36.0;
            let short = if en {
                cat.name_en.split(' ').next().unwrap_or(&cat.name_en)
            } else {
                cat.name.split(" · ").next().unwrap_or(&cat.name)
            };
            let is_active = settings.breed == cat.id;
            self.draw_chip(
                cx,
                cy,
                chip_w,
                28.0,
                short,
                is_active,
                SettingsAction::SelectPreset(idx),
            );
        }
        self.draw_text(
            if en {
                "All 8 realistic cats are built-in offline ready (no proxy required)"
            } else {
                "已内置全部 8 款写实猫咪，离线开箱即用，无需联网代理"
            },
            rcx + 18.0,
            244.0,
            rcw - 36.0,
            18.0,
            11.0,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );

        // Middle Card: Import More Companions
        self.draw_card(rx, 286.0, rw, 114.0);
        self.draw_text(
            if en {
                "Import More Companions"
            } else {
                "导入更多伙伴"
            },
            rx + 18.0,
            298.0,
            240.0,
            20.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_button(
            rx + rw - 94.0,
            324.0,
            76.0,
            28.0,
            if en { "Import" } else { "导入" },
            true,
            SettingsAction::ImportUrl,
        );
        self.draw_button(
            rx + 18.0,
            362.0,
            118.0,
            26.0,
            if en {
                "Browse Gallery ↗"
            } else {
                "浏览素材库 ↗"
            },
            false,
            SettingsAction::OpenCodexSite,
        );
        self.draw_button(
            rx + 144.0,
            362.0,
            100.0,
            26.0,
            if en {
                "Local File…"
            } else {
                "本地导入..."
            },
            false,
            SettingsAction::ImportLocalFile,
        );
        self.draw_button(
            rx + 252.0,
            362.0,
            90.0,
            26.0,
            if en { "Open Folder" } else { "素材目录" },
            false,
            SettingsAction::OpenCustomDir,
        );
        if !self.custom_status.is_empty() {
            let status_copy = self.custom_status.clone();
            self.draw_text(
                &status_copy,
                rx + 354.0,
                362.0,
                rw - 372.0,
                26.0,
                11.5,
                0,
                0,
                c_hex(0x2563EB, 1.0),
            );
        }

        // Bottom Card: Size & Handover Motion
        self.draw_text(
            if en {
                "SIZE & HANDOVER"
            } else {
                "大小与换班动效"
            },
            rx + 4.0,
            408.0,
            240.0,
            18.0,
            11.5,
            1,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_card(rx, 430.0, rw, 206.0);

        // Row 1: Pet Size slider
        self.draw_text(
            if en { "Pet Size" } else { "桌宠大小" },
            rx + 18.0,
            438.0,
            120.0,
            28.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        let scale_norm = ((settings.scale - MIN_SCALE) / (MAX_SCALE - MIN_SCALE)).clamp(0.0, 1.0);
        self.draw_slider(rx + rw - 246.0, 444.0, 174.0, scale_norm, SliderKind::Scale);
        self.draw_text(
            &format!("{:.0}%", settings.scale * 100.0),
            rx + rw - 62.0,
            438.0,
            44.0,
            28.0,
            12.5,
            0,
            2,
            c_hex(0x4B5563, 1.0),
        );

        self.draw_divider(rx + 16.0, 472.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            474.0,
            rw,
            if en {
                "Companion Perspective"
            } else {
                "伙伴视角翻转"
            },
            Some(if en {
                "Default user view (upright keyboard + right mouse); flip 180° to face companion."
            } else {
                "默认人的视角（正放键盘 + 右手鼠标）；开启后键鼠翻转 180° 朝向伙伴。"
            }),
            settings.cat_perspective,
            SettingsAction::TogglePerspective,
        );

        self.draw_divider(rx + 16.0, 516.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            518.0,
            rw,
            if en {
                "Shift Handover Animation"
            } else {
                "换班接力动画"
            },
            Some(if en {
                "Smooth duck-out & paw-wave greeting on switch (typing interrupts immediately)."
            } else {
                "切换伙伴时播放退场与探头挥爪打招呼动画（敲键可随时打断）。"
            }),
            settings.handover_animation,
            SettingsAction::ToggleHandover,
        );

        self.draw_divider(rx + 16.0, 554.0, rw - 32.0);
        // Row 4: Handover sound (combo + preview button + toggle)
        self.draw_text(
            if en { "Handover Sound" } else { "换班音效" },
            rx + 18.0,
            558.0,
            130.0,
            28.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_button(
            rx + rw - 132.0,
            560.0,
            54.0,
            24.0,
            if en { "Test" } else { "试听" },
            false,
            SettingsAction::PreviewDuel,
        );
        self.draw_toggle(
            rx + rw - 62.0,
            561.0,
            settings.duel_voice,
            SettingsAction::ToggleDuelVoice,
        );

        self.draw_divider(rx + 16.0, 596.0, rw - 32.0);
        // Row 5: Auto rotate + Reduced motion
        self.draw_text(
            if en { "Auto Rotate" } else { "定时轮岗" },
            rx + 18.0,
            600.0,
            100.0,
            26.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_text(
            if en { "Reduced Motion" } else { "减弱动效" },
            rx + rw - 156.0,
            600.0,
            84.0,
            26.0,
            13.0,
            0,
            2,
            c_hex(0x374151, 1.0),
        );
        self.draw_toggle(
            rx + rw - 62.0,
            602.0,
            settings.reduced_motion,
            SettingsAction::ToggleReducedMotion,
        );
    }

    unsafe fn draw_tab_input(&mut self, settings: &Settings, listener_ok: bool) {
        let en = settings.use_english();
        let rx = SIDEBAR_W + 26.0;
        let rw = WIN_W - SIDEBAR_W - 52.0;

        self.draw_page_header(
            rx,
            if en { "Input & Sound" } else { "键鼠与音效" },
            if en {
                "Customize keyboard style, companion-matched palette, key bubbles, and mechanical sound."
            } else {
                "自定义键盘款式与角色自适配配色、按键气泡，以及机械键盘与鼠标音效。"
            },
        );

        // Status Banner Card (matches macOS settings-input.png!)
        self.draw_card(rx, 80.0, rw, 54.0);
        self.draw_text(
            if en {
                "Global Input Sync"
            } else {
                "全局键鼠同步"
            },
            rx + 18.0,
            80.0,
            130.0,
            54.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        let (dot_hex, status_str) = if settings.paused {
            (0xF59E0B, if en { "Paused" } else { "已暂停" })
        } else if listener_ok {
            (
                0x22C55E,
                if en {
                    "Connected (Raw Input)"
                } else {
                    "已连接（Raw Input）"
                },
            )
        } else {
            (0xEF4444, if en { "Inactive" } else { "未启动" })
        };
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(dot_hex, 1.0), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(rx + 154.0, 107.0),
                radiusX: 4.5,
                radiusY: 4.5,
            };
            self.rt.FillEllipse(&ell, &b);
        }
        self.draw_text(
            status_str,
            rx + 166.0,
            80.0,
            220.0,
            54.0,
            12.5,
            1,
            0,
            c_hex(dot_hex, 1.0),
        );
        self.draw_text(
            if en { "Pause" } else { "暂停" },
            rx + rw - 118.0,
            80.0,
            46.0,
            54.0,
            12.5,
            0,
            2,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_toggle(
            rx + rw - 62.0,
            96.0,
            settings.paused,
            SettingsAction::TogglePaused,
        );

        // Card 1: Keyboard Appearance & Bubbles
        self.draw_text(
            if en {
                "KEYBOARD & INDICATORS"
            } else {
                "键盘外观与按键提示"
            },
            rx + 4.0,
            144.0,
            240.0,
            18.0,
            11.5,
            1,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_card(rx, 166.0, rw, 186.0);
        self.draw_text(
            if en { "Keyboard Style" } else { "键盘款式" },
            rx + 18.0,
            174.0,
            180.0,
            30.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_divider(rx + 16.0, 214.0, rw - 32.0);
        self.draw_text(
            if en {
                "Keyboard Palette"
            } else {
                "键盘配色"
            },
            rx + 18.0,
            220.0,
            180.0,
            20.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_text(
            if en {
                "Auto-matches your active companion's real colors."
            } else {
                "默认自动提取当前伙伴主色调，也可指定固定主题。"
            },
            rx + 18.0,
            240.0,
            320.0,
            16.0,
            11.0,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_divider(rx + 16.0, 266.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            270.0,
            rw,
            if en {
                "Floating Key Bubbles"
            } else {
                "按键浮动气泡"
            },
            None,
            settings.show_key_bubbles,
            SettingsAction::ToggleKeyBubbles,
        );
        self.draw_divider(rx + 16.0, 310.0, rw - 32.0);
        // Bottom row: Show Keyboard & Mouse (Pure Pet Mode toggle) + Keycap Legends cleanly side-by-side
        self.draw_text(
            if en {
                "Show Keyboard & Mouse"
            } else {
                "显示键鼠桌面"
            },
            rx + 18.0,
            318.0,
            190.0,
            26.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_toggle(
            rx + 220.0,
            320.0,
            settings.show_desk,
            SettingsAction::ToggleShowDesk,
        );
        self.draw_text(
            if en {
                "Keycap Legends"
            } else {
                "键盘键帽字符"
            },
            rx + rw - 210.0,
            318.0,
            138.0,
            26.0,
            13.0,
            1,
            2,
            c_hex(0x111827, 1.0),
        );
        self.draw_toggle(
            rx + rw - 62.0,
            320.0,
            settings.show_key_labels,
            SettingsAction::ToggleKeyLabels,
        );

        // Card 2: Tactile Audio Feedback
        self.draw_text(
            if en {
                "ACOUSTIC FEEDBACK"
            } else {
                "声效反馈"
            },
            rx + 4.0,
            362.0,
            240.0,
            18.0,
            11.5,
            1,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_card(rx, 384.0, rw, 250.0);
        self.draw_toggle_row(
            rx,
            386.0,
            rw,
            if en {
                "Mechanical Keyboard Sound"
            } else {
                "键盘敲击声"
            },
            None,
            settings.keyboard_sound,
            SettingsAction::ToggleKbSound,
        );
        self.draw_text(
            if en { "Switch Tone" } else { "轴体音色" },
            rx + 18.0,
            424.0,
            130.0,
            26.0,
            12.5,
            0,
            0,
            c_hex(0x374151, 1.0),
        );
        self.draw_button(
            rx + rw - 84.0,
            424.0,
            66.0,
            26.0,
            if en { "Preview" } else { "试听" },
            false,
            SettingsAction::PreviewKb,
        );
        self.draw_text(
            if en {
                "Keyboard Volume"
            } else {
                "键盘音量"
            },
            rx + 18.0,
            458.0,
            130.0,
            26.0,
            12.5,
            0,
            0,
            c_hex(0x374151, 1.0),
        );
        self.draw_slider(
            rx + rw - 246.0,
            464.0,
            174.0,
            settings.keyboard_volume as f64 / 100.0,
            SliderKind::KbVolume,
        );
        self.draw_text(
            &format!("{}%", settings.keyboard_volume),
            rx + rw - 62.0,
            458.0,
            44.0,
            26.0,
            12.5,
            0,
            2,
            c_hex(0x4B5563, 1.0),
        );

        self.draw_divider(rx + 16.0, 492.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            496.0,
            rw,
            if en {
                "Mouse Click Sound"
            } else {
                "鼠标点击声"
            },
            None,
            settings.mouse_sound,
            SettingsAction::ToggleMouseSound,
        );
        self.draw_text(
            if en {
                "Microswitch Tone"
            } else {
                "微动音色"
            },
            rx + 18.0,
            536.0,
            130.0,
            26.0,
            12.5,
            0,
            0,
            c_hex(0x374151, 1.0),
        );
        self.draw_button(
            rx + rw - 84.0,
            536.0,
            66.0,
            26.0,
            if en { "Preview" } else { "试听" },
            false,
            SettingsAction::PreviewMouse,
        );
        self.draw_text(
            if en { "Mouse Volume" } else { "鼠标音量" },
            rx + 18.0,
            568.0,
            130.0,
            26.0,
            12.5,
            0,
            0,
            c_hex(0x374151, 1.0),
        );
        self.draw_slider(
            rx + rw - 246.0,
            574.0,
            174.0,
            settings.mouse_volume as f64 / 100.0,
            SliderKind::MouseVolume,
        );
        self.draw_text(
            &format!("{}%", settings.mouse_volume),
            rx + rw - 62.0,
            568.0,
            44.0,
            26.0,
            12.5,
            0,
            2,
            c_hex(0x4B5563, 1.0),
        );
        self.draw_button(
            rx + 18.0,
            598.0,
            188.0,
            26.0,
            if en {
                "Open Sound Pack Folder"
            } else {
                "打开自定义音效目录"
            },
            false,
            SettingsAction::OpenCustomDir,
        );
    }

    unsafe fn draw_tab_window(&mut self, settings: &Settings) {
        let en = settings.use_english();
        let rx = SIDEBAR_W + 26.0;
        let rw = WIN_W - SIDEBAR_W - 52.0;

        self.draw_page_header(
            rx,
            if en { "Window & Privacy" } else { "窗口与隐私" },
            if en {
                "Control desktop layering, privacy protection, click-through, and fullscreen courtesy."
            } else {
                "管理桌宠窗口层级、隐私模式、完全穿透与全屏应用自动隐藏规则。"
            },
        );

        self.draw_card(rx, 80.0, rw, 232.0);
        self.draw_toggle_row(
            rx,
            84.0,
            rw,
            if en {
                "Show Desktop Pet"
            } else {
                "显示桌面伙伴"
            },
            None,
            settings.show_pet,
            SettingsAction::ToggleShowPet,
        );
        self.draw_divider(rx + 16.0, 126.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            130.0,
            rw,
            if en {
                "Always on Top"
            } else {
                "始终置顶（悬浮在其他窗口上方）"
            },
            None,
            settings.always_on_top,
            SettingsAction::ToggleAlwaysOnTop,
        );
        self.draw_divider(rx + 16.0, 172.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            176.0,
            rw,
            if en { "Privacy Mode" } else { "隐私模式" },
            Some(if en {
                "Hide exact key highlights and floating bubbles while keeping cat animations."
            } else {
                "仅保留猫咪陪伴动作，隐藏具体按键高亮与浮动气泡。"
            }),
            settings.privacy_mode,
            SettingsAction::TogglePrivacy,
        );
        self.draw_divider(rx + 16.0, 222.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            226.0,
            rw,
            if en {
                "Click-Through Mode"
            } else {
                "完全穿透模式"
            },
            Some(if en {
                "Clicks pass through to windows below; resets automatically on restart."
            } else {
                "鼠标操作直接穿透桌宠，可通过右下角系统托盘随时恢复，重启后自动复位。"
            }),
            settings.click_through,
            SettingsAction::ToggleClickThrough,
        );
        self.draw_button(
            rx + 18.0,
            276.0,
            138.0,
            26.0,
            if en {
                "Recenter Pet"
            } else {
                "重置桌宠位置"
            },
            false,
            SettingsAction::RecenterPet,
        );

        // Fullscreen courtesy card
        self.draw_text(
            if en {
                "FULLSCREEN COURTESY"
            } else {
                "全屏礼让"
            },
            rx + 4.0,
            326.0,
            240.0,
            18.0,
            11.5,
            1,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_card(rx, 348.0, rw, 152.0);
        self.draw_toggle_row(
            rx,
            354.0,
            rw,
            if en {
                "Auto-hide over fullscreen target apps"
            } else {
                "指定应用全屏时自动隐藏桌宠"
            },
            None,
            settings.hide_in_fullscreen,
            SettingsAction::ToggleHideFullscreen,
        );
        self.draw_divider(rx + 16.0, 398.0, rw - 32.0);
        let targets = if settings.fullscreen_targets.is_empty() {
            if en {
                "No target apps configured yet.".to_string()
            } else {
                "暂未添加指定全屏隐藏应用。".to_string()
            }
        } else {
            settings
                .fullscreen_targets
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        self.draw_text(
            &targets,
            rx + 18.0,
            408.0,
            rw - 36.0,
            36.0,
            12.0,
            0,
            0,
            c_hex(0x4B5563, 1.0),
        );
        self.draw_button(
            rx + 18.0,
            456.0,
            154.0,
            28.0,
            if en {
                "Add App (.exe)…"
            } else {
                "添加全屏应用 (.exe)..."
            },
            false,
            SettingsAction::AddTargetApp,
        );
        self.draw_button(
            rx + 182.0,
            456.0,
            96.0,
            28.0,
            if en { "Clear List" } else { "清空列表" },
            false,
            SettingsAction::ClearTargetApps,
        );
    }

    unsafe fn draw_tab_about(
        &mut self,
        settings: &Settings,
        update_status: &crate::updater::UpdateStatus,
    ) {
        let en = settings.use_english();
        let rx = SIDEBAR_W + 26.0;
        let rw = WIN_W - SIDEBAR_W - 52.0;

        self.draw_page_header(
            rx,
            if en {
                "Preferences & About"
            } else {
                "偏好与关于"
            },
            if en {
                "Startup preferences, automatic updates, display language, and project details."
            } else {
                "开机启动、自动检查更新、界面语言与开源说明。"
            },
        );

        // Card 1: Startup, Auto-Update & Language
        self.draw_card(rx, 80.0, rw, 152.0);
        self.draw_toggle_row(
            rx,
            84.0,
            rw,
            if en {
                "Launch at Windows Startup"
            } else {
                "开机自动启动"
            },
            Some(if en {
                "Registers under HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run."
            } else {
                "仅写入当前用户启动项，无需管理员权限。"
            }),
            settings.launch_at_login,
            SettingsAction::ToggleLaunchAtLogin,
        );
        self.draw_divider(rx + 16.0, 130.0, rw - 32.0);
        self.draw_toggle_row(
            rx,
            134.0,
            rw,
            if en {
                "Check for Updates Automatically"
            } else {
                "启动时自动检查更新"
            },
            None,
            settings.auto_check_updates,
            SettingsAction::ToggleAutoUpdate,
        );
        self.draw_divider(rx + 16.0, 178.0, rw - 32.0);
        self.draw_text(
            if en { "Language" } else { "界面语言" },
            rx + 18.0,
            188.0,
            120.0,
            28.0,
            13.0,
            1,
            0,
            c_hex(0x111827, 1.0),
        );
        let langs = [
            ("auto", if en { "System" } else { "跟随系统" }),
            ("zh", "简体中文"),
            ("en", "English"),
        ];
        for (i, (code, label)) in langs.iter().enumerate() {
            let active = settings.language == *code;
            self.draw_chip(
                rx + rw - 270.0 + i as f64 * 86.0,
                188.0,
                80.0,
                28.0,
                label,
                active,
                SettingsAction::SetLanguage((*code).to_string()),
            );
        }

        // Card 2: Software Update (1-click download & restart)
        self.draw_text(
            if en {
                "SOFTWARE UPDATE"
            } else {
                "软件更新"
            },
            rx + 4.0,
            242.0,
            200.0,
            18.0,
            11.5,
            1,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_card(rx, 264.0, rw, 94.0);
        let status_col = match update_status {
            crate::updater::UpdateStatus::Available(_) => 0x2563EB,
            crate::updater::UpdateStatus::UpToDate => 0x16A34A,
            crate::updater::UpdateStatus::Error(_) => 0xDC2626,
            _ => 0x374151,
        };
        let status_text = update_status.summary_text(en);
        self.draw_text(
            &status_text,
            rx + 18.0,
            276.0,
            rw - 36.0,
            22.0,
            12.5,
            1,
            0,
            c_hex(status_col, 1.0),
        );
        self.draw_button(
            rx + 18.0,
            312.0,
            116.0,
            28.0,
            if en { "Check Updates" } else { "检查更新" },
            false,
            SettingsAction::CheckUpdates,
        );
        if let Some(rel) = update_status.available_release() {
            let label = if en {
                format!("Update to v{} & Restart", rel.version)
            } else {
                format!("一键更新 v{} 并重启", rel.version)
            };
            self.draw_button(
                rx + 146.0,
                312.0,
                192.0,
                28.0,
                &label,
                true,
                SettingsAction::InstallUpdate,
            );
        }

        // Card 3: About
        self.draw_card(rx, 374.0, rw, 214.0);
        self.draw_text(
            &format!(
                "OpenClack v{} · Windows 10/11 Native (x64)",
                env!("CARGO_PKG_VERSION")
            ),
            rx + 18.0,
            392.0,
            rw - 36.0,
            24.0,
            14.5,
            2,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_text(
            if en {
                "100% Native Rust (Win32 + Direct2D + DirectWrite + WinMM + Raw Input). Zero Electron, zero WebView, strictly read-only in-memory input sync."
            } else {
                "100% 纯 Rust 原生打造（Win32 + Direct2D + DirectWrite + WinMM + Raw Input），零 Electron / 零 WebView，所有键鼠状态仅在内存中驱动动画，不落盘不上传。"
            },
            rx + 18.0,
            424.0,
            rw - 36.0,
            42.0,
            12.0,
            0,
            0,
            c_hex(0x4B5563, 1.0),
        );
        self.draw_text(
            if en {
                "Third-party assets: 8 bundled and online companion sprites originate from codex-pets.net (copyright remains with their respective creators)."
            } else {
                "第三方素材声明：内置 8 款及在线导入伙伴图集源自 codex-pets.net，版权归各原作者所有。"
            },
            rx + 18.0,
            472.0,
            rw - 36.0,
            44.0,
            11.5,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );
        self.draw_button(
            rx + 18.0,
            536.0,
            148.0,
            28.0,
            if en {
                "Copy Diagnostics"
            } else {
                "复制诊断信息"
            },
            false,
            SettingsAction::CopyDiagnostics,
        );
        self.draw_button(
            rx + 178.0,
            536.0,
            168.0,
            28.0,
            if en {
                "GitHub Repository ↗"
            } else {
                "GitHub 开源仓库 ↗"
            },
            true,
            SettingsAction::OpenRepo,
        );
    }

    unsafe fn draw_page_header(&mut self, rx: f64, title: &str, subtitle: &str) {
        self.draw_text(
            title,
            rx,
            20.0,
            420.0,
            28.0,
            20.0,
            2,
            0,
            c_hex(0x111827, 1.0),
        );
        self.draw_text(
            subtitle,
            rx,
            50.0,
            580.0,
            20.0,
            12.0,
            0,
            0,
            c_hex(0x6B7280, 1.0),
        );
    }

    unsafe fn draw_card(&self, x: f64, y: f64, w: f64, h: f64) {
        // Subtle 1px drop shadow + crisp white rounded card with hairline border
        self.fill_round_rect(
            d2d_rect(x, y + 1.5, w, h),
            12.0,
            Some(c_hex(0x000000, 0.03)),
            None,
        );
        self.fill_round_rect(
            d2d_rect(x, y, w, h),
            12.0,
            Some(c_hex(0xFFFFFF, 1.0)),
            Some((c_hex(0xE2E5EC, 1.0), 1.0)),
        );
    }

    unsafe fn draw_divider(&self, x: f64, y: f64, w: f64) {
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0xEFF1F5, 1.0), None) {
            self.rt.DrawLine(pt(x, y), pt(x + w, y), &b, 1.0, None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_toggle_row(
        &mut self,
        rx: f64,
        y: f64,
        rw: f64,
        title: &str,
        caption: Option<&str>,
        checked: bool,
        action: SettingsAction,
    ) {
        if let Some(sub) = caption {
            self.draw_text(
                title,
                rx + 18.0,
                y + 4.0,
                rw - 96.0,
                18.0,
                13.0,
                1,
                0,
                c_hex(0x111827, 1.0),
            );
            self.draw_text(
                sub,
                rx + 18.0,
                y + 22.0,
                rw - 96.0,
                16.0,
                11.0,
                0,
                0,
                c_hex(0x6B7280, 1.0),
            );
            self.draw_toggle(rx + rw - 62.0, y + 10.0, checked, action);
        } else {
            self.draw_text(
                title,
                rx + 18.0,
                y + 6.0,
                rw - 96.0,
                26.0,
                13.0,
                1,
                0,
                c_hex(0x111827, 1.0),
            );
            self.draw_toggle(rx + rw - 62.0, y + 8.0, checked, action);
        }
    }

    unsafe fn draw_toggle(&mut self, x: f64, y: f64, checked: bool, action: SettingsAction) {
        let idx = self.hit_zones.len();
        self.hit_zones.push(HitZone {
            x: x - 2.0,
            y: y - 2.0,
            w: 44.0,
            h: 26.0,
            action,
            slider: None,
        });
        let hov = self.hover_idx == Some(idx);
        let track_col = if checked {
            if hov {
                0x1D4ED8
            } else {
                0x2563EB
            }
        } else if hov {
            0xC4C9D4
        } else {
            0xD5D9E2
        };
        self.fill_round_rect(
            d2d_rect(x, y, 40.0, 22.0),
            11.0,
            Some(c_hex(track_col, 1.0)),
            None,
        );
        let knob_cx = if checked { x + 29.0 } else { x + 11.0 };
        let knob_cy = y + 11.0;
        if let Ok(b) = self.rt.CreateSolidColorBrush(&c_hex(0xFFFFFF, 1.0), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(knob_cx, knob_cy),
                radiusX: 8.5,
                radiusY: 8.5,
            };
            self.rt.FillEllipse(&ell, &b);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_chip(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        label: &str,
        active: bool,
        action: SettingsAction,
    ) {
        let idx = self.hit_zones.len();
        self.hit_zones.push(HitZone {
            x,
            y,
            w,
            h,
            action,
            slider: None,
        });
        let hov = self.hover_idx == Some(idx);
        let (fill, stroke, text) = if active {
            (0xEBF3FF, Some((c_hex(0x2563EB, 0.85), 1.2)), 0x1D4ED8)
        } else if hov {
            (0xE6E9EF, Some((c_hex(0xCFD5E0, 1.0), 1.0)), 0x111827)
        } else {
            (0xF1F3F6, None, 0x374151)
        };
        self.fill_round_rect(d2d_rect(x, y, w, h), 8.0, Some(c_hex(fill, 1.0)), stroke);
        self.draw_text(
            label,
            x + 2.0,
            y,
            w - 4.0,
            h,
            12.0,
            if active { 1 } else { 0 },
            1,
            c_hex(text, 1.0),
        );
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_button(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        label: &str,
        primary: bool,
        action: SettingsAction,
    ) {
        let idx = self.hit_zones.len();
        self.hit_zones.push(HitZone {
            x,
            y,
            w,
            h,
            action,
            slider: None,
        });
        let hov = self.hover_idx == Some(idx);
        let (fill, stroke, text) = if primary {
            (if hov { 0x1D4ED8 } else { 0x2563EB }, None, 0xFFFFFF)
        } else if hov {
            (0xE8EBF0, Some((c_hex(0xCBD0DC, 1.0), 1.0)), 0x111827)
        } else {
            (0xF3F4F6, Some((c_hex(0xDCE0E8, 1.0), 1.0)), 0x1F2937)
        };
        self.fill_round_rect(d2d_rect(x, y, w, h), 7.5, Some(c_hex(fill, 1.0)), stroke);
        self.draw_text(label, x + 4.0, y, w - 8.0, h, 12.0, 1, 1, c_hex(text, 1.0));
    }

    unsafe fn draw_slider(&mut self, x: f64, y: f64, w: f64, norm: f64, kind: SliderKind) {
        let norm = norm.clamp(0.0, 1.0);
        self.hit_zones.push(HitZone {
            x,
            y: y - 8.0,
            w,
            h: 22.0,
            action: slider_action(kind, norm),
            slider: Some(kind),
        });
        let cy = y + 8.0;
        // Inactive track
        self.fill_round_rect(
            d2d_rect(x, cy - 2.2, w, 4.4),
            2.2,
            Some(c_hex(0xDCE0E8, 1.0)),
            None,
        );
        // Active blue fill
        let fill_w = (w * norm).max(4.4);
        self.fill_round_rect(
            d2d_rect(x, cy - 2.2, fill_w, 4.4),
            2.2,
            Some(c_hex(0x2563EB, 1.0)),
            None,
        );
        // Crisp circular white thumb with soft border
        let tx = x + w * norm;
        if let Ok(sh) = self.rt.CreateSolidColorBrush(&c_hex(0x000000, 0.10), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(tx, cy + 1.0),
                radiusX: 8.5,
                radiusY: 8.5,
            };
            self.rt.FillEllipse(&ell, &sh);
        }
        if let Ok(wb) = self.rt.CreateSolidColorBrush(&c_hex(0xFFFFFF, 1.0), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(tx, cy),
                radiusX: 8.0,
                radiusY: 8.0,
            };
            self.rt.FillEllipse(&ell, &wb);
        }
        if let Ok(bd) = self.rt.CreateSolidColorBrush(&c_hex(0xCBD0DC, 1.0), None) {
            let ell = D2D1_ELLIPSE {
                point: pt(tx, cy),
                radiusX: 8.0,
                radiusY: 8.0,
            };
            self.rt.DrawEllipse(&ell, &bd, 1.0, None);
        }
    }

    unsafe fn fill_round_rect(
        &self,
        r: D2D_RECT_F,
        rad: f64,
        fill: Option<D2D1_COLOR_F>,
        stroke: Option<(D2D1_COLOR_F, f64)>,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: r,
            radiusX: rad as f32,
            radiusY: rad as f32,
        };
        if let Some(col) = fill {
            if let Ok(b) = self.rt.CreateSolidColorBrush(&col, None) {
                self.rt.FillRoundedRectangle(&rr, &b);
            }
        }
        if let Some((col, w)) = stroke {
            if let Ok(b) = self.rt.CreateSolidColorBrush(&col, None) {
                self.rt.DrawRoundedRectangle(&rr, &b, w as f32, None);
            }
        }
    }

    /// weight_idx: 0 = Normal, 1 = SemiBold, 2 = Bold; align_idx: 0 = Left, 1 = Center, 2 = Right
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_text(
        &mut self,
        text: &str,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        size: f64,
        weight_idx: u8,
        align_idx: u8,
        col: D2D1_COLOR_F,
    ) {
        let key = ((size * 10.0).round() as u32, weight_idx, align_idx);
        if !self.text_formats.contains_key(&key) {
            let font_name = to_wide("Microsoft YaHei UI");
            let locale = to_wide("zh-CN");
            let weight = match weight_idx {
                2 => DWRITE_FONT_WEIGHT_BOLD,
                1 => DWRITE_FONT_WEIGHT_SEMI_BOLD,
                _ => DWRITE_FONT_WEIGHT_NORMAL,
            };
            if let Ok(fmt) = self.dwrite.CreateTextFormat(
                PCWSTR(font_name.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32,
                PCWSTR(locale.as_ptr()),
            ) {
                let align = match align_idx {
                    1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                    2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                    _ => DWRITE_TEXT_ALIGNMENT_LEADING,
                };
                let _ = fmt.SetTextAlignment(align);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                self.text_formats.insert(key, fmt);
            }
        }
        let Some(fmt) = self.text_formats.get(&key) else {
            return;
        };
        let Ok(brush) = self.rt.CreateSolidColorBrush(&col, None) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let rect = d2d_rect(x, y, w, h);
        self.rt.DrawText(
            &wide,
            fmt,
            &rect,
            &brush,
            windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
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
            let _ = DeleteObject(self.font_ctrl);
            let _ = DeleteObject(self.white_brush);
            if let Some(ico) = self.win_icon.take() {
                let _ = DestroyIcon(ico);
            }
        }
    }
}

fn slider_action(kind: SliderKind, norm: f64) -> SettingsAction {
    let n = norm.clamp(0.0, 1.0);
    match kind {
        SliderKind::Scale => SettingsAction::SetScale(MIN_SCALE + n * (MAX_SCALE - MIN_SCALE)),
        SliderKind::KbVolume => SettingsAction::SetKbVolume((n * 100.0).round() as u8),
        SliderKind::MouseVolume => SettingsAction::SetMouseVolume((n * 100.0).round() as u8),
    }
}

unsafe fn load_d2d_bitmap_from_bytes(
    rt: &ID2D1DCRenderTarget,
    bytes: &[u8],
) -> Option<ID2D1Bitmap> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    for (src, dst) in rgba.as_raw().chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
        let a = src[3] as f32 / 255.0;
        dst[0] = (src[2] as f32 * a).round() as u8;
        dst[1] = (src[1] as f32 * a).round() as u8;
        dst[2] = (src[0] as f32 * a).round() as u8;
        dst[3] = src[3];
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    rt.CreateBitmap(
        D2D_SIZE_U {
            width: w,
            height: h,
        },
        Some(bgra.as_ptr() as *const core::ffi::c_void),
        w * 4,
        &props,
    )
    .ok()
}

/// Native Win32 file picker (`GetOpenFileNameW`) for importing pets or choosing fullscreen `.exe` apps.
pub unsafe fn pick_file(
    owner: HWND,
    title: &str,
    filter_pairs: &[(&str, &str)],
) -> Option<PathBuf> {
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
        Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..nul])))
    } else {
        None
    }
}
