//! The games on this PC: where they are, how they start, and whether a program is one of them. What starts them comes
//! from `games.json`, from the launchers and from this PC itself, and never from the network. So whoever can fake the
//! counter still cannot run a program of their choice here.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::pc::{Pc, Person};
use crate::programs::Program;
use crate::steam::Kind;

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    /// For one without `programs`, because those have names that say nothing.
    #[serde(default)]
    game: bool,
    /// The files that run while the game is open, wherever they are.
    #[serde(default)]
    programs: Vec<String>,
    /// Without one, PC Bang only knows the game when it sees it.
    #[serde(flatten)]
    source: Option<Source>,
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
    /// From the Store, by the name that Windows starts it by.
    Package { package: String },
    /// Both may contain variables such as `%LOCALAPPDATA%`, and the path a `*` for a folder whose name changes with
    /// every version. The arguments are written as in the target line of a Windows shortcut.
    File {
        path: String,
        #[serde(default)]
        args: String,
    },
}

/// A game or another program that this PC has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub id: String,
    pub name: String,
    /// The rules are only about games. Everything else is free to use.
    pub game: bool,
    /// A program or an address. It may still have variables in it, for whoever starts it to fill in.
    pub start: String,
    pub args: String,
    folders: Vec<String>,
    programs: Vec<String>,
    package: String,
}

/// These come with a game, but are none: whatever reports crashes, watches for cheats or was installed along the way.
const HELPERS: [&str; 16] = [
    "crashhandler", "crashreport", "crashpad", "crashsend", "bugreport", "easyanticheat", "beservice", "battleye", "redist", "dxsetup", "dotnetfx",
    "unins0", "uninstall", "setup.exe", "installer", "touchup.exe",
];

pub fn is_helper(path: &str) -> bool {
    let path = path.to_lowercase();
    HELPERS.iter().any(|helper| path.contains(helper))
}

impl Found {
    fn add_folder(&mut self, folder: &Path) {
        if is_one_games(folder) {
            self.folders.push(plain(folder) + "\\");
        }
    }

    /// Whether this game is open when this program runs. Some do not let anybody see where they are.
    pub fn is(&self, program: &Program) -> bool {
        if !self.game {
            return false;
        }
        if self.programs.iter().any(|p| p.eq_ignore_ascii_case(&program.file)) || (!self.package.is_empty() && self.package.eq_ignore_ascii_case(family(&program.app))) {
            return true;
        }
        let Some(path) = program.path.as_deref().map(plain) else { return false };
        self.inside(&path).is_some_and(|rest| !is_helper(rest))
    }

    /// Whether this is where it lives.
    pub fn has(&self, program: &Program) -> bool {
        program.path.as_deref().map(plain).is_some_and(|path| self.inside(&path).is_some())
    }

    fn inside<'a>(&self, path: &'a str) -> Option<&'a str> {
        self.folders.iter().find_map(|folder| path.strip_prefix(folder.as_str()))
    }
}

/// `Microsoft.MinecraftUWP_8wekyb3d8bbwe` of `Microsoft.MinecraftUWP_8wekyb3d8bbwe!App`.
fn family(app: &str) -> &str {
    app.split('!').next().unwrap_or_default()
}

/// For comparing: Windows does not care about upper and lower case or the kind of slash.
pub fn plain(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Damaged files must not turn all of a drive or of Windows into a game.
fn is_one_games(folder: &Path) -> bool {
    let names = folder.components().filter(|c| matches!(c, Component::Normal(_))).count();
    let up = folder.components().any(|c| c == Component::ParentDir);
    let shared = ["windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "PUBLIC"];
    let mut shared: Vec<PathBuf> = shared.iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    let people = crate::pc::people().into_iter().map(|p| p.folder);
    shared.extend(people.flat_map(|home| ["", "Desktop", "Documents", "Downloads", "AppData/Local/Programs", "AppData/Roaming"].map(|f| home.join(f))));
    let wide = shared.iter().any(|other| {
        let (other, folder) = (plain(other) + "\\", plain(folder) + "\\");
        other.starts_with(&folder)
    });
    names > 0 && !up && !wide && !folder.ends_with("common")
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

    /// Games that are known by the names of their programs, whether this PC has them or not.
    pub fn by_name(&self, file: &str) -> Option<(&str, &str)> {
        let entry = self.list.iter().find(|e| e.programs.iter().any(|p| p.eq_ignore_ascii_case(file)))?;
        Some((&entry.id, &entry.name))
    }

    /// Those from the list come first, in its order. A game may be there more than once, for the places it can
    /// come from: the first that this PC has starts it. Then whatever else the launchers have.
    pub fn on(&self, pc: &Pc) -> Vec<Found> {
        let mut all: Vec<Found> = Vec::new();
        let mut add = |new: Found| match all.iter_mut().find(|f| f.id == new.id) {
            Some(first) => {
                first.game |= new.game;
                first.folders.extend(new.folders);
                first.programs.extend(new.programs);
                if first.package.is_empty() {
                    first.package = new.package;
                }
            }
            None => all.push(new),
        };
        for entry in &self.list {
            if let Some(found) = entry.on(pc) {
                add(found);
            }
        }
        for app in &pc.steam_apps {
            let listed = self.list.iter().any(|e| matches!(e.source, Some(Source::Steam { steam }) if steam == app.number));
            let kind = pc.kind(app.number);
            // 228980 is what Steam calls the parts that games share. It may not say so.
            if listed || kind == Some(Kind::Other) || app.number == 228_980 || !pc.steam.is_file() {
                continue;
            }
            add(steam(pc, app.number, format!("steam-{}", app.number), &app.name));
        }
        for game in pc.battle_net_games() {
            let listed = self.list.iter().any(|e| matches!(&e.source, Some(Source::BattleNet { uid: Some(uid), .. }) if begins(game.code, uid)));
            // The one without a name for removing it is Overwatch, which some versions do list.
            if !listed && pc.battle_net.is_file() && !begins(game.code, "prometheus") {
                let mut found = Found { id: format!("bnet-{}", tidy(game.code)), name: game.name.to_owned(), game: true, start: text(&pc.battle_net), ..Found::default() };
                found.add_folder(game.folder);
                add(found);
            }
        }
        for game in pc.riot_games() {
            let listed = self.list.iter().any(|e| matches!(&e.source, Some(Source::Riot { riot }) if riot == game.code));
            if !listed && pc.riot.is_file() {
                add(riot(pc, game.code, format!("riot-{}", tidy(game.code)), game.name, game.folder));
            }
        }
        for game in &pc.epic {
            let parts = [&game.catalog_namespace, &game.catalog_item_id, &game.app_name].map(|part| tidy(part));
            let address = format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", parts.join("%3A"));
            let mut found = Found { id: format!("epic-{}", parts[2]), name: game.display_name.clone(), game: true, start: address, ..Found::default() };
            found.add_folder(Path::new(&game.install_location));
            add(found);
        }
        for game in &pc.installs {
            let mut found = Found { id: tidy(&game.id), name: game.name.clone(), game: true, start: text(&game.start), ..Found::default() };
            found.add_folder(&game.folder);
            add(found);
        }
        all
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Entry {
    /// What to start, if this PC has it.
    fn on(&self, pc: &Pc) -> Option<Found> {
        let mut found = match self.source.as_ref()? {
            Source::Steam { steam: 0 } => Found { start: text(&pc.steam), ..Found::default() },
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
                let mut found = Found { game: true, start: text(&pc.battle_net), args: format!("--exec=\"launch {battlenet}\""), ..Found::default() };
                if let Some(listed) = listed {
                    found.add_folder(listed.folder);
                }
                found
            }
            Source::Riot { riot: code } => {
                let listed = pc.riot_games().find(|g| g.code == code)?;
                riot(pc, code, String::new(), "", listed.folder)
            }
            Source::Package { package } => {
                if !pc.has_package(family(package)) {
                    return None;
                }
                let found = Found { game: true, start: format!(r"shell:AppsFolder\{package}"), package: family(package).into(), ..Found::default() };
                return Some(self.finish(found));
            }
            Source::File { path, args } => {
                pc.people.iter().find_map(|person| locate(path, &|name| variable(name, person)))?;
                return Some(self.finish(Found { start: path.clone(), args: args.clone(), ..Found::default() }));
            }
        };
        found = self.finish(found);
        Path::new(&found.start).is_file().then_some(found)
    }

    fn finish(&self, mut found: Found) -> Found {
        found.id = self.id.clone();
        found.name = self.name.clone();
        found.game |= self.game || !self.programs.is_empty();
        found.programs = self.programs.clone();
        found
    }
}

fn steam(pc: &Pc, number: u32, id: String, name: &str) -> Found {
    // Steam has hardly anything but games. If it does not say what this is, it is one until an adult says otherwise.
    let game = !matches!(pc.kind(number), Some(Kind::Program | Kind::Other));
    let mut found = Found { id, name: name.to_owned(), game, start: text(&pc.steam), args: format!("-applaunch {number}"), ..Found::default() };
    for app in pc.steam_apps.iter().filter(|a| a.number == number) {
        found.add_folder(&app.folder);
    }
    found
}

fn riot(pc: &Pc, code: &str, id: String, name: &str, folder: &Path) -> Found {
    let args = format!("--launch-product={code} --launch-patchline=live");
    let mut found = Found { id, name: name.to_owned(), game: true, start: text(&pc.riot), args, ..Found::default() };
    found.add_folder(folder);
    found
}

fn begins(text: &str, with: &str) -> bool {
    text.get(..with.len()).is_some_and(|start| start.eq_ignore_ascii_case(with))
}

/// Names from files end up in addresses and command lines.
fn tidy(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ')).collect()
}

fn read(files: &[PathBuf]) -> Vec<Entry> {
    let Some(file) = files.iter().find(|f| f.exists()) else { return Vec::new() };
    let list = std::fs::read(file).map_err(|e| e.to_string()).and_then(|text| {
        // Notepad may put a byte order mark in front.
        serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)).map_err(|e| e.to_string())
    });
    list.unwrap_or_else(|problem| {
        crate::log(&format!("{}: {problem}", file.display()));
        Vec::new()
    })
}

/// What a variable means for somebody whose programs a service looks for.
fn variable(name: &str, person: &Person) -> Option<String> {
    let folder = match name.to_ascii_uppercase().as_str() {
        "LOCALAPPDATA" => person.folder.join("AppData").join("Local"),
        "APPDATA" => person.folder.join("AppData").join("Roaming"),
        "USERPROFILE" => person.folder.clone(),
        _ => return std::env::var(name).ok(),
    };
    Some(text(&folder))
}

/// Fills in `%NAME%`. Unknown names stay as they are.
pub fn expand(text: &str, variable: &dyn Fn(&str) -> Option<String>) -> String {
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or_default().to_owned();
    while let Some(name) = parts.next() {
        match (variable(name), parts.next()) {
            (Some(value), Some(rest)) => out += &(value + rest),
            (_, Some(rest)) => out += &format!("%{name}%{rest}"),
            (_, None) => out += &format!("%{name}"),
        }
    }
    out
}

/// The file that a path with variables and a `*` in it means. Of several, the newest.
pub fn locate(path: &str, variable: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let path = expand(path, variable);
    let (before, after) = match path.split_once('*') {
        Some((before, after)) => (Path::new(before), after.trim_start_matches(['\\', '/'])),
        None => return Some(PathBuf::from(path)).filter(|p| crate::pc::is_here(p) && p.is_file()),
    };
    if !crate::pc::is_here(before) {
        return None;
    }
    let files = std::fs::read_dir(before).into_iter().flatten().flatten().map(|folder| folder.path().join(after)).filter(|file| file.is_file());
    files.max_by_key(|file| file.metadata().and_then(|m| m.modified()).ok())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::pc::tests::Folder;
    use crate::steam::tests::manifest;

    pub fn shipped() -> Games {
        Games::load(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../games.json")])
    }

    pub fn program(path: &str) -> Program {
        let file = path.rsplit(['/', '\\']).next().unwrap().to_owned();
        Program { id: 1, file, path: Some(path.into()), session: 1, ..Program::default() }
    }

    fn game<'a>(found: &'a [Found], id: &str) -> Option<&'a Found> {
        found.iter().find(|f| f.id == id)
    }

    #[test]
    fn the_list_is_fine() {
        let list = shipped().list;
        assert!(list.len() > 60 && list.iter().all(|e| !e.name.is_empty()));
        assert_eq!(list.iter().filter(|e| e.source.is_some()).count(), 27, "a slip in one of them would go unnoticed");
        assert_eq!(shipped().by_name("robloxplayerbeta.EXE"), Some(("roblox", "Roblox")));
        assert_eq!(shipped().by_name("steam.exe"), None);
    }

    #[test]
    fn variables() {
        let expand = |text: &str| expand(text, &|name| (name == "HERE").then(|| "/games".to_owned()));
        assert_eq!(expand("%HERE%/lol.exe"), "/games/lol.exe");
        assert_eq!(expand("--in=\"%HERE%/a b\" -x"), "--in=\"/games/a b\" -x");
        assert_eq!(expand("C:/plain/path.exe"), "C:/plain/path.exe");
        assert_eq!(expand("%NOPE%/x"), "%NOPE%/x");
        assert_eq!(expand("a%20b%20c 50%"), "a%20b%20c 50%");
    }

    #[test]
    fn a_folder_that_changes_its_name() {
        let folder = Folder::with("versions", &[("V/version-1/x", ""), ("V/version-2/Player.exe", ""), ("V/y", "")]);
        let here = folder.0.display().to_string();
        let locate = |path: &str| locate(path, &|name| (name == "HERE").then(|| here.clone()));
        assert!(locate("%HERE%/V/*/Player.exe").unwrap().ends_with("version-2/Player.exe"));
        assert_eq!(locate("%HERE%/V/*/Other.exe"), None);
        assert_eq!(locate("%HERE%/W/*/Player.exe"), None);
        assert_eq!(locate("%NOWHERE%/V/y"), None);
        assert!(locate("%HERE%/V/y").is_some());
    }

    #[test]
    fn overwatch_comes_from_steam_or_battle_net() {
        let overwatch = manifest(2_357_570, "Overwatch®", "Overwatch", 4);
        let steam = [("programs/Steam/steam.exe", ""), ("programs/Steam/steamapps/appmanifest_2357570.acf", overwatch.as_str())];
        let battle_net = [("programs/Battle.net/Battle.net.exe", ""), ("Overwatch/_retail_/Overwatch.exe", "")];

        let folder = Folder::with("only-battle-net", &battle_net);
        let found = shipped().on(&folder.pc(&[]));
        let overwatch = game(&found, "overwatch").unwrap();
        assert!(overwatch.start.ends_with("Battle.net.exe") && overwatch.args == "--exec=\"launch Pro\"" && overwatch.game);
        assert!(overwatch.is(&Program { file: "Overwatch.exe".into(), ..Program::default() }), "by its name, because Battle.net need not say where it is");
        assert!(game(&found, "starcraft").is_none(), "Battle.net alone does not make a StarCraft");

        let folder = Folder::with("both", &[&steam[..], &battle_net].concat());
        let pc = folder.pc(&[("Overwatch", "Overwatch", "prometheus", "Overwatch")]);
        let found = shipped().on(&pc);
        let overwatch = game(&found, "overwatch").unwrap();
        assert!(overwatch.start.ends_with("steam.exe") && overwatch.args == "-applaunch 2357570");
        for place in ["Overwatch/_retail_/ANGLE.exe", "programs/Steam/steamapps/common/Overwatch/Overwatch Launcher.exe"] {
            assert!(overwatch.is(&program(&folder.0.join(place).to_string_lossy())), "{place}: wherever it was started from");
        }
        assert_eq!(found.iter().filter(|f| f.game).count(), 1, "it is there once");
        let steam = program(&folder.0.join("programs/Steam/steam.exe").to_string_lossy());
        assert!(!game(&found, "steam").unwrap().game && !found.iter().any(|f| f.is(&steam)));

        assert!(game(&shipped().on(&Folder::with("nothing", &[]).pc(&[])), "overwatch").is_none());
    }

    #[test]
    fn whatever_else_the_launchers_have_is_found_too() {
        let folder = Folder::with("others", &[
            ("programs/Steam/steam.exe", ""), ("programs/Battle.net/Battle.net.exe", ""), ("Diablo IV/x", ""), ("Odd/x", ""), ("Witcher/x", ""), ("Sims/x", ""),
            ("programs/Steam/steamapps/appmanifest_620.acf", &manifest(620, "Portal 2", "Portal 2", 4)),
            ("programs/Steam/steamapps/appmanifest_228980.acf", &manifest(228_980, "Steamworks Common Redistributables", "Steamworks Shared", 4)),
        ]);
        let pc = folder.pc_with(
            &[("Diablo IV", "Diablo IV", "fenris", "Diablo IV"), ("Odd", "An odd new game", "odd!", "Odd")],
            &[("gog-1207658924", "The Witcher", "Witcher", "/x/witcher.exe"), ("ea-The Sims™ 4", "The Sims 4", "Sims", "")],
        );
        let found = shipped().on(&pc);
        let portal = game(&found, "steam-620").unwrap();
        assert_eq!((portal.name.as_str(), portal.args.as_str()), ("Portal 2", "-applaunch 620"));
        let inside = |path: &str| program(&folder.0.join(path).to_string_lossy());
        assert!(portal.game && portal.is(&inside("programs/Steam/steamapps/common/Portal 2/portal2.exe")), "Steam did not say that this is none");
        assert!(found.iter().all(|f| f.id != "steam-228980"));
        let diablo = found.iter().find(|f| f.name == "Diablo IV").unwrap();
        assert!(diablo.args == "--exec=\"launch Fen\"" && diablo.is(&inside("Diablo IV/Diablo IV.exe")));
        let odd = game(&found, "bnet-odd").unwrap();
        assert!(odd.args.is_empty() && odd.game && odd.name == "An odd new game", "Battle.net itself has to do");
        assert_eq!(game(&found, "gog-1207658924").unwrap().start, "/x/witcher.exe");
        assert!(game(&found, "ea-The Sims 4").unwrap().is(&inside("Sims/Game/Bin/TS4_x64.exe")));
    }

    #[test]
    fn what_belongs_to_a_game() {
        let mut found = Found { game: true, ..Found::default() };
        found.add_folder(Path::new("D:/Games/Portal 2/"));
        let is = |path: &str| found.is(&program(path));
        assert!(is(r"d:\games\portal 2\bin\PORTAL2.exe") && is("D:/Games/Portal 2/portal2.exe") && is("D:/Games/Portal 2/CrashBandicoot4.exe"));
        for other in [r"D:\Games\Portal 20\x.exe", r"D:\Games\x.exe", r"D:\Games\Portal 2\UnityCrashHandler64.exe", r"D:\Games\Portal 2\_CommonRedist\vcredist\x.exe"] {
            assert!(!is(other), "{other}");
        }
        assert!(found.has(&program(r"D:\Games\Portal 2\UnityCrashHandler64.exe")));
        assert!(!found.is(&Program { file: "x.exe".into(), ..Program::default() }));
        let home = crate::pc::people()[0].folder.clone();
        for all in ["/".into(), "".into(), home.clone(), home.join("Downloads"), "/x/steamapps/common/".into(), "/x/steamapps/common/../..".into()] {
            let mut found = Found::default();
            found.add_folder(&all);
            assert!(found.folders.is_empty(), "{}", all.display());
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
        assert_eq!(throne.start, "com.epicgames.launcher://apps/nscalc%3Aid%3ATuraco?action=launch&silent=true");
        assert!(throne.game && throne.is(&program(&folder.0.join("games/Throne/nuclearthrone.exe").to_string_lossy())));
    }

    #[test]
    fn whatever_one_person_has_in_their_own_folder() {
        let folder = Folder::with("person", &[
            ("person/AppData/Local/Roblox/Versions/version-1/RobloxPlayerBeta.exe", ""),
            ("person/AppData/Local/Packages/Microsoft.MinecraftUWP_8wekyb3d8bbwe/x", ""),
        ]);
        // On Windows the paths in the list work as they are.
        let list = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../games.json")).unwrap();
        let list = if cfg!(windows) { list } else { list.replace(r"\\", "/") };
        std::fs::write(folder.0.join("games.json"), list).unwrap();
        let mut found = Games::load(&[folder.0.join("games.json")]).on(&folder.pc(&[]));
        found.retain(|f| f.id != "browser"); // every real Windows has Edge
        assert_eq!(found.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["roblox", "bedrock"]);
        assert!(found[0].game && found[0].start.starts_with("%LOCALAPPDATA%"), "each person has their own");
        assert_eq!(found[1].start, r"shell:AppsFolder\Microsoft.MinecraftUWP_8wekyb3d8bbwe!App");
        let store = Program { file: "Odd.exe".into(), app: "Microsoft.MinecraftUWP_8wekyb3d8bbwe!App".into(), ..Program::default() };
        assert!(found[1].is(&store) && !found[0].is(&store));
    }

    #[test]
    fn first_file_wins_and_damage_is_survived() {
        let folder = Folder::with("games", &[("shipped.json", r#"[{"id":"a","name":"A","path":"/a"}]"#)]);
        let (own, shipped) = (folder.0.join("own.json"), folder.0.join("shipped.json"));
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "a");
        std::fs::write(&own, "\u{feff}[{\"id\":\"b\",\"name\":\"B\",\"path\":\"/b\",\"args\":\"-x\"}]").unwrap();
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).list[0].id, "b");
        std::fs::write(&own, "[{").unwrap();
        assert!(Games::load(&[own, shipped]).list.is_empty());
    }
}
