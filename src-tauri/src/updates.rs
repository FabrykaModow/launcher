use crate::jobs::Job;
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use semver::Version;
use std::{
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

const CDN: &str = "https://r2.retii.dev";
const MAX_BYTES: u64 = 128 * 1024 * 1024;

fn artifact(version: &str, current: &Version, portable: bool) -> Result<String> {
    let next = Version::parse(version)?;
    ensure!(
        next.pre.is_empty() && next.build.is_empty() && next > *current,
        "Nieprawidłowa wersja"
    );
    let kind = if portable { "portable" } else { "setup" };
    Ok(format!("FM-Launcher-{next}-{kind}.exe"))
}

fn matches_filename(signature: &str, filename: &str) -> Result<()> {
    let text = String::from_utf8(STANDARD.decode(signature)?)?;
    let comment = text
        .lines()
        .nth(2)
        .and_then(|line| line.strip_prefix("trusted comment: "))
        .context("Brak nazwy pliku")?;
    let mut files = comment
        .split('\t')
        .filter_map(|field| field.strip_prefix("file:"));
    ensure!(
        files.next() == Some(filename) && files.next().is_none(),
        "Niewłaściwe wydanie launchera"
    );
    Ok(())
}

fn get(url: &str, timeout: u64) -> Result<ureq::http::Response<ureq::Body>> {
    let response = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .new_agent()
        .get(url)
        .call()?;
    ensure!(response.status().as_u16() == 200, "Brak pliku aktualizacji");
    Ok(response)
}

fn download(app: &AppHandle, url: &str) -> Result<Vec<u8>> {
    let mut response = get(url, 180)?;
    let size = response
        .headers()
        .get("Content-Length")
        .context("Brak rozmiaru")?
        .to_str()?
        .parse::<u64>()?;
    ensure!((1..=MAX_BYTES).contains(&size), "Nieprawidłowy rozmiar");
    let mut stream = response.body_mut().as_reader().take(size + 1);
    let mut bytes = Vec::with_capacity(size as usize);
    let mut buffer = vec![0u8; 128 * 1024];
    let mut last = 0;
    loop {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..count]);
        let percent = bytes.len() as u64 * 100 / size;
        if percent != last {
            last = percent;
            app.emit("launcher-progress", percent.min(100))?;
        }
    }
    ensure!(bytes.len() as u64 == size, "Niepełna aktualizacja");
    Ok(bytes)
}

fn install(app: AppHandle, version: String) -> Result<()> {
    let executable = std::env::current_exe()?;
    let folder = executable.parent().context("Brak folderu aplikacji")?;
    let portable = !folder.join("uninstall.exe").is_file();
    let filename = artifact(&version, &app.package_info().version, portable)?;
    let url = format!("{CDN}/{filename}");
    let signature = get(&format!("{url}.sig"), 15)?
        .body_mut()
        .with_config()
        .limit(4096)
        .read_to_string()?;
    let signature = signature.trim();
    let updater = app
        .updater_builder()
        .endpoints(vec![format!("{url}.sig").parse()?])?
        .build()?;
    let update = updater
        .restore_update(serde_json::json!({"version":version,"url":url,"signature":signature}))?
        .context("Brak nowszego wydania")?;
    let bytes = download(&app, &url)?;
    update.verify(&bytes)?;
    matches_filename(signature, &filename)?;
    app.emit("launcher-progress", 101u8)?;
    if portable {
        replace_portable(folder, &bytes)?;
        app.restart()
    } else {
        update.install(bytes)?;
        Ok(())
    }
}

fn replace_portable(folder: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    self_replace::self_replace(file.path())?;
    Ok(())
}

#[tauri::command]
pub async fn update_launcher(app: AppHandle, version: String) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("Aktualizacje są wyłączone w trybie deweloperskim.".into());
    }
    let job = Job::begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        install(app, version).map_err(|error| {
            eprintln!("Aktualizacja: {error:#}");
            "Nie udało się pobrać lub zweryfikować aktualizacji.".to_owned()
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_targets_are_fixed_and_versions_increase() {
        let current = Version::new(0, 2, 9);
        assert_eq!(
            artifact("0.2.10", &current, false).unwrap(),
            "FM-Launcher-0.2.10-setup.exe"
        );
        assert_eq!(
            artifact("0.3.0", &current, true).unwrap(),
            "FM-Launcher-0.3.0-portable.exe"
        );
        for version in ["0.2.9", "0.2.8", "0.3.0-alpha", "1.2.3/other", "invalid"] {
            assert!(artifact(version, &current, false).is_err());
        }
    }
    #[test]
    fn rejects_mixed_package_types() {
        let sig = STANDARD.encode(
            "header\ndata\ntrusted comment: timestamp:123\tfile:setup.exe\tversion:0.2.1\nend",
        );
        assert!(matches_filename(&sig, "setup.exe").is_ok());
        assert!(matches_filename(&sig, "portable.exe").is_err());
    }
}