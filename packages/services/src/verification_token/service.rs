use chrono::Utc;
use repositories::{VerificationTokenModel, VerificationTokenRepository};
use sea_orm::{DatabaseConnection, DbErr};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub use repositories::TokenKind;

#[derive(Debug)]
pub struct TokenError {
    pub message: String,
}

impl TokenError {
    fn new(msg: &str) -> Self {
        TokenError { message: msg.to_string() }
    }
}

impl From<DbErr> for TokenError {
    fn from(e: DbErr) -> Self {
        TokenError { message: e.to_string() }
    }
}

fn hash_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hasher.finalize().iter().fold(String::new(), |mut s, b| { use std::fmt::Write; write!(s, "{:02x}", b).unwrap(); s })
}

pub async fn create_token(
    db: &DatabaseConnection,
    user_id: Uuid,
    kind: TokenKind,
    expires_in_seconds: i64,
) -> Result<String, TokenError> {
    let raw_token = Uuid::new_v4().to_string();
    let expires_at = Utc::now().naive_utc() + chrono::Duration::seconds(expires_in_seconds);
    VerificationTokenRepository::create(db, user_id, hash_token(&raw_token), kind, expires_at)
        .await?;
    Ok(raw_token)
}

/// Consume token atomically. Used, expired, unknown → same error.
pub async fn validate_token(
    db: &DatabaseConnection,
    raw_token: &str,
    kind: TokenKind,
) -> Result<VerificationTokenModel, TokenError> {
    VerificationTokenRepository::consume(db, &hash_token(raw_token), kind)
        .await?
        .ok_or_else(|| TokenError::new("Invalid or expired token"))
}

pub async fn cleanup_expired(db: &DatabaseConnection) -> Result<u64, DbErr> {
    VerificationTokenRepository::delete_expired(db).await
}
