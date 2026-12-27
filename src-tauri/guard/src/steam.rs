//! What Steam has written down on this PC: which games there are, where, and what is a game at all. Steam also
//! has tools and other programs, which stay free to use.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::pc::is_here;

pub struct SteamApp {
    pub number: u32,
    pub name: String,
    pub folder: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Game,
    /// A program that is not a game, such as Wallpaper Engine.
    Program,
    /// Parts that nobody opens.
    Other,
}

/// All that is installed, on every drive.
pub fn apps(steam: &Path) -> Vec<SteamApp> {
    let mut apps: Vec<SteamApp> = Vec::new();
    for library in libraries(steam) {
        let library = library.join("steamapps");
        for file in fs::read_dir(&library).into_iter().flatten().flatten() {
            let name = file.file_name();
            let number = name.to_str().and_then(|n| n.strip_prefix("appmanifest_")?.strip_suffix(".acf")?.parse().ok());
            let Some(number) = number.filter(|n| apps.iter().all(|a| a.number != *n)) else { continue };
            let text = fs::read_to_string(file.path()).unwrap_or_default();
            // Bit 4 of the state: all of it has been downloaded once.
            if value(&text, "StateFlags").is_some_and(|flags| flags.parse::<u32>().is_ok_and(|f| f & 4 == 0)) {
                continue;
            }
            let folder = value(&text, "installdir").unwrap_or_default();
            apps.push(SteamApp { number, name: value(&text, "name").unwrap_or_default(), folder: library.join("common").join(folder) });
        }
    }
    apps.sort_by_key(|a| a.number);
    apps
}

/// Steam spreads its games over the drives of a PC. The list is made of lines such as `"path" "D:\\Games"`.
fn libraries(steam: &Path) -> Vec<PathBuf> {
    let list = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut all = vec![steam.to_owned()];
    all.extend(list.lines().filter_map(|line| line_value(line, "path")).map(PathBuf::from).filter(|library| is_here(library)));
    all
}

fn value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| line_value(line, key))
}

/// A line such as `"name" "Portal 2"`.
fn line_value(line: &str, key: &str) -> Option<String> {
    let value = line.trim().strip_prefix('"')?.strip_prefix(key)?.strip_prefix('"')?.trim_start().strip_prefix('"')?.strip_suffix('"')?;
    Some(value.replace("\\\"", "\"").replace(r"\\", r"\"))
}

/// What each of these is, as far as Steam says. It keeps that in a file of its own making, whose form changes
/// every few years: github.com/ValveResourceFormat/SteamAppInfo tells how. Whatever cannot be read is left out.
pub fn kinds(steam: &Path, wanted: &[u32]) -> HashMap<u32, Kind> {
    let cache = steam.join("appcache");
    let mut kinds = HashMap::new();
    if wanted.is_empty() {
        return kinds;
    }
    if let Ok(file) = File::open(cache.join("appinfo.vdf")) {
        let _ = one_file(&mut BufReader::new(file), wanted, &mut kinds);
    }
    for &number in wanted {
        if !kinds.contains_key(&number) {
            let part = fs::read(cache.join("appinfo").join(format!("appinfo_{:02x}.vdf", shard(number))));
            if let Some(kind) = part.ok().and_then(|part| in_shard(&part, number)) {
                kinds.insert(number, kind);
            }
        }
    }
    kinds
}

const V40: u32 = 0x0756_4428;
const V41: u32 = 0x0756_4429;
const V42: u32 = 0x0756_442A;

/// Up to late 2026 it was all one file, of which most is about other apps.
fn one_file(file: &mut (impl Read + Seek), wanted: &[u32], kinds: &mut HashMap<u32, Kind>) -> std::io::Result<()> {
    let version = u32_from(file)?;
    u32_from(file)?;
    let names = match version {
        V40 => None,
        V41 => {
            let mut offset = [0; 8];
            file.read_exact(&mut offset)?;
            let here = file.stream_position()?;
            file.seek(SeekFrom::Start(u64::from_le_bytes(offset)))?;
            u32_from(file)?;
            let mut names = Vec::new();
            file.take(1 << 26).read_to_end(&mut names)?;
            file.seek(SeekFrom::Start(here))?;
            Some(names)
        }
        _ => return Ok(()),
    };
    let names: Option<Vec<&[u8]>> = names.as_ref().map(|n| n.split(|b| *b == 0).collect());
    loop {
        let number = u32_from(file)?;
        if number == 0 {
            return Ok(());
        }
        let size = u32_from(file)?;
        if wanted.contains(&number) && size < 1 << 26 {
            let mut entry = vec![0; size as usize];
            file.read_exact(&mut entry)?;
            // Before the data: state, time, token, two hashes and the number of the change.
            if let Some(kind) = entry.get(4 + 4 + 8 + 20 + 4 + 20..).and_then(|data| kind_in(data, names.as_deref())) {
                kinds.insert(number, kind);
            }
        } else {
            file.seek(SeekFrom::Current(size.into()))?;
        }
    }
}

fn u32_from(file: &mut impl Read) -> std::io::Result<u32> {
    let mut bytes = [0; 4];
    file.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

/// The data is a tree. The kind is at `common`, `type`.
fn kind_in(mut data: &[u8], names: Option<&[&[u8]]>) -> Option<Kind> {
    let mut path: Vec<&[u8]> = Vec::new();
    loop {
        let what = take(&mut data, 1)?[0];
        if matches!(what, 0x08 | 0x0B) {
            path.pop()?;
            continue;
        }
        let name = match names {
            Some(names) => *names.get(number(&mut data)? as usize)?,
            None => text(&mut data)?,
        };
        match what {
            0x00 => path.push(name),
            0x01 => {
                let value = text(&mut data)?;
                if name.eq_ignore_ascii_case(b"type") && path.last().is_some_and(|p| p.eq_ignore_ascii_case(b"common")) {
                    return Some(match value.to_ascii_lowercase().as_slice() {
                        b"game" | b"demo" | b"beta" => Kind::Game,
                        b"application" => Kind::Program,
                        _ => Kind::Other,
                    });
                }
            }
            0x02..=0x04 | 0x06 => _ = take(&mut data, 4)?,
            0x07 | 0x0A => _ = take(&mut data, 8)?,
            _ => return None,
        }
    }
}

/// Since then there are 256 files, and this is the one for a number.
fn shard(number: u32) -> u32 {
    let mut h = number;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h & 0xFF
}

/// These have a list in front, which says the kind outright.
fn in_shard(mut file: &[u8], wanted: u32) -> Option<Kind> {
    if number(&mut file)? != V42 {
        return None;
    }
    take(&mut file, 4 * 3)?;
    let apps = number(&mut file)?;
    take(&mut file, 4 * 6)?;
    for _ in 0..apps {
        let app = number(&mut file)?;
        take(&mut file, 4 * 2)?;
        let size = number(&mut file)?;
        let mut entry = take(&mut file, size as usize)?;
        if app == wanted {
            take(&mut entry, 4 + 4 + 8 + 1 + 20)?;
            return Some(match number(&mut entry)? {
                1 | 8 => Kind::Game,
                2 => Kind::Program,
                _ => Kind::Other,
            });
        }
    }
    None
}

fn take<'a>(data: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (taken, rest) = data.split_at_checked(length)?;
    *data = rest;
    Some(taken)
}

fn number(data: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(data, 4)?.try_into().ok()?))
}

fn text<'a>(data: &mut &'a [u8]) -> Option<&'a [u8]> {
    let end = data.iter().position(|b| *b == 0)?;
    let text = take(data, end)?;
    take(data, 1)?;
    Some(text)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    pub fn manifest(number: u32, name: &str, folder: &str, state: u32) -> String {
        format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{number}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"installdir\"\t\t\"{folder}\"\n\t\"SizeOnDisk\"\t\t\"1\"\n}}\n")
    }

    #[test]
    fn games_are_found_on_every_drive() {
        let folder = Folder::with("steam", &[
            ("elsewhere/steamapps/appmanifest_730.acf", &manifest(730, "Counter-Strike 2", "Counter-Strike Global Offensive", 4)),
            ("Steam/steamapps/appmanifest_620.acf", &manifest(620, r#"The \"other\" Portal"#, "Portal 2", 6)),
            ("Steam/steamapps/appmanifest_440.acf", &manifest(440, "Still downloading", "tf2", 1026)),
            ("Steam/steamapps/appmanifest_x.acf", ""),
        ]);
        let steam = folder.0.join("Steam");
        let elsewhere = folder.0.join("elsewhere").display().to_string().replace('\\', r"\\");
        let list = format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{elsewhere}\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"578080\"\t\t\"1\"\n\t\t}}\n\t}}\n}}\n");
        fs::write(steam.join("steamapps/libraryfolders.vdf"), list).unwrap();
        let apps = apps(&steam);
        assert_eq!(apps.iter().map(|a| (a.number, a.name.as_str())).collect::<Vec<_>>(), [(620, "The \"other\" Portal"), (730, "Counter-Strike 2")]);
        assert!(apps[1].folder.ends_with("elsewhere/steamapps/common/Counter-Strike Global Offensive"));
        assert!(super::apps(Path::new("nowhere")).is_empty());
    }

    /// A tree with the kind in it, and other things that have to be skipped to get there.
    fn tree(kind: &str, names: Option<&[&str]>) -> Vec<u8> {
        let mut out = Vec::new();
        let node = |what: u8, name: &str, value: &[u8], out: &mut Vec<u8>| {
            out.push(what);
            match names {
                Some(names) => out.extend((names.iter().position(|n| *n == name).unwrap() as u32).to_le_bytes()),
                None => out.extend([name.as_bytes(), b"\0"].concat()),
            }
            out.extend(value);
        };
        node(0, "appinfo", b"", &mut out);
        node(2, "appid", &7u32.to_le_bytes(), &mut out);
        node(0, "extended", b"", &mut out);
        node(1, "type", b"Tool\0", &mut out);
        node(7, "size", &[1; 8], &mut out);
        out.push(8);
        node(0, "common", b"", &mut out);
        node(1, "name", b"A game\0", &mut out);
        node(1, "type", &[kind.as_bytes(), b"\0"].concat(), &mut out);
        out.extend([8, 8, 8]);
        out
    }

    fn one_file(version: u32, apps: &[(u32, &str)]) -> Vec<u8> {
        const NAMES: [&str; 7] = ["appinfo", "appid", "extended", "type", "size", "common", "name"];
        let mut out = [version.to_le_bytes(), 1u32.to_le_bytes()].concat();
        if version == V41 {
            out.extend([0; 8]);
        }
        for (number, kind) in apps {
            let data = [vec![0; 60], tree(kind, (version == V41).then_some(&NAMES))].concat();
            out.extend([number.to_le_bytes(), (data.len() as u32).to_le_bytes()].concat());
            out.extend(data);
        }
        out.extend([0; 4]);
        if version == V41 {
            let offset = out.len() as u64;
            out[8..16].copy_from_slice(&offset.to_le_bytes());
            out.extend((NAMES.len() as u32).to_le_bytes());
            NAMES.iter().for_each(|n| out.extend([n.as_bytes(), b"\0"].concat()));
        }
        out
    }

    #[test]
    fn games_and_other_programs_are_told_apart() {
        let apps = [(228_980, "Tool"), (431_960, "Application"), (730, "game"), (480, "Demo")];
        for version in [V40, V41] {
            let folder = Folder::with(&format!("kinds-{version}"), &[("appcache/x", "")]);
            fs::write(folder.0.join("appcache/appinfo.vdf"), one_file(version, &apps)).unwrap();
            let kinds = kinds(&folder.0, &[730, 431_960, 228_980, 480, 99]);
            let expected = HashMap::from([(730, Kind::Game), (480, Kind::Game), (431_960, Kind::Program), (228_980, Kind::Other)]);
            assert_eq!(kinds, expected, "{version:x}");
        }
    }

    #[test]
    fn since_late_2026_there_are_many_files() {
        let folder = Folder::with("shards", &[("appcache/appinfo/x", "")]);
        for (app, kind) in [(730u32, 1u32), (431_960, 2)] {
            let mut file: Vec<u8> = [V42, 1, shard(app), 256, 2, 0, 0, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
            for (number, kind) in [(1u32, 4u32), (app, kind)] {
                let entry = [vec![7; 37], kind.to_le_bytes().to_vec(), vec![0; 22]].concat();
                file.extend([number, 0, 9, entry.len() as u32].iter().flat_map(|n| n.to_le_bytes()));
                file.extend(entry);
            }
            fs::write(folder.0.join(format!("appcache/appinfo/appinfo_{:02x}.vdf", shard(app))), file).unwrap();
        }
        assert_eq!(kinds(&folder.0, &[730, 431_960, 99]), HashMap::from([(730, Kind::Game), (431_960, Kind::Program)]));
    }

    #[test]
    fn damage_is_survived() {
        let whole = one_file(V41, &[(730, "game")]);
        for length in 0..whole.len() {
            let mut kinds = HashMap::new();
            let _ = super::one_file(&mut std::io::Cursor::new(&whole[..length]), &[730], &mut kinds);
        }
        for length in 0..200 {
            in_shard(&[&V42.to_le_bytes()[..], &vec![0xFF; length]].concat(), 730);
            kind_in(&vec![length as u8; length], None);
            kind_in(&vec![length as u8; length], Some(&[]));
        }
    }
}
