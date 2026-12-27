fn news_url(value: &str) -> bool {
    value.len() <= 2048
        && !value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '\\'))
        && tauri::Url::parse(value).is_ok_and(|url| {
            url.scheme() == "https"
                && url
                    .domain()
                    .is_some_and(|host| host.contains('.') && !host.ends_with(".localhost"))
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
        })
}

#[tauri::command]
pub fn open_link(key: String, url: Option<String>) -> Result<(), String> {
    let uri = match key.as_str() {
        "forum" | "discord" => url
            .as_deref()
            .filter(|url| {
                [
                    "https://fabrykamodow.pl/",
                    "https://dc.fabrykamodow.pl/",
                    "https://discord.gg/",
                    "https://discord.com/",
                ]
                .iter()
                .any(|prefix| {
                    url.strip_prefix(prefix).is_some_and(|path| {
                        path.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"_./-".contains(&c))
                    })
                })
            })
            .ok_or("Nieprawidłowy adres.")?,
        "news" => url
            .as_deref()
            .filter(|value| news_url(value))
            .ok_or("Nieprawidłowy adres wiadomości.")?,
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

#[cfg(test)]
mod tests {
    #[test]
    fn news_destinations() {
        for url in [
            "https://www.youtube.com/watch?v=abc&t=5",
            "https://discord.gg/example",
            "https://youtu.be/example",
        ] {
            assert!(super::news_url(url));
        }
        for url in [
            "file:///C:/test",
            "javascript:alert(1)",
            "https://user@example.com",
            "https://localhost",
            "https://127.0.0.1",
            "http://example.com",
        ] {
            assert!(!super::news_url(url));
        }
    }
}