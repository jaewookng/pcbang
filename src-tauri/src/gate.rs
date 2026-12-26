//! Games only through PC Bang: decides which of the open games may stay. Other programs never come this far.
//! Nothing here knows Windows, so all of it can be tried out on paper.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use serde::Serialize;

/// What the server says: whether the rule is on, and the session that somebody plays in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub through: bool,
    pub session: Option<i64>,
}

/// To finish once a session is over.
const GOODBYE: Duration = Duration::from_secs(60);
/// To sign in with a game that was open before PC Bang was.
const WELCOME: Duration = Duration::from_secs(180);
/// A game that has only just started has nothing to save.
const AT_ONCE: Duration = Duration::from_secs(5);
/// Others may ask whether to save.
const SAVING: Duration = Duration::from_secs(20);
/// A program that was ended is gone within this time, unless something protects it.
const ENDING: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Nobody has signed in.
    NoCode,
    /// Somebody has, but opened the game elsewhere.
    Elsewhere,
    /// The session is over.
    Time,
}

#[derive(Debug, PartialEq)]
pub enum Act {
    /// Ask the game to close, as the X of its window does.
    Close(String, Why),
    /// It has not. End it.
    End(String),
    /// Even that did not work, as with some games that are protected against cheats.
    Stuck(String, Why),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Standing {
    Fine,
    /// How much longer it may stay.
    Leaving(Duration),
    /// How much longer it has to close by itself.
    Closing(Duration, Why),
    Ending(Duration, Why),
    Stuck,
}

#[derive(Debug)]
struct Open {
    /// For how long, without the time that the PC was asleep.
    open: Duration,
    /// Somebody has played it in a session.
    played: bool,
    standing: Standing,
}

#[derive(Default)]
pub struct Gate {
    open: BTreeMap<String, Open>,
    /// Opened in PC Bang, and in which session.
    opened: HashMap<String, Option<i64>>,
    /// Whatever is open at the first look was there before the rule.
    started: bool,
}

impl Gate {
    /// Somebody opens this game in PC Bang.
    pub fn open(&mut self, game: &str, session: Option<i64>) {
        self.opened.insert(game.to_owned(), session);
        if let Some(game) = self.open.get_mut(game) {
            game.standing = Standing::Fine; // it was about to close, because it had been opened elsewhere
        }
    }

    /// `running` has the games that are open, and for how long. `rule` is empty while the server does not answer:
    /// then nothing is closed, because nobody could sign in either. `step` is the time since the last look.
    pub fn look(&mut self, step: Duration, running: &BTreeMap<String, Duration>, rule: Option<Rule>) -> Vec<Act> {
        let step = step.min(Duration::from_secs(5)); // the PC was asleep
        let session = rule.and_then(|r| r.session);
        let strict = rule.is_some_and(|r| r.through);
        let mut acts = Vec::new();
        self.open.retain(|id, _| running.contains_key(id));
        for (id, age) in running {
            let Some(game) = self.open.get_mut(id) else {
                let standing = match session {
                    _ if !strict || !self.started => Standing::Fine,
                    Some(_) if self.opened.get(id) == Some(&session) => Standing::Fine,
                    Some(_) => close(&mut acts, id, AT_ONCE, Why::Elsewhere),
                    None => close(&mut acts, id, AT_ONCE, Why::NoCode),
                };
                self.open.insert(id.clone(), Open { open: *age, played: session.is_some(), standing });
                continue;
            };
            game.open += step;
            game.standing = match game.standing {
                Standing::Stuck => Standing::Stuck,
                _ if !strict => Standing::Fine,
                Standing::Fine if session.is_none() => Standing::Leaving(if game.played { GOODBYE } else { WELCOME }),
                Standing::Fine | Standing::Leaving(_) if session.is_some() => Standing::Fine,
                Standing::Closing(_, Why::Time) if session.is_some() => Standing::Fine, // more time, just in time
                Standing::Leaving(left) if left > step => Standing::Leaving(left - step),
                Standing::Leaving(_) => close(&mut acts, id, SAVING, Why::Time),
                Standing::Closing(left, why) if left > step => Standing::Closing(left - step, why),
                Standing::Closing(_, why) => {
                    acts.push(Act::End(id.clone()));
                    Standing::Ending(ENDING, why)
                }
                Standing::Ending(left, why) if left > step => Standing::Ending(left - step, why),
                Standing::Ending(_, why) => {
                    acts.push(Act::Stuck(id.clone(), why));
                    Standing::Stuck
                }
                Standing::Fine => Standing::Fine,
            };
            game.played |= session.is_some();
        }
        self.started |= rule.is_some();
        acts
    }

    /// The open games and for how many seconds each has been.
    pub fn games(&self) -> impl Iterator<Item = (&str, u64)> {
        self.open.iter().map(|(id, game)| (id.as_str(), game.open.as_secs()))
    }

    /// Seconds until the first game closes because the session is over.
    pub fn leaving(&self) -> Option<u64> {
        self.open.values().filter_map(|game| if let Standing::Leaving(left) = game.standing { Some(left.as_secs()) } else { None }).min()
    }
}

fn close(acts: &mut Vec<Act>, id: &str, patience: Duration, why: Why) -> Standing {
    acts.push(Act::Close(id.to_owned(), why));
    Standing::Closing(patience, why)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);
    const NOBODY: Option<Rule> = Some(Rule { through: true, session: None });

    fn playing(session: i64) -> Option<Rule> {
        Some(Rule { through: true, session: Some(session) })
    }

    /// A gate that has already seen the PC with these games open.
    struct Pc {
        gate: Gate,
        running: BTreeMap<String, Duration>,
    }

    impl Pc {
        fn with(running: &[&str], rule: Option<Rule>) -> Self {
            let running = running.iter().map(|id| ((*id).to_owned(), Duration::from_secs(600))).collect();
            let mut pc = Self { gate: Gate::default(), running };
            assert_eq!(pc.wait(1, rule), []);
            pc
        }

        fn start(&mut self, id: &str) {
            self.running.insert(id.to_owned(), SECOND);
        }

        fn wait(&mut self, seconds: u64, rule: Option<Rule>) -> Vec<Act> {
            (0..seconds).flat_map(|_| self.gate.look(SECOND, &self.running, rule)).collect()
        }
    }

    fn close(id: &str, why: Why) -> Act {
        Act::Close(id.into(), why)
    }

    #[test]
    fn without_a_code_a_game_closes_at_once() {
        let mut pc = Pc::with(&[], NOBODY);
        pc.start("ow");
        assert_eq!(pc.wait(1, NOBODY), [close("ow", Why::NoCode)]);
        assert_eq!(pc.wait(4, NOBODY), []);
        assert_eq!(pc.wait(1, NOBODY), [Act::End("ow".into())]);
        pc.running.clear();
        assert_eq!(pc.wait(1, NOBODY), []);
        pc.start("ow");
        assert_eq!(pc.wait(1, NOBODY), [close("ow", Why::NoCode)], "and again");
    }

    #[test]
    fn with_a_code_it_has_to_be_opened_here() {
        let mut pc = Pc::with(&[], playing(1));
        pc.gate.open("ow", Some(1));
        assert_eq!(pc.wait(600, playing(1)), [], "a launcher may first load an update");
        pc.start("ow");
        assert_eq!(pc.wait(60, playing(1)), []);
        pc.start("cs2");
        assert_eq!(pc.wait(1, playing(1)), [close("cs2", Why::Elsewhere)]);
        pc.gate.open("cs2", Some(1));
        assert_eq!(pc.wait(60, playing(1)), [], "the button in the message opens it after all");
    }

    #[test]
    fn the_next_session_opens_its_games_itself() {
        let mut pc = Pc::with(&[], playing(1));
        pc.gate.open("ow", Some(1));
        pc.wait(1, NOBODY);
        pc.start("ow");
        assert_eq!(pc.wait(1, playing(2)), [close("ow", Why::Elsewhere)]);
    }

    #[test]
    fn when_the_time_is_up_there_is_a_minute_to_finish() {
        let mut pc = Pc::with(&["ow"], playing(1));
        assert_eq!(pc.wait(60, NOBODY), []);
        assert_eq!(pc.gate.leaving(), Some(1));
        assert_eq!(pc.wait(1, NOBODY), [close("ow", Why::Time)]);
        assert_eq!(pc.gate.leaving(), None);
        assert_eq!(pc.wait(20, NOBODY), [Act::End("ow".into())], "a game that asks whether to save has a moment for that");
    }

    #[test]
    fn whoever_buys_more_time_plays_on() {
        let mut pc = Pc::with(&["ow"], playing(1));
        pc.wait(50, NOBODY);
        assert_eq!(pc.wait(5, playing(2)), []);
        assert_eq!(pc.gate.leaving(), None);
        pc.wait(61, NOBODY);
        assert_eq!(pc.wait(60, playing(3)), [], "even at the last moment");
    }

    #[test]
    fn a_game_that_was_open_first_has_longer() {
        let mut pc = Pc::with(&["ow"], NOBODY);
        assert_eq!(pc.wait(180, NOBODY), []);
        assert_eq!(pc.wait(1, NOBODY), [close("ow", Why::Time)]);

        let mut pc = Pc::with(&["ow"], None);
        assert_eq!(pc.wait(1000, playing(1)), [], "PC Bang was updated in the middle of a match");
    }

    #[test]
    fn nothing_closes_without_the_server_or_the_rule() {
        for rule in [None, Some(Rule { through: false, session: None })] {
            let mut pc = Pc::with(&["ow"], playing(1));
            pc.wait(30, NOBODY);
            pc.start("cs2");
            assert_eq!(pc.wait(600, rule), []);
            assert_eq!(pc.gate.leaving(), None);
            assert_eq!(pc.wait(60, NOBODY), [], "and once it is back there is time to finish");
            assert_eq!(pc.wait(1, NOBODY), [close("ow", Why::Time)], "the other one was never played in a session");
        }
    }

    #[test]
    fn a_protected_game_is_left_alone() {
        let mut pc = Pc::with(&[], NOBODY);
        pc.start("valorant");
        let acts = pc.wait(600, NOBODY);
        assert_eq!(acts, [close("valorant", Why::NoCode), Act::End("valorant".into()), Act::Stuck("valorant".into(), Why::NoCode)]);
    }

    #[test]
    fn sleep_does_not_count() {
        let mut pc = Pc::with(&["ow"], playing(1));
        pc.wait(1, NOBODY);
        assert_eq!(pc.gate.look(Duration::from_secs(8 * 3600), &pc.running, NOBODY), []);
        assert_eq!(pc.gate.leaving(), Some(55));
        assert_eq!(pc.gate.games().collect::<Vec<_>>(), [("ow", 606)]);
    }
}
