import type { APIRoute } from "astro";

export const POST: APIRoute = async ({ request: req }) => {
  const backend = process.env.BACKEND_BASE || "http://localhost:8000";
  const cookieHeader = req.headers.get("Cookie");
  const headers: HeadersInit = {};
  if (cookieHeader) headers["Cookie"] = cookieHeader;
  const contentType = req.headers.get("Content-Type");
  if (contentType) headers["Content-Type"] = contentType;

  const res = await fetch(`${backend}/upload`, {
    method: "POST",
    headers,
    body: req.body,
    // @ts-expect-error - duplex needed for streaming
    duplex: "half",
  });

  const responseHeaders = new Headers({
    "Content-Type": "application/json",
  });
  for (const cookie of res.headers.getSetCookie()) {
    responseHeaders.append("Set-Cookie", cookie);
  }

  return new Response(res.body, {
    status: res.status,
    headers: responseHeaders,
  });
};
