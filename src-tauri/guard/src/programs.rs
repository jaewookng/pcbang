//! The programs that run on this PC, whoever started them, and how to end one.

use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub id: u32,
    /// Such as `Overwatch.exe`.
    pub file: String,
    /// Some do not let anybody see where they are.
    pub path: Option<PathBuf>,
    /// Seconds since 1970.
    pub started: i64,
    /// Only for Java, which runs all kinds of things under the same name.
    pub command: String,
    /// The name that the Store starts it by, if it comes from there.
    pub app: String,
    /// What its file was called when it was made, if the file says so. Empty if it still has that name.
    pub born: String,
    /// Which of those who are signed in it belongs to. 0 is Windows itself.
    pub session: u32,
}

pub use platform::{end, product, Programs};

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr;

    use windows::core::{w, HSTRING, PCWSTR, PWSTR};
    use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, LUID, UNICODE_STRING, WIN32_ERROR};
    use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES};
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    use super::Program;
    use crate::pc::is_here;

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// What is known about a program never changes, so each is asked once.
    #[derive(Default)]
    pub struct Programs(HashMap<(u32, String), Program>);

    impl Programs {
        pub fn new() -> Self {
            may_end_all();
            Self::default()
        }

        pub fn look(&mut self) -> Vec<Program> {
            let list = list();
            self.0.retain(|(id, file), _| list.iter().any(|(i, f)| i == id && f == file));
            list.into_iter().map(|(id, file)| self.0.entry((id, file.clone())).or_insert_with(|| about(id, file)).clone()).collect()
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

    fn about(id: u32, file: String) -> Program {
        let mut program = Program { id, file, ..Program::default() };
        let mut name = [0; 1024];
        let mut length = name.len() as u32;
        let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: the buffers and the times outlive the calls, and the lengths are those of the buffers.
        unsafe {
            let _ = ProcessIdToSessionId(id, &mut program.session);
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(Handle) else { return program };
            if QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length).is_ok() {
                program.path = Some(String::from_utf16_lossy(&name[..length as usize]).into());
            }
            if GetProcessTimes(handle.0, &mut started, &mut ended, &mut kernel, &mut user).is_ok() {
                program.started = seconds(started);
            }
            if program.session != 0 {
                let born = program.path.as_deref().filter(|path| is_here(path)).and_then(born);
                program.born = born.filter(|born| !born.eq_ignore_ascii_case(&program.file)).unwrap_or_default();
            }
            if ["java.exe", "javaw.exe"].iter().any(|java| program.file.eq_ignore_ascii_case(java)) {
                program.command = command(handle.0).unwrap_or_default();
            }
            let mut length = name.len() as u32;
            if GetApplicationUserModelId(handle.0, &mut length, Some(PWSTR(name.as_mut_ptr()))) == WIN32_ERROR(0) && length > 1 {
                program.app = String::from_utf16_lossy(&name[..length as usize - 1]);
            }
        }
        program
    }

    /// Windows counts tenths of microseconds since 1601.
    fn seconds(time: FILETIME) -> i64 {
        let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        (ticks / 10_000_000) as i64 - 11_644_473_600
    }

    /// The line that a program was started with.
    fn command(program: HANDLE) -> Option<String> {
        const COMMAND_LINE: PROCESSINFOCLASS = PROCESSINFOCLASS(60);
        let mut buffer = vec![0_u64; 9 * 1024]; // a line has 32,767 letters at most
        let mut length = 0;
        // SAFETY: the buffer outlives the call and is aligned for the structure, which points into the same buffer.
        unsafe {
            NtQueryInformationProcess(program, COMMAND_LINE, buffer.as_mut_ptr().cast(), size_of_val(&*buffer) as u32, &mut length).ok().ok()?;
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            (!text.Buffer.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(text.Buffer.0, usize::from(text.Length) / 2)))
        }
    }

    /// A service has the right to end any program, but has to claim it first.
    fn may_end_all() {
        // SAFETY: the structures outlive the calls, and the handle is closed once.
        unsafe {
            let mut token = HANDLE::default();
            let mut right = LUID::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token).is_err() {
                return;
            }
            let token = Handle(token);
            if LookupPrivilegeValueW(PCWSTR::null(), w!("SeDebugPrivilege"), &mut right).is_ok() {
                let rights = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: right, Attributes: SE_PRIVILEGE_ENABLED }] };
                let _ = AdjustTokenPrivileges(token.0, false, Some(&rights), 0, None, None);
            }
        }
    }

    /// Not all of them can be: some games protect themselves.
    pub fn end(program: u32) {
        // SAFETY: a plain call with a handle of our own.
        unsafe {
            if let Ok(program) = OpenProcess(PROCESS_TERMINATE, false, program).map(Handle) {
                let _ = TerminateProcess(program.0, 1);
            }
        }
    }

    /// What a program calls itself.
    pub fn product(path: &Path) -> Option<String> {
        detail(path, &["ProductName", "FileDescription"])
    }

    /// Such as `retroarch.exe`, even if somebody has renamed it. For a program in more languages, Windows adds `.mui`.
    pub fn born(path: &Path) -> Option<String> {
        let name = detail(path, &["OriginalFilename"])?.to_lowercase();
        Some(name.trim_end_matches(".mui").to_owned()).filter(|name| name.ends_with(".exe"))
    }

    /// The first of these that the details in the file have.
    fn detail(path: &Path, fields: &[&str]) -> Option<String> {
        let file = HSTRING::from(path);
        // SAFETY: Windows writes no more than the size it named, and what it returns points into that buffer.
        unsafe {
            let size = GetFileVersionInfoSizeW(&file, None);
            if size == 0 {
                return None;
            }
            let mut details = vec![0_u8; size as usize];
            GetFileVersionInfoW(&file, None, size, details.as_mut_ptr().cast()).ok()?;
            let ask = |what: &str| {
                let (mut value, mut length) = (ptr::null_mut::<c_void>(), 0);
                let found = VerQueryValueW(details.as_ptr().cast(), &HSTRING::from(what), &mut value, &mut length).as_bool();
                (found && length > 0 && !value.is_null()).then_some((value, length as usize))
            };
            let (languages, length) = ask(r"\VarFileInfo\Translation")?;
            let language = std::slice::from_raw_parts(languages.cast::<u16>(), length / 2).get(..2)?;
            fields.iter().find_map(|field| {
                let (text, length) = ask(&format!(r"\StringFileInfo\{:04x}{:04x}\{field}", language[0], language[1]))?;
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(text.cast::<u16>(), length));
                let text = text.trim_matches(['\0', ' ']);
                (!text.is_empty()).then(|| text.to_owned())
            })
        }
    }
}

/// While developing on a Mac or Linux machine there are no games. Programs in the folder that `PCBANG_GAMES` names
/// stand in for them, and nothing else is ever looked at or ended.
#[cfg(not(windows))]
mod platform {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::SystemTime;

    use super::Program;

    #[derive(Default)]
    pub struct Programs(Option<PathBuf>);

    impl Programs {
        pub fn new() -> Self {
            Self(std::env::var_os("PCBANG_GAMES").map(PathBuf::from).filter(|folder| folder.is_absolute() && folder.components().count() > 2))
        }

        pub fn look(&mut self) -> Vec<Program> {
            let Some(folder) = &self.0 else { return Vec::new() };
            let Ok(list) = Command::new("ps").args(["-axo", "pid=,etime=,comm="]).output() else { return Vec::new() };
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64);
            let text = String::from_utf8_lossy(&list.stdout);
            text.lines().filter_map(|line| one(line, now)).filter(|p| p.path.as_ref().is_some_and(|path| path.starts_with(folder))).collect()
        }
    }

    /// Such as `  4711 01:02:03 /games/cs2.exe`.
    fn one(line: &str, now: i64) -> Option<Program> {
        let (id, rest) = line.trim_start().split_once(char::is_whitespace)?;
        let (age, path) = rest.trim_start().split_once(char::is_whitespace)?;
        let age = age.split([':', '-']).filter_map(|n| n.parse::<i64>().ok()).fold(0, |sum, n| sum * 60 + n);
        // Linux only has the first letters of the name there, and the whole path elsewhere.
        let path = std::fs::read_link(format!("/proc/{id}/exe")).unwrap_or_else(|_| PathBuf::from(path.trim()));
        Some(Program { id: id.parse().ok()?, file: path.file_name()?.to_string_lossy().into(), path: Some(path), started: now - age, session: 1, ..Program::default() })
    }

    pub fn end(program: u32) {
        let ours = Programs::new().look().iter().any(|p| p.id == program);
        if ours {
            let _ = Command::new("kill").args(["-9", &program.to_string()]).status();
        }
    }

    pub fn product(_: &Path) -> Option<String> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::platform::born;
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::path::Path;

    #[test]
    fn sees_a_program_and_ends_it() {
        let mut child = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).creation_flags(0x0800_0000).spawn().unwrap();
        let mut programs = Programs::new();
        let all = programs.look();
        let ping = all.iter().find(|p| p.id == child.id()).expect("in the list");
        assert!(ping.file.eq_ignore_ascii_case("ping.exe") && ping.path.as_ref().is_some_and(|p| p.is_file()), "{ping:?}");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!((now - 60..=now + 1).contains(&ping.started) && ping.app.is_empty() && ping.command.is_empty(), "{ping:?}");
        end(child.id());
        assert_eq!(child.wait().unwrap().code(), Some(1));
        assert!(programs.look().iter().all(|p| p.id != child.id()));
    }

    #[test]
    fn programs_say_what_they_are() {
        let windows = std::env::var_os("windir").unwrap();
        let explorer = Path::new(&windows).join("explorer.exe");
        let name = product(&explorer).unwrap();
        assert!(name.contains("Windows"), "{name}");
        assert_eq!(born(&explorer).as_deref(), Some("explorer.exe"));
        assert_eq!((product(Path::new("nowhere.exe")), born(Path::new("nowhere.exe"))), (None, None));
    }
}
