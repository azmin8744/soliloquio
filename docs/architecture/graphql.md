# GraphQL Architecture

## Overview
The `packages/graphql` package is the application's API layer. It defines two schemas, which are built and served by `src/main.rs`:

-   **Main schema** (`/`): `Queries`, `Mutations`, `Subscriptions` from `authenticated`. Uses JWT auth (an `Authorization` header or cookies).
-   **Public schema** (`/public`): `PublicQueryRoot` from `public`. Read-only, authenticated by API key (`x-api-key`), and protected by complexity/depth limits plus a rate limiter.

Resolvers orchestrate calls into `services` (business logic) and `repositories` (data access), then map the results to GraphQL types.

## Module Structure
-   **`authenticated`**: The main schema roots. Each root is a `MergedObject` combining per-domain objects.
    -   `queries`: `users`, `posts`, `assets`.
    -   `mutations`: `users` (sign up/in, tokens, passwords, email verification, API keys), `posts`, `assets`, and `input_validators`.
    -   `subscriptions`: `Subscriptions` plus `on_connection_init`, which handles the WebSocket token handshake.
-   **`public`**: The public schema.
    -   `queries`: `posts`, `post`, `author`, all scoped to the user who owns the API key.
    -   `types`: Public-facing types (`PublicPost`, `PublicAuthor`).
    -   `rate_limiter`: A sliding-window complexity budget per API key.
    -   `build_public_schema`: Reads `PUBLIC_MAX_COMPLEXITY`, `PUBLIC_MAX_DEPTH`, `PUBLIC_COMPLEXITY_BUDGET` and `PUBLIC_COMPLEXITY_WINDOW_SECS`.
-   **`types`**: GraphQL object types for the main schema (`post`, `user`, `asset`, `api_key`, `authorized_user`, `sort`), kept separate from resolver logic.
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
4.  **Business logic / data access**: The resolver calls one of three layers:
    -   `services` for posts (`services::posts`), auth, tokens, API keys, email and asset storage;
    -   `repositories` for user and asset queries (`UserRepository`, `AssetRepository`);
    -   SeaORM entities directly, in a few spots (for example `public::queries` `author`).

    Direction: all resolvers should call `services` only. Posts are already migrated; users, assets and the rest are not yet.
5.  **Model transformation**: Models are mapped to GraphQL types, either through helper functions (`model_to_post_type`, `model_to_public_post`) or through `impl From<Model>` (for example `Asset`).
6.  **Response serialization**: async-graphql serializes the result.

## Key Patterns and Design Decisions
-   **Pagination**: Relay-style `Connection`/`Edge` for authenticated `posts` and `assets` and for public `posts`. Public `posts` adds extra fields via `PostConnectionExtra`.
-   **Type mapping**: Explicit model→type conversion decouples the DB schema from the API. Note: `model_to_post_type` is duplicated in `authenticated/queries/posts.rs` and `authenticated/mutations/posts/mod.rs`.
-   **Error handling**: There are two styles:
    -   Most mutations return a result union, such as `PostMutationResult` or `SignUpResult`, whose variants include `DbError`/`AuthError`. `PostMutationResult` also includes `ValidationErrorType` and `NotFoundError`, which `post_error_to_result` maps from `services::posts::PostError`.
    -   Query errors return `async_graphql::Error`.
-   **Dependency injection**: Shared state lives in schema `Context` data, so there are no globals:
    -   `DatabaseConnection`, `MarkdownCache`, `EmailService`, `SingleUserMode` and `Arc<StorageDriver>` are set at build time.
    -   `Token` and `PublicApiKey` are set per request.
