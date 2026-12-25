//! What this PC has, as Windows and the launchers of games have written it down there.

use std::fs;
use std::path::{Path, PathBuf};

pub struct Pc {
    pub steam: PathBuf,
    pub battle_net: PathBuf,
    pub riot: PathBuf,
    /// Steam spreads its games over the drives of a PC.
    libraries: Vec<PathBuf>,
    apps: Vec<App>,
}

/// From the list of apps that can be removed.
#[derive(Default)]
struct App {
    name: String,
    remove: String,
    folder: PathBuf,
}

impl Pc {
    pub fn look() -> Self {
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
        Self::new(&folder("ProgramFiles(x86)"), &folder("ProgramData"), steam_folder(), apps())
    }

    /// Launchers can be anywhere. Without a word about where, they are where they usually go.
    fn new(programs: &Path, data: &Path, steam: Option<PathBuf>, apps: Vec<App>) -> Self {
        let steam = steam.filter(|folder| folder.is_dir()).unwrap_or_else(|| programs.join("Steam"));
        let battle_net = apps.iter().find(|a| a.remove.contains("--uid=battle.net") && a.is_there()).map(|a| a.folder.clone());
        let riot = fs::read(data.join("Riot Games").join("RiotClientInstalls.json")).ok();
        let riot = riot.and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok());
        let riot = riot.and_then(|list| ["rc_default", "rc_live"].iter().filter_map(|k| Some(path(list.get(k)?.as_str()?))).find(|p| p.is_file()));
        Self {
            battle_net: battle_net.unwrap_or_else(|| programs.join("Battle.net")).join("Battle.net.exe"),
            riot: riot.unwrap_or_else(|| path("C:/Riot Games/Riot Client/RiotClientServices.exe")),
            libraries: libraries(&steam),
            steam: steam.join("steam.exe"),
            apps,
        }
    }

    pub fn has_steam_game(&self, number: u32) -> bool {
        self.libraries.iter().any(|folder| folder.join("steamapps").join(format!("appmanifest_{number}.acf")).is_file())
    }

    pub fn has_battle_net_game(&self, uid: &str) -> bool {
        self.apps.iter().any(|a| a.remove.contains(&format!("--uid={uid}")) && a.is_there())
    }

    pub fn has_riot_game(&self, product: &str) -> bool {
        self.apps.iter().any(|a| a.name == format!("Riot Game {product}.live") && a.is_there())
    }
}

impl App {
    /// Entries can outlive what they are about.
    fn is_there(&self) -> bool {
        self.folder.as_os_str().is_empty() || self.folder.is_dir()
    }
}

/// The list is made of lines such as `"path" "D:\\Games"`.
fn libraries(steam: &Path) -> Vec<PathBuf> {
    let list = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let others = list.lines().filter_map(|line| match line.split('"').collect::<Vec<_>>()[..] {
        [_, "path", _, folder, _] => Some(PathBuf::from(folder.replace(r"\\", r"\"))),
        _ => None,
    });
    std::iter::once(steam.to_owned()).chain(others).collect()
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
        for name in list.keys().into_iter().flatten() {
            let Ok(app) = list.open(&name) else { continue };
            let text = |value| app.get_string(value).unwrap_or_default();
            apps.push(App { remove: text("UninstallString"), folder: path(&text("InstallLocation")), name });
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

        pub fn pc(&self) -> Pc {
            Pc::new(&self.0.join("programs"), &self.0.join("data"), None, Vec::new())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn games_of_steam_are_found_on_every_drive() {
        let folder = Folder::with("steam", &[("elsewhere/steamapps/appmanifest_730.acf", ""), ("programs/Steam/steamapps/appmanifest_10.acf", "")]);
        let elsewhere = folder.0.join("elsewhere").display().to_string().replace('\\', r"\\");
        let list = format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{elsewhere}\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"578080\"\t\t\"1\"\n\t\t}}\n\t}}\n}}\n");
        fs::write(folder.0.join("programs/Steam/steamapps/libraryfolders.vdf"), list).unwrap();
        let pc = folder.pc();
        assert!(pc.has_steam_game(730) && pc.has_steam_game(10) && !pc.has_steam_game(578080) && !pc.has_steam_game(1));
    }

    #[test]
    fn launchers_are_found_wherever_they_say_they_are() {
        let folder = Folder::with("launchers", &[("d/Steam/steam.exe", ""), ("d/Riot/RiotClientServices.exe", ""), ("d/Battle.net/Battle.net.exe", "")]);
        let d = folder.0.join("d");
        fs::create_dir_all(folder.0.join("data/Riot Games")).unwrap();
        let list = serde_json::json!({ "rc_default": d.join("gone.exe"), "rc_live": d.join("Riot/RiotClientServices.exe") });
        fs::write(folder.0.join("data/Riot Games/RiotClientInstalls.json"), list.to_string()).unwrap();
        let entry = |name: &str, uid: &str, folder: &str| App {
            name: name.into(),
            remove: format!("\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=enUS --uid={uid} --displayname=\"{name}\""),
            folder: d.join(folder),
        };
        let apps = vec![entry("Battle.net", "battle.net", "Battle.net"), entry("StarCraft", "s1", "gone"), entry("Overwatch", "prometheus", "")];
        let pc = Pc::new(&folder.0.join("programs"), &folder.0.join("data"), Some(d.join("Steam")), apps);
        assert!(pc.steam.is_file() && pc.battle_net.is_file() && pc.riot.is_file());
        assert!(pc.has_battle_net_game("prometheus") && !pc.has_battle_net_game("s1") && !pc.has_battle_net_game("fenris"));
    }

    #[test]
    fn games_of_riot_are_in_the_list_of_apps() {
        let valorant = App { name: "Riot Game valorant.live".into(), ..App::default() };
        let pc = Pc::new(Path::new("nowhere"), Path::new("nowhere"), None, vec![valorant]);
        assert!(pc.has_riot_game("valorant") && !pc.has_riot_game("league_of_legends"));
        assert!(!pc.steam.exists() && !pc.battle_net.exists());
    }

    #[test]
    fn paths_as_launchers_write_them() {
        let steam = path("\"c:/program files (x86)/steam\" ");
        assert_eq!(steam, PathBuf::from(if cfg!(windows) { r"c:\program files (x86)\steam" } else { "c:/program files (x86)/steam" }));
    }
}
