//! A Windows job: a program started in it takes its children in too, and closing the job ends them
//! all. That also holds if this app is killed, so killing it neither buys free play nor leaves a
//! server behind.

pub use platform::Job;

#[cfg(windows)]
mod platform {
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::process::Child;

    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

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

        /// Takes in a program that is already running.
        pub fn adopt(&self, child: &Child) -> bool {
            // SAFETY: the handle belongs to `child`, which outlives the call.
            unsafe { AssignProcessToJobObject(self.0, HANDLE(child.as_raw_handle())) }.is_ok()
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
mod platform {
    use std::{cell::RefCell, path::Path, process::Child, process::Command};

    pub struct Job(RefCell<Vec<Child>>);

    impl Job {
        pub fn new() -> Option<Self> {
            Some(Self(RefCell::default()))
        }

        pub fn adopt(&self, _: &Child) -> bool {
            true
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
