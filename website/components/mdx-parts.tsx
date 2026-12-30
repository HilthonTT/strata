import { Info, TriangleAlert } from "lucide-react";

export function Callout({
  type = "info",
  children,
}: {
  type?: "info" | "warn";
  children: React.ReactNode;
}) {
  const warn = type === "warn";
  const Icon = warn ? TriangleAlert : Info;
  return (
    <div
      role="note"
      className={`not-prose my-6 flex gap-3 border-l-2 bg-ink-850 px-4 py-3.5 text-[0.95rem] leading-relaxed text-mist-300 ${
        warn ? "border-warn" : "border-info"
      }`}
    >
      <Icon
        aria-hidden
        className={`mt-1 size-4 shrink-0 ${warn ? "text-warn" : "text-info"}`}
      />
      <div className="[&_a]:text-brand-light [&_a:hover]:underline [&_code]:rounded [&_code]:bg-white/10 [&_code]:px-1 [&_code]:font-mono [&_code]:text-[0.9em]">
        {children}
      </div>
    </div>
  );
}

export function Kbd({ children }: { children: React.ReactNode }) {
  return (
    <kbd className="rounded border border-ink-600 bg-ink-800 px-1.5 py-0.5 font-mono text-[0.8em] whitespace-nowrap text-mist-100">
      {children}
    </kbd>
  );
}

/** Headings link to themselves, so a section is easy to share. */
export function heading(Tag: "h2" | "h3") {
  return function Heading({
    id,
    children,
    ...rest
  }: React.ComponentProps<"h2">) {
    return (
      <Tag id={id} {...rest} className="group">
        {children}
        {id && (
          <a
            href={`#${id}`}
            aria-label="Link to this section"
            className="ml-2 font-normal text-mist-400 opacity-0 group-hover:opacity-100 hover:text-brand-light focus-visible:opacity-100"
          >
            #
          </a>
        )}
      </Tag>
    );
  };
}

/** Wide tables scroll on their own instead of stretching the page. */
export function Table(props: React.ComponentProps<"table">) {
  return (
    <div className="my-6 overflow-x-auto [&>table]:my-0">
      <table {...props} />
    </div>
  );
}
