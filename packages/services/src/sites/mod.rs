use repositories::{SiteFields, SiteModel, SiteRepository};
use crate::webhooks::{self, WebhookError};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};
use std::fmt;
use uuid::Uuid;

pub const DEFAULT_SITE_SLUG: &str = "default";
pub const DEFAULT_SITE_NAME: &str = "Default Site";

#[derive(Debug, PartialEq)]
pub enum SiteError {
    NotFound,
    Validation(String),
    Db(String),
}

impl fmt::Display for SiteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SiteError::NotFound => f.write_str("Site not found"),
            SiteError::Validation(m) | SiteError::Db(m) => f.write_str(m),
        }
    }
}

pub struct SiteInput {
    pub name: String,
    pub slug: String,
    pub site_title: Option<String>,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

impl From<DbErr> for SiteError {
    fn from(e: DbErr) -> Self {
        SiteError::Db(e.to_string())
    }
}

fn check_len(field: &str, value: &str, max: usize) -> Result<(), SiteError> {
    if value.chars().count() > max {
        return Err(SiteError::Validation(format!("{field} must be {max} characters or fewer")));
    }
    Ok(())
}

/// Blank optional fields -> None.
fn blank_to_none(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.trim().is_empty())
}

fn validate(input: SiteInput) -> Result<SiteFields, SiteError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(SiteError::Validation("name cannot be empty".into()));
    }
    check_len("name", &name, 100)?;
    let slug = input.slug.trim().to_string();
    if slug.is_empty()
        || slug.len() > 64
        || !slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(SiteError::Validation(
            "slug must be 1-64 chars of a-z, 0-9, -".into(),
        ));
    }
    let site_title = blank_to_none(input.site_title);
    let display_name = blank_to_none(input.display_name);
    let bio = blank_to_none(input.bio);
    if let Some(ref v) = site_title {
        check_len("site_title", v, 200)?;
    }
    if let Some(ref v) = display_name {
        check_len("display_name", v, 100)?;
    }
    if let Some(ref v) = bio {
        check_len("bio", v, 1000)?;
    }
    Ok(SiteFields { name, slug, site_title, display_name, bio })
}

fn db_err(e: DbErr) -> SiteError {
    let msg = e.to_string();
    if msg.contains("23505") || msg.contains("duplicate key") {
        return SiteError::Validation("slug already in use".into());
    }
    SiteError::Db(msg)
}

/// Oldest first.
pub async fn list(db: &DatabaseConnection, user_id: Uuid) -> Result<Vec<SiteModel>, SiteError> {
    SiteRepository::list_by_user(db, user_id).await.map_err(db_err)
}

/// `NotFound` if missing or not owned.
pub async fn get_owned(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<SiteModel, SiteError> {
    SiteRepository::get_owned(db, user_id, id)
        .await
        .map_err(db_err)?
        .ok_or(SiteError::NotFound)
}

pub async fn get_many(db: &DatabaseConnection, ids: &[Uuid]) -> Result<Vec<SiteModel>, SiteError> {
    SiteRepository::find_by_ids(db, ids.to_vec()).await.map_err(db_err)
}

pub async fn get<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<SiteModel>, SiteError> {
    SiteRepository::find_by_id(db, id).await.map_err(db_err)
}

pub async fn create(
    db: &DatabaseConnection,
    user_id: Uuid,
    input: SiteInput,
) -> Result<SiteModel, SiteError> {
    let fields = validate(input)?;
    SiteRepository::create(db, user_id, fields).await.map_err(db_err)
}

pub async fn update(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
    input: SiteInput,
) -> Result<SiteModel, SiteError> {
    let fields = validate(input)?;
    let txn = db.begin().await.map_err(db_err)?;
    let site = SiteRepository::update(&txn, user_id, id, fields)
        .await
        .map_err(db_err)?
        .ok_or(SiteError::NotFound)?;
    webhooks::notify_contents_updated(&txn, &site).await.map_err(webhook_err)?;
    txn.commit().await.map_err(db_err)?;
    Ok(site)
}

fn webhook_err(e: WebhookError) -> SiteError {
    SiteError::Db(e.to_string())
}

/// Returns user's default site, creating it if missing.
pub async fn ensure_default<C: ConnectionTrait>(conn: &C, user_id: Uuid) -> Result<SiteModel, DbErr> {
    if let Some(site) = SiteRepository::find_by_slug(conn, user_id, DEFAULT_SITE_SLUG).await? {
        return Ok(site);
    }
    SiteRepository::create(
        conn,
        user_id,
        SiteFields {
            name: DEFAULT_SITE_NAME.to_string(),
            slug: DEFAULT_SITE_SLUG.to_string(),
            site_title: None,
            display_name: None,
            bio: None,
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{cleanup_test_user, create_test_user, setup_test_db};

    fn input(slug: &str) -> SiteInput {
        SiteInput {
            name: "Blog".into(),
            slug: slug.into(),
            site_title: Some("".into()),
            display_name: Some("Alice".into()),
            bio: None,
        }
    }

    #[test]
    fn test_validate_slug() {
        assert!(validate(input("tech-blog-2")).is_ok());
        for bad in ["", "Tech", "a b", "a_b", &"a".repeat(65)] {
            assert!(matches!(validate(input(bad)), Err(SiteError::Validation(_))), "{bad}");
        }
    }

    #[test]
    fn test_validate_blank_to_none_and_lengths() {
        let f = validate(input("a")).unwrap();
        assert_eq!(f.site_title, None);
        assert_eq!(f.display_name.as_deref(), Some("Alice"));
        let ng = SiteInput { bio: Some("あ".repeat(1001)), ..input("a") };
        assert_eq!(
            validate(ng).unwrap_err(),
            SiteError::Validation("bio must be 1000 characters or fewer".into())
        );
        let ng = SiteInput { name: " ".into(), ..input("a") };
        assert!(matches!(validate(ng), Err(SiteError::Validation(_))));
    }

    #[tokio::test]
    async fn test_crud_and_ownership() {
        let db = setup_test_db().await;
        let user = create_test_user(&db, &format!("sites_crud_{}@x.com", Uuid::new_v4()), "p").await;
        let other = create_test_user(&db, &format!("sites_crud_o_{}@x.com", Uuid::new_v4()), "p").await;

        let s = create(&db, user.id, input("blog")).await.unwrap();
        assert_eq!(
            create(&db, user.id, input("blog")).await.unwrap_err(),
            SiteError::Validation("slug already in use".into())
        );
        assert_eq!(get_owned(&db, other.id, s.id).await.unwrap_err(), SiteError::NotFound);
        assert_eq!(update(&db, other.id, s.id, input("x")).await.unwrap_err(), SiteError::NotFound);

        let u = update(&db, user.id, s.id, SiteInput { name: "New".into(), ..input("blog") })
            .await
            .unwrap();
        assert_eq!(u.name, "New");
        assert_eq!(list(&db, user.id).await.unwrap().len(), 1);
        assert!(list(&db, other.id).await.unwrap().is_empty());

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }

    #[tokio::test]
    async fn test_ensure_default_idempotent() {
        let db = setup_test_db().await;
        let user = create_test_user(&db, &format!("site_def_{}@x.com", Uuid::new_v4()), "p").await;

        let a = ensure_default(&db, user.id).await.unwrap();
        let b = ensure_default(&db, user.id).await.unwrap();

        assert_eq!(a.id, b.id);
        assert_eq!(a.slug, DEFAULT_SITE_SLUG);
        assert_eq!(list(&db, user.id).await.unwrap().len(), 1);

        cleanup_test_user(&db, user.id).await;
    }
}
