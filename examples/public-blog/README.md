# Soliloquio Public Blog — Starter Template

Minimal read-only blog frontend for the Soliloquio public API. Fork it and
customize.

Astro (SSR, `@astrojs/node` standalone) + Tailwind CSS. Pure `.astro`
components: zero client-side JavaScript. Supports RSS 2.0 (`/rss.xml`).

## Prerequisites

- Node.js 24+ and pnpm (`corepack enable`)
- Running Soliloquio backend
- API key from the admin UI (Settings → API Keys)

## Setup

```bash
cp .env.example .env   # edit PUBLIC_API_URL, PUBLIC_API_KEY, SITE_TITLE
pnpm install
pnpm dev               # http://localhost:3000
```

## Commands

```bash
pnpm dev       # dev server (loads .env)
pnpm build     # production build -> dist/
pnpm preview   # preview production build (loads .env)
pnpm start     # run built server (loads .env if present)
pnpm check     # type check (astro check)
pnpm test      # unit tests (vitest)
```

## Environment Variables

Read at **runtime** via `process.env` on each request, never at build time.

| Variable         | Required | Default                        | Notes                       |
| ---------------- | -------- | ------------------------------ | --------------------------- |
| `PUBLIC_API_URL` | yes      | `http://localhost:8000/public` | public GraphQL endpoint     |
| `PUBLIC_API_KEY` | yes      | —                              | `slq_...`                   |
| `SITE_TITLE`     | yes      | `Blog`                         | `<title>`, OG tags, footer  |
| `SITE_URL`       | no       | —                              | `og:url` base; enables RSS  |
| `POSTS_PER_PAGE` | no       | `10`                           | clamped to 1..100           |
| `PORT`           | no       | `3000`                         | server port                 |
| `HOST`           | no       | `localhost` (`0.0.0.0` Docker) | bind address (built server) |

> **Keep the API key server-side.** Despite the `PUBLIC_` prefix (kept for
> compatibility), these are secrets. Never read them via `import.meta.env`:
> Astro/Vite inlines `PUBLIC_*` into bundles. `astro.config.mjs` also sets
> `vite.envPrefix` to an unused prefix so no `PUBLIC_*` value from `.env` or
> the shell is baked into `dist/` at build.

## Routes

| Path            | Description                               |
| --------------- | ----------------------------------------- |
| `/?page=N`      | post list, paginated                      |
| `/posts/[slug]` | post by slug; a UUID param looks up by id |
| `/tags/[slug]`  | posts with tag, paginated (`?page=N`)     |
| `/rss.xml`      | RSS 2.0 feed (needs `SITE_URL`, else 404) |
| anything else   | 404 page (real 404 status)                |

Posts without a slug link to `/posts/<id>`.

### RSS feed

RSS 2.0 only (no Atom / JSON Feed), via
[`@astrojs/rss`](https://docs.astro.build/en/recipes/rss/).

- Latest 20 posts by first publish date, **full content**
  (`<content:encoded>`), tags as `<category>`
- Channel description: author bio (fallback `<name>'s blog`, then
  `SITE_TITLE`)
- Needs `SITE_URL`: feed links must be absolute. Unset → `/rss.xml` 404s and
  no autodiscovery `<link>` is emitted
- `Cache-Control: public, max-age=300`
- Code: `src/pages/rss.xml.ts`, `src/lib/feed.ts`
- SSG (see guide below): prerendered to `dist/rss.xml` at build, so
  `SITE_URL` must be set at build time; response headers are up to your host

## Customization

- List item: `src/components/PostCard.astro`
- Tag chips: `src/components/TagList.astro` (index shows tags by post count,
  top 15 then a toggle; tags without published posts 404)
- Post page: `src/pages/posts/[slug].astro`. Content renders inside
  `<div class="prose">`; tweak via Tailwind Typography in
  `tailwind.config.ts`
- Site title: `src/components/SiteTitle.astro`
- Pagination: `src/components/Pagination.astro`
- Data access: `src/lib/posts.ts` (pure functions, reusable from
  `getStaticPaths`)

### Post HTML is trusted

`post.content` is HTML the backend renders from the author's Markdown
(pulldown-cmark, **no sanitization** — raw HTML in Markdown passes through).
It's injected with `set:html`. That's fine when you trust your authors. If
not, sanitize before rendering (e.g. `sanitize-html`).

## Docker

```bash
docker build -t public-blog .
docker run --rm -p 3000:3000 \
  -e PUBLIC_API_URL=http://host.docker.internal:8000/public \
  -e PUBLIC_API_KEY=slq_... \
  -e SITE_TITLE="My Blog" \
  public-blog
```

`.env` is excluded from the image; pass config at run time.

## Deployment

Standard Node server: `pnpm build && pnpm start` on any Node 24 host, or the
Docker image. For other hosts (Vercel, Cloudflare, Netlify) swap the adapter
in `astro.config.mjs` — see the
[Astro adapter docs](https://docs.astro.build/en/guides/on-demand-rendering/).

## Static Site (SSG) Guide

Default is SSR: new posts show immediately, the API key stays on the server.
To pre-render to static HTML instead:

1. `astro.config.mjs`: remove `output: "server"` and the adapter (static is
   Astro's default).
2. Env is then read **at build time** (still via `process.env`, run
   `node --env-file=.env ./node_modules/astro/bin/astro.mjs build`). The key
   stays out of the output HTML as long as you don't render it.
3. `src/pages/posts/[slug].astro`: export `getStaticPaths()` that pages
   through `getPosts()` and returns `{ params: { slug: post.slug || post.id } }`
   per post; drop the `return new Response(null, { status: 404 })` branch.
4. Query params don't exist at build time, so switch pagination to paths:
   add `src/pages/page/[page].astro` with `getStaticPaths()` returning
   `1..totalPages`, read `Astro.params.page`, and change the links in
   `Pagination.astro` from `/?page=N` to `/page/N`.
5. RSS: `src/pages/rss.xml.ts` prerenders as-is; set `SITE_URL` at build
   (unset -> no `dist/rss.xml`; build still succeeds).
6. Rebuild + redeploy on publish (e.g. CI job triggered by a webhook).

Mixed: keep SSR and add `export const prerender = true` to individual pages
that don't depend on request data.
