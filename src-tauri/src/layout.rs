use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    ffi::OsStr,
    path::Path,
    sync::{LazyLock, OnceLock},
};

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub steam_paths: Vec<String>,
    pub chapters: Chapters,
}

#[derive(Deserialize, PartialEq)]
pub struct Chapters {
    pub ch1: Rules,
    pub ch2: Rules,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub paths: Vec<String>,
    pub projects: Vec<String>,
    pub markers: Vec<String>,
    pub manual_paks: Vec<String>,
    pub direct_launch: bool,
}

static SESSION: OnceLock<Layout> = OnceLock::new();
static LEGACY: LazyLock<Layout> =
    LazyLock::new(|| serde_json::from_str(include_str!("../legacy-layout.json")).unwrap());

pub fn current() -> &'static Layout {
    SESSION.get().unwrap_or(&LEGACY)
}

fn component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.trim() == value
        && !value.ends_with('.')
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b" _.-".contains(&c))
}

fn relative(value: &str) -> bool {
    value.len() <= 256 && value.split('/').all(component)
}

impl Layout {
    pub fn rules(&self) -> [&Rules; 2] {
        [&self.chapters.ch1, &self.chapters.ch2]
    }

    pub fn project(&self, name: &OsStr) -> Option<(u8, &Rules)> {
        self.rules()
            .into_iter()
            .enumerate()
            .find(|(_, r)| r.projects.iter().any(|p| name.eq_ignore_ascii_case(p)))
            .map(|(i, r)| (i as u8 + 1, r))
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            (1..=12).contains(&self.steam_paths.len())
                && self
                    .steam_paths
                    .iter()
                    .all(|p| relative(p) && Path::new(p).ends_with("Poppy Playtime")),
            "Nieprawidłowa ścieżka Steam."
        );
        let mut names = std::collections::HashSet::new();
        for r in self.rules() {
            ensure!(
                (1..=24).contains(&r.projects.len())
                    && r.projects
                        .iter()
                        .all(|p| component(p) && names.insert(p.to_ascii_lowercase())),
                "Nieprawidłowa nazwa projektu."
            );
            ensure!(
                r.paths.len() <= 32
                    && r.paths.iter().all(|p| relative(p)
                        && p.ends_with("/Content")
                        && p.split('/')
                            .rev()
                            .nth(1)
                            .is_some_and(|s| r.projects.iter().any(|n| n.eq_ignore_ascii_case(s)))),
                "Nieprawidłowy folder rozdziału."
            );
            ensure!(
                !r.markers.is_empty()
                    && r.markers
                        .iter()
                        .chain(&r.manual_paks)
                        .all(|p| component(p) && p.ends_with(".pak")),
                "Nieprawidłowa nazwa pliku PAK."
            );
        }
        Ok(())
    }
}

pub fn configure(data: &serde_json::Value) -> Result<()> {
    let game = data["games"]
        .as_array()
        .and_then(|games| games.iter().find(|g| g["id"] == "pp"))
        .context("Brak gry.")?;
    let layout: Layout = match game.get("layout") {
        Some(value) => serde_json::from_value(value.clone())?,
        None => serde_json::from_str(include_str!("../legacy-layout.json"))?,
    };
    layout.validate()?;
    if let Err(next) = SESSION.set(layout) {
        ensure!(
            next == *current(),
            "Zmieniono konfigurację gry. Uruchom launcher ponownie."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires launcher catalog and isolated session"]
    fn catalog_scan() {
        let path = std::env::var("FM_TEST_CATALOG").unwrap();
        let mut data: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let rules = &mut data["games"][0]["layout"]["chapters"]["ch1"];
        rules["paths"] = serde_json::json!(["Preferred/NewProject/Content"]);
        rules["projects"] = serde_json::json!(["NewProject"]);
        rules["markers"] = serde_json::json!(["Game.pak"]);
        rules["manualPaks"] = serde_json::json!(["Other_P.pak"]);
        configure(&data).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        for folder in ["AAA", "Preferred"] {
            let content = root.join(folder).join("NewProject/Content");
            std::fs::create_dir_all(content.join("Paks")).unwrap();
            std::fs::create_dir_all(content.join("Movies")).unwrap();
            std::fs::write(content.join("Paks/Game.pak"), b"test").unwrap();
        }
        let preferred = root.join("Preferred/NewProject/Content");
        assert_eq!(crate::install::scan(root)[0].as_ref(), Some(&preferred));
        std::fs::write(preferred.join("Paks/Other_P.pak"), b"test").unwrap();
        assert_eq!(crate::install::state(&preferred), "manual");
        data["games"][0]["layout"]["chapters"]["ch1"]["directLaunch"] = false.into();
        assert!(configure(&data).is_err());
    }

    #[test]
    fn restrict_paths() {
        let mut layout: Layout =
            serde_json::from_str(include_str!("../legacy-layout.json")).unwrap();
        layout.validate().unwrap();
        for path in [
            "../Poppy_Playtime/Content",
            "C:/Poppy_Playtime/Content",
            "/Poppy_Playtime/Content",
            "Other/Content",
        ] {
            layout.chapters.ch1.paths = vec![path.into()];
            assert!(layout.validate().is_err());
        }
        layout.chapters.ch1.paths = vec!["NewFolder/Poppy_Playtime/Content".into()];
        layout.validate().unwrap();
        layout.chapters.ch2.markers.push("../game.pak".into());
        assert!(layout.validate().is_err());
    }
}