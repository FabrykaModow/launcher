import { useEffect, useRef, useState } from "react"
import type { Catalog, Chapter } from "./catalog"
import {
  cancel,
  change,
  missing,
  open,
  read,
  playing,
  setPresence,
  subscribe,
  type Mode,
  type LinkKey,
  type Task,
} from "./launcher"

type Panel = "library" | "settings" | "folder" | "help" | "setup" | "remove" | null
const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e))

export function useLauncher(library: Catalog) {
  const [chapter, setChapter] = useState(library.chapters.find((c) => c.id === 2) ?? library.chapters[0])
  const [panel, setPanel] = useState<Panel>(null)
  const [status, setGame] = useState(missing)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState("")
  const [notice, setNotice] = useState("")
  const [task, setTask] = useState<Task | null>(null)
  const [stopping, setStopping] = useState(false)
  const [sharing, setSharing] = useState(() => localStorage.getItem("discordPresence") !== "false")
  const reading = useRef(false)
  const busy = useRef(false)
  const game = { ...status, ...(status.installations?.[chapter.id - 1] ?? { state: "missing" as const }) }
  const release = chapter.release
  const detected = game.state !== "missing" && !!game.chapters?.[chapter.id - 1]
  const installed = game.state === "installed" || game.state === "manual"
  const running = game.running === chapter.id
  const attempted = useRef(new Set<string>())
  const hasUpdate = !!(
    release &&
    game.state === "installed" &&
    game.installed_hash &&
    game.installed_hash.toLowerCase() !== release.sha256.toLowerCase()
  )
  const canInstall =
    !running && !!release && detected && game.state === "ready" && !loading && !task

  function show(next: Panel) {
    setError("")
    setNotice("")
    setPanel(next)
  }
  function select(item: Chapter) {
    setChapter(item)
    show(null)
  }
  function visit(key: LinkKey) {
    open(key, release).catch((e) => setError(messageOf(e)))
  }
  async function refresh(pick = false, announce = false) {
    if (reading.current || busy.current) return
    reading.current = true
    setLoading(true)
    if (pick || announce) {
      setNotice("")
      setError("")
    }
    try {
      const result = await read(pick)
      setGame(result)
      if (announce) setNotice("Odświeżono stan gry.")
    } catch (e) {
      setError(messageOf(e))
    } finally {
      reading.current = false
      setLoading(false)
    }
  }
  async function toggleSharing() {
    try {
      await setPresence(!sharing)
      localStorage.setItem("discordPresence", String(!sharing))
      setSharing(!sharing)
    } catch (e) {
      setError(messageOf(e))
    }
  }
  useEffect(() => {
    void setPresence(sharing).catch((e) => setError(messageOf(e)))
    void refresh()
    const off = subscribe(
      (t) => {
        if (busy.current) setTask(t)
      },
      () => setError("Poczekaj na zakończenie operacji lub ją anuluj."),
    )
    const focus = () => void refresh()
    let active = true
    const timer = window.setInterval(async () => {
      if (busy.current || reading.current) return
      try {
        const value = await playing()
        if (active && !busy.current && !reading.current)
          setGame((old) => (old.running === value ? old : { ...old, running: value }))
      } catch {}
    }, 3000)
    window.addEventListener("focus", focus)
    return () => {
      active = false
      window.clearInterval(timer)
      off?.()
      window.removeEventListener("focus", focus)
    }
  }, [])
  useEffect(() => {
    if (!notice) return
    const timeout = window.setTimeout(() => setNotice(""), 3500)
    return () => window.clearTimeout(timeout)
  }, [notice])
  useEffect(() => {
    if (
      !hasUpdate ||
      running ||
      loading ||
      task ||
      panel ||
      !release ||
      !game.installed_version ||
      !detected
    )
      return
    const parts = (version: string) =>
      /^v?\d+(?:\.\d+)*x?$/i.test(version) ? version.replace(/^v|x$/gi, "").split(".").map(Number) : []
    const next = parts(release.version),
      current = parts(game.installed_version)
    if (!next.length || !current.length) return
    const diff = Array.from(
      { length: Math.max(next.length, current.length) },
      (_, i) => (next[i] ?? 0) - (current[i] ?? 0),
    ).find((n) => n !== 0)
    if (diff && diff > 0 && !attempted.current.has(game.path + release.sha256)) void run("update")
  }, [hasUpdate, running, loading, task, panel, game.path, game.installed_version, release, detected])
  async function run(mode: Mode) {
    if (!game.path || busy.current || reading.current) return
    if (running || loading) return
    if (mode === "remove" && !["installed", "recovery"].includes(game.state)) return
    if (mode === "online" && !canInstall) return
    if (mode === "repair" || mode === "update") {
      if (!release || game.state !== "installed" || !detected) return
      if (mode === "update") attempted.current.add(game.path + release.sha256)
    }
    busy.current = true
    show(null)
    setStopping(false)
    setTask({ stage: "Przygotowanie…", percent: 0 })
    try {
      if (await change(mode, game.path, chapter.id, release?.sha256)) {
        setError("")
        setNotice(
          mode === "remove"
            ? game.state === "recovery"
              ? "Odzyskano pliki."
              : "Przywrócono oryginalne pliki gry."
            : mode === "update"
            ? "Zaktualizowano dubbing do wersji " + release?.version + "."
            : mode === "repair"
            ? "Naprawiono dubbing."
            : "Dubbing został zainstalowany.",
        )
      } else setNotice("Wszystkie pliki dubbingu są poprawne.")
    } catch (e) {
      if (messageOf(e) === "Anulowano operację.") {
        setError("")
        setNotice(messageOf(e))
      } else setError(messageOf(e))
    } finally {
      busy.current = false
      await refresh()
      setTask(null)
    }
  }
  async function stop() {
    setStopping(true)
    try {
      await cancel()
    } catch (e) {
      setStopping(false)
      setError(messageOf(e))
    }
  }
  return {
    chapter,
    library,
    panel,
    show,
    select,
    game,
    loading,
    release,
    installed,
    running,
    hasUpdate,
    detected,
    canInstall,
    visit,
    refresh,
    task,
    run,
    stopping,
    stop,
    sharing,
    toggleSharing,
    error,
    notice,
    dismiss: () => {
      setNotice("")
      setError("")
    },
  }
}
export type Launcher = ReturnType<typeof useLauncher>