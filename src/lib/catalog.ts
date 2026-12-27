export const artwork = [
  { key: "ch1", id: 1, art: "1bg_none.png", logo: "1logo3.png" },
  { key: "ch2", id: 2, art: "2bg_none.png", logo: "2logo.png" },
  { key: "ch3", id: 3, art: "playcare.webp", logo: "3logo.png" },
]
const labels = {
  available: "Dostępny",
  planned: "W planach",
  in_progress: "W produkcji",
  maintenance: "Przerwa techniczna",
  disabled: "Niedostępny",
}
export type Release = { version: string; url: string; sha256: string; size: string; space: number }
export type Chapter = (typeof artwork)[number] & {
  title: string
  accentColor: string
  background: { x: number; y: number; brightness: number; zoom: number }
  autoUpdate: boolean
  subtitle: string
  description: string
  label: string
  release?: Release
}
export type Story = { title: string; label: string; image: string; target: string }

function destination(value: unknown) {
  if (typeof value !== "string") return ""
  const target = value.trim()
  if (/^[a-zA-Z0-9_-]{1,48}$/.test(target)) return target
  try {
    const url = new URL(target)
    if (url.protocol === "https:" && !url.username && !url.password && !url.port &&
        url.hostname.includes(".") && !url.hostname.endsWith(".localhost") &&
        !/^[0-9.]+$/.test(url.hostname) && url.href.length <= 2048) return url.href
  } catch {}
  return ""
}

export function newsFrom(data: unknown): Story[] {
  if (!record(data) || !Array.isArray(data.games)) return []
  const game = data.games.find(g => record(g) && g.id === "pp")
  if (!record(game)) return []
  for (const flag of [data.newsEnabled, game.newsEnabled]) {
    if (flag !== undefined && flag !== true && flag !== "true") return []
  }
  return stories(game.news)
}

function stories(value: unknown): Story[] {
  if (!Array.isArray(value)) return []
  return value.flatMap(item => {
    if (!record(item) || typeof item.title !== "string" || !item.title.trim()) return []
    return [{
      title: item.title.trim().slice(0, 100),
      label: typeof item.label === "string" && item.label.trim() ? item.label.trim().slice(0, 32) : "Aktualności",
      image: image(item.image, ""),
      target: destination(item.url || item.link || item.target),
    }]
  }).slice(0, 10)
}

export type Catalog = {
  news: Story[]
  title: string
  chapters: Chapter[]
  defaultChapter: string
  links: { forum: string; discord: string }
}

function background(value: unknown) {
  const options = record(value) ? value : {}
  const number = (key: string, fallback: number, min: number, max: number) => {
    const n = options[key]
    return typeof n === "number" && Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : fallback
  }
  return {
    x: number("x", 50, 0, 100),
    y: number("y", 50, 0, 100),
    zoom: number("zoom", 1, 1, 2),
    brightness: number("brightness", 1.17, 0.3, 1.8),
  }
}

function image(value: unknown, fallback: string) {
  if (typeof value === "string" && /^https:\/\/r2\.retii\.dev\/(?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_.-]+\.(png|webp|jpe?g)(?:\?v=[a-zA-Z0-9_.-]+)?$/i.test(value)) return value
  return typeof value === "string" && /^[a-zA-Z0-9_-]+\.(png|webp|jpg)$/i.test(value) ? value : fallback
}

function community(value: unknown, fallback: string) {
  return typeof value === "string" &&
    /^https:\/\/(?:fabrykamodow\.pl|dc\.fabrykamodow\.pl|discord\.gg|discord\.com)\/[a-zA-Z0-9_./-]*$/.test(value)
    ? value : fallback
}

function requireValid(value: unknown): asserts value {
  if (!value) throw new Error("Nieprawidłowy katalog.")
}
function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null
}
function name(value: unknown) {
  requireValid(typeof value === "string" && value.trim() && value.length <= 48)
  return value.trim()
}
function checksum(value: unknown): value is string {
  return typeof value === "string" && /^[a-f0-9]{64}$/i.test(value)
}
function release(value: unknown): Release {
  requireValid(record(value))
  const { url, version, bytes, sha256, files } = value
  requireValid(typeof url === "string" && /^https:\/\/r2\.retii\.dev\/(?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_.-]+\.zip$/.test(url))
  requireValid(
    typeof bytes === "number" &&
      Number.isSafeInteger(bytes) &&
      bytes > 0 &&
      bytes <= 8589934592 &&
      checksum(sha256),
  )
  requireValid(
    Array.isArray(files) &&
      files.length &&
      files.some((f) => record(f) && typeof f.path === "string" && f.path.startsWith("Paks/")),
  )
  let unpacked = 0
  const seen = new Set<string>()
  for (const file of files) {
    requireValid(
      record(file) &&
        checksum(file.sha256) &&
        typeof file.bytes === "number" &&
        Number.isSafeInteger(file.bytes) &&
        file.bytes >= 0 &&
        typeof file.path === "string" &&
        /^(Movies\/[\w ().-]+\.mp4|Paks\/[\w .-]+_[Pp]\.pak)$/.test(file.path),
    )
    requireValid(!seen.has(file.path.toLowerCase()))
    unpacked += file.bytes
    requireValid(unpacked <= 17179869184)
    seen.add(file.path.toLowerCase())
  }
  const gb = bytes >= 1e9
  const size =
    (bytes / (gb ? 1e9 : 1e6)).toLocaleString("pl-PL", { maximumFractionDigits: 2 }) +
    (gb ? " GB" : " MB")
  return { version: name(version), url, sha256, size, space: Math.ceil((bytes + unpacked) / 1e9) }
}

export function catalog(data: unknown): Catalog {
  requireValid(record(data) && Array.isArray(data.games))
  const games = data.games.filter((g) => record(g) && g.id === "pp")
  requireValid(games.length === 1)
  const game = games[0]
  requireValid(record(game) && Array.isArray(game.mods))
  const chapters: Chapter[] = []
  for (const mod of game.mods) {
    requireValid(record(mod))
    const entry = artwork.find((a) => a.key === (mod.chapter ?? mod.id))
    if (!entry) continue
    requireValid(
      typeof mod.id === "string" && /^[a-zA-Z0-9_-]{1,48}$/.test(mod.id) &&
        !chapters.some((c) => c.key === mod.id) &&
        typeof mod.status === "string" &&
        Object.prototype.hasOwnProperty.call(labels, mod.status),
    )
    const label = labels[mod.status as keyof typeof labels]
    requireValid(mod.status !== "available" || entry.id === 1 || entry.id === 2)
    chapters.push({
      ...entry,
      key: mod.id,
      art: image(record(mod.background) ? mod.background.url : mod.background, image(mod.art, entry.art)),
      background: background(mod.background),
      accentColor: typeof mod.accentColor === "string" && /^#[a-f0-9]{6}$/i.test(mod.accentColor)
        ? mod.accentColor : ["#398aff", "#ed253e", "#9865eb"][entry.id - 1],
      logo: image(mod.logo, entry.logo),
      autoUpdate: mod.autoUpdate !== false,
      title: name(mod.title),
      subtitle: name(mod.subtitle),
      label,
      description: typeof mod.description === "string" ? mod.description.trim() : "",
      release: mod.status === "available" ? release(mod.release) : undefined,
    })
  }
  requireValid(chapters.length)
  const links = record(game.links) ? game.links : {}
  return {
    title: name(game.title),
    news: newsFrom(data),
    chapters,
    defaultChapter: typeof game.defaultChapter === "string" ? game.defaultChapter : "ch2",
    links: {
      forum: community(links.forum, "https://fabrykamodow.pl/forum"),
      discord: community(links.discord, "https://dc.fabrykamodow.pl/"),
    },
  }
}