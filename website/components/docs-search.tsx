"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { Search } from "lucide-react";

import type { SearchEntry } from "@/lib/search-index";
import { asset } from "@/lib/site";

const LIMIT = 12;

function search(index: SearchEntry[], query: string): SearchEntry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const scored: [number, SearchEntry][] = [];
  for (const entry of index) {
    const page = entry.page.toLowerCase();
    const heading = entry.heading.toLowerCase();
    const text = entry.text.toLowerCase();
    let score = 0;
    for (const word of words) {
      const s =
        (heading.includes(word) ? 8 : 0) +
        (heading.startsWith(word) ? 4 : 0) +
        (page.includes(word) ? (entry.heading ? 2 : 10) : 0) +
        (text.includes(word) ? 1 : 0);
      // Every word has to be somewhere in the section.
      if (s === 0) {
        score = 0;
        break;
      }
      score += s;
    }
    if (score > 0) scored.push([score, entry]);
  }
  return scored
    .sort((a, b) => b[0] - a[0])
    .slice(0, LIMIT)
    .map(([, entry]) => entry);
}

/** The text around the first match. */
function excerpt(text: string, query: string): string {
  const word = query.toLowerCase().split(/\s+/).find((w) => text.toLowerCase().includes(w));
  const at = word ? text.toLowerCase().indexOf(word) : 0;
  const start = Math.max(0, at - 40);
  return (start > 0 ? "…" : "") + text.slice(start, start + 130);
}

export function DocsSearch() {
  const router = useRouter();
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const [index, setIndex] = useState<SearchEntry[]>();
  const [failed, setFailed] = useState(false);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const results = useMemo(() => search(index ?? [], query), [index, query]);

  const open = useRef(() => {});
  useEffect(() => {
    open.current = () => {
      if (dialog.current?.open) return;
      dialog.current?.showModal();
      if (index) return;
      setFailed(false);
      fetch(asset("/search-index.json"))
        .then((r) => (r.ok ? r.json() : Promise.reject(new Error(r.statusText))))
        .then(setIndex)
        .catch(() => setFailed(true));
    };
  });

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing =
        e.target instanceof HTMLElement &&
        (e.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName));
      const hotkey = e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey);
      if (hotkey || (e.key === "/" && !typing && !e.ctrlKey && !e.metaKey && !e.altKey)) {
        e.preventDefault();
        open.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    list.current?.children[cursor]?.scrollIntoView({ block: "nearest" });
  }, [cursor]);

  function go(entry: SearchEntry | undefined) {
    if (!entry) return;
    dialog.current?.close();
    setQuery("");
    setCursor(0);
    router.push(entry.href);
  }

  let status = "";
  if (failed) status = "The search index could not be loaded.";
  else if (query.trim() && !index) status = "Loading…";
  else if (query.trim() && results.length === 0) status = `Nothing found for “${query.trim()}”.`;
  else if (!query.trim()) status = "Search every page of the documentation.";

  return (
    <>
      <button
        type="button"
        aria-label="Search the documentation"
        onClick={() => open.current()}
        className="flex items-center gap-2 rounded-md border border-ink-700 p-2 text-sm text-mist-400 transition-colors hover:border-ink-600 hover:text-white sm:px-3 lg:w-56"
      >
        <Search aria-hidden className="size-4" />
        <span className="hidden sm:inline">Search docs</span>
        <kbd className="ml-auto hidden font-mono text-xs lg:inline">/</kbd>
      </button>
      <dialog
        ref={dialog}
        aria-label="Search the documentation"
        onClick={(e) => e.target === e.currentTarget && dialog.current?.close()}
        className="mx-auto mt-[12vh] w-[min(40rem,calc(100vw-2rem))] rounded-lg border border-ink-600 bg-ink-850 text-mist-100 backdrop:bg-black/70"
      >
        <div className="flex items-center gap-3 border-b border-ink-700 px-4">
          <Search aria-hidden className="size-4 shrink-0 text-mist-400" />
          <input
            type="text"
            autoFocus
            role="combobox"
            aria-expanded={results.length > 0}
            aria-controls="search-results"
            aria-activedescendant={results.length > 0 ? `search-${cursor}` : undefined}
            aria-label="Search"
            placeholder="Search docs"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setCursor(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const step = e.key === "ArrowDown" ? 1 : -1;
                setCursor((c) => Math.max(0, Math.min(results.length - 1, c + step)));
              } else if (e.key === "Enter") {
                e.preventDefault();
                go(results[cursor]);
              }
            }}
            className="w-full bg-transparent py-4 outline-none placeholder:text-mist-400"
          />
        </div>
        <ul
          ref={list}
          id="search-results"
          role="listbox"
          aria-label="Results"
          className="max-h-[55vh] overflow-y-auto"
        >
          {results.map((r, i) => (
            <li
              key={r.href}
              id={`search-${i}`}
              role="option"
              aria-selected={i === cursor}
              onMouseMove={() => setCursor(i)}
              onClick={() => go(r)}
              className={`cursor-pointer border-l-2 px-4 py-3 ${
                i === cursor ? "border-brand bg-ink-700/60" : "border-transparent"
              }`}
            >
              <span className="font-medium text-white">{r.heading || r.page}</span>
              {r.heading && <span className="ml-2 text-sm text-mist-400">{r.page}</span>}
              <span className="mt-0.5 block truncate text-sm text-mist-400">
                {excerpt(r.text, query)}
              </span>
            </li>
          ))}
        </ul>
        {status && (
          <p role="status" className="px-4 py-5 text-sm text-mist-400">
            {status}
          </p>
        )}
      </dialog>
    </>
  );
}
