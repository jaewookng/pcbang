//! The Python server that comes with the app and runs as long as the app does.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde::Serialize;
use tauri::Url;

use crate::job::Job;

/// `hooks.nsh` opens the same port in the Windows firewall.
const PORT: u16 = 8787;
/// Where this PC sits on the floor plan. The server fills the other seats with made-up customers.
const SEAT: u32 = 7;
const PATIENCE: Duration = Duration::from_secs(2);

pub struct Server {
    python: PathBuf,
    venue: PathBuf,
    /// Members, sales and the log.
    folder: PathBuf,
    running: Option<(Child, Job)>,
}

impl Server {
    pub fn new(python: PathBuf, venue: PathBuf, folder: PathBuf) -> Self {
        let _ = fs::remove_file(folder.join("server.log"));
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
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Found {
    Nobody,
    Stranger,
    Server,
}

pub fn look() -> Found {
    look_at(SocketAddr::from(([127, 0, 0, 1], PORT)))
}

fn look_at(address: SocketAddr) -> Found {
    match ask(address) {
        Ok(reply) if reply.contains("\"app\":\"pcbang\"") && reply.contains(&format!("\"only\":{SEAT}")) => Found::Server,
        Ok(_) => Found::Stranger,
        Err(_) => Found::Nobody,
    }
}

fn ask(address: SocketAddr) -> io::Result<String> {
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    // In one piece: `write!` straight into the stream would send a packet for every part.
    stream.write_all(format!("GET /api/ping HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n").as_bytes())?;
    let mut reply = Vec::new();
    stream.take(8192).read_to_end(&mut reply)?;
    Ok(String::from_utf8_lossy(&reply).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve(reply: &'static str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(reply.as_bytes());
        });
        address
    }

    #[test]
    fn only_the_server_of_this_seat_counts() {
        assert_eq!(look_at(serve("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.3.0\",\"only\":7}")), Found::Server);
        assert_eq!(look_at(serve("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.1.0\"}")), Found::Stranger);
        assert_eq!(look_at(serve("HTTP/1.1 200 OK\r\n\r\n<title>Something else on this port</title>")), Found::Stranger);
        assert_eq!(look_at(SocketAddr::from(([127, 0, 0, 1], 1))), Found::Nobody);
    }

    #[test]
    fn without_a_bundled_server_nothing_is_started() {
        let nowhere = std::env::temp_dir().join("pcbang-no-such-folder");
        let mut server = Server::new(nowhere.join("python.exe"), nowhere.join("venue.toml"), nowhere.clone());
        assert!(server.keep_running().is_ok() && server.running.is_none() && !nowhere.exists());
    }
}
