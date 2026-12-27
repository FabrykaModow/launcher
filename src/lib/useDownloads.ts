import { useEffect, useRef, useState, type RefObject } from "react"
import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window"
import { invoke } from "@tauri-apps/api/core"
import { cancel, change, native, subscribe, type Mode, type Task } from "./launcher"
import type { Chapter } from "./catalog"

type Job = {
  key: string
  chapter: number
  title: string
  mode: Mode
  hash?: string
  path: string
  size?: string
  paused: boolean
  percent: number
  failure?: string
}
type Options = {
  busy: RefObject<boolean>
  blocked: boolean
  offline: boolean
  refresh: () => Promise<void>
  notice: (message: string) => void
  error: (message: string) => void
}

const storage = import.meta.env.DEV ? "downloads-dev-v1" : "downloads-v1"
const describe = (e: unknown) => e instanceof Error ? e.message : String(e)

function restore(): Job[] {
  try {
    const saved: Job[] = JSON.parse(localStorage.getItem(storage) ?? "[]")
    return saved.filter(j => j && [1, 2].includes(j.chapter) && typeof j.title === "string" &&
      typeof j.key === "string" && (!j.size || typeof j.size === "string") && typeof j.path === "string" && /^[a-f0-9]{64}$/i.test(j.hash ?? "") &&
      ["online", "update", "repair"].includes(j.mode))
      .map(j => ({ ...j, paused: true, failure: undefined, percent: Number.isFinite(j.percent) ? Math.min(97, Math.max(0, j.percent)) : 0 }))
  } catch {
    return []
  }
}

export function useDownloads({ busy, blocked, offline, refresh, notice, error }: Options) {
  const [queue, setQueue] = useState(restore)
  const [active, setActive] = useState<Job>()
  const [task, setTask] = useState<Task | null>(null)
  const [stopping, setStopping] = useState(false)
  const [recent, setRecent] = useState<string[]>([])
  const intent = useRef<"pause" | "cancel" | null>(null)
  const progress = useRef(0)
  const pending = queue.find(j => !j.paused && (!offline || j.mode === "remove"))
  const paused = queue.find(j => j.paused)

  useEffect(() => {
    try {
      localStorage.setItem(storage, JSON.stringify(queue.filter(j => j.mode !== "remove")))
    } catch {}
  }, [queue])

  useEffect(() => subscribe(t => {
    if (!busy.current) return
    progress.current = t.percent
    setTask(t)
  }, () => error("Poczekaj na zakończenie operacji lub ją anuluj.")), [busy, error])

  const percent = task?.percent ?? paused?.percent
  const bar = task ? (task.percent ? ProgressBarStatus.Normal : ProgressBarStatus.Indeterminate)
    : paused ? ProgressBarStatus.Paused : ProgressBarStatus.None
  useEffect(() => {
    if (!native) return
    void getCurrentWindow().setProgressBar({ status: bar, progress: percent ?? 0 }).catch(() => {})
  }, [bar, percent])

  function enqueue(item: Chapter, mode: Mode, path: string) {
    const job: Job = {
      key: item.key, chapter: item.id, title: item.title, path, mode,
      hash: item.release?.sha256, size: item.release?.size, paused: false, percent: 0,
    }
    setQueue(list => list.some(j => j.chapter === job.chapter) ? list : [...list, job])
  }

  function forget(job: Job) {
    setQueue(list => list.filter(j => j !== job))
  }

  async function discard(job: Job) {
    if (job.hash && job.mode !== "remove") {
      try {
        await invoke("discard_partial", { chapter: job.chapter, expected: job.path, sha256: job.hash })
      } catch (e) {
        error("Nie udało się usunąć częściowego pobrania. " + describe(e))
      }
    }
  }

  async function execute(job: Job) {
    busy.current = true
    intent.current = null
    progress.current = 0
    error("")
    setActive(job)
    setTask({ stage: "Przygotowanie…", percent: 0 })
    try {
      const changed = await change(job.mode, job.path, job.chapter, job.key, job.hash)
      const result = !changed ? "Pliki są poprawne" : {
        online: "Zainstalowano dubbing", update: "Zaktualizowano dubbing",
        repair: "Naprawiono dubbing", remove: "Przywrócono oryginalne pliki gry",
      }[job.mode]
      const text = job.title + " · " + result
      notice(text)
      setRecent(old => [text, ...old].slice(0, 3))
      forget(job)
    } catch (e) {
      const message = describe(e)
      const cancelled = message === "Anulowano operację."
      if (intent.current === "cancel" || job.mode === "remove") {
        if (intent.current === "cancel") await discard(job)
        forget(job)
        if (!cancelled) error(message)
      } else {
        const failure = cancelled ? undefined : message
        const saved = { ...job, paused: true, percent: progress.current, failure }
        setQueue(list => list.map(j => j === job ? saved : j))
        if (failure) error(message)
      }
    } finally {
      busy.current = false
      await refresh()
      setStopping(false)
      setTask(null)
      setActive(undefined)
    }
  }

  useEffect(() => {
    if (pending && !active && !blocked && !busy.current) void execute(pending)
  }, [pending, active, blocked, busy])

  async function interrupt(action: "pause" | "cancel") {
    if (intent.current || !busy.current || progress.current >= 98) return
    intent.current = action
    setStopping(true)
    try {
      await cancel()
    } catch (e) {
      intent.current = null
      setStopping(false)
      error(describe(e))
    }
  }

  function toggle(job: Job) {
    if (active === job) return interrupt("pause")
    setQueue(list => list.map(j => j === job ? { ...j, paused: !j.paused, failure: undefined } : j))
  }

  async function remove(job: Job) {
    if (active === job) return interrupt("cancel")
    forget(job)
    if (job.paused || job.percent > 0) await discard(job)
  }

  return { task, active, queue, recent, enqueue, toggle, remove, stopping, pausing: intent.current === "pause" }
}