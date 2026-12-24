import { WindowControls } from "./components/WindowBar"
import { createRoot } from "react-dom/client"
import App from "./App"
import { useEffect, useState } from "react"
import { listen } from "@tauri-apps/api/event"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { version } from "../package.json"
import { catalog, type Catalog } from "./lib/catalog"
import "./style.css"

if (isTauri()) {
  window.addEventListener("contextmenu", (event) => event.preventDefault(), true)
  window.addEventListener(
    "keydown",
    (event) => {
      const key = event.key.toLowerCase()
      if (
        ["f5", "f7", "f11", "f12", "contextmenu"].includes(key) ||
        (event.shiftKey && key === "f10") ||
        (event.altKey && ["arrowleft", "arrowright"].includes(key)) ||
        (event.ctrlKey && !event.altKey && ["p", "r", "s", "u", "o", "j", "g", "f"].includes(key))
      ) {
        event.preventDefault()
      }
    },
    true,
  )
}

const art = ["1bg_none.png", "2bg_none.png", "playcare.webp"][Math.floor(Math.random() * 3)]
const delay = (ms: number) => new Promise<null>((resolve) => setTimeout(() => resolve(null), ms))

async function request(command: string, path: string) {
  if (isTauri()) return invoke<unknown>(command)
  const response = await fetch("/api/" + path, { cache: "no-store", signal: AbortSignal.timeout(3200) })
  if (!response.ok) throw new Error()
  return path === "getversion" ? (await response.text()).trim() : response.json()
}

async function checkVersion() {
  const remote = await request("latest_version", "getversion")
  if (typeof remote !== "string" || !/^\d{1,6}\.\d{1,6}\.\d{1,6}$/.test(remote)) throw new Error()
  const installed = version.split(".").map(Number)
  const difference = remote
    .split(".")
    .map((part, i) => Number(part) - installed[i])
    .find((n) => n !== 0)
  return difference && difference > 0 ? remote : null
}

function Startup() {
  const [library, setLibrary] = useState<Catalog>()
  const [failed, setFailed] = useState<"connection" | "update">()
  const [available, setAvailable] = useState<Catalog>()
  const [updating, setUpdating] = useState("")
  const [percent, setPercent] = useState(0)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let active = true
    async function start() {
      const load = Promise.all([
        checkVersion(),
        request("launcher_data", "getlauncherdata?chapters=1,2").then(catalog),
        delay(2100),
      ])
      const result = await Promise.race([load, delay(4000)])
      if (!active) return
      if (!result) throw new Error()
      const [update, catalogData] = result
      if (!update || !isTauri() || import.meta.env.DEV) {
        setLibrary(catalogData)
        return
      }
      setAvailable(catalogData)
      setUpdating(update)
      try {
        const off = await listen<number>("launcher-progress", ({ payload }) => {
          if (active) setPercent(payload)
        })
        try {
          if (active) await invoke("update_launcher", { version: update })
        } finally {
          off()
        }
      } catch {
        if (active) setFailed("update")
      }
    }
    void start().catch(() => {
      if (active) setFailed("connection")
    })
    return () => {
      active = false
    }
  }, [attempt])
  if (library) return <App version={version} library={library} />
  return (
    <div className="splash" data-tauri-drag-region="">
      <WindowControls />
      <img className="pan" src={"/art/" + art} alt="" />
      <img className="splashLogo" src="/art/fabryka.webp" alt="Fabryka Modów" />
      <div role="status">
        {failed ? (
          <>
            <p role="alert">
              {failed === "connection"
                ? "Nie można połączyć się z serwerem Fabryki Modów."
                : "Nie udało się zaktualizować launchera do wersji " + updating + "."}
            </p>
            <button
              className="retry"
              onClick={() => {
                setFailed(undefined)
                setAvailable(undefined)
                setUpdating("")
                setPercent(0)
                retry((n) => n + 1)
              }}
            >
              Spróbuj ponownie
            </button>
            {failed === "update" && available && (
              <button className="skipUpdate" onClick={() => setLibrary(available)}>
                Uruchom obecną wersję
              </button>
            )}
          </>
        ) : updating ? (
          <>
            {percent > 100
              ? "Instalowanie i ponowne uruchamianie…"
              : percent === 100
              ? "Sprawdzanie podpisu…"
              : "Aktualizacja do wersji " + updating + " · " + percent + "%"}
            <div
              className="track progressTrack"
              role="progressbar"
              aria-label="Aktualizacja launchera"
              aria-valuenow={Math.min(100, percent)}
            >
              <div style={{ width: Math.min(100, percent) + "%" }} />
            </div>
          </>
        ) : (
          <>
            Sprawdzanie wersji…
            <div className="track" />
          </>
        )}
      </div>
    </div>
  )
}

createRoot(document.getElementById("root")!).render(<Startup />)