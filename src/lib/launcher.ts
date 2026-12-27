import type { Catalog, Release } from "./catalog"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

type Installation = {
  direct_launch?: boolean
  state: "missing" | "ready" | "installed" | "manual" | "recovery"
  installed_version?: string | null
  installed_mod?: string | null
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
export function artworkUrl(file: string) {
  return file.startsWith("https://") ? file : "/art/" + file
}
export async function setPresence(enabled: boolean) {
  if (native) await invoke<void>("set_presence", { enabled })
}
const steamLinks = {
  steam: "steam://rungameid/1721470",
  library: "steam://nav/games/details/1721470",
}
export type LinkKey = keyof typeof steamLinks | keyof Catalog["links"] | "download"
export async function open(key: LinkKey, links: Catalog["links"], release?: Release) {
  if (key === "download" && !release) throw new Error("Brak wydania.")
  const url = key === "forum" || key === "discord" ? links[key] : undefined
  if (native) return invoke<void>("open_link", { key, url })
  window.open(key === "download" ? release?.url : { ...links, ...steamLinks }[key], "_blank", "noopener,noreferrer")
}
export async function openNews(url: string) {
  if (!url.startsWith("https://")) throw new Error("Nieprawidłowy adres wiadomości.")
  if (native) return invoke<void>("open_link", { key: "news", url })
  window.open(url, "_blank", "noopener,noreferrer")
}
export const playChapter = (chapter: number, expected: string) => invoke<void>("play", { chapter, expected })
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
export const change = (mode: Mode, expected: string, chapter: number, modId: string, sha256?: string) =>
  invoke<boolean>("change", { mode, expected, chapter, modId, sha256 })
export const cancel = () => invoke<void>("cancel")