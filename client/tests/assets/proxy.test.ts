import { afterEach, expect, test, vi } from "vitest";
import { GET } from "@/pages/assets/[...path].ts";
import { ctx, mockFetch } from "../helpers.ts";

const req = new Request("http://localhost:3000/assets/x");

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

test.each(["a/../b", "x/./y", ".."])("rejects traversal %s", async (path) => {
  const fetchFn = mockFetch();
  const res = await GET(ctx(req, { path }));
  expect(res.status).toBe(400);
  expect(fetchFn).not.toHaveBeenCalled();
});

test("passes backend error status", async () => {
  mockFetch(new Response("nope", { status: 404 }));
  const res = await GET(ctx(req, { path: "u/thumb.webp" }));
  expect(res.status).toBe(404);
  expect(await res.text()).toBe("");
});

test("proxies image as webp", async () => {
  vi.stubEnv("BACKEND_BASE", "http://backend:8000");
  const fetchFn = mockFetch(
    new Response("IMG", { headers: { "Content-Type": "image/png" } }),
  );
  const res = await GET(ctx(req, { path: "u/thumb.webp" }));
  expect(fetchFn.mock.calls[0][0]).toBe(
    "http://backend:8000/assets/u/thumb.webp",
  );
  expect(res.status).toBe(200);
  expect(res.headers.get("Content-Type")).toBe("image/webp");
  expect(await res.text()).toBe("IMG");
});
