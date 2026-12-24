const artwork = [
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
  subtitle: string
  description: string
  label: string
  release?: Release
}
export type Catalog = { title: string; chapters: Chapter[] }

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
  requireValid(typeof url === "string" && /^https:\/\/r2\.retii\.dev\/[a-zA-Z0-9_.-]+\.zip$/.test(url))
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
    const entry = artwork.find((a) => a.key === mod.id)
    if (!entry) continue
    requireValid(
      !chapters.some((c) => c.id === entry.id) &&
        typeof mod.status === "string" &&
        Object.prototype.hasOwnProperty.call(labels, mod.status),
    )
    const label = labels[mod.status as keyof typeof labels]
    requireValid(mod.status !== "available" || entry.id === 1 || entry.id === 2)
    chapters.push({
      ...entry,
      title: name(mod.title),
      subtitle: name(mod.subtitle),
      label,
      description: typeof mod.description === "string" ? mod.description.trim() : "",
      release: mod.status === "available" ? release(mod.release) : undefined,
    })
  }
  requireValid(chapters.length)
  return { title: name(game.title), chapters }
}