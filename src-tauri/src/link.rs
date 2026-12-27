//! Between the guard and the page. What the guard wants done on the desktop is done here, and everything else is for the
//! page to show.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use pcbang_guard::desk::visit;
use pcbang_guard::vitals::{Touch, SAMPLE};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::desktop;
use crate::keyboard::{Keyboard, Window};
use crate::start::start;
use crate::{show, Shell};

/// Some games try again and again. The window comes up for each of them once in a while.
const PAUSE: Duration = Duration::from_secs(20);
/// Between two words about mouse and keyboard, in samples.
const TOUCHES: u32 = 10;

pub struct Link {
    say: Sender<Value>,
    page: Mutex<Page>,
    /// The programs of the open games, and which of their windows had the keyboard.
    games: Mutex<(BTreeMap<String, Vec<u32>>, Keyboard)>,
    shown: Mutex<HashMap<String, Instant>>,
    /// A game is open that may be. Nothing here comes up in front of it by itself.
    playing: AtomicBool,
}

/// What the page has to know once it is there.
#[derive(Default)]
struct Page {
    here: bool,
    face: Option<Value>,
    waiting: Vec<Value>,
}

impl Page {
    /// Returns the words if the page can hear them right now.
    fn tell(&mut self, words: Value) -> Option<Value> {
        let kind = words["type"].as_str().unwrap_or_default();
        if matches!(kind, "face" | "nobody") {
            if self.face.as_ref() == Some(&words) {
                return None;
            }
            self.face = Some(words.clone());
        } else if !self.here {
            self.waiting.push(words.clone());
            self.waiting.truncate(20);
        }
        self.here.then_some(words)
    }

    fn open(&mut self) -> Vec<Value> {
        self.here = true;
        self.face.iter().cloned().chain(std::mem::take(&mut self.waiting)).collect()
    }
}

impl Link {
    pub fn new() -> (Self, Receiver<Value>) {
        let (say, words) = channel();
        (Self { say, page: Mutex::default(), games: Mutex::default(), shown: Mutex::default(), playing: AtomicBool::default() }, words)
    }

    pub fn say(&self, words: Value) {
        if words["type"] == "open" {
            self.games.lock().unwrap().1.open(words["game"].as_str().unwrap_or_default());
        }
        let _ = self.say.send(words);
    }

    /// The page is there. Returns how everything is, and what has happened before it was.
    pub fn page_is_here(&self) -> Vec<Value> {
        self.page.lock().unwrap().open()
    }

    /// From the strip back to the game, if one is open.
    pub fn back(&self) {
        let last = {
            let games = self.games.lock().unwrap();
            games.1.back(&windows(&games.0))
        };
        if let Some(window) = last {
            desktop::bring_up(window);
        }
    }

    /// To a game that has come up behind the strip.
    fn hand_over(&self) {
        let (front, strip) = desktop::front();
        let next = {
            let mut games = self.games.lock().unwrap();
            let all = windows(&games.0);
            games.1.look(&all, front, strip)
        };
        if let Some(window) = next {
            desktop::bring_up(window);
        }
    }

    fn is_news(&self, game: &str) -> bool {
        let mut shown = self.shown.lock().unwrap();
        let news = shown.get(game).is_none_or(|at| at.elapsed() > PAUSE);
        if news {
            shown.insert(game.to_owned(), Instant::now());
        }
        news
    }
}

/// Stays connected to the guard, for as long as the app runs.
pub fn run(app: &AppHandle, words: Receiver<Value>) {
    let guard = app.clone();
    thread::spawn(move || visit(&door(), desktop::session(), &words, |words| hear(&guard, words)));
    let app = app.clone();
    thread::spawn(move || {
        let mut touch = Touch::default();
        for round in 1_u32.. {
            thread::sleep(SAMPLE);
            touch.sample();
            let link = &app.state::<Shell>().link;
            if round % TOUCHES == 0 {
                let (idle, level) = touch.read();
                link.say(json!({ "type": "touch", "idle": idle, "level": level }));
            }
            if round % 5 == 0 {
                link.hand_over();
            }
        }
    });
}

/// The folder in which the guard says where it is. Whoever may write there is an administrator.
fn door() -> PathBuf {
    let own = std::env::var_os("PCBANG_DOOR").filter(|_| cfg!(debug_assertions));
    own.map_or_else(|| std::env::var_os("ProgramData").map_or_else(|| r"C:\ProgramData".into(), PathBuf::from).join("PC Bang"), PathBuf::from)
}

fn hear(app: &AppHandle, mut words: Value) {
    let shell = app.state::<Shell>();
    let Some(window) = app.get_webview_window("main") else { return };
    let game = words["game"].as_str().unwrap_or_default().to_owned();
    match words["type"].as_str().unwrap_or_default() {
        "close" => return desktop::ask_to_close(&numbers(&words["programs"])),
        "start" => words = started(&words),
        "blocked" if !shell.link.playing.load(Ordering::Relaxed) && shell.link.is_news(&game) => show(&window),
        "face" => {
            let open = words["programs"].as_object().into_iter().flatten().map(|(id, all)| (id.clone(), numbers(all)));
            shell.link.games.lock().unwrap().0 = open.collect();
            shell.link.playing.store(words["games"].as_array().is_some_and(|games| !games.is_empty()), Ordering::Relaxed);
        }
        _ => {}
    }
    let words = shell.link.page.lock().unwrap().tell(words);
    if let Some(words) = words {
        let _ = window.eval(format!("dispatchEvent(new CustomEvent('guard', {{ detail: {words} }}))"));
    }
}

/// The guard lets a game open. What came of it is for the page.
fn started(words: &Value) -> Value {
    let (what, args) = (words["start"].as_str().unwrap_or_default(), words["args"].as_str().unwrap_or_default());
    let how = if what.is_empty() {
        "usual"
    } else if start(what, args) {
        "opened"
    } else {
        "failed"
    };
    json!({ "type": "started", "game": words["game"], "name": words["name"], "how": how })
}

fn numbers(all: &Value) -> Vec<u32> {
    all.as_array().into_iter().flatten().filter_map(|n| n.as_u64()?.try_into().ok()).collect()
}

/// The windows of the open games, from the uppermost down.
fn windows(open: &BTreeMap<String, Vec<u32>>) -> Vec<Window> {
    let programs: Vec<_> = open.values().flatten().copied().collect();
    let game = |program| open.iter().find(|(_, all)| all.contains(&program)).map(|(id, _)| id.clone());
    desktop::windows(&programs).into_iter().filter_map(|(program, window)| Some((game(program)?, window))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_lost_before_the_page_is_there() {
        let mut page = Page::default();
        let (face, blocked) = (json!({ "type": "face", "now": 1 }), json!({ "type": "blocked", "game": "x" }));
        for words in [json!({ "type": "nobody" }), face.clone(), blocked.clone()] {
            assert_eq!(page.tell(words), None);
        }
        assert_eq!(page.open(), [face.clone(), blocked.clone()], "how it is first, and then what has happened");
        assert_eq!((page.tell(face.clone()), page.tell(blocked.clone())), (None, Some(blocked)), "only news");
        assert_eq!(page.open(), [face], "after it was loaded again");
    }

    #[test]
    fn what_came_of_starting_a_game() {
        let how = |start: &str| started(&json!({ "type": "start", "game": "x", "name": "X", "start": start, "args": "" }));
        assert_eq!(how(""), json!({ "type": "started", "game": "x", "name": "X", "how": "usual" }));
        assert_eq!(how("/nowhere/x.exe")["how"], "failed");
    }

    #[test]
    fn a_game_that_tries_again_and_again() {
        let (link, _words) = Link::new();
        assert!(link.is_news("x") && !link.is_news("x") && link.is_news("y"));
    }
}
