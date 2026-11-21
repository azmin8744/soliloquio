use data_access_objects::PostDao;
use models::posts;
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

use super::PostRepository;

impl PostRepository {
    /// Slug taken -> retries `slug-2`.. without raising, so usable inside a txn.
    pub async fn create_post<C: ConnectionTrait>(
        db: &C,
        user_id: Uuid,
        site_id: Uuid,
        title: String,
        content: String,
        is_published: bool,
        description: Option<String>,
        slug: Option<String>,
        cover_image: Option<String>,
    ) -> Result<posts::Model, String> {
        let first_published_at = if is_published {
            Some(chrono::Utc::now().naive_utc())
        } else {
            None
        };

        match slug.filter(|s| !s.is_empty()) {
            None => {
                let model = posts::ActiveModel {
                    id: ActiveValue::set(Uuid::new_v4()),
                    title: ActiveValue::set(title),
                    markdown_content: ActiveValue::set(Some(content)),
                    user_id: ActiveValue::set(user_id),
                    site_id: ActiveValue::set(site_id),
                    is_published: ActiveValue::set(is_published),
                    first_published_at: ActiveValue::set(first_published_at),
                    description: ActiveValue::set(description),
                    slug: ActiveValue::set(None),
                    cover_image: ActiveValue::set(cover_image),
                    ..Default::default()
                };
                PostDao::insert(db, model)
                    .await
                    .map_err(|e| format!("Database error: {}", e))
            }
            Some(base_slug) => {
                for attempt in 0u32..10 {
                    let candidate = if attempt == 0 {
                        base_slug.clone()
                    } else {
                        format!("{}-{}", base_slug, attempt + 1)
                    };

                    let model = posts::ActiveModel {
                        id: ActiveValue::set(Uuid::new_v4()),
                        title: ActiveValue::set(title.clone()),
                        markdown_content: ActiveValue::set(Some(content.clone())),
                        user_id: ActiveValue::set(user_id),
                        site_id: ActiveValue::set(site_id),
                        is_published: ActiveValue::set(is_published),
                        first_published_at: ActiveValue::set(first_published_at),
                        description: ActiveValue::set(description.clone()),
                        slug: ActiveValue::set(Some(candidate)),
                        cover_image: ActiveValue::set(cover_image.clone()),
                        ..Default::default()
                    };

                    if let Some(post) = PostDao::insert_unless_slug_taken(db, model)
                        .await
                        .map_err(|e| format!("Database error: {}", e))?
                    {
                        return Ok(post);
                    }
                }
                Err("Could not generate unique slug after 10 attempts".to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::PostRepository;
    use crate::test_helpers::*;

    #[tokio::test]
    async fn test_create_post_stores_content() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_create").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "MD Post".into(), "# Heading".into(), false, None, None, None,
        ).await.unwrap();

        assert_eq!(post.title, "MD Post");
        assert_eq!(post.markdown_content.as_deref(), Some("# Heading"));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_default_unpublished() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_unpub").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "Unpub".into(), "c".into(), false, None, None, None,
        ).await.unwrap();

        assert!(!post.is_published);
        assert!(post.first_published_at.is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_published_sets_first_published_at() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_pub").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "Pub".into(), "c".into(), true, None, None, None,
        ).await.unwrap();

        assert!(post.is_published);
        assert!(post.first_published_at.is_some());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_returns_all_fields() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_fields").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "Return Test".into(), "body".into(), false, None, None, None,
        ).await.unwrap();

        assert!(!post.id.is_nil());
        assert_eq!(post.title, "Return Test");
        assert_eq!(post.markdown_content.as_deref(), Some("body"));
        assert!(!post.is_published);

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_null_slug_when_not_provided() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_slug_null").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "Hello World".into(), "".into(), false, None, None, None,
        ).await.unwrap();

        assert!(post.slug.is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_uses_provided_slug() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_slug_custom").await;

        let post = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "Title".into(), "".into(), false, None, Some("my-custom-slug".into()), None,
        ).await.unwrap();

        assert_eq!(post.slug.as_deref(), Some("my-custom-slug"));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_deduplicates_slug() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_slug_dedup").await;

        let p1 = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "P1".into(), "".into(), false, None, Some("my-slug".into()), None,
        ).await.unwrap();
        let p2 = PostRepository::create_post(
            &db, user.id, default_site_id(&db, user.id).await, "P2".into(), "".into(), false, None, Some("my-slug".into()), None,
        ).await.unwrap();

        assert_ne!(p1.slug, p2.slug);
        assert_eq!(p1.slug.as_deref(), Some("my-slug"));
        assert_eq!(p2.slug.as_deref(), Some("my-slug-2"));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_create_post_same_slug_in_other_site() {
        use crate::{SiteFields, SiteRepository};
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_slug_sites").await;
        let a = default_site_id(&db, user.id).await;
        let b = SiteRepository::create(&db, user.id, SiteFields {
            name: "B".into(), slug: "b".into(), site_title: None, display_name: None, bio: None,
        }).await.unwrap().id;

        let p1 = PostRepository::create_post(
            &db, user.id, a, "P1".into(), "".into(), false, None, Some("about".into()), None,
        ).await.unwrap();
        let p2 = PostRepository::create_post(
            &db, user.id, b, "P2".into(), "".into(), false, None, Some("about".into()), None,
        ).await.unwrap();

        assert_eq!(p1.slug.as_deref(), Some("about"));
        assert_eq!(p2.slug.as_deref(), Some("about"));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_duplicate_slug_retry_inside_txn() {
        use sea_orm::TransactionTrait;
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_slug_txn").await;
        let site = default_site_id(&db, user.id).await;

        let txn = db.begin().await.unwrap();
        let p1 = PostRepository::create_post(
            &txn, user.id, site, "P1".into(), "".into(), false, None, Some("dup".into()), None,
        ).await.unwrap();
        let p2 = PostRepository::create_post(
            &txn, user.id, site, "P2".into(), "".into(), false, None, Some("dup".into()), None,
        ).await.unwrap();
        txn.commit().await.unwrap(); // txn not aborted by the conflict

        assert_eq!(p1.slug.as_deref(), Some("dup"));
        assert_eq!(p2.slug.as_deref(), Some("dup-2"));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_tag_failure_rolls_back_post() {
        use crate::TagRepository;
        use sea_orm::TransactionTrait;
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_txn_rb").await;
        let site = default_site_id(&db, user.id).await;

        let txn = db.begin().await.unwrap();
        let post = PostRepository::create_post(
            &txn, user.id, site, "P".into(), "".into(), false, None, None, None,
        ).await.unwrap();
        // unknown site -> FK violation on tags.site_id
        let res = TagRepository::set_post_tags(&txn, uuid::Uuid::new_v4(), post.id, vec![("x".into(), "x".into())]).await;
        assert!(res.is_err());
        drop(txn); // rollback

        assert!(PostRepository::get_post(&db, user.id, post.id).await.unwrap().is_none());

        cleanup_user_by_email(&db, &email).await;
    }
}
