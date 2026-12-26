//! Finds and starts games by id. Which ones there are comes from `games.json` and from the launchers on this PC,
//! and never from the network, so whoever can fake the server still cannot run a program of their choice here.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::pc::Pc;
use crate::steam::Kind;

#[derive(Deserialize)]
struct Entry {
    id: String,
    /// For one that `venue.toml` does not know.
    #[serde(default)]
    name: String,
    /// The files that run while the game is open, for when its folder is not known.
    #[serde(default)]
    programs: Vec<String>,
    #[serde(flatten)]
    source: Source,
}

/// How a game is started, and with that how to tell whether this PC has it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Source {
    /// The number in the address of its page in the Steam store. 0 is Steam itself.
    Steam { steam: u32 },
    /// The name that Battle.net starts it by, and how the one for removing it begins. Battle.net does not list
    /// all of its games for removal, so without that name it is enough that Battle.net is there.
    BattleNet { battlenet: String, uid: Option<String> },
    Riot { riot: String },
    /// Both may contain variables such as `%LOCALAPPDATA%`. The arguments are written as in the target
    /// line of a Windows shortcut.
    File {
        path: String,
        #[serde(default)]
        args: String,
    },
}

/// A game or another program that this PC has.
#[derive(Clone, Default)]
pub struct Found {
    pub id: String,
    pub name: String,
    /// Games may only run in a session, if that is the rule. Everything else is free to use.
    pub game: bool,
    program: PathBuf,
    args: String,
    folders: Vec<String>,
    programs: Vec<String>,
}

/// What the page needs to know for its buttons.
#[derive(Serialize)]
pub struct Button {
    id: String,
    name: String,
    game: bool,
}

/// These come with a game, but are none: whatever reports crashes, watches for cheats or was installed along the way.
const HELPERS: [&str; 15] = [
    "crashhandler", "crashreport", "crashpad", "crashsend", "bugreport", "easyanticheat", "beservice", "battleye", "redist", "dxsetup", "dotnetfx",
    "unins0", "uninstall", "setup.exe", "installer",
];

impl Found {
    fn button(&self) -> Button {
        Button { id: self.id.clone(), name: self.name.clone(), game: self.game }
    }

    fn add_folder(&mut self, folder: &Path) {
        if is_one_games(folder) {
            self.folders.push(plain(folder) + "\\");
        }
    }

    /// Whether this game is open when this program runs. Some do not let anybody see where they are.
    pub fn is(&self, file: &str, path: Option<&Path>) -> bool {
        if !self.game {
            return false;
        }
        if self.programs.iter().any(|p| p.eq_ignore_ascii_case(file)) {
            return true;
        }
        let Some(path) = path.map(plain) else { return false };
        let inside = self.folders.iter().find_map(|folder| path.strip_prefix(folder.as_str()));
        inside.is_some_and(|rest| !HELPERS.iter().any(|helper| rest.contains(helper)))
    }
}

/// For comparing: Windows does not care about upper and lower case or the kind of slash.
fn plain(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Damaged files must not turn all of a drive or of Windows into a game.
fn is_one_games(folder: &Path) -> bool {
    let names = folder.components().filter(|c| matches!(c, Component::Normal(_))).count();
    let up = folder.components().any(|c| c == Component::ParentDir);
    let shared = ["windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "APPDATA", "LOCALAPPDATA", "USERPROFILE"];
    let shared = shared.iter().filter_map(|name| std::env::var_os(name)).any(|other| {
        let (other, folder) = (plain(Path::new(&other)) + "\\", plain(folder) + "\\");
        other.starts_with(&folder)
    });
    names > 0 && !up && !shared && !folder.ends_with("common")
}

pub struct Games {
    list: Vec<Entry>,
    found: Mutex<(Option<Pc>, Arc<Vec<Found>>)>,
}

impl Games {
    /// The first of these files that exists wins.
    pub fn load(files: &[PathBuf]) -> Self {
        Self { list: read(files), found: Mutex::default() }
    }

    /// Looks at what the PC has now. That takes a moment.
    pub fn look(&self) -> Arc<Vec<Found>> {
        let before = self.found.lock().unwrap().0.take();
        let pc = Pc::look(before.as_ref());
        let found = Arc::new(self.on(&pc));
        *self.found.lock().unwrap() = (Some(pc), found.clone());
        found
    }

    /// What the last look found.
    pub fn found(&self) -> Arc<Vec<Found>> {
        self.found.lock().unwrap().1.clone()
    }

    pub fn buttons(&self) -> Vec<Button> {
        self.look().iter().map(Found::button).collect()
    }

    /// Those from the list come first, in its order. A game may be there more than once, for the places it can
    /// come from: the first that this PC has starts it. Then whatever else the launchers have.
    fn on(&self, pc: &Pc) -> Vec<Found> {
        let mut all: Vec<Found> = Vec::new();
        let mut add = |new: Found| match all.iter_mut().find(|f| f.id == new.id) {
            Some(first) => {
                first.game |= new.game;
                first.folders.extend(new.folders);
                first.programs.extend(new.programs);
            }
            None => all.push(new),
        };
        for entry in &self.list {
            if let Some(found) = entry.on(pc) {
                add(found);
            }
        }
        for app in &pc.steam_apps {
            let listed = self.list.iter().any(|e| matches!(e.source, Source::Steam { steam } if steam == app.number));
            let kind = pc.kind(app.number);
            // 228980 is what Steam calls the parts that games share. It may not say so.
            if listed || kind == Some(Kind::Other) || app.number == 228_980 || !pc.steam.is_file() {
                continue;
            }
            let mut found = steam(pc, app.number, format!("steam-{}", app.number), &app.name);
            found.game = kind == Some(Kind::Game);
            add(found);
        }
        for game in pc.battle_net_games() {
            let listed = self.list.iter().any(|e| matches!(&e.source, Source::BattleNet { uid: Some(uid), .. } if begins(game.code, uid)));
            // The one without a name for removing it is Overwatch, which some versions do list.
            if !listed && pc.battle_net.is_file() && !begins(game.code, "prometheus") {
                let mut found = Found { id: format!("bnet-{}", tidy(game.code)), name: game.name.to_owned(), game: true, program: pc.battle_net.clone(), ..Found::default() };
                found.add_folder(game.folder);
                add(found);
            }
        }
        for game in pc.riot_games() {
            let listed = self.list.iter().any(|e| matches!(&e.source, Source::Riot { riot } if riot == game.code));
            if !listed && pc.riot.is_file() {
                add(riot(pc, game.code, format!("riot-{}", tidy(game.code)), game.name, game.folder));
            }
        }
        for game in &pc.epic {
            let parts = [&game.catalog_namespace, &game.catalog_item_id, &game.app_name].map(|part| tidy(part));
            let address = format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", parts.join("%3A"));
            let mut found = Found { id: format!("epic-{}", parts[2]), name: game.display_name.clone(), game: true, program: address.into(), ..Found::default() };
            found.add_folder(Path::new(&game.install_location));
            add(found);
        }
        all
    }

    /// Starts one of those that were found.
    pub fn launch(&self, id: &str) -> Result<(), &'static str> {
        let found = self.look();
        let game = found.iter().find(|f| f.id == id).ok_or("not_here")?;
        start(&game.program, &game.args).then_some(()).ok_or("launch_failed")
    }
}

impl Entry {
    /// What to start, if this PC has it.
    fn on(&self, pc: &Pc) -> Option<Found> {
        let mut found = match &self.source {
            Source::Steam { steam: 0 } => Found { program: pc.steam.clone(), ..Found::default() },
            Source::Steam { steam: number } => {
                pc.steam_apps.iter().find(|a| a.number == *number)?;
                steam(pc, *number, String::new(), "")
            }
            Source::BattleNet { battlenet, uid } => {
                let prefix = uid.as_deref().unwrap_or("prometheus");
                let listed = pc.battle_net_games().find(|g| begins(g.code, prefix));
                if uid.is_some() && listed.is_none() {
                    return None;
                }
                let mut found = Found { game: true, program: pc.battle_net.clone(), args: format!("--exec=\"launch {battlenet}\""), ..Found::default() };
                if let Some(listed) = listed {
                    found.add_folder(listed.folder);
                }
                found
            }
            Source::Riot { riot: code } => {
                let listed = pc.riot_games().find(|g| g.code == code)?;
                riot(pc, code, String::new(), "", listed.folder)
            }
            Source::File { path, args } => Found { program: expand(path).into(), args: expand(args), ..Found::default() },
        };
        found.id = self.id.clone();
        found.name = self.name.clone();
        found.game |= !self.programs.is_empty();
        found.programs = self.programs.clone();
        found.program.is_file().then_some(found)
    }
}

fn steam(pc: &Pc, number: u32, id: String, name: &str) -> Found {
    let mut found = Found { id, name: name.to_owned(), program: pc.steam.clone(), args: format!("-applaunch {number}"), ..Found::default() };
    found.game = pc.kind(number) == Some(Kind::Game);
    if let Some(app) = pc.steam_apps.iter().find(|a| a.number == number) {
        found.add_folder(&app.folder);
    }
    found
}

fn riot(pc: &Pc, code: &str, id: String, name: &str, folder: &Path) -> Found {
    let args = format!("--launch-product={code} --launch-patchline=live");
    let mut found = Found { id, name: name.to_owned(), game: true, program: pc.riot.clone(), args, ..Found::default() };
    found.add_folder(folder);
    found
}

fn begins(text: &str, with: &str) -> bool {
    text.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with))
}

/// Names from files end up in addresses and command lines.
fn tidy(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).collect()
}

fn read(files: &[PathBuf]) -> Vec<Entry> {
    let Some(file) = files.iter().find(|f| f.exists()) else { return Vec::new() };
    let list = std::fs::read(file).map_err(|e| e.to_string()).and_then(|text| {
        // Notepad may put a byte order mark in front.
        serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)).map_err(|e| e.to_string())
    });
    list.unwrap_or_else(|problem| {
        eprintln!("{}: {problem}", file.display());
        Vec::new()
    })
}

/// Fills in `%NAME%` from the environment. Unknown names stay as they are.
fn expand(text: &str) -> String {
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or_default().to_owned();
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(value), Some(rest)) => out += &(value + rest),
            (_, Some(rest)) => out += &format!("%{name}%{rest}"),
            (_, None) => out += &format!("%{name}"),
        }
    }
    out
}

/// Starts a program the way a double-click does, which lets games ask for administrator rights. From
/// then on it has nothing to do with this app, and stays open when the app is closed. An address opens
/// in the program that Windows knows for it.
#[cfg(windows)]
fn start(program: &Path, args: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

    let file = HSTRING::from(program);
    let folder = HSTRING::from(program.parent().filter(|folder| folder.is_dir()).unwrap_or(Path::new("")));
    let args = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the strings outlive the call.
    unsafe {
        // The game's window comes later, perhaps from another program. It gets the keyboard then.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let started = ShellExecuteExW(&mut info).is_ok();
        if com.is_ok() {
            CoUninitialize();
        }
        started
    }
}

#[cfg(not(windows))]
fn start(program: &Path, args: &str) -> bool {
    std::process::Command::new(program).args(args.split_whitespace()).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;
    use crate::steam::tests::manifest;

    fn shipped() -> Games {
        Games::load(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("games.json")])
    }

    fn game<'a>(found: &'a [Found], id: &str) -> Option<&'a Found> {
        found.iter().find(|f| f.id == id)
    }

    #[test]
    fn variables() {
        std::env::set_var("PCBANG_TEST", "/games");
        assert_eq!(expand("%PCBANG_TEST%/lol.exe"), "/games/lol.exe");
        assert_eq!(expand("--in=\"%PCBANG_TEST%/a b\" -x"), "--in=\"/games/a b\" -x");
        assert_eq!(expand("C:/plain/path.exe"), "C:/plain/path.exe");
        assert_eq!(expand("%PCBANG_NOPE%/x"), "%PCBANG_NOPE%/x");
        assert_eq!(expand("a%20b%20c 50%"), "a%20b%20c 50%");
    }

    #[test]
    fn overwatch_comes_from_steam_or_battle_net() {
        let overwatch = manifest(2_357_570, "Overwatch®", "Overwatch", 4);
        let steam = [("programs/Steam/steam.exe", ""), ("programs/Steam/steamapps/appmanifest_2357570.acf", overwatch.as_str())];
        let battle_net = [("programs/Battle.net/Battle.net.exe", ""), ("Overwatch/_retail_/Overwatch.exe", "")];

        let folder = Folder::with("only-battle-net", &battle_net);
        let found = shipped().on(&folder.pc(&[]));
        let overwatch = game(&found, "overwatch").unwrap();
        assert!(overwatch.program.ends_with("Battle.net.exe") && overwatch.args == "--exec=\"launch Pro\"" && overwatch.game);
        assert!(overwatch.is("Overwatch.exe", None), "by its name, because Battle.net need not say where it is");
        assert!(game(&found, "starcraft").is_none(), "Battle.net alone does not make a StarCraft");

        let folder = Folder::with("both", &[&steam[..], &battle_net].concat());
        let pc = folder.pc(&[("Overwatch", "Overwatch", "prometheus", "Overwatch")]);
        let found = shipped().on(&pc);
        let overwatch = game(&found, "overwatch").unwrap();
        assert!(overwatch.program.ends_with("steam.exe") && overwatch.args == "-applaunch 2357570");
        for place in ["Overwatch/_retail_/ANGLE.exe", "programs/Steam/steamapps/common/Overwatch/Overwatch Launcher.exe"] {
            assert!(overwatch.is("x.exe", Some(&folder.0.join(place))), "{place}: wherever it was started from");
        }
        assert_eq!(found.iter().filter(|f| f.game).count(), 1, "it is there once");
        assert!(!game(&found, "steam").unwrap().game && !found.iter().any(|f| f.is("steam.exe", Some(&folder.0.join("programs/Steam/steam.exe")))));

        assert!(game(&shipped().on(&Folder::with("nothing", &[]).pc(&[])), "overwatch").is_none());
    }

    #[test]
    fn whatever_else_the_launchers_have_is_found_too() {
        let folder = Folder::with("others", &[
            ("programs/Steam/steam.exe", ""), ("programs/Battle.net/Battle.net.exe", ""), ("Diablo IV/x", ""), ("Odd/x", ""),
            ("programs/Steam/steamapps/appmanifest_620.acf", &manifest(620, "Portal 2", "Portal 2", 4)),
            ("programs/Steam/steamapps/appmanifest_228980.acf", &manifest(228_980, "Steamworks Common Redistributables", "Steamworks Shared", 4)),
        ]);
        let pc = folder.pc(&[("Diablo IV", "Diablo IV", "fenris", "Diablo IV"), ("Odd", "An odd new game", "odd!", "Odd")]);
        let found = shipped().on(&pc);
        let portal = game(&found, "steam-620").unwrap();
        assert_eq!((portal.name.as_str(), portal.args.as_str()), ("Portal 2", "-applaunch 620"));
        assert!(!portal.game && !portal.is("portal2.exe", Some(&folder.0.join("programs/Steam/steamapps/common/Portal 2/portal2.exe"))), "Steam did not say that this is a game");
        assert!(found.iter().all(|f| f.id != "steam-228980"));
        let diablo = found.iter().find(|f| f.name == "Diablo IV").unwrap();
        assert!(diablo.args == "--exec=\"launch Fen\"" && diablo.is("Diablo IV.exe", Some(&folder.0.join("Diablo IV/Diablo IV.exe"))));
        let odd = game(&found, "bnet-odd").unwrap();
        assert!(odd.args.is_empty() && odd.game && odd.name == "An odd new game", "Battle.net itself has to do");
    }

    #[test]
    fn what_belongs_to_a_game() {
        let mut found = Found { game: true, ..Found::default() };
        found.add_folder(Path::new("D:/Games/Portal 2/"));
        let is = |path: &str| found.is("x.exe", Some(Path::new(path)));
        assert!(is(r"d:\games\portal 2\bin\PORTAL2.exe") && is("D:/Games/Portal 2/portal2.exe") && is("D:/Games/Portal 2/CrashBandicoot4.exe"));
        for other in [r"D:\Games\Portal 20\x.exe", r"D:\Games\x.exe", r"D:\Games\Portal 2\UnityCrashHandler64.exe", r"D:\Games\Portal 2\_CommonRedist\vcredist\x.exe"] {
            assert!(!is(other), "{other}");
        }
        assert!(!found.is("x.exe", None));
        std::env::set_var("LOCALAPPDATA", "/Users/somebody/AppData/Local");
        for all in ["/", "", "/Users/somebody", "/Users/somebody/AppData/Local/", "/x/steamapps/common/", "/x/steamapps/common/../.."] {
            let mut found = Found::default();
            found.add_folder(Path::new(all));
            assert!(found.folders.is_empty(), "{all}");
        }
    }

    #[test]
    fn epic_starts_games_by_address() {
        let folder = Folder::with("epic-start", &[("games/Throne/x", "")]);
        let item = serde_json::json!({
            "AppName": "Turaco", "DisplayName": "Nuclear Throne", "InstallLocation": folder.0.join("games/Throne"),
            "CatalogNamespace": "ns&calc", "CatalogItemId": "id", "AppCategories": ["games"],
        });
        std::fs::create_dir_all(folder.0.join("data/Epic/EpicGamesLauncher/Data/Manifests")).unwrap();
        std::fs::write(folder.0.join("data/Epic/EpicGamesLauncher/Data/Manifests/1.item"), item.to_string()).unwrap();
        let found = shipped().on(&folder.pc(&[]));
        let throne = game(&found, "epic-Turaco").unwrap();
        assert_eq!(throne.program, PathBuf::from("com.epicgames.launcher://apps/nscalc%3Aid%3ATuraco?action=launch&silent=true"));
        assert!(throne.game && throne.is("nuclearthrone.exe", Some(&folder.0.join("games/Throne/nuclearthrone.exe"))));
    }

    #[test]
    fn first_file_wins_and_damage_is_survived() {
        let folder = Folder::with("games", &[("shipped.json", r#"[{"id":"a","path":"/a"}]"#)]);
        let (own, shipped) = (folder.0.join("own.json"), folder.0.join("shipped.json"));
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "a");
        std::fs::write(&own, "\u{feff}[{\"id\":\"b\",\"path\":\"/b\",\"args\":\"-x\"}]").unwrap();
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "b");
        std::fs::write(&own, "[{").unwrap();
        assert!(Games::load(&[own, shipped]).list.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn starts_known_games_only() {
        let folder = Folder::with("start", &[("games.json", r#"[{"id":"true","path":"/no/such"},{"id":"true","path":"/usr/bin/true","args":"-x"},{"id":"gone","path":"/no/such"}]"#)]);
        let games = Games::load(&[folder.0.join("games.json")]);
        assert_eq!(games.look().iter().map(|f| (f.id.as_str(), f.game)).collect::<Vec<_>>(), [("true", false)], "a program is no game unless the list says so");
        assert_eq!(games.launch("/bin/sh"), Err("not_here"));
        assert_eq!(games.launch("gone"), Err("not_here"));
        assert_eq!(games.launch("true"), Ok(()));
    }
}
