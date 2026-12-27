use crate::install::Release;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{fs, path::Path, sync::Mutex};

static PENDING: Mutex<Option<serde_json::Value>> = Mutex::new(None);
const CACHE: &str = if cfg!(debug_assertions) {
    "catalog-dev-v1.json"
} else {
    "catalog-v1.json"
};

fn save_catalog(path: &Path, data: &serde_json::Value) -> Result<()> {
    let dir = path.parent().context("Brak folderu konfiguracji.")?;
    fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(temp.as_file(), data)?;
    temp.persist(path)?;
    Ok(())
}

fn read_catalog(path: &Path) -> Option<serde_json::Value> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 524288 {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

#[tauri::command]
pub fn offline_catalog(app: tauri::AppHandle) -> Option<serde_json::Value> {
    let data = read_catalog(&crate::config(&app).ok()?.with_file_name(CACHE))?;
    crate::layout::configure(&data).ok()?;
    Some(data)
}

#[tauri::command]
pub fn accept_catalog(app: tauri::AppHandle) -> Result<bool, String> {
    let data = PENDING.lock().unwrap().take().ok_or("Brak katalogu.")?;
    crate::layout::configure(&data).map_err(crate::as_text)?;
    let path = crate::config(&app)
        .map_err(crate::as_text)?
        .with_file_name(CACHE);
    if read_catalog(&path).as_ref() == Some(&data) {
        return Ok(true);
    }
    Ok(save_catalog(&path, &data).is_ok())
}

#[cfg(debug_assertions)]
const API: &str = "http://127.0.0.1:14511";
#[cfg(not(debug_assertions))]
const API: &str = "https://api.fabrykamodow.pl";

async fn api_text(path: &'static str, limit: u64) -> Option<String> {
    let url = format!("{API}/{path}");
    tauri::async_runtime::spawn_blocking(move || {
        static CLIENT: std::sync::LazyLock<ureq::Agent> = std::sync::LazyLock::new(|| {
            ureq::Agent::config_builder()
                .max_redirects(0)
                .timeout_global(Some(std::time::Duration::from_secs(3)))
                .build()
                .new_agent()
        });
        let mut response = CLIENT
            .get(&url)
            .header("Cache-Control", "no-cache")
            .call()
            .ok()?;
        if response.status().as_u16() != 200 {
            return None;
        }
        let body = response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_string()
            .ok()?;
        Some(body.trim().to_owned())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub async fn latest_version() -> Option<String> {
    api_text("getversion", 128).await
}

#[tauri::command]
pub async fn launcher_data() -> Option<serde_json::Value> {
    let data = fetch_catalog().await?;
    *PENDING.lock().unwrap() = Some(data.clone());
    Some(data)
}

async fn fetch_catalog() -> Option<serde_json::Value> {
    let body = api_text("getlauncherdata?chapters=1,2", 524288).await?;
    serde_json::from_str(&body).ok()
}

#[derive(Deserialize)]
struct Catalog {
    games: Vec<Game>,
}
#[derive(Deserialize)]
struct Game {
    id: String,
    #[serde(default)]
    mods: Vec<Chapter>,
}
#[derive(Deserialize)]
struct Chapter {
    id: String,
    chapter: Option<String>,
    status: Option<String>,
    release: Option<serde_json::Value>,
}

fn checked_release(
    data: serde_json::Value,
    number: u8,
    mod_id: &str,
    expected: Option<&str>,
) -> Result<Release> {
    let catalog: Catalog = serde_json::from_value(data).context("Nieprawidłowy katalog.")?;
    let mut games = catalog.games.into_iter().filter(|g| g.id == "pp");
    let game = games.next().context("Brak gry w katalogu.")?;
    let mut mods = game.mods.into_iter().filter(|m| m.id == mod_id);
    let chapter = mods.next().context("Brak rozdziału w katalogu.")?;
    ensure!(
        games.next().is_none() && mods.next().is_none(),
        "Powtórzone pozycje w katalogu."
    );
    ensure!(
        chapter.chapter.as_ref().unwrap_or(&chapter.id) == &format!("ch{number}"),
        "Wydanie należy do innego rozdziału."
    );
    ensure!(
        chapter.status.as_deref() == Some("available"),
        "Wydanie jest niedostępne."
    );
    let mut release: Release = serde_json::from_value(chapter.release.context("Brak wydania.")?)?;
    release.mod_id = Some(chapter.id);
    release.validate()?;
    ensure!(
        expected.is_some_and(|h| h.eq_ignore_ascii_case(&release.sha256)),
        "Wydanie uległo zmianie. Uruchom launcher ponownie."
    );
    Ok(release)
}

pub async fn current_release(number: u8, mod_id: &str, expected: Option<&str>) -> Result<Release> {
    let data = fetch_catalog()
        .await
        .context("Nie można połączyć się z serwerem Fabryki Modów. Spróbuj ponownie.")?;
    crate::layout::configure(&data)?;
    checked_release(data, number, mod_id, expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("settings").join(CACHE);
        assert!(read_catalog(&file).is_none());
        for version in [1, 2] {
            let data = serde_json::json!({"games":[{"id":"pp"}],"version":version});
            save_catalog(&file, &data).unwrap();
            assert_eq!(read_catalog(&file), Some(data));
        }
        fs::write(&file, b"{").unwrap();
        assert!(read_catalog(&file).is_none());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[ignore = "requires local API on port 14511"]
    fn local_api() {
        assert_eq!(API, "http://127.0.0.1:14511");
        tauri::async_runtime::block_on(async {
            let version = latest_version().await.unwrap();
            let catalog = launcher_data().await.unwrap();
            let hash = catalog["games"][0]["mods"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["id"] == "ch2")
                .unwrap()["release"]["sha256"]
                .as_str()
                .unwrap();
            current_release(2, "ch2", Some(hash)).await.unwrap();
            println!("Local version {version}, catalog and release verified");
        });
    }

    #[test]
    fn rechecks_publication_and_digest() {
        let hash = "a".repeat(64);
        let mut data = serde_json::json!({"games":[{"id":"pp","mods":[{"id":"ch2","status":"available","release":{"version":"1.2","url":"https://r2.retii.dev/update.zip","sha256":hash,"bytes":42,"files":[{"path":"Paks/Test_P.pak","bytes":42,"sha256":hash}]}}]}]});
        assert!(checked_release(data.clone(), 2, "ch2", Some(&hash)).is_ok());
        assert!(checked_release(data.clone(), 2, "ch2", Some("wrong")).is_err());
        let mut variant = data["games"][0]["mods"][0].clone();
        variant["id"] = "special".into();
        variant["chapter"] = "ch2".into();
        data["games"][0]["mods"]
            .as_array_mut()
            .unwrap()
            .push(variant);
        assert!(checked_release(data.clone(), 1, "special", Some(&hash)).is_err());
        assert_eq!(
            checked_release(data.clone(), 2, "special", Some(&hash))
                .unwrap()
                .mod_id
                .as_deref(),
            Some("special")
        );
        data["games"][0]["mods"][0]["status"] = "maintenance".into();
        assert!(checked_release(data, 2, "ch2", Some(&hash)).is_err());
    }
}