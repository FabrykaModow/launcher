import type { Release } from "./catalog"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

type Installation = {
  state: "missing" | "ready" | "installed" | "manual" | "recovery"
  installed_version?: string | null
  installed_hash?: string | null
}
export type Status = {
  path: string
  chapters?: boolean[]
  steam: boolean
  running?: number | null
  installations?: Installation[]
}
export type Mode = "online" | "update" | "repair" | "remove"
type Transfer = { download: number; write: number; seconds: number; remaining: number }
export type Task = { stage: string; percent: number; transfer?: Transfer }
export const missing: Status = { path: "", steam: false }
export const native = isTauri()
export async function setPresence(enabled: boolean) {
  if (native) await invoke<void>("set_presence", { enabled })
}
const links = {
  forum: "https://fabrykamodow.pl/forum",
  discord: "https://dc.fabrykamodow.pl",
  download: "",
  steam: "steam://rungameid/1721470",
  library: "steam://nav/games/details/1721470",
}
export type LinkKey = keyof typeof links
export async function open(key: LinkKey, release?: Release) {
  if (key === "download" && !release) throw new Error("Brak wydania.")
  if (native) return invoke<void>("open_link", { key })
  window.open(key === "download" ? release?.url : links[key], "_blank", "noopener,noreferrer")
}
export const playing = () => (native ? invoke<number | null>("running_chapter") : Promise.resolve(null))
export function read(choose = false) {
  if (!native) {
    if (choose) throw new Error("Wybór folderu jest dostępny w aplikacji Windows.")
    return Promise.resolve(missing)
  }
  return invoke<Status>(choose ? "choose" : "inspect")
}
export function subscribe(update: (task: Task) => void, busy: () => void) {
  if (!native) return
  const off = Promise.all([
    listen<[string, number, Transfer?]>("progress", ({ payload: [stage, percent, transfer] }) =>
      update({ stage, percent, transfer }),
    ),
    listen("busy-close", busy),
  ])
  return () => {
    void off.then((list) => list.forEach((stop) => stop()))
  }
}
export const change = (mode: Mode, expected: string, chapter: number, sha256?: string) =>
  invoke<boolean>("change", { mode, expected, chapter, sha256 })
export const cancel = () => invoke<void>("cancel")