//! Site webhooks: CRUD, outbox enqueue (+ debounce/coalesce). Delivery in `worker`.

pub mod guard;
pub mod worker;

use crate::sites::{self, SiteError};
use base64::Engine;
use chrono::{Duration, NaiveDateTime, SecondsFormat, Utc};
use repositories::{
    NewDelivery, SiteModel, WebhookDeliveryModel, WebhookDeliveryRepository, WebhookModel,
    WebhookPatch, WebhookRepository,
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr};
use serde_json::{json, Value};
use reqwest::header::{HeaderName, HeaderValue};
use std::fmt;
use std::sync::OnceLock;
use uuid::Uuid;

pub use repositories::{headers_of, WebhookDeliveryStatus, WebhookHeader};

pub const EVENT_CONTENTS_UPDATED: &str = "contents_updated";
pub const EVENT_PING: &str = "ping";
pub const MAX_HEADERS: usize = 5;
const MAX_HEADER_NAME_LEN: usize = 64;
const MAX_HEADER_VALUE_LEN: usize = 1024;
const MAX_RECENT_DELIVERIES: u64 = 100;
/// Send never delays past first change + this. Also caps env debounce.
const MAX_DEBOUNCE: Duration = Duration::minutes(5);
const RESERVED_HEADERS: [&str; 5] =
    ["content-type", "content-length", "host", "connection", "transfer-encoding"];
const RESERVED_HEADER_PREFIX: &str = "x-soliloquio-";

#[derive(Debug, Clone)]
pub struct WebhookConfig {
    pub debounce: Duration,
    pub allow_private_networks: bool,
}

impl WebhookConfig {
    pub fn from_env() -> Self {
        let debounce = std::env::var("WEBHOOK_DEBOUNCE_SECONDS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v >= 0)
            .unwrap_or(30)
            .min(MAX_DEBOUNCE.num_seconds());
        let allow_private_networks = std::env::var("WEBHOOK_ALLOW_PRIVATE_NETWORKS")
            .unwrap_or_default()
            .eq_ignore_ascii_case("true");
        Self { debounce: Duration::seconds(debounce), allow_private_networks }
    }
}

/// Process-wide config, read from env once.
pub fn config() -> &'static WebhookConfig {
    static CFG: OnceLock<WebhookConfig> = OnceLock::new();
    CFG.get_or_init(WebhookConfig::from_env)
}

#[derive(Debug, PartialEq)]
pub enum WebhookError {
    NotFound,
    Validation(String),
    Db(String),
}

impl fmt::Display for WebhookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebhookError::NotFound => f.write_str("Webhook not found"),
            WebhookError::Validation(m) | WebhookError::Db(m) => f.write_str(m),
        }
    }
}

fn db_err(e: DbErr) -> WebhookError {
    WebhookError::Db(e.to_string())
}

impl From<SiteError> for WebhookError {
    fn from(e: SiteError) -> Self {
        match e {
            SiteError::NotFound => WebhookError::NotFound,
            e => WebhookError::Db(e.to_string()),
        }
    }
}

pub struct WebhookInput {
    pub url: String,
    pub headers: Vec<WebhookHeader>,
}

/// `None` fields kept; `headers` replaces the whole list.
#[derive(Default)]
pub struct WebhookUpdate {
    pub url: Option<String>,
    pub enabled: Option<bool>,
    pub headers: Option<Vec<WebhookHeader>>,
}

fn is_tchar(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

fn validate_url(url: &str) -> Result<String, WebhookError> {
    guard::validate_url(url.trim(), config().allow_private_networks)
        .map(|_| url.trim().to_string())
        .map_err(WebhookError::Validation)
}

pub fn validate_headers(headers: &[WebhookHeader]) -> Result<(), WebhookError> {
    let v = |m: String| Err(WebhookError::Validation(m));
    if headers.len() > MAX_HEADERS {
        return v(format!("at most {MAX_HEADERS} headers"));
    }
    let mut seen = Vec::with_capacity(headers.len());
    for h in headers {
        let lower = h.name.to_ascii_lowercase();
        if h.name.is_empty()
            || h.name.len() > MAX_HEADER_NAME_LEN
            || !h.name.chars().all(is_tchar)
            || HeaderName::from_bytes(h.name.as_bytes()).is_err()
        {
            return v(format!("invalid header name: {}", h.name));
        }
        if RESERVED_HEADERS.contains(&lower.as_str()) || lower.starts_with(RESERVED_HEADER_PREFIX) {
            return v(format!("reserved header name: {}", h.name));
        }
        if seen.contains(&lower) {
            return v(format!("duplicate header name: {}", h.name));
        }
        if h.value.len() > MAX_HEADER_VALUE_LEN {
            return v(format!("header value must be {MAX_HEADER_VALUE_LEN} bytes or fewer"));
        }
        // same rule as send time (HeaderValue)
        if h.value.contains(['\r', '\n', '\0']) || HeaderValue::from_str(&h.value).is_err() {
            return v(format!("invalid header value: {}", h.name));
        }
        seen.push(lower);
    }
    Ok(())
}

/// `whsec_` + base64url(32 random bytes).
pub fn generate_secret() -> String {
    let bytes: [u8; 32] = rand::random();
    format!("whsec_{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// Whether a post write changes the public site. `None` = absent (create/delete).
pub fn affects_public(before_published: Option<bool>, after_published: Option<bool>) -> bool {
    before_published.unwrap_or(false) || after_published.unwrap_or(false)
}

/// GitHub `repository_dispatch` body.
pub fn dispatch_body(event: &str, id: Uuid, at: NaiveDateTime, site: &SiteModel) -> Value {
    json!({
        "event_type": event,
        "client_payload": {
            "id": id,
            "created_at": at.and_utc().to_rfc3339_opts(SecondsFormat::Secs, true),
            "site": { "id": site.id, "slug": site.slug },
        }
    })
}

/// Webhook owned (via its site) by `user_id`.
pub async fn get_owned(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<WebhookModel, WebhookError> {
    let w = WebhookRepository::find_by_id(db, id).await.map_err(db_err)?.ok_or(WebhookError::NotFound)?;
    sites::get_owned(db, user_id, w.site_id).await?;
    Ok(w)
}

pub async fn list(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
) -> Result<Vec<WebhookModel>, WebhookError> {
    sites::get_owned(db, user_id, site_id).await?;
    WebhookRepository::list_by_site(db, site_id).await.map_err(db_err)
}

/// Returns `(webhook, secret)`. Secret shown once.
pub async fn create(
    db: &DatabaseConnection,
    user_id: Uuid,
    site_id: Uuid,
    input: WebhookInput,
) -> Result<(WebhookModel, String), WebhookError> {
    let url = validate_url(&input.url)?;
    validate_headers(&input.headers)?;
    sites::get_owned(db, user_id, site_id).await?;
    let secret = generate_secret();
    let w = WebhookRepository::create(db, site_id, url, secret.clone(), input.headers)
        .await
        .map_err(db_err)?;
    Ok((w, secret))
}

pub async fn update(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
    input: WebhookUpdate,
) -> Result<WebhookModel, WebhookError> {
    let url = input.url.as_deref().map(validate_url).transpose()?;
    if let Some(h) = &input.headers {
        validate_headers(h)?;
    }
    get_owned(db, user_id, id).await?;
    let patch = WebhookPatch { url, enabled: input.enabled, headers: input.headers, secret: None };
    WebhookRepository::update(db, id, patch).await.map_err(db_err)?.ok_or(WebhookError::NotFound)
}

pub async fn delete(db: &DatabaseConnection, user_id: Uuid, id: Uuid) -> Result<Uuid, WebhookError> {
    get_owned(db, user_id, id).await?;
    WebhookRepository::delete(db, id).await.map_err(db_err)?;
    Ok(id)
}

/// Returns `(webhook, new_secret)`.
pub async fn rotate_secret(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(WebhookModel, String), WebhookError> {
    get_owned(db, user_id, id).await?;
    let secret = generate_secret();
    let patch = WebhookPatch { secret: Some(secret.clone()), ..Default::default() };
    let w = WebhookRepository::update(db, id, patch).await.map_err(db_err)?.ok_or(WebhookError::NotFound)?;
    Ok((w, secret))
}

/// Newest first, `limit` capped at 100.
pub async fn recent_deliveries(
    db: &DatabaseConnection,
    user_id: Uuid,
    webhook_id: Uuid,
    limit: u64,
) -> Result<Vec<WebhookDeliveryModel>, WebhookError> {
    get_owned(db, user_id, webhook_id).await?;
    WebhookDeliveryRepository::list_recent(db, webhook_id, limit.min(MAX_RECENT_DELIVERIES))
        .await
        .map_err(db_err)
}

/// Enqueue `ping` for immediate send (no coalesce).
pub async fn send_test(
    db: &DatabaseConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<WebhookDeliveryModel, WebhookError> {
    let w = get_owned(db, user_id, id).await?;
    if !w.enabled {
        return Err(WebhookError::Validation("webhook is disabled".into()));
    }
    let site = sites::get(db, w.site_id).await?.ok_or(WebhookError::NotFound)?;
    let now = Utc::now().naive_utc();
    let did = Uuid::new_v4();
    WebhookDeliveryRepository::enqueue(
        db,
        NewDelivery {
            id: did,
            webhook_id: w.id,
            event_type: EVENT_PING.into(),
            payload: dispatch_body(EVENT_PING, did, now, &site),
            next_attempt_at: now,
            created_at: now,
        },
    )
    .await
    .map_err(db_err)
}

/// Enqueue `contents_updated` for each enabled webhook of `site`, coalescing
/// into an unsent row. Pass the txn of the content write.
pub async fn notify_contents_updated<C: ConnectionTrait>(
    conn: &C,
    site: &SiteModel,
) -> Result<(), WebhookError> {
    let now = Utc::now().naive_utc();
    let due = now + config().debounce;
    // webhook row lock: concurrent writers can't both miss the unsent row and insert twice
    for w in WebhookRepository::list_enabled_by_site_for_update(conn, site.id).await.map_err(db_err)? {
        let existing = WebhookDeliveryRepository::find_unsent_for_update(conn, w.id, EVENT_CONTENTS_UPDATED)
            .await
            .map_err(db_err)?;
        match existing {
            Some(row) => {
                let next = due.min(row.created_at + MAX_DEBOUNCE);
                let body = dispatch_body(EVENT_CONTENTS_UPDATED, row.id, now, site);
                WebhookDeliveryRepository::coalesce(conn, row, body, next).await.map_err(db_err)?;
            }
            None => {
                let id = Uuid::new_v4();
                WebhookDeliveryRepository::enqueue(
                    conn,
                    NewDelivery {
                        id,
                        webhook_id: w.id,
                        event_type: EVENT_CONTENTS_UPDATED.into(),
                        payload: dispatch_body(EVENT_CONTENTS_UPDATED, id, now, site),
                        next_attempt_at: due,
                        created_at: now,
                    },
                )
                .await
                .map_err(db_err)?;
            }
        }
    }
    Ok(())
}

/// [`notify_contents_updated`] by site id; no-op if site missing.
pub async fn notify_site<C: ConnectionTrait>(conn: &C, site_id: Uuid) -> Result<(), WebhookError> {
    match sites::get(conn, site_id).await? {
        Some(site) => notify_contents_updated(conn, &site).await,
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{cleanup_user_with_posts, create_test_user, setup_test_db};
    use sea_orm::{ActiveModelTrait, ActiveValue, IntoActiveModel};

    fn h(name: &str, value: &str) -> WebhookHeader {
        WebhookHeader { name: name.into(), value: value.into() }
    }

    #[test]
    fn test_affects_public_table() {
        // (before, after, fires)
        let rows = [
            (None, Some(true), true),
            (None, Some(false), false),
            (Some(false), Some(true), true),
            (Some(true), Some(true), true),
            (Some(true), Some(false), true),
            (Some(false), Some(false), false),
            (Some(true), None, true),
            (Some(false), None, false),
        ];
        for (b, a, want) in rows {
            assert_eq!(affects_public(b, a), want, "{b:?} -> {a:?}");
        }
    }

    #[test]
    fn test_validate_headers() {
        let ok = vec![
            h("Authorization", "Bearer x"),
            h("Accept", "application/vnd.github+json"),
            h("X-GitHub-Api-Version", "2022-11-28"),
            h("User-Agent", "me"),
        ];
        assert!(validate_headers(&ok).is_ok());
        assert!(validate_headers(&[]).is_ok());

        let six: Vec<_> = (0..6).map(|i| h(&format!("X-H{i}"), "v")).collect();
        let bad: Vec<Vec<WebhookHeader>> = vec![
            six,
            vec![h("Content-Type", "x")],
            vec![h("host", "x")],
            vec![h("X-Soliloquio-Event", "x")],
            vec![h("X-A", "1"), h("x-a", "2")],
            vec![h("X-A", "a\r\nX-B: b")],
            vec![h("X-A", "a\0")],
            vec![h("X A", "v")],
            vec![h("", "v")],
            vec![h("X-A:", "v")],
            vec![h(&"a".repeat(65), "v")],
            vec![h("X-A", &"a".repeat(1025))],
            vec![h("X-A", "a\x01")],
            vec![h("X-A", "a\x7f")],
        ];
        for hs in bad {
            assert!(matches!(validate_headers(&hs), Err(WebhookError::Validation(_))), "{hs:?}");
        }
        assert!(validate_headers(&[h(&"a".repeat(64), &"a".repeat(1024))]).is_ok());
    }

    #[test]
    fn test_generate_secret() {
        let a = generate_secret();
        assert!(a.starts_with("whsec_"));
        assert_eq!(a.len(), "whsec_".len() + 43);
        assert_ne!(a, generate_secret());
    }

    fn site(slug: &str) -> SiteModel {
        let now = Utc::now().naive_utc();
        SiteModel {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            name: "n".into(),
            slug: slug.into(),
            site_title: None,
            display_name: None,
            bio: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn test_dispatch_body_shape() {
        let s = site("blog");
        let id = Uuid::new_v4();
        let at = chrono::DateTime::parse_from_rfc3339("2026-11-21T12:00:00Z").unwrap().naive_utc();
        let b = dispatch_body(EVENT_CONTENTS_UPDATED, id, at, &s);
        assert_eq!(b["event_type"], "contents_updated");
        let cp = b["client_payload"].as_object().unwrap();
        assert!(cp.len() <= 10, "GitHub limit");
        assert_eq!(cp["id"], id.to_string());
        assert_eq!(cp["created_at"], "2026-11-21T12:00:00Z");
        assert_eq!(cp["site"]["slug"], "blog");
        assert_eq!(cp["site"]["id"], s.id.to_string());
        assert_eq!(dispatch_body(EVENT_PING, id, at, &s)["event_type"], "ping");
    }

    async fn setup(prefix: &str) -> (DatabaseConnection, Uuid, SiteModel) {
        let db = setup_test_db().await;
        let user = create_test_user(&db, &format!("{prefix}_{}@x.com", Uuid::new_v4()), "p").await;
        let site = sites::ensure_default(&db, user.id).await.unwrap();
        (db, user.id, site)
    }

    fn input() -> WebhookInput {
        WebhookInput { url: "https://api.example.com/hook".into(), headers: vec![h("Authorization", "t")] }
    }

    #[tokio::test]
    async fn test_crud_and_ownership() {
        let (db, uid, site) = setup("wh_crud").await;
        let other = create_test_user(&db, &format!("wh_crud_o_{}@x.com", Uuid::new_v4()), "p").await;

        let (w, secret) = create(&db, uid, site.id, input()).await.unwrap();
        assert_eq!(w.secret, secret);
        assert_eq!(create(&db, other.id, site.id, input()).await.unwrap_err(), WebhookError::NotFound);
        assert!(matches!(
            create(&db, uid, site.id, WebhookInput { url: "ftp://x.example".into(), headers: vec![] }).await,
            Err(WebhookError::Validation(_))
        ));

        assert_eq!(get_owned(&db, other.id, w.id).await.unwrap_err(), WebhookError::NotFound);
        assert_eq!(list(&db, other.id, site.id).await.unwrap_err(), WebhookError::NotFound);
        assert_eq!(list(&db, uid, site.id).await.unwrap().len(), 1);

        let w2 = update(&db, uid, w.id, WebhookUpdate { enabled: Some(false), ..Default::default() })
            .await
            .unwrap();
        assert!(!w2.enabled);
        assert_eq!(headers_of(&w2), vec![h("Authorization", "t")]);
        assert_eq!(
            update(&db, other.id, w.id, WebhookUpdate::default()).await.unwrap_err(),
            WebhookError::NotFound
        );

        let (w3, s2) = rotate_secret(&db, uid, w.id).await.unwrap();
        assert_ne!(s2, secret);
        assert_eq!(w3.secret, s2);

        assert!(matches!(send_test(&db, uid, w.id).await, Err(WebhookError::Validation(_))), "disabled");
        update(&db, uid, w.id, WebhookUpdate { enabled: Some(true), ..Default::default() }).await.unwrap();
        let ping = send_test(&db, uid, w.id).await.unwrap();
        assert_eq!(recent_deliveries(&db, other.id, w.id, 10).await.unwrap_err(), WebhookError::NotFound);
        assert_eq!(ping.event_type, EVENT_PING);
        assert_eq!(ping.payload["client_payload"]["id"], ping.id.to_string());

        assert_eq!(delete(&db, other.id, w.id).await.unwrap_err(), WebhookError::NotFound);
        delete(&db, uid, w.id).await.unwrap();
        assert_eq!(get_owned(&db, uid, w.id).await.unwrap_err(), WebhookError::NotFound);

        cleanup_user_with_posts(&db, uid).await;
        cleanup_user_with_posts(&db, other.id).await;
    }

    async fn contents_rows(db: &DatabaseConnection, wid: Uuid) -> Vec<WebhookDeliveryModel> {
        WebhookDeliveryRepository::list_recent(db, wid, 100)
            .await
            .unwrap()
            .into_iter()
            .filter(|d| d.event_type == EVENT_CONTENTS_UPDATED)
            .collect()
    }

    #[tokio::test]
    async fn test_notify_coalesces_per_webhook() {
        let (db, uid, site) = setup("wh_coalesce").await;
        let (a, _) = create(&db, uid, site.id, input()).await.unwrap();
        let (b, _) = create(&db, uid, site.id, input()).await.unwrap();
        let (off, _) = create(&db, uid, site.id, input()).await.unwrap();
        update(&db, uid, off.id, WebhookUpdate { enabled: Some(false), ..Default::default() }).await.unwrap();
        send_test(&db, uid, a.id).await.unwrap();

        for _ in 0..3 {
            notify_contents_updated(&db, &site).await.unwrap();
        }

        assert_eq!(contents_rows(&db, a.id).await.len(), 1);
        assert_eq!(contents_rows(&db, b.id).await.len(), 1);
        assert!(contents_rows(&db, off.id).await.is_empty());
        // ping untouched, not merged
        let pings: Vec<_> =
            recent_deliveries(&db, uid, a.id, 100).await.unwrap().into_iter().filter(|d| d.event_type == EVENT_PING).collect();
        assert_eq!(pings.len(), 1);

        cleanup_user_with_posts(&db, uid).await;
    }

    #[tokio::test]
    async fn test_notify_caps_debounce_and_skips_attempted() {
        let (db, uid, site) = setup("wh_cap").await;
        let (w, _) = create(&db, uid, site.id, input()).await.unwrap();
        notify_contents_updated(&db, &site).await.unwrap();
        let row = contents_rows(&db, w.id).await.remove(0);
        let first_payload = row.payload.clone();

        // first change long ago → next capped at created_at + 5min
        let old = Utc::now().naive_utc() - Duration::minutes(10);
        let mut am = row.clone().into_active_model();
        am.created_at = ActiveValue::set(old);
        am.update(&db).await.unwrap();
        notify_contents_updated(&db, &site).await.unwrap();
        let rows = contents_rows(&db, w.id).await;
        assert_eq!(rows.len(), 1);
        assert!((rows[0].next_attempt_at - (old + MAX_DEBOUNCE)).num_milliseconds().abs() < 1); // pg µs
        assert_eq!(rows[0].payload["client_payload"]["id"], first_payload["client_payload"]["id"]);

        // in-flight (attempts > 0) → new row
        let mut am = rows[0].clone().into_active_model();
        am.attempts = ActiveValue::set(1);
        am.update(&db).await.unwrap();
        notify_contents_updated(&db, &site).await.unwrap();
        assert_eq!(contents_rows(&db, w.id).await.len(), 2);

        cleanup_user_with_posts(&db, uid).await;
    }

    /// Count + delete `contents_updated` rows, so each step is checked alone.
    async fn take(db: &DatabaseConnection, wid: Uuid) -> usize {
        use models::webhook_deliveries::{Column, Entity};
        use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
        let n = contents_rows(db, wid).await.len();
        Entity::delete_many()
            .filter(Column::WebhookId.eq(wid))
            .filter(Column::EventType.eq(EVENT_CONTENTS_UPDATED))
            .exec(db)
            .await
            .unwrap();
        n
    }

    fn post(published: bool, slug: &str) -> crate::posts::PostInput {
        crate::posts::PostInput {
            title: "t".into(),
            content: "c".into(),
            is_published: Some(published),
            description: None,
            slug: Some(slug.into()),
            cover_image: None,
            tag_names: None,
        }
    }

    #[tokio::test]
    async fn test_fires_on_public_changes_only() {
        use crate::{posts, tags};
        let (db, uid, site) = setup("wh_fire").await;
        let mut am = repositories::UserRepository::find_by_id(&db, uid).await.unwrap().unwrap().into_active_model();
        am.email_verified_at = ActiveValue::set(Some(Utc::now().naive_utc()));
        let user = am.update(&db).await.unwrap();
        let (w, _) = create(&db, uid, site.id, input()).await.unwrap();

        let p = posts::create(&db, &user, site.id, post(false, "a")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 0, "create draft");
        posts::update(&db, &user, p.id, post(false, "a")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 0, "draft -> draft");
        posts::update(&db, &user, p.id, post(true, "a")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "draft -> published");
        posts::update(&db, &user, p.id, post(true, "a")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "published -> published");
        posts::update(&db, &user, p.id, post(false, "a")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "published -> draft");
        posts::delete(&db, &user, p.id).await.unwrap();
        assert_eq!(take(&db, w.id).await, 0, "delete draft");

        let p = posts::create(&db, &user, site.id, post(true, "b")).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "create published");
        let q = posts::create(&db, &user, site.id, post(true, "c")).await.unwrap();
        take(&db, w.id).await;
        // failed write → txn rolled back, nothing queued
        assert!(posts::update(&db, &user, q.id, post(true, "b")).await.is_err());
        assert_eq!(take(&db, w.id).await, 0, "failed update");
        posts::delete(&db, &user, p.id).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "delete published");

        let s = sites::SiteInput {
            name: site.name.clone(),
            slug: site.slug.clone(),
            site_title: None,
            display_name: None,
            bio: None,
        };
        sites::update(&db, uid, site.id, s).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "updateSite");

        let t = tags::create(&db, uid, site.id, "Rust").await.unwrap();
        assert_eq!(take(&db, w.id).await, 0, "create tag");
        tags::rename(&db, uid, t.id, "Rust Lang").await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "rename tag");
        tags::delete(&db, uid, t.id).await.unwrap();
        assert_eq!(take(&db, w.id).await, 1, "delete tag");

        cleanup_user_with_posts(&db, uid).await;
    }
}
