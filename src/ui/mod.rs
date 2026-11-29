//! Main-thread AppKit application lifecycle, 60fps animation loop, input dispatch, and UI coordination.
mod menu;
mod pet_window;
mod settings;

use crate::{
    animation::AnimationState,
    audio::AudioEngine,
    model::{
        self, app_support_dir, ensure_extension_dirs, settings_path, Catalog, Settings, TargetApp,
        REPO_URL,
    },
    platform::{self, InputEvent, InputListener},
    render,
};
use objc2::{
    define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel, MainThreadOnly,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{
    cell::RefCell,
    collections::HashSet,
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    time::Instant,
};

use menu::TrayMenu;
use pet_window::PetWindow;
use settings::SettingsWindow;

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

pub(crate) fn with_state(f: impl FnOnce(&mut AppState)) {
    STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(state) = guard.as_mut() {
                f(state);
            }
        }
    });
}

pub(crate) struct DownloadResult {
    pub pet_id: String,
    pub activate_after: bool,
    pub outcome: Result<String, String>,
}

pub(crate) enum UpdateEvent {
    Checked(Result<Option<crate::updater::ReleaseInfo>, String>),
    InstallReady(Result<(), String>),
}

pub(crate) struct AppState {
    pub settings: Settings,
    pub catalog: Catalog,
    pub anim: AnimationState,
    pub audio: AudioEngine,
    pub pet: PetWindow,
    pub tray: TrayMenu,
    pub settings_window: Option<SettingsWindow>,
    pub delegate: Retained<AppDelegate>,
    pub listener: Option<InputListener>,
    pub tx: Sender<InputEvent>,
    pub rx: Receiver<InputEvent>,
    pub download_tx: Sender<DownloadResult>,
    pub download_rx: Receiver<DownloadResult>,
    pub downloading: HashSet<String>,
    pub update_tx: Sender<UpdateEvent>,
    pub update_rx: Receiver<UpdateEvent>,
    pub update_status: crate::updater::UpdateStatus,
    pub last_tick: Instant,
    pub last_slow_poll: Instant,
    pub last_rotate: Instant,
    pub idle_frame_counter: u8,
    pub hidden_by_fullscreen: bool,
    pub secure_input_active: bool,
}

impl AppState {
    pub fn save_settings(&self) {
        let _ = self.settings.save_to(&settings_path());
    }

    pub unsafe fn set_custom_status(&self, msg: &str) {
        if let Some(win) = &self.settings_window {
            win.custom_status_label
                .setStringValue(&NSString::from_str(msg));
        }
    }

    /// Download a Codex Pets spritesheet on a background thread so UI and 60fps animation never stall.
    pub unsafe fn spawn_codex_download(&mut self, input: &str, activate_after: bool) {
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
            let outcome = import_codex_pet_from_input(&raw).map(|theme| theme.name);
            let _ = tx.send(DownloadResult {
                pet_id,
                activate_after,
                outcome,
            });
        });
    }

    pub unsafe fn sync_update_ui(&self, mtm: MainThreadMarker) {
        self.rebuild_tray(mtm);
        if let Some(win) = &self.settings_window {
            win.sync_update_status(&self.update_status, self.settings.use_english());
        }
    }

    pub unsafe fn spawn_update_check(&mut self, mtm: MainThreadMarker, silent: bool) {
        if self.update_status.is_busy() {
            return;
        }
        if !silent {
            self.update_status = crate::updater::UpdateStatus::Checking;
            self.sync_update_ui(mtm);
        }
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let res = crate::updater::check_latest_release();
            let _ = tx.send(UpdateEvent::Checked(res));
        });
    }

    pub unsafe fn spawn_update_install(&mut self, mtm: MainThreadMarker) {
        let Some(info) = self.update_status.available_release().cloned() else {
            return;
        };
        self.update_status = crate::updater::UpdateStatus::Downloading(info.version.clone());
        self.sync_update_ui(mtm);
        let tx = self.update_tx.clone();
        std::thread::spawn(move || {
            let res = crate::updater::download_and_install_update(&info);
            let _ = tx.send(UpdateEvent::InstallReady(res));
        });
    }

    pub unsafe fn rebuild_tray(&self, mtm: MainThreadMarker) {
        self.tray.rebuild(
            mtm,
            &self.delegate,
            &self.settings,
            &self.catalog,
            self.listener.is_some(),
            self.update_status.available_release(),
        );
    }

    pub unsafe fn select_breed(&mut self, mtm: MainThreadMarker, breed_id: &str) {
        let cat = self.catalog.cat_by_id(breed_id).clone();
        let has_local_sprite = self.catalog.custom_image_path(&cat).is_some();

        if !has_local_sprite && cat.source_url.contains("codex-pets.net") {
            let target_id = cat.id.clone();
            self.settings.breed = target_id.clone();
            self.save_settings();
            self.rebuild_tray(mtm);
            if let Some(win) = &self.settings_window {
                win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
            }
            self.spawn_codex_download(&target_id, true);
            self.pet.request_redraw();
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
        self.rebuild_tray(mtm);
        if let Some(win) = &self.settings_window {
            win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
        }
        self.pet.request_redraw();
    }

    pub unsafe fn reload_catalog(&mut self, mtm: MainThreadMarker) {
        self.catalog = Catalog::load(&app_support_dir());
        self.audio.reload(&self.catalog);
        self.rebuild_tray(mtm);
        if let Some(win) = &self.settings_window {
            win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
        }
    }

    pub unsafe fn open_settings(&mut self, mtm: MainThreadMarker, tab: Option<usize>) {
        if self.settings_window.is_none() {
            let win = SettingsWindow::new(
                mtm,
                &self.delegate,
                &self.settings,
                &self.catalog,
                self.listener.is_some(),
            );
            win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
            self.settings_window = Some(win);
        }
        if let Some(win) = self.settings_window.as_mut() {
            if let Some(t) = tab {
                win.select_tab(t);
            }
            win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
            win.sync_update_status(&self.update_status, self.settings.use_english());
            let app = NSApplication::sharedApplication(mtm);
            app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            win.window.makeKeyAndOrderFront(None);
        }
    }

    pub unsafe fn copy_diagnostics(&self) {
        let diag = format!(
            "OpenClack {}\nOS: macOS\nInputMonitoring: {}\nAccessibility: {}\nListenerConnected: {}\nSecureInputActive: {}\nBreed: {}\nScale: {:.0}%\nCatsLoaded: {}\nPaused: {}\nPrivacyMode: {}",
            env!("CARGO_PKG_VERSION"),
            platform::input_monitoring_granted(),
            platform::accessibility_granted(),
            self.listener.is_some(),
            self.secure_input_active,
            self.settings.breed,
            self.settings.scale * 100.0,
            self.catalog.cats.len(),
            self.settings.paused,
            self.settings.privacy_mode,
        );
        copy_to_clipboard(&diag);
    }

    pub unsafe fn tick(&mut self, mtm: MainThreadMarker) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;

        // Drain global input events
        while let Ok(ev) = self.rx.try_recv() {
            if self.settings.paused {
                continue;
            }
            match ev {
                InputEvent::KeyDown {
                    keycode,
                    autorepeat,
                } => {
                    let effective_privacy = self.settings.privacy_mode || self.secure_input_active;
                    self.anim.on_key_down(
                        keycode,
                        effective_privacy,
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
                    // Convert pet window center to top-left CoreGraphics screen coordinates for accurate 360° look tracking!
                    let pet_center = NSScreen::mainScreen(mtm).map(|screen| {
                        let screen_h = screen.frame().size.height;
                        let pf = self.pet.panel.frame();
                        let cx = pf.origin.x + pf.size.width * 0.5;
                        let cy = screen_h - (pf.origin.y + pf.size.height * 0.5);
                        (cx, cy)
                    });
                    self.anim.on_mouse_move(x, y, pet_center);
                }
                InputEvent::MouseClick { button } => {
                    let effective_privacy = self.settings.privacy_mode || self.secure_input_active;
                    self.anim.on_mouse_click(
                        button,
                        effective_privacy,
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

        // Drain completed background Codex Pets downloads
        let mut downloaded_any = false;
        while let Ok(res) = self.download_rx.try_recv() {
            self.downloading.remove(&res.pet_id);
            match res.outcome {
                Ok(name) => {
                    downloaded_any = true;
                    self.reload_catalog(mtm);
                    let en = self.settings.use_english();
                    if res.activate_after || self.settings.breed == res.pet_id {
                        self.select_breed(mtm, &res.pet_id);
                        let msg = if en {
                            format!("Ready: {name}")
                        } else {
                            format!("已就绪并切换：{name}")
                        };
                        self.set_custom_status(&msg);
                    }
                }
                Err(err) => {
                    if res.activate_after {
                        self.set_custom_status(&err);
                    }
                }
            }
        }

        while let Ok(ev) = self.update_rx.try_recv() {
            match ev {
                UpdateEvent::Checked(Ok(Some(info))) => {
                    self.update_status = crate::updater::UpdateStatus::Available(info);
                    self.sync_update_ui(mtm);
                }
                UpdateEvent::Checked(Ok(None)) => {
                    // Only display "UpToDate" if user manually checked or status was Checking
                    if matches!(self.update_status, crate::updater::UpdateStatus::Checking) {
                        self.update_status = crate::updater::UpdateStatus::UpToDate;
                        self.sync_update_ui(mtm);
                    }
                }
                UpdateEvent::Checked(Err(err)) => {
                    if matches!(self.update_status, crate::updater::UpdateStatus::Checking) {
                        self.update_status = crate::updater::UpdateStatus::Error(err);
                        self.sync_update_ui(mtm);
                    }
                }
                UpdateEvent::InstallReady(Ok(())) => {
                    let ver = match &self.update_status {
                        crate::updater::UpdateStatus::Downloading(v) => v.clone(),
                        _ => String::new(),
                    };
                    self.update_status = crate::updater::UpdateStatus::Installing(ver);
                    self.sync_update_ui(mtm);
                    NSApplication::sharedApplication(mtm).terminate(None);
                    return;
                }
                UpdateEvent::InstallReady(Err(err)) => {
                    self.update_status = crate::updater::UpdateStatus::Error(err);
                    self.sync_update_ui(mtm);
                }
            }
        }

        // Advance 60fps animation state machine
        let events = self.anim.tick(dt, self.settings.reduced_motion);
        if events.play_duel_sound && self.settings.duel_voice {
            if let Some(h) = &self.anim.handover {
                let incoming_voice = self.catalog.cat_by_id(&h.incoming_breed).voice;
                self.audio
                    .play_duel(&self.settings.duel_tone, &h.incoming_breed, incoming_voice);
            }
        }
        if events.handover_finished {
            self.rebuild_tray(mtm);
        }

        // Periodic 0.6s system checks: hot-recover input listener, secure input, fullscreen, auto-rotate, CLI imports
        if now.duration_since(self.last_slow_poll).as_secs_f64() >= 0.6 {
            self.last_slow_poll = now;

            // Hot-recover global CGEventTap as soon as Input Monitoring or Accessibility is granted!
            if self.listener.is_none()
                && (platform::input_monitoring_granted() || platform::accessibility_granted())
            {
                self.listener = InputListener::start(self.tx.clone());
                if self.listener.is_some() {
                    self.rebuild_tray(mtm);
                }
                if let Some(win) = &self.settings_window {
                    win.sync_dynamic_state(&self.settings, &self.catalog, self.listener.is_some());
                }
            }

            self.secure_input_active = platform::secure_input_enabled();

            // Work/Video fullscreen auto-hide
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

            // Auto shift rotation timer
            if self.settings.auto_rotate_minutes > 0
                && self.anim.handover.is_none()
                && now.duration_since(self.last_rotate).as_secs()
                    >= self.settings.auto_rotate_minutes as u64 * 60
            {
                self.last_rotate = now;
                let next = self.catalog.next_breed_id(&self.settings.breed);
                self.select_breed(mtm, &next);
            }

            // Live CLI `--import-cat` activation requests
            let pending = model::take_pending_activations(&app_support_dir());
            if let Some(last_id) = pending.last() {
                self.reload_catalog(mtm);
                self.select_breed(mtm, last_id);
            }
        }

        // Full 60fps during active interaction/animation; ultra-low ~4fps when serene & idle (~0-2% CPU!)
        let is_active = downloaded_any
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
            || self.settings.keyboard_style == model::KeyboardStyle::RetroRgb;
        if is_active {
            self.idle_frame_counter = 0;
            self.pet.request_redraw();
        } else {
            self.idle_frame_counter = self.idle_frame_counter.wrapping_add(1);
            if self.idle_frame_counter >= 15 {
                self.idle_frame_counter = 0;
                self.pet.request_redraw();
            }
        }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn should_terminate(&self, _sender: &NSApplication) -> bool {
            false
        }
    }

    unsafe impl NSWindowDelegate for AppDelegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            // Return to pure menu-bar accessory mode when settings window closes (like ViGo).
            if let Some(mtm) = MainThreadMarker::new() {
                NSApplication::sharedApplication(mtm)
                    .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
            }
        }
    }

    impl AppDelegate {
        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: &NSTimer) {
            if let Some(mtm) = MainThreadMarker::new() {
                unsafe {
                    with_state(|s| s.tick(mtm));
                }
            }
        }

        #[unsafe(method(menuAction:))]
        fn menu_action(&self, sender: &NSMenuItem) {
            let tag = sender.tag();
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            unsafe {
                if tag >= menu::TAG_BREED_BASE {
                    let idx = (tag - menu::TAG_BREED_BASE) as usize;
                    with_state(|s| {
                        if let Some(cat) = s.catalog.cats.get(idx).cloned() {
                            s.select_breed(mtm, &cat.id);
                        }
                    });
                    return;
                }
                match tag {
                    menu::TAG_INSTALL_UPDATE => with_state(|s| {
                        s.open_settings(mtm, Some(3));
                        s.spawn_update_install(mtm);
                    }),
                    menu::TAG_OPEN_PERMISSIONS => with_state(|s| {
                        s.open_settings(mtm, Some(2));
                    }),
                    menu::TAG_TOGGLE_SHOW => with_state(|s| {
                        s.settings.show_pet = !s.settings.show_pet;
                        s.save_settings();
                        s.pet.apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                        s.rebuild_tray(mtm);
                        if let Some(w) = &s.settings_window {
                            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                        }
                    }),
                    menu::TAG_OPEN_SETTINGS => with_state(|s| {
                        s.open_settings(mtm, None);
                    }),
                    menu::TAG_TOGGLE_PAUSE => with_state(|s| {
                        s.settings.paused = !s.settings.paused;
                        s.save_settings();
                        s.rebuild_tray(mtm);
                        if let Some(w) = &s.settings_window {
                            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                        }
                    }),
                    menu::TAG_TOGGLE_SHOW_DESK => with_state(|s| {
                        s.settings.show_desk = !s.settings.show_desk;
                        s.save_settings();
                        s.pet.request_redraw();
                        s.rebuild_tray(mtm);
                        if let Some(w) = &s.settings_window {
                            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                        }
                    }),
                    menu::TAG_TOGGLE_PRIVACY => with_state(|s| {
                        s.settings.privacy_mode = !s.settings.privacy_mode;
                        s.save_settings();
                        s.rebuild_tray(mtm);
                        if let Some(w) = &s.settings_window {
                            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                        }
                    }),
                    menu::TAG_TOGGLE_CLICK_THROUGH => with_state(|s| {
                        s.settings.click_through = !s.settings.click_through;
                        s.save_settings();
                        s.pet.apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                        s.rebuild_tray(mtm);
                        if let Some(w) = &s.settings_window {
                            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                        }
                    }),
                    menu::TAG_RECENTER => with_state(|s| {
                        s.pet.recenter(mtm, &mut s.settings);
                        s.save_settings();
                    }),
                    menu::TAG_COPY_DIAG => with_state(|s| s.copy_diagnostics()),
                    menu::TAG_QUIT => {
                        NSApplication::sharedApplication(mtm).terminate(None);
                    }
                    _ => {}
                }
            }
        }

        #[unsafe(method(controlAction:))]
        fn control_action(&self, sender: &NSControl) {
            let tag = sender.tag();
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            unsafe {
                if (settings::CTRL_TAB_BASE..settings::CTRL_TAB_BASE + settings::TAB_COUNT as isize)
                    .contains(&tag)
                {
                    let tab = (tag - settings::CTRL_TAB_BASE) as usize;
                    with_state(|s| {
                        if let Some(win) = s.settings_window.as_mut() {
                            win.select_tab(tab);
                        }
                    });
                    return;
                }

                // Actions that show modal panels must run outside STATE borrow!
                match tag {
                    settings::CTRL_ADD_TARGET_APP => {
                        choose_target_app(mtm);
                        return;
                    }
                    settings::CTRL_IMPORT_FILE => {
                        choose_custom_cat_file(mtm);
                        return;
                    }
                    settings::CTRL_REPAIR_INPUT_MON => {
                        repair_input_monitoring(mtm);
                        return;
                    }
                    settings::CTRL_QUIT_APP => {
                        NSApplication::sharedApplication(mtm).terminate(None);
                        return;
                    }
                    _ => {}
                }

                let mut rebuild_settings_for_lang: Option<usize> = None;

                with_state(|s| {
                    let switch_on = || -> bool {
                        sender
                            .downcast_ref::<NSSwitch>()
                            .is_some_and(|sw| sw.state() == NSControlStateValueOn)
                    };
                    let popup_idx = || -> Option<usize> {
                        sender
                            .downcast_ref::<NSPopUpButton>()
                            .map(|p| p.indexOfSelectedItem())
                            .filter(|&i| i >= 0)
                            .map(|i| i as usize)
                    };
                    let slider_val = || -> f64 {
                        sender
                            .downcast_ref::<NSSlider>()
                            .map(|sl| sl.doubleValue())
                            .unwrap_or(0.0)
                    };

                    match tag {
                        settings::CTRL_BREED => {
                            if let Some(idx) = popup_idx() {
                                if let Some(cat) = s.catalog.cats.get(idx).cloned() {
                                    s.select_breed(mtm, &cat.id);
                                }
                            }
                        }
                        settings::CTRL_HANDOVER => {
                            s.settings.handover_animation = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_DUEL_VOICE => {
                            s.settings.duel_voice = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_DUEL_TONE => {
                            if let Some(idx) = popup_idx() {
                                if let Some(opt) = s.catalog.duel_tones.get(idx) {
                                    s.settings.duel_tone = opt.id.clone();
                                    s.save_settings();
                                    s.audio.preview_duel(&s.settings.duel_tone);
                                }
                            }
                        }
                        settings::CTRL_DUEL_PREVIEW => {
                            s.audio.preview_duel(&s.settings.duel_tone);
                        }
                        settings::CTRL_SCALE => {
                            let scale = (slider_val() / 100.0).clamp(model::MIN_SCALE, model::MAX_SCALE);
                            s.settings.scale = scale;
                            s.pet.apply_scale(scale);
                            s.save_settings();
                            if let Some(w) = &s.settings_window {
                                w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                            }
                        }
                        settings::CTRL_MIRROR => {
                            s.settings.cat_perspective = switch_on();
                            s.save_settings();
                            s.pet.request_redraw();
                        }
                        settings::CTRL_AUTO_ROTATE => {
                            if let Some(idx) = popup_idx() {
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
                        settings::CTRL_REDUCED_MOTION => {
                            s.settings.reduced_motion = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_LANGUAGE => {
                            if let Some(idx) = popup_idx() {
                                s.settings.language = match idx {
                                    1 => "zh".into(),
                                    2 => "en".into(),
                                    _ => "auto".into(),
                                };
                                s.save_settings();
                                s.rebuild_tray(mtm);
                                rebuild_settings_for_lang =
                                    s.settings_window.as_ref().map(|w| w.active_tab);
                            }
                        }
                        settings::CTRL_SHOW_PET => {
                            s.settings.show_pet = switch_on();
                            s.save_settings();
                            s.pet.apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                            s.rebuild_tray(mtm);
                        }
                        settings::CTRL_HIDE_FULLSCREEN => {
                            s.settings.hide_in_fullscreen = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_CLEAR_TARGET_APPS => {
                            s.settings.fullscreen_targets.clear();
                            s.save_settings();
                            if let Some(w) = &s.settings_window {
                                w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                            }
                        }
                        settings::CTRL_ALWAYS_ON_TOP => {
                            s.settings.always_on_top = switch_on();
                            s.save_settings();
                            s.pet.apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                        }
                        settings::CTRL_CLICK_THROUGH => {
                            s.settings.click_through = switch_on();
                            s.save_settings();
                            s.pet.apply_window_flags(&s.settings, s.hidden_by_fullscreen);
                            s.rebuild_tray(mtm);
                        }
                        settings::CTRL_RECENTER => {
                            s.pet.recenter(mtm, &mut s.settings);
                            s.save_settings();
                        }
                        settings::CTRL_PAUSED => {
                            s.settings.paused = switch_on();
                            s.save_settings();
                            s.rebuild_tray(mtm);
                            if let Some(w) = &s.settings_window {
                                w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                            }
                        }
                        settings::CTRL_KB_STYLE => {
                            if let Some(idx) = popup_idx() {
                                if let Some(&style) = model::KeyboardStyle::ALL.get(idx) {
                                    s.settings.keyboard_style = style;
                                    s.save_settings();
                                    s.pet.request_redraw();
                                }
                            }
                        }
                        settings::CTRL_KB_THEME => {
                            if let Some(idx) = popup_idx() {
                                if let Some(&theme) = model::KeyboardTheme::ALL.get(idx) {
                                    s.settings.keyboard_theme = theme;
                                    s.save_settings();
                                    s.pet.request_redraw();
                                }
                            }
                        }
                        settings::CTRL_KEY_BUBBLES => {
                            s.settings.show_key_bubbles = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_SHOW_DESK => {
                            s.settings.show_desk = switch_on();
                            s.save_settings();
                            s.pet.request_redraw();
                            s.rebuild_tray(mtm);
                        }
                        settings::CTRL_KEY_LABELS => {
                            s.settings.show_key_labels = switch_on();
                            s.save_settings();
                            s.pet.request_redraw();
                        }
                        settings::CTRL_KB_SOUND => {
                            s.settings.keyboard_sound = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_KB_TONE => {
                            if let Some(idx) = popup_idx() {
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
                        settings::CTRL_KB_PREVIEW => {
                            s.audio.play_keyboard(
                                &s.settings.keyboard_tone,
                                s.settings.keyboard_volume,
                            );
                        }
                        settings::CTRL_KB_VOLUME => {
                            s.settings.keyboard_volume = slider_val().round().clamp(0.0, 100.0) as u8;
                            s.save_settings();
                            if let Some(w) = &s.settings_window {
                                w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                            }
                        }
                        settings::CTRL_MOUSE_SOUND => {
                            s.settings.mouse_sound = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_MOUSE_TONE => {
                            if let Some(idx) = popup_idx() {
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
                        settings::CTRL_MOUSE_PREVIEW => {
                            s.audio
                                .play_mouse(&s.settings.mouse_tone, s.settings.mouse_volume);
                        }
                        settings::CTRL_MOUSE_VOLUME => {
                            s.settings.mouse_volume = slider_val().round().clamp(0.0, 100.0) as u8;
                            s.save_settings();
                            if let Some(w) = &s.settings_window {
                                w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
                            }
                        }
                        settings::CTRL_OPEN_CUSTOM_DIR => {
                            let dir = app_support_dir();
                            ensure_extension_dirs(&dir);
                            platform::open_path(&dir);
                        }
                        settings::CTRL_IMPORT_URL => {
                            let input = s
                                .settings_window
                                .as_ref()
                                .map(|w| w.url_field.stringValue().to_string())
                                .unwrap_or_default();
                            s.spawn_codex_download(&input, true);
                        }
                        settings::CTRL_OPEN_CODEX_SITE => {
                            platform::open_url("https://codex-pets.net/");
                        }
                        t if (settings::CTRL_PRESET_BASE..settings::CTRL_PRESET_BASE + 32)
                            .contains(&t) =>
                        {
                            let idx = (t - settings::CTRL_PRESET_BASE) as usize;
                            let presets = model::CatTheme::predefined_cats();
                            if let Some(cat) = presets.get(idx) {
                                s.select_breed(mtm, &cat.id);
                            }
                        }
                        settings::CTRL_PRIVACY_MODE => {
                            s.settings.privacy_mode = switch_on();
                            s.save_settings();
                            s.rebuild_tray(mtm);
                        }
                        settings::CTRL_LAUNCH_LOGIN => {
                            let on = switch_on();
                            if platform::set_launch_at_login(on).is_ok() {
                                s.settings.launch_at_login = on;
                                s.save_settings();
                            }
                        }
                        settings::CTRL_REQ_INPUT_MON => {
                            platform::request_input_monitoring();
                        }
                        settings::CTRL_REQ_ACCESSIBILITY => {
                            platform::request_accessibility();
                        }
                        settings::CTRL_COPY_DIAG => {
                            s.copy_diagnostics();
                        }
                        settings::CTRL_OPEN_REPO => {
                            platform::open_url(REPO_URL);
                        }
                        settings::CTRL_AUTO_UPDATE => {
                            s.settings.auto_check_updates = switch_on();
                            s.save_settings();
                        }
                        settings::CTRL_CHECK_UPDATE => {
                            s.spawn_update_check(mtm, false);
                        }
                        settings::CTRL_INSTALL_UPDATE => {
                            s.spawn_update_install(mtm);
                        }
                        _ => {}
                    }
                });

                if let Some(tab) = rebuild_settings_for_lang {
                    with_state(|s| {
                        if let Some(old) = s.settings_window.take() {
                            old.window.orderOut(None);
                        }
                        s.open_settings(mtm, Some(tab));
                    });
                }
            }
        }
    }
);

impl AppDelegate {
    unsafe fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let obj = Self::alloc(mtm);
        msg_send![obj, init]
    }
}

unsafe fn copy_to_clipboard(text: &str) {
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    let _ = pb.setString_forType(&NSString::from_str(text), NSPasteboardTypeString);
}

unsafe fn choose_target_app(mtm: MainThreadMarker) {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setTitle(Some(ns_string!("选择全屏时自动隐藏 OpenClack 的应用")));
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(true);
    panel.setTreatsFilePackagesAsDirectories(false);
    panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(ns_string!("/Applications"))));
    if panel.runModal() != NSModalResponseOK {
        return;
    }
    let mut added = Vec::new();
    for url in panel.URLs() {
        let Some(path_ns) = url.path() else {
            continue;
        };
        let path_str = path_ns.to_string();
        if !path_str.ends_with(".app") {
            continue;
        }
        let bundle = NSBundle::bundleWithURL(&url);
        let bundle_id = bundle
            .as_ref()
            .and_then(|b| b.bundleIdentifier())
            .map(|s| s.to_string())
            .unwrap_or_default();
        if bundle_id.is_empty() {
            continue;
        }
        let name = std::path::Path::new(&path_str)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&bundle_id)
            .to_string();
        added.push(TargetApp {
            bundle_id,
            name,
            path: path_str,
        });
    }
    with_state(|s| {
        for app in added {
            if !s
                .settings
                .fullscreen_targets
                .iter()
                .any(|x| x.bundle_id == app.bundle_id)
            {
                s.settings.fullscreen_targets.push(app);
            }
        }
        s.save_settings();
        if let Some(w) = &s.settings_window {
            w.sync_dynamic_state(&s.settings, &s.catalog, s.listener.is_some());
        }
    });
}

unsafe fn choose_custom_cat_file(mtm: MainThreadMarker) {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setTitle(Some(ns_string!(
        "选择 Codex Pets ZIP、素材文件夹、PNG/WebP 或主题 JSON"
    )));
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    if panel.runModal() != NSModalResponseOK {
        return;
    }
    let Some(url) = panel.URL() else {
        return;
    };
    let Some(path_ns) = url.path() else {
        return;
    };
    let path = PathBuf::from(path_ns.to_string());
    let result = model::import_cat_from_path(&app_support_dir(), &path);
    with_state(|s| match result {
        Ok(theme) => {
            s.reload_catalog(mtm);
            s.select_breed(mtm, &theme.id);
            if let Some(w) = &s.settings_window {
                w.custom_status_label
                    .setStringValue(&NSString::from_str(&format!(
                        "已导入并切换：{}",
                        theme.name
                    )));
            }
        }
        Err(err) => {
            if let Some(w) = &s.settings_window {
                w.custom_status_label
                    .setStringValue(&NSString::from_str(&err));
            }
        }
    });
}

unsafe fn repair_input_monitoring(mtm: MainThreadMarker) {
    let dialog = NSAlert::new(mtm);
    dialog.setMessageText(ns_string!("修复输入监控授权"));
    dialog.setInformativeText(ns_string!(
        "覆盖安装新版本后，若系统开关已开启但小猫无反应，可清理 OpenClack 旧授权记录并重新打开系统设置；重新勾选后若系统提示，重启一次 OpenClack 即可生效。只重置 OpenClack，不影响其他软件。"
    ));
    dialog.addButtonWithTitle(ns_string!("取消"));
    dialog.addButtonWithTitle(ns_string!("清理并重新授权"));
    if dialog.runModal() == NSAlertSecondButtonReturn {
        let _ = Command::new("/usr/bin/tccutil")
            .args(["reset", "ListenEvent", model::BUNDLE_ID])
            .output();
        let _ = Command::new("/usr/bin/tccutil")
            .args(["reset", "Accessibility", model::BUNDLE_ID])
            .output();
        platform::request_input_monitoring();
    }
}

/// Unified Codex Pets importer delegated to cross-platform `model::import_codex_pet_from_input`.
pub fn import_codex_pet_from_input(raw: &str) -> Result<model::CatTheme, String> {
    model::import_codex_pet_from_input(raw)
}

/// Install standard macOS App + Edit + Window menus so standard responder shortcuts
/// (`⌘V` Paste, `⌘C` Copy, `⌘X` Cut, `⌘A` Select All, `⌘Z` Undo, `⇧⌘Z` Redo, `⌘W` Close, `⌘Q` Quit)
/// work natively inside Settings text fields even though OpenClack runs as an LSUIElement app.
unsafe fn install_main_menu(mtm: MainThreadMarker, app: &NSApplication) {
    let main_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("MainMenu"));

    // Application menu
    let app_root = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        ns_string!("OpenClack"),
        None,
        ns_string!(""),
    );
    let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("OpenClack"));
    let quit = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        ns_string!("Quit OpenClack"),
        Some(sel!(terminate:)),
        ns_string!("q"),
    );
    app_menu.addItem(&quit);
    app_root.setSubmenu(Some(&app_menu));
    main_menu.addItem(&app_root);

    // Edit menu (First Responder target = None)
    let edit_root = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        ns_string!("Edit"),
        None,
        ns_string!(""),
    );
    let edit_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Edit"));
    let add_edit = |title: &str, action: objc2::runtime::Sel, key: &str, shift: bool| {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        );
        if shift {
            item.setKeyEquivalentModifierMask(
                NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
            );
        }
        edit_menu.addItem(&item);
    };
    add_edit("Undo", sel!(undo:), "z", false);
    add_edit("Redo", sel!(redo:), "z", true);
    edit_menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_edit("Cut", sel!(cut:), "x", false);
    add_edit("Copy", sel!(copy:), "c", false);
    add_edit("Paste", sel!(paste:), "v", false);
    add_edit("Select All", sel!(selectAll:), "a", false);
    edit_root.setSubmenu(Some(&edit_menu));
    main_menu.addItem(&edit_root);

    // Window menu
    let win_root = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        ns_string!("Window"),
        None,
        ns_string!(""),
    );
    let win_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Window"));
    let close = NSMenuItem::initWithTitle_action_keyEquivalent(
        NSMenuItem::alloc(mtm),
        ns_string!("Close Window"),
        Some(sel!(performClose:)),
        ns_string!("w"),
    );
    win_menu.addItem(&close);
    win_root.setSubmenu(Some(&win_menu));
    main_menu.addItem(&win_root);

    app.setMainMenu(Some(&main_menu));
}

pub fn run_app(open_settings_on_start: bool) {
    let mtm = MainThreadMarker::new().expect("AppKit must run on main thread");
    unsafe {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        install_main_menu(mtm, &app);

        let base_dir = app_support_dir();
        ensure_extension_dirs(&base_dir);
        let settings = Settings::load_from(&settings_path());
        let catalog = Catalog::load(&base_dir);
        let anim = AnimationState::new(&settings.breed);
        let audio = AudioEngine::new(&catalog);
        let delegate = AppDelegate::new(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

        let pet = PetWindow::new(mtm, &settings);
        let tray = TrayMenu::new(mtm, &delegate);

        let (tx, rx) = mpsc::channel();
        let (download_tx, download_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let listener = InputListener::start(tx.clone());
        tray.rebuild(
            mtm,
            &delegate,
            &settings,
            &catalog,
            listener.is_some(),
            None,
        );

        let mut state = AppState {
            settings,
            catalog,
            anim,
            audio,
            pet,
            tray,
            settings_window: None,
            delegate: delegate.clone(),
            listener,
            tx,
            rx,
            download_tx,
            download_rx,
            downloading: HashSet::new(),
            update_tx,
            update_rx,
            update_status: crate::updater::UpdateStatus::Idle,
            last_tick: Instant::now(),
            last_slow_poll: Instant::now(),
            last_rotate: Instant::now(),
            idle_frame_counter: 0,
            hidden_by_fullscreen: false,
            secure_input_active: platform::secure_input_enabled(),
        };

        // Ensure the active predefined cat is cached locally (and prefetch a second realistic cat for instant handover!)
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

        if state.settings.auto_check_updates {
            state.spawn_update_check(mtm, true);
        }

        STATE.with(|cell| *cell.borrow_mut() = Some(state));

        // 60fps animation timer (throttled to ~12fps during calm idle inside tick())
        let timer = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            1.0 / 60.0,
            &delegate as &AnyObject,
            sel!(onTick:),
            None,
            true,
        );
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);

        if open_settings_on_start {
            with_state(|s| s.open_settings(mtm, Some(0)));
        }

        app.run();
    }
}

/// Offline visual verification renderer (`--render-preview <dir>`).
/// Ensures curated realistic cats from `codex-pets.net` are cached locally, then renders showcase PNGs.
pub fn render_preview_suite(dir: &std::path::Path) -> Result<(), String> {
    let _mtm = MainThreadMarker::new().expect("AppKit main thread required");
    let base = app_support_dir();
    ensure_extension_dirs(&base);

    // Ensure key realistic cat templates exist locally for high-fidelity preview renders.
    let mut catalog = Catalog::load(&base);
    for id in [
        "kesha-gray-tuxedo",
        "xiaohei-cat",
        "lili-golden-kitten",
        "kiki-ragdoll",
    ] {
        let cat = catalog.cat_by_id(id);
        if catalog.custom_image_path(cat).is_none() {
            let _ = import_codex_pet_from_input(id);
        }
    }
    catalog = Catalog::load(&base);

    let bg = Some(model::Rgb::from_hex(0xECEAE2));
    let settings = Settings {
        show_key_labels: true,
        show_key_bubbles: true,
        ..Default::default()
    };

    unsafe {
        // 1. Fluffy Gray Tuxedo (V2) typing with floating bubbles & auto-matched keyboard
        let mut a1 = AnimationState::new("kesha-gray-tuxedo");
        a1.on_key_down(37, false, true); // L
        a1.tick(0.16, false);
        a1.on_key_down(49, false, true); // Space
        a1.tick(0.06, false);
        render::render_scene_to_png(
            &dir.join("01-kesha-typing.png"),
            &a1,
            &settings,
            &catalog,
            bg,
        )?;

        // 2a. Realistic Black Cat (V2) left-clicking mouse -> LEFT button lights up!
        let mut a2l = AnimationState::new("xiaohei-cat");
        a2l.last_screen_mouse = Some((100.0, 100.0));
        a2l.on_mouse_move(145.0, 120.0, Some((240.0, 180.0)));
        a2l.on_mouse_click(crate::animation::MouseButton::Left, false, true);
        a2l.tick(0.14, false);
        render::render_scene_to_png(
            &dir.join("02a-xiaohei-left-click.png"),
            &a2l,
            &settings,
            &catalog,
            bg,
        )?;

        // 2b. Realistic Black Cat (V2) right-clicking mouse -> RIGHT button lights up!
        let mut a2r = AnimationState::new("xiaohei-cat");
        a2r.last_screen_mouse = Some((100.0, 100.0));
        a2r.on_mouse_move(145.0, 120.0, Some((240.0, 180.0)));
        a2r.on_mouse_click(crate::animation::MouseButton::Right, false, true);
        a2r.tick(0.14, false);
        render::render_scene_to_png(
            &dir.join("02b-xiaohei-right-click.png"),
            &a2r,
            &settings,
            &catalog,
            bg,
        )?;

        // 3. Golden Shaded British Shorthair (V2) typing with warm gold adaptive keyboard
        let mut a3 = AnimationState::new("lili-golden-kitten");
        a3.on_key_down(0, false, true); // A
        a3.tick(0.08, false);
        render::render_scene_to_png(
            &dir.join("03-golden-typing.png"),
            &a3,
            &settings,
            &catalog,
            bg,
        )?;

        // 4. Smooth Duck-Out & Paw-Wave Handover Greeting (Kesha -> Xiaohei)!
        let mut a4 = AnimationState::new("kesha-gray-tuxedo");
        a4.request_breed_change("xiaohei-cat", true);
        for _ in 0..68 {
            a4.tick(1.0 / 60.0, false);
        }
        render::render_scene_to_png(
            &dir.join("04-handover-duel.png"),
            &a4,
            &settings,
            &catalog,
            bg,
        )?;

        // 5. Kiki Ragdoll (V2) with Custom RGB Mechanical keyboard
        let mut rgb_settings = settings.clone();
        rgb_settings.keyboard_style = model::KeyboardStyle::RetroRgb;
        let mut a5 = AnimationState::new("kiki-ragdoll");
        a5.tick(0.4, false);
        render::render_scene_to_png(
            &dir.join("05-ragdoll-rgb.png"),
            &a5,
            &rgb_settings,
            &catalog,
            bg,
        )?;
    }
    Ok(())
}

/// Offscreen product demo frame + synchronized audio renderer (`--render-demo <dir>`).
/// Renders a 20-second 30fps demo sequence (typing, 16-dir mouse tracking, left/right clicks,
/// two-cat handover duel, adaptive keyboards & RGB) plus offscreen Settings tab screenshots.
pub fn render_demo_assets(dir: &std::path::Path) -> Result<(), String> {
    let mtm = MainThreadMarker::new().expect("AppKit main thread required");
    let base = app_support_dir();
    ensure_extension_dirs(&base);
    std::fs::create_dir_all(dir.join("frames")).map_err(|e| format!("create demo dir: {e}"))?;

    // Ensure showcase realistic cats are cached locally.
    let mut catalog = Catalog::load(&base);
    for id in [
        "kesha-gray-tuxedo",
        "xiaohei-cat",
        "lili-golden-kitten",
        "kiki-ragdoll",
    ] {
        let cat = catalog.cat_by_id(id);
        if catalog.custom_image_path(cat).is_none() {
            let _ = import_codex_pet_from_input(id);
        }
    }
    catalog = Catalog::load(&base);

    // 1. Capture offscreen Retina screenshots of the redesigned Settings tabs (no focus stealing!).
    unsafe {
        let delegate = AppDelegate::new(mtm);
        let preview_settings = Settings {
            breed: "kesha-gray-tuxedo".into(),
            language: "zh".into(),
            ..Default::default()
        };
        let mut sw = SettingsWindow::new(mtm, &delegate, &preview_settings, &catalog, true);
        sw.sync_dynamic_state(&preview_settings, &catalog, true);
        for (tab_idx, fname) in [
            (0usize, "settings-companion.png"),
            (1, "settings-input.png"),
        ] {
            sw.select_tab(tab_idx);
            if let Some(view) = sw.window.contentView() {
                let bounds = view.bounds();
                if let Some(rep) = view.bitmapImageRepForCachingDisplayInRect(bounds) {
                    view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
                    if let Some(png) = rep.representationUsingType_properties(
                        NSBitmapImageFileType::PNG,
                        &NSDictionary::new(),
                    ) {
                        let out = dir.join(fname);
                        let _ = png.writeToURL_atomically(
                            &NSURL::fileURLWithPath(&NSString::from_str(&out.to_string_lossy())),
                            true,
                        );
                    }
                }
            }
        }
    }

    // 2. Render a calm, unhurried 11-second @ 30fps (330 frames) seamless loop of Kesha!
    let fps = 30usize;
    let total_secs = 11usize;
    let total_frames = fps * total_secs;
    let sr = 44_100usize;
    let mut audio_mix = vec![0.0_f64; sr * total_secs];

    let mix_wav = |mix: &mut [f64], wav: &[u8], start_sec: f64, gain: f64| {
        if wav.len() <= 44 {
            return;
        }
        let offset = (start_sec * sr as f64).round() as usize;
        for (i, &[lo, hi]) in wav[44..].as_chunks::<2>().0.iter().enumerate() {
            let pos = offset + i;
            if pos >= mix.len() {
                break;
            }
            let sample = i16::from_le_bytes([lo, hi]) as f64 / 32_768.0;
            mix[pos] += sample * gain;
        }
    };

    let kb_wavs: Vec<Vec<u8>> = (0..5)
        .map(|v| crate::audio::synthesize_keyboard_wav("mx-clear", v))
        .collect();
    let mouse_wav = crate::audio::synthesize_mouse_wav("crisp");
    let duel_wav = crate::audio::cat_meow_wav_44k();

    let bg = Some(model::Rgb::from_hex(0xF2EFE9));
    let settings = Settings {
        breed: "kesha-gray-tuxedo".into(),
        show_key_labels: true,
        show_key_bubbles: true,
        ..Default::default()
    };
    let mut anim = AnimationState::new("kesha-gray-tuxedo");

    // Calm, unhurried 11s single-cat loop (Kesha Fluffy Gray Tuxedo):
    // 0.0-1.0s: Calm seated idle
    // 1.0-4.4s: Slow, relaxed typing ("C L A C K", ~0.72s per key)
    // 4.4-7.6s: Gentle cursor head-turn tracking + Left Click + Right Click
    // 7.6-9.6s: Native Row 4 drag-lift showcase (dragging desktop pet)
    // 9.6-11.0s: Calm return to idle (seamless loop!)
    let typing_keys: [(usize, u16); 5] = [
        (30, 8),   // C
        (52, 37),  // L
        (74, 0),   // A
        (96, 8),   // C
        (118, 40), // K
    ];

    unsafe {
        for f in 0..total_frames {
            let t = f as f64 / fps as f64;

            for (idx, &(kf, code)) in typing_keys.iter().enumerate() {
                if f == kf {
                    anim.on_key_down(code, false, true);
                    mix_wav(&mut audio_mix, &kb_wavs[idx % kb_wavs.len()], t, 0.72);
                }
            }

            // Slow, gentle cursor head-turn glance + unhurried Left / Right clicks
            if (138..228).contains(&f) {
                let p = (f - 138) as f64 / 90.0;
                let angle = p * std::f64::consts::TAU;
                let mx = 240.0 + angle.cos() * 165.0;
                let my = 180.0 + angle.sin() * 120.0;
                anim.on_mouse_move(mx, my, Some((240.0, 180.0)));
            }
            if f == 156 {
                anim.on_mouse_click(crate::animation::MouseButton::Left, false, true);
                mix_wav(&mut audio_mix, &mouse_wav, t, 0.75);
            }
            if f == 198 {
                anim.on_mouse_click(crate::animation::MouseButton::Right, false, true);
                mix_wav(&mut audio_mix, &mouse_wav, t, 0.75);
            }

            // Native Row 4 drag-lift showcase!
            if f == 232 {
                anim.set_dragging(true);
            }
            if f == 288 {
                anim.set_dragging(false);
            }

            let events = anim.tick(1.0 / fps as f64, false);
            if events.play_duel_sound {
                mix_wav(&mut audio_mix, &duel_wav, t, 0.65);
            }

            let frame_path = dir.join("frames").join(format!("frame_{f:04}.png"));
            render::render_scene_to_png(&frame_path, &anim, &settings, &catalog, bg)?;
        }
    }

    for s in &mut audio_mix {
        *s = (*s).tanh() * 0.92;
    }
    let wav_bytes = crate::audio::encode_wav_mono(&audio_mix);
    std::fs::write(dir.join("audio.wav"), wav_bytes)
        .map_err(|e| format!("write audio.wav: {e}"))?;
    Ok(())
}
