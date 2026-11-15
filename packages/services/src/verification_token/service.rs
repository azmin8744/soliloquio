use chrono::Utc;
use repositories::{VerificationTokenModel, VerificationTokenRepository};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr};
use std::fmt;
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub use repositories::TokenKind;

#[derive(Debug, PartialEq)]
pub enum TokenError {
    /// Unknown, used, expired or wrong kind.
    Invalid(String),
    Db(String),
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenError::Invalid(m) | TokenError::Db(m) => f.write_str(m),
        }
    }
}

fn db_err(e: DbErr) -> TokenError {
    TokenError::Db(e.to_string())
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
        .await
        .map_err(db_err)?;
    Ok(raw_token)
}

/// Consume token atomically: on success it's marked used (single use).
/// Used, expired, unknown → same `Invalid` error.
/// Pass a txn to roll back consumption if a later step fails.
pub async fn consume_token<C: ConnectionTrait>(
    conn: &C,
    raw_token: &str,
    kind: TokenKind,
) -> Result<VerificationTokenModel, TokenError> {
    VerificationTokenRepository::consume(conn, &hash_token(raw_token), kind)
        .await
        .map_err(db_err)?
        .ok_or_else(|| TokenError::Invalid("Invalid or expired token".into()))
}

pub async fn cleanup_expired(db: &DatabaseConnection) -> Result<u64, DbErr> {
    VerificationTokenRepository::delete_expired(db).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;
    use sea_orm::TransactionTrait;

    #[tokio::test]
    async fn test_consume_twice_second_is_invalid() {
        let db = setup_test_db().await;
        let email = format!("vt_svc_twice_{}@example.com", Uuid::new_v4());
        let user = create_test_user(&db, &email, "x").await;
        let raw = create_token(&db, user.id, TokenKind::PasswordReset, 60).await.unwrap();

        assert!(consume_token(&db, &raw, TokenKind::PasswordReset).await.is_ok());
        assert!(matches!(
            consume_token(&db, &raw, TokenKind::PasswordReset).await,
            Err(TokenError::Invalid(_))
        ));

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_rollback_keeps_token_usable() {
        let db = setup_test_db().await;
        let email = format!("vt_svc_rb_{}@example.com", Uuid::new_v4());
        let user = create_test_user(&db, &email, "x").await;
        let raw = create_token(&db, user.id, TokenKind::PasswordReset, 60).await.unwrap();

        let txn = db.begin().await.unwrap();
        assert!(consume_token(&txn, &raw, TokenKind::PasswordReset).await.is_ok());
        txn.rollback().await.unwrap();

        assert!(consume_token(&db, &raw, TokenKind::PasswordReset).await.is_ok());

        cleanup_test_user(&db, user.id).await;
    }
}
