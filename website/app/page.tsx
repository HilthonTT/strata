import Link from "next/link";
import { ArrowRight } from "lucide-react";

import { CopyCommand } from "@/components/copy-command";
import { Kbd } from "@/components/mdx-parts";
import { Media } from "@/components/media";
import { SiteFooter } from "@/components/site-footer";
import { SiteHeader } from "@/components/site-header";
import { ThemeGallery } from "@/components/theme-gallery";
import { ViewTour } from "@/components/view-tour";
import { site } from "@/lib/site";

/** The logo's three layers as a rule across the page. */
function Layers() {
  return (
    <div aria-hidden>
      <div className="h-1.5 bg-[#ff5a72]" />
      <div className="h-1.5 bg-[#f0193d]" />
      <div className="h-1.5 bg-[#b01030]" />
    </div>
  );
}

function Section({
  title,
  intro,
  children,
}: {
  title: string;
  intro: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="border-t border-ink-700">
      <div className="mx-auto max-w-7xl px-5 py-20">
        <h2 className="text-3xl font-semibold tracking-tight text-white">
          {title}
        </h2>
        <p className="mt-3 max-w-2xl text-lg leading-relaxed text-mist-300">
          {intro}
        </p>
        <div className="mt-10">{children}</div>
      </div>
    </section>
  );
}

function DocLink({ href, children }: { href: string; children: string }) {
  return (
    <Link
      href={href}
      className="inline-flex items-center gap-2 font-medium text-brand-light hover:underline"
    >
      {children} <ArrowRight aria-hidden className="size-4" />
    </Link>
  );
}

function Workflow({
  title,
  text,
  keys,
  media,
  alt,
  href,
  link,
}: {
  title: string;
  text: string;
  keys: [string, string][];
  media: string;
  alt: string;
  href: string;
  link: string;
}) {
  return (
    <div className="grid items-center gap-8 lg:grid-cols-[22rem_1fr] lg:gap-12">
      <div>
        <h3 className="text-xl font-semibold text-white">{title}</h3>
        <p className="mt-2 leading-relaxed text-mist-300">{text}</p>
        <dl className="mt-5 grid grid-cols-[auto_1fr] items-baseline gap-x-4 gap-y-2.5 text-sm">
          {keys.map(([key, action]) => (
            <div key={key} className="contents">
              <dt>
                <Kbd>{key}</Kbd>
              </dt>
              <dd className="text-mist-300">{action}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-6">
          <DocLink href={href}>{link}</DocLink>
        </p>
      </div>
      <Media src={media} alt={alt} />
    </div>
  );
}

const more: [string, string, string][] = [
  [
    "Previews",
    "Code, Markdown, images, PDFs, video frames, office documents, CSV, JSON and SQLite.",
    "/docs/preview/",
  ],
  [
    "Archives",
    "Walk into zip and tar files like folders, extract them, or make new ones.",
    "/docs/file-operations/#archives",
  ],
  [
    "Docker",
    "Start and stop containers, read their logs and browse their filesystems.",
    "/docs/docker/",
  ],
  [
    "Sync and duplicates",
    "Mirror one panel to another after seeing the plan, and clear out extra copies.",
    "/docs/file-operations/#sync",
  ],
  [
    "Tags and layouts",
    "Colour-tag files, and reopen a whole set of tabs and panels by name.",
    "/docs/panels-and-tabs/#layouts",
  ],
  [
    "Your keys",
    "Vim-style by default, a classic ctrl+c / ctrl+v preset, and every key can change.",
    "/docs/keybindings/",
  ],
];

export default function Home() {
  return (
    <>
      <SiteHeader />
      <main>
        <section className="mx-auto max-w-7xl px-5 pt-16 pb-14 sm:pt-24">
          <h1 className="max-w-4xl text-4xl leading-[1.08] font-semibold tracking-tight text-white sm:text-6xl">
            A file manager that never makes you leave the terminal.
          </h1>
          <p className="mt-6 max-w-2xl text-lg leading-relaxed text-mist-300">
            strata puts panels, previews, git, undo, disk usage, Docker and
            remote servers behind a few keys. It is written in Rust and runs on
            Linux, macOS and Windows.
          </p>
          <div className="mt-8">
            <CopyCommand command={site.install} />
            <p className="mt-4 flex flex-wrap gap-x-6 gap-y-2 text-sm">
              <DocLink href="/docs/quick-start/">Quick start</DocLink>
              <DocLink href="/docs/installation/">Other ways to install</DocLink>
            </p>
          </div>
        </section>

        <Layers />
        <div className="bg-ink-850">
          <div className="mx-auto max-w-7xl px-5 py-10 sm:py-14">
            <Media
              src="overview.gif"
              still="main.png"
              alt="strata browsing a project: previews, git markers, filtering and the dashboard"
              priority
            />
          </div>
        </div>

        <Section
          title="Made for the things you do all day"
          intro="Copying, renaming and searching take a key or two. Long jobs run in the background, and most of what you do can be undone."
        >
          <div className="space-y-20">
            <Workflow
              title="Move files without worrying"
              text="Mark what you need and send it to the next panel. strata asks about name clashes, shows the progress, and can take it back."
              keys={[
                ["space", "Mark files"],
                ["c", "Copy them to the next panel"],
                ["g r", "Rename by pattern, with a live preview"],
                ["u", "Undo"],
              ]}
              media="file-operations.gif"
              alt="Copying between panels, renaming, trashing and undoing in strata"
              href="/docs/file-operations/"
              link="File operations"
            />
            <Workflow
              title="Find it by name, contents or age"
              text="Narrow the folder as you type, search a whole project, or list every log over 100 MB. Content matches open in your editor at the right line."
              keys={[
                ["/", "Filter this folder"],
                ["f", "Fuzzy-find below it"],
                ["ctrl+g", "Search inside files"],
                ["g s", "Find by size, age, type or tag"],
              ]}
              media="search.gif"
              alt="Fuzzy finding and content search in strata"
              href="/docs/search/"
              link="Search"
            />
          </div>
        </Section>

        <Section
          title="More than a list of files"
          intro="Disks, network shares and git are part of strata too, each one key away."
        >
          <ViewTour />
          <dl className="mt-16 grid gap-x-10 border-t border-ink-700 sm:grid-cols-2 lg:grid-cols-3">
            {more.map(([title, text, href]) => (
              <div key={title} className="border-b border-ink-700 py-6">
                <dt>
                  <Link
                    href={href}
                    className="font-medium text-white hover:text-brand-light"
                  >
                    {title}
                  </Link>
                </dt>
                <dd className="mt-1.5 leading-relaxed text-mist-400">{text}</dd>
              </div>
            ))}
          </dl>
        </Section>

        <Section
          title="28 themes, or yours"
          intro={
            <>
              Press <Kbd>T</Kbd> and the whole app changes as you move through
              the list. A custom theme is 13 colours in a TOML file.
            </>
          }
        >
          <ThemeGallery />
        </Section>

        <Section
          title="Extend it in Lua"
          intro="Plugins add keys, commands, panels, previews, columns and sort orders, and can refuse a delete. An error in one shows a message and strata carries on."
        >
          <div className="grid items-center gap-10 lg:grid-cols-[1fr_22rem] lg:gap-12">
            <pre className="overflow-x-auto rounded-md border border-ink-700 bg-ink-950 p-6 font-mono text-[0.85rem] leading-7 text-mist-300">
              <code>
                <span className="text-mist-400">
                  -- ~/.config/strata/plugins/projects.lua
                </span>
                {"\n"}strata.map(
                <span className="text-warn">&quot;g p&quot;</span>,{" "}
                <span className="text-brand-light">function</span>(ctx){"\n"}
                {"  "}strata.cd(os.getenv(
                <span className="text-warn">&quot;HOME&quot;</span>) ..{" "}
                <span className="text-warn">&quot;/projects&quot;</span>){"\n"}
                <span className="text-brand-light">end</span>,{" "}
                <span className="text-warn">&quot;Go to projects&quot;</span>)
                {"\n\n"}strata.statusline(
                <span className="text-brand-light">function</span>(ctx){"\n"}
                {"  "}
                <span className="text-brand-light">return</span> #ctx.selected
                .. <span className="text-warn">&quot; selected&quot;</span>
                {"\n"}
                <span className="text-brand-light">end</span>)
              </code>
            </pre>
            <div>
              <p className="leading-relaxed text-mist-300">
                git, bookmarks, archive, zoxide and protect come with strata.
                Install others from any git repository:
              </p>
              <p className="mt-4 overflow-x-auto font-mono text-sm whitespace-nowrap text-mist-100">
                <span className="text-brand select-none">$ </span>strata plugin
                add owner/repo
              </p>
              <p className="mt-6">
                <DocLink href="/docs/plugins/">Plugin guide and API</DocLink>
              </p>
            </div>
          </div>
        </Section>

        <Layers />
        <section className="bg-ink-850">
          <div className="mx-auto max-w-7xl px-5 py-16">
            <h2 className="text-3xl font-semibold tracking-tight text-white">
              Try it on your own files
            </h2>
            <p className="mt-3 mb-7 max-w-2xl text-lg leading-relaxed text-mist-300">
              Building from source needs Rust 1.95 or newer. Press{" "}
              <Kbd>?</Kbd> inside strata to see every key.
            </p>
            <CopyCommand command={site.install} />
          </div>
        </section>
      </main>
      <SiteFooter />
    </>
  );
}
