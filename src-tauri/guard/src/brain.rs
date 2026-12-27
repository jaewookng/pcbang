//! Everything the guard knows and decides. It hears of the programs on this PC, of what the counter says and of what
//! somebody wants in PC Bang's window, and answers with what is to be done. It does none of that itself, so all of it
//! can be tried out without Windows and without a network.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::crashes::Crash;
use crate::games::Found;
use crate::gate::{Act, Gate, Open};
use crate::kept::{Counter, End, Event, Kept, Seen, Span, HOME};
use crate::plan::{used_on, Plan, Play, Treat, Why};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often the counter hears how things are, in seconds: while somebody looks at it, and otherwise.
const LIVELY: i64 = 2;
const QUIET: i64 = 15;
/// What goes on is told in pieces of this length, so that a power cut takes no more than one of them.
const PIECE: i64 = 300;
/// Whoever has not touched anything for this long has left.
const AWAY: u64 = 600;
/// The service was not there for this long, although the PC was on.
const GAP: i64 = 300;
/// The counter has this long to answer a wish.
const PATIENCE: i64 = 15;
/// A window that was not open has this long to come up and show what happened.
const NEWS: i64 = 60;

/// One window of PC Bang. There is one for each person who is signed in.
pub type App = u64;

/// A game that is open, with all of its programs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Running {
    pub name: String,
    pub since: i64,
    pub programs: Vec<(u32, u32)>, // and whose they are
    /// How it starts, as far as one can tell by looking at it.
    pub start: String,
}

/// Somebody who is signed in to Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Session {
    pub id: u32,
    /// They are the one in front of the screen, and it is not locked.
    pub here: bool,
    pub locked: bool,
    pub admin: bool,
}

/// What there is to see on this PC, once a second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub games: BTreeMap<String, Running>,
    pub sessions: Vec<Session>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vitals {
    pub cpu: Option<u8>,
    pub memory: Option<u8>,
    pub battery: Option<u8>,
    pub plugged: Option<bool>,
}

/// What somebody wants in PC Bang's window.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Wish {
    /// How long nobody has touched anything, and how busy they are.
    Touch { idle: u64, level: u64 },
    Open { game: String },
    /// Goes on to the counter as it is.
    Do {
        id: u64,
        #[serde(flatten)]
        rest: serde_json::Map<String, Value>,
    },
    /// This PC becomes a seat of the counter at this address.
    Join { at: String, code: String },
    /// Or it gets a counter of its own.
    Claim(Claim),
    /// An adult lets this PC go although the counter cannot be reached.
    Leave { code: String },
    /// Look again which games there are.
    Find,
}

#[derive(Debug, Deserialize)]
pub struct Claim {
    pub login: String,
    pub password: String,
    pub name: String,
    pub zone: String,
    pub language: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    /// End these programs, whatever it takes.
    End(Vec<u32>),
    /// To the counter.
    Send(Value),
    /// To one window, or to all.
    Tell(Option<App>, Value),
    /// Open the window for this person, because there is something to see.
    Wake(u32),
    /// Stay connected to this counter and say this first. `None`: to nobody.
    Connect(Option<(String, Value)>),
    /// Run a counter on this PC, from now on.
    Home,
    /// Which programs are open? The answer has this number.
    Programs(u64),
    Find,
    Save,
}

/// What the counter says. Its words are flat, and the ones that this version does not know are skipped.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Said {
    Joined { key: String },
    Refused {
        error: String,
        #[serde(default)]
        wait: Option<i64>,
    },
    LetGo,
    Plan(Plan),
    View(serde_json::Map<String, Value>),
    Watch { on: bool },
    Got { n: u32 },
    Done {
        id: u64,
        #[serde(flatten)]
        rest: serde_json::Map<String, Value>,
    },
    Say { text: String },
    Look { id: u64 },
    #[serde(other)]
    Other,
}

/// Tries at the code that lets a PC go.
#[derive(Default)]
struct Tries {
    missed: u32,
    until: i64,
}

pub struct Brain {
    pub kept: Kept,
    pc: String,
    pace: u32,
    gate: Gate,
    look: Look,
    vitals: Vitals,
    found: Arc<Vec<Found>>,
    /// The windows, whose they are, and what they last said about mouse and keyboard.
    apps: BTreeMap<App, (u32, Option<(u64, u64)>)>,
    /// On the counter's clock.
    now: i64,
    /// Less than a second of play that has not been counted yet.
    rest: Duration,
    online: bool,
    trouble: String,
    watched: bool,
    view: Value,
    /// Somebody in this window wants this PC to join that counter.
    joining: Option<(Option<App>, String)>,
    wishes: HashMap<u64, (App, u64, i64)>,
    last_wish: u64,
    /// For a window that is only just opening.
    news: Vec<(u32, i64, Value)>,
    tries: Tries,
    sent_events: (u32, i64),
    sent_state: i64,
    sent_found: bool,
    sent_open: Vec<String>,
    face: Value,
    saved: i64,
}

impl Brain {
    /// `now` is on this PC's clock, and `boot` when Windows started.
    pub fn new(kept: Kept, pc: String, now: i64, boot: i64) -> Self {
        let now = now + kept.ahead;
        let mut brain = Self {
            kept,
            pc,
            pace: 1,
            gate: Gate::default(),
            look: Look::default(),
            vitals: Vitals::default(),
            found: Arc::default(),
            apps: BTreeMap::new(),
            now,
            rest: Duration::ZERO,
            online: false,
            trouble: String::new(),
            watched: false,
            view: json!({}),
            joining: None,
            wishes: HashMap::new(),
            last_wish: 0,
            news: Vec::new(),
            tries: Tries::default(),
            sent_events: (0, 0),
            sent_state: 0,
            sent_found: false,
            sent_open: Vec::new(),
            face: Value::Null,
            saved: now,
        };
        brain.come_back(now, boot + brain.kept.ahead);
        brain
    }

    /// What went on when the guard ended has ended with it. And if the PC was on without the guard, the counter hears of that.
    fn come_back(&mut self, now: i64, boot: i64) {
        let last = self.kept.beat;
        for id in self.kept.spans.keys().cloned().collect::<Vec<_>>() {
            self.end_span(&id, last);
        }
        let since = if self.kept.end == End::Stopped { last } else { last.max(boot) };
        if self.kept.counter.is_some() && last > 0 && now - since >= GAP {
            self.kept.add(Event { at: now, kind: "gap".into(), since: Some(since), ..Event::default() });
        }
        self.kept.end = End::Crash; // until it says otherwise
        self.kept.beat = now;
    }

    /// The time to finish a game is this many times shorter, for tests.
    pub fn hurry(&mut self, pace: u32) {
        self.pace = pace;
        self.gate = Gate::new(pace);
    }

    /// Right after `new`.
    pub fn start(&mut self) -> Vec<Deed> {
        let mut deeds = vec![Deed::Find, Deed::Save];
        if self.kept.counter.as_ref().is_some_and(|c| c.at == HOME) {
            deeds.push(Deed::Home);
        }
        deeds.push(self.connect());
        deeds
    }

    fn connect(&self) -> Deed {
        Deed::Connect(self.kept.counter.as_ref().map(|c| (c.at.clone(), json!({ "type": "hello", "key": c.key, "version": VERSION, "pc": self.pc }))))
    }

    fn claimed(&self) -> bool {
        self.kept.counter.is_some()
    }

    /// Whether games may be open right now. On a PC that belongs to nobody, they always may.
    fn play(&self) -> Play {
        if self.claimed() { self.kept.plan.play(self.now, &self.kept.used) } else { Play::Free }
    }

    // ---- once a second --------------------------------------------------------------------

    /// `now` is on this PC's clock, and `step` the time since the last call.
    pub fn tick(&mut self, now: i64, step: Duration, look: Look) -> Vec<Deed> {
        let before = self.now;
        self.now = now + self.kept.ahead;
        if self.now - before > 60 {
            for id in self.kept.spans.keys().cloned().collect::<Vec<_>>() {
                self.end_span(&id, before); // the PC was asleep
            }
        }
        self.look = look;
        let mut deeds = Vec::new();
        self.news.retain(|(_, until, _)| *until > self.now);
        if self.claimed() {
            self.keep_to_the_rules(step, &mut deeds);
            self.count(step);
            self.remember_starts();
        }
        self.write_down();
        self.report(&mut deeds);
        self.wishes_run_out(&mut deeds);
        self.show(&mut deeds);
        self.kept.beat = self.now;
        if self.now - self.saved >= 10 {
            self.saved = self.now;
            deeds.push(Deed::Save);
        }
        deeds
    }

    fn keep_to_the_rules(&mut self, step: Duration, deeds: &mut Vec<Deed>) {
        let play = self.play();
        let running = self.look.games.iter().map(|(id, game)| {
            let programs = game.programs.iter().map(|p| p.0).collect();
            (id.clone(), Open { treat: self.kept.plan.treat(id), programs })
        });
        let running = running.collect();
        for act in self.gate.look(step, &running, play) {
            match act {
                Act::Block(id, why) => {
                    self.end(&id, deeds);
                    self.happened("blocked", &id, why, deeds);
                }
                Act::Close(id, why) => {
                    // Windows only lets a program of the same person close a window. If there is none, the game ends in a moment.
                    let programs = self.programs(&id);
                    deeds.push(Deed::Tell(None, json!({ "type": "close", "programs": programs.iter().map(|p| p.0).collect::<Vec<_>>() })));
                    self.happened("closed", &id, why, deeds);
                }
                Act::End(id) => self.end(&id, deeds),
                Act::Stuck(id, why) => self.happened("stuck", &id, why, deeds),
            }
        }
    }

    fn programs(&self, game: &str) -> Vec<(u32, u32)> {
        self.look.games.get(game).map(|g| g.programs.clone()).unwrap_or_default()
    }

    fn end(&self, game: &str, deeds: &mut Vec<Deed>) {
        deeds.push(Deed::End(self.programs(game).iter().map(|p| p.0).collect()));
    }

    /// Tells the counter about a game, and whoever plays.
    fn happened(&mut self, kind: &str, game: &str, why: Why, deeds: &mut Vec<Deed>) {
        let name = self.name(game);
        self.kept.add(Event { at: self.now, kind: kind.into(), id: game.into(), name: name.clone(), why: Some(why), ..Event::default() });
        let mut whose: Vec<u32> = self.programs(game).iter().map(|p| p.1).collect();
        whose.sort_unstable();
        whose.dedup();
        for session in whose {
            self.tell(session, json!({ "type": kind, "game": game, "name": name, "why": why }), deeds);
        }
    }

    /// To the window of one person, which opens for it if it has to.
    fn tell(&mut self, session: u32, words: Value, deeds: &mut Vec<Deed>) {
        let mut there = false;
        for app in self.apps.iter().filter(|(_, (s, _))| *s == session).map(|(app, _)| *app) {
            deeds.push(Deed::Tell(Some(app), words.clone()));
            there = true;
        }
        if !there {
            self.news.push((session, self.now + NEWS, words));
            deeds.push(Deed::Wake(session));
        }
    }

    fn name(&self, game: &str) -> String {
        let open = self.look.games.get(game).map(|g| &g.name);
        let known = || self.found.iter().find(|f| f.id == game).map(|f| &f.name);
        let seen = || self.kept.seen.get(game).map(|s| &s.name);
        open.or_else(known).or_else(seen).cloned().unwrap_or_default()
    }

    pub fn is_here(&self, session: u32) -> bool {
        self.look.sessions.iter().any(|s| s.id == session && s.here)
    }

    pub fn signed_in(&self) -> impl Iterator<Item = u32> + '_ {
        self.look.sessions.iter().map(|s| s.id)
    }

    pub fn is_signed_in(&self, session: u32) -> bool {
        self.signed_in().any(|s| s == session)
    }

    /// The clock runs while a game is open that counts, unless the screen is locked.
    fn counts(&self, id: &str, game: &Running) -> bool {
        self.gate.counts(id) && game.programs.iter().any(|p| self.is_here(p.1))
    }

    fn count(&mut self, step: Duration) {
        let Some(day) = self.kept.plan.today(self.now).cloned() else { return };
        if !self.look.games.iter().any(|(id, game)| self.counts(id, game)) {
            return;
        }
        self.rest += step.min(Duration::from_secs(5));
        let used = used_on(&day, &self.kept.used) + self.rest.as_secs() as i64;
        self.rest -= Duration::from_secs(self.rest.as_secs());
        self.kept.used.insert(day.day, used);
        self.kept.tidy();
    }

    /// Games that no launcher knows of get a button too, once they have been open.
    fn remember_starts(&mut self) {
        for (id, game) in &self.look.games {
            let known = self.found.iter().any(|f| f.id == *id && !f.start.is_empty());
            let new = self.kept.seen.get(id).is_none_or(|s| s.start != game.start);
            if !known && new && !game.start.is_empty() && (self.kept.seen.len() < 60 || self.kept.seen.contains_key(id)) {
                self.kept.seen.insert(id.clone(), Seen { name: game.name.clone(), start: game.start.clone() });
                self.sent_found = false;
            }
        }
    }

    // ---- what goes on ---------------------------------------------------------------------

    /// Is anybody there, and which games are open? For the story of the day.
    fn write_down(&mut self) {
        if !self.claimed() {
            return;
        }
        let mut now: BTreeMap<String, String> = BTreeMap::new();
        if self.look.sessions.iter().any(|s| s.here) && self.idle().is_none_or(|idle| idle < AWAY) {
            now.insert(String::new(), String::new());
        }
        for (id, game) in &self.look.games {
            if self.gate.may_stay(id) && game.programs.iter().any(|p| self.is_here(p.1)) {
                now.insert(id.clone(), game.name.clone());
            }
        }
        let over: Vec<String> = self.kept.spans.keys().filter(|id| !now.contains_key(*id)).cloned().collect();
        for id in over {
            self.end_span(&id, self.now);
        }
        for (id, name) in now {
            let span = self.kept.spans.entry(id.clone()).or_insert(Span { name, since: self.now, told: self.now });
            if self.now - span.told >= PIECE {
                let (since, name) = (span.told, span.name.clone());
                span.told = self.now;
                self.add_span(&id, name, since, self.now);
            }
        }
    }

    fn end_span(&mut self, id: &str, at: i64) {
        if let Some(span) = self.kept.spans.remove(id) {
            if at > span.told {
                self.add_span(id, span.name, span.told, at);
            }
        }
    }

    fn add_span(&mut self, id: &str, name: String, since: i64, at: i64) {
        let kind = if id.is_empty() { "on" } else { "game" };
        self.kept.add(Event { at, kind: kind.into(), id: id.into(), name, since: Some(since), ..Event::default() });
    }

    /// Blue screens, as Windows has written them down. It may take a day until it names the driver.
    pub fn crashes(&mut self, crashes: Vec<Crash>) {
        if !self.claimed() {
            return;
        }
        for crash in crashes.iter().rev().filter(|c| !self.kept.crashes.contains(c)).cloned().collect::<Vec<_>>() {
            self.kept.add(Event { at: crash.at, kind: "crash".into(), code: crash.code, driver: crash.driver, ..Event::default() });
        }
        self.kept.crashes = crashes;
    }

    /// Seconds since somebody touched anything, if a window tells.
    fn idle(&self) -> Option<u64> {
        self.touches().map(|(idle, _)| idle).min()
    }

    fn touches(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.apps.values().filter(|(session, _)| self.is_here(*session)).filter_map(|(_, touch)| *touch)
    }

    // ---- to the counter -------------------------------------------------------------------

    fn report(&mut self, deeds: &mut Vec<Deed>) {
        if !self.online || !self.claimed() {
            return;
        }
        let next = self.kept.events.iter().take(100).collect::<Vec<_>>();
        if let Some(last) = next.last().map(|e| e.n) {
            // Once more if nobody has confirmed them.
            if last != self.sent_events.0 || self.now - self.sent_events.1 >= 30 {
                deeds.push(Deed::Send(json!({ "type": "events", "events": next })));
                self.sent_events = (last, self.now);
            }
        }
        let open: Vec<String> = self.look.games.keys().cloned().collect();
        let every = if self.watched { LIVELY } else { QUIET };
        if self.now - self.sent_state >= every || open != self.sent_open || !self.sent_found {
            deeds.push(Deed::Send(self.state()));
            (self.sent_state, self.sent_open, self.sent_found) = (self.now, open, true);
        }
    }

    fn state(&self) -> Value {
        let mut state = json!({
            "type": "state",
            "idle": self.idle(),
            "level": self.touches().map(|(_, level)| level).max().unwrap_or(0).min(10),
            "games": self.games(),
            "used": self.kept.used,
            "closing": self.gate.leaving(),
            "cpu": self.vitals.cpu, "memory": self.vitals.memory, "battery": self.vitals.battery, "plugged": self.vitals.plugged,
            "admin": self.look.sessions.iter().any(|s| s.admin),
            "window": !self.apps.is_empty(),
            "locked": !self.look.sessions.iter().any(|s| s.here),
        });
        if !self.sent_found {
            let mut found: Vec<Value> = self.found.iter().filter(|f| f.game).map(|f| json!({ "id": short(&f.id), "name": short(&f.name) })).collect();
            found.extend(self.kept.seen.iter().map(|(id, s)| json!({ "id": short(id), "name": short(&s.name) })));
            found.truncate(300);
            state["found"] = found.into();
        }
        state
    }

    /// What is open. Something that will be gone in a moment is not.
    fn games(&self) -> Vec<Value> {
        let open = self.look.games.iter().filter(|(id, _)| !self.claimed() || self.gate.may_stay(id));
        open.take(20).map(|(id, g)| json!({ "id": short(id), "name": short(&g.name), "since": g.since + self.kept.ahead, "counts": self.counts(id, g) })).collect()
    }

    /// The counter is there, and has heard who this is.
    pub fn up(&mut self) {
        self.online = true;
        self.trouble.clear();
        (self.sent_state, self.sent_events, self.sent_found) = (0, (0, 0), false);
    }

    /// `trouble` says why, if it is not just the network.
    pub fn down(&mut self, trouble: &str) -> Vec<Deed> {
        self.online = false;
        self.watched = false;
        self.trouble = trouble.into();
        let mut deeds = Vec::new();
        if !trouble.is_empty() && trouble != "away" {
            if let Some((app, _)) = self.joining.take() {
                deeds.push(Deed::Tell(app, json!({ "type": "refused", "error": trouble })));
                deeds.push(self.connect());
            }
        }
        deeds
    }

    /// Nobody answers there, and somebody waits for it.
    pub fn away(&mut self) -> Vec<Deed> {
        self.online = false;
        let Some((app, _)) = self.joining.take() else { return Vec::new() };
        vec![Deed::Tell(app, json!({ "type": "refused", "error": "away" })), self.connect()]
    }

    pub fn heard(&mut self, now: i64, words: Value) -> Vec<Deed> {
        if let Some(theirs) = words.get("now").and_then(Value::as_f64) {
            let ahead = theirs as i64 - now;
            if (ahead - self.kept.ahead).abs() > 2 {
                self.move_clock(ahead);
            }
        }
        let mut deeds = Vec::new();
        match serde_json::from_value(words) {
            Ok(Said::Joined { key }) => {
                let at = self.joining.take().map(|(_, at)| at).unwrap_or_default();
                let used_before = Kept { last: self.kept.last, crashes: Vec::new(), ahead: self.kept.ahead, beat: self.now, seen: std::mem::take(&mut self.kept.seen), ..Kept::default() };
                self.kept = Kept { counter: Some(Counter { at, key }), ..used_before };
                self.gate = Gate::new(self.pace);
                self.up();
                deeds.extend([Deed::Tell(None, json!({ "type": "joined" })), self.connect(), Deed::Find, Deed::Save]);
            }
            Ok(Said::Refused { error, wait }) => {
                self.online = false;
                if let Some((app, _)) = self.joining.take() {
                    deeds.push(Deed::Tell(app, json!({ "type": "refused", "error": error, "wait": wait })));
                    deeds.push(self.connect());
                }
                self.trouble = error;
            }
            Ok(Said::LetGo) => deeds.extend(self.forget()),
            Ok(Said::Plan(plan)) => {
                self.kept.plan = plan;
                deeds.push(Deed::Save);
            }
            Ok(Said::View(view)) => self.view = Value::Object(view.into_iter().filter(|(key, _)| key != "now" && key != "type").collect()),
            Ok(Said::Watch { on }) => {
                self.watched = on;
                self.sent_state = 0;
            }
            Ok(Said::Got { n }) => {
                self.kept.confirmed(n);
                self.kept.last = self.kept.last.max(n); // a seat goes on counting where its last PC stopped
                self.sent_events = (0, 0);
            }
            Ok(Said::Done { id, rest }) => {
                if let Some((app, theirs, _)) = self.wishes.remove(&id) {
                    deeds.push(Deed::Tell(Some(app), done(theirs, rest)));
                }
            }
            Ok(Said::Say { text }) => {
                let here: Vec<u32> = self.look.sessions.iter().filter(|s| s.here).map(|s| s.id).collect();
                for session in here {
                    self.tell(session, json!({ "type": "say", "text": text }), &mut deeds);
                }
            }
            Ok(Said::Look { id }) => deeds.extend([Deed::Programs(id), Deed::Tell(None, json!({ "type": "looked" }))]),
            Ok(Said::Other) | Err(_) => {}
        }
        deeds
    }

    /// The counter's clock is the one that counts. Nobody at this PC can change that one.
    fn move_clock(&mut self, ahead: i64) {
        let by = ahead - self.kept.ahead;
        self.kept.ahead = ahead;
        self.now += by;
        self.saved += by;
        for span in self.kept.spans.values_mut() {
            span.since += by;
            span.told += by;
        }
    }

    /// This PC is nobody's again.
    fn forget(&mut self) -> Vec<Deed> {
        let ahead = self.kept.ahead;
        self.kept = Kept { ahead, beat: self.now, seen: std::mem::take(&mut self.kept.seen), ..Kept::default() };
        self.gate = Gate::new(self.pace);
        self.view = json!({});
        self.online = false;
        self.trouble.clear();
        self.tries = Tries::default();
        vec![Deed::Save, Deed::Connect(None), Deed::Tell(None, json!({ "type": "let_go" }))]
    }

    /// The programs that are open, for an adult who has asked.
    pub fn programs_are(&self, id: u64, programs: Vec<Value>) -> Deed {
        Deed::Send(json!({ "type": "programs", "id": id, "programs": programs }))
    }

    /// The guard ends, or the PC falls asleep.
    pub fn bye(&mut self, why: &str) -> Vec<Deed> {
        for id in self.kept.spans.keys().cloned().collect::<Vec<_>>() {
            self.end_span(&id, self.now);
        }
        self.kept.end = match why {
            "off" => End::Off,
            "stopped" => End::Stopped,
            _ => End::Crash,
        };
        let mut deeds = Vec::new();
        if self.online {
            self.sent_events = (0, 0);
            self.report(&mut deeds);
            deeds.push(Deed::Send(json!({ "type": "bye", "why": why })));
        }
        deeds.push(Deed::Save);
        deeds
    }

    // ---- to the window --------------------------------------------------------------------

    pub fn app_here(&mut self, app: App, session: u32) -> Vec<Deed> {
        self.apps.insert(app, (session, None));
        self.sent_state = 0;
        let mut deeds = vec![Deed::Tell(Some(app), self.now_showing())];
        let (theirs, others) = std::mem::take(&mut self.news).into_iter().partition(|(s, _, _)| *s == session);
        self.news = others;
        deeds.extend(theirs.into_iter().map(|(_, _, words)| Deed::Tell(Some(app), words)));
        deeds
    }

    pub fn app_gone(&mut self, app: App) {
        self.apps.remove(&app);
        self.sent_state = 0;
    }

    /// Without a window, nobody hears why a game has closed. So everybody who is here gets one, on a PC with rules.
    pub fn without_window(&self) -> Vec<u32> {
        if !self.claimed() {
            return Vec::new();
        }
        self.look.sessions.iter().filter(|s| s.here && !self.apps.values().any(|(session, _)| *session == s.id)).map(|s| s.id).collect()
    }

    pub fn found(&mut self, found: Arc<Vec<Found>>) {
        if self.found != found {
            self.found = found;
            self.sent_found = false;
        }
    }

    pub fn vitals(&mut self, vitals: Vitals) {
        self.vitals = vitals;
    }

    fn show(&mut self, deeds: &mut Vec<Deed>) {
        if self.apps.is_empty() {
            return;
        }
        let face = self.now_showing();
        let same = |a: &Value, b: &Value| a.as_object().zip(b.as_object()).is_some_and(|(a, b)| a.len() == b.len() && a.iter().all(|(k, v)| k == "now" || b.get(k) == Some(v)));
        if !same(&face, &self.face) {
            deeds.push(Deed::Tell(None, face.clone()));
            self.face = face;
        }
    }

    /// All that the window shows. The page works out the rest.
    fn now_showing(&self) -> Value {
        let counter = self.kept.counter.as_ref();
        let plan = &self.kept.plan;
        let (play, why, left, hours) = match self.play() {
            Play::Free => ("free", None, None, false),
            Play::Yes { left, hours } => ("yes", None, Some(left), hours),
            Play::No(why) => ("no", Some(why), None, false),
        };
        let today = plan.today(self.now);
        let day = today.map(|d| json!({ "day": d.day, "start": d.start, "end": d.end, "from": d.from, "to": d.to, "allow": d.allow, "used": used_on(d, &self.kept.used) }));
        let next = today.and_then(|d| plan.days.iter().find(|n| n.start >= d.end && n.allow > 0 && n.from < n.to));
        let mut wall: Vec<Value> = self.found.iter().filter(|f| !f.start.is_empty()).map(|f| json!({ "id": f.id, "name": f.name, "game": f.game, "treat": plan.treat(&f.id) })).collect();
        let more = self.kept.seen.iter().filter(|(id, _)| !self.found.iter().any(|f| f.id == **id && !f.start.is_empty()));
        wall.extend(more.map(|(id, s)| json!({ "id": id, "name": s.name, "game": true, "treat": plan.treat(id) })));
        // So that the window can give them the keyboard.
        let programs: BTreeMap<&String, Vec<u32>> = self.look.games.iter().map(|(id, g)| (id, g.programs.iter().map(|p| p.0).collect())).collect();
        json!({
            "type": "face", "now": self.now, "version": VERSION, "pc": self.pc, "mine": counter.is_none(),
            "counter": counter.map(|c| json!({ "at": if c.at == HOME { "" } else { &c.at }, "home": c.at == HOME })),
            "online": self.online, "trouble": self.trouble, "watched": self.watched,
            "seat": plan.seat, "name": plan.name, "family": plan.family, "language": plan.language,
            "limits": plan.limits, "stopped_until": plan.stopped_until, "late_until": plan.late_until,
            "play": play, "why": why, "left": left, "hours": hours, "day": day, "next": next,
            "games": self.games(), "programs": programs, "closing": self.gate.leaving(), "wall": wall, "view": self.view,
            "admin": self.look.sessions.iter().any(|s| s.admin),
        })
    }

    pub fn wants(&mut self, app: App, wish: Wish) -> Vec<Deed> {
        match wish {
            Wish::Touch { idle, level } => {
                if let Some((_, touch)) = self.apps.get_mut(&app) {
                    *touch = Some((idle, level));
                }
                Vec::new()
            }
            Wish::Find => vec![Deed::Find],
            Wish::Open { game } => vec![Deed::Tell(Some(app), self.open(&game))],
            Wish::Do { id, rest } => {
                if !self.online {
                    return vec![Deed::Tell(Some(app), json!({ "type": "done", "id": id, "error": "away" }))];
                }
                self.last_wish += 1;
                self.wishes.insert(self.last_wish, (app, id, self.now + PATIENCE));
                let mut words = done(self.last_wish, rest);
                words["type"] = "do".into();
                vec![Deed::Send(words)]
            }
            Wish::Join { at, code } if !self.claimed() => {
                self.joining = Some((Some(app), at.clone()));
                vec![Deed::Connect(Some((at, json!({ "type": "join", "code": code, "version": VERSION, "pc": self.pc }))))]
            }
            Wish::Claim(claim) if !self.claimed() => {
                self.joining = Some((Some(app), HOME.into()));
                let words = json!({
                    "type": "claim", "secret": "", "login": claim.login, "password": claim.password, "name": claim.name, "zone": claim.zone,
                    "language": claim.language, "version": VERSION, "pc": self.pc,
                });
                vec![Deed::Home, Deed::Connect(Some((HOME.into(), words)))]
            }
            Wish::Join { .. } | Wish::Claim(_) => vec![Deed::Tell(Some(app), json!({ "type": "refused", "error": "claimed" }))],
            Wish::Leave { code } => self.leave(app, &code),
        }
    }

    /// Somebody clicks on a game. Whether it may open is decided here, and the window starts it, because a game that a
    /// service starts would run with the rights of one.
    fn open(&mut self, id: &str) -> Value {
        let found = self.found.iter().find(|f| f.id == id);
        let seen = self.kept.seen.get(id);
        let (start, args) = match (found.filter(|f| !f.start.is_empty()), seen) {
            (Some(found), _) => (found.start.as_str(), found.args.as_str()),
            (None, Some(seen)) => (seen.start.as_str(), ""),
            (None, None) => ("", ""),
        };
        let words = json!({ "type": "start", "game": id, "name": self.name(id), "start": start, "args": args });
        if !self.claimed() || found.is_some_and(|f| !f.game) {
            return words;
        }
        let why = match (self.kept.plan.treat(id), self.play()) {
            (Treat::Free, _) | (_, Play::Free) | (Treat::Time, Play::Yes { .. }) => None,
            (Treat::Never, _) => Some(Why::Never),
            (Treat::Time, Play::No(why)) => Some(why),
        };
        if let Some(why) = why {
            return json!({ "type": "not_now", "game": id, "name": self.name(id), "why": why });
        }
        self.gate.open(id);
        words
    }

    fn leave(&mut self, app: App, code: &str) -> Vec<Deed> {
        let refused = |error: &str, wait: Option<i64>| vec![Deed::Tell(Some(app), json!({ "type": "refused", "error": error, "wait": wait }))];
        if !self.claimed() {
            return Vec::new();
        }
        if self.tries.until > self.now {
            return refused("too_many_tries", Some(self.tries.until - self.now));
        }
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        if code.is_empty() || code != self.kept.plan.release {
            self.tries.missed += 1;
            if self.tries.missed >= 5 {
                self.tries.until = self.now + (60 << (self.tries.missed - 5).min(6));
                return refused("too_many_tries", Some(self.tries.until - self.now));
            }
            return refused("wrong_code", None);
        }
        let mut deeds = Vec::new();
        if self.online {
            deeds.push(Deed::Send(json!({ "type": "bye", "why": "released" })));
        }
        deeds.extend(self.forget());
        deeds
    }

    fn wishes_run_out(&mut self, deeds: &mut Vec<Deed>) {
        let now = self.now;
        self.wishes.retain(|_, (app, id, until)| {
            if *until < now {
                deeds.push(Deed::Tell(Some(*app), json!({ "type": "done", "id": id, "error": "away" })));
            }
            *until >= now
        });
    }
}

fn done(id: u64, rest: serde_json::Map<String, Value>) -> Value {
    let mut words = Value::Object(rest.into_iter().filter(|(key, _)| key != "now").collect());
    words["type"] = "done".into();
    words["id"] = id.into();
    words
}

/// The counter takes no more than this.
pub fn short(text: &str) -> String {
    text.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::{plan, DAWN, HOUR};

    const HERE: Session = Session { id: 1, here: true, locked: false, admin: false };

    struct Pc {
        brain: Brain,
        now: i64,
        look: Look,
    }

    impl Pc {
        /// Eleven hours after dawn, which is within the hours of the day, with a window and an hour to play.
        fn new() -> Self {
            Self::with(Kept { counter: Some(Counter { at: "https://x".into(), key: "k".into() }), plan: plan(), beat: DAWN + 11 * HOUR, ..Kept::default() })
        }

        fn with(kept: Kept) -> Self {
            let now = DAWN + 11 * HOUR;
            let mut pc = Self { brain: Brain::new(kept, "PC-1".into(), now, now - 60), now, look: Look { sessions: vec![HERE], ..Look::default() } };
            pc.brain.app_here(1, 1);
            pc.wait(1);
            pc
        }

        fn open(&mut self, id: &str) {
            let game = Running { name: id.to_uppercase(), since: self.now, programs: vec![(40, 1), (41, 1)], start: format!("/games/{id}.exe") };
            self.look.games.insert(id.into(), game);
        }

        fn wait(&mut self, seconds: i64) -> Vec<Deed> {
            let mut deeds = Vec::new();
            for _ in 0..seconds {
                self.now += 1;
                deeds.extend(self.brain.tick(self.now, Duration::from_secs(1), self.look.clone()));
            }
            deeds.retain(|d| *d != Deed::Save && !matches!(d, Deed::Tell(_, words) if words["type"] == "face"));
            deeds
        }

        fn say(&mut self, words: Value) -> Vec<Deed> {
            self.brain.heard(self.now, words)
        }

        fn wants(&mut self, wish: Value) -> Vec<Deed> {
            self.brain.wants(1, serde_json::from_value(wish).unwrap())
        }

        fn used(&self) -> i64 {
            self.brain.kept.used.values().sum()
        }

        fn told(&self) -> Vec<(&str, &str)> {
            self.brain.kept.events.iter().map(|e| (e.kind.as_str(), e.id.as_str())).collect()
        }
    }

    fn sent(deeds: &[Deed], kind: &str) -> Vec<Value> {
        deeds.iter().filter_map(|d| if let Deed::Send(words) = d { Some(words.clone()) } else { None }).filter(|w| w["type"] == kind).collect()
    }

    #[test]
    fn without_the_counter_the_rules_go_on() {
        let mut pc = Pc::new();
        assert_eq!(pc.wants(json!({ "type": "open", "game": "cs2" })), [Deed::Tell(Some(1), json!({ "type": "start", "game": "cs2", "name": "", "start": "", "args": "" }))]);
        pc.open("cs2");
        assert_eq!(pc.wait(3600), []);
        assert_eq!(pc.used(), 3600);
        assert_eq!(pc.wait(59), []);
        let deeds = pc.wait(2);
        assert_eq!(deeds, [Deed::Tell(None, json!({ "type": "close", "programs": [40, 41] })), Deed::Tell(Some(1), json!({ "type": "closed", "game": "cs2", "name": "CS2", "why": "time" }))]);
        assert_eq!(pc.wait(20), [Deed::End(vec![40, 41])]);
        assert_eq!(pc.used(), 3600, "the minute to finish is free");
        assert_eq!(pc.brain.play(), Play::No(Why::Time));
        pc.look.games.clear();
        pc.wait(1);
        pc.open("cs2");
        assert_eq!(pc.wait(1), [Deed::End(vec![40, 41]), Deed::Tell(Some(1), json!({ "type": "blocked", "game": "cs2", "name": "CS2", "why": "time" }))]);
    }

    #[test]
    fn a_game_from_elsewhere_can_be_opened_here_with_one_click() {
        let mut pc = Pc::new();
        pc.open("file:odd.exe");
        assert_eq!(pc.wait(1)[0], Deed::End(vec![40, 41]));
        assert_eq!(pc.brain.kept.events.last().unwrap().why, Some(Why::Elsewhere));
        pc.look.games.clear();
        pc.wait(1);
        let start = json!({ "type": "start", "game": "file:odd.exe", "name": "FILE:ODD.EXE", "start": "/games/file:odd.exe.exe", "args": "" });
        assert_eq!(pc.wants(json!({ "type": "open", "game": "file:odd.exe" })), [Deed::Tell(Some(1), start)]);
        pc.open("file:odd.exe");
        assert_eq!(pc.wait(10), []);
        assert_eq!(pc.brain.now_showing()["wall"], json!([{ "id": "file:odd.exe", "name": "FILE:ODD.EXE", "game": true, "treat": "time" }]));
        pc.brain.kept.plan.stopped_until = pc.now + 999;
        assert_eq!(pc.wants(json!({ "type": "open", "game": "file:odd.exe" })), [Deed::Tell(Some(1), json!({ "type": "not_now", "game": "file:odd.exe", "name": "FILE:ODD.EXE", "why": "stopped" }))]);
    }

    #[test]
    fn nobody_in_front_of_the_screen_and_the_clock_stands_still() {
        let mut pc = Pc::new();
        pc.wants(json!({ "type": "open", "game": "cs2" }));
        pc.open("cs2");
        pc.wait(100);
        pc.look.sessions[0] = Session { here: false, locked: true, ..HERE };
        pc.wait(100);
        assert_eq!(pc.used(), 100);
        assert_eq!(pc.told(), [("on", ""), ("game", "cs2")]);
        pc.look.sessions[0] = HERE;
        pc.wait(10);
        assert_eq!(pc.used(), 110);
    }

    #[test]
    fn the_window_opens_when_there_is_something_to_say() {
        let mut pc = Pc::new();
        pc.brain.app_gone(1);
        assert_eq!(pc.brain.without_window(), [1]);
        pc.open("cs2");
        assert_eq!(pc.wait(1), [Deed::End(vec![40, 41]), Deed::Wake(1)]);
        let deeds = pc.brain.app_here(2, 1);
        assert_eq!(deeds[1], Deed::Tell(Some(2), json!({ "type": "blocked", "game": "cs2", "name": "CS2", "why": "elsewhere" })));
        assert_eq!(pc.brain.app_here(3, 1).len(), 1, "it says so once");
    }

    #[test]
    fn a_pc_that_belongs_to_nobody_is_left_alone() {
        let mut pc = Pc::with(Kept::default());
        pc.open("cs2");
        assert_eq!(pc.wait(7200), []);
        assert_eq!((pc.used(), pc.told().len()), (0, 0));
        assert_eq!(pc.brain.now_showing()["mine"], true);
        assert_eq!(pc.wants(json!({ "type": "leave", "code": "" })), []);
    }

    #[test]
    fn joins_a_counter_and_is_let_go() {
        let mut pc = Pc::with(Kept::default());
        let deeds = pc.wants(json!({ "type": "join", "at": "https://x", "code": "ABCD2345" }));
        assert_eq!(deeds, [Deed::Connect(Some(("https://x".into(), json!({ "type": "join", "code": "ABCD2345", "version": VERSION, "pc": "PC-1" }))))]);
        assert_eq!(pc.say(json!({ "type": "refused", "error": "wrong_code" })), [Deed::Tell(Some(1), json!({ "type": "refused", "error": "wrong_code", "wait": null })), Deed::Connect(None)]);
        pc.wants(json!({ "type": "join", "at": "https://x", "code": "ABCD2345" }));
        let deeds = pc.say(json!({ "type": "joined", "now": pc.now, "key": "secret" }));
        assert_eq!(deeds[1], Deed::Connect(Some(("https://x".into(), json!({ "type": "hello", "key": "secret", "version": VERSION, "pc": "PC-1" })))));
        let mut words = serde_json::to_value(plan()).unwrap();
        words["type"] = "plan".into();
        pc.say(words);
        assert_eq!(pc.brain.play(), Play::Yes { left: HOUR, hours: false });
        assert_eq!(pc.wants(json!({ "type": "join", "at": "https://y", "code": "X" })), [Deed::Tell(Some(1), json!({ "type": "refused", "error": "claimed" }))]);
        assert_eq!(pc.say(json!({ "type": "let_go" })), [Deed::Save, Deed::Connect(None), Deed::Tell(None, json!({ "type": "let_go" }))]);
        assert_eq!(pc.brain.play(), Play::Free);
    }

    #[test]
    fn a_counter_that_does_not_answer() {
        let mut pc = Pc::with(Kept::default());
        pc.wants(json!({ "type": "claim", "login": "Kim", "password": "long enough", "name": "Min", "zone": "UTC", "language": "en" }));
        assert_eq!(pc.brain.down("away"), [], "it is still starting");
        assert_eq!(pc.brain.away(), [Deed::Tell(Some(1), json!({ "type": "refused", "error": "away" })), Deed::Connect(None)]);
        assert_eq!(pc.brain.away(), []);
        let mut pc = Pc::new();
        assert_eq!(pc.brain.down("other_version"), []);
        assert_eq!(pc.brain.now_showing()["trouble"], "other_version");
    }

    #[test]
    fn a_counter_that_does_not_know_this_pc_any_more_changes_nothing() {
        let mut pc = Pc::new();
        assert_eq!(pc.say(json!({ "type": "refused", "error": "unknown_pc" })), []);
        pc.open("cs2");
        assert!(pc.wait(1).contains(&Deed::End(vec![40, 41])));
    }

    #[test]
    fn the_code_that_lets_go() {
        let mut pc = Pc::new();
        for _ in 0..4 {
            assert_eq!(pc.wants(json!({ "type": "leave", "code": "000000" })), [Deed::Tell(Some(1), json!({ "type": "refused", "error": "wrong_code", "wait": null }))]);
        }
        let wait = |pc: &mut Pc, code: &str| match &pc.wants(json!({ "type": "leave", "code": code }))[..] {
            [Deed::Tell(_, words)] => words["wait"].as_i64(),
            _ => None,
        };
        assert_eq!(wait(&mut pc, "1"), Some(60));
        pc.wait(30);
        assert_eq!(wait(&mut pc, "123456"), Some(30), "not even the right one");
        pc.wait(30);
        assert_eq!(wait(&mut pc, "2"), Some(120));
        pc.wait(120);
        pc.brain.up();
        assert_eq!(pc.wants(json!({ "type": "leave", "code": "123 456" }))[0], Deed::Send(json!({ "type": "bye", "why": "released" })));
        assert!(!pc.brain.claimed());
        let mut empty = Pc::new();
        empty.brain.kept.plan.release.clear();
        assert_eq!(empty.wants(json!({ "type": "leave", "code": "" })), [Deed::Tell(Some(1), json!({ "type": "refused", "error": "wrong_code", "wait": null }))]);
    }

    #[test]
    fn tells_the_counter_how_things_are() {
        let mut pc = Pc::new();
        pc.brain.up();
        let deeds = pc.wait(31);
        let states = sent(&deeds, "state");
        assert_eq!(states.len(), 3);
        assert!(states[0]["found"] == json!([]) && states[1].get("found").is_none());
        assert_eq!((&states[0]["idle"], &states[0]["window"], &states[0]["locked"]), (&Value::Null, &json!(true), &json!(false)));
        pc.say(json!({ "type": "watch", "on": true }));
        pc.wants(json!({ "type": "touch", "idle": 3, "level": 7 }));
        let states = sent(&pc.wait(10), "state");
        assert!(states.len() == 5 && states[0]["idle"] == 3 && states[0]["level"] == 7);
        pc.wants(json!({ "type": "open", "game": "cs2" }));
        pc.open("cs2");
        let since = pc.now;
        let deeds = pc.wait(1);
        assert_eq!(sent(&deeds, "state")[0]["games"], json!([{ "id": "cs2", "name": "CS2", "since": since, "counts": true }]), "at once");
        assert_eq!(sent(&pc.wait(2), "state")[0]["used"], json!({ "2027-01-15": 3 }));
    }

    #[test]
    fn events_are_repeated_until_they_are_confirmed() {
        let mut pc = Pc::new();
        pc.open("cs2");
        pc.wait(1);
        pc.look.games.clear();
        pc.wait(5);
        pc.brain.up();
        let first = sent(&pc.wait(1), "events");
        assert_eq!(first[0]["events"][0]["kind"], "blocked");
        assert_eq!(sent(&pc.wait(20), "events").len(), 0);
        let again = sent(&pc.wait(10), "events");
        assert_eq!(again, first);
        pc.say(json!({ "type": "got", "n": again[0]["events"][0]["n"] }));
        assert_eq!(sent(&pc.wait(40), "events").len(), 0);
        pc.say(json!({ "type": "got", "n": 900 }));
        pc.wait(300);
        assert_eq!(pc.brain.kept.last, 901, "another PC had this seat before");
    }

    #[test]
    fn what_was_missed_while_the_service_was_not_there() {
        let kept = || Kept { counter: Some(Counter { at: HOME.into(), key: "k".into() }), plan: plan(), beat: DAWN, ..Kept::default() };
        let events = |kept: Kept, now: i64, boot: i64| Brain::new(kept, String::new(), now, boot).kept.events.into_iter().map(|e| (e.kind, e.since.unwrap(), e.at)).collect::<Vec<_>>();
        let gap = |since, at| [("gap".to_owned(), since, at)];
        assert_eq!(events(Kept { end: End::Off, ..kept() }, DAWN + HOUR, DAWN + HOUR - 40), [], "a normal night");
        assert_eq!(events(Kept { end: End::Stopped, ..kept() }, DAWN + HOUR, DAWN - 99), gap(DAWN, DAWN + HOUR));
        assert_eq!(events(Kept { end: End::Stopped, ..kept() }, DAWN + 60, DAWN - 99), [], "an update");
        assert_eq!(events(Kept { end: End::Off, ..kept() }, DAWN + HOUR, DAWN + 1800), gap(DAWN + 1800, DAWN + HOUR), "it did not start with Windows");
        assert_eq!(events(Kept { end: End::Crash, ..kept() }, DAWN + HOUR, DAWN + HOUR - 40), [], "a power cut");
        let open = Kept { spans: BTreeMap::from([("cs2".into(), Span { name: "CS2".into(), since: DAWN - 900, told: DAWN - 300 })]), ..kept() };
        assert_eq!(events(open, DAWN + 60, DAWN + 30), [("game".to_owned(), DAWN - 300, DAWN)]);
        assert_eq!(events(Kept { beat: DAWN, ..Kept::default() }, DAWN + HOUR, 0), [], "nobody's PC");
    }

    #[test]
    fn the_counters_clock_counts() {
        let mut pc = Pc::new();
        pc.say(json!({ "type": "beat", "now": pc.now + 6 * HOUR }));
        assert_eq!(pc.brain.play(), Play::No(Why::Hours));
        pc.wait(1);
        assert_eq!(pc.brain.play(), Play::No(Why::Hours));
        assert_eq!(pc.told(), [], "that was no time in which anything happened");
        let kept = pc.brain.kept.clone();
        assert_eq!(Brain::new(kept, String::new(), pc.now, 0).play(), Play::No(Why::Hours), "also after a restart without a network");
    }

    #[test]
    fn a_day_with_long_games_is_told_in_pieces() {
        let mut pc = Pc::new();
        pc.brain.kept.plan.limits = false;
        pc.open("cs2");
        pc.wait(700);
        assert_eq!(pc.told(), [("on", ""), ("game", "cs2"), ("on", ""), ("game", "cs2")]);
        pc.now += 3600; // asleep
        pc.wait(1);
        let last = pc.brain.kept.events.last().unwrap();
        assert!(last.at < pc.now - 3599, "sleep is no time in which somebody played");
    }

    #[test]
    fn wishes_go_to_the_counter_and_come_back() {
        let mut pc = Pc::new();
        let ask = json!({ "type": "do", "id": 5, "what": "ask", "minutes": 30, "text": "" });
        let away = [Deed::Tell(Some(1), json!({ "type": "done", "id": 5, "error": "away" }))];
        assert_eq!(pc.wants(ask.clone()), away);
        pc.brain.up();
        assert_eq!(pc.wants(ask.clone()), [Deed::Send(json!({ "type": "do", "id": 1, "what": "ask", "minutes": 30, "text": "" }))]);
        assert_eq!(pc.say(json!({ "type": "done", "now": pc.now, "id": 1, "error": "wrong_code" })), [Deed::Tell(Some(1), json!({ "type": "done", "id": 5, "error": "wrong_code" }))]);
        pc.wants(ask);
        let deeds = pc.wait(17);
        assert_eq!(deeds.iter().filter(|d| **d == away[0]).count(), 1);
    }

    #[test]
    fn messages_and_a_look_at_the_programs() {
        let mut pc = Pc::new();
        assert_eq!(pc.say(json!({ "type": "say", "text": "Dinner" })), [Deed::Tell(Some(1), json!({ "type": "say", "text": "Dinner" }))]);
        assert_eq!(pc.say(json!({ "type": "look", "id": 3 })), [Deed::Programs(3), Deed::Tell(None, json!({ "type": "looked" }))]);
        assert_eq!(pc.say(json!({ "type": "something new", "x": 1 })), []);
        assert_eq!(pc.say(json!([1])), []);
        pc.say(json!({ "type": "view", "now": 1.0, "snacks": [], "orders": [] }));
        assert_eq!(pc.brain.now_showing()["view"], json!({ "snacks": [], "orders": [] }));
    }

    #[test]
    fn says_goodbye() {
        let mut pc = Pc::new();
        pc.brain.up();
        pc.wait(30);
        let deeds = pc.brain.bye("off");
        assert_eq!(sent(&deeds, "events")[0]["events"][0]["kind"], "on");
        assert_eq!(sent(&deeds, "bye"), [json!({ "type": "bye", "why": "off" })]);
        assert_eq!((pc.brain.kept.end, deeds.last()), (End::Off, Some(&Deed::Save)));
    }

    #[test]
    fn blue_screens_are_told_once_and_again_with_the_driver() {
        let mut pc = Pc::new();
        let crash = |driver: &str| Crash { at: DAWN, code: 0x133, driver: driver.into() };
        pc.brain.crashes(vec![crash("")]);
        pc.brain.crashes(vec![crash("")]);
        pc.brain.crashes(vec![crash("nvlddmkm")]);
        assert_eq!(pc.brain.kept.events.iter().map(|e| e.driver.as_str()).collect::<Vec<_>>(), ["", "nvlddmkm"]);
    }
}
