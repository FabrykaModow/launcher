import { artworkUrl } from "@/lib/launcher"
import { useEffect, useState } from "react"
import { ArrowUpRight, ChevronRight } from "lucide-react"
import type { Launcher } from "@/lib/useLauncher"
import "@/styles/news.css"

export function News({ ui }: { ui: Launcher }) {
  const { news, chapters } = ui.library
  const [index, setIndex] = useState(0)
  const [hover, setHover] = useState(false)
  const [focused, setFocused] = useState(false)
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches
  const story = news[index]
  const target = chapters.find(item => item.key === story.target)
  const url = story.target.startsWith("https://")
  const external = url || story.target === "forum" || story.target === "discord"
  const hidden = !!(ui.notice || ui.error)
  const rotate = news.length > 1 && !focused && !reducedMotion && !hover && !hidden && !ui.panel && !ui.task

  useEffect(() => {
    if (!rotate) return
    const timer = window.setTimeout(() => setIndex(i => (i + 1) % news.length), 7000)
    return () => window.clearTimeout(timer)
  }, [rotate, index, news.length])

  function activate() {
    if (url) ui.visitNews(story.target)
    else if (story.target === "forum" || story.target === "discord") ui.visit(story.target)
    else if (target) ui.select(target)
  }

  return (
    <aside className="newsBox" aria-label="Aktualności" aria-roledescription="karuzela"
      hidden={hidden} onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}
      onFocus={e => setFocused(e.target.matches(":focus-visible"))} onBlur={() => setFocused(false)}>
      <button key={index} className="newsStory" title={url ? story.target : undefined} onClick={activate}
        disabled={(!target && !external) || !!ui.task || ui.starting}
        aria-label={story.label + " · " + story.title}>
        {story.image && <img alt="" src={artworkUrl(story.image)}
          onError={e => { e.currentTarget.hidden = true }} />}
        <span>{story.label}</span>
        <strong>{story.title}</strong>
        {external ? <ArrowUpRight /> : target ? <ChevronRight /> : null}
      </button>
      {news.length > 1 && (
        <div className="newsDots">
          {news.map((item, i) => (
            <button key={i} aria-label={(i + 1) + ". " + item.title}
              aria-current={index === i ? "true" : undefined} onClick={() => setIndex(i)} />
          ))}
        </div>
      )}
    </aside>
  )
}