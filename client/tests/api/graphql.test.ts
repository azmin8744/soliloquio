import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { POST } from "@/pages/api/graphql.ts";
import {
  ctx,
  jsonResponse,
  mockFetch,
  sentBody,
  sentHeaders,
} from "../helpers.ts";

const QUERY = JSON.stringify({ query: "{ me { id } }" });
const COOKIE = "access_token=OLD; refresh_token=RT";

function req(cookie: string | null = COOKIE, extra: HeadersInit = {}) {
  const headers = new Headers(extra);
  if (cookie) headers.set("Cookie", cookie);
  return new Request("http://localhost:3000/api/graphql", {
    method: "POST",
    headers,
    body: QUERY,
  });
}

beforeEach(() => {
  vi.spyOn(console, "log").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe("POST /api/graphql pass-through", () => {
  test("forwards body, cookie, auth header, request id", async () => {
    vi.stubEnv("GRAPHQL_ENDPOINT", "http://backend:8000/graphql");
    const fetchFn = mockFetch(jsonResponse({ data: { me: { id: "1" } } }));

    const res = await POST(ctx(req(COOKIE, { Authorization: "Bearer X" })));

    expect(fetchFn).toHaveBeenCalledTimes(1);
    expect(fetchFn.mock.calls[0][0]).toBe("http://backend:8000/graphql");
    const h = sentHeaders(fetchFn, 0);
    expect(h.get("Cookie")).toBe(COOKIE);
    expect(h.get("Authorization")).toBe("Bearer X");
    expect(h.get("Content-Type")).toBe("application/json");
    expect(h.get("X-Request-ID")).toMatch(/^[0-9a-f-]{36}$/);
    expect(sentBody(fetchFn, 0)).toBe(QUERY);
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ data: { me: { id: "1" } } });
  });

  test("defaults endpoint and omits cookie when absent", async () => {
    const fetchFn = mockFetch(jsonResponse({ data: {} }));
    await POST(ctx(req(null)));
    expect(fetchFn.mock.calls[0][0]).toBe("http://localhost:8000/graphql");
    expect(sentHeaders(fetchFn, 0).has("Cookie")).toBe(false);
  });

  test("forwards every Set-Cookie separately", async () => {
    mockFetch(
      jsonResponse(
        { data: { signIn: { token: "t" } } },
        {
          setCookies: ["access_token=A; HttpOnly", "refresh_token=R; HttpOnly"],
        },
      ),
    );
    const res = await POST(ctx(req(null)));
    expect(res.headers.getSetCookie()).toEqual([
      "access_token=A; HttpOnly",
      "refresh_token=R; HttpOnly",
    ]);
    expect(res.headers.get("Content-Type")).toBe("application/json");
  });

  test("passes non-ok status through without inspection", async () => {
    const fetchFn = mockFetch(
      jsonResponse({ errors: [{ message: "Token expired" }] }, { status: 500 }),
    );
    const res = await POST(ctx(req()));
    expect(fetchFn).toHaveBeenCalledTimes(1);
    expect(res.status).toBe(500);
  });

  test("auth error without refresh token passes original through", async () => {
    const fetchFn = mockFetch(
      jsonResponse({ errors: [{ message: "Token not found" }] }),
    );
    const res = await POST(ctx(req("access_token=OLD")));
    expect(fetchFn).toHaveBeenCalledTimes(1);
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({
      errors: [{ message: "Token not found" }],
    });
  });
});

describe("POST /api/graphql refresh + retry", () => {
  test.each([
    ["top-level error", { errors: [{ message: "Token expired" }] }],
    ["Invalid token", { errors: [{ message: "Invalid token: bad" }] }],
    ["payload AuthError", { data: { me: { message: "Token not found" } } }],
  ])("%s triggers refresh then retry", async (_name, authErr) => {
    const fetchFn = mockFetch(
      jsonResponse(authErr),
      jsonResponse(
        { data: { refreshAccessToken: { token: "NEW", refreshToken: "RT2" } } },
        { setCookies: ["access_token=NEW; HttpOnly", "refresh_token=RT2"] },
      ),
      jsonResponse(
        { data: { me: { id: "1" } } },
        {
          status: 200,
          setCookies: ["ignored=1"],
        },
      ),
    );

    const res = await POST(ctx(req()));

    expect(fetchFn).toHaveBeenCalledTimes(3);
    const reqId = sentHeaders(fetchFn, 0).get("X-Request-ID");

    const refreshHeaders = sentHeaders(fetchFn, 1);
    expect(refreshHeaders.get("Cookie")).toBe(COOKIE);
    expect(refreshHeaders.get("X-Request-ID")).toBe(reqId);
    const refreshBody = JSON.parse(sentBody(fetchFn, 1) as string);
    expect(refreshBody.query).toContain("refreshAccessToken");
    expect(refreshBody.variables).toEqual({ refreshToken: "RT" });

    const retryHeaders = sentHeaders(fetchFn, 2);
    expect(retryHeaders.get("Cookie")).toBe(`access_token=NEW; ${COOKIE}`);
    expect(retryHeaders.get("X-Request-ID")).toBe(reqId);
    expect(sentBody(fetchFn, 2)).toBe(QUERY);

    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ data: { me: { id: "1" } } });
    expect(res.headers.getSetCookie()).toEqual([
      "access_token=NEW; HttpOnly",
      "refresh_token=RT2",
    ]);
    expect(res.headers.get("Content-Type")).toBe("application/json");
  });

  test("refresh without token returns 401 Session expired", async () => {
    const fetchFn = mockFetch(
      jsonResponse({ errors: [{ message: "Token expired" }] }),
      jsonResponse({
        data: { refreshAccessToken: { message: "Invalid token" } },
      }),
    );
    const res = await POST(ctx(req()));
    expect(fetchFn).toHaveBeenCalledTimes(2);
    expect(res.status).toBe(401);
    expect(await res.json()).toEqual({
      errors: [{ message: "Session expired" }],
    });
    expect(res.headers.getSetCookie()).toEqual([]);
  });

  test("refresh non-ok returns 401 Session expired", async () => {
    mockFetch(
      jsonResponse({ errors: [{ message: "Token expired" }] }),
      jsonResponse({}, { status: 502 }),
    );
    const res = await POST(ctx(req()));
    expect(res.status).toBe(401);
    expect(await res.json()).toEqual({
      errors: [{ message: "Session expired" }],
    });
  });
});
