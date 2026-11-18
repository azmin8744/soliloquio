# Services Architecture

## Overview
The `packages/services` package holds business logic: posts, auth/tokens, API keys, verification tokens, email, asset storage and validation. Its modules are plain async functions that take a `&DatabaseConnection`.

-   **Dependencies**: `services` → `repositories` → `data-access-objects` → `models`. `repositories` must not depend on `services`, because that would create a crate cycle.
-   **Persistence only via `repositories`**: Every module reads and writes through a repository (`UserRepository`, `PostRepository`, `AssetRepository`, `ApiKeyRepository`, `SiteRepository`, `RefreshTokenRepository`, `VerificationTokenRepository`). `graphql` (and `src/upload.rs`) call only `services`.
-   **`models` is a dev-dependency**: Services use the model types that `repositories` re-exports (`UserModel`, `PostModel`, `AssetModel`, `ApiKeyModel`, `SiteModel`, `RefreshTokenModel`, `VerificationTokenModel`, `TokenKind`). These are aliases, so no conversion is needed. Any non-test `models::` use is a compile error. Tests may still use `models` directly.
-   **`sea_orm`** stays a dependency, for `DatabaseConnection`, `DbErr` and transactions.

## Module Structure
Modules exported from `lib.rs`:

-   **`posts`**: Wraps `PostRepository`.
    -   Writes (`create`, `update`, `delete`) take a `&UserModel`, enforce email verification and validate a `PostInput`. Length limits are counted in chars, not bytes.
    -   Reads: `list`, `search` and `get` for the owner; `list_published`, `search_published`, `get_published(_by_slug)` and `prev/next_published` for the public API.
    -   `update` and `delete` check ownership first and return `NotFound` if the post is missing.
    -   Errors are returned as `PostError { EmailNotVerified, NotFound, Validation, Db }`.
    -   Re-exports `PostSortBy`, `SortDirection` and `PaginatedPosts`.

-   **`users`**: Wraps `UserRepository`; owns argon2 hashing/verification.
    -   `sign_up` (single-user-mode gate), `authenticate` (sign-in credential check), `change_password`, `reset_password` (validates password before consuming the token), `verify_email`, `update` (email uniqueness → `EmailTaken`; returns `email_changed`).
    -   Both password changes revoke all refresh tokens.
    -   Reads: `get`, `find_by_email`, `list_all`. Helper: `send_verification_email` (best effort, used by resolvers).
    -   Input structs (`SignUpInput`, `SignInInput`, `ChangePasswordInput`, `UpdateUserInput`) implement `InputValidator`.
    -   Errors: `UserError { Validation, InvalidCredentials, InvalidToken, EmailTaken, RegistrationDisabled, Internal, Db }`.

-   **`authentication`**:
    -   `token`: JWT `Token` (claims, expiry, user id, jti), plus `generate_token`, `generate_refresh_token` and `hash_token` (SHA256).
    -   `refresh_token`: Create, validate and revoke refresh tokens, including revoke-all and cleanup of expired tokens. Tokens are stored hashed in `refresh_tokens`.
    -   `authenticator`: `get_user(db, token)` resolves the user from an access token.
    -   `claims`: The JWT claims struct.
-   **`sites`**: Issue #2 Part 1 (migration only). `ensure_default` (slug `default`, copies `display_name`/`bio` from user) and `backfill_user` (assigns default site to user's posts/api_keys with NULL `site_id`, one txn, idempotent). Used by `tools/backfill_sites` (`make backfill_sites`; prod: `migrate` image `backfill`). Create paths don't set `site_id` yet, so re-run right before Part 2 makes it NOT NULL.
-   **`api_keys`**: Defines `generate`, `create`, `validate`, `revoke` and `list`. Keys are stored as hashes. `validate` returns the owning user's id.
-   **`verification_token`**: Defines `create_token`, `consume_token` and `cleanup_expired`. These tokens are used for email verification and password reset.
    -   `consume_token` marks the token used with one conditional UPDATE (`used_at IS NULL AND expires_at > now`), so a token can't be used twice. Unknown, used and expired tokens all return the same `Invalid` error.
    -   It takes any `ConnectionTrait`. `users::reset_password` and `users::verify_email` consume the token and apply the user update in one transaction, so a failed update leaves the token usable.
-   **`email`**: `EmailService`, which sends over SMTP via `lettre`. `from_env` reads `SMTP_HOST`, `SMTP_PORT`, `SMTP_FROM`, `SMTP_USER` and `SMTP_PASSWORD`. It sends password-reset and verification mails.
-   **`assets`**: The `StorageDriver` enum (currently only `Local(LocalStorageDriver)`) and `process_and_store`, which decodes an image and stores resized WebP variants.
    -   `create` (process + store + insert), `list` (keyset paging, returns `has_next`), `delete` (ownership → `NotFound`, best-effort storage cleanup).
    -   Errors: `AssetError { NotFound, Invalid, Db }`.
-   **`validation`**:
    -   `InputValidator` + `ValidationErrors`: Input validation, implemented on service input structs (e.g. `services::users`).
    -   `FieldValidator`: Field-level checks. Length limits count chars, not bytes.
    -   `validate_password`: Password rules.

    Model-level validation (`ActiveModelValidator`) is not here; it lives in `repositories/src/validation` (see [Models](./models.md)).

## Data Flow
1.  A `graphql` resolver receives the request.
2.  The resolver converts its GraphQL input into the service's input struct (`From`).
3.  The resolver calls a service function, e.g. `users::sign_up(...)` or `api_keys::validate(db, key)`. Input validation happens inside the service. Resolvers pull `DatabaseConnection`, `EmailService` and `StorageDriver` from the GraphQL context and pass them in.
4.  The service applies business rules, then reads and writes data via `repositories`. It returns a domain result or error.
5.  The resolver maps the result or error to GraphQL types.

## Key Patterns and Design Decisions
-   **Free functions over service objects**: Most modules expose stateless async fns. Only `EmailService` and `StorageDriver` are stateful structs, and both are built once in `main.rs` and shared via the GraphQL context.
-   **Enum-based storage driver**: `StorageDriver` is an enum rather than a trait object, which leaves room for more backends later.
-   **Validation split**: Input-shape validation lives in `services` (`InputValidator` on service inputs, run by the service itself). Model invariants live in `repositories` (`ActiveModelValidator`).
-   **Domain errors**: Each module defines its own error type:
    -   `PostError`: post operations.
    -   `UserError`: user operations.
    -   `AssetError`: asset operations.
    -   `AuthError`: token errors.
    -   `AuthenticationError`, which wraps `BadCredentialsError` and `DbError`.
    -   `TokenError { Invalid, Db }`: verification tokens.
    -   `PasswordValidationError`: password rule failures.
    -   `StorageError`: asset storage failures.

    `graphql` maps these to its own `AuthError` / `DbError` GraphQL objects.
