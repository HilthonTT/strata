"use client";

import { useState } from "react";
import { Check, Copy } from "lucide-react";

export function CopyButton({
  text,
  label,
  className = "",
}: {
  /** Read when clicked, so it can come from the page. */
  text: () => string;
  label: string;
  className?: string;
}) {
  const [copied, setCopied] = useState(false);
  return (
    <button
      type="button"
      aria-label={copied ? "Copied" : label}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(text());
        } catch {
          return; // No clipboard access: the text can still be selected.
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
      }}
      className={`rounded p-2 text-mist-400 transition-colors hover:bg-white/10 hover:text-white ${className}`}
    >
      {copied ? (
        <Check className="size-4 text-ok" />
      ) : (
        <Copy className="size-4" />
      )}
    </button>
  );
}
