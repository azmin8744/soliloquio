import { afterEach, describe, expect, test, vi } from "vitest";
import {
  byPostCount,
  getPost,
  getPosts,
  getTag,
  getTags,
  mapPost,
  postHref,
  postLookupVars,
  tagHref,
} from "@/lib/posts.ts";
import { resolveAssetUrl, resolveContentAssets } from "@/lib/graphql.ts";
import { parsePage, siteDescription } from "@/lib/format.ts";
import { env } from "@/lib/env.ts";

const UUID = "0198c3a2-7b1e-7c3d-9f00-123456789abc";
const API = "http://api.test:8000/public";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe("postLookupVars", () => {
  test("uuid -> id", () => {
    expect(postLookupVars(UUID)).toEqual({ id: UUID });
    expect(postLookupVars(UUID.toUpperCase())).toEqual({
      id: UUID.toUpperCase(),
    });
  });

  test("other -> slug", () => {
    expect(postLookupVars("hello-world")).toEqual({ slug: "hello-world" });
  });
});

describe("postHref", () => {
  test("prefers slug, falls back to id", () => {
    expect(postHref({ id: UUID, slug: "a" })).toBe("/posts/a");
    expect(postHref({ id: UUID, slug: null })).toBe(`/posts/${UUID}`);
    expect(postHref({ id: UUID, slug: "" })).toBe(`/posts/${UUID}`);
  });
});

describe("tagHref", () => {
  test("encodes unicode slug", () => {
    expect(tagHref("rust")).toBe("/tags/rust");
    expect(tagHref("日本語")).toBe("/tags/%E6%97%A5%E6%9C%AC%E8%AA%9E");
  });
});

describe("getPosts / getTags", () => {
  test("passes tag var, maps post tags", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    const fetchFn = vi.fn<typeof fetch>().mockResolvedValue(
      Response.json({
        data: {
          posts: {
            pageInfo: { hasNextPage: false, hasPreviousPage: false },
            nodes: [
              { id: UUID, title: "T", tags: [{ name: "Rust", slug: "rust" }] },
            ],
          },
        },
      }),
    );
    vi.stubGlobal("fetch", fetchFn);

    const conn = await getPosts({ page: 2, tag: "rust" });

    const init = fetchFn.mock.calls[0][1]!;
    expect(JSON.parse(init.body as string).variables).toEqual({
      page: 2,
      tag: "rust",
    });
    expect(conn.nodes[0].tags).toEqual([{ name: "Rust", slug: "rust" }]);
  });

  test("passes sort vars", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    const fetchFn = vi.fn<typeof fetch>().mockResolvedValue(
      Response.json({
        data: {
          posts: {
            pageInfo: { hasNextPage: false, hasPreviousPage: false },
            nodes: [],
          },
        },
      }),
    );
    vi.stubGlobal("fetch", fetchFn);

    await getPosts({ sortBy: "FIRST_PUBLISHED_AT", sortDirection: "DESC" });

    const init = fetchFn.mock.calls[0][1]!;
    expect(JSON.parse(init.body as string).variables).toEqual({
      sortBy: "FIRST_PUBLISHED_AT",
      sortDirection: "DESC",
    });
  });

  test("getTags maps postCount", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    vi.stubGlobal(
      "fetch",
      vi.fn<typeof fetch>().mockResolvedValue(
        Response.json({
          data: { tags: [{ name: "Rust", slug: "rust", postCount: 3 }] },
        }),
      ),
    );
    expect(await getTags()).toEqual([
      { name: "Rust", slug: "rust", post_count: 3 },
    ]);
  });
});

describe("getTag", () => {
  test("maps tag, null passthrough", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    const fetchFn = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(
        Response.json({
          data: { tag: { name: "Rust", slug: "rust", postCount: 2 } },
        }),
      )
      .mockResolvedValueOnce(Response.json({ data: { tag: null } }));
    vi.stubGlobal("fetch", fetchFn);

    expect(await getTag("rust")).toEqual({
      name: "Rust",
      slug: "rust",
      post_count: 2,
    });
    expect(
      JSON.parse(fetchFn.mock.calls[0][1]!.body as string).variables,
    ).toEqual({ slug: "rust" });
    expect(await getTag("nope")).toBeNull();
  });
});

describe("byPostCount", () => {
  test("count desc, ties keep order, input untouched", () => {
    const t = (name: string, post_count: number) => ({
      name,
      slug: name,
      post_count,
    });
    const input = [t("a", 1), t("b", 3), t("c", 1), t("d", 3)];
    expect(byPostCount(input).map((x) => x.name)).toEqual(["b", "d", "a", "c"]);
    expect(input[0].name).toBe("a");
  });
});

describe("siteDescription", () => {
  const author = { id: "", display_name: null, bio: null };
  test("bio > name > title", () => {
    expect(
      siteDescription({ ...author, bio: "hi", display_name: "A" }, "T"),
    ).toBe("hi");
    expect(siteDescription({ ...author, display_name: "A" }, "T")).toBe(
      "A's blog",
    );
    expect(siteDescription(author, "T")).toBe("T");
  });
});

describe("parsePage", () => {
  test.each([
    [null, 1],
    ["", 1],
    ["abc", 1],
    ["0", 1],
    ["-3", 1],
    ["2", 2],
    ["7x", 7],
    ["99999999999", 2147483647],
  ])("%s -> %i", (raw, want) => {
    expect(parsePage(raw)).toBe(want);
  });
});

describe("resolveAssetUrl", () => {
  test("null passthrough", () => {
    expect(resolveAssetUrl(null, API)).toBeNull();
  });

  test("absolute passthrough", () => {
    expect(resolveAssetUrl("https://cdn/x.png", API)).toBe("https://cdn/x.png");
  });

  test("relative -> api origin", () => {
    expect(resolveAssetUrl("/uploads/x.png", API)).toBe(
      "http://api.test:8000/uploads/x.png",
    );
  });
});

describe("resolveContentAssets", () => {
  test("root-relative /assets src/href -> api origin; others kept", () => {
    const html =
      '<p><img src="/assets/a/small.webp" alt="x"> <a href=\'/assets/b.webp\'>b</a>' +
      ' <img src="https://cdn/assets/c.webp"> <a href="/posts/p">p</a> /assets/d</p>';
    expect(resolveContentAssets(html, API)).toBe(
      '<p><img src="http://api.test:8000/assets/a/small.webp" alt="x">' +
        " <a href='http://api.test:8000/assets/b.webp'>b</a>" +
        ' <img src="https://cdn/assets/c.webp"> <a href="/posts/p">p</a> /assets/d</p>',
    );
  });
});

describe("mapPost", () => {
  test("camel -> snake, nulls defaulted", () => {
    const post = mapPost(
      {
        id: UUID,
        title: "T",
        coverImage: "/uploads/c.png",
        firstPublishedAt: "2026-01-02T03:04:05",
        author: { displayName: "Ann" },
        nextPost: { id: "n", title: "N", firstPublishedAt: null },
      },
      API,
    );
    expect(post).toEqual({
      id: UUID,
      title: "T",
      description: null,
      slug: null,
      cover_image: "http://api.test:8000/uploads/c.png",
      content: "",
      first_published_at: "2026-01-02T03:04:05",
      created_at: "",
      updated_at: "",
      author: { id: "", display_name: "Ann", bio: null },
      tags: [],
      prev_post: null,
      next_post: { id: "n", title: "N", slug: null, first_published_at: null },
    });
  });
});

describe("getPost", () => {
  test("sends api key + slug var, maps result", async () => {
    vi.stubEnv("PUBLIC_API_URL", API);
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    const fetchFn = vi
      .fn<typeof fetch>()
      .mockResolvedValue(
        Response.json({ data: { post: { id: UUID, title: "T", slug: "s" } } }),
      );
    vi.stubGlobal("fetch", fetchFn);

    const post = await getPost("s");

    expect(fetchFn.mock.calls[0][0]).toBe(API);
    const init = fetchFn.mock.calls[0][1]!;
    expect(new Headers(init.headers).get("X-API-Key")).toBe("slq_test");
    expect(JSON.parse(init.body as string).variables).toEqual({ slug: "s" });
    expect(post?.slug).toBe("s");
  });

  test("missing api key throws before fetch", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "");
    const fetchFn = vi.fn<typeof fetch>();
    vi.stubGlobal("fetch", fetchFn);
    await expect(getPost("x")).rejects.toThrow("PUBLIC_API_KEY is not set");
    expect(fetchFn).not.toHaveBeenCalled();
  });

  test("null post -> null", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    vi.stubGlobal(
      "fetch",
      vi
        .fn<typeof fetch>()
        .mockResolvedValue(Response.json({ data: { post: null } })),
    );
    expect(await getPost(UUID)).toBeNull();
  });

  test("graphql errors throw", async () => {
    vi.stubEnv("PUBLIC_API_KEY", "slq_test");
    vi.stubGlobal(
      "fetch",
      vi
        .fn<typeof fetch>()
        .mockResolvedValue(Response.json({ errors: [{ message: "boom" }] })),
    );
    await expect(getPost("x")).rejects.toThrow("boom");
  });
});

describe("env", () => {
  test("defaults", () => {
    for (const k of [
      "PUBLIC_API_URL",
      "PUBLIC_API_KEY",
      "SITE_TITLE",
      "SITE_URL",
      "POSTS_PER_PAGE",
    ])
      vi.stubEnv(k, "");
    expect(env()).toEqual({
      apiUrl: "http://localhost:8000/public",
      apiKey: "",
      siteTitle: "Blog",
      siteUrl: "",
      postsPerPage: 10,
    });
  });

  test("trims site url slash, clamps per page", () => {
    vi.stubEnv("SITE_URL", "https://b.test/");
    vi.stubEnv("POSTS_PER_PAGE", "500");
    expect(env().siteUrl).toBe("https://b.test");
    expect(env().postsPerPage).toBe(100);
  });
});
