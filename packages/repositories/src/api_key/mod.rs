use data_access_objects::ApiKeyDao;
use models::api_keys::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::api_keys::Model as ApiKeyModel;

pub struct ApiKeyRepository;

impl ApiKeyRepository {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        site_id: Uuid,
        label: String,
        key_hash: String,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            user_id: ActiveValue::set(user_id),
            site_id: ActiveValue::set(site_id),
            key_hash: ActiveValue::set(key_hash),
            label: ActiveValue::set(label),
            ..Default::default()
        };
        ApiKeyDao::insert(db, am).await
    }

    pub async fn find_by_hash(
        db: &DatabaseConnection,
        key_hash: &str,
    ) -> Result<Option<Model>, DbErr> {
        ApiKeyDao::find_by_hash(db, key_hash).await
    }

    pub async fn touch_last_used(db: &DatabaseConnection, id: Uuid) -> Result<(), DbErr> {
        ApiKeyDao::set_last_used(db, id, chrono::Utc::now().naive_utc()).await?;
        Ok(())
    }

    /// `false` if no key with `id` owned by `user_id`.
    pub async fn delete(db: &DatabaseConnection, id: Uuid, user_id: Uuid) -> Result<bool, DbErr> {
        Ok(ApiKeyDao::delete_owned(db, id, user_id).await? > 0)
    }

    /// Newest first.
    pub async fn list_by_site(
        db: &DatabaseConnection,
        site_id: Uuid,
    ) -> Result<Vec<Model>, DbErr> {
        ApiKeyDao::list_by_site(db, site_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::ApiKeyRepository;
    use crate::test_helpers::*;
    use uuid::Uuid;

    fn hash() -> String {
        format!("hash_{}", Uuid::new_v4())
    }

    #[tokio::test]
    async fn test_create_and_find_by_hash() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "apikey_find").await;
        let h = hash();

        let created = ApiKeyRepository::create(&db, user.id, default_site_id(&db, user.id).await, "l".into(), h.clone())
            .await
            .unwrap();
        let found = ApiKeyRepository::find_by_hash(&db, &h).await.unwrap().unwrap();

        assert_eq!(found.id, created.id);
        assert_eq!(found.user_id, user.id);
        assert!(found.last_used_at.is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_find_by_hash_returns_none() {
        let db = setup_test_db().await;
        assert!(ApiKeyRepository::find_by_hash(&db, &hash()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_touch_last_used_sets_timestamp() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "apikey_touch").await;
        let h = hash();
        let k = ApiKeyRepository::create(&db, user.id, default_site_id(&db, user.id).await, "l".into(), h.clone())
            .await
            .unwrap();

        ApiKeyRepository::touch_last_used(&db, k.id).await.unwrap();

        let found = ApiKeyRepository::find_by_hash(&db, &h).await.unwrap().unwrap();
        assert!(found.last_used_at.is_some());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_delete_only_owner() {
        let db = setup_test_db().await;
        let (owner, e1) = create_test_user(&db, "apikey_del_owner").await;
        let (other, e2) = create_test_user(&db, "apikey_del_other").await;
        let k = ApiKeyRepository::create(&db, owner.id, default_site_id(&db, owner.id).await, "l".into(), hash())
            .await
            .unwrap();

        assert!(!ApiKeyRepository::delete(&db, k.id, other.id).await.unwrap());
        assert!(ApiKeyRepository::delete(&db, k.id, owner.id).await.unwrap());
        assert!(!ApiKeyRepository::delete(&db, k.id, owner.id).await.unwrap());

        cleanup_user_by_email(&db, &e1).await;
        cleanup_user_by_email(&db, &e2).await;
    }

    #[tokio::test]
    async fn test_list_by_site_scoped_newest_first() {
        let db = setup_test_db().await;
        let (user, e1) = create_test_user(&db, "apikey_list").await;
        let (other, e2) = create_test_user(&db, "apikey_list_other").await;
        let k1 = ApiKeyRepository::create(&db, user.id, default_site_id(&db, user.id).await, "one".into(), hash())
            .await
            .unwrap();
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let k2 = ApiKeyRepository::create(&db, user.id, default_site_id(&db, user.id).await, "two".into(), hash())
            .await
            .unwrap();
        ApiKeyRepository::create(&db, other.id, default_site_id(&db, other.id).await, "x".into(), hash())
            .await
            .unwrap();

        let ids: Vec<_> = ApiKeyRepository::list_by_site(&db, default_site_id(&db, user.id).await)
            .await
            .unwrap()
            .into_iter()
            .map(|k| k.id)
            .collect();

        assert_eq!(ids, vec![k2.id, k1.id]);

        cleanup_user_by_email(&db, &e1).await;
        cleanup_user_by_email(&db, &e2).await;
    }
}
