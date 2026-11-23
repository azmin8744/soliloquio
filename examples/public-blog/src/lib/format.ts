import type { PublicAuthor, PublicPost } from "@/lib/types.ts";

// graphql Int is 32-bit; larger -> backend error -> 500
const MAX_PAGE = 2147483647;

// ?page=N -> int in 1..MAX_PAGE; missing/garbage -> 1
export function parsePage(raw: string | null): number {
  const n = parseInt(raw ?? "", 10);
  return Number.isNaN(n) ? 1 : Math.min(MAX_PAGE, Math.max(1, n));
}

export function formatDate(iso: string | null): string {
  if (!iso) return "";
  return new Date(iso).toLocaleDateString("en-US", {
    year: "numeric",
    month: "long",
    day: "numeric",
  });
}

export function excerpt(post: PublicPost): string {
  const source =
    post.description ||
    post.content
      .replace(/<[^>]*>/g, " ")
      .replace(/\s+/g, " ")
      .trim();
  return source.length > 240 ? source.slice(0, 240).trimEnd() + "…" : source;
}

/** Site blurb: author bio, else "<name>'s blog", else site title. */
export function siteDescription(author: PublicAuthor, siteTitle: string): string {
  return (
    author.bio ??
    (author.display_name ? `${author.display_name}'s blog` : siteTitle)
  );
}
