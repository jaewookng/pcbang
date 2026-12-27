//! Runs the guard: threads that look and listen, and one that asks the brain and does what it says.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{json, Value};

use crate::brain::{short, Brain, Deed, Look, Vitals};
use crate::crashes::{self, Crash};
use crate::desk::{random_word, Desk, Visit};
use crate::games::{self, Found, Games};
use crate::judge::{title, Judge};
use crate::kept::{Store, HOME};
use crate::line::{self, News, Order, Target};
use crate::plan::Own;
use crate::programs::{self, product, Programs};
use crate::sessions::sessions;
use crate::vitals::{self, Health};

/// Where the guard keeps things.
pub struct Place {
    /// Its own folder, which nobody else can look into.
    pub own: PathBuf,
    /// The one with the file that tells the window how to get here.
    pub door: PathBuf,
    /// Lists of games. The first that exists counts.
    pub games: Vec<PathBuf>,
    /// Has the code that a counter on this PC asks its first adult for.
    pub setup: PathBuf,
    /// Also let in a page in a browser, while developing.
    pub pages: bool,
    /// For tests: the time to finish a game is this many times shorter.
    pub pace: u32,
}

/// What Windows does for the guard.
pub trait Hands {
    /// Opens PC Bang's window for this person, or has it run next to the clock.
    fn wake(&self, session: u32, hidden: bool);
    /// Runs a counter on this PC, from now on.
    fn home(&self);
}

pub enum In {
    Look(Look),
    Found(Arc<Vec<Found>>),
    Vitals(Vitals),
    Crashes(Vec<Crash>),
    News(News),
    Visit(Visit),
    Programs(u64, Vec<Value>),
    /// The PC is about to sleep. Whoever says so waits for the answer.
    Asleep(Sender<()>),
    Awake,
    End(&'static str, Sender<()>),
}

/// The window has this long to start by itself with Windows, before the guard does it.
const EARLY: Duration = Duration::from_secs(10);
/// Between two tries to open a window.
const PAUSE: Duration = Duration::from_secs(20);
/// The scout reports every second. After this long without a word, something holds it up.
const LOST: Duration = Duration::from_secs(15);

pub fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}

/// As Windows calls it.
pub fn pc_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

/// Until somebody says `In::End`.
pub fn run(place: Place, hands: &impl Hands, tell: &Sender<In>, inbox: &Receiver<In>) -> io::Result<()> {
    let store = Store::new(&place.own);
    let games = Arc::new(Games::load(&place.games));
    let found = Arc::new(Mutex::new(games.look())); // before anything else, or games that are open already would seem to be new
    let own: Arc<Mutex<Vec<Own>>> = Arc::default();
    let mut brain = Brain::new(store.read().unwrap_or_default(), pc_name(), now(), now() - vitals::up() as i64);
    brain.hurry(place.pace);
    brain.found(found.lock().unwrap().clone());
    own.lock().unwrap().clone_from(&brain.kept.plan.own);

    let desk = {
        let tell = tell.clone();
        Desk::open(&place.door, place.pages, move |visit| _ = tell.send(In::Visit(visit)))?
    };
    let (say, orders) = channel();
    {
        let tell = tell.clone();
        thread::spawn(move || line::run(&orders, |news| _ = tell.send(In::News(news))));
    }
    let (find, finds) = channel();
    {
        let (games, found, tell) = (games.clone(), found.clone(), tell.clone());
        thread::spawn(move || finder(&games, &found, &finds, &tell));
    }
    let scouts = || {
        let (games, found, own, tell) = (games.clone(), found.clone(), own.clone(), tell.clone());
        thread::spawn(move || scout(games, &found, &own, &tell));
    };
    scouts();

    let mut keeper = Keeper { place, hands, store, desk, say, find, tell: tell.clone(), woken: HashMap::new(), met: HashMap::new(), open: HashSet::new() };
    let mut last = Instant::now();
    let deeds = brain.start();
    keeper.act(&brain, deeds);
    loop {
        let deeds = match inbox.recv_timeout(LOST) {
            Ok(In::Look(look)) => {
                let step = last.elapsed();
                last = Instant::now();
                keeper.open = look.games.values().flat_map(|g| g.programs.iter().map(|p| p.0)).collect();
                let deeds = brain.tick(now(), step, look);
                keeper.greet(&brain);
                deeds
            }
            Ok(In::Found(all)) => {
                brain.found(all);
                Vec::new()
            }
            Ok(In::Vitals(vitals)) => {
                brain.vitals(vitals);
                Vec::new()
            }
            Ok(In::Crashes(crashes)) => {
                brain.crashes(crashes);
                Vec::new()
            }
            Ok(In::News(News::Up)) => {
                brain.up();
                Vec::new()
            }
            Ok(In::News(News::Heard(words))) => brain.heard(now(), words),
            Ok(In::News(News::Down(why))) => brain.down(why),
            Ok(In::News(News::Away)) => brain.away(),
            Ok(In::Visit(Visit::Here(app, session))) => brain.app_here(app, session),
            Ok(In::Visit(Visit::Wants(app, wish))) => brain.wants(app, wish),
            Ok(In::Visit(Visit::Gone(app))) => {
                brain.app_gone(app);
                Vec::new()
            }
            Ok(In::Programs(id, programs)) => vec![brain.programs_are(id, programs)],
            Ok(In::Awake) => {
                let _ = keeper.say.send(Order::Again);
                Vec::new()
            }
            Ok(In::Asleep(done)) => {
                let deeds = brain.bye("asleep");
                keeper.act(&brain, deeds);
                thread::sleep(Duration::from_millis(400)); // for the goodbye to go out
                let _ = done.send(());
                continue;
            }
            Ok(In::End(why, done)) => {
                let deeds = brain.bye(why);
                keeper.act(&brain, deeds);
                thread::sleep(Duration::from_millis(400));
                let _ = done.send(());
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => {
                crate::log("nobody has looked at the programs for a while, so somebody else does now");
                scouts();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        keeper.act(&brain, deeds);
        if *own.lock().unwrap() != brain.kept.plan.own {
            own.lock().unwrap().clone_from(&brain.kept.plan.own);
        }
    }
}

struct Keeper<'a, H: Hands> {
    place: Place,
    hands: &'a H,
    store: Store,
    desk: Desk,
    say: Sender<Order>,
    find: Sender<()>,
    tell: Sender<In>,
    /// When a window was last opened for somebody.
    woken: HashMap<u32, Instant>,
    /// Since when somebody is signed in. `None`: they have had their window.
    met: HashMap<u32, Option<Instant>>,
    /// The programs that belong to games.
    open: HashSet<u32>,
}

impl<H: Hands> Keeper<'_, H> {
    fn act(&mut self, brain: &Brain, deeds: Vec<Deed>) {
        for deed in deeds {
            match deed {
                Deed::End(all) => all.into_iter().for_each(programs::end),
                Deed::Send(words) => _ = self.say.send(Order::Say(words)),
                Deed::Tell(app, words) => self.desk.tell(app, &words),
                Deed::Wake(session) => self.wake(session, false),
                Deed::Connect(None) => _ = self.say.send(Order::Go(None)),
                Deed::Connect(Some((at, mut first))) => {
                    let kind = first["type"].as_str().unwrap_or_default();
                    let patience = match kind {
                        "join" => Some(Duration::from_secs(12)),
                        "claim" => Some(Duration::from_secs(90)), // Python may have to start first
                        _ => None,
                    };
                    if kind == "claim" && at == HOME {
                        first["secret"] = fs::read_to_string(&self.place.setup).unwrap_or_default().trim().into();
                    }
                    let _ = self.say.send(Order::Go(Some(Target { at, first, patience })));
                }
                Deed::Home => {
                    if !self.place.setup.exists() {
                        if let Err(e) = fs::write(&self.place.setup, random_word()) {
                            crate::log(&format!("{}: {e}", self.place.setup.display()));
                        }
                    }
                    self.hands.home();
                }
                Deed::Programs(id) => self.list_programs(id),
                Deed::Find => _ = self.find.send(()),
                Deed::Save => {
                    if let Err(e) = self.store.write(&brain.kept) {
                        crate::log(&format!("could not save: {e}"));
                    }
                }
            }
        }
    }

    fn wake(&mut self, session: u32, hidden: bool) {
        if self.woken.get(&session).is_none_or(|at| at.elapsed() > PAUSE) {
            self.woken.insert(session, Instant::now());
            self.hands.wake(session, hidden);
        }
    }

    /// Whoever signs in gets a window next to the clock, once. After that they may close it for good.
    fn greet(&mut self, brain: &Brain) {
        let without = brain.without_window();
        let mut late = Vec::new();
        self.met.retain(|session, _| brain.is_signed_in(*session));
        for session in brain.signed_in() {
            let met = self.met.entry(session).or_insert_with(|| Some(Instant::now()));
            if !without.contains(&session) && brain.is_here(session) {
                *met = None;
            } else if met.is_some_and(|since| since.elapsed() > EARLY) && without.contains(&session) {
                *met = None;
                late.push(session);
            }
        }
        for session in late {
            self.wake(session, true);
        }
    }

    /// For an adult who wants to know what is open. Asking every file what it is takes a moment.
    fn list_programs(&self, id: u64) {
        let (tell, open) = (self.tell.clone(), self.open.clone());
        thread::spawn(move || {
            let windows = games::plain(&std::env::var_os("windir").map_or_else(|| r"C:\Windows".into(), PathBuf::from)) + "\\";
            let mut all: BTreeMap<String, Value> = BTreeMap::new();
            for program in Programs::new().look() {
                let Some(path) = program.path.as_ref().filter(|p| program.session != 0 && !games::plain(p).starts_with(&windows)) else { continue };
                let game = open.contains(&program.id);
                let one = all.entry(program.file.to_lowercase()).or_insert_with(|| {
                    let name = product(path).unwrap_or_else(|| title(&program.file));
                    json!({ "file": short(&program.file), "name": short(&name), "game": game })
                });
                if game {
                    one["game"] = true.into();
                }
            }
            let mut all: Vec<Value> = all.into_values().take(300).collect();
            all.sort_by_key(|p| p["name"].as_str().unwrap_or_default().to_lowercase());
            let _ = tell.send(In::Programs(id, all));
        });
    }
}

/// Looks at the programs every second.
fn scout(games: Arc<Games>, found: &Mutex<Arc<Vec<Found>>>, own: &Mutex<Vec<Own>>, tell: &Sender<In>) {
    let (mut programs, mut judge, mut health) = (Programs::new(), Judge::new(games), Health::default());
    for round in 0_u64.. {
        judge.found(found.lock().unwrap().clone());
        judge.own(&own.lock().unwrap().clone());
        let all = programs.look();
        let mut look = Look { sessions: sessions(), ..Look::default() };
        for (game, program) in judge.games(&all) {
            let started = if program.started > 0 { program.started } else { now() };
            let open = look.games.entry(game.id).or_default();
            open.since = if open.programs.is_empty() { started } else { open.since.min(started) };
            if open.start.is_empty() {
                open.start = start_of(program);
            }
            open.name = game.name;
            open.programs.push((program.id, program.session));
        }
        if round % 2 == 0 && tell.send(In::Vitals(health.read())).is_err() {
            return;
        }
        if tell.send(In::Look(look)).is_err() {
            return;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// How the same program starts once more. Java alone would not know what to do.
fn start_of(program: &programs::Program) -> String {
    if !program.command.is_empty() {
        String::new()
    } else if !program.app.is_empty() {
        format!(r"shell:AppsFolder\{}", program.app)
    } else {
        program.path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

/// Looks every few minutes which games there are, and whether Windows has crashed. That takes longer.
fn finder(games: &Games, found: &Mutex<Arc<Vec<Found>>>, finds: &Receiver<()>, tell: &Sender<In>) {
    let mut crashed: Option<Instant> = None;
    loop {
        // Windows may take a few minutes to write down why it had to start again, and hours to name the driver.
        let every = if vitals::up() < 15 * 60 { 60 } else { 3600 };
        if crashed.is_none_or(|at| at.elapsed() > Duration::from_secs(every)) {
            crashed = Some(Instant::now());
            if tell.send(In::Crashes(crashes::look())).is_err() {
                return;
            }
        }
        match finds.recv_timeout(Duration::from_secs(60)) {
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(()) | Err(RecvTimeoutError::Timeout) => {
                let all = games.look();
                found.lock().unwrap().clone_from(&all);
                if tell.send(In::Found(all)).is_err() {
                    return;
                }
                thread::sleep(Duration::from_secs(3)); // somebody may ask again and again
                while finds.try_recv().is_ok() {}
            }
        }
    }
}
