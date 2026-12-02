use chrono::NaiveDateTime;
use data_access_objects::PostDao;
use models::posts::Model;
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

use super::{
    build_keyset_filter, decode_cursor, encode_cursor, sort_column, PaginatedPosts, PostRepository,
    PostSortBy, SortDirection, DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE,
};

impl PostRepository {
    pub async fn get_posts(
        db: &DatabaseConnection,
        site_id: Uuid,
        after: Option<&str>,
        first: Option<i32>,
        sort_by: PostSortBy,
        sort_dir: SortDirection,
    ) -> Result<PaginatedPosts, String> {
        let limit = (first.unwrap_or(DEFAULT_PAGE_SIZE as i32) as usize).min(MAX_PAGE_SIZE);
        let col = sort_column(&sort_by);

        let filter = if let Some(after_cursor) = after {
            let pc = decode_cursor(after_cursor, &sort_by)?;
            Some(build_keyset_filter(&sort_by, &sort_dir, &pc)?)
        } else {
            None
        };

        let order = match sort_dir {
            SortDirection::Desc => Order::Desc,
            SortDirection::Asc => Order::Asc,
        };

        let rows = PostDao::find_paginated(db, site_id, col, order, filter, (limit + 1) as u64)
            .await
            .map_err(|e| format!("Database error: {}", e))?;

        let has_next_page = rows.len() > limit;
        let has_previous_page = after.is_some();
        let rows: Vec<Model> = rows.into_iter().take(limit).collect();
        let cursors: Vec<String> = rows.iter().map(|p| encode_cursor(&sort_by, p)).collect();

        Ok(PaginatedPosts {
            posts: rows,
            cursors,
            has_previous_page,
            has_next_page,
            page_number: None,
            total_pages: None,
        })
    }

    pub async fn get_post<C: ConnectionTrait>(
        db: &C,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, String> {
        PostDao::find_by_id_for_user(db, id, user_id)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn search_posts(
        db: &DatabaseConnection,
        site_id: Uuid,
        q: &str,
    ) -> Result<Vec<Model>, String> {
        PostDao::search_bm25(db, site_id, q)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn search_published_posts(
        db: &DatabaseConnection,
        site_id: Uuid,
        q: &str,
        tag_id: Option<Uuid>,
    ) -> Result<Vec<Model>, String> {
        PostDao::search_bm25_published(db, site_id, q, tag_id)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn get_published_posts(
        db: &DatabaseConnection,
        site_id: Uuid,
        tag_id: Option<Uuid>,
        page: Option<i32>,
        first: Option<i32>,
        sort_by: PostSortBy,
        sort_dir: SortDirection,
    ) -> Result<PaginatedPosts, String> {
        let limit = (first.unwrap_or(DEFAULT_PAGE_SIZE as i32) as usize).min(MAX_PAGE_SIZE);
        let page = Ord::max(page.unwrap_or(1), 1) as usize;
        let offset = (page - 1) * limit;
        let col = sort_column(&sort_by);

        let order = match sort_dir {
            SortDirection::Desc => Order::Desc,
            SortDirection::Asc => Order::Asc,
        };

        let rows = PostDao::find_paginated_published(db, site_id, tag_id, col, order, (limit + 1) as u64, offset as u64)
            .await
            .map_err(|e| format!("Database error: {}", e))?;
        let total = PostDao::count_published(db, site_id, tag_id)
            .await
            .map_err(|e| format!("Database error: {}", e))?;

        let has_next_page = rows.len() > limit;
        let has_previous_page = page > 1;
        let posts: Vec<Model> = rows.into_iter().take(limit).collect();
        let total_pages = ((total as usize + limit - 1) / limit).max(1) as u32;

        Ok(PaginatedPosts {
            posts,
            cursors: vec![],
            has_previous_page,
            has_next_page,
            page_number: Some(page as u32),
            total_pages: Some(total_pages),
        })
    }

    pub async fn get_published_post(
        db: &DatabaseConnection,
        site_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, String> {
        PostDao::find_published_by_id(db, site_id, id)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn get_published_post_by_slug(
        db: &DatabaseConnection,
        site_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, String> {
        PostDao::find_published_by_slug(db, site_id, slug)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn get_prev_published_post(
        db: &DatabaseConnection,
        site_id: Uuid,
        before: NaiveDateTime,
    ) -> Result<Option<Model>, String> {
        PostDao::find_prev_published(db, site_id, before)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }

    pub async fn get_next_published_post(
        db: &DatabaseConnection,
        site_id: Uuid,
        after: NaiveDateTime,
    ) -> Result<Option<Model>, String> {
        PostDao::find_next_published(db, site_id, after)
            .await
            .map_err(|e| format!("Database error: {}", e))
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::test_helpers::*;

    // ============= search tests =============

    #[tokio::test]
    async fn test_search_published_excludes_drafts() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_search_pub").await;
        // drafts outnumber LIMIT 50; published must still be found
        for i in 0..55 {
            create_test_post(&db, user.id, &format!("zebra draft {}", i), "zebra", false).await;
        }
        let published = create_test_post(&db, user.id, "zebra published", "zebra", true).await;

        let all = PostRepository::search_posts(&db, default_site_id(&db, user.id).await, "zebra").await.unwrap();
        let found = PostRepository::search_published_posts(&db, default_site_id(&db, user.id).await, "zebra", None).await.unwrap();

        assert_eq!(all.len(), 50);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, published.id);

        cleanup_user_by_email(&db, &email).await;
    }

    // ============= pagination tests =============

    #[tokio::test]
    async fn test_default_page_size() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_default").await;

        for i in 0..25 {
            create_test_post(&db, user.id, &format!("Post {}", i), "c", false).await;
        }

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, None, PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert_eq!(result.posts.len(), 20);
        assert!(result.has_next_page);
        assert!(!result.has_previous_page);

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_first_limits_results() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_first").await;

        for i in 0..5 {
            create_test_post(&db, user.id, &format!("Post {}", i), "c", false).await;
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, Some(2), PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert_eq!(result.posts.len(), 2);
        assert!(result.has_next_page);

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_after_cursor_returns_next_page() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_after").await;

        for i in 0..4 {
            create_test_post(&db, user.id, &format!("Post {}", i), "c", false).await;
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }

        let page1 = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, Some(2), PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        let last_cursor = page1.cursors.last().unwrap();
        let page2 = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, Some(last_cursor.as_str()), Some(2),
            PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert_eq!(page2.posts.len(), 2);
        assert!(page2.has_previous_page);

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_has_next_page_false_on_last_page() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_lastp").await;

        create_test_post(&db, user.id, "Only Post", "c", false).await;

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, Some(10), PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert!(!result.has_next_page);
        assert!(!result.has_previous_page);

        cleanup_user_by_email(&db, &email).await;
    }

    // ============= cursor validation tests =============

    #[tokio::test]
    async fn test_invalid_cursor_returns_error() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_badcur").await;

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, Some("not-a-valid-cursor"), Some(10),
            PostSortBy::CreatedAt, SortDirection::Desc,
        ).await;

        assert!(result.is_err());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_cursor_sort_mismatch_returns_error() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_mismatch").await;

        for i in 0..3 {
            create_test_post(&db, user.id, &format!("Post {}", i), "c", false).await;
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }

        let page1 = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, Some(1), PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        let cursor = page1.cursors.last().unwrap();
        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, Some(cursor.as_str()), Some(1),
            PostSortBy::Title, SortDirection::Desc,
        ).await;

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("sort mismatch"));

        cleanup_user_by_email(&db, &email).await;
    }

    // ============= sort tests =============

    #[tokio::test]
    async fn test_ordered_by_created_at_desc() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_order").await;

        create_test_post(&db, user.id, "First", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Second", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Third", "c", false).await;

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, None, PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert_eq!(result.posts[0].title, "Third");
        assert_eq!(result.posts[1].title, "Second");
        assert_eq!(result.posts[2].title, "First");

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_sort_created_at_asc() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_asc").await;

        create_test_post(&db, user.id, "First", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Second", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Third", "c", false).await;

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, None, PostSortBy::CreatedAt, SortDirection::Asc,
        ).await.unwrap();

        assert_eq!(result.posts[0].title, "First");
        assert_eq!(result.posts[1].title, "Second");
        assert_eq!(result.posts[2].title, "Third");

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_sort_by_title_asc() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_title").await;

        create_test_post(&db, user.id, "Charlie", "c", false).await;
        create_test_post(&db, user.id, "Alpha", "c", false).await;
        create_test_post(&db, user.id, "Bravo", "c", false).await;

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, None, PostSortBy::Title, SortDirection::Asc,
        ).await.unwrap();

        assert_eq!(result.posts[0].title, "Alpha");
        assert_eq!(result.posts[1].title, "Bravo");
        assert_eq!(result.posts[2].title, "Charlie");

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_sort_by_updated_at_desc() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_upd").await;

        let p1 = create_test_post(&db, user.id, "Old", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Middle", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "New", "c", false).await;

        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let mut am: models::posts::ActiveModel = p1.into();
        am.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().naive_utc());
        am.update(&db).await.unwrap();

        let result = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, None, PostSortBy::UpdatedAt, SortDirection::Desc,
        ).await.unwrap();

        assert_eq!(result.posts[0].title, "Old");

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_title_asc_pagination() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_title_pg").await;

        create_test_post(&db, user.id, "Delta", "c", false).await;
        create_test_post(&db, user.id, "Alpha", "c", false).await;
        create_test_post(&db, user.id, "Charlie", "c", false).await;
        create_test_post(&db, user.id, "Bravo", "c", false).await;

        let page1 = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, None, Some(2), PostSortBy::Title, SortDirection::Asc,
        ).await.unwrap();

        assert_eq!(page1.posts[0].title, "Alpha");
        assert_eq!(page1.posts[1].title, "Bravo");
        assert!(page1.has_next_page);

        let cursor = page1.cursors.last().unwrap();
        let page2 = PostRepository::get_posts(
            &db, default_site_id(&db, user.id).await, Some(cursor.as_str()), Some(2),
            PostSortBy::Title, SortDirection::Asc,
        ).await.unwrap();

        assert_eq!(page2.posts[0].title, "Charlie");
        assert_eq!(page2.posts[1].title, "Delta");
        assert!(!page2.has_next_page);

        cleanup_user_by_email(&db, &email).await;
    }

    // ============= adjacent published post tests =============

    #[tokio::test]
    async fn test_prev_post_returns_nearest_older() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "adj_prev").await;

        create_test_post(&db, user.id, "Old", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let mid = create_test_post(&db, user.id, "Mid", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "New", "c", true).await;

        let result = PostRepository::get_prev_published_post(
            &db, default_site_id(&db, user.id).await, mid.first_published_at.unwrap(),
        ).await.unwrap();

        assert_eq!(result.unwrap().title, "Old");
        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_next_post_returns_nearest_newer() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "adj_next").await;

        create_test_post(&db, user.id, "Old", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let mid = create_test_post(&db, user.id, "Mid", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "New", "c", true).await;

        let result = PostRepository::get_next_published_post(
            &db, default_site_id(&db, user.id).await, mid.first_published_at.unwrap(),
        ).await.unwrap();

        assert_eq!(result.unwrap().title, "New");
        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_prev_post_none_on_oldest() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "adj_prev_none").await;

        let oldest = create_test_post(&db, user.id, "Only", "c", true).await;

        let result = PostRepository::get_prev_published_post(
            &db, default_site_id(&db, user.id).await, oldest.first_published_at.unwrap(),
        ).await.unwrap();

        assert!(result.is_none());
        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_next_post_none_on_newest() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "adj_next_none").await;

        let newest = create_test_post(&db, user.id, "Only", "c", true).await;

        let result = PostRepository::get_next_published_post(
            &db, default_site_id(&db, user.id).await, newest.first_published_at.unwrap(),
        ).await.unwrap();

        assert!(result.is_none());
        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_prev_post_skips_unpublished() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "adj_prev_unpub").await;

        create_test_post(&db, user.id, "Published Old", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        create_test_post(&db, user.id, "Draft", "c", false).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let newest = create_test_post(&db, user.id, "Published New", "c", true).await;

        let result = PostRepository::get_prev_published_post(
            &db, default_site_id(&db, user.id).await, newest.first_published_at.unwrap(),
        ).await.unwrap();

        assert_eq!(result.unwrap().title, "Published Old");
        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_adjacent_posts_isolated_by_user() {
        let db = setup_test_db().await;
        let (user_a, email_a) = create_test_user(&db, "adj_iso_a").await;
        let (user_b, email_b) = create_test_user(&db, "adj_iso_b").await;

        create_test_post(&db, user_b.id, "B Old", "c", true).await;
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        let a_post = create_test_post(&db, user_a.id, "A Only", "c", true).await;

        let result = PostRepository::get_prev_published_post(
            &db, default_site_id(&db, user_a.id).await, a_post.first_published_at.unwrap(),
        ).await.unwrap();

        assert!(result.is_none());
        cleanup_user_by_email(&db, &email_a).await;
        cleanup_user_by_email(&db, &email_b).await;
    }

    #[tokio::test]
    async fn test_site_scoped_list_and_search() {
        use crate::{SiteFields, SiteRepository};
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "repo_site_scope").await;
        let a_post = create_test_post(&db, user.id, "walrus a", "walrus", true).await;
        let b = SiteRepository::create(&db, user.id, SiteFields {
            name: "B".into(), slug: "b".into(), site_title: None, display_name: None, bio: None,
        }).await.unwrap().id;

        let listed = PostRepository::get_posts(
            &db, b, None, None, PostSortBy::CreatedAt, SortDirection::Desc,
        ).await.unwrap();
        let found_b = PostRepository::search_published_posts(&db, b, "walrus", None).await.unwrap();
        let found_a = PostRepository::search_published_posts(&db, a_post.site_id, "walrus", None).await.unwrap();
        let pub_b = PostRepository::get_published_post(&db, b, a_post.id).await.unwrap();

        assert!(listed.posts.is_empty());
        assert!(found_b.is_empty());
        assert_eq!(found_a.len(), 1);
        assert_eq!(found_a[0].cover_image, None);
        assert!(pub_b.is_none());

        cleanup_user_by_email(&db, &email).await;
    }
}
