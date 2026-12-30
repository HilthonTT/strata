import Link from "next/link";

import { site } from "@/lib/site";
import { DocsSearch } from "./docs-search";
import { GithubIcon } from "./github-icon";
import { Logo } from "./logo";

const links = [
  { href: "/docs/", label: "Docs", always: true },
  { href: "/docs/keybindings/", label: "Keys" },
  { href: "/docs/themes/", label: "Themes" },
  { href: "/docs/plugins/", label: "Plugins" },
];

export function SiteHeader() {
  return (
    <header className="sticky top-0 z-40 border-b border-ink-700 bg-ink-900">
      <div className="mx-auto flex h-16 max-w-7xl items-center gap-2 px-5">
        <Link href="/" aria-label="strata home" className="mr-4">
          <Logo />
        </Link>
        <nav className="flex items-center text-sm text-mist-300">
          {links.map((l) => (
            <Link
              key={l.href}
              href={l.href}
              className={`px-3 py-2 transition-colors hover:text-white ${l.always ? "" : "hidden md:block"}`}
            >
              {l.label}
            </Link>
          ))}
        </nav>
        <div className="ml-auto flex items-center gap-1">
          <DocsSearch />
          <a
            href={site.repo}
            aria-label="strata on GitHub"
            className="p-2.5 text-mist-300 transition-colors hover:text-white"
          >
            <GithubIcon className="size-5" />
          </a>
        </div>
      </div>
    </header>
  );
}
