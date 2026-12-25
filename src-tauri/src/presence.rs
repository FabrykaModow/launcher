use discord_rich_presence::{
    activity::{Activity, ActivityType, StatusDisplayType, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::INVALID_HANDLE_VALUE,
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

const APP_ID: &str = "1583576677743595572";
const POLL: Duration = Duration::from_secs(5);

pub struct Presence(Sender<bool>);

impl Presence {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || worker(receiver));
        Self(sender)
    }

    pub fn set(&self, enabled: bool) -> Result<(), String> {
        self.0
            .send(enabled)
            .map_err(|_| "Nie udało się zmienić statusu Discord.".into())
    }
}

fn chapter_for_path(path: &Path) -> Option<u8> {
    let mut chapter = None;
    for dir in path.ancestors().skip(1) {
        let folder = dir.file_name()?;
        if folder.eq_ignore_ascii_case("Poppy Playtime") {
            return chapter;
        }
        if chapter.is_none() {
            chapter = if folder.eq_ignore_ascii_case("Playtime4_Prototype")
                || folder.eq_ignore_ascii_case("ch2_pro")
            {
                Some(2)
            } else if folder.eq_ignore_ascii_case("Poppy_Playtime") {
                Some(1)
            } else {
                crate::library::CHAPTER_DIRS
                    .iter()
                    .position(|name| folder.eq_ignore_ascii_case(name))
                    .map(|i| i as u8 + 1)
            };
        }
    }
    None
}

fn process_chapter(pid: u32) -> Option<u8> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut buffer = [0u16; 2048];
    let mut len = buffer.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(handle.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut len)
    } == 0
    {
        return None;
    }
    chapter_for_path(Path::new(&String::from_utf16_lossy(
        &buffer[..len as usize],
    )))
}

#[tauri::command]
pub fn running_chapter() -> Option<u8> {
    find_running_chapter(None)
}

pub fn chapter_running(chapter: u8) -> bool {
    find_running_chapter(Some(chapter)).is_some()
}

fn find_running_chapter(expected: Option<u8>) -> Option<u8> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while more != 0 {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
        if name.ends_with("-win64-shipping.exe")
            || matches!(
                name.as_str(),
                "poppy_playtime.exe"
                    | "playtime4_prototype.exe"
                    | "playtime_prototype4.exe"
                    | "ch2_pro.exe"
                    | "playtime_chapter2.exe"
                    | "playtime_chapter3.exe"
            )
        {
            if let Some(chapter) = process_chapter(entry.th32ProcessID) {
                if expected.is_none_or(|number| chapter == number) {
                    return Some(chapter);
                }
            }
        }
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    None
}

fn activity(chapter: Option<u8>, started: i64) -> Activity<'static> {
    let base = Activity::new()
        .activity_type(ActivityType::Playing)
        .status_display_type(StatusDisplayType::Name);
    match chapter {
        Some(number) => base
            .details(format!("Gra w Rozdział {number}"))
            .state("Poppy Playtime")
            .timestamps(Timestamps::new().start(started)),
        None => base.details("Bezczynny").state("W menu launchera"),
    }
}

fn worker(receiver: Receiver<bool>) {
    while let Ok(enabled) = receiver.recv() {
        if !enabled {
            continue;
        }
        let mut session = None;
        let mut previous = None;
        let mut started = 0;
        let mut last_sent: Option<Instant> = None;
        loop {
            let chapter = running_chapter();
            if chapter != previous {
                previous = chapter;
                started = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                last_sent = None;
            }
            if session.is_none() {
                let mut client = DiscordIpcClient::new(APP_ID);
                if client.connect().is_ok() {
                    session = Some(client);
                    last_sent = None;
                }
            }
            if let Some(client) = session.as_mut() {
                if last_sent.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
                    let result = client
                        .set_activity(activity(chapter, started))
                        .and_then(|_| client.recv());
                    if matches!(result, Ok((1, ref response)) if response["evt"] != "ERROR") {
                        last_sent = Some(Instant::now());
                    } else {
                        session = None;
                    }
                }
            }
            match receiver.recv_timeout(POLL) {
                Ok(true) | Err(RecvTimeoutError::Timeout) => (),
                _ => {
                    if let Some(mut client) = session {
                        let _ = client.clear_activity();
                        let _ = client.close();
                    }
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_detects_game_chapters() {
        for (dir, number) in [
            ("WindowsNoEditor", 1),
            (r"WindowsNoEditor\Playtime_Prototype4", 2),
            (r"custom\nested\Poppy_Playtime", 1),
            ("Playtime4_Prototype", 2),
            ("Playtime_Prototype4", 2),
            ("PoppyPlaytime_Chapter3", 3),
        ] {
            let path = Path::new(r"D:\Steam\steamapps\common\Poppy Playtime")
                .join(dir)
                .join(r"Game\Binaries\Win64\game-Win64-Shipping.exe");
            assert_eq!(chapter_for_path(&path), Some(number));
        }
        assert_eq!(
            chapter_for_path(Path::new(
                r"D:\Poppy Playtime\PlaytimeLauncher\PlaytimeLauncher.exe"
            )),
            None
        );
        assert_eq!(
            chapter_for_path(Path::new(r"D:\Other\WindowsNoEditor\Game.exe")),
            None
        );
    }

    #[test]
    fn polish_activity() {
        let idle = serde_json::to_value(activity(None, 0)).unwrap();
        assert_eq!(idle["status_display_type"], 0);
        assert_eq!(idle["details"], "Bezczynny");
        assert!(idle["timestamps"].is_null());
        let playing = serde_json::to_value(activity(Some(2), 123)).unwrap();
        assert_eq!(playing["status_display_type"], 0);
        assert_eq!(playing["details"], "Gra w Rozdział 2");
        assert_eq!(playing["timestamps"]["start"], 123);
    }
}