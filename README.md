# Soliloquio

Self-hosted blogging platform with a public GraphQL API.

Write and publish posts in markdown. Expose them through a public API so any frontend can consume your blog. Run it yourself.

## Features

- Markdown post editor with live preview
- Public GraphQL API with API key authentication and per-key rate limiting
- Media library with automatic WebP conversion
- Email verification and password reset
- Single-user mode (locks registration after first account)
- JWT auth with multi-device refresh tokens
- GraphQL subscriptions

## Quick start

**Prerequisites:** [Rust](https://rustup.rs), [Docker](https://docs.docker.com/get-docker/), [Node.js 24+](https://nodejs.org) with pnpm (`corepack enable`), [overmind](https://github.com/DarthSim/overmind), [bacon](https://dystroy.org/bacon/) (`cargo install bacon`)

```sh
# 1. Start PostgreSQL + MailCatcher
docker-compose up -d

# 2. Configure environment
cp .env.example .env
# Edit .env — at minimum set TOKEN_SECRET and HOST_NAME

# 3. Set up the database
make reset_database

# 4. Install frontend dependencies
(cd client && pnpm install)

# 5. Start backend (http://localhost:8000) + frontend (http://localhost:3000)
overmind start
```

Overmind runs the `Procfile` and loads `.env`. The backend (`bacon run`) rebuilds on change, and the frontend hot-reloads.

- `overmind connect backend`: attach to a process (detach with `Ctrl-b d`)
- `overmind restart frontend`: restart one process
- `overmind start -D`, then `overmind echo` / `overmind quit`: run as a daemon

Without overmind, run each `Procfile` line in its own terminal. The backend does not read `.env` itself, so export it first (e.g. `set -a; . ./.env; set +a`, or use direnv with the bundled `.envrc`).

GraphiQL IDE is available at http://localhost:8000.

## Production deployment

```sh
cp .env.example .env
# Edit .env for production values (see Environment variables below)
docker-compose -f compose.prod.yml up -d
```

### Migration

The `migrate` image (`Dockerfile.migrate`, pushed by CI as `registry.example.com/soliloquio/soliloquio/migrate`) applies `schema.sql` with psqldef. Run it on the compose network (`<project>_default`, see `docker network ls`):

```sh
docker run --rm --network soliloquio_default --env-file .env \
  registry.example.com/soliloquio/soliloquio/migrate migrate --dry-run   # preview
docker run --rm --network soliloquio_default --env-file .env \
  registry.example.com/soliloquio/soliloquio/migrate migrate
```

Env: `POSTGRES_PASSWORD` (required), `DB_HOST` (default `database`), `DB_PORT` (`5432`), `DB_USER` (`postgres`), `DB_NAME` (`soliloquio`). Extra args go to psqldef.

Destructive changes (DROP COLUMN/INDEX) are skipped unless enabled. Bare `--enable-drop` also drops extensions and the postgis `topology` trigger, so scope it (preview with `--dry-run` first):

```sh
docker run --rm --network soliloquio_default --env-file .env \
  registry.example.com/soliloquio/soliloquio/migrate migrate \
  --enable-drop --skip-extension --config-inline 'target_schema: public' --dry-run
```

Locally: `make migrate MIGRATE_ARGS="--enable-drop --skip-extension --config-inline 'target_schema: public'"`.

#### Issue #2 Part 2 upgrade (sites NOT NULL)

The Part 1 app writes posts/api_keys without `site_id`, signs up users without a site and still edits `users.display_name`/`bio`. Anything written after the last backfill breaks `SET NOT NULL` or is lost when the columns drop. So write nothing in between:

1. Stop the app (`docker compose -f compose.prod.yml stop backend frontend`).
2. Backfill with the **Part 1** migrate image, pinned by its commit tag (`:latest` is Part 2 once merged): `... migrate:<part1-sha> backfill` (needs `DATABASE_URL`, e.g. `@database:5432`).
3. Part 2 image: run the scoped `--enable-drop` command above with `--dry-run`. Expect `SET NOT NULL` ×2, new `idx_posts_site_*` / `idx_api_keys_site`, drops of `idx_posts_user_*` / `idx_api_keys_user`, `fk_api_keys_site` drop+add, drop `users.bio` / `display_name`, `posts_search_idx` drop+recreate. Without `--enable-drop`, the old unique `idx_posts_user_slug` stays and the same slug can't be used on two sites.
4. Apply (same command without `--dry-run`).
5. Deploy Part 2 app + frontend together (admin GraphQL is breaking), start them.

Key production settings:
- `SECURE_COOKIES=true`
- `BIND_ADDR=0.0.0.0:8000`
- `LOG_FORMAT=json`
- Strong random `TOKEN_SECRET`

## Environment variables

### Database

| Variable | Default | Description |
|---|---|---|
| `DATABASE_URL` | — | PostgreSQL connection string |
| `DB_NAME` | `soliloquio` | Database name |
| `POSTGRES_PASSWORD` | — | PostgreSQL password |

### Auth

| Variable | Default | Description |
|---|---|---|
| `TOKEN_SECRET` | — | JWT signing secret |
| `TOKEN_EXPIRATION_SECONDS` | `3600` | Access token lifetime (seconds) |
| `REFRESH_TOKEN_EXPIRATION_DAYS` | `7` | Refresh token lifetime (days) |
| `HOST_NAME` | `localhost` | JWT issuer hostname |

### Server

| Variable | Default | Description |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:8000` | Server bind address |
| `SECURE_COOKIES` | `false` | Set `true` in production |
| `SINGLE_USER_MODE` | `false` | Disable registration after first user |
| `RUST_LOG` | `info` | Log level filter |
| `LOG_FORMAT` | `pretty` | `json` for structured logging |

### CORS

| Variable | Default | Description |
|---|---|---|
| `ALLOWED_ORIGINS` | `http://localhost:3000` | Comma-separated allowed origins (main endpoint) |
| `PUBLIC_CORS_ORIGINS` | `*` | Comma-separated allowed origins (`/public` endpoint) |

### Email

Required for email verification and password reset.

| Variable | Default | Description |
|---|---|---|
| `SMTP_HOST` | `localhost` | SMTP server |
| `SMTP_PORT` | `1025` | SMTP port |
| `SMTP_USER` | — | SMTP username |
| `SMTP_PASSWORD` | — | SMTP password |
| `SMTP_FROM` | `noreply@example.com` | From address |
| `APP_BASE_URL` | `http://localhost:3000` | Frontend base URL for email links |

### Public API rate limiting

| Variable | Default | Description |
|---|---|---|
| `PUBLIC_MAX_COMPLEXITY` | `1000` | Max query complexity per request |
| `PUBLIC_MAX_DEPTH` | `5` | Max query depth per request |
| `PUBLIC_COMPLEXITY_BUDGET` | `10000` | Complexity budget per window per API key |
| `PUBLIC_COMPLEXITY_WINDOW_SECS` | `60` | Budget window duration (seconds) |

### Assets

| Variable | Default | Description |
|---|---|---|
| `UPLOAD_DIR` | `./uploads` | Local directory for uploaded assets |

## Architecture

**Backend:** Rust workspace — `models` (SeaORM entities) → `data-access-objects` (DAO layer) → `repositories` (data persistence logic) → `services` (business logic) → `graphql` (async-graphql schema) → `main` (Actix-web server).
For more details, see [`docs/README.md`](docs/README.md).

**Frontend:** Astro (SSR) with Preact islands, React Query, and Tailwind CSS. Uses a BFF pattern — all GraphQL calls go through `/api/graphql` so auth cookies stay server-side. See [`client/README.md`](client/README.md).

### Endpoints

| Path | Description |
|---|---|
| `POST /graphql` | Authenticated GraphQL API |
| `GET /` | GraphiQL IDE |
| `WS /ws` | GraphQL subscriptions |
| `POST /public` | Public API (API key auth) |
| `POST /upload` | Asset upload |
| `GET /assets/{key}` | Asset retrieval |
| `GET /health` | Health check |

## License

[AGPL-3.0](LICENSE) — forks that run as a service must open-source their changes.
