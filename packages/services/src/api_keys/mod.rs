use repositories::{ApiKeyModel, ApiKeyRepository};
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

pub async fn create(
    db: &DatabaseConnection,
    user_id: Uuid,
    label: String,
    key_hash: String,
) -> Result<ApiKeyModel, DbErr> {
    ApiKeyRepository::create(db, user_id, label, key_hash).await
}

/// Returns `Some(user_id)` if key is valid, updates last_used_at fire-and-forget.
pub async fn validate(db: &DatabaseConnection, raw_key: &str) -> Option<Uuid> {
    let record = ApiKeyRepository::find_by_hash(db, &hash_key(raw_key))
        .await
        .ok()??;
    let _ = ApiKeyRepository::touch_last_used(db, record.id).await;
    Some(record.user_id)
}

pub async fn revoke(db: &DatabaseConnection, key_id: Uuid, user_id: Uuid) -> Result<(), DbErr> {
    if !ApiKeyRepository::delete(db, key_id, user_id).await? {
        return Err(DbErr::RecordNotFound("API key not found".to_string()));
    }
    Ok(())
}

pub async fn list(db: &DatabaseConnection, user_id: Uuid) -> Result<Vec<ApiKeyModel>, DbErr> {
    ApiKeyRepository::list_by_user(db, user_id).await
}
