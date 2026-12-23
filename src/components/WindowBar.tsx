import { Minus, X } from "lucide-react"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { native } from "@/lib/launcher"

export function WindowControls() {
  if (!native) return null
  return (
    <div className="windows" data-tauri-drag-region="">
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
    </div>
  )
}