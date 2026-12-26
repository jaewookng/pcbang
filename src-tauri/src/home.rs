//! What this PC is: the one that runs the PC bang, or a seat at another one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ask::{ask, PATIENCE};
use crate::forward::Forwarder;
use crate::others::{self, There as Other};
use crate::server::{self, Found, Server, HERE};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "lowercase")]
pub enum Role {
    /// Runs the server and is a seat itself.
    Host,
    /// The other PC, and the key that this one made up. Once the counter there lets it in, the key is its seat.
    Guest { at: String, name: String, key: String },
}

/// What the page inside the app shows until the seat's page can open.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "step", rename_all = "lowercase")]
pub enum Step {
    /// Nobody has said yet what this PC is.
    Choose,
    Starting,
    /// Some other program has the place of the server.
    Stranger,
    /// The other PC does not answer.
    Away { name: String },
    /// It has a version of PC Bang that does not fit this one.
    Version { name: String },
    /// The counter there has not said anything yet.
    Knocking { name: String },
    /// It has said no, or has let this PC go.
    Declined { name: String },
    /// The seat's page is ready, at this path.
    Open { path: String },
}

/// Where the server is, and the key that this PC shows it. The one on this PC needs none.
pub type There = (SocketAddr, Option<String>);

impl Role {
    pub fn guest(at: String, name: String) -> io::Result<Self> {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|_| io::ErrorKind::Other)?;
        Ok(Self::Guest { at, name, key: bytes.iter().map(|b| format!("{b:02x}")).collect() })
    }

    /// May take a moment, because the other PC can be given by its name.
    pub fn there(&self) -> Option<There> {
        match self {
            Self::Host => Some((HERE, None)),
            Self::Guest { at, key, .. } => Some((others::address(at)?, Some(key.clone()))),
        }
    }

    /// How far it is. `again`: somebody here asks once more after a no.
    pub fn step(&self, again: bool) -> Step {
        let ready = |path: String| match server::look() {
            Found::Server => Step::Open { path },
            Found::Stranger => Step::Stranger,
            Found::Nobody => Step::Starting,
        };
        let Self::Guest { at, name, key } = self else { return ready("/seat".into()) };
        let name = name.clone();
        let Some(address) = others::address(at) else { return Step::Away { name } };
        match others::ask_at(address) {
            Other::Nobody => return Step::Away { name },
            Other::Open(version) if others::fits(&version) => {}
            Other::Open(_) | Other::Stranger => return Step::Version { name },
        }
        #[derive(Deserialize)]
        struct Answer {
            seat: Option<u32>,
            declined: bool,
        }
        let knock = json!({ "key": key, "name": crate::watch::pc_name(), "again": again }).to_string();
        let reply = ask(address, PATIENCE, None, "/api/seat/knock", Some(&knock));
        match reply.ok().and_then(|reply| serde_json::from_str(&reply.body).ok()) {
            Some(Answer { seat: Some(_), .. }) => ready(format!("/seat?key={key}")),
            Some(Answer { declined: true, .. }) => Step::Declined { name },
            Some(_) => Step::Knocking { name },
            None => Step::Away { name },
        }
    }

    /// Gives the seat back, so that the counter there does not wait for this PC.
    fn leave(self) {
        std::thread::spawn(move || {
            if let Some((address, Some(key))) = self.there() {
                let _ = ask(address, PATIENCE, Some(&key), "/api/seat/let-go", Some("{}"));
            }
        });
    }
}

pub struct Home {
    file: PathBuf,
    role: Option<Role>,
    server: Server,
    forwarder: Option<Forwarder>,
}

impl Home {
    pub fn new(folder: PathBuf, server: Server) -> Self {
        let file = folder.join("seat.json");
        let role = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok());
        Self { file, role, server, forwarder: None }
    }

    pub fn role(&self) -> Option<&Role> {
        self.role.as_ref()
    }

    pub fn be(&mut self, role: Role) -> io::Result<()> {
        if self.role.as_ref() == Some(&role) {
            return Ok(());
        }
        // Not straight into the file: a crash halfway through would leave none.
        let new = self.file.with_extension("new");
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = File::create(&new)?;
        file.write_all(&serde_json::to_vec(&role)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&new, &self.file)?;
        self.forwarder = None;
        self.server.stop();
        if let Some(before) = self.role.replace(role) {
            before.leave();
        }
        let _ = self.keep_running(); // or a few seconds later
        Ok(())
    }

    /// Asked every few seconds, so whatever this PC needs is back soon after a crash.
    pub fn keep_running(&mut self) -> io::Result<()> {
        match &self.role {
            Some(Role::Host) => self.server.keep_running()?,
            Some(Role::Guest { at, .. }) if self.forwarder.is_none() => {
                let at = at.clone();
                self.forwarder = Some(Forwarder::start(HERE, move || others::address(&at))?);
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    #[test]
    fn a_pc_remembers_what_it_is() {
        let folder = Folder::with("home", &[("x", "")]);
        let home = || Home::new(folder.0.clone(), Server::new(folder.0.join("python.exe"), folder.0.join("venue.toml"), folder.0.clone()));
        let role = || home().role().cloned();
        assert!(role().is_none());
        home().be(Role::Host).unwrap();
        assert_eq!(role().and_then(|r| r.there()), Some((HERE, None)));
        let guest = Role::guest("127.0.0.1".into(), "GAMING-PC".into()).unwrap();
        home().be(guest.clone()).unwrap();
        assert_eq!(role(), Some(guest.clone()));
        let key = guest.there().unwrap().1.unwrap();
        assert!(key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(Role::guest("a".into(), "b".into()).unwrap(), Role::guest("a".into(), "b".into()).unwrap());
        fs::write(folder.0.join("seat.json"), "{").unwrap();
        assert!(role().is_none(), "then it asks again");
    }

    #[test]
    fn what_the_page_hears() {
        let text = |step| serde_json::to_string(&step).unwrap();
        assert_eq!(text(Step::Choose), r#"{"step":"choose"}"#);
        assert_eq!(text(Step::Knocking { name: "GAMING-PC".into() }), r#"{"step":"knocking","name":"GAMING-PC"}"#);
        let nowhere = Role::guest("no such name".into(), "GAMING-PC".into()).unwrap();
        assert_eq!(nowhere.step(false), Step::Away { name: "GAMING-PC".into() });
    }
}
