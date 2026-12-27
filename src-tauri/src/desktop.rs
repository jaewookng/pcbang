//! The windows of games: asking them to close, and giving them the keyboard. A service cannot do that, because Windows
//! keeps it away from what people see.

pub use platform::{ask_to_close, bring_up, front, session, windows};

#[cfg(windows)]
mod platform {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindowAsync,
        GWL_EXSTYLE, SW_RESTORE, WINDOW_EX_STYLE, WM_CLOSE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    /// The number that Windows has given to whoever is signed in here.
    pub fn session() -> u32 {
        let mut session = 0;
        // SAFETY: the number outlives the call, and stays 0 if it fails.
        unsafe {
            let _ = ProcessIdToSessionId(std::process::id(), &mut session);
        }
        session
    }

    /// All windows that can be seen, from the uppermost down, and the program of each.
    fn all_windows() -> Vec<(u32, HWND)> {
        unsafe extern "system" fn each(window: HWND, all: LPARAM) -> BOOL {
            // SAFETY: this is the list that EnumWindows was given below, which waits until this is done.
            unsafe {
                if IsWindowVisible(window).as_bool() {
                    (*(all.0 as *mut Vec<(u32, HWND)>)).push((program_of(window), window));
                }
            }
            true.into()
        }
        let mut all: Vec<(u32, HWND)> = Vec::new();
        // SAFETY: the list outlives the call.
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&raw mut all as isize));
        }
        all
    }

    fn program_of(window: HWND) -> u32 {
        let mut id = 0;
        // SAFETY: the number outlives the call, and stays 0 if the window is gone.
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut id));
        }
        id
    }

    fn is(window: HWND, style: WINDOW_EX_STYLE) -> bool {
        // SAFETY: a plain call, which returns 0 if the window is gone.
        unsafe { GetWindowLongW(window, GWL_EXSTYLE) as u32 & style.0 != 0 }
    }

    /// The same as the X of the window, so a game can still ask whether to save.
    pub fn ask_to_close(programs: &[u32]) {
        for (_, window) in all_windows().into_iter().filter(|(program, _)| programs.contains(program)) {
            // SAFETY: a plain message, which nobody gets if the window is gone.
            unsafe {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// The windows of these programs that somebody may want to use, from the uppermost down, and the program of each.
    pub fn windows(programs: &[u32]) -> Vec<(u32, isize)> {
        if programs.is_empty() {
            return Vec::new();
        }
        let wanted = |(program, window): &(u32, HWND)| programs.contains(program) && !is(*window, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
        all_windows().into_iter().filter(wanted).map(|(program, window)| (program, window.0 as isize)).collect()
    }

    /// The window that has the keyboard, and whether it is the strip: nothing else of this app is on top of all others.
    pub fn front() -> (isize, bool) {
        // SAFETY: a plain call.
        let window = unsafe { GetForegroundWindow() };
        (window.0 as isize, program_of(window) == std::process::id() && is(window, WS_EX_TOPMOST))
    }

    /// Gives a window the keyboard. Windows only lets a program do so that has it.
    pub fn bring_up(window: isize) {
        let window = HWND(window as _);
        // SAFETY: plain calls, which do nothing if the window is gone.
        unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindowAsync(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
    }
}

/// While developing on a Mac or Linux machine, there is nothing to look at.
#[cfg(not(windows))]
mod platform {
    pub fn session() -> u32 {
        1
    }

    pub fn ask_to_close(_: &[u32]) {}

    pub fn windows(_: &[u32]) -> Vec<(u32, isize)> {
        Vec::new()
    }

    pub fn front() -> (isize, bool) {
        (0, false)
    }

    pub fn bring_up(_: isize) {}
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;

    #[test]
    fn a_program_without_a_window() {
        let mut child = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).creation_flags(0x0800_0000).spawn().unwrap();
        ask_to_close(&[child.id()]);
        assert!(windows(&[child.id()]).is_empty() && !front().1, "it has no window, and this is not the strip");
        child.kill().unwrap();
    }
}
