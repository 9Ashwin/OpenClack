//! Native Windows 10/11 application lifecycle: Per-Monitor V2 DPI, single-instance guard,
//! 60fps animation timer (with calm ~4fps idle throttling), background Codex Pets downloads,
//! tray & desktop pet context menu dispatch, and 4-tab Settings coordination.

mod pet_window;
mod render;
mod settings;
mod tray;

use crate::{
    animation::AnimationState,
    audio::AudioEngine,
    model::{
        self, app_support_dir, ensure_extension_dirs, settings_path, CatTheme, Catalog,
        KeyboardStyle, KeyboardTheme, Settings, TargetApp, WindowPosition, REPO_URL,
    },
    platform::{self, to_wide, InputEvent, InputListener},
};
use pet_window::PetWindow;
use render::WinRenderer;
use settings::{SettingsAction, SettingsWindow};
use std::{
    cell::RefCell,
    collections::HashSet,
    sync::mpsc::{self, Receiver, Sender},
    time::Instant,
};
use tray::TrayIcon;
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, HDC, PAINTSTRUCT},
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            Threading::CreateMutexW,
        },
        UI::{
            Controls::{
                InitCommonControlsEx, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX,
            },
            HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
            Input::KeyboardAndMouse::{GetFocus, ReleaseCapture, SetCapture, VK_RETURN},
            WindowsAndMessaging::{
                DefWindowProcW, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
                IsDialogMessageW, KillTimer, PostMessageW, PostQuitMessage, SetTimer,
                TranslateMessage, CBN_SELCHANGE, MSG, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT,
                WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
                WM_KEYDOWN, WM_KEYLAST, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MOUSEMOVE, WM_PAINT, WM_PRINTCLIENT, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER,
            },
        },
    },
};

const TIMER_TICK_ID: usize = 1;

struct DownloadResult {
    pet_id: String,
    activate_after: bool,
    outcome: Result<String, String>,
}

enum UpdateEvent {
    Checked(Result<Option<crate::updater::ReleaseInfo>, String>),
    InstallReady(Result<(), String>),
}

struct AppState {
    settings: Settings,
    catalog: Catalog,
    anim: AnimationState,
    audio: AudioEngine,
    renderer: WinRenderer,
    pet: PetWindow,
    #[allow(dead_code)]
    tray: TrayIcon,
    settings_window: Option<SettingsWindow>,
    listener: Option<InputListener>,
    rx: Receiver<InputEvent>,
    download_tx: Sender<DownloadResult>,
    download_rx: Receiver<DownloadResult>,
    downloading: HashSet<String>,
    update_tx: Sender<UpdateEvent>,
    update_rx: Receiver<UpdateEvent>,
    update_status: crate::updater::UpdateStatus,
    dragging: bool,
    drag_offset_x: i32,
    drag_offset_y: i32,
    last_tick: Instant,
    last_slow_poll: Instant,
    last_rotate: Instant,
    idle_frame_counter: u8,
    hidden_by_fullscreen: bool,
    needs_present: bool,
    last_download_error: String,
}

struct PreviewSettingsCtx {
    win: SettingsWindow,
    settings: Settings,
    catalog: Catalog,
    update_status: crate::updater::UpdateStatus,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static PREVIEW_CTX: RefCell<Option<PreviewSettingsCtx>> = const { RefCell::new(None) };
}

fn with_preview<R>(f: impl FnOnce(&mut PreviewSettingsCtx) -> R) -> Option<R> {
    PREVIEW_CTX.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            guard.as_mut().map(f)
        } else {
            None
        }
    })
}

fn with_state<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            guard.as_mut().map(f)
        } else {
            None
        }
    })
}

impl AppState {
    fn save_settings(&self) {
        let _ = self.settings.save_to(&settings_path());
    }

    unsafe fn set_custom_status(&mut self, msg: &str) {
        if let Some(w) = self.settings_window.as_mut() {
            w.set_custom_status(msg);
        }
    }

    unsafe fn spawn_codex_download(&mut self, input: &str, activate_after: bool) {
        let pet_id = match model::parse_codex_pet_id(input) {
            Ok(id) => id,
            Err(err) => {
                self.set_custom_status(&err);
                return;
            }
        };
        if !self.downloading.insert(pet_id.clone()) {
            return;
        }
        let en = self.settings.use_english();
        if activate_after {
            let msg = if en {
                format!("Downloading {pet_id} from codex-pets.net…")
            } else {
                format!("正在从 codex-pets.net 下载 {pet_id}…")
            };
            self.set_custom_status(&msg);
        }
        let tx = self.download_tx.clone();
        let raw = input.to_string();
        std::thread::spawn(move || {
            let outcome = model::import_codex_pet_from_input(&raw).map(|theme| theme.name);
            let _ = tx.send(DownloadResult {
                pet_id,
                activate_after,
                outcome,
            });
        });
    }

    unsafe fn spawn_update_check(&mut self, silent: bool) {
        if self.update_status.is_busy() {
            return;
        }
        if !silent {
            self.update_status = crate::updater::UpdateStatus::Checking;
            if let Some(w) = &self.settings_window {
                w.request_repaint();
            }
        }
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let res = crate::updater::check_latest_release();
            let _ = tx.send(UpdateEvent::Checked(res));
        });
    }

    unsafe fn spawn_update_install(&mut self) {
        let Some(release) = self.update_status.available_release().cloned() else {
            return;
        };
        if self.update_status.is_busy() {
            return;
        }
        self.update_status = crate::updater::UpdateStatus::Downloading(release.version.clone());
        if let Some(w) = &self.settings_window {
            w.request_repaint();
        }
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let res = crate::updater::download_and_install_update(&release);
            let _ = tx.send(UpdateEvent::InstallReady(res));
        });
    }

    unsafe fn select_breed(&mut self, breed_id: &str) {
        let cat = self.catalog.cat_by_id(breed_id).clone();
        let has_local_sprite = self.catalog.custom_image_path(&cat).is_some();

        if !has_local_sprite && cat.source_url.contains("codex-pets.net") {
            let target_id = cat.id.clone();
            self.settings.breed = target_id.clone();
            self.save_settings();
            if let Some(w) = &self.settings_window {
                w.sync_dynamic_state(&self.settings, &self.catalog);
            }
            self.spawn_codex_download(&target_id, true);
            self.needs_present = true;
            return;
        }

        if self.settings.breed == breed_id
            && self.anim.active_breed == breed_id
            && self.anim.handover.is_none()
        {
            return;
        }
        let current_has_sprite = self
            .catalog
            .custom_image_path(self.catalog.cat_by_id(&self.anim.active_breed))
            .is_some();
        let animate = self.settings.handover_animation && current_has_sprite;
        self.settings.breed = breed_id.to_string();
        self.anim.request_breed_change(breed_id, animate);
        self.save_settings();
        if let Some(w) = &self.settings_window {
            w.sync_dynamic_state(&self.settings, &self.catalog);
        }
        self.needs_present = true;
    }

    unsafe fn reload_catalog(&mut self) {
        self.catalog = Catalog::load(&app_support_dir());
        self.audio.reload(&self.catalog);
        self.renderer.clear_sprites();
        if let Some(w) = &self.settings_window {
            w.sync_dynamic_state(&self.settings, &self.catalog);
        }
        self.needs_present = true;
    }

    unsafe fn ensure_settings_window(&mut self, tab: Option<usize>) -> Option<HWND> {
        if self.settings_window.is_none() {
            if let Ok(win) =
                SettingsWindow::new(Some(settings_wnd_proc), &self.settings, &self.catalog)
            {
                self.settings_window = Some(win);
            }
        }
        if let Some(win) = self.settings_window.as_mut() {
            if let Some(t) = tab {
                win.select_tab(t);
            }
            win.sync_dynamic_state(&self.settings, &self.catalog);
            Some(win.hwnd)
        } else {
            None
        }
    }

    fn copy_diagnostics(&self) {
        let diag = format!(
            "OpenClack {}\nOS: Windows\nRawInputConnected: {}\nBreed: {}\nScale: {:.0}%\nPerspective: {}\nCatsLoaded: {}\nPaused: {}\nPrivacyMode: {}\nLastDownloadError: {}",
            env!("CARGO_PKG_VERSION"),
            self.listener.is_some(),
            self.settings.breed,
            self.settings.scale * 100.0,
            if self.settings.cat_perspective { "companion" } else { "user" },
            self.catalog.cats.len(),
            self.settings.paused,
            self.settings.privacy_mode,
            if self.last_download_error.is_empty() {
                "none"
            } else {
                &self.last_download_error
            },
        );
        platform::copy_to_clipboard(&diag);
    }

    unsafe fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;

        while let Ok(ev) = self.rx.try_recv() {
            if self.settings.paused {
                continue;
            }
            match ev {
                InputEvent::KeyDown {
                    keycode,
                    autorepeat,
                } => {
                    self.anim.on_key_down(
                        keycode,
                        self.settings.privacy_mode,
                        self.settings.show_key_bubbles,
                    );
                    if !autorepeat && self.settings.keyboard_sound {
                        self.audio.play_keyboard(
                            &self.settings.keyboard_tone,
                            self.settings.keyboard_volume,
                        );
                    }
                }
                InputEvent::MouseMove { x, y } => {
                    let center = self.pet.screen_center();
                    self.anim.on_mouse_move(x, y, Some(center));
                }
                InputEvent::MouseClick { button } => {
                    self.anim.on_mouse_click(
                        button,
                        self.settings.privacy_mode,
                        self.settings.show_key_bubbles,
                    );
                    if self.settings.mouse_sound {
                        self.audio
                            .play_mouse(&self.settings.mouse_tone, self.settings.mouse_volume);
                    }
                }
                InputEvent::TapDisabled => {}
            }
        }

        let mut downloaded_any = false;
        while let Ok(res) = self.download_rx.try_recv() {
            self.downloading.remove(&res.pet_id);
            match res.outcome {
                Ok(name) => {
                    self.last_download_error.clear();
                    downloaded_any = true;
                    self.reload_catalog();
                    let en = self.settings.use_english();
                    if res.activate_after || self.settings.breed == res.pet_id {
                        self.select_breed(&res.pet_id);
                        let msg = if en {
                            format!("Ready: {name}")
                        } else {
                            format!("已就绪并切换：{name}")
                        };
                        self.set_custom_status(&msg);
                    }
                }
                Err(err) => {
                    self.last_download_error = format!("{}: {err}", res.pet_id);
                    if res.activate_after {
                        self.set_custom_status(&err);
                    }
                }
            }
        }

        while let Ok(ev) = self.update_rx.try_recv() {
            match ev {
                UpdateEvent::Checked(Ok(Some(release))) => {
                    let tip = format!("OpenClack (新版本 v{} 可用)", release.version);
                    self.tray.set_tooltip(&tip);
                    self.update_status = crate::updater::UpdateStatus::Available(release);
                    if let Some(w) = &self.settings_window {
                        w.request_repaint();
                    }
                }
                UpdateEvent::Checked(Ok(None)) => {
                    if !matches!(self.update_status, crate::updater::UpdateStatus::Idle) {
                        self.update_status = crate::updater::UpdateStatus::UpToDate;
                        if let Some(w) = &self.settings_window {
                            w.request_repaint();
                        }
                    }
                }
                UpdateEvent::Checked(Err(err)) => {
                    if !matches!(self.update_status, crate::updater::UpdateStatus::Idle) {
                        self.update_status = crate::updater::UpdateStatus::Error(err);
                        if let Some(w) = &self.settings_window {
                            w.request_repaint();
                        }
                    }
                }
                UpdateEvent::InstallReady(Ok(())) => {
                    let ver = match &self.update_status {
                        crate::updater::UpdateStatus::Downloading(v) => v.clone(),
                        _ => String::new(),
                    };
                    self.update_status = crate::updater::UpdateStatus::Installing(ver);
                    if let Some(w) = &self.settings_window {
                        w.request_repaint();
                    }
                    // Quit cleanly so the detached Windows updater swaps the binary and relaunches OpenClack.
                    PostQuitMessage(0);
                }
                UpdateEvent::InstallReady(Err(err)) => {
                    self.update_status = crate::updater::UpdateStatus::Error(err);
                    if let Some(w) = &self.settings_window {
                        w.request_repaint();
                    }
                }
            }
        }

        let events = self.anim.tick(dt, self.settings.reduced_motion);
        if events.play_duel_sound && self.settings.duel_voice {
            if let Some(h) = &self.anim.handover {
                let voice = self.catalog.cat_by_id(&h.incoming_breed).voice;
                self.audio
                    .play_duel(&self.settings.duel_tone, &h.incoming_breed, voice);
            }
        }
        if events.handover_finished {
            self.needs_present = true;
        }

        if now.duration_since(self.last_slow_poll).as_secs_f64() >= 0.6 {
            self.last_slow_poll = now;

            let should_hide = if self.settings.hide_in_fullscreen
                && !self.settings.fullscreen_targets.is_empty()
            {
                let ids: Vec<String> = self
                    .settings
                    .fullscreen_targets
                    .iter()
                    .map(|t| t.bundle_id.clone())
                    .collect();
                platform::frontmost_target_is_fullscreen(&ids)
            } else {
                false
            };
            if should_hide != self.hidden_by_fullscreen {
                self.hidden_by_fullscreen = should_hide;
                self.pet
                    .apply_window_flags(&self.settings, self.hidden_by_fullscreen);
            }

            if self.settings.auto_rotate_minutes > 0
                && self.anim.handover.is_none()
                && now.duration_since(self.last_rotate).as_secs()
                    >= self.settings.auto_rotate_minutes as u64 * 60
            {
                self.last_rotate = now;
                let next = self.catalog.next_breed_id(&self.settings.breed);
                self.select_breed(&next);
            }

            let pending = model::take_pending_activations(&app_support_dir());
            if let Some(last_id) = pending.last() {
                self.reload_catalog();
                self.select_breed(last_id);
            }
        }

        let is_active = self.needs_present
            || downloaded_any
            || self.anim.is_dragging
            || self.anim.handover.is_some()
            || self.anim.mouse_click_flash.is_some()
            || !self.anim.pressed_keys.is_empty()
            || !self.anim.bubbles.is_empty()
            || self.anim.left_paw.strength > 0.01
            || self.anim.right_paw.strength > 0.01
            || self.anim.mouse_blend > 0.02
            || self.anim.body_bob > 0.01
            || self.anim.blink_amount > 0.01
            || self.anim.sprite_clip != crate::animation::SpriteClipKind::Idle
            || (self.anim.idle_seconds >= 60.0 && self.anim.idle_seconds < 61.2)
            || self.settings.keyboard_style == KeyboardStyle::RetroRgb;

        let should_draw = if is_active {
            self.idle_frame_counter = 0;
            self.needs_present = false;
            true
        } else {
            self.idle_frame_counter = self.idle_frame_counter.wrapping_add(1);
            if self.idle_frame_counter >= 15 {
                self.idle_frame_counter = 0;
                true
            } else {
                false
            }
        };

        if should_draw && self.settings.show_pet && !self.hidden_by_fullscreen {
            self.pet.present(
                &mut self.renderer,
                &self.anim,
                &self.settings,
                &self.catalog,
            );
        }
    }

    unsafe fn handle_menu_command(&mut self, cmd: u16) {
        if cmd >= tray::CMD_BREED_BASE {
            let idx = (cmd - tray::CMD_BREED_BASE) as usize;
            if let Some(cat) = self.catalog.cats.get(idx).cloned() {
                self.select_breed(&cat.id);
            }
            return;
        }
        match cmd {
            tray::CMD_TOGGLE_SHOW => {
                self.settings.show_pet = !self.settings.show_pet;
                self.save_settings();
                self.pet
                    .apply_window_flags(&self.settings, self.hidden_by_fullscreen);
                self.needs_present = true;
                if let Some(w) = &self.settings_window {
                    w.sync_dynamic_state(&self.settings, &self.catalog);
                }
            }
            tray::CMD_OPEN_SETTINGS => {
                // Handled outside `with_state` so ShowWindow -> WM_PAINT never hits an active RefCell borrow
                let _ = PostMessageW(self.pet.hwnd, tray::WM_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
            }
            tray::CMD_INSTALL_UPDATE => {
                // Open About / Updates tab (1-indexed WPARAM = 4 => tab 3) outside `with_state`, and start downloading!
                let _ = PostMessageW(self.pet.hwnd, tray::WM_OPEN_SETTINGS, WPARAM(4), LPARAM(0));
                self.spawn_update_install();
            }
            tray::CMD_TOGGLE_PAUSE => {
                self.settings.paused = !self.settings.paused;
                self.save_settings();
                self.needs_present = true;
                if let Some(w) = &self.settings_window {
                    w.sync_dynamic_state(&self.settings, &self.catalog);
                }
            }
            tray::CMD_TOGGLE_SHOW_DESK => {
                self.settings.show_desk = !self.settings.show_desk;
                self.save_settings();
                self.needs_present = true;
                if let Some(w) = &self.settings_window {
                    w.request_repaint();
                }
            }
            tray::CMD_TOGGLE_PRIVACY => {
                self.settings.privacy_mode = !self.settings.privacy_mode;
                self.save_settings();
                self.needs_present = true;
                if let Some(w) = &self.settings_window {
                    w.sync_dynamic_state(&self.settings, &self.catalog);
                }
            }
            tray::CMD_TOGGLE_CLICK_THROUGH => {
                self.settings.click_through = !self.settings.click_through;
                self.save_settings();
                self.pet
                    .apply_window_flags(&self.settings, self.hidden_by_fullscreen);
                if let Some(w) = &self.settings_window {
                    w.sync_dynamic_state(&self.settings, &self.catalog);
                }
            }
            tray::CMD_RECENTER => {
                self.pet.recenter(&mut self.settings);
                self.save_settings();
                self.needs_present = true;
            }
            tray::CMD_COPY_DIAG => self.copy_diagnostics(),
            tray::CMD_QUIT => {
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

unsafe fn open_settings_outside_state(tab: Option<usize>) {
    if let Some(shwnd) = with_state(|s| s.ensure_settings_window(tab)).flatten() {
        SettingsWindow::show_hwnd(shwnd);
    }
}

unsafe fn show_context_menu_outside_state(hwnd: HWND) {
    if let Some((settings, catalog, update_avail)) = with_state(|s| {
        (
            s.settings.clone(),
            s.catalog.clone(),
            s.update_status.available_release().cloned(),
        )
    }) {
        tray::show_context_menu(hwnd, &settings, &catalog, update_avail.as_ref());
    }
}

unsafe extern "system" fn pet_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_TICK_ID => {
            with_state(|s| s.tick());
            LRESULT(0)
        }
        tray::WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                show_context_menu_outside_state(hwnd);
            } else if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                open_settings_outside_state(None);
            }
            LRESULT(0)
        }
        tray::WM_OPEN_SETTINGS => {
            let tab = if wparam.0 > 0 {
                Some(wparam.0 - 1)
            } else {
                None
            };
            open_settings_outside_state(tab);
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as u16;
            with_state(|s| s.handle_menu_command(cmd));
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            with_state(|s| {
                s.dragging = true;
                s.drag_offset_x = pt.x - s.pet.x;
                s.drag_offset_y = pt.y - s.pet.y;
            });
            let _ = SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            with_state(|s| {
                if s.dragging {
                    let nx = pt.x - s.drag_offset_x;
                    let ny = pt.y - s.drag_offset_y;
                    s.pet.move_to(nx, ny);
                    s.anim.set_dragging(true);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_state(|s| {
                if s.dragging {
                    s.dragging = false;
                    s.anim.set_dragging(false);
                    s.needs_present = true;
                    s.settings.position = Some(WindowPosition {
                        x: s.pet.x as f64,
                        y: s.pet.y as f64,
                    });
                    s.save_settings();
                }
            });
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_context_menu_outside_state(hwnd);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            with_state(|s| {
                s.pet.refresh_dpi(s.settings.scale);
                s.needs_present = true;
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_TICK_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn dispatch_settings_action(hwnd: HWND, action: SettingsAction) {
    // Handle modal pickers outside mutable state borrow
    match action {
        SettingsAction::ImportLocalFile => {
            if let Some(path) = settings::pick_file(
                hwnd,
                "选择 Codex Pets ZIP、PNG/WebP 或 pet.json",
                &[
                    (
                        "Pet Assets (*.zip;*.webp;*.png;*.jpg;*.json)",
                        "*.zip;*.webp;*.png;*.jpg;*.jpeg;*.json",
                    ),
                    ("All Files (*.*)", "*.*"),
                ],
            ) {
                let res = model::import_cat_from_path(&app_support_dir(), &path);
                with_state(|s| match res {
                    Ok(theme) => {
                        s.reload_catalog();
                        s.select_breed(&theme.id);
                        s.set_custom_status(&format!("已导入：{}", theme.name));
                    }
                    Err(err) => s.set_custom_status(&err),
                });
            }
            return;
        }
        SettingsAction::AddTargetApp => {
            if let Some(path) = settings::pick_file(
                hwnd,
                "选择全屏时需要自动隐藏桌宠的程序 (.exe)",
                &[("Applications (*.exe)", "*.exe")],
            ) {
                let exe_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("app.exe")
                    .to_string();
                let display = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&exe_name)
                    .to_string();
                with_state(|s| {
                    if !s
                        .settings
                        .fullscreen_targets
                        .iter()
                        .any(|t| t.bundle_id.eq_ignore_ascii_case(&exe_name))
                    {
                        s.settings.fullscreen_targets.push(TargetApp {
                            bundle_id: exe_name,
                            name: display,
                            path: path.to_string_lossy().into_owned(),
                        });
                        s.save_settings();
                        if let Some(w) = &s.settings_window {
                            w.request_repaint();
                        }
                    }
                });
            }
            return;
        }
        _ => {}
    }

    let mut rebuild_for_lang: Option<usize> = None;
    with_state(|s| {
        match action {
            SettingsAction::SelectTab(tab) => {
                if let Some(w) = s.settings_window.as_mut() {
                    w.select_tab(tab);
                }
                return;
            }
            SettingsAction::SelectPreset(idx) => {
                let presets = CatTheme::predefined_cats();
                if let Some(cat) = presets.get(idx) {
                    s.select_breed(&cat.id);
                }
            }
            SettingsAction::ImportUrl => {
                let raw = s
                    .settings_window
                    .as_ref()
                    .map(|w| {
                        let t = w.read_url_text();
                        w.clear_url_text();
                        t
                    })
                    .unwrap_or_default();
                s.spawn_codex_download(&raw, true);
            }
            SettingsAction::OpenCodexSite => platform::open_url("https://codex-pets.net/"),
            SettingsAction::OpenCustomDir => platform::open_path(&app_support_dir()),
            SettingsAction::SetScale(sc) => {
                s.settings.scale = sc.clamp(model::MIN_SCALE, model::MAX_SCALE);
                s.pet.apply_scale(s.settings.scale);
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::TogglePerspective => {
                s.settings.cat_perspective = !s.settings.cat_perspective;
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleHandover => {
                s.settings.handover_animation = !s.settings.handover_animation;
                s.save_settings();
            }
            SettingsAction::ToggleDuelVoice => {
                s.settings.duel_voice = !s.settings.duel_voice;
                s.save_settings();
            }
            SettingsAction::PreviewDuel => s.audio.preview_duel(&s.settings.duel_tone),
            SettingsAction::ToggleReducedMotion => {
                s.settings.reduced_motion = !s.settings.reduced_motion;
                s.save_settings();
            }
            SettingsAction::TogglePaused => {
                s.settings.paused = !s.settings.paused;
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleKeyBubbles => {
                s.settings.show_key_bubbles = !s.settings.show_key_bubbles;
                s.save_settings();
            }
            SettingsAction::ToggleKeyLabels => {
                s.settings.show_key_labels = !s.settings.show_key_labels;
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleShowDesk => {
                s.settings.show_desk = !s.settings.show_desk;
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleKbSound => {
                s.settings.keyboard_sound = !s.settings.keyboard_sound;
                s.save_settings();
            }
            SettingsAction::PreviewKb => {
                s.audio
                    .play_keyboard(&s.settings.keyboard_tone, s.settings.keyboard_volume);
            }
            SettingsAction::SetKbVolume(v) => {
                s.settings.keyboard_volume = v.min(100);
                s.save_settings();
            }
            SettingsAction::ToggleMouseSound => {
                s.settings.mouse_sound = !s.settings.mouse_sound;
                s.save_settings();
            }
            SettingsAction::PreviewMouse => {
                s.audio
                    .play_mouse(&s.settings.mouse_tone, s.settings.mouse_volume);
            }
            SettingsAction::SetMouseVolume(v) => {
                s.settings.mouse_volume = v.min(100);
                s.save_settings();
            }
            SettingsAction::ToggleShowPet => {
                s.settings.show_pet = !s.settings.show_pet;
                s.save_settings();
                s.pet
                    .apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                s.needs_present = true;
            }
            SettingsAction::ToggleAlwaysOnTop => {
                s.settings.always_on_top = !s.settings.always_on_top;
                s.save_settings();
                s.pet
                    .apply_window_flags(&s.settings, s.hidden_by_fullscreen);
            }
            SettingsAction::TogglePrivacy => {
                s.settings.privacy_mode = !s.settings.privacy_mode;
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleClickThrough => {
                s.settings.click_through = !s.settings.click_through;
                s.save_settings();
                s.pet
                    .apply_window_flags(&s.settings, s.hidden_by_fullscreen);
            }
            SettingsAction::RecenterPet => {
                s.pet.recenter(&mut s.settings);
                s.save_settings();
                s.needs_present = true;
            }
            SettingsAction::ToggleHideFullscreen => {
                s.settings.hide_in_fullscreen = !s.settings.hide_in_fullscreen;
                s.save_settings();
            }
            SettingsAction::ClearTargetApps => {
                s.settings.fullscreen_targets.clear();
                s.save_settings();
            }
            SettingsAction::ToggleLaunchAtLogin => {
                let on = !s.settings.launch_at_login;
                if platform::set_launch_at_login(on).is_ok() {
                    s.settings.launch_at_login = on;
                    s.save_settings();
                }
            }
            SettingsAction::ToggleAutoUpdate => {
                s.settings.auto_check_updates = !s.settings.auto_check_updates;
                s.save_settings();
                if s.settings.auto_check_updates {
                    s.spawn_update_check(true);
                }
            }
            SettingsAction::CheckUpdates => s.spawn_update_check(false),
            SettingsAction::InstallUpdate => s.spawn_update_install(),
            SettingsAction::SetLanguage(lang) => {
                if s.settings.language != lang {
                    s.settings.language = lang;
                    s.save_settings();
                    rebuild_for_lang = s.settings_window.as_ref().map(|w| w.active_tab);
                }
            }
            SettingsAction::CopyDiagnostics => s.copy_diagnostics(),
            SettingsAction::OpenRepo => platform::open_url(REPO_URL),
            SettingsAction::QuitApp => PostQuitMessage(0),
            SettingsAction::ImportLocalFile | SettingsAction::AddTargetApp => {}
        }
        if let Some(w) = &s.settings_window {
            w.request_repaint();
        }
    });

    if let Some(tab) = rebuild_for_lang {
        with_state(|s| {
            if let Some(mut old) = s.settings_window.take() {
                old.destroy();
            }
        });
        open_settings_outside_state(Some(tab));
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            with_state(|s| {
                if let Some(w) = &s.settings_window {
                    w.hide();
                }
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PRINTCLIENT => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            let painted = with_state(|s| {
                if let Some(w) = s.settings_window.as_mut() {
                    w.paint(
                        hdc,
                        &s.settings,
                        &s.catalog,
                        s.listener.is_some(),
                        &s.update_status,
                    );
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if !painted {
                with_preview(|p| {
                    p.win
                        .paint(hdc, &p.settings, &p.catalog, true, &p.update_status);
                });
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut painted = with_state(|s| {
                if let Some(w) = s.settings_window.as_mut() {
                    w.paint(
                        hdc,
                        &s.settings,
                        &s.catalog,
                        s.listener.is_some(),
                        &s.update_status,
                    );
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if !painted {
                painted = with_preview(|p| {
                    p.win
                        .paint(hdc, &p.settings, &p.catalog, true, &p.update_status);
                    true
                })
                .unwrap_or(false);
            }
            let _ = EndPaint(hwnd, &ps);
            if !painted {
                // Retry cleanly on next message-loop turn if state was momentarily busy.
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            with_state(|s| {
                s.settings_window
                    .as_ref()
                    .map(|w| w.handle_ctlcolor(hdc))
                    .unwrap_or(LRESULT(0))
            })
            .or_else(|| with_preview(|p| p.win.handle_ctlcolor(hdc)))
            .unwrap_or(LRESULT(0))
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let action = with_state(|s| {
                s.settings_window
                    .as_mut()
                    .and_then(|w| w.on_mouse_move(x, y))
            })
            .flatten();
            if let Some(act) = action {
                dispatch_settings_action(hwnd, act);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let action = with_state(|s| {
                s.settings_window
                    .as_mut()
                    .and_then(|w| w.on_mouse_down(x, y))
            })
            .flatten();
            if let Some(act) = action {
                dispatch_settings_action(hwnd, act);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_state(|s| {
                if let Some(w) = s.settings_window.as_mut() {
                    w.on_mouse_up();
                }
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let hit = (lparam.0 & 0xFFFF) as u32;
            if hit == 1 {
                let handled = with_state(|s| {
                    s.settings_window
                        .as_ref()
                        .is_some_and(|w| w.update_cursor())
                })
                .unwrap_or(false);
                if handled {
                    return LRESULT(1);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            let notif = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let ctrl = HWND(lparam.0 as *mut core::ffi::c_void);
            if notif == CBN_SELCHANGE {
                with_state(|s| {
                    match id {
                        settings::CTRL_BREED => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(cat) = s.catalog.cats.get(idx).cloned() {
                                    s.select_breed(&cat.id);
                                }
                            }
                        }
                        settings::CTRL_DUEL_TONE => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(opt) = s.catalog.duel_tones.get(idx) {
                                    s.settings.duel_tone = opt.id.clone();
                                    s.save_settings();
                                    s.audio.preview_duel(&s.settings.duel_tone);
                                }
                            }
                        }
                        settings::CTRL_AUTO_ROTATE => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                s.settings.auto_rotate_minutes = match idx {
                                    1 => 15,
                                    2 => 30,
                                    3 => 60,
                                    _ => 0,
                                };
                                s.last_rotate = Instant::now();
                                s.save_settings();
                            }
                        }
                        settings::CTRL_KB_STYLE => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(&st) = KeyboardStyle::ALL.get(idx) {
                                    s.settings.keyboard_style = st;
                                    s.save_settings();
                                    s.needs_present = true;
                                }
                            }
                        }
                        settings::CTRL_KB_THEME => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(&th) = KeyboardTheme::ALL.get(idx) {
                                    s.settings.keyboard_theme = th;
                                    s.save_settings();
                                    s.needs_present = true;
                                }
                            }
                        }
                        settings::CTRL_KB_TONE => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(opt) = s.catalog.keyboard_tones.get(idx) {
                                    s.settings.keyboard_tone = opt.id.clone();
                                    s.save_settings();
                                    s.audio.play_keyboard(
                                        &s.settings.keyboard_tone,
                                        s.settings.keyboard_volume,
                                    );
                                }
                            }
                        }
                        settings::CTRL_MOUSE_TONE => {
                            if let Some(idx) = SettingsWindow::combo_index(ctrl) {
                                if let Some(opt) = s.catalog.mouse_tones.get(idx) {
                                    s.settings.mouse_tone = opt.id.clone();
                                    s.save_settings();
                                    s.audio.play_mouse(
                                        &s.settings.mouse_tone,
                                        s.settings.mouse_volume,
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(w) = &s.settings_window {
                        w.request_repaint();
                    }
                });
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
pub fn run_app(open_settings_on_start: bool) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        // Single-instance guard: if already running, bring up Settings on the existing instance!
        let mutex_name = to_wide("Local\\OpenClackDesktopSingleton");
        let _mutex = CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(existing) = FindWindowW(
                PCWSTR(to_wide("OpenClackPetWindow").as_ptr()),
                PCWSTR::null(),
            ) {
                let _ = PostMessageW(existing, tray::WM_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
            }
            CoUninitialize();
            return;
        }

        let base_dir = app_support_dir();
        ensure_extension_dirs(&base_dir);
        let settings = Settings::load_from(&settings_path());
        let catalog = Catalog::load(&base_dir);
        let anim = AnimationState::new(&settings.breed);
        let audio = AudioEngine::new(&catalog);
        let Ok(renderer) = WinRenderer::new() else {
            CoUninitialize();
            return;
        };
        let Ok(pet) = PetWindow::new(Some(pet_wnd_proc), &settings) else {
            CoUninitialize();
            return;
        };
        let tray = TrayIcon::new(pet.hwnd);
        tray.set_tooltip("OpenClack");

        let (tx, rx) = mpsc::channel();
        let (download_tx, download_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let listener = InputListener::start(tx);

        let mut state = AppState {
            settings,
            catalog,
            anim,
            audio,
            renderer,
            pet,
            tray,
            settings_window: None,
            listener,
            rx,
            download_tx,
            download_rx,
            downloading: HashSet::new(),
            update_tx,
            update_rx,
            update_status: crate::updater::UpdateStatus::Idle,
            dragging: false,
            drag_offset_x: 0,
            drag_offset_y: 0,
            last_tick: Instant::now(),
            last_slow_poll: Instant::now(),
            last_rotate: Instant::now(),
            idle_frame_counter: 0,
            hidden_by_fullscreen: false,
            needs_present: true,
            last_download_error: String::new(),
        };

        if state.settings.auto_check_updates {
            state.spawn_update_check(true);
        }

        // Prefetch active realistic cat (plus a second one for instant handover!)
        let active_cat = state.catalog.cat_by_id(&state.settings.breed).clone();
        if state.catalog.custom_image_path(&active_cat).is_none()
            && active_cat.source_url.contains("codex-pets.net")
        {
            state.spawn_codex_download(&active_cat.id, true);
        }
        let second_id = if active_cat.id == "xiaohei-cat" {
            "kesha-gray-tuxedo"
        } else {
            "xiaohei-cat"
        };
        let second_cat = state.catalog.cat_by_id(second_id).clone();
        if state.catalog.custom_image_path(&second_cat).is_none()
            && second_cat.source_url.contains("codex-pets.net")
        {
            state.spawn_codex_download(&second_cat.id, false);
        }

        let pet_hwnd = state.pet.hwnd;
        STATE.with(|cell| *cell.borrow_mut() = Some(state));

        let _ = SetTimer(pet_hwnd, TIMER_TICK_ID, 16, None);

        if open_settings_on_start {
            open_settings_outside_state(Some(0));
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // IMPORTANT: Always release `STATE` borrow BEFORE calling IsDialogMessageW / DispatchMessageW!
            // Only forward keyboard messages to IsDialogMessageW so WM_PAINT & mouse events go directly
            // to settings_wnd_proc cleanly without re-entering RefCell borrows.
            let settings_info = with_state(|s| {
                s.settings_window
                    .as_ref()
                    .map(|w| (w.hwnd, w.url_edit_hwnd()))
            })
            .flatten();

            let mut handled = false;
            if let Some((shwnd, url_hwnd)) = settings_info {
                if msg.message == WM_KEYDOWN
                    && msg.wParam.0 == VK_RETURN.0 as usize
                    && GetFocus() == url_hwnd
                {
                    dispatch_settings_action(shwnd, SettingsAction::ImportUrl);
                    handled = true;
                } else if (WM_KEYDOWN..=WM_KEYLAST).contains(&msg.message) {
                    handled = IsDialogMessageW(shwnd, &msg).as_bool();
                }
            }
            if !handled {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        STATE.with(|cell| *cell.borrow_mut() = None);
        CoUninitialize();
    }
}

/// Real Windows Direct2D + Win32 visual verification renderer (`--render-preview <dir>`).
/// Fetches real `codex-pets.net` sprites via WinHTTP, renders 2× HiDPI Direct2D companion scenes,
/// and captures live `PrintWindow` PNGs of the native Windows 4-tab Settings window!
pub fn render_preview_suite(dir: &std::path::Path) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);
    }
    let _ = std::fs::create_dir_all(dir);
    let base = app_support_dir();
    ensure_extension_dirs(&base);

    let mut catalog = Catalog::load(&base);
    for id in ["kesha-gray-tuxedo", "xiaohei-cat", "lili-golden-kitten"] {
        let cat = catalog.cat_by_id(id);
        if catalog.custom_image_path(cat).is_none() {
            let _ = model::import_codex_pet_from_input(id);
        }
    }
    catalog = Catalog::load(&base);

    let mut renderer = WinRenderer::new()?;
    let bg = Some(model::Rgb::from_hex(0xECEAE2));
    let settings = Settings {
        show_key_labels: true,
        show_key_bubbles: true,
        language: "zh".into(),
        ..Default::default()
    };

    // 1. User-facing Windows keyboard (Ctrl/Win/Alt) + Kesha typing
    let mut a1 = AnimationState::new("kesha-gray-tuxedo");
    a1.on_key_down(37, false, true); // L
    a1.tick(0.14, false);
    a1.on_key_down(49, false, true); // Space
    a1.tick(0.05, false);
    renderer
        .render_to_surface(960, 720, &a1, &settings, &catalog)?
        .save_png(&dir.join("win-01-kesha-typing.png"), bg)?;

    // 2. Xiaohei left-clicking right-hand mouse
    let mut a2 = AnimationState::new("xiaohei-cat");
    a2.last_screen_mouse = Some((100.0, 100.0));
    a2.on_mouse_move(145.0, 120.0, Some((240.0, 180.0)));
    a2.on_mouse_click(crate::animation::MouseButton::Left, false, true);
    a2.tick(0.14, false);
    renderer
        .render_to_surface(960, 720, &a2, &settings, &catalog)?
        .save_png(&dir.join("win-02-mouse-left.png"), bg)?;

    // 3. Smooth 1.45s duck-out & paw-wave handover greeting
    let mut a3 = AnimationState::new("kesha-gray-tuxedo");
    a3.request_breed_change("xiaohei-cat", true);
    for _ in 0..68 {
        a3.tick(1.0 / 60.0, false);
    }
    renderer
        .render_to_surface(960, 720, &a3, &settings, &catalog)?
        .save_png(&dir.join("win-03-handover-greet.png"), bg)?;

    // 4. Companion Perspective (180° flipped desk)
    let mut persp_settings = settings.clone();
    persp_settings.cat_perspective = true;
    renderer
        .render_to_surface(960, 720, &a1, &persp_settings, &catalog)?
        .save_png(&dir.join("win-04-cat-perspective.png"), bg)?;

    // 5. Real Direct2D Fluent Windows Settings window screenshots (Tab 0 & Tab 1)
    unsafe {
        if let Ok(sw) = SettingsWindow::new(Some(settings_wnd_proc), &settings, &catalog) {
            let sw_hwnd = sw.hwnd;
            PREVIEW_CTX.with(|cell| {
                *cell.borrow_mut() = Some(PreviewSettingsCtx {
                    win: sw,
                    settings: settings.clone(),
                    catalog: catalog.clone(),
                    update_status: crate::updater::UpdateStatus::Available(
                        crate::updater::ReleaseInfo {
                            tag: "v0.2.3".into(),
                            version: "0.2.3".into(),
                            asset_name: "OpenClack-Windows-x64.exe".into(),
                            asset_url: "https://github.com/9Ashwin/OpenClack/releases/latest"
                                .into(),
                            html_url: "https://github.com/9Ashwin/OpenClack/releases/latest".into(),
                        },
                    ),
                });
            });
            let pump = || {
                let mut msg = MSG::default();
                for _ in 0..40 {
                    if windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
                        &mut msg,
                        None,
                        0,
                        0,
                        windows::Win32::UI::WindowsAndMessaging::PM_REMOVE,
                    )
                    .as_bool()
                    {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            };
            with_preview(|p| p.win.show());
            pump();
            // Capture OUTSIDE `with_preview` so PrintWindow -> WM_PRINTCLIENT can borrow PREVIEW_CTX cleanly!
            let _ = SettingsWindow::capture_hwnd_png(
                sw_hwnd,
                &dir.join("win-05-settings-companion.png"),
            );
            with_preview(|p| p.win.select_tab(1));
            pump();
            let _ =
                SettingsWindow::capture_hwnd_png(sw_hwnd, &dir.join("win-06-settings-input.png"));
            with_preview(|p| p.win.select_tab(3));
            pump();
            let _ =
                SettingsWindow::capture_hwnd_png(sw_hwnd, &dir.join("win-07-settings-about.png"));
            with_preview(|p| p.win.destroy());
            PREVIEW_CTX.with(|cell| {
                *cell.borrow_mut() = None;
            });
        }
        CoUninitialize();
    }
    Ok(())
}
