//! Finds and starts games by id. Which ones there are comes from `games.json` on this PC and never from
//! the network, so whoever can fake the server still cannot run a program of their choice here.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::pc::Pc;

#[derive(Deserialize)]
struct Game {
    id: String,
    #[serde(flatten)]
    source: Source,
}

/// How a game is started, and with that how to tell whether this PC has it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Source {
    /// The number in the address of its page in the Steam store. 0 is Steam itself.
    Steam { steam: u32 },
    /// The name that Battle.net starts it by, and the one for removing it. Battle.net does not list all
    /// of its games for removal, so without that name it is enough that Battle.net is there.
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

impl Source {
    /// The program to start and what to tell it, if this PC has the game.
    fn on(&self, pc: &Pc) -> Option<(PathBuf, String)> {
        let (there, program, args) = match self {
            Self::Steam { steam: 0 } => (true, pc.steam.clone(), String::new()),
            Self::Steam { steam } => (pc.has_steam_game(*steam), pc.steam.clone(), format!("-applaunch {steam}")),
            Self::BattleNet { battlenet, uid } => {
                (uid.as_ref().is_none_or(|uid| pc.has_battle_net_game(uid)), pc.battle_net.clone(), format!("--exec=\"launch {battlenet}\""))
            }
            Self::Riot { riot } => (pc.has_riot_game(riot), pc.riot.clone(), format!("--launch-product={riot} --launch-patchline=live")),
            Self::File { path, args } => (true, expand(path).into(), expand(args)),
        };
        (there && program.is_file()).then_some((program, args))
    }
}

#[derive(Default)]
pub struct Games(Vec<Game>);

impl Games {
    /// The first of these files that exists wins.
    pub fn load(files: &[PathBuf]) -> Self {
        let Some(file) = files.iter().find(|f| f.exists()) else { return Self::default() };
        let list = std::fs::read(file).map_err(|e| e.to_string()).and_then(|text| {
            // Notepad may put a byte order mark in front.
            serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)).map_err(|e| e.to_string())
        });
        list.map(Self).unwrap_or_else(|problem| {
            eprintln!("{}: {problem}", file.display());
            Self::default()
        })
    }

    pub fn installed(&self) -> Vec<String> {
        self.installed_on(&Pc::look())
    }

    fn installed_on(&self, pc: &Pc) -> Vec<String> {
        self.0.iter().filter(|g| g.source.on(pc).is_some()).map(|g| g.id.clone()).collect()
    }

    /// A game may be listed more than once, for the places it can come from. The first that this PC has
    /// is started.
    pub fn launch(&self, id: &str) -> Result<(), &'static str> {
        let pc = Pc::look();
        let (program, args) = self.0.iter().filter(|g| g.id == id).find_map(|g| g.source.on(&pc)).ok_or("not_here")?;
        start(&program, &args).then_some(()).ok_or("launch_failed")
    }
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
/// then on it has nothing to do with this app, and stays open when the app is closed.
#[cfg(windows)]
fn start(program: &Path, args: &str) -> bool {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

    let file = HSTRING::from(program);
    let folder = HSTRING::from(program.parent().unwrap_or(program));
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
    fn the_file_that_ships_starts_what_is_there() {
        let shipped = Games::load(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("games.json")]);
        let overwatch = |pc: &Pc| shipped.0.iter().filter(|g| g.id == "overwatch").find_map(|g| g.source.on(pc));
        let steam = [("programs/Steam/steam.exe", ""), ("programs/Steam/steamapps/appmanifest_2357570.acf", "")];
        let battle_net = [("programs/Battle.net/Battle.net.exe", "")];

        let pc = Folder::with("shipped-battle-net", &battle_net);
        let (program, args) = overwatch(&pc.pc()).unwrap();
        assert!(program.ends_with("Battle.net.exe") && args == "--exec=\"launch Pro\"");
        assert!(!shipped.installed_on(&pc.pc()).contains(&"starcraft".into()), "Battle.net alone does not make a StarCraft");

        let pc = Folder::with("shipped-both", &[&steam[..], &battle_net].concat());
        let (program, args) = overwatch(&pc.pc()).unwrap();
        assert!(program.ends_with("steam.exe") && args == "-applaunch 2357570");
        assert!(shipped.installed_on(&pc.pc()).contains(&"steam".into()));

        assert!(overwatch(&Folder::with("shipped-nothing", &[]).pc()).is_none());
    }

    #[test]
    fn first_file_wins_and_damage_is_survived() {
        let folder = Folder::with("games", &[("shipped.json", r#"[{"id":"a","path":"/a"}]"#)]);
        let (own, shipped) = (folder.0.join("own.json"), folder.0.join("shipped.json"));
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).0[0].id, "a");
        std::fs::write(&own, "\u{feff}[{\"id\":\"b\",\"path\":\"/b\",\"args\":\"-x\"}]").unwrap();
        assert_eq!(Games::load(&[own.clone(), shipped.clone()]).0[0].id, "b");
        std::fs::write(&own, "[{").unwrap();
        assert!(Games::load(&[own, shipped]).0.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn starts_known_games_only() {
        let list = r#"[{"id":"true","path":"/no/such"},{"id":"true","path":"/usr/bin/true","args":"-x"},{"id":"gone","path":"/no/such"}]"#;
        let games = Games(serde_json::from_str(list).unwrap());
        assert_eq!(games.installed(), ["true"]);
        assert_eq!(games.launch("/bin/sh"), Err("not_here"));
        assert_eq!(games.launch("gone"), Err("not_here"));
        assert_eq!(games.launch("true"), Ok(()));
    }
}
