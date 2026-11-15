mod local;
pub use local::LocalStorageDriver;

use image::imageops::FilterType;
use image::ImageFormat;
use repositories::AssetModel as Model;
use repositories::AssetRepository;
use sea_orm::DatabaseConnection;
use uuid::Uuid;

pub use repositories::{ASSET_DEFAULT_PAGE_SIZE as DEFAULT_PAGE_SIZE, ASSET_MAX_PAGE_SIZE as MAX_PAGE_SIZE};

#[derive(Debug)]
pub struct StorageError(pub String);

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub enum StorageDriver {
    Local(LocalStorageDriver),
}

impl StorageDriver {
    pub async fn put(&self, key: &str, data: Vec<u8>) -> Result<(), StorageError> {
        match self {
            StorageDriver::Local(d) => d.put(key, data),
        }
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        match self {
            StorageDriver::Local(d) => d.get(key),
        }
    }

    pub async fn delete_dir(&self, prefix: &str) -> Result<(), StorageError> {
        match self {
            StorageDriver::Local(d) => d.delete_dir(prefix),
        }
    }

    pub fn url(&self, key: &str) -> String {
        match self {
            StorageDriver::Local(d) => d.url(key),
        }
    }
}

/// Variants: (name, max_longest_edge; None = original size)
const VARIANTS: &[(&str, Option<u32>)] = &[
    ("thumbnail", Some(200)),
    ("small", Some(640)),
    ("medium", Some(1280)),
    ("large", Some(1920)),
    ("original", None),
];

/// WebP encoder (image-webp) rejects larger sides; "original" keeps full size.
const MAX_WEBP_DIMENSION: u32 = 16384;

/// Decode image, produce 5 WebP variants, store via driver. Returns original byte count.
pub async fn process_and_store(
    data: &[u8],
    asset_id: Uuid,
    driver: &StorageDriver,
) -> Result<u64, AssetError> {
    let original_size = data.len() as u64;
    let img = image::load_from_memory(data)
        .map_err(|e| AssetError::Invalid(format!("decode image: {e}")))?;
    // before loop: client error (422), and no partial variants written
    if img.width() > MAX_WEBP_DIMENSION || img.height() > MAX_WEBP_DIMENSION {
        return Err(AssetError::Invalid(format!(
            "image too large: {}x{} (max {MAX_WEBP_DIMENSION}px per side)",
            img.width(),
            img.height()
        )));
    }

    for (variant_name, max_edge) in VARIANTS {
        let resized = if let Some(max) = max_edge {
            let (w, h) = (img.width(), img.height());
            if w > *max || h > *max {
                img.resize(*max, *max, FilterType::Lanczos3)
            } else {
                img.clone()
            }
        } else {
            img.clone()
        };

        let mut buf = Vec::new();
        resized
            .write_to(&mut std::io::Cursor::new(&mut buf), ImageFormat::WebP)
            .map_err(|e| AssetError::Storage(format!("encode webp {variant_name}: {e}")))?;

        let key = format!("{asset_id}/{variant_name}.webp");
        driver
            .put(&key, buf)
            .await
            .map_err(|e| AssetError::Storage(format!("store {variant_name}: {e}")))?;
    }

    Ok(original_size)
}


#[derive(Debug, PartialEq)]
pub enum AssetError {
    NotFound,
    /// Bad input: undecodable upload, negative page size
    Invalid(String),
    /// Server-side: webp encode or storage write failed
    Storage(String),
    Db(String),
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetError::NotFound => f.write_str("Asset not found"),
            AssetError::Invalid(m) | AssetError::Storage(m) | AssetError::Db(m) => f.write_str(m),
        }
    }
}

/// Process image, store variants, insert row.
pub async fn create(
    db: &DatabaseConnection,
    driver: &StorageDriver,
    user_id: Uuid,
    data: &[u8],
    original_filename: String,
    mime_type: String,
) -> Result<Model, AssetError> {
    let id = Uuid::new_v4();
    let res = async {
        let size = process_and_store(data, id, driver).await?;
        AssetRepository::create(db, id, user_id, original_filename, mime_type, size as i64)
            .await
            .map_err(|e| AssetError::Db(e.to_string()))
    }
    .await;
    // partial put or failed insert: drop files no row points at (no-op if none)
    // Trade-off: insert committed but reported as error (conn drop after commit)
    // -> row without files. Accepted: rare; skipping cleanup on Db errors
    // would bring back orphan files on the common failure.
    if res.is_err() {
        if let Err(e) = driver.delete_dir(&id.to_string()).await {
            tracing::warn!("storage cleanup after failed create: {e}");
        }
    }
    res
}

/// Newest first, keyset after (created_at, id). Returns (rows, has_next_page).
pub async fn list(
    db: &DatabaseConnection,
    user_id: Uuid,
    after: Option<(chrono::NaiveDateTime, Uuid)>,
    first: Option<i32>,
) -> Result<(Vec<Model>, bool), AssetError> {
    // Relay: negative `first` is an error (was `as u64` wrap -> full page)
    if first.is_some_and(|n| n < 0) {
        return Err(AssetError::Invalid("first must be non-negative".into()));
    }
    let limit = first
        .map(|n| n as u64)
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .min(MAX_PAGE_SIZE);
    let (after_created_at, after_id) = after.unzip();
    // repo fetches limit + 1
    let mut rows = AssetRepository::list(db, user_id, after_id, after_created_at, Some(limit))
        .await
        .map_err(AssetError::Db)?;
    let has_next = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    Ok((rows, has_next))
}

/// Row first (user-scoped = ownership check), then best-effort storage
/// cleanup: a failure leaves orphan files, never a row without files.
pub async fn delete(
    db: &DatabaseConnection,
    driver: &StorageDriver,
    user_id: Uuid,
    id: Uuid,
) -> Result<Uuid, AssetError> {
    let deleted = AssetRepository::delete(db, user_id, id)
        .await
        .map_err(AssetError::Db)?;
    if !deleted {
        return Err(AssetError::NotFound);
    }
    if let Err(e) = driver.delete_dir(&id.to_string()).await {
        tracing::warn!("storage delete_dir failed: {e}");
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    fn driver() -> StorageDriver {
        StorageDriver::Local(LocalStorageDriver::new(std::env::temp_dir().join(format!(
            "slq_assets_test_{}",
            Uuid::new_v4()
        ))))
    }

    async fn insert(db: &DatabaseConnection, user_id: Uuid) -> Model {
        AssetRepository::create(db, Uuid::new_v4(), user_id, "a.png".into(), "image/png".into(), 1)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn test_delete_other_users_asset_is_not_found() {
        let db = setup_test_db().await;
        let owner = create_test_user(&db, &format!("asset_own_{}@example.com", Uuid::new_v4()), "x").await;
        let other = create_test_user(&db, &format!("asset_oth_{}@example.com", Uuid::new_v4()), "x").await;
        let a = insert(&db, owner.id).await;

        assert_eq!(delete(&db, &driver(), other.id, a.id).await, Err(AssetError::NotFound));
        assert_eq!(delete(&db, &driver(), owner.id, a.id).await, Ok(a.id));
        assert_eq!(delete(&db, &driver(), owner.id, a.id).await, Err(AssetError::NotFound));

        cleanup_test_user(&db, owner.id).await;
        cleanup_test_user(&db, other.id).await;
    }

    #[tokio::test]
    async fn test_delete_removes_row_and_files_only_for_owner() {
        let db = setup_test_db().await;
        let owner = create_test_user(&db, &format!("asset_files_o_{}@example.com", Uuid::new_v4()), "x").await;
        let other = create_test_user(&db, &format!("asset_files_x_{}@example.com", Uuid::new_v4()), "x").await;
        let d = driver();
        let a = insert(&db, owner.id).await;
        let key = format!("{}/thumbnail.webp", a.id);
        d.put(&key, vec![1]).await.unwrap();

        // non-owner: nothing touched
        assert_eq!(delete(&db, &d, other.id, a.id).await, Err(AssetError::NotFound));
        assert!(d.get(&key).await.is_ok());

        assert_eq!(delete(&db, &d, owner.id, a.id).await, Ok(a.id));
        assert!(d.get(&key).await.is_err());
        assert_eq!(AssetRepository::get(&db, owner.id, a.id).await, Ok(None));

        cleanup_test_user(&db, owner.id).await;
        cleanup_test_user(&db, other.id).await;
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut buf = Vec::new();
        image::DynamicImage::new_rgb8(w, h)
            .write_to(&mut std::io::Cursor::new(&mut buf), ImageFormat::Png)
            .unwrap();
        buf
    }

    #[tokio::test]
    async fn test_process_and_store_undecodable_is_invalid() {
        let res = process_and_store(b"not an image", Uuid::new_v4(), &driver()).await;
        assert!(matches!(res, Err(AssetError::Invalid(_))), "{res:?}");
    }

    #[tokio::test]
    async fn test_process_and_store_oversized_is_invalid_and_writes_nothing() {
        let d = driver();
        let id = Uuid::new_v4();

        let res = process_and_store(&png(MAX_WEBP_DIMENSION + 1, 1), id, &d).await;

        assert!(matches!(res, Err(AssetError::Invalid(_))), "{res:?}");
        assert!(d.get(&format!("{id}/thumbnail.webp")).await.is_err());
    }

    #[tokio::test]
    async fn test_create_db_failure_removes_stored_files() {
        let db = setup_test_db().await;
        let base = std::env::temp_dir().join(format!("slq_assets_cleanup_{}", Uuid::new_v4()));
        let d = StorageDriver::Local(LocalStorageDriver::new(&base));

        // unknown user_id -> FK violation after all variants stored
        let res = create(&db, &d, Uuid::new_v4(), &png(2, 2), "a.png".into(), "image/png".into()).await;

        assert!(matches!(res, Err(AssetError::Db(_))), "{res:?}");
        let leftover = std::fs::read_dir(&base).map(|r| r.count()).unwrap_or(0);
        assert_eq!(leftover, 0);
        std::fs::remove_dir_all(&base).ok();
    }

    #[tokio::test]
    async fn test_process_and_store_write_failure_is_storage() {
        // base dir is a regular file -> every put fails
        let file = std::env::temp_dir().join(format!("slq_assets_notadir_{}", Uuid::new_v4()));
        std::fs::write(&file, b"x").unwrap();
        let d = StorageDriver::Local(LocalStorageDriver::new(&file));

        let res = process_and_store(&png(2, 2), Uuid::new_v4(), &d).await;

        assert!(matches!(res, Err(AssetError::Storage(_))), "{res:?}");
        std::fs::remove_file(&file).ok();
    }

    #[tokio::test]
    async fn test_list_pages_with_has_next() {
        let db = setup_test_db().await;
        let u = create_test_user(&db, &format!("asset_list_{}@example.com", Uuid::new_v4()), "x").await;
        for _ in 0..3 {
            insert(&db, u.id).await;
        }

        let (page1, next) = list(&db, u.id, None, Some(2)).await.unwrap();
        assert_eq!(page1.len(), 2);
        assert!(next);
        let last = page1.last().unwrap();
        let (page2, next) = list(&db, u.id, Some((last.created_at, last.id)), Some(2)).await.unwrap();
        assert_eq!(page2.len(), 1);
        assert!(!next);

        assert_eq!(
            list(&db, u.id, None, Some(-1)).await,
            Err(AssetError::Invalid("first must be non-negative".into()))
        );
        let (zero, next) = list(&db, u.id, None, Some(0)).await.unwrap();
        assert!(zero.is_empty());
        assert!(next);

        cleanup_test_user(&db, u.id).await;
    }
}
