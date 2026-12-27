//! Who has the keyboard: the game, or the strip on top of it. The strip takes it when somebody clicks there, and
//! Windows leaves it there if the game comes up only after that. Nothing here knows Windows either.

/// A window of a game: which game, and the number that Windows has given the window.
pub type Window = (String, isize);

#[derive(Default)]
pub struct Keyboard {
    /// The windows that have had it, the latest last.
    had: Vec<Window>,
    /// The game that was opened here last, until it has had it.
    opened: String,
}

impl Keyboard {
    /// Says which window should get the keyboard now. If the strip has it, every new window gets it once: many games
    /// first show one of their launcher, and the one to play in comes later. `windows` are those of the open games,
    /// from the uppermost down, and `front` is the one that has the keyboard, which may be the strip.
    pub fn look(&mut self, windows: &[Window], front: isize, strip: bool) -> Option<isize> {
        self.had.retain(|had| windows.contains(had));
        let next = if strip {
            windows.iter().find(|window| !self.had.contains(window))?
        } else {
            windows.iter().find(|window| window.1 == front)?
        };
        self.had.retain(|had| had != next);
        self.had.push(next.clone());
        if self.opened == next.0 {
            self.opened.clear();
        }
        strip.then_some(next.1)
    }

    /// Somebody opens this game, perhaps although it is open already.
    pub fn open(&mut self, game: &str) {
        self.had.retain(|(had, _)| had != game);
        game.clone_into(&mut self.opened);
    }

    /// Where somebody goes who wants to go back to the game.
    pub fn back(&self, windows: &[Window]) -> Option<isize> {
        let new = windows.iter().find(|window| window.0 == self.opened);
        let last = self.had.iter().rev().find(|had| windows.contains(had));
        new.or(last).or(windows.first()).map(|window| window.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRIP: isize = 1;
    const BROWSER: isize = 2;

    fn windows(all: &[(&str, isize)]) -> Vec<Window> {
        all.iter().map(|(game, window)| ((*game).to_owned(), *window)).collect()
    }

    #[test]
    fn a_game_that_comes_up_behind_the_strip_gets_it_once() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.look(&[], STRIP, true), None, "it is still loading");
        let game = windows(&[("overwatch", 10)]);
        assert_eq!(keyboard.look(&game, STRIP, true), Some(10));
        assert_eq!(keyboard.look(&game, 10, false), None);
        assert_eq!(keyboard.look(&game, STRIP, true), None, "somebody has clicked on the strip");
    }

    #[test]
    fn a_game_that_has_it_already_does_not_get_it_again() {
        let mut keyboard = Keyboard::default();
        let game = windows(&[("overwatch", 10)]);
        assert_eq!(keyboard.look(&game, 10, false), None);
        assert_eq!(keyboard.look(&game, STRIP, true), None);
    }

    #[test]
    fn whoever_uses_another_window_keeps_it() {
        let mut keyboard = Keyboard::default();
        let game = windows(&[("overwatch", 10)]);
        assert_eq!(keyboard.look(&game, BROWSER, false), None);
        assert_eq!(keyboard.look(&game, STRIP, true), Some(10), "but its turn is still to come");
    }

    #[test]
    fn first_the_launcher_and_then_the_game() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.look(&windows(&[("fortnite", 10)]), 10, false), None);
        assert_eq!(keyboard.look(&windows(&[("fortnite", 11), ("fortnite", 10)]), STRIP, true), Some(11));
        assert_eq!(keyboard.look(&windows(&[("fortnite", 11)]), STRIP, true), None);
        assert_eq!(keyboard.look(&[], STRIP, true), None);
        assert_eq!(keyboard.look(&windows(&[("fortnite", 11)]), STRIP, true), Some(11), "it was gone for a moment");
    }

    #[test]
    fn opening_a_game_again_brings_it_up() {
        let mut keyboard = Keyboard::default();
        let games = windows(&[("fortnite", 11), ("overwatch", 10)]);
        keyboard.look(&games, 10, false);
        keyboard.look(&games, 11, false);
        assert_eq!(keyboard.look(&games, STRIP, true), None);
        keyboard.open("overwatch");
        assert_eq!(keyboard.look(&games, STRIP, true), Some(10));
    }

    #[test]
    fn the_way_back_leads_to_the_last_one() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.back(&[]), None);
        let games = windows(&[("fortnite", 11), ("overwatch", 10)]);
        assert_eq!(keyboard.back(&games), Some(11), "the uppermost, if nobody knows");
        keyboard.look(&games, 11, false);
        keyboard.look(&games, 10, false); // a game that fills the screen goes below all others when it loses the keyboard
        keyboard.look(&games, STRIP, true);
        assert_eq!(keyboard.back(&games), Some(10));
        assert_eq!(keyboard.back(&windows(&[("fortnite", 11)])), Some(11), "the other one was closed");
        keyboard.open("cs2");
        assert_eq!(keyboard.back(&games), Some(10), "it is still loading");
        let games = windows(&[("fortnite", 11), ("overwatch", 10), ("cs2", 12)]);
        assert_eq!(keyboard.back(&games), Some(12), "somebody was quicker than whoever looks at the windows");
        keyboard.look(&games, 12, false);
        keyboard.look(&games, 11, false);
        assert_eq!(keyboard.back(&games), Some(11));
    }
}
