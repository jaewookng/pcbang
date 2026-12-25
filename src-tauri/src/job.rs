//! A Windows job ends with its last handle, and so do the programs in it. The server runs in one, so it
//! never outlives the app, even if the app is killed.

pub use platform::Job;

#[cfg(windows)]
mod platform {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct Job(HANDLE);

    // SAFETY: a job handle may be used from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub fn new() -> Option<Self> {
            // SAFETY: plain calls with a correctly sized structure that lives across them.
            unsafe {
                let job = Self(CreateJobObjectW(None, None).ok()?);
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32).ok()?;
                Some(job)
            }
        }

        /// Takes in a program that is already running.
        pub fn adopt(&self, child: &Child) -> bool {
            // SAFETY: the handle belongs to `child`, which outlives the call.
            unsafe { AssignProcessToJobObject(self.0, HANDLE(child.as_raw_handle())) }.is_ok()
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

/// While developing on a Mac or Linux machine, the server is started by hand.
#[cfg(not(windows))]
mod platform {
    pub struct Job;

    impl Job {
        pub fn new() -> Option<Self> {
            Some(Self)
        }

        pub fn adopt(&self, _: &std::process::Child) -> bool {
            true
        }
    }
}
