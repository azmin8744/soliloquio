use repositories::{ApiKeyRepository, NewSite, PostRepository, SiteModel, SiteRepository, UserModel};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};

pub const DEFAULT_SITE_SLUG: &str = "default";
pub const DEFAULT_SITE_NAME: &str = "Default Site";

/// Returns user's default site, creating it (profile copied from user) if missing.
pub async fn ensure_default<C: ConnectionTrait>(conn: &C, user: &UserModel) -> Result<SiteModel, DbErr> {
    if let Some(site) = SiteRepository::find_by_slug(conn, user.id, DEFAULT_SITE_SLUG).await? {
        return Ok(site);
    }
    SiteRepository::create(
        conn,
        NewSite {
            user_id: user.id,
            name: DEFAULT_SITE_NAME.to_string(),
            slug: DEFAULT_SITE_SLUG.to_string(),
            display_name: user.display_name.clone(),
            bio: user.bio.clone(),
        },
    )
    .await
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BackfillResult {
    pub posts: u64,
    pub api_keys: u64,
}

/// Ensures default site, assigns it to user's posts/api_keys lacking `site_id`. Idempotent, one txn.
pub async fn backfill_user(db: &DatabaseConnection, user: &UserModel) -> Result<BackfillResult, DbErr> {
    let txn = db.begin().await?;
    let site = ensure_default(&txn, user).await?;
    let posts = PostRepository::assign_site_where_null(&txn, user.id, site.id).await?;
    let api_keys = ApiKeyRepository::assign_site_where_null(&txn, user.id, site.id).await?;
    txn.commit().await?;
    Ok(BackfillResult { posts, api_keys })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{cleanup_test_user, create_test_user, setup_test_db};
    use models::{api_keys, posts, sites};
    use sea_orm::*;
    use uuid::Uuid;

    async fn insert_post(db: &DatabaseConnection, user_id: Uuid) {
        posts::ActiveModel {
            id: Set(Uuid::new_v4()),
            title: Set("t".into()),
            user_id: Set(user_id),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    async fn insert_key(db: &DatabaseConnection, user_id: Uuid) {
        api_keys::ActiveModel {
            user_id: Set(user_id),
            key_hash: Set(format!("h_{}", Uuid::new_v4())),
            label: Set("l".into()),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
    }

    async fn user_sites(db: &DatabaseConnection, user_id: Uuid) -> Vec<sites::Model> {
        sites::Entity::find()
            .filter(sites::Column::UserId.eq(user_id))
            .all(db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn test_ensure_default_copies_profile_once() {
        let db = setup_test_db().await;
        let user = create_test_user(&db, &format!("site_def_{}@x.com", Uuid::new_v4()), "p").await;
        let mut am = user.clone().into_active_model();
        am.display_name = Set(Some("Alice".into()));
        am.bio = Set(Some("hi".into()));
        let user = am.update(&db).await.unwrap();

        let a = ensure_default(&db, &user).await.unwrap();
        let b = ensure_default(&db, &user).await.unwrap();

        assert_eq!(a.id, b.id);
        assert_eq!(a.slug, DEFAULT_SITE_SLUG);
        assert_eq!(a.display_name.as_deref(), Some("Alice"));
        assert_eq!(a.bio.as_deref(), Some("hi"));
        assert_eq!(user_sites(&db, user.id).await.len(), 1);

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_backfill_user_assigns_and_is_idempotent() {
        let db = setup_test_db().await;
        let user = create_test_user(&db, &format!("site_bf_{}@x.com", Uuid::new_v4()), "p").await;
        let other = create_test_user(&db, &format!("site_bf_o_{}@x.com", Uuid::new_v4()), "p").await;
        insert_post(&db, user.id).await;
        insert_post(&db, user.id).await;
        insert_key(&db, user.id).await;
        insert_post(&db, other.id).await;

        let first = backfill_user(&db, &user).await.unwrap();
        assert_eq!(first, BackfillResult { posts: 2, api_keys: 1 });
        let second = backfill_user(&db, &user).await.unwrap();
        assert_eq!(second, BackfillResult::default());

        let site = user_sites(&db, user.id).await.pop().unwrap();
        let user_posts = posts::Entity::find()
            .filter(posts::Column::UserId.eq(user.id))
            .all(&db)
            .await
            .unwrap();
        assert!(user_posts.iter().all(|p| p.site_id == Some(site.id)));
        let other_posts = posts::Entity::find()
            .filter(posts::Column::UserId.eq(other.id))
            .all(&db)
            .await
            .unwrap();
        assert!(other_posts.iter().all(|p| p.site_id.is_none()));
        assert!(user_sites(&db, other.id).await.is_empty());

        posts::Entity::delete_many()
            .filter(posts::Column::UserId.is_in([user.id, other.id]))
            .exec(&db)
            .await
            .unwrap();
        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }
}
