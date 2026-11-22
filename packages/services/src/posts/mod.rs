use chrono::NaiveDateTime;
use repositories::{PostModel as Model, UserModel};
use repositories::PostRepository;
use crate::sites::{self, SiteError};
use crate::tags::{self, TagError};
use crate::webhooks::{self, affects_public, WebhookError};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};
use std::fmt;
use url::Url;
use uuid::Uuid;

pub use repositories::{PaginatedPosts, PostSortBy, SortDirection};

#[derive(Debug, PartialEq)]
pub enum PostError {
    EmailNotVerified,
    NotFound,
    SiteNotFound,
    Validation(String),
    Db(String),
}

impl fmt::Display for PostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PostError::EmailNotVerified => f.write_str("Email not verified"),
            PostError::NotFound => f.write_str("Post not found"),
            PostError::SiteNotFound => f.write_str("Site not found"),
            PostError::Validation(m) | PostError::Db(m) => f.write_str(m),
        }
    }
}

pub struct PostInput {
    pub title: String,
    pub content: String,
    pub is_published: Option<bool>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub cover_image: Option<String>,
    /// `None` = leave unchanged; `Some` = replace.
    pub tag_names: Option<Vec<String>>,
}

fn check_len(field: &str, value: &str, max: usize) -> Result<(), PostError> {
    if value.chars().count() > max {
        return Err(PostError::Validation(format!(
            "{field} must be {max} characters or fewer"
        )));
    }
    Ok(())
}

fn validate(input: &PostInput) -> Result<(), PostError> {
    check_len("title", &input.title, 500)?;
    check_len("content", &input.content, 200_000)?;
    if let Some(ref v) = input.description {
        check_len("description", v, 500)?;
    }
    if let Some(ref v) = input.slug {
        check_len("slug", v, 200)?;
    }
    if let Some(ref url) = input.cover_image {
        check_len("cover_image", url, 2000)?;
        Url::parse(url)
            .map_err(|_| PostError::Validation("cover_image must be a valid URL".to_string()))?;
    }
    Ok(())
}

async fn require_owned<C: ConnectionTrait>(db: &C, user_id: Uuid, id: Uuid) -> Result<Model, PostError> {
    match PostRepository::get_post(db, user_id, id).await {
        Ok(Some(p)) => Ok(p),
        Ok(None) => Err(PostError::NotFound),
        Err(e) => Err(PostError::Db(e)),
    }
}

impl From<TagError> for PostError {
    fn from(e: TagError) -> Self {
        match e {
            TagError::Validation(m) => PostError::Validation(m),
            e => PostError::Db(e.to_string()),
        }
    }
}

/// Validated `(name, slug)` pairs, if tags given.
fn validate_tags(input: &PostInput) -> Result<Option<Vec<(String, String)>>, PostError> {
    Ok(input.tag_names.as_deref().map(tags::normalize_names).transpose()?)
}

impl From<WebhookError> for PostError {
    fn from(e: WebhookError) -> Self {
        PostError::Db(e.to_string())
    }
}

impl From<SiteError> for PostError {
    fn from(e: SiteError) -> Self {
        match e {
            SiteError::NotFound => PostError::SiteNotFound,
            e => PostError::Db(e.to_string()),
        }
    }
}

fn db_err(e: DbErr) -> PostError {
    PostError::Db(e.to_string())
}

fn require_verified(user: &UserModel) -> Result<(), PostError> {
    match user.email_verified_at {
        Some(_) => Ok(()),
        None => Err(PostError::EmailNotVerified),
    }
}

pub async fn create(
    db: &DatabaseConnection,
    user: &UserModel,
    site_id: Uuid,
    input: PostInput,
) -> Result<Model, PostError> {
    require_verified(user)?;
    validate(&input)?;
    let tag_pairs = validate_tags(&input)?;
    let site = sites::get_owned(db, user.id, site_id).await?;
    let txn = db.begin().await.map_err(db_err)?;
    let post = PostRepository::create_post(
        &txn,
        user.id,
        site_id,
        input.title,
        input.content,
        input.is_published.unwrap_or(false),
        input.description,
        input.slug,
        input.cover_image,
    )
    .await
    .map_err(PostError::Db)?;
    if let Some(pairs) = tag_pairs.filter(|p| !p.is_empty()) {
        tags::set_for_post(&txn, site_id, post.id, pairs).await?;
    }
    if affects_public(None, Some(post.is_published)) {
        webhooks::notify_contents_updated(&txn, &site).await?;
    }
    txn.commit().await.map_err(db_err)?;
    Ok(post)
}

pub async fn update(
    db: &DatabaseConnection,
    user: &UserModel,
    id: Uuid,
    input: PostInput,
) -> Result<Model, PostError> {
    require_verified(user)?;
    validate(&input)?;
    let tag_pairs = validate_tags(&input)?;
    let txn = db.begin().await.map_err(db_err)?;
    let before = require_owned(&txn, user.id, id).await?;
    let post = PostRepository::update_post(
        &txn,
        user.id,
        id,
        input.title,
        input.content,
        input.is_published,
        input.description,
        input.slug,
        input.cover_image,
    )
    .await
    .map_err(PostError::Db)?;
    if let Some(pairs) = tag_pairs {
        tags::set_for_post(&txn, post.site_id, post.id, pairs).await?;
    }
    if affects_public(Some(before.is_published), Some(post.is_published)) {
        webhooks::notify_site(&txn, post.site_id).await?;
    }
    txn.commit().await.map_err(db_err)?;
    Ok(post)
}

pub async fn delete(
    db: &DatabaseConnection,
    user: &UserModel,
    id: Uuid,
) -> Result<Uuid, PostError> {
    require_verified(user)?;
    let txn = db.begin().await.map_err(db_err)?;
    let before = require_owned(&txn, user.id, id).await?;
    PostRepository::delete_post(&txn, user.id, id)
        .await
        .map_err(PostError::Db)?;
    if affects_public(Some(before.is_published), None) {
        webhooks::notify_site(&txn, before.site_id).await?;
    }
    txn.commit().await.map_err(db_err)?;
    Ok(id)
}

pub async fn list(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
    after: Option<&str>,
    first: Option<i32>,
    sort_by: PostSortBy,
    sort_dir: SortDirection,
) -> Result<PaginatedPosts, PostError> {
    sites::get_owned(db, user_id, site_id).await?;
    PostRepository::get_posts(db, site_id, after, first, sort_by, sort_dir)
        .await
        .map_err(PostError::Db)
}

pub async fn search(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
    q: &str,
) -> Result<Vec<Model>, PostError> {
    sites::get_owned(db, user_id, site_id).await?;
    PostRepository::search_posts(db, site_id, q)
        .await
        .map_err(PostError::Db)
}

pub async fn get(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<Model>, PostError> {
    PostRepository::get_post(db, user_id, id)
        .await
        .map_err(PostError::Db)
}

pub async fn list_published(
    db: &DatabaseConnection,
    site_id: Uuid,
    tag_id: Option<Uuid>,
    page: Option<i32>,
    first: Option<i32>,
    sort_by: PostSortBy,
    sort_dir: SortDirection,
) -> Result<PaginatedPosts, PostError> {
    PostRepository::get_published_posts(db, site_id, tag_id, page, first, sort_by, sort_dir)
        .await
        .map_err(PostError::Db)
}

pub async fn search_published(
    db: &DatabaseConnection,
    site_id: Uuid,
    q: &str,
    tag_id: Option<Uuid>,
) -> Result<Vec<Model>, PostError> {
    PostRepository::search_published_posts(db, site_id, q, tag_id)
        .await
        .map_err(PostError::Db)
}

pub async fn get_published(
    db: &DatabaseConnection,
    site_id: Uuid,
    id: Uuid,
) -> Result<Option<Model>, PostError> {
    PostRepository::get_published_post(db, site_id, id)
        .await
        .map_err(PostError::Db)
}

pub async fn get_published_by_slug(
    db: &DatabaseConnection,
    site_id: Uuid,
    slug: &str,
) -> Result<Option<Model>, PostError> {
    PostRepository::get_published_post_by_slug(db, site_id, slug)
        .await
        .map_err(PostError::Db)
}

pub async fn prev_published(
    db: &DatabaseConnection,
    site_id: Uuid,
    before: NaiveDateTime,
) -> Result<Option<Model>, PostError> {
    PostRepository::get_prev_published_post(db, site_id, before)
        .await
        .map_err(PostError::Db)
}

pub async fn next_published(
    db: &DatabaseConnection,
    site_id: Uuid,
    after: NaiveDateTime,
) -> Result<Option<Model>, PostError> {
    PostRepository::get_next_published_post(db, site_id, after)
        .await
        .map_err(PostError::Db)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PostInput {
        PostInput {
            title: "t".into(),
            content: "c".into(),
            is_published: None,
            description: None,
            slug: None,
            cover_image: None,
            tag_names: None,
        }
    }

    #[test]
    fn test_validate_ok() {
        assert!(validate(&input()).is_ok());
    }

    #[test]
    fn test_validate_counts_chars_not_bytes() {
        // 500 Japanese chars = 1500 bytes; must pass
        let ok = PostInput {
            title: "あ".repeat(500),
            ..input()
        };
        assert!(validate(&ok).is_ok());
        let ng = PostInput {
            title: "あ".repeat(501),
            ..input()
        };
        assert_eq!(
            validate(&ng),
            Err(PostError::Validation(
                "title must be 500 characters or fewer".into()
            ))
        );
    }

    #[test]
    fn test_validate_rejects_bad_cover_url() {
        let ng = PostInput {
            cover_image: Some("not a url".into()),
            ..input()
        };
        assert_eq!(
            validate(&ng),
            Err(PostError::Validation(
                "cover_image must be a valid URL".into()
            ))
        );
    }

    #[test]
    fn test_require_verified() {
        let mut user = UserModel {
            id: Uuid::new_v4(),
            email: "a@example.com".into(),
            password: String::new(),
            email_verified_at: None,
            created_at: None,
            updated_at: None,
        };
        assert_eq!(require_verified(&user), Err(PostError::EmailNotVerified));
        user.email_verified_at = Some(chrono::Utc::now().naive_utc());
        assert!(require_verified(&user).is_ok());
    }
}
