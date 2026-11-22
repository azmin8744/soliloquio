# GraphQL Architecture

## Overview
The `packages/graphql` package is the application's API layer. It defines two schemas, which are built and served by `src/main.rs`:

-   **Main schema** (`/`): `Queries`, `Mutations`, `Subscriptions` from `authenticated`. Uses JWT auth (an `Authorization` header or cookies).
-   **Public schema** (`/public`): `PublicQueryRoot` from `public`. Read-only, authenticated by API key (`x-api-key`), and protected by complexity/depth limits plus a rate limiter.

Resolvers call `services` only, then map the results to GraphQL types.

## Module Structure
-   **`authenticated`**: The main schema roots. Each root is a `MergedObject` combining per-domain objects.
    -   `queries`: `users` (`me`, `apiKeys(siteId)`), `posts` (`posts(siteId)`, `post(id)`), `assets`, `sites` (`sites`, `site(id)`), `tags` (`tags(siteId)`), `webhooks` (`webhooks(siteId)`, `webhookDeliveries(webhookId, first)`). `Post.tags` lists a post's tags.
    -   `mutations`: `users` (sign up/in, tokens, passwords, email verification, API keys per site), `posts` (`addPost` takes `siteId`), `assets`, `sites` (`createSite`, `updateSite`), `tags` (`createTag`, `renameTag`, `deleteTag`), `webhooks` (`createWebhook`, `updateWebhook`, `deleteWebhook`, `rotateWebhookSecret`, `sendTestWebhook`; secret only in `WebhookWithSecret`, header values never returned). `addPost` / `updatePost` accept `tagNames` (omit = keep; missing tags created). Each mutation file defines its own `InputObject` and `From` conversion into the service input.
    -   `subscriptions`: `Subscriptions` plus `on_connection_init`, which handles the WebSocket token handshake.
-   **`public`**: The public schema.
    -   `queries`: `posts` (`tag` slug filter), `post`, `author`, `tag(slug)`, `tags` (tags with published posts + `postCount`), all scoped to the API key's site (no site argument). `author` is the site persona (`id` = site id).
    -   `types`: Public-facing types (`PublicPost`, `PublicAuthor`, `PublicTag`). `PublicPost.tags`, `PublicPost.author`, `PublicTag.postCount` and `Post.tags` go through DataLoaders (`loaders.rs`). `tag(slug)` returns null for unknown or draft-only tags..
    -   `rate_limiter`: A sliding-window complexity budget per API key.
    -   `build_public_schema`: Reads `PUBLIC_MAX_COMPLEXITY`, `PUBLIC_MAX_DEPTH`, `PUBLIC_COMPLEXITY_BUDGET` and `PUBLIC_COMPLEXITY_WINDOW_SECS`.
-   **`types`**: GraphQL object types for the main schema (`post`, `user`, `site`, `asset`, `api_key`, `authorized_user`, `sort`), kept separate from resolver logic.
-   **`errors`**: `DbError` and `AuthError`, the GraphQL objects used as variants of mutation result unions.
-   **`config`**: `SingleUserMode` flag (env `SINGLE_USER_MODE`).
-   **`utilities`**:
    -   `requires_auth`: The `RequiresAuth` trait (`require_authenticate_as_user`).
    -   `cookies`: Cookie helpers.
    -   `markdown`: Markdown rendering via `MarkdownCache`.

## Data Flow
1.  **Request reception**: Actix receives the request. `main.rs` attaches the `Token` (main schema) or `PublicApiKey` (public schema) as per-request data.
2.  **Authentication**: Main schema resolvers call `RequiresAuth::require_authenticate_as_user`. Public resolvers validate the API key with `services::api_keys`.
3.  **Resolver execution**: The matching resolver runs.
4.  **Business logic / data access**: The resolver calls `services` only (`posts`, `users`, `assets`, auth, tokens, API keys, email). `graphql` has no `repositories` dependency; SeaORM entities appear only in tests.
5.  **Model transformation**: Models are mapped to GraphQL types, either through helper functions (`model_to_post_type`, `model_to_public_post`) or through `impl From<Model>` (for example `Asset`).
6.  **Response serialization**: async-graphql serializes the result.

## Key Patterns and Design Decisions
-   **Pagination**: Relay-style `Connection`/`Edge` for authenticated `posts` and `assets` and for public `posts`. Public `posts` adds extra fields via `PostConnectionExtra`.
-   **Type mapping**: Explicit model→type conversion decouples the DB schema from the API. Note: `model_to_post_type` is duplicated in `authenticated/queries/posts.rs` and `authenticated/mutations/posts/mod.rs`.
-   **Error handling**: There are two styles:
    -   Most mutations return a result union, such as `PostMutationResult` or `SignUpResult`, whose variants include `DbError`/`AuthError`, plus `ValidationErrorType`/`NotFoundError` where applicable. Each resolver maps its domain error (`PostError`, `UserError`, `AssetError`) to its union via a small helper (`post_error_to_result`, per-file `user_error_to_result`).
    -   Query errors return `async_graphql::Error`.
-   **Dependency injection**: Shared state lives in schema `Context` data, so there are no globals:
    -   `DatabaseConnection`, `MarkdownCache`, `EmailService`, `SingleUserMode` and `Arc<StorageDriver>` are set at build time.
    -   `Token` and `PublicApiKey` are set per request.

## DataLoaders
`loaders.rs` defines batch loaders (`TagsByPost`, `PublishedCountByTag`, `SiteById`) registered on both schemas via `loaders::register`. They are uncached (batching only), so one instance is shared across requests without stale data. Resolvers use the helpers `loaders::tags_of`, `published_count`, `site` instead of calling services per item. `prevPost` / `nextPost` are still per item (detail page only).
