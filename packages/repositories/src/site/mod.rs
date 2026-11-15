use data_access_objects::SiteDao;
use models::sites::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::sites::Model as SiteModel;

pub struct SiteRepository;

pub struct NewSite {
    pub user_id: Uuid,
    pub name: String,
    pub slug: String,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

impl SiteRepository {
    pub async fn create<C: ConnectionTrait>(conn: &C, site: NewSite) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            user_id: ActiveValue::set(site.user_id),
            name: ActiveValue::set(site.name),
            slug: ActiveValue::set(site.slug),
            display_name: ActiveValue::set(site.display_name),
            bio: ActiveValue::set(site.bio),
            ..Default::default()
        };
        SiteDao::insert(conn, am).await
    }

    pub async fn find_by_slug<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        SiteDao::find_by_user_slug(conn, user_id, slug).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    fn new_site(user_id: Uuid, slug: &str) -> NewSite {
        NewSite {
            user_id,
            name: "n".into(),
            slug: slug.into(),
            display_name: Some("d".into()),
            bio: None,
        }
    }

    #[tokio::test]
    async fn test_create_and_find_by_slug() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "site_find").await;
        let (other, e2) = create_test_user(&db, "site_find_other").await;

        let s = SiteRepository::create(&db, new_site(user.id, "main")).await.unwrap();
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

        SiteRepository::create(&db, new_site(user.id, "x")).await.unwrap();
        assert!(SiteRepository::create(&db, new_site(user.id, "x")).await.is_err());
        SiteRepository::create(&db, new_site(other.id, "x")).await.unwrap();

        cleanup_user_by_email(&db, &email).await;
        cleanup_user_by_email(&db, &e2).await;
    }
}
