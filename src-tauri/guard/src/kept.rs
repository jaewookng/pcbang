//! What the guard keeps on disk, so that it knows what to do before the network is there, and after a power cut.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crashes::Crash;
use crate::plan::{Plan, Used, Why};

/// The counter on this very PC, in place of an address.
pub const HOME: &str = "home";
/// Without a connection for weeks, the oldest are lost.
const EVENTS: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Kept {
    /// Without one, this PC is nobody's, and nothing is enforced here.
    pub counter: Option<Counter>,
    pub plan: Plan,
    pub used: Used,
    /// What the counter has not confirmed yet, and the number of the last one.
    pub events: Vec<Event>,
    pub last: u32,
    /// Games that only this PC has shown to be there, and how they start.
    pub seen: BTreeMap<String, Seen>,
    /// What goes on right now.
    pub spans: BTreeMap<String, Span>,
    pub crashes: Vec<Crash>,
    /// The counter's clock is ahead of the one here by this much.
    pub ahead: i64,
    /// When the guard last looked, and how it ended.
    pub beat: i64,
    pub end: End,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Counter {
    pub at: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Seen {
    pub name: String,
    pub start: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Span {
    pub name: String,
    pub since: i64,
    /// The counter knows of it up to here.
    pub told: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// Without a word.
    #[default]
    Crash,
    /// Windows turned off.
    Off,
    /// Somebody has stopped the service.
    Stopped,
}

/// Something that the counter has to hear of, even if that takes a week.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Event {
    pub n: u32,
    pub at: i64,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub code: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub driver: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Kept {
    pub fn add(&mut self, event: Event) {
        self.last += 1;
        self.events.push(Event { n: self.last, ..event });
        if self.events.len() > EVENTS {
            self.events.remove(0);
        }
    }

    /// The counter has these for good.
    pub fn confirmed(&mut self, up_to: u32) {
        self.events.retain(|e| e.n > up_to);
    }

    /// Only the last days matter.
    pub fn tidy(&mut self) {
        while self.used.len() > 3 {
            self.used.pop_first();
        }
    }
}

/// One file, which is replaced as a whole or not at all.
pub struct Store(PathBuf);

impl Store {
    pub fn new(folder: &Path) -> Self {
        Self(folder.join("state.json"))
    }

    /// A damaged file counts as none. That can only happen to somebody who edits it.
    pub fn read(&self) -> Option<Kept> {
        let text = fs::read(&self.0).ok()?;
        serde_json::from_slice(&text).inspect_err(|e| crate::log(&format!("{}: {e}", self.0.display()))).ok()
    }

    pub fn write(&self, kept: &Kept) -> io::Result<()> {
        let new = self.0.with_extension("new");
        let mut file = fs::File::create(&new)?;
        file.write_all(&serde_json::to_vec(kept)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&new, &self.0)
    }

    pub fn delete(&self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    #[test]
    fn survives_on_disk() {
        let folder = Folder::with("store", &[]);
        let store = Store::new(&folder.0);
        assert_eq!(store.read(), None);
        let mut kept = Kept { counter: Some(Counter { at: "https://x".into(), key: "k".into() }), end: End::Off, ..Kept::default() };
        kept.add(Event { at: 5, kind: "blocked".into(), id: "cs2".into(), why: Some(Why::Hours), ..Event::default() });
        kept.used.insert("2027-01-15".into(), 60);
        store.write(&kept).unwrap();
        store.write(&kept).unwrap();
        assert_eq!(store.read(), Some(kept));
        fs::write(folder.0.join("state.json"), "{\"last\":3,\"later\":{}}").unwrap();
        assert_eq!(store.read().unwrap().last, 3, "from another version");
        fs::write(folder.0.join("state.json"), "{").unwrap();
        assert_eq!(store.read(), None);
        store.delete();
        assert!(!folder.0.join("state.json").exists());
    }

    #[test]
    fn events_wait_until_they_are_confirmed() {
        let mut kept = Kept::default();
        for _ in 0..EVENTS + 5 {
            kept.add(Event { kind: "on".into(), ..Event::default() });
        }
        assert_eq!((kept.events.len(), kept.events[0].n, kept.last as usize), (EVENTS, 6, EVENTS + 5));
        kept.confirmed(kept.last - 1);
        assert_eq!(kept.events.iter().map(|e| e.n).collect::<Vec<_>>(), [kept.last]);
        assert_eq!(serde_json::to_string(&kept.events[0]).unwrap(), format!("{{\"n\":{},\"at\":0,\"kind\":\"on\"}}", kept.last));
        for day in 1..9 {
            kept.used.insert(format!("2027-01-0{day}"), 1);
        }
        kept.tidy();
        assert_eq!(kept.used.keys().collect::<Vec<_>>(), ["2027-01-06", "2027-01-07", "2027-01-08"]);
    }
}
