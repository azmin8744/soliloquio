use data_access_objects::SiteDao;
use models::sites::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::sites::Model as SiteModel;

pub struct SiteRepository;

/// Create / full-replace update payload.
#[derive(Debug)]
pub struct SiteFields {
    pub name: String,
    pub slug: String,
    pub site_title: Option<String>,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

impl SiteRepository {
    pub async fn create<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        f: SiteFields,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            user_id: ActiveValue::set(user_id),
            name: ActiveValue::set(f.name),
            slug: ActiveValue::set(f.slug),
            site_title: ActiveValue::set(f.site_title),
            display_name: ActiveValue::set(f.display_name),
            bio: ActiveValue::set(f.bio),
            ..Default::default()
        };
        SiteDao::insert(conn, am).await
    }

    /// `None` if missing or not owned by `user_id`.
    pub async fn update<C: ConnectionTrait>(
        db: &C,
        user_id: Uuid,
        id: Uuid,
        f: SiteFields,
    ) -> Result<Option<Model>, DbErr> {
        let Some(existing) = SiteDao::find_by_id_for_user(db, id, user_id).await? else {
            return Ok(None);
        };
        let mut am = existing.into_active_model();
        am.name = ActiveValue::set(f.name);
        am.slug = ActiveValue::set(f.slug);
        am.site_title = ActiveValue::set(f.site_title);
        am.display_name = ActiveValue::set(f.display_name);
        am.bio = ActiveValue::set(f.bio);
        am.updated_at = ActiveValue::set(chrono::Utc::now().naive_utc());
        SiteDao::update(db, am).await.map(Some)
    }

    pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, DbErr> {
        SiteDao::find_by_id(db, id).await
    }

    pub async fn find_by_ids(db: &DatabaseConnection, ids: Vec<Uuid>) -> Result<Vec<Model>, DbErr> {
        SiteDao::find_by_ids(db, ids).await
    }

    pub async fn get_owned(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        SiteDao::find_by_id_for_user(db, id, user_id).await
    }

    pub async fn find_by_slug<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        SiteDao::find_by_user_slug(conn, user_id, slug).await
    }

    /// Oldest first.
    pub async fn list_by_user(db: &DatabaseConnection, user_id: Uuid) -> Result<Vec<Model>, DbErr> {
        SiteDao::list_by_user(db, user_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    fn fields(slug: &str) -> SiteFields {
        SiteFields {
            name: "n".into(),
            slug: slug.into(),
            site_title: None,
            display_name: Some("d".into()),
            bio: None,
        }
    }

    #[tokio::test]
    async fn test_create_and_find_by_slug() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "site_find").await;
        let (other, e2) = create_test_user(&db, "site_find_other").await;

        let s = SiteRepository::create(&db, user.id, fields("main")).await.unwrap();
        let found = SiteRepository::find_by_slug(&db, user.id, "main").await.unwrap().unwrap();
        assert_eq!(found.id, s.id);
        assert_eq!(found.display_name.as_deref(), Some("d"));
        assert!(SiteRepository::find_by_slug(&db, other.id, "main").await.unwrap().is_none());

        cleanup_user_by_email(&db, &email).await;
        cleanup_user_by_email(&db, &e2).await;
    }

    #[tokio::test]
    async fn test_slug_unique_per_user() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "site_uniq").await;
        let (other, e2) = create_test_user(&db, "site_uniq_other").await;

        SiteRepository::create(&db, user.id, fields("x")).await.unwrap();
        assert!(SiteRepository::create(&db, user.id, fields("x")).await.is_err());
        SiteRepository::create(&db, other.id, fields("x")).await.unwrap();

        cleanup_user_by_email(&db, &email).await;
        cleanup_user_by_email(&db, &e2).await;
    }

    #[tokio::test]
    async fn test_update_and_get_owned_only_owner() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "site_upd").await;
        let (other, e2) = create_test_user(&db, "site_upd_other").await;
        let s = SiteRepository::create(&db, user.id, fields("a")).await.unwrap();

        let mut f = fields("b");
        f.bio = Some("bio".into());
        assert!(SiteRepository::update(&db, other.id, s.id, fields("z")).await.unwrap().is_none());
        let u = SiteRepository::update(&db, user.id, s.id, f).await.unwrap().unwrap();
        assert_eq!(u.slug, "b");
        assert_eq!(u.bio.as_deref(), Some("bio"));
        assert!(SiteRepository::get_owned(&db, other.id, s.id).await.unwrap().is_none());
        assert!(SiteRepository::get_owned(&db, user.id, s.id).await.unwrap().is_some());

        cleanup_user_by_email(&db, &email).await;
        cleanup_user_by_email(&db, &e2).await;
    }

    #[tokio::test]
    async fn test_list_by_user_oldest_first() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "site_list").await;
        let a = SiteRepository::create(&db, user.id, fields("a")).await.unwrap();
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let b = SiteRepository::create(&db, user.id, fields("b")).await.unwrap();

        let ids: Vec<_> = SiteRepository::list_by_user(&db, user.id)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, vec![a.id, b.id]);

        cleanup_user_by_email(&db, &email).await;
    }
}
