use chrono::{NaiveDateTime, Utc};
use data_access_objects::VerificationTokenDao;
use models::verification_tokens::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::sea_orm_active_enums::TokenKind;
pub use models::verification_tokens::Model as VerificationTokenModel;

pub struct VerificationTokenRepository;

impl VerificationTokenRepository {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        token_hash: String,
        kind: TokenKind,
        expires_at: NaiveDateTime,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            user_id: ActiveValue::set(user_id),
            token_hash: ActiveValue::set(token_hash),
            kind: ActiveValue::set(kind),
            expires_at: ActiveValue::set(expires_at),
            ..Default::default()
        };
        VerificationTokenDao::insert(db, am).await
    }

    /// Single conditional UPDATE: used/expired/unknown/wrong kind → `None`.
    pub async fn consume<C: ConnectionTrait>(
        conn: &C,
        token_hash: &str,
        kind: TokenKind,
    ) -> Result<Option<Model>, DbErr> {
        VerificationTokenDao::consume(conn, token_hash, kind, Utc::now().naive_utc()).await
    }

    pub async fn delete_expired(db: &DatabaseConnection) -> Result<u64, DbErr> {
        VerificationTokenDao::delete_expired(db, Utc::now().naive_utc()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    fn hash() -> String {
        format!("vt_{}", Uuid::new_v4())
    }

    fn in_secs(s: i64) -> NaiveDateTime {
        Utc::now().naive_utc() + chrono::Duration::seconds(s)
    }

    #[tokio::test]
    async fn test_consume_once() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "vt_once").await;
        let h = hash();
        VerificationTokenRepository::create(&db, user.id, h.clone(), TokenKind::PasswordReset, in_secs(60))
            .await
            .unwrap();

        let first = VerificationTokenRepository::consume(&db, &h, TokenKind::PasswordReset)
            .await
            .unwrap();
        let second = VerificationTokenRepository::consume(&db, &h, TokenKind::PasswordReset)
            .await
            .unwrap();

        assert_eq!(first.unwrap().user_id, user.id);
        assert!(second.is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_consume_rejects_wrong_kind() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "vt_kind").await;
        let h = hash();
        VerificationTokenRepository::create(&db, user.id, h.clone(), TokenKind::EmailVerification, in_secs(60))
            .await
            .unwrap();

        let got = VerificationTokenRepository::consume(&db, &h, TokenKind::PasswordReset)
            .await
            .unwrap();
        assert!(got.is_none());
        // still usable with right kind
        assert!(
            VerificationTokenRepository::consume(&db, &h, TokenKind::EmailVerification)
                .await
                .unwrap()
                .is_some()
        );

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_consume_rejects_expired() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "vt_exp").await;
        let h = hash();
        VerificationTokenRepository::create(&db, user.id, h.clone(), TokenKind::PasswordReset, in_secs(-1))
            .await
            .unwrap();

        let got = VerificationTokenRepository::consume(&db, &h, TokenKind::PasswordReset)
            .await
            .unwrap();
        assert!(got.is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_consume_concurrent_only_one_wins() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "vt_race").await;
        let h = hash();
        VerificationTokenRepository::create(&db, user.id, h.clone(), TokenKind::PasswordReset, in_secs(60))
            .await
            .unwrap();

        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let db = db.clone();
                let h = h.clone();
                tokio::spawn(async move {
                    VerificationTokenRepository::consume(&db, &h, TokenKind::PasswordReset)
                        .await
                        .unwrap()
                        .is_some()
                })
            })
            .collect();
        let mut wins = 0;
        for t in tasks {
            if t.await.unwrap() {
                wins += 1;
            }
        }
        assert_eq!(wins, 1);

        cleanup_user_by_email(&db, &email).await;
    }
}
