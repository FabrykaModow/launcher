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
    pub direct_launch: bool,
    pub state: &'static str,
    pub installed_version: Option<String>,
    pub installed_mod: Option<String>,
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

fn chapter_executable(content: &Path) -> Option<PathBuf> {
    let project = content.parent()?;
    let name = project.file_name()?;
    let (_, rules) = crate::layout::current().project(name)?;
    if !rules.direct_launch
        || ![
            "Poppy_Playtime",
            "ch2_pro",
            "Playtime4_Prototype",
            "Playtime_Prototype4",
        ]
        .iter()
        .any(|allowed| name.eq_ignore_ascii_case(allowed))
    {
        return None;
    }
    let executable = project.parent()?.join(name).with_extension("exe");
    let metadata = fs::symlink_metadata(&executable).ok()?;
    (metadata.is_file() && !metadata.is_symlink()).then_some(executable)
}

#[tauri::command]
pub async fn play(app: tauri::AppHandle, chapter: u8, expected: String) -> Result<(), String> {
    let config = crate::config(&app).map_err(crate::as_text)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _job = crate::jobs::Job::begin()?;
        let (root, contents, _) = find_game(&config);
        if expected.is_empty() || root.as_deref() != Some(Path::new(&expected)) {
            return Err("Zmieniono folder gry.".to_owned());
        }
        let content = match chapter {
            1 | 2 => contents[usize::from(chapter - 1)].as_deref(),
            _ => None,
        }
        .ok_or("Nie wykryto rozdziału.")?;
        if crate::presence::running_chapter().is_some() {
            return Err("Gra jest już uruchomiona.".to_owned());
        }
        if state(content) == "recovery" {
            return Err("Przywróć pliki gry przed uruchomieniem.".to_owned());
        }
        if let Some(exe) = chapter_executable(content) {
            std::process::Command::new(&exe)
                .current_dir(exe.parent().unwrap())
                .spawn()
                .map_err(|e| format!("Nie udało się uruchomić rozdziału: {e}"))?;
            Ok(())
        } else {
            crate::links::open_link("steam".into(), None)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn find_game(config: &Path) -> (Option<PathBuf>, [Option<PathBuf>; 3], bool) {
    let steam: Vec<_> = libraries()
        .into_iter()
        .flat_map(|p| {
            crate::layout::current()
                .steam_paths
                .iter()
                .map(move |path| p.join("steamapps").join(path))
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
    (root, contents, !steam.is_empty())
}

pub fn inspect(config: &Path) -> Status {
    let (root, contents, steam) = find_game(config);
    let mut chapters =
        CHAPTER_DIRS.map(|folder| root.as_ref().is_some_and(|p| p.join(folder).is_dir()));
    chapters[0] = contents[0].is_some();
    chapters[1] = contents[1].is_some();
    let installations = contents.map(|content| {
        let info = content.as_deref().and_then(crate::install::installed_info);
        Installation {
            direct_launch: content.as_deref().and_then(chapter_executable).is_some(),
            state: content.as_deref().map(state).unwrap_or("missing"),
            installed_version: info.as_ref().map(|i| i.1.clone()),
            installed_mod: info.as_ref().map(|i| i.2.clone()),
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
        steam,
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
    fn chapter_bootstrappers() {
        let temp = tempfile::tempdir().unwrap();
        for project in ["Poppy_Playtime", "Playtime_Prototype4", "ch2_pro"] {
            let folder = temp.path().join("WindowsNoEditor");
            let content = folder.join(project).join("Content");
            std::fs::create_dir_all(&content).unwrap();
            assert!(super::chapter_executable(&content).is_none());
            let exe = folder.join(format!("{project}.exe"));
            std::fs::write(&exe, b"fixture").unwrap();
            assert_eq!(super::chapter_executable(&content), Some(exe));
        }
    }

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