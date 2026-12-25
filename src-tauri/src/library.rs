use crate::install::{scan, state};
use anyhow::{Context, Result};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub const CHAPTER_DIRS: [&str; 3] = [
    "WindowsNoEditor",
    "Playtime_Prototype4",
    "PoppyPlaytime_Chapter3",
];

#[derive(Serialize)]
pub struct Status {
    pub chapters: [bool; 3],
    pub path: String,
    pub installations: [Installation; 3],
    pub steam: bool,
    pub running: Option<u8>,
}

#[derive(Serialize)]
pub struct Installation {
    pub state: &'static str,
    pub installed_version: Option<String>,
    pub installed_hash: Option<String>,
}

fn libraries() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(steam) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
        if let Ok(dir) = steam.get_value::<String, _>("SteamPath") {
            dirs.push(PathBuf::from(dir));
        }
    }
    if let Some(base) = std::env::var_os("ProgramFiles(x86)") {
        dirs.push(PathBuf::from(base).join("Steam"));
    }
    let mut all = dirs.clone();
    for dir in dirs {
        if let Ok(vdf) = fs::read_to_string(dir.join("steamapps/libraryfolders.vdf")) {
            for line in vdf.lines() {
                let mut parts = line.split('"');
                if parts.nth(1) == Some("path") {
                    if let Some(folder) = parts.nth(1) {
                        all.push(PathBuf::from(folder.replace("\\\\", "\\")));
                    }
                }
            }
        }
    }
    all
}

fn game_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("Poppy Playtime"))
                && p.is_dir()
        })
        .map(Path::to_owned)
}

pub fn inspect(config: &Path) -> Status {
    let steam: Vec<_> = libraries()
        .into_iter()
        .flat_map(|p| {
            [
                p.join("steamapps/Poppy Playtime"),
                p.join("steamapps/common/Poppy Playtime"),
            ]
        })
        .filter(|p| p.is_dir())
        .collect();
    let saved = fs::read(config)
        .ok()
        .and_then(|b| serde_json::from_slice::<PathBuf>(&b).ok());
    let (root, contents) = saved
        .as_deref()
        .and_then(game_root)
        .map(|path| {
            let contents = scan(&path);
            (Some(path), contents)
        })
        .or_else(|| {
            steam.iter().find_map(|path| {
                let contents = scan(path);
                contents
                    .iter()
                    .any(Option::is_some)
                    .then(|| (Some(path.clone()), contents))
            })
        })
        .unwrap_or_else(|| (steam.first().cloned(), [None, None, None]));
    let mut chapters =
        CHAPTER_DIRS.map(|folder| root.as_ref().is_some_and(|p| p.join(folder).is_dir()));
    chapters[0] = contents[0].is_some();
    chapters[1] = contents[1].is_some();
    let installations = contents.map(|content| {
        let info = content.as_deref().and_then(crate::install::installed_info);
        Installation {
            state: content.as_deref().map(state).unwrap_or("missing"),
            installed_version: info.as_ref().map(|i| i.1.clone()),
            installed_hash: info.map(|i| i.0),
        }
    });
    Status {
        chapters,
        path: root
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        installations,
        steam: !steam.is_empty(),
        running: crate::presence::running_chapter(),
    }
}

pub fn choose(config: &Path) -> Result<Status> {
    if let Some(dir) = rfd::FileDialog::new()
        .set_title("Wybierz folder Poppy Playtime")
        .pick_folder()
    {
        let root = game_root(&dir).context("Wybierz folder Poppy Playtime.")?;
        fs::create_dir_all(config.parent().unwrap())?;
        fs::write(config, serde_json::to_vec(&root)?)?;
    }
    Ok(inspect(config))
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires local Steam installation"]
    fn detect_local_chapter() {
        let dir = tempfile::tempdir().unwrap();
        let game = super::inspect(&dir.path().join("chapter2.json"));
        println!(
            "{} {:?} {}",
            game.path, game.chapters, game.installations[1].state
        );
        assert!(game.chapters[1]);
    }
}