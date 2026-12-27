import { LoaderCircle, Minus, WifiOff, X } from "lucide-react"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { native } from "@/lib/launcher"
import type { Connection } from "@/lib/useLauncher"

export function WindowControls({ connection }: { connection?: Connection }) {
  if (!native && !connection?.offline) return null
  return (
    <div className="windows" data-tauri-drag-region="">
      {connection?.offline && (
        <button className="reconnect" type="button" disabled={connection.checking}
          title="Tryb offline · Połącz ponownie" onClick={connection.reconnect}>
          {connection.checking ? <LoaderCircle className="animate-spin" /> : <WifiOff />}
          {connection.checking ? "Łączenie…" : "Przejdź online"}
        </button>
      )}
      {native && (
        <>
          <button
            type="button"
            aria-label="Minimalizuj"
            title="Minimalizuj"
            onClick={() => void getCurrentWindow().minimize()}
          >
            <Minus />
          </button>
          <button
            type="button"
            aria-label="Zamknij launcher"
            title="Zamknij"
            onClick={() => void getCurrentWindow().close()}
          >
            <X />
          </button>
        </>
      )}
    </div>
  )
}