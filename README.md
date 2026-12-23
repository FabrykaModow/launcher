<div align="center">
  <img src="https://i.ibb.co/JWHBfbQ7/launcher-src-1920x1080.png">

  <h2>Fabryka Modów Launcher</h2>
</div>

Launcher do łatwego pobierania modyfikacji od Fabryki Modów, który zawiera automatyczne aktualizacje, weryfikowanie plików oraz przywracanie plików do stanu początkującego

## Kompilacja

Wymagania: Node.js 24 LTS z npm, Rust stable, Microsoft Edge WebView2 Runtime oraz [narzędzia kompilacji Tauri dla Windows](https://v2.tauri.app/start/prerequisites/).

Polecenia w PowerShell, w katalogu projektu:

| Polecenie | Wynik |
| --- | --- |
| `.\launcher.ps1 dev` | Uruchomienie w trybie deweloperskim |
| `.\launcher.ps1 test` | Testy katalogu i aplikacji |
| `.\launcher.ps1 build` | Plik wykonywalny w `src-tauri/target/release/` |
| `.\launcher.ps1 bundle` | Instalator NSIS i archiwum ZIP w `release/` |

## Kod źródłowy

- `src/` - interfejs w React i TypeScript.
- `src-tauri/src/` - obsługa Steam, instalacji, aktualizacji i Discorda w Rust.