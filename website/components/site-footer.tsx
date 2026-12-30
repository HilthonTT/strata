import Link from "next/link";

import { docs } from "@/lib/docs";
import { site } from "@/lib/site";
import { Logo } from "./logo";

export function SiteFooter() {
  return (
    <footer className="border-t border-ink-700">
      <div className="mx-auto grid max-w-7xl gap-10 px-5 py-14 text-sm text-mist-400 md:grid-cols-[1.4fr_repeat(4,1fr)]">
        <div>
          <Logo />
          <p className="mt-4 max-w-56 leading-relaxed">
            A terminal file manager written in Rust. MIT licensed.
          </p>
          <div className="mt-4 flex gap-4">
            <a href={site.repo} className="hover:text-white">
              GitHub
            </a>
            <a href={`${site.repo}/issues`} className="hover:text-white">
              Issues
            </a>
          </div>
        </div>
        {docs.slice(0, 4).map((section) => (
          <nav key={section.title} aria-label={section.title}>
            <p className="font-medium text-mist-100">{section.title}</p>
            <ul className="mt-3 space-y-2">
              {section.links.map((l) => (
                <li key={l.href}>
                  <Link href={l.href} className="hover:text-white">
                    {l.title}
                  </Link>
                </li>
              ))}
            </ul>
          </nav>
        ))}
      </div>
    </footer>
  );
}
