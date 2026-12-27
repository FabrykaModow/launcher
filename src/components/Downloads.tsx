import type { CSSProperties } from "react"
import { CheckCircle2, Download, Pause, Play, X } from "lucide-react"
import type { Launcher } from "@/lib/useLauncher"
import { Button } from "./ui/button"
import { DialogDescription, DialogTitle } from "./ui/dialog"
import { Progress } from "./ui/progress"
import "@/styles/downloads.css"

type Job = Launcher["downloads"]["queue"][number]

export function DownloadControls({ ui, job }: { ui: Launcher; job: Job }) {
  const { active, stopping, task, toggle, remove } = ui.downloads
  const working = active === job
  const locked = working && (stopping || (task?.percent ?? 0) >= 98)
  const action = job.paused ? job.failure ? "Ponów" : "Wznów" : "Wstrzymaj"
  return (
    <div className="downloadControls">
      {job.mode !== "remove" && (!working || (task?.percent ?? 0) < 65) && (
        <Button size="icon-sm" variant="outline" aria-label={action} title={action}
          disabled={locked || (job.paused && ui.offline)} onClick={() => toggle(job)}>
          {job.paused ? <Play /> : <Pause />}
        </Button>
      )}
      <Button size="icon-sm" variant="outline" aria-label="Anuluj" title="Anuluj"
        disabled={locked} onClick={() => remove(job)}>
        <X />
      </Button>
    </div>
  )
}

export function Downloads({ ui }: { ui: Launcher }) {
  const { active, queue, task, recent, stopping, pausing } = ui.downloads
  const ordered = active ? [active, ...queue.filter(item => item !== active && item.key !== active.key)] : queue
  return (
    <>
      <DialogTitle>Pobieranie</DialogTitle>
      <DialogDescription>
        {ui.offline ? "Połącz się z serwerem, aby wznowić pobieranie." :
          "Wybierz kolejny rozdział w bibliotece, aby dodać go do kolejki."}
      </DialogDescription>
      <div className="downloadList">
        {!ordered.length && !recent.length && (
          <div className="emptyQueue"><Download />Brak aktywnych pobrań</div>
        )}
        {ordered.map(job => {
          const chapter = ui.library.chapters.find(c => c.key === job.key)
          const working = job === active
          const percent = working && task ? task.percent : job.percent
          const stage = working ? stopping ? pausing ? "Wstrzymywanie…" : "Anulowanie…" : task?.stage
            : job.failure ? "Przerwano" : job.paused ? "Wstrzymano" : "W kolejce"
          return (
            <section key={job.key} className="downloadRow" aria-label={job.title}
              style={{ "--color-primary": chapter?.accentColor } as CSSProperties}>
              <div>
                <strong>{job.title}</strong>
                <small>{stage} · {percent}%{job.mode !== "remove" && job.size ? " · " + job.size : ""}</small>
              </div>
              <DownloadControls ui={ui} job={job} />
              <Progress aria-label={job.title} value={percent} />
              {working && task?.transfer && (
                <div className="downloadStats">
                  <span>{task.transfer.download.toLocaleString("pl-PL", { maximumFractionDigits: 1 })} MB/s</span>
                  <span>Pozostało {Math.ceil(task.transfer.remaining / 1e6)} MB</span>
                </div>
              )}
              {job.failure && <p>{job.failure}</p>}
            </section>
          )
        })}
        {recent.map((result, i) => <div key={i} className="finishedJob"><CheckCircle2 />{result}</div>)}
      </div>
      <Button variant="outline" onClick={() => ui.show("library")}>Otwórz bibliotekę</Button>
    </>
  )
}