import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { POST as logout } from "@/pages/api/auth/logout.ts";
import { POST as refresh } from "@/pages/api/auth/refresh.ts";
import { GET as me } from "@/pages/api/auth/me.ts";
import { ctx, jsonResponse, mockFetch, sentBody } from "../../helpers.ts";

function req(path: string, method: string, cookie?: string) {
  const headers = new Headers();
  if (cookie) headers.set("Cookie", cookie);
  return new Request(`http://localhost:3000${path}`, { method, headers });
}

beforeEach(() => {
  vi.spyOn(console, "log").mockImplementation(() => {});
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe("POST /api/auth/logout", () => {
  test("revokes refresh token and clears cookies", async () => {
    vi.stubEnv("GRAPHQL_ENDPOINT", "http://backend:8000/graphql");
    const fetchFn = mockFetch(jsonResponse({ data: { logout: true } }));
    const res = await logout(
      ctx(req("/api/auth/logout", "POST", "access_token=A; refresh_token=R")),
    );
    expect(fetchFn.mock.calls[0][0]).toBe("http://backend:8000/graphql");
    expect(JSON.parse(sentBody(fetchFn, 0) as string).variables).toEqual({
      refreshToken: "R",
    });
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ success: true });
    expect(res.headers.getSetCookie()).toEqual([
      "access_token=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; SameSite=Lax",
      "refresh_token=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; SameSite=Lax",
    ]);
  });

  test("skips backend without refresh token", async () => {
    const fetchFn = mockFetch();
    const res = await logout(ctx(req("/api/auth/logout", "POST")));
    expect(fetchFn).not.toHaveBeenCalled();
    expect(res.headers.getSetCookie()).toHaveLength(2);
  });
});

describe("POST /api/auth/refresh", () => {
  test("401 without refresh token", async () => {
    const res = await refresh(ctx(req("/api/auth/refresh", "POST")));
    expect(res.status).toBe(401);
    expect(await res.json()).toEqual({
      success: false,
      error: "No refresh token",
    });
  });

  test("401 on backend error", async () => {
    mockFetch(jsonResponse({}, { status: 500 }));
    const res = await refresh(
      ctx(req("/api/auth/refresh", "POST", "refresh_token=R")),
    );
    expect(res.status).toBe(401);
    expect(await res.json()).toEqual({
      success: false,
      error: "Refresh failed",
    });
  });

  test("200 and forwards cookies on success", async () => {
    mockFetch(
      jsonResponse(
        { data: { refreshAccessToken: { token: "N" } } },
        {
          setCookies: ["access_token=N", "refresh_token=R2"],
        },
      ),
    );
    const res = await refresh(
      ctx(req("/api/auth/refresh", "POST", "refresh_token=R")),
    );
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ success: true });
    expect(res.headers.getSetCookie()).toEqual([
      "access_token=N",
      "refresh_token=R2",
    ]);
  });

  test("401 with AuthError message", async () => {
    mockFetch(
      jsonResponse({ data: { refreshAccessToken: { message: "Expired" } } }),
    );
    const res = await refresh(
      ctx(req("/api/auth/refresh", "POST", "refresh_token=R")),
    );
    expect(res.status).toBe(401);
    expect(await res.json()).toEqual({ success: false, error: "Expired" });
  });
});

describe("GET /api/auth/me", () => {
  test("unauthenticated without cookie", async () => {
    const fetchFn = mockFetch();
    const res = await me(ctx(req("/api/auth/me", "GET")));
    expect(fetchFn).not.toHaveBeenCalled();
    expect(await res.json()).toEqual({ authenticated: false });
  });

  test("unauthenticated on graphql error", async () => {
    mockFetch(jsonResponse({ errors: [{ message: "Token expired" }] }));
    const res = await me(ctx(req("/api/auth/me", "GET", "access_token=A")));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ authenticated: false });
  });

  test("returns user", async () => {
    const user = { id: "1", email: "a@b.c" };
    mockFetch(jsonResponse({ data: { me: user } }));
    const res = await me(ctx(req("/api/auth/me", "GET", "access_token=A")));
    expect(await res.json()).toEqual({ authenticated: true, user });
  });
});
