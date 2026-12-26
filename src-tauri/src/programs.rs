//! The programs that run on this PC, their windows, and how to end one. Only the games among them are ever looked at
//! twice.

use std::path::PathBuf;
use std::time::Duration;

pub struct Program {
    pub id: u32,
    /// Such as `Overwatch.exe`.
    pub file: String,
    /// Some do not let anybody see where they are.
    pub path: Option<PathBuf>,
    pub age: Duration,
}

pub use platform::{ask_to_close, bring_up, end, front, windows, Programs};

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindowAsync,
        GWL_EXSTYLE, SW_RESTORE, WINDOW_EX_STYLE, WM_CLOSE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    use super::Program;

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Where a program is and when it started never changes, so each is asked once.
    #[derive(Default)]
    pub struct Programs(HashMap<(u32, String), (Option<PathBuf>, Option<SystemTime>)>);

    impl Programs {
        pub fn look(&mut self) -> Vec<Program> {
            let list = list();
            self.0.retain(|(id, file), _| list.iter().any(|(i, f)| i == id && f == file));
            let known = &mut self.0;
            let now = SystemTime::now();
            list.into_iter()
                .map(|(id, file)| {
                    let (path, started) = known.entry((id, file.clone())).or_insert_with(|| about(id));
                    let age = started.and_then(|s| now.duration_since(s).ok()).unwrap_or_default();
                    Program { id, file, path: path.clone(), age }
                })
                .collect()
        }
    }

    fn list() -> Vec<(u32, String)> {
        let mut out = Vec::new();
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        // SAFETY: the structure has its size filled in, as Windows wants it, and outlives the calls.
        unsafe {
            let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Handle) else { return out };
            let mut more = Process32FirstW(list.0, &mut entry);
            while more.is_ok() {
                let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
                more = Process32NextW(list.0, &mut entry);
            }
        }
        out
    }

    fn about(id: u32) -> (Option<PathBuf>, Option<SystemTime>) {
        let mut name = [0; 1024];
        let mut length = name.len() as u32;
        let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: the buffer and the times outlive the calls, and the length is the one of the buffer.
        unsafe {
            let Ok(program) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(Handle) else { return (None, None) };
            let path = QueryFullProcessImageNameW(program.0, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length).ok();
            let path = path.map(|()| String::from_utf16_lossy(&name[..length as usize]).into());
            let times = GetProcessTimes(program.0, &mut started, &mut ended, &mut kernel, &mut user).ok();
            (path, times.and_then(|()| time(started)))
        }
    }

    /// Windows counts tenths of microseconds since 1601.
    fn time(time: FILETIME) -> Option<SystemTime> {
        let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        UNIX_EPOCH.checked_add(Duration::from_millis((ticks / 10_000).checked_sub(11_644_473_600_000)?))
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

    /// Not all of them can be: some games protect themselves, and one that runs as administrator is out of reach.
    pub fn end(program: u32) {
        // SAFETY: a plain call with a handle of our own.
        unsafe {
            if let Ok(program) = OpenProcess(PROCESS_TERMINATE, false, program).map(Handle) {
                let _ = TerminateProcess(program.0, 1);
            }
        }
    }
}

/// While developing on a Mac or Linux machine, there is nothing to look at.
#[cfg(not(windows))]
mod platform {
    #[derive(Default)]
    pub struct Programs;

    impl Programs {
        pub fn look(&mut self) -> Vec<super::Program> {
            Vec::new()
        }
    }

    pub fn ask_to_close(_: &[u32]) {}

    pub fn end(_: u32) {}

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
    fn sees_a_program_and_ends_it() {
        let mut child = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).creation_flags(0x0800_0000).spawn().unwrap();
        let mut programs = Programs::default();
        let all = programs.look();
        let ping = all.iter().find(|p| p.id == child.id()).expect("in the list");
        assert!(ping.file.eq_ignore_ascii_case("ping.exe") && ping.path.as_ref().is_some_and(|p| p.is_file()), "{} at {:?}", ping.file, ping.path);
        assert!(ping.age < Duration::from_secs(60) && all.iter().any(|p| p.id == std::process::id()));
        ask_to_close(&[child.id()]);
        assert!(windows(&[child.id()]).is_empty() && !front().1, "it has no window, and this is not the strip");
        end(child.id());
        assert_eq!(child.wait().unwrap().code(), Some(1));
        assert!(programs.look().iter().all(|p| p.id != child.id()));
    }
}
