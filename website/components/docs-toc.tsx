"use client";

import { useEffect, useState } from "react";
import { usePathname } from "next/navigation";

type Item = { id: string; text: string; level: number };

/** "On this page": the headings of the article, with the current one marked. */
export function DocsToc() {
  const path = usePathname();
  const [items, setItems] = useState<Item[]>([]);
  const [current, setCurrent] = useState("");

  useEffect(() => {
    const headings = [
      ...document.querySelectorAll<HTMLElement>("article h2[id], article h3[id]"),
    ];
    setItems(
      headings.map((h) => ({
        id: h.id,
        text: h.firstChild?.parentElement?.innerText.replace(/\s*#$/, "") ?? "",
        level: Number(h.tagName[1]),
      })),
    );
    const update = () => {
      // The last heading that has scrolled past the header.
      const passed = headings.filter((h) => h.getBoundingClientRect().top < 140);
      setCurrent(passed.at(-1)?.id ?? "");
    };
    update();
    window.addEventListener("scroll", update, { passive: true });
    return () => window.removeEventListener("scroll", update);
  }, [path]);

  if (items.length < 2) return null;
  return (
    <nav aria-label="On this page" className="text-sm">
      <p className="mb-3 font-medium text-mist-100">On this page</p>
      <ul className="border-l border-ink-700">
        {items.map((item) => (
          <li key={item.id}>
            <a
              href={`#${item.id}`}
              aria-current={current === item.id ? "location" : undefined}
              className={`-ml-px block border-l py-1 leading-snug transition-colors ${
                item.level === 3 ? "pl-7" : "pl-4"
              } ${
                current === item.id
                  ? "border-brand text-white"
                  : "border-transparent text-mist-400 hover:text-white"
              }`}
            >
              {item.text}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  );
}
