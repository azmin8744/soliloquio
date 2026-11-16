import { describe, expect, it } from "vitest";
import { pickSite, recoveryKey } from "./site_storage.ts";

describe("pickSite", () => {
  it("prefers last used site when owned", () => {
    expect(pickSite(["a", "b"], "b")).toBe("b");
  });
  it("falls back to first when last is stale or missing", () => {
    expect(pickSite(["a", "b"], "x")).toBe("a");
    expect(pickSite(["a"], null)).toBe("a");
  });
  it("returns null without sites", () => {
    expect(pickSite([], "a")).toBeNull();
  });
});

describe("recoveryKey", () => {
  it("namespaces by site", () => {
    expect(recoveryKey("s1")).toBe("soliloquio_editor_recovery_s1");
  });
});
