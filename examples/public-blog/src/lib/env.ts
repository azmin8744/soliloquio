// read process.env per request, never import.meta.env: astro/vite inlines
// PUBLIC_* from import.meta.env into bundles -> would leak PUBLIC_API_KEY
export function env() {
  const perPage = parseInt(process.env.POSTS_PER_PAGE ?? "", 10);
  return {
    apiUrl: process.env.PUBLIC_API_URL || "http://localhost:8000/public",
    apiKey: process.env.PUBLIC_API_KEY || "",
    siteTitle: process.env.SITE_TITLE || "Blog",
    siteUrl: (process.env.SITE_URL || "").replace(/\/+$/, ""),
    postsPerPage: Number.isNaN(perPage)
      ? 10
      : Math.min(100, Math.max(1, perPage)),
  };
}
