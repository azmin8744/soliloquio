import { expect, test } from "vitest";
import { isTraversalPath } from "./path_guard.ts";

test("rejects .. segment", () => {
  expect(isTraversalPath("../etc/passwd")).toBe(true);
});

test("rejects .. in middle", () => {
  expect(isTraversalPath("uuid/../etc/passwd")).toBe(true);
});

test("rejects .. at end", () => {
  expect(isTraversalPath("uuid/..")).toBe(true);
});

test("rejects . segment", () => {
  expect(isTraversalPath("./etc/passwd")).toBe(true);
});

test("rejects . in middle", () => {
  expect(isTraversalPath("uuid/./file.webp")).toBe(true);
});

test("allows normal uuid/file path", () => {
  expect(
    isTraversalPath("550e8400-e29b-41d4-a716-446655440000/thumbnail.webp"),
  ).toBe(false);
});

test("allows single segment", () => {
  expect(isTraversalPath("thumbnail.webp")).toBe(false);
});
