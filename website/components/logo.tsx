/** The strata mark: one ribbon folded into three layers that read as an S.
 * Keep in step with public/logo.svg and public/favicon.svg. */
export function LogoMark({ className = "size-7" }: { className?: string }) {
  return (
    <svg viewBox="2 2 60 60" className={className} aria-hidden>
      <path fill="#ff5a72" d="M20 8h38L46 20H25l-3 3H5z" />
      <path fill="#f0193d" d="M5 23h17l3 3h19l15 15H42l-3-3H20z" />
      <path fill="#b01030" d="M59 41 44 56H6l12-12h21l3-3z" />
    </svg>
  );
}

export function Logo() {
  return (
    <span className="flex items-center gap-2.5 text-white">
      <LogoMark />
      <span className="font-mono text-lg font-semibold tracking-tight">
        strata
      </span>
    </span>
  );
}
