//! What this PC has, as Windows and the launchers of games have written it down there. The service looks after
//! everybody who uses the PC, so it reads the settings of each person who is signed in.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::Deserialize;

use crate::steam::{self, Kind, SteamApp};

/// Somebody who is signed in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    /// The name that Windows has for them inside.
    pub sid: String,
    /// Such as `C:\Users\Min`.
    pub folder: PathBuf,
}

pub struct Pc {
    pub people: Vec<Person>,
    pub steam: PathBuf,
    pub battle_net: PathBuf,
    pub riot: PathBuf,
    pub steam_apps: Vec<SteamApp>,
    pub epic: Vec<EpicGame>,
    /// Those of the launchers that need no special treatment.
    pub installs: Vec<Install>,
    apps: Vec<App>,
    kinds: HashMap<u32, Kind>,
}

/// From the list of apps that can be removed.
#[derive(Default)]
struct App {
    key: String,
    name: String,
    remove: String,
    folder: PathBuf,
}

/// A game of Battle.net or Riot, by the name that its launcher uses.
pub struct Listed<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub folder: &'a Path,
}

/// A game of GOG, Ubisoft or EA.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Install {
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
    /// A program or an address. Without one, somebody has to open the game once, and then it is known.
    pub start: PathBuf,
}

/// One of the files that Epic's launcher keeps for each game.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[derive(Default)]
pub struct EpicGame {
    pub app_name: String,
    pub display_name: String,
    pub install_location: String,
    pub catalog_namespace: String,
    pub catalog_item_id: String,
    main_game_app_name: String,
    app_categories: Vec<String>,
    #[serde(rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

/// What Windows has written down.
#[derive(Default)]
struct Registry {
    steam: Vec<PathBuf>,
    apps: Vec<App>,
    installs: Vec<Install>,
}

impl Pc {
    /// `before`: what the last look found out, which spares reading Steam's largest file every time.
    pub fn look(before: Option<&Self>) -> Self {
        let folder = |name: &str, usual: &str| std::env::var_os(name).map_or_else(|| usual.into(), PathBuf::from);
        let people = people();
        let registry = platform::registry(&people);
        Self::new(&folder("ProgramFiles(x86)", r"C:\Program Files (x86)"), &folder("ProgramData", r"C:\ProgramData"), people, registry, before)
    }

    /// Launchers can be anywhere. Without a word about where, they are where they usually go.
    fn new(programs: &Path, data: &Path, people: Vec<Person>, registry: Registry, before: Option<&Self>) -> Self {
        let Registry { steam, apps, installs } = registry;
        // Somebody may have another copy of Steam, with games of its own.
        let mut steams: Vec<PathBuf> = Vec::new();
        for folder in steam.into_iter().chain([programs.join("Steam")]).filter(|f| is_here(f) && f.is_dir()) {
            if steams.iter().all(|s| !same(s, &folder)) {
                steams.push(folder);
            }
        }
        let battle_net = apps.iter().find(|a| a.uid() == Some("battle.net") && a.is_there()).map(|a| a.folder.clone());
        let riot = fs::read(data.join("Riot Games").join("RiotClientInstalls.json")).ok();
        let riot = riot.and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok());
        let riot = riot.and_then(|list| ["rc_default", "rc_live"].iter().filter_map(|k| Some(path(list.get(k)?.as_str()?))).find(|p| is_here(p) && p.is_file()));
        let mut kinds = before.map(|pc| pc.kinds.clone()).unwrap_or_default();
        let mut steam_apps: Vec<SteamApp> = Vec::new();
        for steam in &steams {
            let apps = steam::apps(steam);
            let new: Vec<u32> = apps.iter().map(|a| a.number).filter(|n| !kinds.contains_key(n)).collect();
            kinds.extend(steam::kinds(steam, &new));
            for app in apps {
                if steam_apps.iter().all(|a| a.number != app.number || a.folder != app.folder) {
                    steam_apps.push(app);
                }
            }
        }
        Self {
            battle_net: battle_net.unwrap_or_else(|| programs.join("Battle.net")).join("Battle.net.exe"),
            riot: riot.unwrap_or_else(|| path("C:/Riot Games/Riot Client/RiotClientServices.exe")),
            epic: epic(&data.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")),
            steam: steams.first().cloned().unwrap_or_else(|| programs.join("Steam")).join("steam.exe"),
            installs: installs.into_iter().filter(|i| is_here(&i.folder) && i.folder.is_dir()).collect(),
            people,
            steam_apps,
            apps,
            kinds,
        }
    }

    /// Unknown if Steam does not say.
    pub fn kind(&self, steam: u32) -> Option<Kind> {
        self.kinds.get(&steam).copied()
    }

    pub fn battle_net_games(&self) -> impl Iterator<Item = Listed<'_>> {
        self.apps.iter().filter(|a| a.is_there()).filter_map(|a| {
            let code = a.uid().filter(|uid| *uid != "battle.net")?;
            Some(Listed { code, name: &a.name, folder: &a.folder })
        })
    }

    pub fn riot_games(&self) -> impl Iterator<Item = Listed<'_>> {
        self.apps.iter().filter(|a| a.is_there()).filter_map(|a| {
            let code = a.key.strip_prefix("Riot Game ")?.strip_suffix(".live")?;
            Some(Listed { code, name: &a.name, folder: &a.folder })
        })
    }

    /// Whether somebody has this app of the Store.
    pub fn has_package(&self, family: &str) -> bool {
        self.people.iter().any(|p| p.folder.join("AppData").join("Local").join("Packages").join(family).is_dir())
    }
}

impl App {
    /// Entries can outlive what they are about.
    fn is_there(&self) -> bool {
        self.folder.as_os_str().is_empty() || (is_here(&self.folder) && self.folder.is_dir())
    }

    /// The name that Battle.net removes it by.
    fn uid(&self) -> Option<&str> {
        self.remove.split_once("--uid=")?.1.split([' ', '"']).next().filter(|uid| !uid.is_empty())
    }
}

fn epic(folder: &Path) -> Vec<EpicGame> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
    let games = files.filter(|f| f.extension().is_some_and(|e| e == "item"));
    let mut games: Vec<EpicGame> = games.filter_map(|f| serde_json::from_slice(&fs::read(f).ok()?).ok()).collect();
    // The list also has the tools for making games, and add-ons, which belong to the main game.
    games.retain(|g| {
        let main = g.main_game_app_name.is_empty() || g.main_game_app_name == g.app_name;
        let folder = Path::new(&g.install_location);
        !g.incomplete && main && g.app_categories.iter().any(|c| c == "games") && is_here(folder) && folder.is_dir()
    });
    games.sort_by(|a, b| a.app_name.cmp(&b.app_name));
    games
}

/// Launchers write paths with either kind of slash, and some put them in quotes.
fn path(text: &str) -> PathBuf {
    let text = text.trim().trim_matches('"');
    if cfg!(windows) { text.replace('/', "\\").into() } else { text.into() }
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

/// On a drive of this PC. A service has no business on other computers, and could hang there.
pub fn is_here(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
        Some(Component::RootDir) => !cfg!(windows),
        _ => false,
    }
}

pub use platform::people;

#[cfg(windows)]
mod platform {
    use std::path::PathBuf;

    use windows_registry::{Key, LOCAL_MACHINE, USERS};

    use super::{path, App, Install, Person, Registry};

    /// Everybody whose settings Windows has open, which is everybody who is signed in.
    pub fn people() -> Vec<Person> {
        let Ok(profiles) = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList") else { return Vec::new() };
        let sids = USERS.open("").and_then(|users| users.keys().map(Iterator::collect::<Vec<_>>)).unwrap_or_default();
        let sids = sids.into_iter().filter(|sid| (sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-")) && !sid.ends_with("_Classes"));
        sids.filter_map(|sid| {
            let folder = profiles.open(&sid).and_then(|p| p.get_string("ProfileImagePath")).ok()?;
            Some(Person { sid, folder: folder.into() })
        })
        .collect()
    }

    fn text(key: &Key, value: &str) -> String {
        key.get_string(value).unwrap_or_default()
    }

    /// Every key below this one, by its name.
    fn below(root: &Key, name: &str) -> Vec<(String, Key)> {
        let Ok(list) = root.open(name) else { return Vec::new() };
        let Ok(keys) = list.keys() else { return Vec::new() };
        keys.filter_map(|key| Some((key.clone(), list.open(&key).ok()?))).collect()
    }

    pub fn registry(people: &[Person]) -> Registry {
        let own = |person: &Person, name: &str| format!(r"{}\{name}", person.sid);
        let steam_of = |root: &Key, name: &str, value: &str| root.open(name).and_then(|key| key.get_string(value)).ok().map(|text| path(&text));
        let mut steam: Vec<PathBuf> = people.iter().filter_map(|p| steam_of(USERS, &own(p, r"Software\Valve\Steam"), "SteamPath")).collect();
        steam.extend(steam_of(LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"));

        const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
        let mut apps = below(LOCAL_MACHINE, UNINSTALL);
        apps.extend(below(LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"));
        apps.extend(people.iter().flat_map(|p| below(USERS, &own(p, UNINSTALL))));
        let apps: Vec<App> = apps
            .into_iter()
            .map(|(key, app)| App { name: text(&app, "DisplayName"), remove: text(&app, "UninstallString"), folder: path(&text(&app, "InstallLocation")), key })
            .collect();

        let mut installs = Vec::new();
        for (id, game) in below(LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\GOG.com\Games") {
            if text(&game, "dependsOn").is_empty() {
                installs.push(Install { id: format!("gog-{id}"), name: text(&game, "gameName"), folder: path(&text(&game, "path")), start: path(&text(&game, "exe")) });
            }
        }
        for (id, game) in below(LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs") {
            let folder = path(&text(&game, "InstallDir"));
            let listed = apps.iter().find(|a| a.key == format!("Uplay Install {id}")).map(|a| a.name.clone());
            let name = listed.or_else(|| Some(folder.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
            installs.push(Install { start: format!("uplay://launch/{id}/0").into(), id: format!("ubisoft-{id}"), name, folder });
        }
        for list in [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games"] {
            for (id, game) in below(LOCAL_MACHINE, list) {
                let name = Some(text(&game, "DisplayName")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
                installs.push(Install { id: format!("ea-{id}"), name, folder: path(&text(&game, "Install Dir")), start: PathBuf::new() });
            }
        }
        Registry { steam, apps, installs }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Person, Registry};

    pub fn people() -> Vec<Person> {
        std::env::var_os("HOME").map(|home| Person { sid: "me".into(), folder: home.into() }).into_iter().collect()
    }

    pub fn registry(_: &[Person]) -> Registry {
        Registry::default()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder that is gone when the test is over, with these files in it.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn with(name: &str, files: &[(&str, &str)]) -> Self {
            let folder = Self(std::env::temp_dir().join(format!("pcbang-{name}-{}", std::process::id())));
            fs::create_dir_all(&folder.0).unwrap();
            for (file, text) in files {
                let file = folder.0.join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            folder
        }

        /// The PC that has `programs` and `data` from this folder, and in its list of apps these: the key, the
        /// name, the name that Battle.net removes it by, and the folder. Its only person is in `person`.
        pub fn pc(&self, apps: &[(&str, &str, &str, &str)]) -> Pc {
            self.pc_with(apps, &[])
        }

        pub fn pc_with(&self, apps: &[(&str, &str, &str, &str)], installs: &[(&str, &str, &str, &str)]) -> Pc {
            let apps = apps.iter().map(|(key, name, uid, folder)| App {
                key: (*key).into(),
                name: (*name).into(),
                remove: if uid.is_empty() { String::new() } else { uninstaller(uid, name) },
                folder: if folder.is_empty() { PathBuf::new() } else { self.0.join(folder) },
            });
            let installs = installs.iter().map(|(id, name, folder, start)| Install { id: (*id).into(), name: (*name).into(), folder: self.0.join(folder), start: start.into() });
            let registry = Registry { steam: Vec::new(), apps: apps.collect(), installs: installs.collect() };
            let person = Person { sid: "S-1-5-21-1".into(), folder: self.0.join("person") };
            Pc::new(&self.0.join("programs"), &self.0.join("data"), vec![person], registry, None)
        }
    }

    impl Pc {
        pub fn tell(&mut self, steam: u32, kind: Kind) {
            self.kinds.insert(steam, kind);
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn uninstaller(uid: &str, name: &str) -> String {
        format!("\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=enUS --uid={uid} --displayname=\"{name}\"")
    }

    #[test]
    fn launchers_are_found_wherever_they_say_they_are() {
        let folder = Folder::with("launchers", &[("d/Steam/steam.exe", ""), ("d/Riot/RiotClientServices.exe", ""), ("d/Battle.net/Battle.net.exe", "")]);
        let d = folder.0.join("d");
        fs::create_dir_all(folder.0.join("data/Riot Games")).unwrap();
        let list = serde_json::json!({ "rc_default": d.join("gone.exe"), "rc_live": d.join("Riot/RiotClientServices.exe") });
        fs::write(folder.0.join("data/Riot Games/RiotClientInstalls.json"), list.to_string()).unwrap();
        let entry = |name: &str, uid: &str, folder: &str| App { name: name.into(), remove: uninstaller(uid, name), folder: d.join(folder), ..App::default() };
        let apps = vec![entry("Battle.net", "battle.net", "Battle.net"), entry("StarCraft", "s1", "gone"), entry("Overwatch", "prometheus", "")];
        let registry = Registry { steam: vec![d.join("gone"), d.join("Steam")], apps, ..Registry::default() };
        let pc = Pc::new(&folder.0.join("programs"), &folder.0.join("data"), Vec::new(), registry, None);
        assert!(pc.steam.is_file() && pc.battle_net.is_file() && pc.riot.is_file());
        assert_eq!(pc.battle_net_games().map(|g| (g.code, g.name)).collect::<Vec<_>>(), [("prometheus", "Overwatch")], "StarCraft is gone");
    }

    #[test]
    fn everybody_may_have_a_steam_of_their_own() {
        use crate::steam::tests::manifest;
        let (portal, half) = (manifest(620, "Portal 2", "Portal 2", 4), manifest(70, "Half-Life", "Half-Life", 4));
        let folder = Folder::with("steams", &[
            ("programs/Steam/steam.exe", ""), ("programs/Steam/steamapps/appmanifest_620.acf", &portal),
            ("other/Steam/steam.exe", ""), ("other/Steam/steamapps/appmanifest_70.acf", &half), ("other/Steam/steamapps/appmanifest_620.acf", &portal),
        ]);
        let registry = Registry { steam: vec![folder.0.join("other/Steam"), folder.0.join("programs/Steam")], ..Registry::default() };
        let pc = Pc::new(&folder.0.join("programs"), &folder.0.join("data"), Vec::new(), registry, None);
        assert_eq!(pc.steam_apps.iter().map(|a| a.number).collect::<Vec<_>>(), [70, 620, 620], "the same game in two places");
    }

    #[test]
    fn games_of_riot_are_in_the_list_of_apps() {
        let folder = Folder::with("riot", &[("VALORANT/live/x", "")]);
        let pc = folder.pc(&[("Riot Game valorant.live", "VALORANT", "", "VALORANT/live"), ("Riot Game league_of_legends.live", "League of Legends", "", "gone")]);
        assert_eq!(pc.riot_games().map(|g| (g.code, g.name)).collect::<Vec<_>>(), [("valorant", "VALORANT")]);
        assert!(!pc.steam.exists() && !pc.battle_net.exists());
    }

    #[test]
    fn games_of_epic() {
        let folder = Folder::with("epic", &[("games/NuclearThrone/x", "")]);
        let place = folder.0.join("games/NuclearThrone");
        let item = |name: &str, main: &str, categories: &[&str], incomplete: bool| {
            serde_json::json!({
                "FormatVersion": 0, "AppName": name, "MainGameAppName": main, "DisplayName": "Nuclear Throne", "InstallLocation": place,
                "CatalogNamespace": "ns", "CatalogItemId": "id", "AppCategories": categories, "bIsIncompleteInstall": incomplete, "InstallSize": 1,
            })
        };
        let manifests = folder.0.join("data/Epic/EpicGamesLauncher/Data/Manifests");
        fs::create_dir_all(&manifests).unwrap();
        for (file, item) in [
            ("1.item", item("Turaco", "Turaco", &["public", "games", "applications"], false)),
            ("2.item", item("TuracoSkins", "Turaco", &["public", "games", "addons"], false)),
            ("3.item", item("UE_5.6", "", &["engines"], false)),
            ("4.item", item("Half", "", &["games"], true)),
        ] {
            fs::write(manifests.join(file), item.to_string()).unwrap();
        }
        fs::write(manifests.join("5.item"), "{").unwrap();
        assert_eq!(folder.pc(&[]).epic.iter().map(|g| g.app_name.as_str()).collect::<Vec<_>>(), ["Turaco"]);
    }

    #[test]
    fn paths_as_launchers_write_them() {
        let steam = path("\"c:/program files (x86)/steam\" ");
        assert_eq!(steam, PathBuf::from(if cfg!(windows) { r"c:\program files (x86)\steam" } else { "c:/program files (x86)/steam" }));
    }

    #[test]
    fn only_drives_of_this_pc() {
        assert!(!is_here(Path::new("relative/x")) && !is_here(Path::new("")));
        if cfg!(windows) {
            assert!(is_here(Path::new(r"C:\Games")) && is_here(Path::new(r"\\?\D:\Games")));
            assert!(!is_here(Path::new(r"\\elsewhere\share\Games")) && !is_here(Path::new(r"\\.\pipe\x")) && !is_here(Path::new(r"\Games")));
        } else {
            assert!(is_here(Path::new("/games")));
        }
    }
}
