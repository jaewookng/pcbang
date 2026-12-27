//! Decides which of the open games may stay. Other programs never come this far. Nothing here knows Windows, so
//! all of it can be tried out on paper.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use crate::plan::{Play, Treat, Why};

/// To finish, when the time is up or an adult says so.
const GOODBYE: Duration = Duration::from_secs(60);
/// A game may ask whether to save.
const SAVING: Duration = Duration::from_secs(20);
/// A program that was ended is gone within this time, unless something protects it. Then it is tried again and again.
const ENDING: Duration = Duration::from_secs(4);
const AGAIN: Duration = Duration::from_secs(30);
/// Between the click in PC Bang and the game: a launcher may first load an update.
const OPENING: Duration = Duration::from_secs(2 * 3600);
/// Some games end and start again by themselves, and others crash.
const REOPENING: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, PartialEq)]
pub enum Act {
    /// Somebody tried to open a game that may not be open. End it.
    Block(String, Why),
    /// The time is up. Ask the game to close, as the X of its window does.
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
    Leaving(Duration, Why),
    /// How much longer it has to close by itself.
    Closing(Duration, Why),
    /// How long until it is tried once more, and whether the counter knows that it did not work.
    Ending(Duration, Why, bool),
}

/// A game that is open: how the rules treat it, and which programs it consists of right now.
#[derive(Clone, Debug)]
pub struct Open {
    pub treat: Treat,
    pub programs: Vec<u32>,
}

pub struct Gate {
    /// How much faster than usual this goes, for tests.
    pace: u32,
    /// As they were at the last look.
    open: BTreeMap<String, (Open, Standing)>,
    /// Opened in PC Bang, and for how much longer that counts while the game is not open.
    opened: HashMap<String, Duration>,
    /// Whatever is open at the first look was there before the rules.
    started: bool,
}

impl Default for Gate {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Gate {
    pub fn new(pace: u32) -> Self {
        Self { pace: pace.max(1), open: BTreeMap::new(), opened: HashMap::new(), started: false }
    }

    /// Somebody opens this game in PC Bang.
    pub fn open(&mut self, game: &str) {
        self.opened.insert(game.to_owned(), OPENING);
    }

    /// `running` has the games that are open. `step` is the time since the last look.
    pub fn look(&mut self, step: Duration, running: &BTreeMap<String, Open>, play: Play) -> Vec<Act> {
        let step = step.min(Duration::from_secs(5)); // the PC was asleep
        let mut acts = Vec::new();
        self.opened.retain(|id, left| {
            if running.contains_key(id) {
                *left = REOPENING.max(*left);
                return true;
            }
            *left = left.saturating_sub(step);
            !left.is_zero()
        });
        for (id, (_, standing)) in self.open.iter().filter(|(id, _)| !running.contains_key(*id)) {
            // Not for one that was ended because it was opened elsewhere: somebody opens that one here just now.
            if let (Some(left), false) = (self.opened.get_mut(id), matches!(standing, Standing::Ending(..))) {
                *left = REOPENING;
            }
        }
        self.open.retain(|id, _| running.contains_key(id));
        for (id, open) in running {
            let treat = open.treat;
            let wrong = match (treat, play) {
                (Treat::Free, _) | (Treat::Time, Play::Free | Play::Yes { .. }) => None,
                (Treat::Never, Play::Free) => None, // nothing counts without limits
                (Treat::Never, _) => Some(Why::Never),
                (Treat::Time, Play::No(why)) => Some(why),
            };
            let elsewhere = treat == Treat::Time && matches!(play, Play::Yes { .. }) && !self.opened.contains_key(id);
            let Some((before, standing)) = self.open.get_mut(id) else {
                let standing = match wrong.or(elsewhere.then_some(Why::Elsewhere)) {
                    Some(why) if self.started => {
                        acts.push(Act::Block(id.clone(), why));
                        Standing::Ending(ENDING, why, false)
                    }
                    _ => Standing::Fine,
                };
                self.open.insert(id.clone(), (open.clone(), standing));
                continue;
            };
            // Whoever is quick starts it again before the first one is even gone.
            let again = open.programs.iter().any(|p| !before.programs.contains(p));
            let still = open.programs.iter().any(|p| before.programs.contains(p));
            before.clone_from(open);
            *standing = match (*standing, wrong) {
                (Standing::Fine, Some(why)) => Standing::Leaving(GOODBYE / self.pace, why),
                (Standing::Fine | Standing::Leaving(..) | Standing::Closing(..), None) => Standing::Fine, // more time, just in time
                (Standing::Leaving(left, _), Some(why)) if left > step => Standing::Leaving(left - step, why),
                (Standing::Leaving(..), Some(why)) => {
                    acts.push(Act::Close(id.clone(), why));
                    Standing::Closing(SAVING / self.pace, why)
                }
                (Standing::Closing(left, why), _) if left > step => Standing::Closing(left - step, why),
                (Standing::Closing(_, why), _) => {
                    acts.push(Act::End(id.clone()));
                    Standing::Ending(ENDING, why, false)
                }
                // Its time has come in the meantime, or somebody has opened it in PC Bang after all.
                (Standing::Ending(..), None) if !elsewhere => Standing::Fine,
                (Standing::Ending(left, why, told), _) if left > step => {
                    if again {
                        acts.push(Act::End(id.clone()));
                    }
                    Standing::Ending(left - step, why, told)
                }
                (Standing::Ending(_, why, told), _) => {
                    acts.push(Act::End(id.clone()));
                    if !still {
                        Standing::Ending(ENDING, why, told)
                    } else {
                        if !told {
                            acts.push(Act::Stuck(id.clone(), why));
                        }
                        Standing::Ending(AGAIN, why, true)
                    }
                }
            };
        }
        self.started = true;
        acts
    }

    /// Whether this game is open and uses up time.
    pub fn counts(&self, game: &str) -> bool {
        self.open.get(game).is_some_and(|(open, standing)| open.treat == Treat::Time && *standing == Standing::Fine)
    }

    /// Whether this game is open and may be, at least for another moment.
    pub fn may_stay(&self, game: &str) -> bool {
        self.open.get(game).is_some_and(|(_, standing)| matches!(standing, Standing::Fine | Standing::Leaving(..)))
    }

    /// Seconds until the first game closes because the time is up.
    pub fn leaving(&self) -> Option<u64> {
        self.open.values().filter_map(|(_, standing)| if let Standing::Leaving(left, _) = standing { Some(left.as_secs()) } else { None }).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YES: Play = Play::Yes { left: 600, hours: false };
    const NO: Play = Play::No(Why::Time);

    /// A PC that the gate has already looked at.
    struct Pc {
        gate: Gate,
        running: BTreeMap<String, Open>,
        programs: u32,
    }

    impl Pc {
        fn with(running: &[&str], play: Play) -> Self {
            let mut pc = Self { gate: Gate::default(), running: BTreeMap::new(), programs: 0 };
            running.iter().for_each(|id| pc.start(id));
            assert_eq!(pc.wait(1, play), [], "whatever was open before the rules has time to finish");
            pc
        }

        fn start(&mut self, id: &str) {
            self.start_as(id, Treat::Time);
        }

        fn start_as(&mut self, id: &str, treat: Treat) {
            self.programs += 1;
            self.running.insert(id.into(), Open { treat, programs: vec![self.programs] });
        }

        fn wait(&mut self, seconds: u64, play: Play) -> Vec<Act> {
            (0..seconds).flat_map(|_| self.gate.look(Duration::from_secs(1), &self.running, play)).collect()
        }
    }

    fn block(id: &str, why: Why) -> Act {
        Act::Block(id.into(), why)
    }

    #[test]
    fn without_time_no_game_opens() {
        let mut pc = Pc::with(&[], NO);
        for why in [Why::Time, Why::Hours, Why::Stopped, Why::NoPlan] {
            pc.start("cs2");
            assert_eq!(pc.wait(1, Play::No(why)), [block("cs2", why)]);
            assert_eq!(pc.wait(3, Play::No(why)), []);
            pc.running.clear();
            assert_eq!(pc.wait(1, Play::No(why)), []);
        }
        pc.gate.open("cs2");
        pc.start("cs2");
        assert_eq!(pc.wait(1, NO), [block("cs2", Why::Time)], "not even through PC Bang");
    }

    #[test]
    fn with_time_it_has_to_be_opened_in_pc_bang() {
        let mut pc = Pc::with(&[], YES);
        pc.start("cs2");
        assert_eq!(pc.wait(1, YES), [block("cs2", Why::Elsewhere)]);
        pc.running.clear();
        pc.gate.open("cs2");
        assert_eq!(pc.wait(3600, YES), [], "a launcher may first load an update");
        pc.start("cs2");
        assert_eq!(pc.wait(3 * 3600, YES), []);
        assert!(pc.gate.counts("cs2"));
        pc.running.clear();
        assert_eq!(pc.wait(500, YES), []);
        pc.start("cs2");
        assert_eq!(pc.wait(1, YES), [], "it crashed, or started itself again");
        pc.running.clear();
        pc.wait(601, YES);
        pc.start("cs2");
        assert_eq!(pc.wait(1, YES), [block("cs2", Why::Elsewhere)], "but that does not count for ever");
    }

    #[test]
    fn a_click_that_led_nowhere_runs_out() {
        let mut pc = Pc::with(&[], YES);
        pc.gate.open("cs2");
        pc.wait(2 * 3600, YES);
        pc.start("cs2");
        assert_eq!(pc.wait(1, YES), [block("cs2", Why::Elsewhere)]);
    }

    #[test]
    fn when_the_time_is_up_there_is_a_minute_to_finish() {
        let mut pc = Pc::with(&["cs2"], YES);
        assert_eq!(pc.wait(60, NO), []);
        assert_eq!(pc.gate.leaving(), Some(1));
        assert!(!pc.gate.counts("cs2"));
        assert_eq!(pc.wait(1, NO), [Act::Close("cs2".into(), Why::Time)]);
        assert_eq!(pc.gate.leaving(), None);
        assert_eq!(pc.wait(20, NO), [Act::End("cs2".into())], "a game that asks whether to save has a moment for that");
    }

    #[test]
    fn whoever_gets_more_time_plays_on() {
        let mut pc = Pc::with(&["cs2"], YES);
        pc.wait(50, NO);
        assert_eq!(pc.wait(100, YES), []);
        pc.wait(61, NO);
        assert_eq!(pc.wait(60, YES), [], "even at the last moment");
        assert!(pc.gate.counts("cs2"));
    }

    #[test]
    fn games_that_an_adult_treats_in_their_own_way() {
        let mut pc = Pc::with(&[], YES);
        pc.start_as("minecraft", Treat::Free);
        pc.start_as("fortnite", Treat::Never);
        assert_eq!(pc.wait(1, YES), [block("fortnite", Why::Never)]);
        pc.running.remove("fortnite");
        assert_eq!(pc.wait(600, NO), []);
        assert!(!pc.gate.counts("minecraft") && pc.gate.may_stay("minecraft"));
        pc.running.get_mut("minecraft").unwrap().treat = Treat::Never;
        assert_eq!(pc.wait(60, YES), [], "changed while it is open: a minute to finish");
        assert_eq!(pc.wait(1, YES), [Act::Close("minecraft".into(), Why::Never)]);
    }

    #[test]
    fn without_limits_everything_opens() {
        let mut pc = Pc::with(&[], Play::Free);
        pc.start("cs2");
        pc.start_as("fortnite", Treat::Never);
        assert_eq!(pc.wait(600, Play::Free), []);
    }

    #[test]
    fn starting_it_again_and_again_does_not_help() {
        let mut pc = Pc::with(&[], NO);
        pc.start("cs2");
        assert_eq!(pc.wait(1, NO), [block("cs2", Why::Time)]);
        pc.start("cs2");
        assert_eq!(pc.wait(1, NO), [Act::End("cs2".into())], "a new one, before anybody saw that the first was gone");
        assert_eq!(pc.wait(1, NO), []);
        for _ in 0..40 {
            pc.start("cs2");
            assert_eq!(pc.wait(1, NO), [Act::End("cs2".into())], "and it is not said to be one that does not close");
        }
    }

    #[test]
    fn a_protected_game_is_tried_again_and_told_once() {
        let mut pc = Pc::with(&[], NO);
        pc.start("valorant");
        let acts = pc.wait(65, NO);
        let end = || Act::End("valorant".into());
        assert_eq!(acts, [block("valorant", Why::Time), end(), Act::Stuck("valorant".into(), Why::Time), end(), end()]);
        assert_eq!(pc.wait(600, YES).last(), Some(&end()), "it was not opened in PC Bang");
        pc.gate.open("valorant");
        assert_eq!(pc.wait(600, YES), []);
    }

    #[test]
    fn sleep_does_not_count() {
        let mut pc = Pc::with(&["cs2"], YES);
        pc.wait(1, NO);
        assert_eq!(pc.gate.look(Duration::from_secs(8 * 3600), &pc.running, NO), []);
        assert_eq!(pc.gate.leaving(), Some(55));
    }
}
