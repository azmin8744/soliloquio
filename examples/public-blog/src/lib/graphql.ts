import { env } from "@/lib/env.ts";

export async function request<T>(
  query: string,
  variables?: Record<string, unknown>,
): Promise<T> {
  const { apiUrl, apiKey } = env();
  if (!apiKey) throw new Error("PUBLIC_API_KEY is not set");
  const response = await fetch(apiUrl, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "X-API-Key": apiKey,
    },
    body: JSON.stringify({ query, variables }),
  });

  if (!response.ok) {
    throw new Error(`GraphQL request failed: ${response.statusText}`);
  }

  const json = await response.json();

  if (json.errors && json.errors.length > 0) {
    throw new Error(json.errors[0].message);
  }

  return json.data;
}

// relative asset path (e.g. /uploads/x.png) -> api origin + path
export function resolveAssetUrl(
  coverImage: string | null,
  apiUrl: string,
): string | null {
  if (!coverImage) return null;
  if (coverImage.startsWith("http")) return coverImage;
  return `${new URL(apiUrl).origin}${coverImage}`;
}

// backend serves uploads at /assets/<key>; editor inserts root-relative
const CONTENT_ASSET_RE = /(\s(?:src|href)=["'])\/assets\//g;

/** Root-relative /assets/ src/href in post html -> api origin. */
export function resolveContentAssets(html: string, apiUrl: string): string {
  return html.replace(CONTENT_ASSET_RE, `$1${new URL(apiUrl).origin}/assets/`);
}
