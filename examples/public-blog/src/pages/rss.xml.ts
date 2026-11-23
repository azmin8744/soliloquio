import rss from "@astrojs/rss";
import type { APIRoute } from "astro";
import { env } from "@/lib/env.ts";
import { FEED_SIZE, feedItem } from "@/lib/feed.ts";
import { siteDescription } from "@/lib/format.ts";
import { getAuthor, getPosts } from "@/lib/posts.ts";

// RSS 2.0, latest FEED_SIZE posts, full content
export const GET: APIRoute = async () => {
  const { siteTitle, siteUrl } = env();
  // feed links must be absolute -> no SITE_URL, no feed
  if (!siteUrl) return new Response(null, { status: 404 });
  const [conn, author] = await Promise.all([
    getPosts({
      first: FEED_SIZE,
      sortBy: "FIRST_PUBLISHED_AT",
      sortDirection: "DESC",
    }),
    getAuthor(),
  ]);
  const res = await rss({
    title: siteTitle,
    description: siteDescription(author, siteTitle),
    site: siteUrl,
    // routes have no trailing slash
    trailingSlash: false,
    items: conn.nodes.map(feedItem),
  });
  res.headers.set("Content-Type", "application/xml; charset=utf-8");
  res.headers.set("Cache-Control", "public, max-age=300");
  return res;
};
