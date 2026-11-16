use crate::sites::{self, SiteError};
use repositories::{ApiKeyModel, ApiKeyRepository, SiteModel};
use sea_orm::{DatabaseConnection, DbErr};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn hash_key(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hasher.finalize().iter().fold(String::new(), |mut s, b| { use std::fmt::Write; write!(s, "{:02x}", b).unwrap(); s })
}

/// Returns `(raw_key, key_hash)`. Raw key shown once to user.
pub fn generate() -> (String, String) {
    let raw = format!("slq_{}", Uuid::new_v4().simple());
    let hash = hash_key(&raw);
    (raw, hash)
}

/// `RecordNotFound` if site missing or not owned by `user_id`.
async fn require_site(db: &DatabaseConnection, user_id: Uuid, site_id: Uuid) -> Result<(), DbErr> {
    match sites::get_owned(db, user_id, site_id).await {
        Ok(_) => Ok(()),
        Err(SiteError::NotFound) => Err(DbErr::RecordNotFound("Site not found".to_string())),
        Err(e) => Err(DbErr::Custom(e.to_string())),
    }
}

pub async fn create(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
    label: String,
    key_hash: String,
) -> Result<ApiKeyModel, DbErr> {
    require_site(db, user_id, site_id).await?;
    ApiKeyRepository::create(db, user_id, site_id, label, key_hash).await
}

/// Returns key's site if valid, updates last_used_at fire-and-forget.
pub async fn validate(db: &DatabaseConnection, raw_key: &str) -> Option<SiteModel> {
    let record = ApiKeyRepository::find_by_hash(db, &hash_key(raw_key))
        .await
        .ok()??;
    let _ = ApiKeyRepository::touch_last_used(db, record.id).await;
    sites::get(db, record.site_id).await.ok()?
}

pub async fn revoke(db: &DatabaseConnection, key_id: Uuid, user_id: Uuid) -> Result<(), DbErr> {
    if !ApiKeyRepository::delete(db, key_id, user_id).await? {
        return Err(DbErr::RecordNotFound("API key not found".to_string()));
    }
    Ok(())
}

pub async fn list(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
) -> Result<Vec<ApiKeyModel>, DbErr> {
    require_site(db, user_id, site_id).await?;
    ApiKeyRepository::list_by_site(db, site_id).await
}
