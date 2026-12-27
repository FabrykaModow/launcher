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
import { DownloadControls } from "./Downloads"
import { Button } from "@/components/ui/button"
import { Progress } from "@/components/ui/progress"
import { native } from "@/lib/launcher"
import type { Launcher } from "@/lib/useLauncher"

function Transfer({ ui }: { ui: Launcher }) {
  const { task, active, stopping, pausing } = ui.downloads
  if (!task || !active) return null
  const stats = task.transfer
  const speed = (n: number) =>
    n.toLocaleString("pl-PL", { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + " MB/s"
  const eta =
    stats &&
    (stats.seconds >= 60 ? Math.floor(stats.seconds / 60) + "m " : "") + (stats.seconds % 60) + "s"
  return (
    <div className="transfer" role="status">
      <div>
        <strong>{stopping ? pausing ? "Wstrzymywanie…" : "Anulowanie…" : task.stage}</strong>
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
      <DownloadControls ui={ui} job={active} />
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
  if (ui.queued && !(ui.offline && detected && !ui.task))
    return {
      icon: <Download />,
      title: ui.queued.failure ? "Pobieranie przerwane" : ui.queued.paused ? "Wstrzymano pobieranie" : "W kolejce",
      body: ui.queued.title + " · " + ui.queued.percent + "%",
      action: <Button variant="outline" onClick={() => show("downloads")}>Zarządzaj pobieraniem</Button>,
    }
  if (game.running === chapter.id)
    return {
      icon: <Play />,
      positive: true,
      title: chapter.title,
      body: hasUpdate ? "Aktualizacja dostępna po zakończeniu gry." : "Sesja w toku",
      action: (
        <Button className="cta" disabled>
          Gra uruchomiona
        </Button>
      ),
    }
  if (game.state === "recovery")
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
  if (ui.offline && !detected)
    return {
      icon: <FolderSearch />,
      missing: true,
      title: "Nie wykryto rozdziału " + chapter.id,
      body: "Wskaż folder z zainstalowaną grą.",
      action: (
        <Button className="cta" variant="outline" disabled={loading || !!ui.downloads.queue.length} onClick={() => ui.refresh(true)}>
          Wybierz folder
        </Button>
      ),
    }
  if (!ui.offline && ui.otherMod && chapter.release)
    return {
      icon: <Headphones />,
      title: ui.installedTitle ? "Zainstalowano: " + ui.installedTitle : "Zainstalowano inny dubbing",
      body: "Usuń obecny dubbing, aby zainstalować wybraną wersję.",
      action: (
        <Button variant="outline" className="cta" disabled={loading} onClick={() => show("remove")}>
          Usuń obecny dubbing
        </Button>
      ),
    }
  if (installed || ui.offline)
    return {
      icon: <CircleCheck />,
      positive: true,
      title: ui.offline && !installed
        ? ui.otherMod && ui.installedTitle ? "Zainstalowano: " + ui.installedTitle : "Rozdział " + chapter.id + " jest zainstalowany"
        : hasUpdate
        ? "Dostępna aktualizacja"
        : game.state === "manual"
        ? "Instalacja ręczna"
        : "Dubbing zainstalowany",
      body: ui.offline ? (game.direct_launch ? "Możesz grać offline." : "Uruchom grę przez Steam w trybie offline.") : hasUpdate ? (
        <button onClick={() => show("folder")}>
          Zarządzaj wydaniem <ArrowUpRight />
        </button>
      ) : (
        game.direct_launch ? "Uruchom bezpośrednio " + name + "." : "Uruchom grę i wybierz " + name + "."
      ),
      action: hasUpdate ? (
        <Button className="cta" disabled={loading || ui.starting} onClick={() => ui.run("update")}>
          <Download />
          Aktualizuj
        </Button>
      ) : (
        <Button className="cta" disabled={loading || !!ui.task || ui.starting || !!game.running} onClick={ui.play}>
          <Play fill="currentColor" />
          {ui.starting ? "Uruchamianie…" : game.running ? "Gra uruchomiona" : game.direct_launch ? "Zagraj" : "Uruchom grę"}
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
      title: "Nie wykryto rozdziału " + chapter.id,
      body: (
        <>
          <button onClick={() => visit("library")}>
            Otwórz Steam <ArrowUpRight />
          </button>{" "}
          lub{" "}
          <button disabled={loading || !!ui.downloads.queue.length} onClick={() => ui.refresh(true)}>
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
    title: "Wykryto rozdział " + chapter.id,
    body: "Polski dubbing jest gotowy do pobrania.",
    action: (
      <Button className="cta" disabled={!canInstall} onClick={() => show("setup")}>
        <Download />
        {ui.task ? "Dodaj do kolejki" : "Zainstaluj"}
      </Button>
    ),
  }
}

export function ActionBar({ ui }: { ui: Launcher }) {
  if (ui.task && ui.downloads.active?.key === ui.chapter.key)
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