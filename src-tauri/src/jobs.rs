use crate::{api::current_release, as_text, config, install, library};
use anyhow::{ensure, Context, Result};
use std::sync::atomic::{AtomicU8, Ordering};
use tauri::Emitter;

const IDLE: u8 = 0;
const ACTIVE: u8 = 1;
const CANCELLED: u8 = 2;
const COMMITTING: u8 = 3;
static PHASE: AtomicU8 = AtomicU8::new(IDLE);

pub fn busy() -> bool {
    PHASE.load(Ordering::Acquire) != IDLE
}

pub(crate) struct Job;
impl Job {
    pub(crate) fn begin() -> Result<Self, String> {
        PHASE
            .compare_exchange(IDLE, ACTIVE, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Trwa już inna operacja.")?;
        Ok(Self)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        PHASE.store(IDLE, Ordering::Release);
    }
}

#[derive(serde::Deserialize, PartialEq, Copy, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Online,
    Update,
    Repair,
    Remove,
}

#[tauri::command]
pub fn cancel() {
    let _ = PHASE.compare_exchange(ACTIVE, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
}

#[tauri::command]
pub async fn discard_partial(
    app: tauri::AppHandle,
    chapter: u8,
    expected: String,
    sha256: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        let status = library::inspect(&config(&app)?);
        ensure!(
            !expected.is_empty() && status.path == expected,
            "Zmieniono folder gry."
        );
        let root = install::locate_chapter(std::path::Path::new(&status.path), chapter)
            .context("Nie znaleziono plików rozdziału.")?;
        install::discard_partial(&root, &sha256)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(as_text)
}

fn checkpoint(percent: u64) -> Result<()> {
    if percent >= 98 {
        let _ = PHASE.compare_exchange(ACTIVE, COMMITTING, Ordering::AcqRel, Ordering::Acquire);
    }
    ensure!(
        PHASE.load(Ordering::Acquire) != CANCELLED,
        "Anulowano operację."
    );
    Ok(())
}

#[tauri::command]
pub async fn change(
    app: tauri::AppHandle,
    mode: Mode,
    expected: String,
    chapter: u8,
    mod_id: String,
    sha256: Option<String>,
) -> Result<bool, String> {
    if !matches!(chapter, 1 | 2) {
        return Err("Nieobsługiwany rozdział.".into());
    }
    let job = Job::begin()?;
    let release = if mode == Mode::Remove {
        None
    } else {
        Some(
            current_release(chapter, &mod_id, sha256.as_deref())
                .await
                .map_err(as_text)?,
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        run_change(&app, mode, &expected, chapter, release).map_err(as_text)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn run_change(
    app: &tauri::AppHandle,
    mode: Mode,
    expected: &str,
    chapter: u8,
    release: Option<install::Release>,
) -> Result<bool> {
    checkpoint(0)?;
    let status = library::inspect(&config(app)?);
    ensure!(
        !expected.is_empty() && status.path == expected,
        "Zmieniono folder gry. Sprawdź lokalizację rozdziału."
    );
    let root = install::locate_chapter(std::path::Path::new(&status.path), chapter)
        .context("Nie znaleziono plików rozdziału.")?;
    let installation = &status.installations[usize::from(chapter - 1)];
    let report = |stage: &str, percent: u64| -> Result<()> {
        checkpoint(percent)?;
        if percent == 0 || percent >= 98 {
            ensure!(
                !crate::presence::chapter_running(chapter),
                "Rozdział {} jest uruchomiony.",
                chapter
            );
        }
        app.emit("progress", (stage, percent))?;
        Ok(())
    };
    match mode {
        Mode::Online | Mode::Update | Mode::Repair => {
            let release = release.context("Brak wydania")?;
            ensure!(
                installation.state
                    == if mode == Mode::Online {
                        "ready"
                    } else {
                        "installed"
                    },
                "Zmieniono stan instalacji."
            );
            if mode != Mode::Online {
                ensure!(
                    installation.installed_mod.is_some()
                        && installation.installed_mod == release.mod_id,
                    "Najpierw usuń zainstalowany dubbing."
                );
            }
            if mode == Mode::Repair {
                ensure!(
                    installation
                        .installed_hash
                        .as_deref()
                        .is_some_and(|h| h.eq_ignore_ascii_case(&release.sha256)),
                    "Najpierw zaktualizuj dubbing."
                );
                if install::matches_release(&root, &release, &report)? {
                    return Ok(false);
                }
            }
            install::install(&release, &root, &report, &|percent, stats| {
                checkpoint(percent)?;
                app.emit("progress", ("Pobieranie dubbingu", percent, stats))?;
                Ok(())
            })?;
        }
        Mode::Remove => install::restore(&root, &report)?,
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jobs_are_exclusive_and_commit_is_not_interruptible() {
        let job = Job::begin().unwrap();
        assert!(Job::begin().is_err());
        cancel();
        assert!(checkpoint(98).is_err());
        drop(job);
        let _next = Job::begin().unwrap();
        checkpoint(98).unwrap();
        cancel();
        assert!(checkpoint(99).is_ok());
    }
}