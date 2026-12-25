//! The counter password, kept as a hash in the user's app data folder. The server has its own copy.
//! This one opens the lock screen when the server does not answer. Without it, the PC is not set up.

use std::{fs, io, path::Path};

use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Saved {
    password: String,
}

impl Saved {
    pub fn new(password: &str) -> Result<Self, &'static str> {
        if password.chars().count() < 4 {
            return Err("too_short");
        }
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|_| "bad_request")?;
        Ok(Self { password: hash.to_string() })
    }

    pub fn opens_with(&self, password: &str) -> bool {
        PasswordHash::new(&self.password).is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_is_checked_and_never_stored_as_typed() {
        let saved = Saved::new("4821").unwrap();
        let text = serde_json::to_string(&saved).unwrap();
        assert!(!text.contains("4821"));
        let back: Saved = serde_json::from_str(&text).unwrap();
        assert!(back.opens_with("4821") && !back.opens_with("4822") && !back.opens_with(""));
        assert_eq!(Saved::new("123").err(), Some("too_short"));
    }

    #[test]
    fn survives_a_missing_or_damaged_file() {
        let folder = std::env::temp_dir().join(format!("pcbang-setup-{}", std::process::id()));
        let file = folder.join("deep/setup.json");
        assert!(Saved::load(&file).is_none());
        Saved::new("4821").unwrap().store(&file).unwrap();
        assert!(Saved::load(&file).unwrap().opens_with("4821"));
        fs::write(&file, "{").unwrap();
        assert!(Saved::load(&file).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
