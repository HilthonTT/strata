"use client";

import { useState } from "react";

import { Media } from "./media";

const themes = [
  {
    id: "strata",
    label: "Strata",
    file: "main.png",
    swatch: ["#050505", "#f0193d", "#3d7af5"],
  },
  {
    id: "catppuccin-mocha",
    label: "Catppuccin Mocha",
    file: "theme-catppuccin-mocha.png",
    swatch: ["#1e1e2e", "#cba6f7", "#89b4fa"],
  },
  {
    id: "tokyo-night",
    label: "Tokyo Night",
    file: "theme-tokyo-night.png",
    swatch: ["#1a1b26", "#7aa2f7", "#bb9af7"],
  },
  {
    id: "nord",
    label: "Nord",
    file: "theme-nord.png",
    swatch: ["#2e3440", "#88c0d0", "#81a1c1"],
  },
  {
    id: "gruvbox-dark",
    label: "Gruvbox",
    file: "theme-gruvbox-dark.png",
    swatch: ["#282828", "#fe8019", "#b8bb26"],
  },
  {
    id: "rose-pine",
    label: "Rosé Pine",
    file: "theme-rose-pine.png",
    swatch: ["#191724", "#c4a7e7", "#ebbcba"],
  },
  {
    id: "dracula",
    label: "Dracula",
    file: "theme-dracula.png",
    swatch: ["#282a36", "#bd93f9", "#ff79c6"],
  },
  {
    id: "catppuccin-latte",
    label: "Catppuccin Latte",
    file: "theme-catppuccin-latte.png",
    swatch: ["#eff1f5", "#8839ef", "#1e66f5"],
  },
];

export function ThemeGallery() {
  const [active, setActive] = useState(themes[0]);
  return (
    <div>
      <div className="mb-5 flex flex-wrap gap-2">
        {themes.map((t) => (
          <button
            key={t.id}
            type="button"
            aria-pressed={active.id === t.id}
            onClick={() => setActive(t)}
            className={`flex items-center gap-2.5 rounded-md border px-3 py-2 text-sm transition-colors ${
              active.id === t.id
                ? "border-brand bg-ink-850 text-white"
                : "border-ink-700 text-mist-300 hover:border-ink-600 hover:text-white"
            }`}
          >
            <span className="flex overflow-hidden rounded-sm ring-1 ring-white/15">
              {t.swatch.map((c) => (
                <span key={c} className="h-3.5 w-2" style={{ background: c }} />
              ))}
            </span>
            {t.label}
          </button>
        ))}
      </div>
      <Media
        key={active.id}
        src={active.file}
        alt={`strata with the ${active.label} theme`}
      />
    </div>
  );
}
