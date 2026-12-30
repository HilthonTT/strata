import { readFile } from "node:fs/promises";
import path from "node:path";
import GithubSlugger from "github-slugger";

import { allDocs } from "./docs";

/** A section of a docs page that search can land on. */
export type SearchEntry = {
  page: string;
  /** Empty for the introduction above the first heading. */
  heading: string;
  href: string;
  text: string;
};

/** MDX as plain text: no tags, links or table syntax. */
function plain(mdx: string): string {
  return mdx
    .replace(/<Media[^>]*\/>/g, " ")
    .replace(/<\/?[A-Za-z][^>\n]*>/g, "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^\s*\|?[\s:|-]+\|?\s*$/gm, " ")
    .replace(/\\\|/g, "/")
    .replace(/[`*|]/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ")
    .trim();
}

async function readPage(title: string, href: string): Promise<SearchEntry[]> {
  const file = path.join(process.cwd(), "app", href, "page.mdx");
  const source = await readFile(file, "utf8");
  const lines = source.replace(/^export const metadata = \{.*?\};$/ms, "").split("\n");
  // The same ids as rehype-slug gives the headings.
  const slugger = new GithubSlugger();
  const entries: SearchEntry[] = [];
  let heading = "";
  let target = href;
  let body: string[] = [];
  let fenced = false;
  const flush = () => {
    const text = plain(body.join("\n"));
    if (heading || text) entries.push({ page: title, heading, href: target, text });
    body = [];
  };
  for (const line of lines) {
    if (line.startsWith("```")) {
      fenced = !fenced;
      continue;
    }
    const match = fenced ? null : /^(#{1,6}) (.+)$/.exec(line);
    if (match) {
      const text = plain(match[2]);
      const slug = slugger.slug(text);
      if (match[1].length === 1) continue;
      flush();
      heading = text;
      target = `${href}#${slug}`;
    } else if (fenced || !/^(import|export) /.test(line)) {
      body.push(line);
    }
  }
  flush();
  return entries;
}

export async function searchIndex(): Promise<SearchEntry[]> {
  const pages = await Promise.all(allDocs.map((d) => readPage(d.title, d.href)));
  return pages.flat();
}
