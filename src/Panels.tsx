import {
  BookOpen,
  Check,
  ChevronRight,
  Download,
  FolderOpen,
  Gamepad2,
  LoaderCircle,
  MessagesSquare,
  RefreshCw,
  Trash2,
  TriangleAlert,
} from "lucide-react"
import { Downloads } from "./components/Downloads"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogTitle, DialogDescription } from "@/components/ui/dialog"
import { native } from "@/lib/launcher"
import type { Launcher } from "@/lib/useLauncher"

function Library({ ui }: { ui: Launcher }) {
  return (
    <>
      <DialogTitle>Biblioteka</DialogTitle>
      <DialogDescription>{ui.library.title}</DialogDescription>
      <div className="chapters">
        {ui.library.chapters.map((item) => {
          const active = item.key === ui.chapter.key
          const info = ui.game.installations?.[item.id - 1]
          const job = ui.downloads.queue.find(j => j.key === item.key)
          const present = info?.state === "installed" && (info.installed_mod ?? "ch" + item.id) === item.key
          return (
            <button
              key={item.key}
              className="chapter"
              aria-current={active ? "page" : undefined}
              onClick={() => ui.select(item)}
            >
              <div>
                <strong>{item.title}</strong>
                <small>{item.subtitle}</small>
              </div>
              <span className="gameState" data-installed={!!present}>
                {job ? job.paused ? "Wstrzymano" : job === ui.downloads.active ? "W toku" : "W kolejce" : ui.loading ? "Sprawdzanie…" : present ? "Zainstalowany" : ui.offline ? "Niezainstalowany" : item.label}
              </span>
              {active ? <Check /> : <ChevronRight />}
            </button>
          )
        })}
      </div>
      <Button variant="outline" disabled={!!ui.task} onClick={() => ui.show("folder")}>
        <FolderOpen />
        Folder gry
      </Button>
    </>
  )
}

function Folder({ ui }: { ui: Launcher }) {
  const { game, release, loading, detected, refresh, visit, show, hasUpdate } = ui
  return (
    <>
      <DialogTitle>Folder gry</DialogTitle>
      <DialogDescription>{ui.library.title} · Steam</DialogDescription>
      {native && (
        <>
          <div className="folder">
            <FolderOpen />
            <div>
              <strong>Lokalizacja gry</strong>
              <p>{game.path || "Nie znaleziono folderu Poppy Playtime"}</p>
            </div>
            <Button variant="outline" size="sm" disabled={loading || !!ui.downloads.queue.length} onClick={() => refresh(true)}>
              {game.path ? "Zmień" : "Wybierz"}
            </Button>
          </div>
          <div className="inventory">
            {game.chapters?.map((value, i) => (
              <div key={i}>
                <span>Rozdział {i + 1}</span>
                <span className="gameState" data-installed={value}>
                  {value ? "Zainstalowany" : "Niezainstalowany"}
                </span>
              </div>
            ))}
          </div>
          {!detected && (
            <p>
              Zainstaluj wybrany rozdział w Steam lub wskaż folder Poppy Playtime.
            </p>
          )}
          <div className="row">
            {!detected && !ui.offline && (
              <Button onClick={() => visit("library")}>
                <Gamepad2 />
                Otwórz Steam
              </Button>
            )}
            <Button variant="outline" disabled={loading} onClick={() => refresh(false, true)}>
              {loading ? <LoaderCircle className="animate-spin" /> : <RefreshCw />}Wyszukaj ponownie
            </Button>
          </div>
        </>
      )}
      {game.state === "manual" && (
        <p>Wykryto ręczną instalację. Launcher pozostawi jej pliki bez zmian.</p>
      )}
      {!ui.offline && game.state === "installed" && !ui.otherMod && release && (
        <Button disabled={loading || ui.running || ui.starting || !!ui.queued} onClick={() => ui.run(hasUpdate ? "update" : "repair")}>
          <RefreshCw />
          {ui.running
            ? "Gra uruchomiona"
            : hasUpdate
            ? "Aktualizuj do wersji " + release.version
            : "Sprawdź i napraw"}
        </Button>
      )}
      {(game.state === "installed" || game.state === "recovery") && (
        <Button variant="outline" disabled={ui.running || ui.starting || !!ui.queued} onClick={() => show("remove")}>
          <Trash2 />
          {game.state === "recovery" ? "Przywróć pliki" : "Usuń dubbing"}
        </Button>
      )}
    </>
  )
}

function Content({ ui, version }: { ui: Launcher; version: string }) {
  const { panel, game, chapter, visit, show, run } = ui
  switch (panel) {
    case "downloads":
      return <Downloads ui={ui} />
    case "library":
      return <Library ui={ui} />
    case "folder":
      return <Folder ui={ui} />
    case "settings":
      return (
        <>
          <DialogTitle>Ustawienia</DialogTitle>
          <DialogDescription>Fabryka Modów · v{version}</DialogDescription>
          {native && (
            <button
              type="button"
              className="presenceSwitch"
              disabled={ui.offline}
              role="switch"
              aria-checked={!ui.offline && ui.sharing}
              onClick={ui.toggleSharing}
            >
              Pokaż aktywność na Discordzie
              <span aria-hidden="true" />
            </button>
          )}
          <button className="panelLink" onClick={() => show("folder")}>
            <FolderOpen />
            Folder gry
            <ChevronRight />
          </button>
          <button className="panelLink" onClick={() => show("help")}>
            <BookOpen />
            Pomoc i instalacja
            <ChevronRight />
          </button>
        </>
      )
    case "help":
      return (
        <>
          <DialogTitle>Pomoc</DialogTitle>
          <DialogDescription>Jak zainstalować polski dubbing?</DialogDescription>
          <ol>
            <li>Zainstaluj wybrany rozdział na Steam.</li>
            <li>Jeśli launcher nie wykryje gry, wskaż folder Poppy Playtime.</li>
            <li>Wybierz „Zainstaluj” i potwierdź pobranie dubbingu.</li>
            <li>Uruchom grę i wybierz rozdział.</li>
          </ol>
          {!ui.offline && <Button variant="outline" onClick={() => visit("forum")}>
            <MessagesSquare />
            Zapytaj na forum
          </Button>}
        </>
      )
    case "setup":
      return (
        <>
          <DialogTitle>Instalacja dubbingu</DialogTitle>
          <DialogDescription>
            {chapter.title} · Wersja {chapter.release?.version}
          </DialogDescription>
          <p>
            Przygotuj {chapter.release?.space} GB wolnego miejsca na dysku gry. Launcher zapisze kopię
            oryginalnych plików.
          </p>
          <div className="folder">
            <FolderOpen />
            <p>{game.path}</p>
          </div>
          {ui.running ? (
            <Button disabled>Gra uruchomiona</Button>
          ) : ui.canInstall || ui.loading ? (
            <>
              <Button disabled={!ui.canInstall} onClick={() => run("online")}>
                <Download />
                {ui.task ? "Dodaj do kolejki" : "Pobierz i zainstaluj"} · {chapter.release?.size}
              </Button>
            </>
          ) : (
            <Button onClick={() => show("folder")}>Sprawdź folder gry</Button>
          )}
        </>
      )
    case "remove":
      return (
        <>
          <DialogTitle>
            {game.state === "recovery" ? "Przywrócić pliki gry?" : ui.installedTitle ? "Usunąć dubbing „" + ui.installedTitle + "”?" : "Usunąć polski dubbing?"}
          </DialogTitle>
          <DialogDescription>
            {game.state === "recovery"
              ? "Launcher dokończy odzyskiwanie plików po przerwanej operacji."
              : "Launcher przywróci oryginalne pliki rozdziału z kopii zapasowej. Zapisy gry pozostaną bez zmian."}
          </DialogDescription>
          <Button disabled={ui.loading || ui.running || ui.starting || !!ui.queued} onClick={() => run("remove")}>
            {game.state === "recovery" ? "Odzyskaj pliki" : "Przywróć oryginalne pliki"}
          </Button>
          <Button variant="outline" onClick={() => show(null)}>
            Anuluj
          </Button>
        </>
      )
    default:
      return null
  }
}

export function Panels({ ui, version }: { ui: Launcher; version: string }) {
  return (
    <Dialog
      open={!!ui.panel}
      onOpenChange={(open) => {
        if (!open) ui.show(null)
      }}
    >
      <DialogContent className="panel">
        <Content ui={ui} version={version} />
        {ui.error ? (
          <div className="inlineError" role="alert">
            <TriangleAlert />
            {ui.error}
          </div>
        ) : ui.notice ? (
          <p role="status">{ui.notice}</p>
        ) : null}
      </DialogContent>
    </Dialog>
  )
}