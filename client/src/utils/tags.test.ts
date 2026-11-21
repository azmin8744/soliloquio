import { describe, expect, it } from "vitest";
import { addTag, filterTags, paginate, reconcileTags } from "./tags.ts";

describe("addTag", () => {
  it("appends trimmed name", () => {
    expect(addTag(["a"], "  b ")).toEqual(["a", "b"]);
  });
  it("ignores blanks and case-insensitive dupes", () => {
    expect(addTag(["Rust"], "  ")).toEqual(["Rust"]);
    expect(addTag(["Rust"], "rust")).toEqual(["Rust"]);
  });
});

describe("paginate", () => {
  const xs = [1, 2, 3, 4, 5];
  it("slices page", () => {
    expect(paginate(xs, 2, 2)).toEqual({
      items: [3, 4],
      page: 2,
      totalPages: 3,
    });
    expect(paginate(xs, 3, 2).items).toEqual([5]);
  });
  it("clamps out-of-range page", () => {
    expect(paginate(xs, 9, 2).page).toBe(3);
    expect(paginate(xs, 0, 2).page).toBe(1);
    expect(paginate([], 2, 2)).toEqual({ items: [], page: 1, totalPages: 1 });
  });
});

describe("filterTags", () => {
  const tags = [
    { name: "Rust", slug: "rust" },
    { name: "Web Dev", slug: "web-dev" },
    { name: "日本語", slug: "日本語" },
  ];
  it("blank query returns all", () => {
    expect(filterTags(tags, "  ")).toBe(tags);
  });
  it("matches name or slug, case-insensitive", () => {
    expect(filterTags(tags, "RU").map((t) => t.name)).toEqual(["Rust"]);
    expect(filterTags(tags, "web-").map((t) => t.name)).toEqual(["Web Dev"]);
    expect(filterTags(tags, "本").map((t) => t.name)).toEqual(["日本語"]);
    expect(filterTags(tags, "zzz")).toEqual([]);
  });
});

describe("reconcileTags", () => {
  it("adopts server names when unchanged during save", () => {
    const sent = ["rust", "Web Dev", "web-dev"];
    expect(reconcileTags(sent, sent, ["Rust", "Web Dev"])).toEqual([
      "Rust",
      "Web Dev",
    ]);
  });
  it("keeps edits made during save", () => {
    const current = ["rust", "go"];
    expect(reconcileTags(current, ["rust"], ["Rust"])).toBe(current);
  });
});
