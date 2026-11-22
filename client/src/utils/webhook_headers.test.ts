import { describe, expect, it } from "vitest";
import { cleanHeaderRows, headerRowsError } from "./webhook_headers.ts";

const h = (name: string, value: string) => ({ name, value });

describe("cleanHeaderRows", () => {
  it("drops blank rows and trims names", () => {
    expect(cleanHeaderRows([h(" A ", "1"), h("", ""), h("  ", "")])).toEqual([
      h("A", "1"),
    ]);
  });
  it("keeps partially filled rows for validation", () => {
    expect(cleanHeaderRows([h("", "v")])).toEqual([h("", "v")]);
  });
});

describe("headerRowsError", () => {
  it("accepts valid rows", () => {
    expect(headerRowsError([h("Authorization", "Bearer x")])).toBeNull();
    expect(headerRowsError([])).toBeNull();
  });
  it("rejects missing name/value, dupes, too many", () => {
    expect(headerRowsError([h("", "v")])).toMatch(/name/);
    expect(headerRowsError([h("A", "")])).toMatch(/Value for A/);
    expect(headerRowsError([h("X-A", "1"), h("x-a", "2")])).toMatch(
      /Duplicate/,
    );
    const six = Array.from({ length: 6 }, (_, i) => h(`X-${i}`, "v"));
    expect(headerRowsError(six)).toMatch(/At most 5/);
  });
});
