import { WindowControls } from "./components/WindowBar"
import { createRoot } from "react-dom/client"
import App from "./App"
import { useEffect, useRef, useState } from "react"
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

const cacheKey = import.meta.env.DEV ? "catalog-dev-v1" : "catalog-v1"

async function cachedLibrary() {
  const data = isTauri()
    ? await invoke("offline_catalog")
    : JSON.parse(localStorage.getItem(cacheKey) ?? "null")
  return catalog(data)
}

async function onlineLibrary() {
  const [versionResult, dataResult] = await Promise.allSettled([
    checkVersion(),
    request("launcher_data", "getlauncherdata?chapters=1,2"),
  ])
  if (versionResult.status !== "fulfilled" || dataResult.status !== "fulfilled") throw new Error()
  const data = dataResult.value
  const library = catalog(data)
  let saved = false
  if (isTauri()) {
    saved = await invoke<boolean>("accept_catalog")
  } else {
    try {
      localStorage.setItem(cacheKey, JSON.stringify(data))
      saved = true
    } catch {}
  }
  return { update: versionResult.value, library, saved }
}

function Startup() {
  const [offline, setOffline] = useState(false)
  const [checking, setChecking] = useState(false)
  const [message, setMessage] = useState("")
  const [library, setLibrary] = useState<Catalog>()
  const [failed, setFailed] = useState<"connection" | "update">()
  const [available, setAvailable] = useState<Catalog>()
  const [updating, setUpdating] = useState("")
  const [percent, setPercent] = useState(0)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let active = true
    async function start() {
      const [{ update, library: catalogData, saved }] = await Promise.all([onlineLibrary(), delay(2100)])
      if (!active) return
      if (!saved) setMessage("Nie udało się zapisać katalogu offline.")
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
    void start().catch(async () => {
      if (!active) return
      try {
        const cached = await cachedLibrary()
        if (!active) return
        setOffline(true)
        setLibrary(cached)
      } catch {
        if (active) setFailed("connection")
      }
    })
    return () => {
      active = false
    }
  }, [attempt])
  const ready = !!library
  const reconnect = useRef(() => {})
  useEffect(() => {
    if (!ready) return
    let active = true
    let pending = false
    async function refresh(manual = false) {
      if (pending) return
      pending = true
      if (manual) {
        setChecking(true)
        setMessage("")
      }
      try {
        const result = await onlineLibrary()
        if (!active) return
        setLibrary(old => JSON.stringify(old) === JSON.stringify(result.library) ? old : result.library)
        setOffline(false)
        if (!result.saved) setMessage("Nie udało się zapisać katalogu offline.")
        else if (manual) setMessage("Połączono z serwerem.")
      } catch (e) {
        if (!active) return
        setOffline(true)
        if (manual) setMessage(typeof e === "string" ? e : "Serwer jest niedostępny. Spróbuj ponownie później.")
      } finally {
        pending = false
        if (active) setChecking(false)
      }
    }
    const check = () => void refresh()
    const disconnect = () => setOffline(true)
    reconnect.current = () => void refresh(true)
    const timer = window.setInterval(check, 30000)
    window.addEventListener("focus", check)
    window.addEventListener("online", check)
    window.addEventListener("offline", disconnect)
    return () => {
      active = false
      window.clearInterval(timer)
      window.removeEventListener("focus", check)
      window.removeEventListener("online", check)
      window.removeEventListener("offline", disconnect)
    }
  }, [ready])

  useEffect(() => {
    if (!message) return
    const timer = window.setTimeout(() => setMessage(""), 3800)
    return () => window.clearTimeout(timer)
  }, [message])

  if (library) return <App version={version} library={library} connection={{ offline, checking, reconnect: () => reconnect.current(), message }} />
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
                ? "Brak połączenia z serwerem. Pierwsze uruchomienie wymaga dostępu do serwera."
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