"use client";

import { useRef } from "react";

import { CopyButton } from "./copy-button";

/** A highlighted code block with a copy button. */
export function CodeBlock(props: React.ComponentProps<"pre">) {
  const ref = useRef<HTMLPreElement>(null);
  return (
    <div className="group relative">
      <pre ref={ref} {...props} />
      <CopyButton
        text={() => ref.current?.innerText.trimEnd() ?? ""}
        label="Copy code"
        className="absolute top-2 right-2 bg-ink-950 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100"
      />
    </div>
  );
}
