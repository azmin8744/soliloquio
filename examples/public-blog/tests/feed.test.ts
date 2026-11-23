import { afterEach, describe, expect, test, vi } from "vitest";
import { feedItem, utcDate } from "@/lib/feed.ts";
import { GET } from "@/pages/rss.xml.ts";
import type { PublicPost } from "@/lib/types.ts";

const UUID = "0198c3a2-7b1e-7c3d-9f00-123456789abc";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

const post: PublicPost = {
  id: UUID,
  title: "Hello",
  description: "desc",
  slug: "hello",
  cover_image: null,
  content: "<p>body</p>",
  first_published_at: "2026-11-01T09:30:00",
  created_at: "",
  updated_at: "",
  author: { id: "", display_name: null, bio: null },
  tags: [{ name: "Rust", slug: "rust" }],
  prev_post: null,
  next_post: null,
};

describe("utcDate", () => {
  test("naive -> utc, explicit tz kept", () => {
    expect(utcDate("2026-11-01T09:30:00")?.toISOString()).toBe(
      "2026-11-01T09:30:00.000Z",
    );
    expect(utcDate("2026-11-01T09:30:00+09:00")?.toISOString()).toBe(
      "2026-11-01T00:30:00.000Z",
    );
  });

  test("invalid -> undefined", () => {
    expect(utcDate("garbage")).toBeUndefined();
  });
});

describe("feedItem", () => {
  test("maps post", () => {
    expect(feedItem(post)).toEqual({
      title: "Hello",
      link: "/posts/hello",
      pubDate: new Date("2026-11-01T09:30:00Z"),
      description: "desc",
      content: "<p>body</p>",
      categories: ["Rust"],
    });
  });

  test("no slug -> id link; nulls -> undefined", () => {
    const item = feedItem({
      ...post,
      slug: null,
      description: null,
      first_published_at: null,
    });
    expect(item.link).toBe(`/posts/${UUID}`);
    expect(item.pubDate).toBeUndefined();
    expect(item.description).toBeUndefined();
  });
});

describe("GET /rss.xml", () => {
  // handler ignores context
  const call = () => GET({} as Parameters<typeof GET>[0]) as Promise<Response>;

  test("404 without SITE_URL", async () => {
    vi.stubEnv("SITE_URL", "");
    const fetchFn = vi.fn<typeof fetch>();
    vi.stubGlobal("fetch", fetchFn);
    expect((await call()).status).toBe(404);
    expect(fetchFn).not.toHaveBeenCalled();
  });

  test("rss 2.0 with full content, absolute links", async () => {
    vi.stubEnv("SITE_URL", "https://blog.test/");
    vi.stubEnv("SITE_TITLE", "My Blog");
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    const fetchFn = vi.fn<typeof fetch>(async (_url, init) => {
      const { query, variables } = JSON.parse(init!.body as string);
      if (query.includes("GetAuthor"))
        return Response.json({
          data: { author: { id: UUID, displayName: "A", bio: "my bio" } },
        });
      expect(variables).toEqual({
        first: 20,
        sortBy: "FIRST_PUBLISHED_AT",
        sortDirection: "DESC",
      });
      return Response.json({
        data: {
          posts: {
            pageInfo: { hasNextPage: false, hasPreviousPage: false },
            nodes: [
              {
                id: UUID,
                title: "Hello",
                slug: "hello",
                content: "<p>body</p>",
                firstPublishedAt: "2026-11-01T09:30:00",
                tags: [{ name: "Rust", slug: "rust" }],
              },
            ],
          },
        },
      });
    });
    vi.stubGlobal("fetch", fetchFn);

    const res = await call();
    const xml = await res.text();

    expect(res.status).toBe(200);
    expect(res.headers.get("Content-Type")).toBe(
      "application/xml; charset=utf-8",
    );
    expect(res.headers.get("Cache-Control")).toBe("public, max-age=300");
    expect(xml).toContain('<rss version="2.0"');
    expect(xml).toContain("<title>My Blog</title>");
    expect(xml).toContain("<description>my bio</description>");
    expect(xml).toContain("<link>https://blog.test/posts/hello</link>");
    expect(xml).toContain("<pubDate>Sun, 01 Nov 2026 09:30:00 GMT</pubDate>");
    expect(xml).toContain("<category>Rust</category>");
    // escaped html (valid alt to CDATA)
    expect(xml).toContain(
      "<content:encoded>&lt;p&gt;body&lt;/p&gt;</content:encoded>",
    );
  });
});
