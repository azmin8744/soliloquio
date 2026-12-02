use data_access_objects::AssetDao;
use models::assets::{self, ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

const DEFAULT_PAGE_SIZE: u64 = 20;
const MAX_PAGE_SIZE: u64 = 100;

pub struct AssetRepository;

impl AssetRepository {
    pub async fn create(
        db: &DatabaseConnection,
        id: Uuid,
        user_id: Uuid,
        original_filename: String,
        mime_type: String,
        size_bytes: i64,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::Set(id),
            user_id: ActiveValue::Set(user_id),
            original_filename: ActiveValue::Set(original_filename),
            mime_type: ActiveValue::Set(mime_type),
            size_bytes: ActiveValue::Set(size_bytes),
            created_at: ActiveValue::Set(chrono::Utc::now().naive_utc()),
        };
        AssetDao::insert(db, am).await
    }

    pub async fn list(
        db: &DatabaseConnection,
        user_id: Uuid,
        after_id: Option<Uuid>,
        after_created_at: Option<chrono::NaiveDateTime>,
        limit: Option<u64>,
    ) -> Result<Vec<Model>, String> {
        let limit = Ord::min(limit.unwrap_or(DEFAULT_PAGE_SIZE), MAX_PAGE_SIZE);
        let after = after_created_at.zip(after_id);
        AssetDao::list_page(db, user_id, after, limit + 1)
            .await
            .map_err(|e| format!("Database error: {e}"))
    }

    pub async fn get(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, String> {
        AssetDao::find_by_id_for_user(db, id, user_id)
            .await
            .map_err(|e| format!("Database error: {e}"))
    }

    pub async fn delete(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<bool, String> {
        let n = AssetDao::delete_owned(db, id, user_id)
            .await
            .map_err(|e| format!("Database error: {e}"))?;
        Ok(n > 0)
    }
}

// Re-export for cursor encoding
pub use assets::Model as AssetModel;
pub const ASSET_DEFAULT_PAGE_SIZE: u64 = DEFAULT_PAGE_SIZE;
pub const ASSET_MAX_PAGE_SIZE: u64 = MAX_PAGE_SIZE;
