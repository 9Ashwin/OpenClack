//! macOS system boundary: global CGEventTap listener, permissions, secure input, fullscreen, login item.
use crate::{animation::MouseButton, model::BUNDLE_ID};
use std::{
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::Sender,
};

#[derive(Debug, Clone)]
pub enum InputEvent {
    KeyDown { keycode: u16, autorepeat: bool },
    MouseMove { x: f64, y: f64 },
    MouseClick { button: MouseButton },
    TapDisabled,
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2_app_kit::{NSScreen, NSWorkspace};
    use objc2_foundation::{MainThreadMarker, NSPoint, NSString, NSURL};

    pub type Ref = *mut c_void;

    const K_CG_SESSION_EVENT_TAP: u32 = 1;
    const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
    const K_CG_EVENT_TAP_OPTION_LISTEN_ONLY: u32 = 1;

    const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
    const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
    const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
    const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
    const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;
    const K_CG_EVENT_KEY_DOWN: u32 = 10;
    const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
    const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

    const K_CG_KEYBOARD_EVENT_AUTOREPEAT: u32 = 8;
    const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;

    const EVENT_MASK: u64 = (1 << K_CG_EVENT_KEY_DOWN)
        | (1 << K_CG_EVENT_MOUSE_MOVED)
        | (1 << K_CG_EVENT_LEFT_MOUSE_DRAGGED)
        | (1 << K_CG_EVENT_RIGHT_MOUSE_DRAGGED)
        | (1 << K_CG_EVENT_LEFT_MOUSE_DOWN)
        | (1 << K_CG_EVENT_RIGHT_MOUSE_DOWN)
        | (1 << K_CG_EVENT_OTHER_MOUSE_DOWN);

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            mask: u64,
            callback: extern "C" fn(Ref, u32, Ref, Ref) -> Ref,
            info: Ref,
        ) -> Ref;
        fn CGEventTapEnable(tap: Ref, on: bool);
        fn CGEventGetFlags(event: Ref) -> u64;
        fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
        fn CGEventGetLocation(event: Ref) -> NSPoint;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: Ref;
        static kCFBooleanTrue: Ref;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFRunLoopGetMain() -> Ref;
        fn CFRunLoopAddSource(rl: Ref, source: Ref, mode: Ref);
        fn CFRunLoopRemoveSource(rl: Ref, source: Ref, mode: Ref);
        fn CFMachPortCreateRunLoopSource(allocator: Ref, port: Ref, order: isize) -> Ref;
        fn CFMachPortInvalidate(port: Ref);
        fn CFRelease(cf: Ref);
        fn CFStringCreateWithCString(alloc: Ref, c_str: *const i8, encoding: u32) -> Ref;
        fn CFDictionaryCreate(
            allocator: Ref,
            keys: *const Ref,
            values: *const Ref,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> Ref;
    }

    struct TapContext {
        tx: Sender<InputEvent>,
        tap: Ref,
    }

    extern "C" fn tap_callback(_proxy: Ref, kind: u32, event: Ref, info: Ref) -> Ref {
        if info.is_null() {
            return event;
        }
        let ctx = unsafe { &*(info as *const TapContext) };
        match kind {
            K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT | K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT => {
                unsafe {
                    if !ctx.tap.is_null() {
                        CGEventTapEnable(ctx.tap, true);
                    }
                }
                let _ = ctx.tx.send(InputEvent::TapDisabled);
            }
            K_CG_EVENT_KEY_DOWN => unsafe {
                let keycode =
                    CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) as u16;
                let autorepeat =
                    CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_AUTOREPEAT) != 0;
                let _ = ctx.tx.send(InputEvent::KeyDown {
                    keycode,
                    autorepeat,
                });
            },
            K_CG_EVENT_MOUSE_MOVED
            | K_CG_EVENT_LEFT_MOUSE_DRAGGED
            | K_CG_EVENT_RIGHT_MOUSE_DRAGGED => unsafe {
                let loc = CGEventGetLocation(event);
                let _ = ctx.tx.send(InputEvent::MouseMove { x: loc.x, y: loc.y });
            },
            K_CG_EVENT_LEFT_MOUSE_DOWN => {
                // Treat Control+Click on Mac Trackpad as secondary (right) click too!
                let ctrl_held = unsafe { (CGEventGetFlags(event) & (1 << 18)) != 0 };
                let _ = ctx.tx.send(InputEvent::MouseClick {
                    button: if ctrl_held {
                        MouseButton::Right
                    } else {
                        MouseButton::Left
                    },
                });
            }
            K_CG_EVENT_RIGHT_MOUSE_DOWN => {
                let _ = ctx.tx.send(InputEvent::MouseClick {
                    button: MouseButton::Right,
                });
            }
            K_CG_EVENT_OTHER_MOUSE_DOWN => {
                let _ = ctx.tx.send(InputEvent::MouseClick {
                    button: MouseButton::Middle,
                });
            }
            _ => {}
        }
        event
    }

    pub struct InputListener {
        tap: Ref,
        source: Ref,
        ctx: *mut TapContext,
    }

    impl InputListener {
        pub fn start(tx: Sender<InputEvent>) -> Option<Self> {
            unsafe {
                let ctx = Box::into_raw(Box::new(TapContext {
                    tx,
                    tap: std::ptr::null_mut(),
                }));
                let tap = CGEventTapCreate(
                    K_CG_SESSION_EVENT_TAP,
                    K_CG_HEAD_INSERT_EVENT_TAP,
                    K_CG_EVENT_TAP_OPTION_LISTEN_ONLY,
                    EVENT_MASK,
                    tap_callback,
                    ctx as Ref,
                );
                if tap.is_null() {
                    drop(Box::from_raw(ctx));
                    return None;
                }
                (*ctx).tap = tap;
                let source = CFMachPortCreateRunLoopSource(std::ptr::null_mut(), tap, 0);
                if source.is_null() {
                    CFMachPortInvalidate(tap);
                    CFRelease(tap);
                    drop(Box::from_raw(ctx));
                    return None;
                }
                CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                Some(Self { tap, source, ctx })
            }
        }
    }

    impl Drop for InputListener {
        fn drop(&mut self) {
            unsafe {
                CGEventTapEnable(self.tap, false);
                CFRunLoopRemoveSource(CFRunLoopGetMain(), self.source, kCFRunLoopCommonModes);
                CFMachPortInvalidate(self.tap);
                CFRelease(self.source);
                CFRelease(self.tap);
                drop(Box::from_raw(self.ctx));
            }
        }
    }

    pub fn input_monitoring_granted() -> bool {
        unsafe { CGPreflightListenEventAccess() }
    }

    pub fn request_input_monitoring() {
        unsafe {
            let _ = CGRequestListenEventAccess();
        }
        open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent");
    }

    pub fn accessibility_granted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    pub fn request_accessibility() {
        unsafe {
            let key = CFStringCreateWithCString(
                std::ptr::null_mut(),
                c"AXTrustedCheckOptionPrompt".as_ptr(),
                0x0800_0100, // UTF-8
            );
            let keys = [key];
            let values = [kCFBooleanTrue];
            let dict = CFDictionaryCreate(
                std::ptr::null_mut(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            let _ = AXIsProcessTrustedWithOptions(dict);
            CFRelease(dict);
            CFRelease(key);
        }
        open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
    }

    pub fn secure_input_enabled() -> bool {
        unsafe { IsSecureEventInputEnabled() != 0 }
    }

    pub fn open_url(url: &str) {
        if let Some(nsurl) = NSURL::URLWithString(&NSString::from_str(url)) {
            NSWorkspace::sharedWorkspace().openURL(&nsurl);
        }
    }

    pub fn open_path(path: &Path) {
        let _ = fs::create_dir_all(path);
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSWorkspace::sharedWorkspace().openURL(&url);
    }

    /// Returns true if the frontmost application is in `target_bundle_ids` and appears fullscreen.
    pub fn frontmost_target_is_fullscreen(target_bundle_ids: &[String]) -> bool {
        if target_bundle_ids.is_empty() {
            return false;
        }
        let ws = NSWorkspace::sharedWorkspace();
        let Some(front) = ws.frontmostApplication() else {
            return false;
        };
        let Some(bundle_id) = front.bundleIdentifier() else {
            return false;
        };
        let bid = bundle_id.to_string();
        if !target_bundle_ids.iter().any(|t| t == &bid) {
            return false;
        }
        // Heuristic: check if the frontmost menu bar is hidden (standard macOS native fullscreen)
        // by comparing main screen frame vs visibleFrame height.
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let Some(screen) = NSScreen::mainScreen(mtm) else {
            return false;
        };
        let full = screen.frame();
        let vis = screen.visibleFrame();
        // When a Space enters native fullscreen, the menu bar auto-hides and visibleFrame fills height.
        (full.size.height - vis.size.height).abs() < 4.0
    }
}

#[cfg(target_os = "macos")]
pub use mac::*;

pub fn launch_agent_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{BUNDLE_ID}.plist"))
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    let plist_path = launch_agent_path();
    if !enabled {
        let _ = fs::remove_file(&plist_path);
        return Ok(());
    }
    if let Some(parent) = plist_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create LaunchAgents dir: {e}"))?;
    }
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/Applications/OpenClack.app/Contents/MacOS/OpenClack".into());
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{BUNDLE_ID}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
    );
    fs::write(&plist_path, plist).map_err(|e| format!("write LaunchAgent: {e}"))?;
    let _ = Command::new("plutil")
        .args(["-lint", &plist_path.to_string_lossy()])
        .output();
    Ok(())
}
