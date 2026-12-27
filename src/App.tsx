import { useLayoutEffect } from "react"
import { artworkUrl } from "@/lib/launcher"
import { CheckCircle2, HardDrive, Monitor, Tag, TriangleAlert, X } from "lucide-react"
import { Footer, Header } from "@/components/Navigation"
import { News } from "@/components/News"
import { ActionBar } from "@/components/ActionBar"
import { Panels } from "./Panels"
import { useLauncher, type Connection } from "@/lib/useLauncher"
import { artwork, type Catalog } from "@/lib/catalog"

export default function App({ version, library, connection }: { library: Catalog; version: string; connection: Connection }) {
  const ui = useLauncher(library, connection)
  const { chapter, notice, error, panel, dismiss } = ui
  const { release, accentColor, background } = chapter
  useLayoutEffect(() => {
    const style = document.documentElement.style
    const rgb = [1, 3, 5].map(i => parseInt(accentColor.slice(i, i + 2), 16) / 255)
    const [r, g, b] = rgb.map(n => n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4)
    const light = 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.179
    style.setProperty("--color-primary", accentColor)
    style.setProperty("--color-primary-foreground", light ? "#08080c" : "#ffffff")
    style.setProperty("--color-ring", accentColor)
    return () => {
      for (const key of ["--color-primary", "--color-primary-foreground", "--color-ring"]) style.removeProperty(key)
    }
  }, [accentColor])
  const localArt = (url: string, local?: string) =>
    ui.offline && url.startsWith("https://") ? "/art/" + local : artworkUrl(url)
  const fallback = artwork.find(item => item.id === chapter.id)
  function recover(img: HTMLImageElement, file?: string) {
    if (file && img.getAttribute("src") !== "/art/" + file) img.src = "/art/" + file
  }
  return (
    <div className="app">
      <Header ui={ui} />
      <main>
        <div key={chapter.key} className={"scene scene-" + chapter.id}>
          <img
            className="art"
            onError={e => recover(e.currentTarget, fallback?.art)}
            src={localArt(chapter.art, fallback?.art)}
            style={{
              left: (chapter.id === 3 ? 12 : 17) + (50 - background.x) * 0.42 + "%",
              top: -background.y * 0.14 + "%",
              objectPosition: background.x + "% " + background.y + "%",
              transformOrigin: background.x + "% " + background.y + "%",
              scale: background.zoom,
              filter: "brightness(" + background.brightness + ")",
            }}
            alt=""
          />
          <section className="hero">
            <img
              className="mark"
              onError={e => recover(e.currentTarget, fallback?.logo)}
              src={localArt(chapter.logo, fallback?.logo)}
              alt={library.title + " · Polski dubbing"}
            />
            <div className="eyebrow">{chapter.title}</div>
            <h1>{chapter.subtitle}</h1>
            <div className="meta">
              <span>
                <Monitor />
                Windows
              </span>
              {release && !ui.offline && (
                <>
                  <span>
                    <Tag />
                    Wersja {release.version}
                  </span>
                  <span>
                    <HardDrive />
                    {release.size}
                  </span>
                </>
              )}
            </div>
          </section>
        </div>
        {!ui.offline && library.news.length > 0 && <News key={JSON.stringify(library.news)} ui={ui} />}
        <ActionBar ui={ui} />
        {!panel && !error && !notice && connection.message && <div className="toast" role="status">{connection.message}</div>}
        {!panel && (error || notice) && (
          <div className="toast" role={error ? "alert" : "status"}>
            {error ? <TriangleAlert /> : <CheckCircle2 />}
            <span>{error || notice}</span>
            <button className="icon" aria-label="Zamknij komunikat" onClick={dismiss}>
              <X />
            </button>
          </div>
        )}
      </main>
      <Footer ui={ui} version={version} />
      <Panels ui={ui} version={version} />
    </div>
  )
}