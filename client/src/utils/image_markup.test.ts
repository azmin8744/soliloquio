import { describe, expect, it } from "vitest";
import { imageMarkup } from "./image_markup.ts";

describe("imageMarkup", () => {
  it("returns markdown when no size", () => {
    expect(imageMarkup("/assets/a/large.webp", "cat", null)).toBe(
      "![cat](/assets/a/large.webp)",
    );
  });

  it.each(["s", "m", "l"] as const)("returns img with size-%s", (size) => {
    expect(imageMarkup("/assets/a/large.webp", "cat", size)).toBe(
      `<img src="/assets/a/large.webp" alt="cat" class="size-${size}">`,
    );
  });

  it("escapes attribute values", () => {
    expect(imageMarkup("/a?x=1&y=2", 'a "b" <c>', "m")).toBe(
      '<img src="/a?x=1&amp;y=2" alt="a &quot;b&quot; &lt;c&gt;" class="size-m">',
    );
  });
});
