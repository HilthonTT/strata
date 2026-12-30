import type { MDXComponents } from "mdx/types";

import { CodeBlock } from "@/components/code-block";
import { Media } from "@/components/media";
import { Callout, heading, Kbd, Table } from "@/components/mdx-parts";

export function useMDXComponents(components: MDXComponents): MDXComponents {
  return {
    ...components,
    pre: CodeBlock,
    table: Table,
    h2: heading("h2"),
    h3: heading("h3"),
    Media,
    Callout,
    Kbd,
  };
}
