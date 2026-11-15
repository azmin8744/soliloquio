//! Assigns each user's default site to posts/api_keys with NULL site_id. Idempotent.
use sea_orm::Database;
use services::{sites, users};
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("DATABASE_URL not set");
        return ExitCode::FAILURE;
    };
    let db = match Database::connect(&url).await {
        Ok(db) => db,
        Err(e) => {
            eprintln!("connect failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let all = match users::list_all(&db).await {
        Ok(u) => u,
        Err(e) => {
            eprintln!("list users failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    let (mut posts, mut keys, mut failed) = (0, 0, 0);
    for user in &all {
        match sites::backfill_user(&db, user).await {
            Ok(r) => {
                posts += r.posts;
                keys += r.api_keys;
            }
            Err(e) => {
                failed += 1;
                eprintln!("user {}: {e}", user.id);
            }
        }
    }
    println!("users={} posts={posts} api_keys={keys} failed={failed}", all.len());
    if failed > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
