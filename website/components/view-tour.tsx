"use client";

import { useRef, useState } from "react";

import { Media } from "./media";

const views = [
  {
    key: "1",
    title: "Files",
    text: "Up to six panels, a live preview, and git markers on every file.",
    media: "main.png",
  },
  {
    key: "2",
    title: "Dashboard",
    text: "Free space, throughput and latency per device, and memory pressure.",
    media: "dashboard.png",
  },
  {
    key: "4",
    title: "NAS",
    text: "SMB, NFS, SFTP, S3, WebDAV, FTP and rclone, with live reachability.",
    media: "nas.png",
  },
  {
    key: "5",
    title: "Usage",
    text: "Measure a folder once, then walk down to what is filling it.",
    media: "usage.png",
  },
  {
    key: ";",
    title: "Git menu",
    text: "Diff, stage, commit, log and blame for the marked files.",
    media: "git.png",
  },
  {
    key: "z g",
    title: "Thumbnail grid",
    text: "Folders of pictures and videos open as tiles.",
    media: "grid.png",
  },
];

/** The app's views as tabs, labelled with the key that opens each one. */
export function ViewTour() {
  const [active, setActive] = useState(0);
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);
  const view = views[active];

  function onKeyDown(e: React.KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[
      e.key
    ];
    if (!step) return;
    e.preventDefault();
    const next = (active + step + views.length) % views.length;
    setActive(next);
    tabs.current[next]?.focus();
  }

  return (
    <div className="grid items-start gap-8 lg:grid-cols-[19rem_1fr]">
      <div
        role="tablist"
        aria-label="Views"
        onKeyDown={onKeyDown}
        className="flex overflow-x-auto border-b border-ink-700 lg:flex-col lg:border-b-0 lg:border-l"
      >
        {views.map((v, i) => (
          <button
            key={v.title}
            ref={(el) => {
              tabs.current[i] = el;
            }}
            type="button"
            role="tab"
            id={`view-tab-${i}`}
            aria-selected={i === active}
            aria-controls="view-panel"
            tabIndex={i === active ? 0 : -1}
            onClick={() => setActive(i)}
            className={`shrink-0 px-4 py-3 text-left transition-colors max-lg:-mb-px max-lg:border-b-2 lg:-ml-px lg:border-l-2 ${
              i === active
                ? "border-brand bg-ink-850 text-white"
                : "border-transparent text-mist-300 hover:text-white"
            }`}
          >
            <span className="flex items-baseline gap-3 font-medium whitespace-nowrap">
              <span className="font-mono text-sm text-brand-light lg:w-7">
                {v.key}
              </span>
              {v.title}
            </span>
            <span className="mt-1 hidden pl-10 text-sm leading-relaxed text-mist-400 lg:block">
              {v.text}
            </span>
          </button>
        ))}
      </div>
      <div role="tabpanel" id="view-panel" aria-labelledby={`view-tab-${active}`}>
        <Media
          key={view.media}
          src={view.media}
          alt={`strata: ${view.title}. ${view.text}`}
        />
        <p className="mt-3 text-sm text-mist-400 lg:hidden">{view.text}</p>
      </div>
    </div>
  );
}
