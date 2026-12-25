//! Starts games by id and closes them again. Paths come from `games.json` on this PC and never from
//! the network, so whoever can fake the server still cannot run a program of their choice here.

use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Deserialize)]
struct Game {
    id: String,
    /// May contain variables such as `%LOCALAPPDATA%`, and so may the arguments.
    path: String,
    /// Written as in the target line of a Windows shortcut.
    #[serde(default)]
    args: String,
}

#[derive(Default)]
pub struct Games {
    list: Vec<Game>,
    running: Option<job::Job>,
}

impl Games {
    /// The first of these files that exists wins.
    pub fn load(files: &[PathBuf]) -> Self {
        let Some(file) = files.iter().find(|f| f.exists()) else { return Self::default() };
        let list = std::fs::read(file).map_err(|e| e.to_string()).and_then(|text| {
            // Notepad may put a byte order mark in front.
            serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)).map_err(|e| e.to_string())
        });
        match list {
            Ok(list) => Self { list, running: None },
            Err(problem) => {
                eprintln!("{}: {problem}", file.display());
                Self::default()
            }
        }
    }

    pub fn installed(&self) -> Vec<String> {
        self.list.iter().filter(|g| Path::new(&expand(&g.path)).is_file()).map(|g| g.id.clone()).collect()
    }

    pub fn launch(&mut self, id: &str) -> Result<(), &'static str> {
        let game = self.list.iter().find(|g| g.id == id).ok_or("no_such_game")?;
        if self.running.is_none() {
            self.running = Some(job::Job::new().ok_or("launch_failed")?);
        }
        let started = self.running.as_ref().is_some_and(|job| job.start(Path::new(&expand(&game.path)), &expand(&game.args)));
        started.then_some(()).ok_or("launch_failed")
    }

    /// Closes everything that was started since the last time, and whatever those programs started.
    pub fn close(&mut self) {
        self.running = None;
    }
}

/// Fills in `%NAME%` from the environment. Unknown names stay as they are.
fn expand(text: &str) -> String {
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or_default().to_owned();
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(value), Some(rest)) => out += &(value + rest),
            (_, Some(rest)) => out += &format!("%{name}%{rest}"),
            (_, None) => out += &format!("%{name}"),
        }
    }
    out
}

#[cfg(windows)]
mod job {
    use std::path::Path;

    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

    /// A Windows job: a program started in it takes its children in too, and closing the job ends
    /// them all. That also holds if this app is killed, so killing it does not buy free play.
    pub struct Job(HANDLE);

    // SAFETY: a job handle may be used from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub fn new() -> Option<Self> {
            // SAFETY: plain calls with a correctly sized structure that lives across them.
            unsafe {
                let job = Self(CreateJobObjectW(None, None).ok()?);
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                // Without "breakaway ok", launchers that ask for it would fail to start their games.
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
                SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32).ok()?;
                Some(job)
            }
        }

        /// Starts a program the way a double-click does, which lets games ask for administrator rights.
        pub fn start(&self, program: &Path, args: &str) -> bool {
            let file = HSTRING::from(program);
            let folder = HSTRING::from(program.parent().unwrap_or(program));
            let args = HSTRING::from(args);
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
                lpFile: windows::core::PCWSTR(file.as_ptr()),
                lpParameters: windows::core::PCWSTR(args.as_ptr()),
                lpDirectory: windows::core::PCWSTR(folder.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: the strings outlive the call, and the process handle is closed exactly once.
            unsafe {
                // The game's window comes later, perhaps from another program. It gets the keyboard then.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                let started = ShellExecuteExW(&mut info).is_ok();
                if com.is_ok() {
                    CoUninitialize();
                }
                if started && !info.hProcess.is_invalid() {
                    // Fails for programs that run as administrator. They then stay open until the PC restarts.
                    let _ = AssignProcessToJobObject(self.0, info.hProcess);
                    let _ = CloseHandle(info.hProcess);
                }
                started
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Enough to develop and test the rest on a Mac or Linux machine.
#[cfg(not(windows))]
mod job {
    use std::{cell::RefCell, path::Path, process::Child, process::Command};

    pub struct Job(RefCell<Vec<Child>>);

    impl Job {
        pub fn new() -> Option<Self> {
            Some(Self(RefCell::default()))
        }

        pub fn start(&self, program: &Path, args: &str) -> bool {
            let child = Command::new(program).args(args.split_whitespace()).spawn();
            child.map(|c| self.0.borrow_mut().push(c)).is_ok()
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            for child in self.0.get_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables() {
        std::env::set_var("PCBANG_TEST", "/games");
        assert_eq!(expand("%PCBANG_TEST%/lol.exe"), "/games/lol.exe");
        assert_eq!(expand("--in=\"%PCBANG_TEST%/a b\" -x"), "--in=\"/games/a b\" -x");
        assert_eq!(expand("C:/plain/path.exe"), "C:/plain/path.exe");
        assert_eq!(expand("%PCBANG_NOPE%/x"), "%PCBANG_NOPE%/x");
        assert_eq!(expand("a%20b%20c 50%"), "a%20b%20c 50%");
    }

    #[test]
    fn the_file_that_ships_is_valid() {
        let shipped = Games::load(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("games.json")]);
        assert!(!shipped.list.is_empty());
    }

    #[test]
    fn first_file_wins_and_damage_is_survived() {
        let folder = std::env::temp_dir().join(format!("pcbang-games-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (own, shipped) = (folder.join("own.json"), folder.join("shipped.json"));
        std::fs::write(&shipped, r#"[{"id":"a","path":"/a"}]"#).unwrap();
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "a");
        std::fs::write(&own, "\u{feff}[{\"id\":\"b\",\"path\":\"/b\",\"args\":\"-x\"}]").unwrap();
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "b");
        std::fs::write(&own, "[{").unwrap();
        assert!(Games::load(&[own, shipped]).list.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn starts_known_games_only_and_closes_them() {
        let mut games = Games { list: serde_json::from_str(r#"[{"id":"sleep","path":"/bin/sleep","args":"60"},{"id":"gone","path":"/no/such"}]"#).unwrap(), running: None };
        assert_eq!(games.installed(), ["sleep"]);
        assert_eq!(games.launch("/bin/sh"), Err("no_such_game"));
        assert_eq!(games.launch("gone"), Err("launch_failed"));
        assert_eq!(games.launch("sleep"), Ok(()));
        games.close(); // waits for the program, so this would hang for a minute if it were not ended
        assert!(games.running.is_none());
    }
}
