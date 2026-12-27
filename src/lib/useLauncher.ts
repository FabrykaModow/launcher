import { useEffect, useRef, useState } from "react"
import type { Catalog, Chapter } from "./catalog"
import {
  missing,
  open,
  openNews,
  read,
  playing,
  playChapter,
  setPresence,
  type Mode,
  type LinkKey,
} from "./launcher"
import { useDownloads } from "./useDownloads"

type Panel = "downloads" | "library" | "settings" | "folder" | "help" | "setup" | "remove" | null
const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e))

export type Connection = { offline: boolean; checking: boolean; reconnect: () => void; message: string }

export function useLauncher(library: Catalog, connection: Connection) {
  const { offline } = connection
  const [selected, setChapter] = useState(library.defaultChapter)
  const chapter = library.chapters.find(c => c.key === selected) ?? library.chapters[0]
  const [panel, setPanel] = useState<Panel>(null)
  const [status, setGame] = useState(missing)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState("")
  const [notice, setNotice] = useState("")
  const [sharing, setSharing] = useState(() => localStorage.getItem("discordPresence") !== "false")
  const reading = useRef(false)
  const busy = useRef(false)
  const [starting, setStarting] = useState(false)
  const downloads = useDownloads({ busy, blocked: loading || starting, offline, refresh, notice: setNotice, error: setError })
  const { task } = downloads
  const queued = downloads.queue.find(j => j.chapter === chapter.id)
  const game = { ...status, ...(status.installations?.[chapter.id - 1] ?? { state: "missing" as const }) }
  const release = chapter.release
  const detected = game.state !== "missing" && !!game.chapters?.[chapter.id - 1]
  const installedKey = game.installed_mod ?? "ch" + chapter.id
  const otherMod = game.state === "installed" && installedKey !== chapter.key
  const installedTitle = library.chapters.find(c => c.key === installedKey)?.title
  const installed = (game.state === "installed" && !otherMod) || (game.state === "manual" && !!release)
  const running = game.running === chapter.id
  const attempted = useRef(new Set<string>())
  const hasUpdate = !!(
    !offline && !otherMod &&
    release &&
    game.state === "installed" &&
    game.installed_hash &&
    game.installed_hash.toLowerCase() !== release.sha256.toLowerCase()
  )
  const canInstall =
    !offline && !running && !!release && detected && game.state === "ready" && !loading && !queued && !starting

  function show(next: Panel) {
    setError("")
    setNotice("")
    setPanel(next)
  }
  function select(item: Chapter) {
    setChapter(item.key)
    show(null)
  }
  async function play() {
    if (starting || game.running || loading || task) return
    setStarting(true)
    setError("")
    try {
      await playChapter(chapter.id, game.path)
      await new Promise((resolve) => window.setTimeout(resolve, 3000))
      await refresh()
    } catch (e) {
      setError(messageOf(e))
    } finally {
      setStarting(false)
    }
  }
  function visit(key: LinkKey) {
    if (offline) return
    open(key, library.links, release).catch((e) => setError(messageOf(e)))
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
      if (offline) return
      localStorage.setItem("discordPresence", String(!sharing))
      setSharing(!sharing)
    } catch (e) {
      setError(messageOf(e))
    }
  }
  useEffect(() => {
    void setPresence(!offline && sharing).catch((e) => setError(messageOf(e)))
    if (offline) setPanel(old => old === "setup" ? null : old)
  }, [offline, sharing])
  useEffect(() => {
    void refresh()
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
      queued || starting ||
      !chapter.autoUpdate ||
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
    if (diff && diff > 0 && !attempted.current.has(game.path + release.sha256)) run("update")
  }, [queued, starting, chapter.autoUpdate, hasUpdate, running, loading, task, panel, game.path, game.installed_version, release, detected])
  function run(mode: Mode) {
    if (offline && mode !== "remove") return
    if (!game.path || reading.current || queued || starting) return
    if (running || loading) return
    if (mode === "remove" && !["installed", "recovery"].includes(game.state)) return
    if (mode === "online" && !canInstall) return
    if (mode === "repair" || mode === "update") {
      if (otherMod || !release || game.state !== "installed" || !detected) return
      if (mode === "update") attempted.current.add(game.path + release.sha256)
    }
    show(task ? "downloads" : null)
    downloads.enqueue(chapter, mode, game.path)
  }
  return {
    downloads,
    queued,
    chapter,
    connection,
    offline,
    library,
    panel,
    show,
    select,
    game,
    loading,
    release,
    installed,
    installedTitle,
    otherMod,
    running,
    hasUpdate,
    detected,
    canInstall,
    play,
    starting,
    visit,
    visitNews: (url: string) => openNews(url).catch(e => setError(messageOf(e))),
    refresh,
    task,
    run,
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