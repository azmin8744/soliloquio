import type { APIContext } from "astro";
import { vi } from "vitest";

export function ctx(
  request: Request,
  params: Record<string, string | undefined> = {},
): APIContext {
  return { request, params } as unknown as APIContext;
}

export function jsonResponse(
  body: unknown,
  init: { status?: number; setCookies?: string[] } = {},
): Response {
  const headers = new Headers({ "Content-Type": "application/json" });
  for (const c of init.setCookies ?? []) headers.append("Set-Cookie", c);
  return new Response(JSON.stringify(body), {
    status: init.status ?? 200,
    headers,
  });
}

export function mockFetch(...responses: Response[]) {
  const fn = vi.fn<typeof fetch>();
  for (const r of responses) fn.mockResolvedValueOnce(r);
  vi.stubGlobal("fetch", fn);
  return fn;
}

export function sentHeaders(fn: ReturnType<typeof mockFetch>, call: number) {
  return new Headers(fn.mock.calls[call][1]?.headers);
}

export function sentBody(fn: ReturnType<typeof mockFetch>, call: number) {
  return fn.mock.calls[call][1]?.body;
}
