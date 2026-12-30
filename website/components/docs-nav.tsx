"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { ArrowLeft, ArrowRight, ChevronDown } from "lucide-react";

import { allDocs, docs } from "@/lib/docs";
import { site } from "@/lib/site";

function useCurrent() {
  const path = usePathname();
  return path.endsWith("/") ? path : `${path}/`;
}

export function DocsSidebar() {
  const current = useCurrent();
  return (
    <nav aria-label="Documentation" className="space-y-7 text-sm">
      {docs.map((section) => (
        <div key={section.title}>
          <p className="mb-2 font-medium text-mist-100">{section.title}</p>
          <ul className="border-l border-ink-700">
            {section.links.map((link) => {
              const active = current === link.href;
              return (
                <li key={link.href}>
                  <Link
                    href={link.href}
                    aria-current={active ? "page" : undefined}
                    className={`-ml-px block border-l-2 py-1.5 pl-4 transition-colors ${
                      active
                        ? "border-brand bg-ink-850 text-white"
                        : "border-transparent text-mist-400 hover:text-white"
                    }`}
                  >
                    {link.title}
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </nav>
  );
}

/** The sidebar as a menu above the article, on small screens. */
export function DocsMenu() {
  const current = useCurrent();
  const page = allDocs.find((d) => d.href === current);
  return (
    // The key closes the menu when a page is picked.
    <details
      key={current}
      className="group mb-8 rounded-md border border-ink-700 bg-ink-850 lg:hidden"
    >
      <summary className="flex cursor-pointer list-none items-center justify-between px-4 py-3 text-sm text-mist-300 [&::-webkit-details-marker]:hidden">
        <span>
          Documentation
          {page && <span className="text-white"> / {page.title}</span>}
        </span>
        <ChevronDown aria-hidden className="size-4 group-open:rotate-180" />
      </summary>
      <div className="border-t border-ink-700 p-4">
        <DocsSidebar />
      </div>
    </details>
  );
}

/** The sidebar section a page belongs to, above its title. */
export function DocsSectionLabel() {
  const current = useCurrent();
  const section = docs.find((s) => s.links.some((l) => l.href === current));
  return section ? (
    <p className="mb-2 text-sm text-brand-light">{section.title}</p>
  ) : null;
}

export function DocsPager() {
  const current = useCurrent();
  const index = allDocs.findIndex((d) => d.href === current);
  const prev = index > 0 ? allDocs[index - 1] : undefined;
  const next = index >= 0 ? allDocs[index + 1] : undefined;
  return (
    <div className="mt-16">
      <a
        href={`${site.repo}/edit/main/website/app${current}page.mdx`}
        className="text-sm text-mist-400 hover:text-white"
      >
        Edit this page on GitHub
      </a>
      <div className="mt-5 flex justify-between gap-4 border-t border-ink-700 pt-6 font-medium text-mist-100">
        {prev ? (
          <Link
            href={prev.href}
            className="flex items-center gap-2 hover:text-brand-light"
          >
            <ArrowLeft aria-hidden className="size-4" /> {prev.title}
          </Link>
        ) : (
          <span />
        )}
        {next && (
          <Link
            href={next.href}
            className="flex items-center gap-2 text-right hover:text-brand-light"
          >
            {next.title} <ArrowRight aria-hidden className="size-4" />
          </Link>
        )}
      </div>
    </div>
  );
}
