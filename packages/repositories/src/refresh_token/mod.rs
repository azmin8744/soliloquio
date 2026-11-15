use chrono::{NaiveDateTime, Utc};
use data_access_objects::RefreshTokenDao;
use models::refresh_tokens::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::refresh_tokens::Model as RefreshTokenModel;

pub struct RefreshTokenRepository;

impl RefreshTokenRepository {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        token_hash: String,
        expires_at: NaiveDateTime,
        device_info: Option<String>,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            user_id: ActiveValue::set(user_id),
            token_hash: ActiveValue::set(token_hash),
            expires_at: ActiveValue::set(expires_at),
            device_info: ActiveValue::set(device_info),
            created_at: ActiveValue::set(Utc::now().naive_utc()),
            last_used_at: ActiveValue::set(None),
        };
        RefreshTokenDao::insert(db, am).await
    }

    pub async fn find_valid_by_hash(
        db: &DatabaseConnection,
        token_hash: &str,
    ) -> Result<Option<Model>, DbErr> {
        RefreshTokenDao::find_valid_by_hash(db, token_hash, Utc::now().naive_utc()).await
    }

    /// `false` if row gone (e.g. revoked concurrently).
    pub async fn touch_last_used(db: &DatabaseConnection, id: Uuid) -> Result<bool, DbErr> {
        Ok(RefreshTokenDao::set_last_used(db, id, Utc::now().naive_utc()).await? > 0)
    }

    pub async fn delete_by_hash(db: &DatabaseConnection, token_hash: &str) -> Result<u64, DbErr> {
        RefreshTokenDao::delete_by_hash(db, token_hash).await
    }

    pub async fn delete_by_user(db: &DatabaseConnection, user_id: Uuid) -> Result<u64, DbErr> {
        RefreshTokenDao::delete_by_user(db, user_id).await
    }

    pub async fn delete_expired(db: &DatabaseConnection) -> Result<u64, DbErr> {
        RefreshTokenDao::delete_expired(db, Utc::now().naive_utc()).await
    }
}
