import {
  ArrowUpRight,
  CircleCheck,
  Download,
  FolderSearch,
  Headphones,
  LoaderCircle,
  LockKeyhole,
  Monitor,
  Play,
  RotateCcw,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Progress } from "@/components/ui/progress"
import { native } from "@/lib/launcher"
import type { Launcher } from "@/lib/useLauncher"

function Transfer({ ui }: { ui: Launcher }) {
  const { task, stop, stopping } = ui
  if (!task) return null
  const stats = task.transfer
  const speed = (n: number) =>
    n.toLocaleString("pl-PL", { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + " MB/s"
  const eta =
    stats &&
    (stats.seconds >= 60 ? Math.floor(stats.seconds / 60) + "m " : "") + (stats.seconds % 60) + "s"
  return (
    <div className="transfer" role="status">
      <div>
        <strong>{stopping ? "Anulowanie…" : task.stage}</strong>
        <span>{task.percent}%</span>
      </div>
      <Progress aria-label={task.stage} value={task.percent} />
      {stats && (
        <div className="rates">
          <span>
            Pobieranie <b>{speed(stats.download)}</b>
          </span>
          <span>
            Zapis <b>{speed(stats.write)}</b>
          </span>
          <span>
            Pozostało{" "}
            <b>
              {Math.ceil(stats.remaining / 1e6)} MB · {eta}
            </b>
          </span>
        </div>
      )}
      <Button variant="outline" onClick={stop} disabled={stopping || task.percent >= 98}>
        Anuluj
      </Button>
    </div>
  )
}

function controls(ui: Launcher) {
  const { chapter, loading, game, detected, installed, hasUpdate, show, visit, canInstall } = ui
  const name = chapter.title.toLocaleLowerCase("pl")
  if (loading && !game.path && native)
    return {
      icon: <LoaderCircle className="animate-spin" />,
      title: "Sprawdzanie plików gry",
      body: "Wyszukiwanie bibliotek Steam…",
    }
  if (game.running === chapter.id)
    return {
      icon: <Play />,
      positive: true,
      title: chapter.title,
      body: hasUpdate && chapter.id === 2 ? "Aktualizacja dostępna po zakończeniu gry." : "Sesja w toku",
      action: (
        <Button className="cta" disabled>
          Gra uruchomiona
        </Button>
      ),
    }
  if (chapter.id === 2 && game.state === "recovery")
    return {
      icon: <RotateCcw />,
      title: "Przerwana instalacja",
      body: "Przywróć pliki gry, aby ponowić instalację.",
      action: (
        <Button className="cta" onClick={() => show("remove")}>
          <RotateCcw />
          Przywróć pliki
        </Button>
      ),
    }
  if (chapter.id === 2 && installed)
    return {
      icon: <CircleCheck />,
      positive: true,
      title: hasUpdate
        ? "Dostępna aktualizacja"
        : game.state === "manual"
        ? "Instalacja ręczna"
        : "Dubbing zainstalowany",
      body: hasUpdate ? (
        <button onClick={() => show("folder")}>
          Zarządzaj wydaniem <ArrowUpRight />
        </button>
      ) : (
        "Uruchom grę i wybierz " + name + "."
      ),
      action: hasUpdate ? (
        <Button className="cta" disabled={loading} onClick={() => ui.run("update")}>
          <Download />
          Aktualizuj
        </Button>
      ) : (
        <Button className="cta" onClick={() => visit("steam")}>
          <Play fill="currentColor" />
          Uruchom grę
        </Button>
      ),
    }
  if (!chapter.release)
    return {
      icon: <Headphones />,
      title: chapter.label,
      body:
        chapter.description ||
        (game.chapters?.[chapter.id - 1]
          ? "Rozdział jest zainstalowany."
          : "Dubbing nie jest jeszcze dostępny do pobrania."),
      action: (
        <Button variant="outline" className="cta" onClick={() => visit("discord")}>
          Śledź na Discordzie
          <ArrowUpRight />
        </Button>
      ),
    }
  if (!native)
    return {
      icon: <Monitor />,
      title: "Instalacja w aplikacji Windows",
      body: "W przeglądarce możesz pobrać archiwum dubbingu.",
      action: (
        <Button className="cta" onClick={() => visit("download")}>
          <Download />
          Pobierz ZIP
        </Button>
      ),
    }
  if (!detected)
    return {
      icon: <FolderSearch />,
      missing: true,
      title: "Nie wykryto rozdziału 2",
      body: (
        <>
          <button onClick={() => visit("library")}>
            Otwórz Steam <ArrowUpRight />
          </button>{" "}
          lub{" "}
          <button disabled={loading} onClick={() => ui.refresh(true)}>
            wskaż folder gry
          </button>
        </>
      ),
      action: (
        <Button className="cta" disabled>
          <LockKeyhole />
          Zainstaluj
        </Button>
      ),
    }
  return {
    icon: <CircleCheck />,
    positive: true,
    title: "Wykryto rozdział 2",
    body: "Polski dubbing jest gotowy do pobrania.",
    action: (
      <Button className="cta" disabled={!canInstall} onClick={() => show("setup")}>
        <Download />
        Zainstaluj
      </Button>
    ),
  }
}

export function ActionBar({ ui }: { ui: Launcher }) {
  if (ui.task)
    return (
      <section className="dock">
        <Transfer ui={ui} />
      </section>
    )
  const item = controls(ui)
  return (
    <section className="dock" aria-label="Instalacja">
      <div className={"signal " + (item.positive ? "success" : item.missing ? "waiting" : "")}>
        {item.icon}
      </div>
      <div className="statusText" aria-live="polite">
        <strong>{item.title}</strong>
        <div>{item.body}</div>
      </div>
      {item.action}
    </section>
  )
}