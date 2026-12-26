//! Sees what goes on at this PC, keeps to the rule about games, and tells the server. What it tells is all in
//! `pulse`, and the seat's page shows the same to whoever sits there.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ask::{ask, PATIENCE};
use crate::crashes::{self, Crash};
use crate::games::Games;
use crate::gate::{Act, Gate, Rule, Why};
use crate::home::There;
use crate::keyboard::{Keyboard, Window};
use crate::programs::{self, Programs};
use crate::vitals::{self, Vitals};

/// How long the server's last word counts. After that nothing is closed any more.
const TRUST: Duration = Duration::from_secs(20);
/// Between a goodbye and the PC falling asleep.
const HUSH: Duration = Duration::from_secs(5);

/// Something that happened to a game, for the server and for the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    pub kind: &'static str,
    pub id: String,
    pub name: String,
    pub why: Why,
}

/// What came of a pulse.
#[derive(Debug, PartialEq)]
pub enum Heard {
    Answer,
    Nothing,
    /// The server does not know this PC, or does not understand it.
    Refused,
}

#[derive(Deserialize)]
struct Answer {
    through: bool,
    session: Option<i64>,
    /// It has started anew and asks who this is.
    hello: bool,
}

pub struct Watch {
    games: Arc<Games>,
    state: Mutex<State>,
    /// One thing at a time, and nothing before then.
    speaking: Mutex<Option<Instant>>,
}

struct State {
    gate: Gate,
    keyboard: Keyboard,
    /// The programs of each open game.
    open: BTreeMap<String, Vec<u32>>,
    answer: Option<(Rule, Instant)>,
    events: Vec<Event>,
    vitals: Vitals,
    crashes: Vec<Crash>,
    hello: bool,
    delay: Option<u64>,
    looked: Instant,
}

impl State {
    fn rule(&self) -> Option<Rule> {
        self.answer.filter(|(_, at)| at.elapsed() < TRUST).map(|(rule, _)| rule)
    }
}

impl Watch {
    pub fn new(games: Arc<Games>) -> Self {
        let state = State {
            gate: Gate::default(),
            keyboard: Keyboard::default(),
            open: BTreeMap::new(),
            answer: None,
            events: Vec::new(),
            vitals: Vitals::new(),
            crashes: Vec::new(),
            hello: true,
            delay: None,
            looked: Instant::now(),
        };
        Self { games, state: Mutex::new(state), speaking: Mutex::default() }
    }

    /// Runs as long as the app. `there` tells where the server is, and `happened` hears of games that are closed.
    pub fn start(self: &Arc<Self>, there: impl Fn() -> Option<There> + Send + 'static, refused: impl Fn() + Send + 'static, happened: impl Fn(&Event) + Send + 'static) {
        self.games.look(); // before anything else, or a game that is open already would seem to be new
        let every = |pause: Duration, mut act: Box<dyn FnMut(&Self) + Send>| {
            let watch = self.clone();
            std::thread::spawn(move || loop {
                act(&watch);
                std::thread::sleep(pause);
            });
        };
        every(vitals::SAMPLE, Box::new(|watch| watch.state.lock().unwrap().vitals.sample()));
        let mut minutes = 0;
        every(Duration::from_secs(60), Box::new(move |watch| {
            watch.games.look();
            // Windows may take a few minutes to write down why it had to start again, and hours to name the driver.
            if vitals::up() < 15 * 60 || minutes % 60 == 0 {
                let crashes = crashes::look();
                let mut state = watch.state.lock().unwrap();
                if state.crashes != crashes {
                    state.crashes = crashes;
                    state.hello = true;
                }
            }
            minutes += 1;
        }));
        let mut programs = Programs::default();
        every(Duration::from_secs(1), Box::new(move |watch| watch.look(&mut programs).iter().for_each(&happened)));
        every(Duration::from_secs(2), Box::new(move |watch| {
            if watch.pulse(there()) == Heard::Refused {
                refused();
            }
        }));
    }

    /// Which games are open, and may they?
    fn look(&self, programs: &mut Programs) -> Vec<Event> {
        let games = self.games.found();
        let mut running: BTreeMap<String, (Vec<u32>, Duration)> = BTreeMap::new();
        for program in programs.look() {
            if let Some(game) = games.iter().find(|g| g.is(&program.file, program.path.as_deref())) {
                let (ids, age) = running.entry(game.id.clone()).or_default();
                ids.push(program.id);
                *age = program.age.max(*age);
            }
        }
        let ages = running.iter().map(|(id, (_, age))| (id.clone(), *age)).collect();
        let open: BTreeMap<_, _> = running.into_iter().map(|(id, (ids, _))| (id, ids)).collect();
        let acts = {
            let mut state = self.state.lock().unwrap();
            let (step, rule) = (state.looked.elapsed(), state.rule());
            state.looked = Instant::now();
            state.open.clone_from(&open);
            state.gate.look(step, &ages, rule)
        };
        if acts.is_empty() {
            self.hand_over(&open);
        }
        let event = |kind, id: String, why| {
            let name = games.iter().find(|g| g.id == id).map(|g| g.name.clone()).unwrap_or_default();
            Event { kind, id, name, why }
        };
        let mut events = Vec::new();
        for act in acts {
            match act {
                Act::Close(id, why) => {
                    programs::ask_to_close(&open[&id]);
                    events.push(event(if why == Why::Time { "closed" } else { "stopped" }, id, why));
                }
                Act::End(id) => open[&id].iter().for_each(|program| programs::end(*program)),
                Act::Stuck(id, why) => events.push(event("stuck", id, why)),
            }
        }
        self.state.lock().unwrap().events.extend(events.iter().cloned());
        events
    }

    /// To a game that has come up behind the strip.
    fn hand_over(&self, open: &BTreeMap<String, Vec<u32>>) {
        let (front, strip) = programs::front();
        let next = self.state.lock().unwrap().keyboard.look(&windows(open), front, strip);
        if let Some(window) = next {
            programs::bring_up(window);
        }
    }

    /// From the strip back to the game, if one is open.
    pub fn back(&self) {
        let last = {
            let state = self.state.lock().unwrap();
            state.keyboard.back(&windows(&state.open))
        };
        if let Some(window) = last {
            programs::bring_up(window);
        }
    }

    /// Tells the server how things are, and learns whether games may run.
    pub fn pulse(&self, there: Option<There>) -> Heard {
        let Some((address, key)) = there else { return Heard::Nothing };
        let quiet_until = self.speaking.lock().unwrap();
        if quiet_until.is_some_and(|until| Instant::now() < until) {
            return Heard::Nothing;
        }
        let (body, events, hello) = {
            let mut state = self.state.lock().unwrap();
            state.events.truncate(20);
            let events = std::mem::take(&mut state.events);
            let hello = std::mem::take(&mut state.hello);
            (self.tell(&mut state, &events, hello), events, hello)
        };
        let start = Instant::now();
        let reply = ask(address, PATIENCE, key.as_deref(), "/api/seat/pulse", Some(&body));
        let mut state = self.state.lock().unwrap();
        let status = reply.as_ref().map_or(0, |reply| reply.status);
        if let Some(answer) = reply.ok().filter(|r| r.status == 200).and_then(|r| serde_json::from_str::<Answer>(&r.body).ok()) {
            state.answer = Some((Rule { through: answer.through, session: answer.session }, Instant::now()));
            state.hello |= answer.hello;
            state.delay = key.is_some().then(|| start.elapsed().as_millis() as u64); // on the same PC there is none
            return Heard::Answer;
        }
        state.events.splice(0..0, events);
        state.hello |= hello;
        if matches!(status, 401 | 404 | 422) { Heard::Refused } else { Heard::Nothing }
    }

    fn tell(&self, state: &mut State, events: &[Event], hello: bool) -> String {
        let games = self.games.found();
        let name = |id: &str| games.iter().find(|g| g.id == id).map(|g| g.name.clone()).unwrap_or_default();
        let open: Vec<_> = state.gate.games().take(20).map(|(id, open)| json!({ "id": id, "name": name(id), "open": open })).collect();
        let vitals = state.vitals.read();
        let hello = hello.then(|| json!({ "name": pc_name(), "version": env!("CARGO_PKG_VERSION"), "up": vitals::up(), "crashes": state.crashes }));
        json!({
            "idle": vitals.idle, "level": vitals.level, "games": open, "closing": state.gate.leaving(), "events": events,
            "cpu": vitals.cpu, "memory": vitals.memory, "battery": vitals.battery, "plugged": vitals.plugged, "delay": state.delay, "hello": hello,
        })
        .to_string()
    }

    /// Somebody wants to open a game in PC Bang. Asks the server first, because they may have only just signed in.
    pub fn open(&self, id: &str, there: Option<There>) -> Result<(), &'static str> {
        self.pulse(there);
        let mut state = self.state.lock().unwrap();
        let rule = state.rule();
        if rule.is_some_and(|r| r.through && r.session.is_none()) {
            return Err("no_code");
        }
        state.gate.open(id, rule.and_then(|r| r.session));
        state.keyboard.open(id);
        Ok(())
    }

    /// This PC has moved to another server, which knows nothing yet.
    pub fn moved(&self) {
        *self.speaking.lock().unwrap() = None; // the goodbye was for the one before
        let mut state = self.state.lock().unwrap();
        state.answer = None;
        state.hello = true;
    }

    /// Not a crash: PC Bang closes, or the PC goes to sleep or off. Waits a moment, because after that it is too late.
    pub fn bye(&self, there: Option<There>, why: &str) {
        let mut quiet_until = self.speaking.lock().unwrap();
        *quiet_until = Some(Instant::now() + HUSH);
        if let Some((address, key)) = there {
            let _ = ask(address, Duration::from_millis(1500), key.as_deref(), "/api/seat/bye", Some(&json!({ "why": why }).to_string()));
        }
    }
}

/// As Windows calls it.
pub fn pc_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

/// The windows of the open games, from the uppermost down.
fn windows(open: &BTreeMap<String, Vec<u32>>) -> Vec<Window> {
    let programs: Vec<_> = open.values().flatten().copied().collect();
    let game = |program| open.iter().find(|(_, all)| all.contains(&program)).map(|(id, _)| id.clone());
    programs::windows(&programs).into_iter().filter_map(|(program, window)| Some((game(program)?, window))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::tests::serve;

    fn watch() -> Watch {
        Watch::new(Arc::new(Games::load(&[])))
    }

    #[test]
    fn a_pulse_tells_and_learns() {
        let watch = watch();
        let event = Event { kind: "stopped", id: "overwatch".into(), name: "Overwatch".into(), why: Why::NoCode };
        watch.state.lock().unwrap().events.push(event.clone());
        assert_eq!(watch.pulse(Some(("127.0.0.1:1".parse().unwrap(), None))), Heard::Nothing);
        let (address, asked) = serve("HTTP/1.1 200 OK\r\n\r\n{\"seat\":8,\"through\":true,\"session\":3,\"hello\":false}");
        assert_eq!(watch.pulse(Some((address, Some("k".into())))), Heard::Answer);
        let told = asked.recv().unwrap();
        let told: serde_json::Value = serde_json::from_str(told.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(told["events"], json!([{ "kind": "stopped", "id": "overwatch", "name": "Overwatch", "why": "no_code" }]), "nothing is lost while the server is away");
        assert!(told["hello"]["version"] == env!("CARGO_PKG_VERSION") && told["games"] == json!([]) && told["idle"].is_u64());
        assert_eq!(watch.state.lock().unwrap().rule(), Some(Rule { through: true, session: Some(3) }));
        assert!(watch.state.lock().unwrap().delay.is_some());

        let (address, asked) = serve("HTTP/1.1 200 OK\r\n\r\n{\"seat\":8,\"through\":true,\"session\":null,\"hello\":true}");
        assert_eq!(watch.open("overwatch", Some((address, None))), Err("no_code"));
        assert!(asked.recv().unwrap().contains("\"hello\":null"));
        assert!(watch.state.lock().unwrap().hello, "the server asked for it");
        let (address, _asked) = serve("HTTP/1.1 401 Unauthorized\r\n\r\n{\"error\":\"not_paired\"}");
        assert_eq!(watch.pulse(Some((address, None))), Heard::Refused);
        assert_eq!(watch.pulse(None), Heard::Nothing);
    }

    #[test]
    fn after_a_goodbye_it_is_quiet() {
        let watch = watch();
        let (address, asked) = serve("HTTP/1.1 200 OK\r\n\r\n{}");
        watch.bye(Some((address, None)), "asleep");
        assert!(asked.recv().unwrap().ends_with("{\"why\":\"asleep\"}"));
        let (address, asked) = serve("HTTP/1.1 200 OK\r\n\r\n{\"seat\":7,\"through\":true,\"session\":null,\"hello\":false}");
        assert_eq!(watch.pulse(Some((address, None))), Heard::Nothing);
        assert!(asked.try_recv().is_err(), "or the PC would seem to be back");
        watch.moved();
        assert_eq!(watch.pulse(Some((address, None))), Heard::Answer, "another server has heard nothing yet");
    }

    #[test]
    fn games_open_when_the_server_is_away() {
        let watch = watch();
        assert_eq!(watch.open("overwatch", None), Ok(()));
        let (address, _asked) = serve("HTTP/1.1 200 OK\r\n\r\n{\"seat\":7,\"through\":false,\"session\":null,\"hello\":false}");
        assert_eq!(watch.open("overwatch", Some((address, None))), Ok(()), "and when there is no rule");
    }
}
