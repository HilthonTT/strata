"use client";

import { CopyButton } from "./copy-button";

export function CopyCommand({ command }: { command: string }) {
  return (
    <div className="flex w-full max-w-2xl items-center gap-3 rounded-md border border-ink-600 bg-ink-950 py-1.5 pr-1.5 pl-4 font-mono text-[0.8rem] sm:text-sm">
      <span className="text-brand select-none">$</span>
      <code className="flex-1 overflow-x-auto text-left whitespace-nowrap text-mist-100 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
        {command}
      </code>
      <CopyButton text={() => command} label="Copy command" />
    </div>
  );
}
