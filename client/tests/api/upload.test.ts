import { afterEach, expect, test, vi } from "vitest";
import { POST } from "@/pages/api/upload.ts";
import { ctx, jsonResponse, mockFetch, sentHeaders } from "../helpers.ts";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

test("streams body to backend with cookie + content-type only", async () => {
  vi.stubEnv("BACKEND_BASE", "http://backend:8000");
  const fetchFn = mockFetch(
    jsonResponse({ id: "x" }, { status: 201, setCookies: ["a=1", "b=2"] }),
  );
  const form = new FormData();
  form.append("file", new Blob(["hello"]), "x.png");
  const incoming = new Request("http://localhost:3000/api/upload", {
    method: "POST",
    body: form,
    headers: { Cookie: "access_token=A", "X-Other": "no" },
  });

  const res = await POST(ctx(incoming));

  expect(fetchFn.mock.calls[0][0]).toBe("http://backend:8000/upload");
  const init = fetchFn.mock.calls[0][1] as RequestInit & { duplex?: string };
  expect(init.method).toBe("POST");
  expect(init.duplex).toBe("half");
  expect(init.body).toBe(incoming.body);
  const h = sentHeaders(fetchFn, 0);
  expect([...h.keys()].sort()).toEqual(["content-type", "cookie"]);
  expect(h.get("Content-Type")).toMatch(/^multipart\/form-data; boundary=/);
  expect(res.status).toBe(201);
  expect(res.headers.getSetCookie()).toEqual(["a=1", "b=2"]);
  expect(res.headers.get("Content-Type")).toBe("application/json");
});

test("defaults backend base", async () => {
  const fetchFn = mockFetch(jsonResponse({}));
  await POST(
    ctx(new Request("http://localhost:3000/api/upload", { method: "POST" })),
  );
  expect(fetchFn.mock.calls[0][0]).toBe("http://localhost:8000/upload");
});
