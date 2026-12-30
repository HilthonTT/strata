import { asset } from "@/lib/site";

type MediaProps = {
  src: string;
  alt: string;
  caption?: string;
  className?: string;
  priority?: boolean;
  /** Shown instead of a GIF to people who prefer reduced motion. */
  still?: string;
};

/** A screenshot or GIF of strata, recorded with `cargo xtask media`. */
export function Media({
  src,
  alt,
  caption,
  className = "",
  priority,
  still,
}: MediaProps) {
  const img = (
    <picture>
      {still && (
        <source
          media="(prefers-reduced-motion: reduce)"
          srcSet={asset(`/media/${still}`)}
        />
      )}
      {/* The recorder draws its own window frame and rounded corners. */}
      <img
        src={asset(`/media/${src}`)}
        alt={alt}
        width={1378}
        height={864}
        loading={priority ? "eager" : "lazy"}
        className={`h-auto w-full rounded-[0.6rem] ring-1 ring-ink-700 ${className}`}
      />
    </picture>
  );
  if (!caption) return img;
  return (
    <figure className="not-prose my-8">
      {img}
      <figcaption className="mt-3 text-sm text-mist-400">{caption}</figcaption>
    </figure>
  );
}
