//! What this PC has, as Windows and the launchers of games have written it down there.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::steam::{self, Kind, SteamApp};

pub struct Pc {
    pub steam: PathBuf,
    pub battle_net: PathBuf,
    pub riot: PathBuf,
    pub steam_apps: Vec<SteamApp>,
    pub epic: Vec<EpicGame>,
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

impl Pc {
    /// `before`: what the last look found out, which spares reading Steam's largest file every time.
    pub fn look(before: Option<&Self>) -> Self {
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
        Self::new(&folder("ProgramFiles(x86)"), &folder("ProgramData"), steam_folder(), apps(), before)
    }

    /// Launchers can be anywhere. Without a word about where, they are where they usually go.
    fn new(programs: &Path, data: &Path, steam: Option<PathBuf>, apps: Vec<App>, before: Option<&Self>) -> Self {
        let steam = steam.filter(|folder| folder.is_dir()).unwrap_or_else(|| programs.join("Steam"));
        let battle_net = apps.iter().find(|a| a.uid() == Some("battle.net") && a.is_there()).map(|a| a.folder.clone());
        let riot = fs::read(data.join("Riot Games").join("RiotClientInstalls.json")).ok();
        let riot = riot.and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok());
        let riot = riot.and_then(|list| ["rc_default", "rc_live"].iter().filter_map(|k| Some(path(list.get(k)?.as_str()?))).find(|p| p.is_file()));
        let steam_apps = steam::apps(&steam);
        let mut kinds = before.map(|pc| pc.kinds.clone()).unwrap_or_default();
        let new: Vec<u32> = steam_apps.iter().map(|a| a.number).filter(|n| !kinds.contains_key(n)).collect();
        kinds.extend(steam::kinds(&steam, &new));
        Self {
            battle_net: battle_net.unwrap_or_else(|| programs.join("Battle.net")).join("Battle.net.exe"),
            riot: riot.unwrap_or_else(|| path("C:/Riot Games/Riot Client/RiotClientServices.exe")),
            epic: epic(&data.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")),
            steam: steam.join("steam.exe"),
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
}

impl App {
    /// Entries can outlive what they are about.
    fn is_there(&self) -> bool {
        self.folder.as_os_str().is_empty() || self.folder.is_dir()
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
        !g.incomplete && main && g.app_categories.iter().any(|c| c == "games") && Path::new(&g.install_location).is_dir()
    });
    games.sort_by(|a, b| a.app_name.cmp(&b.app_name));
    games
}

/// Launchers write paths with either kind of slash, and some put them in quotes.
fn path(text: &str) -> PathBuf {
    let text = text.trim().trim_matches('"');
    if cfg!(windows) { text.replace('/', "\\").into() } else { text.into() }
}

#[cfg(windows)]
fn steam_folder() -> Option<PathBuf> {
    windows_registry::CURRENT_USER.open(r"Software\Valve\Steam").and_then(|key| key.get_string("SteamPath")).ok().map(|text| path(&text))
}

#[cfg(windows)]
fn apps() -> Vec<App> {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

    let mut apps = Vec::new();
    for (root, list) in [
        (LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        (LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Ok(list) = root.open(list) else { continue };
        for key in list.keys().into_iter().flatten() {
            let Ok(app) = list.open(&key) else { continue };
            let text = |value| app.get_string(value).unwrap_or_default();
            apps.push(App { name: text("DisplayName"), remove: text("UninstallString"), folder: path(&text("InstallLocation")), key });
        }
    }
    apps
}

#[cfg(not(windows))]
fn steam_folder() -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
fn apps() -> Vec<App> {
    Vec::new()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder that is gone when the test is over, with these files in it.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn with(name: &str, files: &[(&str, &str)]) -> Self {
            let folder = Self(std::env::temp_dir().join(format!("pcbang-{name}-{}", std::process::id())));
            for (file, text) in files {
                let file = folder.0.join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            folder
        }

        /// The PC that has `programs` and `data` from this folder, and in its list of apps these: the key, the
        /// name, the name that Battle.net removes it by, and the folder.
        pub fn pc(&self, apps: &[(&str, &str, &str, &str)]) -> Pc {
            let apps = apps.iter().map(|(key, name, uid, folder)| App {
                key: (*key).into(),
                name: (*name).into(),
                remove: if uid.is_empty() { String::new() } else { uninstaller(uid, name) },
                folder: if folder.is_empty() { PathBuf::new() } else { self.0.join(folder) },
            });
            Pc::new(&self.0.join("programs"), &self.0.join("data"), None, apps.collect(), None)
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
        let pc = Pc::new(&folder.0.join("programs"), &folder.0.join("data"), Some(d.join("Steam")), apps, None);
        assert!(pc.steam.is_file() && pc.battle_net.is_file() && pc.riot.is_file());
        assert_eq!(pc.battle_net_games().map(|g| (g.code, g.name)).collect::<Vec<_>>(), [("prometheus", "Overwatch")], "StarCraft is gone");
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
}
