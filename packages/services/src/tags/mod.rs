use crate::sites::{self, SiteError};
use repositories::{TagModel, TagRepository, TagWithCount};
use crate::webhooks::{self, WebhookError};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};
use std::collections::HashMap;
use std::fmt;
use uuid::Uuid;

pub const MAX_TAG_NAME_LEN: usize = 50;
pub const MAX_TAGS_PER_POST: usize = 20;

#[derive(Debug, PartialEq)]
pub enum TagError {
    NotFound,
    SiteNotFound,
    Validation(String),
    Db(String),
}

impl fmt::Display for TagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TagError::NotFound => f.write_str("Tag not found"),
            TagError::SiteNotFound => f.write_str("Site not found"),
            TagError::Validation(m) | TagError::Db(m) => f.write_str(m),
        }
    }
}

impl From<SiteError> for TagError {
    fn from(e: SiteError) -> Self {
        match e {
            SiteError::NotFound => TagError::SiteNotFound,
            e => TagError::Db(e.to_string()),
        }
    }
}

impl From<WebhookError> for TagError {
    fn from(e: WebhookError) -> Self {
        TagError::Db(e.to_string())
    }
}

fn db_err(e: DbErr) -> TagError {
    let msg = e.to_string();
    if msg.contains("23505") || msg.contains("duplicate key") {
        return TagError::Validation("tag already exists".into());
    }
    TagError::Db(msg)
}

/// Lowercase; runs of non-alphanumerics -> `-`. Unicode kept.
pub fn slugify(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Trimmed `(name, slug)`.
fn normalize(name: &str) -> Result<(String, String), TagError> {
    let name = name.trim().to_string();
    if name.chars().count() > MAX_TAG_NAME_LEN {
        return Err(TagError::Validation(format!(
            "tag must be {MAX_TAG_NAME_LEN} characters or fewer"
        )));
    }
    let slug = slugify(&name);
    if slug.is_empty() {
        return Err(TagError::Validation("tag must contain a letter or digit".into()));
    }
    Ok((name, slug))
}

/// Trim, drop blanks, dedupe by slug (first wins), enforce limits.
pub fn normalize_names(names: &[String]) -> Result<Vec<(String, String)>, TagError> {
    let mut out: Vec<(String, String)> = Vec::new();
    for n in names.iter().filter(|n| !n.trim().is_empty()) {
        let pair = normalize(n)?;
        if !out.iter().any(|(_, s)| *s == pair.1) {
            out.push(pair);
        }
    }
    if out.len() > MAX_TAGS_PER_POST {
        return Err(TagError::Validation(format!(
            "a post can have at most {MAX_TAGS_PER_POST} tags"
        )));
    }
    Ok(out)
}

async fn get_owned(db: &DatabaseConnection, user_id: Uuid, id: Uuid) -> Result<TagModel, TagError> {
    let tag = TagRepository::find_by_id(db, id)
        .await
        .map_err(db_err)?
        .ok_or(TagError::NotFound)?;
    // other user's tag: report as missing tag, not site
    match sites::get_owned(db, user_id, tag.site_id).await {
        Ok(_) => Ok(tag),
        Err(SiteError::NotFound) => Err(TagError::NotFound),
        Err(e) => Err(e.into()),
    }
}

pub async fn list(db: &DatabaseConnection, user_id: Uuid, site_id: Uuid) -> Result<Vec<TagModel>, TagError> {
    sites::get_owned(db, user_id, site_id).await?;
    TagRepository::list_by_site(db, site_id).await.map_err(db_err)
}

pub async fn create(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
    name: &str,
) -> Result<TagModel, TagError> {
    let (name, slug) = normalize(name)?;
    sites::get_owned(db, user_id, site_id).await?;
    TagRepository::create(db, site_id, name, slug).await.map_err(db_err)
}

pub async fn rename(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
    name: &str,
) -> Result<TagModel, TagError> {
    let (name, slug) = normalize(name)?;
    let tag = get_owned(db, user_id, id).await?;
    let site_id = tag.site_id;
    let txn = db.begin().await.map_err(db_err)?;
    let tag = TagRepository::rename(&txn, tag, name, slug).await.map_err(db_err)?;
    webhooks::notify_site(&txn, site_id).await?;
    txn.commit().await.map_err(db_err)?;
    Ok(tag)
}

pub async fn delete(db: &DatabaseConnection, user_id: Uuid, id: Uuid) -> Result<Uuid, TagError> {
    let tag = get_owned(db, user_id, id).await?;
    let txn = db.begin().await.map_err(db_err)?;
    TagRepository::delete(&txn, id).await.map_err(db_err)?;
    webhooks::notify_site(&txn, tag.site_id).await?;
    txn.commit().await.map_err(db_err)?;
    Ok(id)
}

/// Caller must own the post. Pass a txn for atomicity.
pub async fn set_for_post<C: ConnectionTrait>(
    db: &C,
    site_id: Uuid,
    post_id: Uuid,
    tags: Vec<(String, String)>,
) -> Result<(), TagError> {
    TagRepository::set_post_tags(db, site_id, post_id, tags)
        .await
        .map_err(|e| TagError::Db(e.to_string()))
}

/// post_id -> tags (name asc); posts without tags absent.
pub async fn for_posts(
    db: &DatabaseConnection,
    post_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<TagModel>>, TagError> {
    let mut map: HashMap<Uuid, Vec<TagModel>> = HashMap::new();
    for (post_id, tag) in TagRepository::find_by_posts(db, post_ids.to_vec()).await.map_err(db_err)? {
        map.entry(post_id).or_default().push(tag);
    }
    Ok(map)
}

/// tag_id -> published post count; zero-count tags absent.
pub async fn published_counts(
    db: &DatabaseConnection,
    tag_ids: &[Uuid],
) -> Result<HashMap<Uuid, i64>, TagError> {
    Ok(TagRepository::count_published_by_tags(db, tag_ids.to_vec())
        .await
        .map_err(db_err)?
        .into_iter()
        .collect())
}

pub async fn find_by_slug(
    db: &DatabaseConnection,
    site_id: Uuid,
    slug: &str,
) -> Result<Option<TagModel>, TagError> {
    TagRepository::find_by_slug(db, site_id, slug).await.map_err(db_err)
}

pub async fn list_published(db: &DatabaseConnection, site_id: Uuid) -> Result<Vec<TagWithCount>, TagError> {
    TagRepository::list_published_with_count(db, site_id).await.map_err(db_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Rust"), "rust");
        assert_eq!(slugify("  Web  Dev "), "web-dev");
        assert_eq!(slugify("日本語 タグ"), "日本語-タグ");
        assert_eq!(slugify("a/b?c"), "a-b-c");
        assert_eq!(slugify("+++"), "");
    }

    #[test]
    fn test_normalize_names_dedupes_and_drops_blanks() {
        let names = vec![" Rust ".into(), "rust".into(), "".into(), "Web".into()];
        assert_eq!(
            normalize_names(&names).unwrap(),
            vec![("Rust".into(), "rust".into()), ("Web".into(), "web".into())]
        );
    }

    #[test]
    fn test_normalize_names_limits() {
        let long = vec!["あ".repeat(MAX_TAG_NAME_LEN + 1)];
        assert!(matches!(normalize_names(&long), Err(TagError::Validation(_))));
        assert!(normalize_names(&["あ".repeat(MAX_TAG_NAME_LEN)]).is_ok());
        let many: Vec<String> = (0..=MAX_TAGS_PER_POST).map(|i| format!("t{i}")).collect();
        assert!(matches!(normalize_names(&many), Err(TagError::Validation(_))));
        assert!(matches!(normalize_names(&["+++".into()]), Err(TagError::Validation(_))));
    }
}
