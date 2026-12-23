import { CheckCircle2, HardDrive, Monitor, Tag, TriangleAlert, X } from "lucide-react"
import { Footer, Header } from "@/components/Navigation"
import { ActionBar } from "@/components/ActionBar"
import { Panels } from "./Panels"
import { useLauncher } from "@/lib/useLauncher"
import type { Catalog } from "@/lib/catalog"

export default function App({ version, library }: { library: Catalog; version: string }) {
  const ui = useLauncher(library)
  const { chapter, notice, error, panel, dismiss } = ui
  const { release } = chapter
  return (
    <div className="app">
      <Header ui={ui} />
      <main>
        <div key={chapter.key} className={"scene scene-" + chapter.id}>
          <img className="art" src={"/art/" + chapter.art} alt="" />
          <section className="hero">
            <img
              className="mark"
              src={"/art/" + chapter.logo}
              alt={library.title + " · Polski dubbing"}
            />
            <div className="eyebrow">{chapter.title}</div>
            <h1>{chapter.subtitle}</h1>
            <div className="meta">
              <span>
                <Monitor />
                Windows
              </span>
              {release && (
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
        <ActionBar ui={ui} />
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