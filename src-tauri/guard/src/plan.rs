//! What the counter has decided for this PC, for the next two weeks, and what that means right now. Nothing here
//! knows Windows, the network or time zones: the counter has already worked out when each day begins and ends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Plan {
    pub seat: u32,
    /// Of whoever plays here.
    pub name: String,
    pub family: String,
    pub language: String,
    /// Lets this PC go when the counter cannot.
    pub release: String,
    /// Without them, every game is free.
    pub limits: bool,
    pub stopped_until: i64,
    /// Time that an adult gave counts until then, whatever the hours are.
    pub late_until: i64,
    pub days: Vec<Day>,
    pub rules: BTreeMap<String, Treat>,
    pub own: Vec<Own>,
}

/// All times are in seconds since 1970.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Day {
    pub day: String,
    pub start: i64,
    pub end: i64,
    /// Games may be open between these two.
    pub from: i64,
    pub to: i64,
    /// For this long altogether.
    pub allow: i64,
    /// As far as the counter knows. This PC may know better.
    pub used: i64,
}

/// How an adult treats a single game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Treat {
    /// It uses up time.
    #[default]
    Time,
    /// Always allowed, however it was opened.
    Free,
    Never,
}

/// A program that an adult calls a game.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Own {
    pub file: String,
    pub name: String,
}

/// Why a game may not be open.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// There would be time, but it was not opened in PC Bang.
    Elsewhere,
    /// The time for this day is used up.
    Time,
    /// Not at this hour.
    Hours,
    /// An adult has stopped all games for now.
    Stopped,
    /// Not this game.
    Never,
    /// The counter has not said anything for two weeks.
    NoPlan,
}

/// Whether games may be open right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Play {
    Free,
    /// For this many more seconds without a break. `hours`: then it gets too late, before the time is used up.
    Yes { left: i64, hours: bool },
    No(Why),
}

/// How long games were open on each day.
pub type Used = BTreeMap<String, i64>;

impl Plan {
    pub fn today(&self, now: i64) -> Option<&Day> {
        self.days.iter().find(|d| d.start <= now && now < d.end)
    }

    /// Seconds of this day's time that are left.
    pub fn left(&self, now: i64, used: &Used) -> i64 {
        self.today(now).map_or(0, |d| (d.allow - used_on(d, used)).max(0))
    }

    pub fn play(&self, now: i64, used: &Used) -> Play {
        if !self.limits {
            return Play::Free;
        }
        let Some(day) = self.today(now) else { return Play::No(Why::NoPlan) };
        if self.stopped_until > now {
            return Play::No(Why::Stopped);
        }
        let left = self.left(now, used);
        if left == 0 {
            return Play::No(Why::Time);
        }
        let end = self.ends(now, day);
        if end <= now {
            return Play::No(Why::Hours);
        }
        Play::Yes { left: left.min(end - now), hours: end - now < left }
    }

    /// When it gets too late to play, if somebody plays from now on.
    pub fn ends(&self, now: i64, day: &Day) -> i64 {
        let late = self.late_until.max(now);
        // The hours count if they have begun, or do so while the time from an adult still lasts.
        if day.from <= late && now < day.to { late.max(day.to) } else { late }
    }

    pub fn treat(&self, game: &str) -> Treat {
        self.rules.get(game).copied().unwrap_or_default()
    }
}

/// Whoever has counted more is right.
pub fn used_on(day: &Day, used: &Used) -> i64 {
    used.get(&day.day).copied().unwrap_or(0).max(day.used)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const DAWN: i64 = 1_800_000_000;
    pub const HOUR: i64 = 3600;

    /// Two days with an hour each, from ten hours after dawn on until sixteen.
    pub fn plan() -> Plan {
        let day = |n: i64| Day {
            day: format!("2027-01-{}", 15 + n),
            start: DAWN + n * 24 * HOUR,
            end: DAWN + (n + 1) * 24 * HOUR,
            from: DAWN + (n * 24 + 10) * HOUR,
            to: DAWN + (n * 24 + 16) * HOUR,
            allow: HOUR,
            used: 0,
        };
        Plan { seat: 7, limits: true, days: vec![day(0), day(1)], release: "123456".into(), ..Plan::default() }
    }

    fn yes(left: i64) -> Play {
        Play::Yes { left, hours: false }
    }

    #[test]
    fn an_hour_within_the_hours() {
        let (plan, mut used) = (plan(), Used::new());
        assert_eq!(plan.play(DAWN + 9 * HOUR, &used), Play::No(Why::Hours));
        assert_eq!(plan.play(DAWN + 10 * HOUR, &used), yes(HOUR));
        assert_eq!(plan.play(DAWN + 15 * HOUR + 1800, &used), Play::Yes { left: 1800, hours: true });
        assert_eq!(plan.play(DAWN + 16 * HOUR, &used), Play::No(Why::Hours));
        used.insert("2027-01-15".into(), 1000);
        assert_eq!(plan.play(DAWN + 11 * HOUR, &used), yes(2600));
        used.insert("2027-01-15".into(), HOUR + 5);
        assert_eq!(plan.play(DAWN + 11 * HOUR, &used), Play::No(Why::Time));
        assert_eq!(plan.play(DAWN + 35 * HOUR, &used), yes(HOUR), "the next day has time of its own");
    }

    #[test]
    fn the_counter_may_know_of_more_time_that_was_used() {
        let mut plan = plan();
        plan.days[0].used = 3000;
        assert_eq!(plan.play(DAWN + 11 * HOUR, &Used::new()), yes(600));
        assert_eq!(plan.play(DAWN + 11 * HOUR, &Used::from([("2027-01-15".into(), 3300)])), yes(300));
    }

    #[test]
    fn time_from_an_adult_counts_at_any_hour() {
        let mut plan = plan();
        let used = Used::new();
        plan.late_until = DAWN + 9 * HOUR + 1200;
        assert_eq!(plan.play(DAWN + 9 * HOUR, &used), Play::Yes { left: 1200, hours: true });
        plan.late_until = DAWN + 10 * HOUR + 300;
        assert_eq!(plan.play(DAWN + 9 * HOUR + 3000, &used), yes(HOUR), "it leads right into the hours");
        plan.late_until = DAWN + 16 * HOUR + 600;
        assert_eq!(plan.play(DAWN + 15 * HOUR + 1800, &used), Play::Yes { left: 2400, hours: true }, "and beyond them");
        assert_eq!(plan.play(DAWN + 16 * HOUR + 600, &used), Play::No(Why::Hours));
        plan.stopped_until = DAWN + 24 * HOUR;
        assert_eq!(plan.play(DAWN + 11 * HOUR, &used), Play::No(Why::Stopped));
    }

    #[test]
    fn without_limits_and_without_a_plan() {
        let mut plan = plan();
        assert_eq!(plan.play(DAWN + 48 * HOUR, &Used::new()), Play::No(Why::NoPlan));
        plan.limits = false;
        assert_eq!(plan.play(DAWN + 48 * HOUR, &Used::new()), Play::Free);
    }

    #[test]
    fn as_the_counter_says_it() {
        let plan: Plan = serde_json::from_str(r#"{"type":"plan","now":1.5,"seat":7,"name":"Min","limits":true,"stopped_until":0,"late_until":0,
            "days":[{"day":"2027-01-15","start":1,"end":9,"from":2,"to":8,"allow":3,"used":0}],"rules":{"cs2":"never"},"own":[{"file":"odd.exe","name":"Odd"}],"new":[]}"#).unwrap();
        assert_eq!((plan.seat, plan.treat("cs2"), plan.treat("dota2")), (7, Treat::Never, Treat::Time));
    }
}
