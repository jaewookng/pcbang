//! Keeps a customer on the lock screen: swallows the keys that lead out of a full-screen window,
//! blacks out other monitors and stays in front. Windows only, elsewhere it does nothing.
//! Ctrl+Alt+Del belongs to Windows itself and cannot be blocked from here.

/// Whether a key press leads out of the lock screen. `vk` is a Windows virtual-key code.
#[cfg(any(windows, test))]
fn leads_out(vk: u32, alt: bool, ctrl: bool) -> bool {
    match vk {
        0x5B..=0x5D => true,                                         // both Windows keys, menu key
        0xA6..=0xAC | 0xB4..=0xB7 => true,                           // keys that open a browser, mail or a player
        0x09 | 0x20 | 0x73 => alt,                                   // Tab, Space, F4
        0x1B => alt || ctrl,                                         // Esc: Start menu and Task Manager
        0x4A | 0x4E | 0x4F | 0x50 | 0x53 | 0x54 | 0x57 => ctrl,      // J N O P S T W: browser windows and file dialogs
        _ => false,
    }
}

pub use system::Lock;

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::sync::mpsc;
    use std::thread::JoinHandle;

    use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    use windows::Win32::UI::Accessibility::{FILTERKEYS, SKF_HOTKEYACTIVE, SKF_STICKYKEYSON, STICKYKEYS, TOGGLEKEYS};
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, GetAsyncKeyState, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::*;

    type Area = (PhysicalPosition<i32>, PhysicalSize<u32>);

    /// Locked for as long as this value exists.
    pub struct Lock {
        thread: u32,
        handle: Option<JoinHandle<()>>,
    }

    impl Lock {
        pub fn engage(window: &WebviewWindow) -> tauri::Result<Self> {
            // Everything that needs the main thread is asked here and not from the new thread, which
            // the main thread waits for when the lock is released.
            let main = window.primary_monitor()?.map(|m| *m.position());
            let others = window.available_monitors()?.iter().filter(|m| Some(*m.position()) != main).map(|m| (*m.position(), *m.size())).collect();
            let hwnd = window.hwnd()?.0 as isize;
            let window = window.clone();
            let (ready, wait) = mpsc::channel();
            let handle = std::thread::spawn(move || unsafe { guard(window, hwnd, others, ready) });
            Ok(Self { thread: wait.recv().unwrap_or_default(), handle: Some(handle) })
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            // SAFETY: posting to a thread that is already gone fails harmlessly.
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    /// A keyboard hook is called on the thread that installed it and has to answer fast, so it gets
    /// a thread of its own with nothing else to do.
    unsafe fn guard(window: WebviewWindow, hwnd: isize, others: Vec<Area>, ready: mpsc::Sender<u32>) {
        let instance = GetModuleHandleW(None).map(HINSTANCE::from).unwrap_or_default();
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(instance), 0);
        let shortcuts = Shortcuts::pause();
        let covers = cover(instance, &others);
        let timer = SetTimer(None, 0, 500, None);
        let _ = ready.send(GetCurrentThreadId());

        let mut in_front = true;
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_TIMER && message.hwnd.is_invalid() {
                in_front = stay_in_front(&window, HWND(hwnd as *mut c_void), !in_front);
            }
            DispatchMessageW(&message);
        }

        let _ = KillTimer(None, timer);
        for cover in covers {
            let _ = DestroyWindow(cover);
        }
        shortcuts.resume();
        if let Ok(hook) = hook {
            let _ = UnhookWindowsHookEx(hook);
        }
    }

    unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let key = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let alt = key.flags.contains(LLKHF_ALTDOWN);
            let ctrl = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0;
            if super::leads_out(key.vkCode, alt, ctrl) {
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    /// A game, a launcher or a pop-up may have come to the front since the last look. Returns whether
    /// the lock was still there. If it was not the last time either, `again` is set.
    unsafe fn stay_in_front(window: &WebviewWindow, hwnd: HWND, again: bool) -> bool {
        let mut owner = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner));
        let in_front = owner == GetCurrentProcessId();
        if in_front && !behind_taskbar(hwnd) {
            return true;
        }
        if again && !in_front {
            // The Start menu and the overview of all windows make way for a key, not for a window.
            // A swipe on a touchpad opens them too, and the keyboard hook does not hear of that.
            for flags in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
                keybd_event(VK_ESCAPE.0 as u8, 0, flags, 0);
            }
        }
        // Asynchronous, because the main thread may be waiting for this one.
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
        if !in_front {
            let _ = window.set_focus();
        }
        in_front
    }

    /// Windows moves the taskbar behind a window that fills the screen, but not always at once.
    unsafe fn behind_taskbar(hwnd: HWND) -> bool {
        let next = |window: HWND| GetWindow(window, GW_HWNDPREV).ok();
        // The order may change meanwhile, so there is a limit to how long this follows it.
        FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).is_ok_and(|bar| std::iter::successors(next(hwnd), |w| next(*w)).take(500).any(|w| w == bar))
    }

    unsafe fn cover(instance: HINSTANCE, others: &[Area]) -> Vec<HWND> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(plain),
            hInstance: instance,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: w!("PCBangCover"),
            ..Default::default()
        };
        RegisterClassW(&class); // fails from the second lock on, when the class is already there
        others
            .iter()
            .filter_map(|(at, size)| {
                let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
                CreateWindowExW(style, class.lpszClassName, None, WS_POPUP | WS_VISIBLE, at.x, at.y, size.width as i32, size.height as i32, None, None, Some(instance), None).ok()
            })
            .collect()
    }

    unsafe extern "system" fn plain(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        DefWindowProcW(hwnd, message, wparam, lparam)
    }

    /// Pressing Shift five times offers a link into Windows settings, as do holding Shift and Num
    /// Lock. The shortcuts are off while the PC is locked. A feature that is in use stays on.
    struct Shortcuts {
        sticky: STICKYKEYS,
        toggle: TOGGLEKEYS,
        filter: FILTERKEYS,
    }

    // The same two bits mean "in use" and "shortcut" for all three features.
    const IN_USE: u32 = SKF_STICKYKEYSON.0;
    const SHORTCUT: u32 = SKF_HOTKEYACTIVE.0;

    impl Shortcuts {
        unsafe fn pause() -> Self {
            let mut now = Self {
                sticky: STICKYKEYS { cbSize: size_of::<STICKYKEYS>() as u32, ..Default::default() },
                toggle: TOGGLEKEYS { cbSize: size_of::<TOGGLEKEYS>() as u32, ..Default::default() },
                filter: FILTERKEYS { cbSize: size_of::<FILTERKEYS>() as u32, ..Default::default() },
            };
            parameters(SPI_GETSTICKYKEYS, &mut now.sticky);
            parameters(SPI_GETTOGGLEKEYS, &mut now.toggle);
            parameters(SPI_GETFILTERKEYS, &mut now.filter);
            let (mut sticky, mut toggle, mut filter) = (now.sticky, now.toggle, now.filter);
            if sticky.dwFlags.0 & IN_USE == 0 {
                sticky.dwFlags.0 &= !SHORTCUT;
                parameters(SPI_SETSTICKYKEYS, &mut sticky);
            }
            if toggle.dwFlags & IN_USE == 0 {
                toggle.dwFlags &= !SHORTCUT;
                parameters(SPI_SETTOGGLEKEYS, &mut toggle);
            }
            if filter.dwFlags & IN_USE == 0 {
                filter.dwFlags &= !SHORTCUT;
                parameters(SPI_SETFILTERKEYS, &mut filter);
            }
            now
        }

        unsafe fn resume(mut self) {
            parameters(SPI_SETSTICKYKEYS, &mut self.sticky);
            parameters(SPI_SETTOGGLEKEYS, &mut self.toggle);
            parameters(SPI_SETFILTERKEYS, &mut self.filter);
        }
    }

    unsafe fn parameters<T>(action: SYSTEM_PARAMETERS_INFO_ACTION, value: &mut T) {
        let _ = SystemParametersInfoW(action, size_of::<T>() as u32, Some((value as *mut T).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
}

#[cfg(not(windows))]
mod system {
    pub struct Lock;

    impl Lock {
        pub fn engage(_: &tauri::WebviewWindow) -> tauri::Result<Self> {
            Ok(Self)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::leads_out;

    #[test]
    fn ways_out_are_blocked() {
        const PLAIN: (bool, bool) = (false, false);
        const ALT: (bool, bool) = (true, false);
        const CTRL: (bool, bool) = (false, true);
        for (what, vk, (alt, ctrl)) in [
            ("Win", 0x5B, PLAIN),
            ("Alt+Tab", 0x09, ALT),
            ("Alt+F4", 0x73, ALT),
            ("Alt+Space", 0x20, ALT),
            ("Alt+Esc", 0x1B, ALT),
            ("Ctrl+Esc and Ctrl+Shift+Esc", 0x1B, CTRL),
            ("Ctrl+P", 0x50, CTRL),
        ] {
            assert!(leads_out(vk, alt, ctrl), "{what}");
        }
        for (what, vk, (alt, ctrl)) in [
            ("Tab between fields", 0x09, PLAIN),
            ("space in a name", 0x20, PLAIN),
            ("Esc closes a dialog", 0x1B, PLAIN),
            ("letters", 0x50, PLAIN),
            ("Ctrl+V", 0x56, CTRL),
            ("Hangul key", 0x15, ALT),
            ("volume", 0xAF, PLAIN),
        ] {
            assert!(!leads_out(vk, alt, ctrl), "{what}");
        }
    }
}
