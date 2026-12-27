//! Keeps to the counter's rules about games on this PC. It runs as a Windows service, so it does not matter whether
//! PC Bang's window is open: that one only shows what the guard says. Programs that are not games are none of its
//! business.

pub mod address;
pub mod brain;
pub mod crashes;
pub mod desk;
pub mod games;
pub mod gate;
#[cfg(windows)]
pub mod job;
pub mod judge;
pub mod keeper;
pub mod kept;
pub mod line;
pub mod pc;
pub mod plan;
pub mod prints;
pub mod programs;
#[cfg(windows)]
pub mod service;
pub mod sessions;
pub mod steam;
pub mod vitals;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

static LOG: OnceLock<Mutex<File>> = OnceLock::new();

/// From now on, `log` writes here. The file before this one is kept once it gets long.
pub fn log_to(file: &Path) {
    if fs::metadata(file).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = fs::rename(file, file.with_extension("old.log"));
    }
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = LOG.set(Mutex::new(file));
    }
}

/// A line for whoever wants to know why something did not work.
pub fn log(line: &str) {
    match LOG.get() {
        Some(file) => _ = writeln!(file.lock().unwrap(), "{} {line}", keeper::now()),
        None => eprintln!("{line}"),
    }
}
