//! What this PC is and which server it belongs to, kept in the user's app data folder.

use std::{fs, io, path::Path};

use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};
use tauri::Url;

const DEFAULT_PORT: u16 = 8787;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Seat,
    Counter,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub role: Role,
    /// `host:port`
    pub server: String,
    pub autostart: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Saved {
    #[serde(flatten)]
    pub setup: Setup,
    /// Opens the lock screen when there is no server to ask. Empty at the counter.
    pin: String,
}

impl Saved {
    pub fn new(mut setup: Setup, pin: &str) -> Result<Self, &'static str> {
        setup.server = address(&setup.server).ok_or("bad_address")?;
        let mut hash = String::new();
        if setup.role == Role::Seat {
            if pin.chars().count() < 4 {
                return Err("short_pin");
            }
            let salt = SaltString::generate(&mut OsRng);
            hash = Argon2::default().hash_password(pin.as_bytes(), &salt).map_err(|_| "bad_request")?.to_string();
        }
        Ok(Self { setup, pin: hash })
    }

    pub fn opens_with(&self, pin: &str) -> bool {
        PasswordHash::new(&self.pin).is_ok_and(|hash| Argon2::default().verify_password(pin.as_bytes(), &hash).is_ok())
    }

    /// `None` on first start, and when the file is damaged: then the PC asks to be set up again.
    pub fn load(file: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }

    pub fn store(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, serde_json::to_vec_pretty(self)?)
    }
}

impl Setup {
    pub fn url(&self, path: &str) -> Url {
        Url::parse(&format!("http://{}{path}", self.server)).expect("the address was checked when it was saved")
    }
}

/// Accepts what people type or paste: `192.168.0.10`, `counter:8787`, `http://192.168.0.10:8787/`.
fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix("http://").unwrap_or(text).trim_end_matches('/');
    let url = Url::parse(&format!("http://{text}")).ok()?;
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() || url.has_authority() && !url.username().is_empty() {
        return None;
    }
    let port = url.port().unwrap_or(if text.ends_with(":80") { 80 } else { DEFAULT_PORT });
    Some(format!("{}:{port}", url.host_str()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(server: &str) -> Setup {
        Setup { role: Role::Seat, server: server.into(), autostart: true }
    }

    #[test]
    fn addresses_people_type() {
        for (typed, meant) in [
            ("192.168.0.10:8787", "192.168.0.10:8787"),
            (" http://192.168.0.10:9000/ ", "192.168.0.10:9000"),
            ("192.168.0.10", "192.168.0.10:8787"),
            ("counter", "counter:8787"),
            ("counter:80", "counter:80"),
        ] {
            assert_eq!(address(typed).as_deref(), Some(meant), "{typed}");
        }
        for wrong in ["", "   ", "https://counter", "counter/seat", "a b", "me@counter", "counter:99999", "counter?x=1"] {
            assert_eq!(address(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn pin_is_checked_and_never_stored_as_typed() {
        let saved = Saved::new(seat("counter"), "4821").unwrap();
        let text = serde_json::to_string(&saved).unwrap();
        assert!(!text.contains("4821"));
        let back: Saved = serde_json::from_str(&text).unwrap();
        assert_eq!(back.setup.server, "counter:8787");
        assert!(back.opens_with("4821") && !back.opens_with("4822") && !back.opens_with(""));
        assert_eq!(Saved::new(seat("counter"), "123").err(), Some("short_pin"));
    }

    #[test]
    fn counter_has_no_pin_and_nothing_opens_it() {
        let saved = Saved::new(Setup { role: Role::Counter, ..seat("counter") }, "").unwrap();
        assert!(!saved.opens_with(""));
    }

    #[test]
    fn survives_a_missing_or_damaged_file() {
        let folder = std::env::temp_dir().join(format!("pcbang-setup-{}", std::process::id()));
        let file = folder.join("deep/setup.json");
        assert!(Saved::load(&file).is_none());
        Saved::new(seat("counter"), "4821").unwrap().store(&file).unwrap();
        assert_eq!(Saved::load(&file).unwrap().setup, Setup { server: "counter:8787".into(), ..seat("") });
        fs::write(&file, "{").unwrap();
        assert!(Saved::load(&file).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
