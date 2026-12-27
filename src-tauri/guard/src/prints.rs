//! Fingerprints: the files next to a program that only games have. They find those that no launcher knows of, such
//! as a copy on a USB stick or under another name.

use std::fs;
use std::path::Path;

/// Parts that games are made with, and that ordinary programs have no use for. Compared without upper case.
const ENGINES: [&str; 10] = [
    "unityplayer.dll", "gameassembly.dll", "binkw32.dll", "binkw64.dll", "bink2w64.dll", "monogame.framework.dll", "microsoft.xna.framework.dll", "fna.dll",
    "love.dll", "data.win",
];
/// Parts of the stores that games come from. Their own launchers may have them too.
const STORES: [&str; 9] = [
    "steam_api.dll", "steam_api64.dll", "galaxy.dll", "galaxy64.dll", "galaxypeer64.dll", "microsoftgame.config", "xboxservices.config", "uplay_r1_loader64.dll",
    "upc_r2_loader64.dll",
];
const BEGIN: [&str; 3] = ["eossdk-win", "oo2core_", "goggame-"];
/// Watch for cheats, and tell stories.
const FOLDERS: [&str; 3] = ["easyanticheat", "battleye", "renpy"];
/// All kinds of things end up in these, so what lies there says nothing about a program next to it.
const SHARED: [&str; 4] = ["downloads", "desktop", "documents", "temp"];

/// Whether this program is a game, judging by where it is and what is there with it. Launchers have some of the same
/// files, so whoever asks has to know those.
pub fn is_game(program: &Path) -> bool {
    let Some(file) = program.file_name().map(|f| f.to_string_lossy().to_lowercase()) else { return false };
    if ["-win64-shipping.exe", "-win32-shipping.exe", "-wingdk-shipping.exe", "-winstore-shipping.exe"].iter().any(|end| file.ends_with(end)) {
        return true; // Unreal
    }
    let Some(folder) = program.parent() else { return false };
    if has_engine(program) {
        return true;
    }
    if is_shared(folder) {
        return false;
    }
    let part = |name: &str| STORES.contains(&name) || FOLDERS.contains(&name) || BEGIN.iter().any(|begin| name.starts_with(begin));
    if names(folder).any(|name| part(&name)) {
        return true;
    }
    // The larger ones keep their program some folders down, and what tells about it at the top.
    let above = || folder.ancestors().skip(1).take(2).filter(|f| f.parent().is_some()).flat_map(names).any(|name| name.starts_with("goggame-") || name == "microsoftgame.config");
    rpg_maker(folder) || above()
}

/// Whether it is made with a game engine. No launcher is, so this also tells a game that only has the name of one.
pub fn has_engine(program: &Path) -> bool {
    let (Some(stem), Some(folder)) = (program.file_stem().map(|s| s.to_string_lossy().to_lowercase()), program.parent()) else { return false };
    let (pack, data, shared) = (format!("{stem}.pck"), format!("{stem}_data"), is_shared(folder));
    names(folder).any(|name| name == pack || name == data || (!shared && ENGINES.contains(&name.as_str())))
}

fn is_shared(folder: &Path) -> bool {
    folder.parent().is_none() || folder.file_name().is_some_and(|name| SHARED.contains(&name.to_string_lossy().to_lowercase().as_str()))
}

fn names(folder: &Path) -> impl Iterator<Item = String> {
    fs::read_dir(folder).into_iter().flatten().flatten().take(5000).map(|entry| entry.file_name().to_string_lossy().to_lowercase())
}

/// It makes games out of web pages.
fn rpg_maker(folder: &Path) -> bool {
    ["www/js/rpg_managers.js", "js/rpg_managers.js", "js/rmmz_managers.js", "Game.rgss3a", "Game.rgss2a", "Game.rgssad"].iter().any(|file| folder.join(file).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    #[test]
    fn games_give_themselves_away() {
        for (name, files) in [
            ("unity", &["Odd.exe", "UnityPlayer.dll"][..]),
            ("unity-data", &["Odd.exe", "Odd_Data/globalgamemanagers"]),
            ("steam", &["Odd.exe", "Steam_API64.dll"]),
            ("godot", &["Odd.exe", "odd.pck"]),
            ("epic", &["Odd.exe", "EOSSDK-Win64-Shipping.dll"]),
            ("gog", &["bin/x64/Odd.exe", "goggame-1207658924.info"]),
            ("xbox", &["Odd.exe", "MicrosoftGame.config"]),
            ("renpy", &["Odd.exe", "renpy/ast.py"]),
            ("mz", &["Odd.exe", "js/rmmz_managers.js"]),
            ("unreal", &["Odd/Binaries/Win64/Odd-Win64-Shipping.exe"]),
        ] {
            let files: Vec<_> = files.iter().map(|f| (*f, "")).collect();
            let folder = Folder::with(&format!("print-{name}"), &files);
            assert!(is_game(&folder.0.join(files[0].0)), "{name}");
        }
    }

    #[test]
    fn other_programs_do_not() {
        let files = [
            ("Writer/writer.exe", ""), ("Writer/SDL2.dll", ""), ("Writer/d3dcompiler_47.dll", ""), ("Writer/resources.pak", ""), ("Writer/other.pck", ""),
        ];
        let folder = Folder::with("print-none", &files);
        for program in ["Writer/writer.exe", "nowhere/x.exe"] {
            assert!(!is_game(&folder.0.join(program)), "{program}");
        }
        assert!(!is_game(Path::new("")) && !is_game(Path::new("/")));
        let folder = Folder::with("print-shared", &[("Downloads/report.exe", ""), ("Downloads/UnityPlayer.dll", ""), ("Downloads/Odd.exe", ""), ("Downloads/Odd_Data/x", "")]);
        assert!(!is_game(&folder.0.join("Downloads/report.exe")), "somebody has unpacked a game right into this folder");
        assert!(is_game(&folder.0.join("Downloads/Odd.exe")));
    }
}
