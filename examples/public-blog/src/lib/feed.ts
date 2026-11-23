import type { RSSFeedItem } from "@astrojs/rss";
import { postHref } from "@/lib/posts.ts";
import type { PublicPost } from "@/lib/types.ts";

export const FEED_SIZE = 20;

// NaiveDateTime (no tz) is UTC. invalid -> undefined (else rss() throws)
export function utcDate(naive: string): Date | undefined {
  const d = new Date(
    /(?:Z|[+-]\d{2}:?\d{2})$/.test(naive) ? naive : `${naive}Z`,
  );
  return Number.isNaN(d.getTime()) ? undefined : d;
}

/** Full-content RSS item; link relative (rss() resolves against site). */
export function feedItem(post: PublicPost): RSSFeedItem {
  return {
    title: post.title,
    link: postHref(post),
    pubDate: post.first_published_at
      ? utcDate(post.first_published_at)
      : undefined,
    description: post.description ?? undefined,
    content: post.content,
    categories: post.tags.map((t) => t.name),
  };
}
