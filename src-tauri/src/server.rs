//! The Python server that comes with the app and runs as long as the app does.

use std::fs::{self, File};
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use tauri::Url;

use crate::ask::{ask, PATIENCE};
use crate::job::Job;

/// `hooks.nsh` opens the same port in the Windows firewall.
pub const PORT: u16 = 8787;
pub const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), PORT);
/// Where this PC sits on the floor plan. Other PCs that join get the seats after it, and the server fills the
/// rest with made-up customers.
const SEAT: u32 = 7;

pub struct Server {
    python: PathBuf,
    venue: PathBuf,
    /// Members, sales and the log.
    folder: PathBuf,
    running: Option<(Child, Job)>,
}

impl Server {
    pub fn new(python: PathBuf, venue: PathBuf, folder: PathBuf) -> Self {
        // The one before may tell why the PC crashed.
        let _ = fs::rename(folder.join("server.log"), folder.join("server.old.log"));
        Self { python, venue, folder, running: None }
    }

    /// Starts the server unless it is running. Asked every few seconds, so it is back soon after a crash.
    pub fn keep_running(&mut self) -> io::Result<()> {
        if let Some((child, _)) = &mut self.running {
            if child.try_wait()?.is_none() {
                return Ok(());
            }
        }
        if !self.python.exists() {
            return Ok(()); // while developing, the server is started by hand
        }
        let log = self.log()?;
        let job = Job::new().ok_or(io::ErrorKind::Other)?;
        let child = self.command().args(["--seat", &SEAT.to_string(), "--port", &PORT.to_string()]).stdout(log.try_clone()?).stderr(log).spawn()?;
        job.adopt(&child);
        self.running = Some((child, job));
        Ok(())
    }

    /// For a PC that joins another one. Whatever its own server has kept stays, for when it comes back.
    pub fn stop(&mut self) {
        self.running = None;
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.python);
        // -B: do not try to keep compiled files in the folder of the app
        command.args(["-B", "-m", "pcbang", "--venue"]).arg(&self.venue).arg("--data").arg(self.folder.join("pcbang.db"));
        command.current_dir(&self.folder).stdin(Stdio::null()).stdout(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
        command
    }

    fn log(&self) -> io::Result<File> {
        fs::create_dir_all(&self.folder)?;
        File::options().create(true).append(true).open(self.folder.join("server.log"))
    }
}

/// The first of these files that exists, or else the last one.
pub fn first_of(files: [PathBuf; 2]) -> PathBuf {
    let [own, shipped] = files;
    if own.exists() { own } else { shipped }
}

pub fn url(path: &str) -> Url {
    Url::parse(&format!("http://127.0.0.1:{PORT}{path}")).expect("a constant")
}

/// Who answers at the place of the server. It can be a stranger: some other program, or a server from an
/// older version that is still running and would ask for a seat number.
#[derive(Debug, PartialEq)]
pub enum Found {
    Nobody,
    Stranger,
    Server,
}

pub fn look() -> Found {
    look_at(HERE)
}

fn look_at(address: SocketAddr) -> Found {
    match ask(address, PATIENCE, None, "/api/ping", None) {
        Ok(reply) if reply.body.contains("\"app\":\"pcbang\"") && reply.body.contains(&format!("\"host\":{SEAT}}}")) => Found::Server,
        Ok(_) => Found::Stranger,
        Err(_) => Found::Nobody,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::tests::serve;

    #[test]
    fn only_the_server_of_this_seat_counts() {
        let at = |reply: &'static str| look_at(serve(reply).0);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.4.0\",\"host\":7}"), Found::Server);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.4.0\",\"host\":70}"), Found::Stranger);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.3.0\",\"only\":7}"), Found::Stranger);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n<title>Something else on this port</title>"), Found::Stranger);
        assert_eq!(look_at(SocketAddr::from(([127, 0, 0, 1], 1))), Found::Nobody);
    }

    #[test]
    fn without_a_bundled_server_nothing_is_started() {
        let nowhere = std::env::temp_dir().join("pcbang-no-such-folder");
        let mut server = Server::new(nowhere.join("python.exe"), nowhere.join("venue.toml"), nowhere.clone());
        assert!(server.keep_running().is_ok() && server.running.is_none() && !nowhere.exists());
    }
}
