import { afterEach, describe, expect, test, vi } from "vitest";
import { getPost, mapPost, postHref, postLookupVars } from "@/lib/posts.ts";
import { resolveAssetUrl } from "@/lib/graphql.ts";
import { parsePage } from "@/lib/format.ts";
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
