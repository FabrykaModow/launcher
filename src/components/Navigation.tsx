import {
  ChevronDown,
  CircleHelp,
  FolderOpen,
  Download,
  Layers,
  MessagesSquare,
  RefreshCw,
  Settings,
} from "lucide-react"
import { WindowControls } from "./WindowBar"
import type { Launcher } from "@/lib/useLauncher"

function DiscordIcon() {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M20 5a18 18 0 0 0-5-1.6l-.6 1.3a18 18 0 0 0-4.8 0L9 3.4A18 18 0 0 0 4 5C1.4 8.9.4 13 .8 17.1c1.8 1.4 3.6 2.2 5.6 2.8l1.2-1.8-1.9-.9.5-.4a13.6 13.6 0 0 0 11.6 0l.5.4-1.9.9 1.2 1.8c2-.6 3.8-1.4 5.6-2.8.4-4.8-1-8.8-3.2-12.1ZM8.1 14.8c-1.2 0-2.1-1.1-2.1-2.5s.9-2.5 2.1-2.5 2.2 1.1 2.2 2.5-.9 2.5-2.2 2.5Zm7.8 0c-1.3 0-2.2-1.1-2.2-2.5s1-2.5 2.2-2.5 2.1 1.1 2.1 2.5-.9 2.5-2.1 2.5Z" />
    </svg>
  )
}

export function Header({ ui }: { ui: Launcher }) {
  const { show, visit, task } = ui
  return (
    <header data-tauri-drag-region="">
      <img className="brand" src="/art/fabryka.webp" alt="Fabryka Modów" />
      <span className="divider" />
      <button className="library" onClick={() => show("library")}>
        <Layers />
        Biblioteka
        <ChevronDown />
      </button>
      <nav>
        <button className="downloadsLink" onClick={() => show("downloads")} aria-label="Pobieranie">
          <Download />
          {task ? task.percent + "%" : "Pobieranie"}
          {ui.downloads.queue.length > 0 && <span>{ui.downloads.queue.length}</span>}
        </button>
        {ui.offline ? <span className="offlineStatus">Tryb offline</span> : (
          <>
            <button onClick={() => visit("forum")}>
              <MessagesSquare />
              Forum
            </button>
            <button onClick={() => visit("discord")}>
              <DiscordIcon />
              Discord
            </button>
          </>
        )}
        <button
          className="icon"
          title="Ustawienia"
          aria-label="Ustawienia"
          disabled={!!task}
          onClick={() => show("settings")}
        >
          <Settings />
        </button>
      </nav>
      <WindowControls connection={ui.connection} />
    </header>
  )
}

export function Footer({ ui, version }: { ui: Launcher; version: string }) {
  const { game, show, task, refresh, loading } = ui
  return (
    <footer>
      <button disabled={!!task} onClick={() => show("folder")}>
        <FolderOpen />
        {game.state === "installed" || game.state === "manual" ? "Zarządzaj instalacją" : "Folder gry"}
      </button>
      <button disabled={!!task} onClick={() => show("help")}>
        <CircleHelp />
        Pomoc
      </button>
      <div className="build">
        <span>v{version}</span>
        <button
          type="button"
          className="icon"
          title="Odśwież stan gry"
          aria-label="Odśwież stan gry"
          disabled={loading || !!task}
          onClick={() => void refresh(false, true)}
        >
          <RefreshCw className={loading ? "animate-spin" : ""} />
        </button>
      </div>
    </footer>
  )
}