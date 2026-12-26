//! Whether PC Bang starts together with Windows. There is a switch for it next to the clock and on the seat's
//! page, and Task Manager has one of its own, which counts too.

use std::fs;
use std::path::{Path, PathBuf};

pub struct Autostart {
    /// What somebody chose. An update removes the older version first, and with it the entry in Windows.
    choice: PathBuf,
}

impl Autostart {
    /// On until somebody turns it off: a monitor that is not there after a restart is no good.
    pub fn new(folder: &Path) -> Self {
        let autostart = Self { choice: folder.join("autostart.json") };
        match fs::read_to_string(&autostart.choice).ok().as_deref() {
            Some("true") if !platform::is_listed() => platform::list(),
            Some(_) => {}
            None => autostart.set(true),
        }
        autostart
    }

    pub fn is_on(&self) -> bool {
        platform::is_listed() && !platform::is_turned_off()
    }

    pub fn set(&self, on: bool) {
        if let Some(folder) = self.choice.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(&self.choice, if on { "true" } else { "false" });
        if on {
            platform::list();
            platform::forget_that_it_was_turned_off();
        } else {
            platform::unlist();
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows_registry::CURRENT_USER;

    const NAME: &str = "PC Bang";
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const SWITCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    pub fn is_listed() -> bool {
        CURRENT_USER.open(RUN).and_then(|run| run.get_string(NAME)).is_ok()
    }

    pub fn list() {
        let Ok(app) = std::env::current_exe() else { return };
        let _ = CURRENT_USER.create(RUN).and_then(|run| run.set_string(NAME, format!("\"{}\" {}", app.display(), crate::HIDDEN)));
    }

    pub fn unlist() {
        let _ = CURRENT_USER.create(RUN).and_then(|run| run.remove_value(NAME));
    }

    /// Task Manager writes an odd number first when it turns something off.
    pub fn is_turned_off() -> bool {
        CURRENT_USER.open(SWITCH).and_then(|switch| switch.get_value(NAME)).is_ok_and(|value| value.first().is_some_and(|first| first % 2 == 1))
    }

    pub fn forget_that_it_was_turned_off() {
        let _ = CURRENT_USER.options().write().open(SWITCH).and_then(|switch| switch.remove_value(NAME));
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn is_listed() -> bool {
        false
    }

    pub fn list() {}

    pub fn unlist() {}

    pub fn is_turned_off() -> bool {
        false
    }

    pub fn forget_that_it_was_turned_off() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    #[test]
    fn what_somebody_chose_stays() {
        let folder = Folder::with("autostart", &[("x", "")]);
        let choice = || fs::read_to_string(folder.0.join("autostart.json")).unwrap();
        let autostart = Autostart::new(&folder.0);
        assert_eq!(choice(), "true");
        autostart.set(false);
        assert_eq!(choice(), "false");
        assert!(!Autostart::new(&folder.0).is_on() && choice() == "false");
    }
}
