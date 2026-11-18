# Soliloquio Client

Astro (SSR, Node adapter) frontend with Preact islands, React Query, and
Tailwind CSS.

## Development Commands

```bash
pnpm install         # Install deps
pnpm dev             # Dev server with hot reload (PORT, default 3000)
pnpm build           # Production build -> dist/
pnpm preview         # Preview production build
pnpm start           # Run built server (node dist/server/entry.mjs)
pnpm check           # Type check (astro check)
pnpm lint            # ESLint (lint:fix to autofix)
pnpm format          # Prettier write (format:check in CI)
pnpm test            # Unit tests (vitest)
```

Requires Node.js 24+ and pnpm (`corepack enable`).

## Environment Variables

Read at runtime via `process.env` (not inlined at build).

| Variable           | Default                         | Description                      |
| ------------------ | ------------------------------- | -------------------------------- |
| `PORT`             | 3000 (dev), 8000 (Docker)       | Server port                      |
| `HOST`             | `localhost` (`0.0.0.0` Docker)  | Bind address (built server)      |
| `GRAPHQL_ENDPOINT` | `http://localhost:8000/graphql` | Backend GraphQL URL              |
| `BACKEND_BASE`     | `http://localhost:8000`         | Backend base for upload + assets |

## Architecture

### Directory Structure

```
client/
├── src/
│   ├── pages/            # File-based routing (SSR)
│   │   ├── index.astro   # Redirect -> last used / first site
│   │   ├── sites/[siteId]/ # posts.astro (editor), settings.astro (site meta + API keys)
│   │   ├── settings.astro (account + sites), 404.astro
│   │   ├── auth/         # signin, signup, forgot/reset/change password, verify_email
│   │   ├── assets/       # index.astro (library), [...path].ts (image proxy)
│   │   └── api/          # BFF endpoints
│   │       ├── graphql.ts    # GraphQL proxy with auth
│   │       ├── upload.ts     # Streaming multipart upload proxy
│   │       └── auth/         # me, logout, refresh
│   ├── layouts/          # BaseLayout (html shell), AppLayout (+ nav rail)
│   ├── islands/          # Hydrated interactive components (client:load)
│   ├── components/       # Presentational components
│   ├── services/         # API layer (auth/, posts/, sites/, assets/)
│   │   └── {domain}/
│   │       ├── api.ts    # GraphQL operations
│   │       ├── hooks.ts  # React Query hooks
│   │       ├── keys.ts   # Query key factory
│   │       └── types.ts  # TypeScript interfaces
│   ├── domains/          # Shared type definitions
│   ├── utils/            # graphql_client, query_client, signals, logger
│   └── styles/           # Tailwind entry (global.css)
├── tests/                # BFF endpoint tests (vitest)
└── public/               # Static assets
```

### Component Hierarchy

```
Pages/Layouts (.astro, SSR) → Islands (Hydrated) → Components (Presentational)
```

- **Pages**: Server-rendered `.astro` pages, no client JS
- **Islands**: Client-hydrated components, each wrapped in `QueryClientProvider`
- **Components**: Reusable UI elements (Button, Input, Card)

### State Management

| Scope        | Solution                              |
| ------------ | ------------------------------------- |
| Server state | React Query (`@tanstack/react-query`) |
| Local state  | Preact hooks (`useState`)             |
| Auth state   | httpOnly cookies (server-managed)     |

## BFF (Backend For Frontend)

The client uses a BFF pattern where all GraphQL requests go through
`/api/graphql` instead of directly to the backend. This enables secure
cookie-based authentication.

### GraphQL Proxy (`/api/graphql`)

- Forwards browser cookies to backend
- Forwards `Set-Cookie` headers from backend to browser
- Auto-retries on 401: calls refresh endpoint, retries original request
- Returns 401 to client on refresh failure (triggers redirect to signin)

### Auth Endpoints

| Endpoint            | Method | Description                    |
| ------------------- | ------ | ------------------------------ |
| `/api/auth/me`      | GET    | Check auth state, returns user |
| `/api/auth/logout`  | POST   | Revoke token + clear cookies   |
| `/api/auth/refresh` | POST   | Manual token refresh           |

## Authentication

Uses httpOnly cookies for secure token storage. Tokens are never exposed to
JavaScript.

### Flow

1. **Sign in/up**: Backend sets `access_token` and `refresh_token` cookies
2. **API requests**: BFF proxy forwards cookies to backend
3. **Token expiry**: BFF auto-refreshes on 401, retries request
4. **Logout**: BFF calls backend logout + clears cookies

### Cookies

| Cookie          | Duration | Purpose          |
| --------------- | -------- | ---------------- |
| `access_token`  | 1 hour   | JWT for API auth |
| `refresh_token` | 7 days   | Token refresh    |

Both are `httpOnly`, `SameSite=Lax`, `Path=/`.

## API Layer

GraphQL client with cookie-based auth:

- All requests include `credentials: "include"`
- No token management in client code
- Queries/mutations in `services/{domain}/api.ts`
- React Query hooks in `services/{domain}/hooks.ts`

## Key Dependencies

| Purpose       | Package                       |
| ------------- | ----------------------------- |
| Framework     | Astro 7 + @astrojs/node       |
| UI            | Preact 10 + @preact/signals 2 |
| Data fetching | @tanstack/react-query 5       |
| Styling       | Tailwind CSS 3 (PostCSS)      |
| Tests         | Vitest 4                      |
| Lint / format | ESLint 10 + Prettier 3        |
