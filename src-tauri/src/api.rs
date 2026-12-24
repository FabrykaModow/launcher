use crate::install::Release;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;

async fn api_text(url: &'static str, limit: u64) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        static CLIENT: std::sync::LazyLock<ureq::Agent> = std::sync::LazyLock::new(|| {
            ureq::Agent::config_builder()
                .max_redirects(0)
                .timeout_global(Some(std::time::Duration::from_secs(3)))
                .build()
                .new_agent()
        });
        let mut response = CLIENT
            .get(url)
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
    api_text("https://api.fabrykamodow.pl/getversion", 128).await
}

#[tauri::command]
pub async fn launcher_data() -> Option<serde_json::Value> {
    let body = api_text(
        "https://api.fabrykamodow.pl/getlauncherdata?chapters=1,2",
        65536,
    )
    .await?;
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
    status: Option<String>,
    release: Option<serde_json::Value>,
}

fn checked_release(data: serde_json::Value, number: u8, expected: Option<&str>) -> Result<Release> {
    let catalog: Catalog = serde_json::from_value(data).context("Nieprawidłowy katalog.")?;
    let mut games = catalog.games.into_iter().filter(|g| g.id == "pp");
    let game = games.next().context("Brak gry w katalogu.")?;
    let id = format!("ch{number}");
    let mut mods = game.mods.into_iter().filter(|m| m.id == id);
    let chapter = mods.next().context("Brak rozdziału w katalogu.")?;
    ensure!(
        games.next().is_none() && mods.next().is_none(),
        "Powtórzone pozycje w katalogu."
    );
    ensure!(
        chapter.status.as_deref() == Some("available"),
        "Wydanie jest niedostępne."
    );
    let release: Release = serde_json::from_value(chapter.release.context("Brak wydania.")?)?;
    release.validate()?;
    ensure!(
        expected.is_some_and(|h| h.eq_ignore_ascii_case(&release.sha256)),
        "Wydanie uległo zmianie. Uruchom launcher ponownie."
    );
    Ok(release)
}

pub async fn current_release(number: u8, expected: Option<&str>) -> Result<Release> {
    let data = launcher_data()
        .await
        .context("Nie można połączyć się z serwerem Fabryki Modów. Spróbuj ponownie.")?;
    checked_release(data, number, expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rechecks_publication_and_digest() {
        let hash = "a".repeat(64);
        let mut data = serde_json::json!({"games":[{"id":"pp","mods":[{"id":"ch2","status":"available","release":{"version":"1.2","url":"https://r2.retii.dev/update.zip","sha256":hash,"bytes":42,"files":[{"path":"Paks/Test_P.pak","bytes":42,"sha256":hash}]}}]}]});
        assert!(checked_release(data.clone(), 2, Some(&hash)).is_ok());
        assert!(checked_release(data.clone(), 2, Some("wrong")).is_err());
        data["games"][0]["mods"][0]["status"] = "maintenance".into();
        assert!(checked_release(data, 2, Some(&hash)).is_err());
    }
}