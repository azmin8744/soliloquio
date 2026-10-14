import type { APIRoute } from "astro";
import { isTraversalPath } from "@/utils/path_guard.ts";

export const GET: APIRoute = async ({ params }) => {
  const backend = process.env.BACKEND_BASE || "http://localhost:8000";
  const path = params.path ?? "";
  if (isTraversalPath(path)) {
    return new Response(null, { status: 400 });
  }
  const res = await fetch(`${backend}/assets/${path}`);
  if (!res.ok) {
    return new Response(null, { status: res.status });
  }
  return new Response(res.body, {
    status: 200,
    headers: { "Content-Type": "image/webp" },
  });
};
