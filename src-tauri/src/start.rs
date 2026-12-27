//! Opens a game the way a double-click does, which lets it ask for administrator rights. From then on it has nothing
//! to do with this app. The guard says what to open, because it knows where the games are.

use std::path::Path;

use pcbang_guard::games::{expand, locate};

/// `what` is a program or an address. Both may have variables in them, which mean something else for everybody who is
/// signed in, and that is why the guard leaves them as they are.
pub fn start(what: &str, args: &str) -> bool {
    let variable = |name: &str| std::env::var(name).ok();
    let args = expand(args, &variable);
    if what.starts_with("shell:") || what.contains("://") {
        return open(Path::new(what), &args);
    }
    locate(what, &variable).is_some_and(|program| open(&program, &args))
}

#[cfg(windows)]
fn open(program: &Path, args: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

    let file = HSTRING::from(program);
    let folder = HSTRING::from(program.parent().filter(|folder| folder.is_dir()).unwrap_or(Path::new("")));
    let args = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the strings outlive the call.
    unsafe {
        // The game's window comes later, perhaps from another program. It gets the keyboard then.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let started = ShellExecuteExW(&mut info).is_ok();
        if com.is_ok() {
            CoUninitialize();
        }
        started
    }
}

#[cfg(not(windows))]
fn open(program: &Path, args: &str) -> bool {
    std::process::Command::new(program).args(args.split_whitespace()).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_there_does_not_start() {
        assert!(!start("/nowhere/game.exe", "") && !start("%PCBANG_NOPE%/game.exe", "") && !start("", ""));
    }
}
