//! The guard, and what the installer needs of it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::channel;

use pcbang_guard::keeper::{self, Hands, Place};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--dev") {
        return dev(&args[1..]);
    }
    platform(&args)
}

/// On a console, for trying things out: with a folder of its own, a page in a browser in place of the window, and on
/// a Mac or Linux machine with stand-ins for games.
fn dev(args: &[String]) -> ExitCode {
    let option = |name: &str| args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1)).map(PathBuf::from);
    let Some(folder) = option("--folder") else {
        eprintln!("pcbang-guard --dev --folder FOLDER [--games games.json] [--pace 10]");
        return ExitCode::from(2);
    };
    let place = Place {
        door: folder.clone(),
        games: option("--games").into_iter().collect(),
        setup: folder.join("setup.txt"),
        pages: true,
        pace: option("--pace").and_then(|n| n.to_str()?.parse().ok()).unwrap_or(1),
        own: folder,
    };
    let (tell, inbox) = channel();
    match keeper::run(place, &Nobody, &tell, &inbox) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

struct Nobody;

impl Hands for Nobody {
    fn wake(&self, session: u32, hidden: bool) {
        println!("wake {session}{}", if hidden { " hidden" } else { "" });
    }

    fn home(&self) {
        println!("home");
    }
}

#[cfg(windows)]
fn platform(args: &[String]) -> ExitCode {
    pcbang_guard::service::main(args)
}

#[cfg(not(windows))]
fn platform(_: &[String]) -> ExitCode {
    eprintln!("This is for Windows. To try it out here: pcbang-guard --dev --folder FOLDER");
    ExitCode::from(2)
}
