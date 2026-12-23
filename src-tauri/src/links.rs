#[tauri::command]
pub fn open_link(key: String) -> Result<(), String> {
    let uri = match key.as_str() {
        "forum" => "https://fabrykamodow.pl/forum",
        "discord" => "https://dc.fabrykamodow.pl",
        "steam" => "steam://rungameid/1721470",
        "library" => "steam://nav/games/details/1721470",
        _ => return Err("Nieznany adres.".into()),
    };
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let address: Vec<u16> = uri.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            windows_sys::w!("open"),
            address.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("Nie można otworzyć odnośnika. Sprawdź domyślną aplikację.".into());
    }
    Ok(())
}