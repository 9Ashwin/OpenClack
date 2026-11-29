//! OS system boundary: global read-only keyboard/mouse listener, permissions, fullscreen detection, login item.
use crate::animation::MouseButton;
#[cfg(target_os = "macos")]
use crate::model::BUNDLE_ID;
#[cfg(target_os = "macos")]
use std::{ffi::c_void, path::PathBuf, process::Command};
use std::{fs, path::Path, sync::mpsc::Sender};

#[derive(Debug, Clone)]
pub enum InputEvent {
    KeyDown {
        keycode: u16,
        autorepeat: bool,
    },
    MouseMove {
        x: f64,
        y: f64,
    },
    MouseClick {
        button: MouseButton,
    },
    #[allow(dead_code)]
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

#[cfg(target_os = "macos")]
pub fn launch_agent_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{BUNDLE_ID}.plist"))
}

#[cfg(target_os = "macos")]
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

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use crate::keymap::{win_scancode_to_keycode, win_vk_to_keycode};
    use std::{
        cell::RefCell,
        collections::HashSet,
        sync::{
            atomic::{AtomicU32, Ordering},
            Arc,
        },
        thread,
    };
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{
            Foundation::{
                CloseHandle, GlobalFree, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
            },
            Graphics::Gdi::{
                GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            },
            System::{
                DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
                LibraryLoader::GetModuleHandleW,
                Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
                Registry::{
                    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
                    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
                },
                Threading::{
                    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
                    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                },
            },
            UI::{
                Input::{
                    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
                    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
                },
                Shell::ShellExecuteW,
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos,
                    GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId,
                    PostThreadMessageW, RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG,
                    RI_KEY_BREAK, RI_KEY_E0, RI_MOUSE_LEFT_BUTTON_DOWN,
                    RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_DOWN, SW_SHOWNORMAL,
                    WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT, WM_QUIT, WNDCLASSW,
                },
            },
        },
    };

    const CF_UNICODETEXT: u32 = 13;

    pub fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    thread_local! {
        static RAW_TX: RefCell<Option<Sender<InputEvent>>> = const { RefCell::new(None) };
        static HELD_KEYS: RefCell<HashSet<u16>> = RefCell::new(HashSet::new());
        static LAST_CURSOR: RefCell<Option<(i32, i32)>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn raw_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_INPUT {
            handle_raw_input(HRAWINPUT(lparam.0 as *mut core::ffi::c_void));
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe fn handle_raw_input(hraw: HRAWINPUT) {
        let mut size: u32 = 0;
        let hdr_sz = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        if GetRawInputData(hraw, RID_INPUT, None, &mut size, hdr_sz) != 0 || size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        if GetRawInputData(
            hraw,
            RID_INPUT,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            &mut size,
            hdr_sz,
        ) == u32::MAX
        {
            return;
        }
        let raw = &*(buf.as_ptr() as *const RAWINPUT);
        let rtype = raw.header.dwType;

        if rtype == RIM_TYPEKEYBOARD.0 {
            let kb = raw.data.keyboard;
            let flags = kb.Flags as u32;
            let is_break = (flags & RI_KEY_BREAK) != 0;
            let is_e0 = (flags & RI_KEY_E0) != 0;
            let keycode =
                win_scancode_to_keycode(kb.MakeCode, is_e0).or_else(|| win_vk_to_keycode(kb.VKey));
            if let Some(code) = keycode {
                if is_break {
                    HELD_KEYS.with(|s| {
                        s.borrow_mut().remove(&code);
                    });
                } else {
                    let autorepeat = HELD_KEYS.with(|s| !s.borrow_mut().insert(code));
                    RAW_TX.with(|cell| {
                        if let Some(tx) = cell.borrow().as_ref() {
                            let _ = tx.send(InputEvent::KeyDown {
                                keycode: code,
                                autorepeat,
                            });
                        }
                    });
                }
            }
        } else if rtype == RIM_TYPEMOUSE.0 {
            let m = raw.data.mouse;
            let btn_flags = m.Anonymous.Anonymous.usButtonFlags as u32;
            RAW_TX.with(|cell| {
                let borrow = cell.borrow();
                let Some(tx) = borrow.as_ref() else {
                    return;
                };
                if (btn_flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 {
                    let _ = tx.send(InputEvent::MouseClick {
                        button: MouseButton::Left,
                    });
                }
                if (btn_flags & RI_MOUSE_RIGHT_BUTTON_DOWN) != 0 {
                    let _ = tx.send(InputEvent::MouseClick {
                        button: MouseButton::Right,
                    });
                }
                if (btn_flags & RI_MOUSE_MIDDLE_BUTTON_DOWN) != 0 {
                    let _ = tx.send(InputEvent::MouseClick {
                        button: MouseButton::Middle,
                    });
                }
                if m.lLastX != 0 || m.lLastY != 0 {
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt).is_ok() {
                        let moved = LAST_CURSOR.with(|c| {
                            let mut cur = c.borrow_mut();
                            let prev = *cur;
                            *cur = Some((pt.x, pt.y));
                            prev != Some((pt.x, pt.y))
                        });
                        if moved {
                            let _ = tx.send(InputEvent::MouseMove {
                                x: pt.x as f64,
                                y: pt.y as f64,
                            });
                        }
                    }
                }
            });
        }
    }

    pub struct InputListener {
        thread_id: Arc<AtomicU32>,
    }

    impl InputListener {
        pub fn start(tx: Sender<InputEvent>) -> Option<Self> {
            let thread_id = Arc::new(AtomicU32::new(0));
            let tid_clone = Arc::clone(&thread_id);
            let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();

            let _ = thread::Builder::new()
                .name("openclack-rawinput".into())
                .spawn(move || unsafe {
                    tid_clone.store(GetCurrentThreadId(), Ordering::SeqCst);
                    let hinst = GetModuleHandleW(None).unwrap_or_default();
                    let cls_name = to_wide("OpenClackRawInputSink");
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(raw_wnd_proc),
                        hInstance: hinst.into(),
                        lpszClassName: PCWSTR(cls_name.as_ptr()),
                        ..Default::default()
                    };
                    let _ = RegisterClassW(&wc);
                    let hwnd = match CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        PCWSTR(cls_name.as_ptr()),
                        PCWSTR::null(),
                        WINDOW_STYLE(0),
                        0,
                        0,
                        0,
                        0,
                        HWND_MESSAGE,
                        None,
                        hinst,
                        None,
                    ) {
                        Ok(h) => h,
                        Err(_) => {
                            let _ = ready_tx.send(false);
                            return;
                        }
                    };

                    let devices = [
                        RAWINPUTDEVICE {
                            usUsagePage: 0x01, // Generic Desktop
                            usUsage: 0x06,     // Keyboard
                            dwFlags: RIDEV_INPUTSINK,
                            hwndTarget: hwnd,
                        },
                        RAWINPUTDEVICE {
                            usUsagePage: 0x01, // Generic Desktop
                            usUsage: 0x02,     // Mouse
                            dwFlags: RIDEV_INPUTSINK,
                            hwndTarget: hwnd,
                        },
                    ];
                    if RegisterRawInputDevices(
                        &devices,
                        std::mem::size_of::<RAWINPUTDEVICE>() as u32,
                    )
                    .is_err()
                    {
                        let _ = ready_tx.send(false);
                        return;
                    }

                    RAW_TX.with(|cell| *cell.borrow_mut() = Some(tx));
                    let _ = ready_tx.send(true);

                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    RAW_TX.with(|cell| *cell.borrow_mut() = None);
                });

            if ready_rx.recv().unwrap_or(false) {
                Some(Self { thread_id })
            } else {
                None
            }
        }
    }

    impl Drop for InputListener {
        fn drop(&mut self) {
            let tid = self.thread_id.load(Ordering::SeqCst);
            if tid != 0 {
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    pub fn open_url(url: &str) {
        let verb = to_wide("open");
        let target = to_wide(url);
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn open_path(path: &Path) {
        let _ = fs::create_dir_all(path);
        let verb = to_wide("open");
        let target = to_wide(&path.to_string_lossy());
        unsafe {
            let _ = ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn copy_to_clipboard(text: &str) {
        let wide = to_wide(text);
        let byte_len = wide.len() * 2;
        unsafe {
            if OpenClipboard(None).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) {
                let ptr = GlobalLock(hmem) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                    let _ = GlobalUnlock(hmem);
                    if SetClipboardData(CF_UNICODETEXT, windows::Win32::Foundation::HANDLE(hmem.0))
                        .is_err()
                    {
                        let _ = GlobalFree(HGLOBAL(hmem.0));
                    }
                } else {
                    let _ = GlobalFree(HGLOBAL(hmem.0));
                }
            }
            let _ = CloseClipboard();
        }
    }

    pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
        let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let val_name = to_wide("OpenClack");
        unsafe {
            let mut hkey = HKEY::default();
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
            .ok()
            .map_err(|e| format!("打开注册表启动项失败：{e}"))?;

            let res = if !enabled {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
                Ok(())
            } else {
                let exe = std::env::current_exe()
                    .map(|p| format!("\"{}\"", p.to_string_lossy()))
                    .map_err(|e| format!("定位可执行文件失败：{e}"))?;
                let wide = to_wide(&exe);
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes))
                    .ok()
                    .map_err(|e| format!("写入注册表启动项失败：{e}"))
            };
            let _ = RegCloseKey(hkey);
            res
        }
    }

    pub fn frontmost_target_is_fullscreen(target_ids: &[String]) -> bool {
        if target_ids.is_empty() {
            return false;
        }
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == 0 {
                return false;
            }
            let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                proc_h,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(proc_h);
            if !ok {
                return false;
            }
            let exe_path = String::from_utf16_lossy(&buf[..len as usize]);
            let exe_name = Path::new(&exe_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let matched = target_ids.iter().any(|t| {
                let tl = t.to_ascii_lowercase();
                tl == exe_name || tl == exe_path.to_ascii_lowercase()
            });
            if !matched {
                return false;
            }
            let mut wr = RECT::default();
            if GetWindowRect(fg, &mut wr).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let mr = mi.rcMonitor;
            wr.left <= mr.left + 2
                && wr.top <= mr.top + 2
                && wr.right >= mr.right - 2
                && wr.bottom >= mr.bottom - 2
        }
    }
}

#[cfg(target_os = "windows")]
pub use win::*;
