# Services Architecture

## Overview
The `packages/services` package holds business logic: posts, auth/tokens, API keys, verification tokens, email, asset storage and validation. Its modules are plain async functions that take a `&DatabaseConnection`.

-   **Dependencies**: `services` → `repositories` → `models`. `repositories` must not depend on `services`, because that would create a crate cycle.
-   **Migrated modules**: `posts` goes through `repositories`.
-   **Not yet migrated**: the older modules still use SeaORM entities directly. The goal is for `graphql` to call only `services`.

## Module Structure
Modules exported from `lib.rs`:

-   **`posts`**: Wraps `PostRepository`.
    -   Writes (`create`, `update`, `delete`) take a `&users::Model`, enforce email verification and validate a `PostInput`. Length limits are counted in chars, not bytes.
    -   Reads: `list`, `search` and `get` for the owner; `list_published`, `search_published`, `get_published(_by_slug)` and `prev/next_published` for the public API.
    -   `update` and `delete` check ownership first and return `NotFound` if the post is missing.
    -   Errors are returned as `PostError { EmailNotVerified, NotFound, Validation, Db }`.
    -   Re-exports `PostSortBy`, `SortDirection` and `PaginatedPosts`.

-   **`authentication`**:
    -   `token`: JWT `Token` (claims, expiry, user id, jti), plus `generate_token`, `generate_refresh_token` and `hash_token` (SHA256).
    -   `refresh_token`: Create, validate and revoke refresh tokens, including revoke-all, cleanup of expired tokens and session listing. Tokens are stored hashed in `refresh_tokens`.
    -   `authenticator`: `get_user(db, token)` resolves the user from an access token.
    -   `claims`: The JWT claims struct.
-   **`api_keys`**: Defines `generate`, `create`, `validate`, `revoke` and `list`. Keys are stored as hashes. `validate` returns the owning user's id.
-   **`verification_token`**: Defines `create_token`, `validate_token` and `cleanup_expired`. These tokens are used for email verification and password reset.
-   **`email`**: `EmailService`, which sends over SMTP via `lettre`. `from_env` reads `SMTP_HOST`, `SMTP_PORT`, `SMTP_FROM`, `SMTP_USER` and `SMTP_PASSWORD`. It sends password-reset and verification mails.
-   **`assets`**: The `StorageDriver` enum (currently only `Local(LocalStorageDriver)`) and `process_and_store`, which decodes an image and stores resized WebP variants.
-   **`validation`**:
    -   `InputValidator` + `ValidationErrors`: Validation for GraphQL inputs. It is implemented in `graphql/.../input_validators.rs`.
    -   `FieldValidator`: Field-level checks.
    -   `validate_password`: Password rules.

    Model-level validation (`ActiveModelValidator`) is not here; it lives in `repositories/src/validation` (see [Models](./models.md)).

## Data Flow
1.  A `graphql` resolver receives the request.
2.  If the operation has input, the resolver validates it via `InputValidator::validate()`.
3.  The resolver calls a service function directly, e.g. `api_keys::validate(db, key)` or `refresh_token::create_refresh_token(...)`. Resolvers pull `DatabaseConnection`, `EmailService` and `StorageDriver` from the GraphQL context and pass them in.
4.  The service applies business rules, then reads and writes data. `posts` does this via `repositories`; the older modules use SeaORM entities. It returns a domain result or error.
5.  The resolver maps the result or error to GraphQL types.

## Key Patterns and Design Decisions
-   **Free functions over service objects**: Most modules expose stateless async fns. Only `EmailService` and `StorageDriver` are stateful structs, and both are built once in `main.rs` and shared via the GraphQL context.
-   **Enum-based storage driver**: `StorageDriver` is an enum rather than a trait object, which leaves room for more backends later.
-   **Validation split**: Input-shape validation lives in `services` (`InputValidator`, used by the API layer). Model invariants live in `repositories` (`ActiveModelValidator`).
-   **Domain errors**: Each module defines its own error type:
    -   `PostError`: post operations.
    -   `AuthError`: token errors.
    -   `AuthenticationError`, which wraps `BadCredentialsError` and `DbError`.
    -   `TokenError`: verification tokens.
    -   `PasswordValidationError`: password rule failures.
    -   `StorageError`: asset storage failures.

    `graphql` maps these to its own `AuthError` / `DbError` GraphQL objects.
