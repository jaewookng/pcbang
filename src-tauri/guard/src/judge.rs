//! Tells which of the programs that run are games. An adult's word counts first, then what the launchers say, then the
//! names of well-known games, and in the end what lies next to a program.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::games::{self, Found, Games};
use crate::pc::is_here;
use crate::plan::Own;
use crate::prints;
use crate::programs::{product, Program};

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub id: String,
    pub name: String,
}

/// Next to these there is nothing to find. They run all the time, and are games to nobody.
const LAUNCHERS: [&str; 34] = [
    "steam.exe", "steamwebhelper.exe", "steamservice.exe", "steamerrorreporter.exe", "gameoverlayui.exe", "gameoverlayui64.exe", "epicgameslauncher.exe",
    "epicwebhelper.exe", "eosoverlayrenderer-win64-shipping.exe", "unrealcefsubprocess.exe", "battle.net.exe", "agent.exe", "riotclientservices.exe",
    "riotclientux.exe", "riotclientuxrender.exe", "riot client.exe", "galaxyclient.exe", "galaxyclient helper.exe", "galaxycommunication.exe", "upc.exe",
    "ubisoftconnect.exe", "uplaywebcore.exe", "eadesktop.exe", "ealauncher.exe", "eabackgroundservice.exe", "xboxpcapp.exe", "xboxapp.exe", "gamebar.exe",
    "gamebarftserver.exe", "hyp.exe", "launcher.exe", "robloxstudiobeta.exe", "nexon_launcher.exe", "minecraftlauncher.exe",
];
/// The rest of them, by where they live. Some keep games in a folder below.
const THEIR_PLACES: [&str; 9] = [
    r"\epic games\launcher\", r"\epic online services\", r"\ubisoft game launcher\", r"\gog galaxy\", r"\ea desktop\", r"\battle.net\", r"\riot client\", r"\hoyoplay\",
    r"\minecraft launcher\",
];
/// What games are made with.
const TOOLS: [&str; 7] = ["unity.exe", "unity hub.exe", "unrealeditor.exe", "ue4editor.exe", "fmod studio.exe", "godot.exe", "rpgmv.exe"];
/// What lies next to a program is looked at again after this long, because it may be about to be installed.
const FRESH: Duration = Duration::from_secs(600);

pub struct Judge {
    games: Arc<Games>,
    found: Arc<Vec<Found>>,
    own: Vec<Own>,
    windows: String,
    known: HashMap<(u32, String), Option<Game>>,
    prints: HashMap<PathBuf, (bool, Instant)>,
}

impl Judge {
    pub fn new(games: Arc<Games>) -> Self {
        let windows = std::env::var_os("windir").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
        Self { games, found: Arc::default(), own: Vec::new(), windows: games::plain(&windows) + "\\", known: HashMap::new(), prints: HashMap::new() }
    }

    /// The PC has other games by now.
    pub fn found(&mut self, found: Arc<Vec<Found>>) {
        if self.found != found {
            self.found = found;
            self.known.clear();
        }
    }

    /// An adult calls other programs games by now.
    pub fn own(&mut self, own: &[Own]) {
        if self.own != own {
            self.own = own.to_vec();
            self.known.clear();
        }
    }

    /// The games among these programs.
    pub fn games<'a>(&mut self, programs: &'a [Program]) -> Vec<(Game, &'a Program)> {
        self.known.retain(|(id, file), _| programs.iter().any(|p| p.id == *id && p.file == *file));
        self.prints.retain(|_, (_, at)| at.elapsed() < FRESH);
        let mut out = Vec::new();
        for program in programs {
            let key = (program.id, program.file.clone());
            let game = match self.known.get(&key) {
                Some(game) => game.clone(),
                None => {
                    let game = self.judge(program);
                    self.known.insert(key, game.clone());
                    game
                }
            };
            out.extend(game.map(|game| (game, program)));
        }
        out
    }

    fn judge(&mut self, program: &Program) -> Option<Game> {
        if program.session == 0 {
            return None; // Windows and its services
        }
        let file = program.file.to_lowercase();
        // Whoever renames a game still has the name in the file against them.
        let called = |name: &str| name.eq_ignore_ascii_case(&file) || (!program.born.is_empty() && name.eq_ignore_ascii_case(&program.born));
        if let Some(own) = self.own.iter().find(|o| called(&o.file)) {
            return Some(Game { id: id_of(&own.file), name: own.name.clone() });
        }
        if let Some(found) = self.found.iter().find(|f| f.is(program)) {
            return Some(Game { id: found.id.clone(), name: found.name.clone() });
        }
        let path = program.path.as_deref().map(games::plain).unwrap_or_default();
        let known = self.games.by_name(&file).or_else(|| self.games.by_name(&program.born));
        let launcher = LAUNCHERS.contains(&file.as_str()) || THEIR_PLACES.iter().any(|place| path.split_once(place).is_some_and(|(_, rest)| !rest.contains(r"games\")));
        if launcher && known.is_none() && !program.path.as_deref().is_some_and(|path| is_here(path) && prints::has_engine(path)) {
            return None;
        }
        if let Some((id, name)) = known {
            return Some(Game { id: id.into(), name: name.into() });
        }
        if is_minecraft(&program.command) {
            return Some(Game { id: "minecraft".into(), name: "Minecraft".into() });
        }
        if path.is_empty() || path.starts_with(&self.windows) || TOOLS.contains(&file.as_str()) || games::is_helper(&path) {
            return None;
        }
        // Steam has programs that are none, but use its parts all the same.
        if self.found.iter().any(|f| !f.game && f.has(program)) {
            return None;
        }
        if let Some((_, rest)) = path.split_once(r"\xboxgames\") {
            let folder = rest.split('\\').next().filter(|_| rest.contains('\\') && !rest.starts_with("gamesave"))?;
            // The path itself still has its capitals.
            let whole = program.path.as_ref()?.to_string_lossy().replace('/', "\\");
            let name = whole.split('\\').find(|part| part.to_lowercase() == folder).unwrap_or(folder).to_owned();
            return Some(Game { id: format!("xbox-{folder}"), name });
        }
        let place = program.path.clone()?;
        if !is_here(&place) {
            return None;
        }
        let game = self.prints.entry(place.clone()).or_insert_with(|| (prints::is_game(&place), Instant::now())).0;
        game.then(|| Game { id: id_of(&file), name: product(&place).unwrap_or_else(|| title(&program.file)) })
    }
}

/// What a game is called that only its file is known of. An adult can name the same file.
pub fn id_of(file: &str) -> String {
    format!("file:{}", file.to_lowercase())
}

/// `Odd Game` of `OddGame-Win64-Shipping.exe` would be nicer, but this is what there is.
pub fn title(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let end = stem.to_lowercase().find("-win").unwrap_or(stem.len());
    stem.get(..end).filter(|s| !s.is_empty()).unwrap_or(stem).to_owned()
}

/// It runs in Java, whoever starts it.
fn is_minecraft(command: &str) -> bool {
    let command = command.to_lowercase();
    ["net.minecraft", ".minecraft", "minecraft.jar", "cpw.mods", "net.fabricmc", "lunarclient", "badlion", "labymod"].iter().any(|sign| command.contains(sign))
        && !command.contains("gradle")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tests::{program, shipped};
    use crate::pc::tests::Folder;

    fn judge() -> Judge {
        Judge::new(Arc::new(shipped()))
    }

    fn ids(judge: &mut Judge, programs: &[Program]) -> Vec<(String, String)> {
        judge.games(programs).into_iter().map(|(game, _)| (game.id, game.name)).collect()
    }

    fn pair(id: &str, name: &str) -> (String, String) {
        (id.into(), name.into())
    }

    #[test]
    fn games_by_name_and_by_what_lies_next_to_them() {
        let files = ["Odd/OddGame.exe", "Odd/UnityPlayer.dll", "Odd/steam.exe", "Writer/writer.exe", "Odd/UnityCrashHandler64.exe", "Steam/steam.exe", "Steam/steam_api64.dll"];
        let folder = Folder::with("judge", &files.map(|file| (file, "")));
        let at = |path: &str, id: u32| Program { id, ..program(&folder.0.join(path).to_string_lossy()) };
        let programs = [
            at("Odd/OddGame.exe", 1), at("Odd/UnityCrashHandler64.exe", 2), at("Writer/writer.exe", 3),
            Program { id: 4, ..program(r"D:\Emulators\retroarch.exe") }, Program { id: 5, ..program(r"C:\Program Files (x86)\Steam\steam.exe") },
            Program { id: 6, ..program(r"C:\Windows\System32\notepad.exe") }, Program { id: 7, session: 0, ..program(r"D:\Emulators\retroarch.exe") },
            Program { id: 8, ..program(r"C:\XboxGames\Forza Horizon 5\Content\ForzaHorizon5.exe") },
            Program { id: 9, ..program(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe") },
            Program { id: 10, ..program(r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Extras\Overlay\Odd-Win64-Shipping.exe") },
            at("Steam/steam.exe", 11),
        ];
        let expected = [pair("file:oddgame.exe", "OddGame"), pair("retroarch", "RetroArch"), pair("xbox-forza horizon 5", "Forza Horizon 5")];
        assert_eq!(ids(&mut judge(), &programs), expected);
        // Under another name.
        let programs = [
            Program { id: 1, born: "retroarch.exe".into(), ..program(r"D:\School\homework.exe") }, at("Odd/steam.exe", 2),
            Program { id: 3, born: "pcsx2-qt.exe".into(), ..program(r"D:\School\steam.exe") }, Program { id: 4, born: "notes.exe".into(), ..program(r"D:\School\notes 2.exe") },
        ];
        assert_eq!(ids(&mut judge(), &programs), [pair("retroarch", "RetroArch"), pair("file:steam.exe", "steam"), pair("pcsx2", "PCSX2")]);
    }

    #[test]
    fn an_adults_word_counts_first() {
        let mut judge = judge();
        let writer = [program("/apps/Writer.exe")];
        assert_eq!(ids(&mut judge, &writer), []);
        judge.own(&[Own { file: "writer.exe".into(), name: "Typing race".into() }]);
        assert_eq!(ids(&mut judge, &writer), [pair("file:writer.exe", "Typing race")]);
        let renamed = [Program { id: 9, born: "writer.exe".into(), ..program("/apps/x.exe") }];
        assert_eq!(ids(&mut judge, &renamed), [pair("file:writer.exe", "Typing race")]);
        judge.own(&[]);
        assert_eq!(ids(&mut judge, &writer), []);
    }

    #[test]
    fn minecraft_runs_in_java() {
        let java = |id: u32, command: &str| Program { id, command: command.into(), ..program(r"C:\Java\bin\javaw.exe") };
        let programs = [
            java(1, r#""javaw.exe" -cp C:\Users\Min\AppData\Roaming\.minecraft\libraries\x.jar net.minecraft.client.main.Main"#),
            java(2, "javaw.exe -jar accounting.jar"),
        ];
        assert_eq!(ids(&mut judge(), &programs), [pair("minecraft", "Minecraft")]);
    }

    #[test]
    fn programs_from_steam_that_are_none() {
        use crate::steam::{tests::manifest, Kind};
        let files = [("programs/Steam/steam.exe", ""), ("programs/Steam/steamapps/common/wallpaper_engine/wallpaper32.exe", ""), ("programs/Steam/steamapps/common/wallpaper_engine/steam_api.dll", "")];
        let wallpaper = manifest(431_960, "Wallpaper Engine", "wallpaper_engine", 4);
        let folder = Folder::with("judge-steam", &[&files[..], &[("programs/Steam/steamapps/appmanifest_431960.acf", wallpaper.as_str())]].concat());
        let programs = [program(&folder.0.join(files[1].0).to_string_lossy())];
        let mut pc = folder.pc(&[]);
        let mut judge = judge();
        judge.found(Arc::new(shipped().on(&pc)));
        assert_eq!(ids(&mut judge, &programs), [pair("steam-431960", "Wallpaper Engine")], "Steam has not said what it is");
        pc.tell(431_960, Kind::Program);
        judge.found(Arc::new(shipped().on(&pc)));
        assert_eq!(ids(&mut judge, &programs), []);
    }

    #[test]
    fn titles() {
        assert_eq!(title("OddGame-Win64-Shipping.exe"), "OddGame");
        assert_eq!(title("odd.exe"), "odd");
        assert_eq!(title("odd"), "odd");
        assert_eq!(title("-win.exe"), "-win");
    }
}
