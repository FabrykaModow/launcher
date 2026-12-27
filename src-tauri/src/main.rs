#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod install;
mod jobs;
mod layout;
mod library;
mod links;
mod presence;
mod updates;

use anyhow::Result;
use std::path::PathBuf;
use tauri::{Emitter, Manager};

fn config(app: &tauri::AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("chapter2.json"))
}

fn as_text(err: anyhow::Error) -> String {
    format!("{err:#}")
}

#[tauri::command]
async fn inspect(app: tauri::AppHandle) -> Result<library::Status, String> {
    let path = config(&app).map_err(as_text)?;
    tauri::async_runtime::spawn_blocking(move || library::inspect(&path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn choose(app: tauri::AppHandle) -> Result<library::Status, String> {
    let path = config(&app).map_err(as_text)?;
    tauri::async_runtime::spawn_blocking(move || library::choose(&path).map_err(as_text))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_presence(
    enabled: bool,
    presence: tauri::State<'_, presence::Presence>,
) -> Result<(), String> {
    presence.set(enabled)
}

fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(presence::Presence::new())
        .setup(|app| {
            let main = app
                .get_webview_window("main")
                .ok_or("Missing launcher window")?;
            main.with_webview(|webview| {
                use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
                use windows_core::Interface;

                let settings = unsafe {
                    webview
                        .controller()
                        .CoreWebView2()
                        .and_then(|view| view.Settings())
                };
                if let Ok(settings) = settings {
                    unsafe {
                        let _ = settings.SetAreDefaultContextMenusEnabled(false);
                        if let Ok(keys) = settings.cast::<ICoreWebView2Settings3>() {
                            let _ = keys.SetAreBrowserAcceleratorKeysEnabled(false);
                        }
                    }
                }
            })?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let _ = window.state::<presence::Presence>().set(false);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if jobs::busy() {
                    api.prevent_close();
                    let _ = window.emit("busy-close", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_presence,
            updates::update_launcher,
            inspect,
            presence::running_chapter,
            choose,
            jobs::change,
            jobs::cancel,
            jobs::discard_partial,
            links::open_link,
            library::play,
            api::latest_version,
            api::accept_catalog,
            api::offline_catalog,
            api::launcher_data
        ])
        .run(tauri::generate_context!())
        .expect("Nie można uruchomić launchera");
}