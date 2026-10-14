import type { PublicPost } from "@/lib/types.ts";

// ?page=N -> int >= 1; missing/garbage -> 1
export function parsePage(raw: string | null): number {
  const n = parseInt(raw ?? "", 10);
  return Number.isNaN(n) ? 1 : Math.max(1, n);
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
  const source = post.description ||
    post.content.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
  return source.length > 240 ? source.slice(0, 240).trimEnd() + "…" : source;
}
