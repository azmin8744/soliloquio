use data_access_objects::{TagDao, TagWithCount};
use models::tags::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::tags::Model as TagModel;

pub struct TagRepository;

impl TagRepository {
    /// Name asc.
    pub async fn list_by_site(db: &DatabaseConnection, site_id: Uuid) -> Result<Vec<Model>, DbErr> {
        TagDao::list_by_site(db, site_id).await
    }

    pub async fn find_by_id(db: &DatabaseConnection, id: Uuid) -> Result<Option<Model>, DbErr> {
        TagDao::find_by_id(db, id).await
    }

    pub async fn find_by_slug(
        db: &DatabaseConnection,
        site_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        TagDao::find_by_site_slug(db, site_id, slug).await
    }

    pub async fn create(
        db: &DatabaseConnection,
        site_id: Uuid,
        name: String,
        slug: String,
    ) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            site_id: ActiveValue::set(site_id),
            name: ActiveValue::set(name),
            slug: ActiveValue::set(slug),
            ..Default::default()
        };
        TagDao::insert(db, am).await
    }

    pub async fn rename<C: ConnectionTrait>(
        db: &C,
        tag: Model,
        name: String,
        slug: String,
    ) -> Result<Model, DbErr> {
        let mut am = tag.into_active_model();
        am.name = ActiveValue::set(name);
        am.slug = ActiveValue::set(slug);
        TagDao::update(db, am).await
    }

    pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<(), DbErr> {
        TagDao::delete(db, id).await.map(|_| ())
    }

    pub async fn find_by_post(db: &DatabaseConnection, post_id: Uuid) -> Result<Vec<Model>, DbErr> {
        TagDao::find_by_post(db, post_id).await
    }

    /// `(post_id, tag)` pairs, tag name asc.
    pub async fn find_by_posts(
        db: &DatabaseConnection,
        post_ids: Vec<Uuid>,
    ) -> Result<Vec<(Uuid, Model)>, DbErr> {
        TagDao::find_by_posts(db, post_ids).await
    }

    /// `(tag_id, published post count)`; zero-count tags omitted.
    pub async fn count_published_by_tags(
        db: &DatabaseConnection,
        tag_ids: Vec<Uuid>,
    ) -> Result<Vec<(Uuid, i64)>, DbErr> {
        TagDao::count_published_by_tags(db, tag_ids).await
    }

    /// Replaces post's tags with `(name, slug)` pairs; creates missing tags (matched by slug).
    /// Not atomic by itself; pass a txn.
    pub async fn set_post_tags<C: ConnectionTrait>(
        txn: &C,
        site_id: Uuid,
        post_id: Uuid,
        tags: Vec<(String, String)>,
    ) -> Result<(), DbErr> {
        let slugs: Vec<String> = tags.iter().map(|(_, s)| s.clone()).collect();
        let new = tags.into_iter().map(|(name, slug)| ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            site_id: ActiveValue::set(site_id),
            name: ActiveValue::set(name),
            slug: ActiveValue::set(slug),
            ..Default::default()
        });
        TagDao::insert_many_ignore_conflicts(txn, new.collect()).await?;
        let ids = if slugs.is_empty() {
            vec![]
        } else {
            TagDao::find_by_site_slugs(txn, site_id, slugs)
                .await?
                .into_iter()
                .map(|t| t.id)
                .collect()
        };
        TagDao::set_post_tags(txn, post_id, ids).await
    }

    /// Tags with >=1 published post, name asc.
    pub async fn list_published_with_count(
        db: &DatabaseConnection,
        site_id: Uuid,
    ) -> Result<Vec<TagWithCount>, DbErr> {
        TagDao::list_published_with_count(db, site_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;
    use crate::{PostRepository, PostSortBy, SortDirection};

    fn pair(name: &str, slug: &str) -> (String, String) {
        (name.into(), slug.into())
    }

    #[tokio::test]
    async fn test_set_post_tags_creates_reuses_and_replaces() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "tag_set").await;
        let site_id = default_site_id(&db, user.id).await;
        let post = create_test_post(&db, user.id, "p", "c", false).await;
        let existing = TagRepository::create(&db, site_id, "Rust".into(), "rust".into()).await.unwrap();

        TagRepository::set_post_tags(&db, site_id, post.id, vec![pair("rust", "rust"), pair("Web", "web")])
            .await
            .unwrap();
        let tags = TagRepository::find_by_post(&db, post.id).await.unwrap();
        let names: Vec<_> = tags.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["Rust", "Web"]);
        assert!(tags.iter().any(|t| t.id == existing.id));

        TagRepository::set_post_tags(&db, site_id, post.id, vec![pair("Web", "web")]).await.unwrap();
        let names: Vec<_> = TagRepository::find_by_post(&db, post.id)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(names, vec!["Web"]);
        // orphan kept
        assert_eq!(TagRepository::list_by_site(&db, site_id).await.unwrap().len(), 2);

        TagRepository::set_post_tags(&db, site_id, post.id, vec![]).await.unwrap();
        assert!(TagRepository::find_by_post(&db, post.id).await.unwrap().is_empty());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_slug_unique_per_site() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "tag_uniq").await;
        let (other, e2) = create_test_user(&db, "tag_uniq_o").await;
        let a = default_site_id(&db, user.id).await;
        let b = default_site_id(&db, other.id).await;

        TagRepository::create(&db, a, "x".into(), "x".into()).await.unwrap();
        assert!(TagRepository::create(&db, a, "X2".into(), "x".into()).await.is_err());
        TagRepository::create(&db, b, "x".into(), "x".into()).await.unwrap();

        cleanup_user_by_email(&db, &email).await;
        cleanup_user_by_email(&db, &e2).await;
    }

    #[tokio::test]
    async fn test_published_counts_and_filter() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "tag_pub").await;
        let site_id = default_site_id(&db, user.id).await;
        let p1 = create_test_post(&db, user.id, "p1", "aardvark", true).await;
        let p2 = create_test_post(&db, user.id, "p2", "aardvark", true).await;
        let draft = create_test_post(&db, user.id, "d", "aardvark", false).await;
        TagRepository::set_post_tags(&db, site_id, p1.id, vec![pair("A", "a"), pair("B", "b")]).await.unwrap();
        TagRepository::set_post_tags(&db, site_id, p2.id, vec![pair("A", "a")]).await.unwrap();
        TagRepository::set_post_tags(&db, site_id, draft.id, vec![pair("A", "a"), pair("C", "c")]).await.unwrap();

        let counts: Vec<_> = TagRepository::list_published_with_count(&db, site_id)
            .await
            .unwrap()
            .into_iter()
            .map(|t| (t.slug, t.post_count))
            .collect();
        assert_eq!(counts, vec![("a".to_string(), 2), ("b".to_string(), 1)]);

        let b = TagRepository::find_by_slug(&db, site_id, "b").await.unwrap().unwrap();
        let a = TagRepository::find_by_slug(&db, site_id, "a").await.unwrap().unwrap();
        let c = TagRepository::find_by_slug(&db, site_id, "c").await.unwrap().unwrap();
        let mut counts = TagRepository::count_published_by_tags(&db, vec![a.id, b.id, c.id]).await.unwrap();
        counts.sort_by_key(|(_, n)| *n);
        assert_eq!(counts, vec![(b.id, 1), (a.id, 2)]);

        let pairs = TagRepository::find_by_posts(&db, vec![p1.id, p2.id]).await.unwrap();
        let mut got: Vec<_> = pairs.iter().map(|(pid, t)| (*pid == p1.id, t.slug.clone())).collect();
        got.sort();
        assert_eq!(got, vec![(false, "a".into()), (true, "a".into()), (true, "b".into())]);

        let res = PostRepository::get_published_posts(
            &db, site_id, Some(b.id), None, None, PostSortBy::CreatedAt, SortDirection::Desc,
        )
        .await
        .unwrap();
        assert_eq!(res.posts.iter().map(|p| p.id).collect::<Vec<_>>(), vec![p1.id]);
        assert_eq!(res.total_pages, Some(1));

        let found = PostRepository::search_published_posts(&db, site_id, "aardvark", Some(b.id)).await.unwrap();
        assert_eq!(found.iter().map(|p| p.id).collect::<Vec<_>>(), vec![p1.id]);

        cleanup_user_by_email(&db, &email).await;
    }
}
