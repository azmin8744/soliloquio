# Models Architecture

## Overview
The `packages/models` package holds the SeaORM entities (`Model`, `ActiveModel`, `Entity`, `Relation`). All other crates depend on it.

## Design Principle: Generated Code Only
`models` is **fully generated from the database schema**, so it must never be edited by hand.

-   **Source of truth**: `schema.sql`.
-   **Regenerate**: Run `make migrate` (or `make reset_database`), then `make entity`. That runs `sea-orm-cli generate entity` and overwrites `packages/models/src`.
-   **Consequence**: Any hand-written code placed in `models` is lost on the next regeneration. Code that extends entities belongs in other crates:
    -   Model-level validation (`ActiveModelValidator` impls) goes in `repositories/src/validation`.
    -   Business logic goes in `services`.
    -   GraphQL type mapping goes in `graphql`.
