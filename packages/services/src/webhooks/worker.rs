//! Background delivery: claim due outbox rows, POST, record result.

use super::{guard, headers_of, WebhookConfig};
use chrono::{Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use repositories::{WebhookDeliveryModel, WebhookDeliveryRepository, WebhookModel, WebhookRepository};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, USER_AGENT};
use sea_orm::{DatabaseConnection, DbErr};
use sha2::Sha256;
use std::collections::HashMap;
use std::net::SocketAddr;
use url::{Host, Url};

pub const USER_AGENT_VALUE: &str = "Soliloquio-Webhook/1";
pub const MAX_ATTEMPTS: i32 = 6;
/// Wait after failed attempt n (1-based).
const BACKOFF_SECS: [i64; 5] = [30, 120, 600, 3600, 21600];
const SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// DNS not covered by SEND_TIMEOUT; keep send well under LEASE.
const DNS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Claimed row reclaimable after this (worker crash).
const LEASE: Duration = Duration::seconds(60);
const BATCH: u64 = 50;
const POLL: std::time::Duration = std::time::Duration::from_secs(5);
const PURGE_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);
const RETENTION: Duration = Duration::days(30);
const BODY_MAX: usize = 1024;

/// `t=<unix>,v1=<hex(HMAC-SHA256(secret, "{t}.{body}"))>`
pub fn sign(secret: &str, ts: i64, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac any key len");
    mac.update(format!("{ts}.{body}").as_bytes());
    format!("t={ts},v1={}", hex::encode(mac.finalize().into_bytes()))
}

/// Delay before retry after `attempts` tries; `None` = give up.
pub fn next_backoff(attempts: i32) -> Option<Duration> {
    if attempts >= MAX_ATTEMPTS {
        return None;
    }
    let i = (attempts.max(1) - 1) as usize;
    Some(Duration::seconds(BACKOFF_SECS[i.min(BACKOFF_SECS.len() - 1)]))
}

/// Domain → `(domain, pinned addr)` after IP check. IP literal → checked, `None`.
async fn resolve_pinned(url: &Url, allow_private: bool) -> Result<Option<(String, SocketAddr)>, String> {
    let port = url.port_or_known_default().ok_or("url has no port")?;
    let check = |ip| allow_private || guard::is_public_ip(ip);
    match url.host() {
        Some(Host::Ipv4(ip)) if check(ip.into()) => Ok(None),
        Some(Host::Ipv6(ip)) if check(ip.into()) => Ok(None),
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => Err("destination is a private address".into()),
        Some(Host::Domain(d)) => {
            let addrs: Vec<SocketAddr> = tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host((d, port)))
                .await
                .map_err(|_| "dns: timeout")?
                .map_err(|e| format!("dns: {e}"))?
                .collect();
            let first = *addrs.first().ok_or("dns: no address")?;
            // any private answer → reject (rebinding mix)
            if addrs.iter().any(|a| !check(a.ip())) {
                return Err("destination resolves to a private address".into());
            }
            Ok(Some((d.to_string(), first)))
        }
        None => Err("url has no host".into()),
    }
}

fn build_headers(w: &WebhookModel, d: &WebhookDeliveryModel, body: &str) -> Result<HeaderMap, String> {
    let mut h = HeaderMap::new();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    h.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    // custom may override UA; reserved names rejected at save
    for c in headers_of(w) {
        let name = HeaderName::from_bytes(c.name.as_bytes()).map_err(|e| e.to_string())?;
        let value = HeaderValue::from_str(&c.value).map_err(|e| e.to_string())?;
        h.insert(name, value);
    }
    let sig = sign(&w.secret, Utc::now().timestamp(), body);
    let x = |n: &'static str, v: &str| -> Result<_, String> {
        Ok((HeaderName::from_static(n), HeaderValue::from_str(v).map_err(|e| e.to_string())?))
    };
    for (n, v) in [
        x("x-soliloquio-event", &d.event_type)?,
        x("x-soliloquio-delivery", &d.id.to_string())?,
        x("x-soliloquio-signature", &sig)?,
    ] {
        h.insert(n, v);
    }
    Ok(h)
}

/// `Ok(status)` on 2xx, else `Err((status?, error))`.
async fn send(
    cfg: &WebhookConfig,
    w: &WebhookModel,
    d: &WebhookDeliveryModel,
) -> Result<i32, (Option<i32>, String)> {
    let fail = |e: String| (None, e);
    let url = guard::validate_url(&w.url, cfg.allow_private_networks).map_err(fail)?;
    let body = serde_json::to_string(&d.payload).map_err(|e| fail(e.to_string()))?;
    let headers = build_headers(w, d, &body).map_err(fail)?;

    let pinned = resolve_pinned(&url, cfg.allow_private_networks).await.map_err(fail)?;
    let mut b = reqwest::Client::builder()
        .no_proxy() // proxy would resolve DNS itself → bypass pin
        .redirect(reqwest::redirect::Policy::none())
        .timeout(SEND_TIMEOUT);
    if let Some((domain, addr)) = pinned {
        b = b.resolve(&domain, addr);
    }
    let client = b.build().map_err(|e| fail(e.to_string()))?;
    let mut resp = client
        .post(url)
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(|e| fail(if e.is_timeout() { "timeout".into() } else { e.to_string() }))?;

    let status = resp.status();
    let code = status.as_u16() as i32;
    if status.is_success() {
        return Ok(code);
    }
    let mut buf = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        buf.extend_from_slice(&chunk);
        if buf.len() >= BODY_MAX {
            break;
        }
    }
    buf.truncate(BODY_MAX);
    Err((Some(code), format!("HTTP {code}: {}", String::from_utf8_lossy(&buf))))
}

/// Send one claimed row (`attempts` already bumped) and record outcome.
pub async fn deliver(
    db: &DatabaseConnection,
    cfg: &WebhookConfig,
    d: WebhookDeliveryModel,
    w: Option<WebhookModel>,
) -> Result<(), DbErr> {
    // webhook deleted → row cascaded away
    let Some(w) = w else { return Ok(()) };
    if !w.enabled {
        WebhookDeliveryRepository::mark_failed(db, d.id, None, "webhook disabled".into()).await?;
        return Ok(());
    }
    match send(cfg, &w, &d).await {
        Ok(code) => {
            WebhookDeliveryRepository::mark_succeeded(db, d.id, code, None).await?;
        }
        Err((code, err)) => {
            tracing::warn!(delivery = %d.id, webhook = %w.id, attempts = d.attempts, error = %err, "webhook delivery failed");
            match next_backoff(d.attempts) {
                Some(wait) => {
                    let next = Utc::now().naive_utc() + wait;
                    WebhookDeliveryRepository::mark_retry(db, d.id, code, err, next).await?;
                }
                None => {
                    WebhookDeliveryRepository::mark_failed(db, d.id, code, err).await?;
                }
            }
        }
    }
    Ok(())
}

/// Claim due rows and send them concurrently. Returns rows claimed.
pub async fn process_due(db: &DatabaseConnection, cfg: &WebhookConfig) -> Result<usize, DbErr> {
    let now = Utc::now().naive_utc();
    let claimed = WebhookDeliveryRepository::claim_due(db, now, now + LEASE, BATCH).await?;
    if claimed.is_empty() {
        return Ok(0);
    }
    let ids = claimed.iter().map(|d| d.webhook_id).collect();
    let hooks: HashMap<_, _> =
        WebhookRepository::find_by_ids(db, ids).await?.into_iter().map(|w| (w.id, w)).collect();
    let n = claimed.len();
    let mut set = tokio::task::JoinSet::new();
    for d in claimed {
        let (db, cfg) = (db.clone(), cfg.clone());
        let w = hooks.get(&d.webhook_id).cloned();
        set.spawn(async move { deliver(&db, &cfg, d, w).await });
    }
    while let Some(r) = set.join_next().await {
        match r {
            Ok(Err(e)) => tracing::error!(error = %e, "webhook delivery record failed"),
            Err(e) => tracing::error!(error = %e, "webhook delivery task failed"),
            Ok(Ok(())) => {}
        }
    }
    Ok(n)
}

/// Poll forever. Spawn once at startup.
pub async fn run(db: DatabaseConnection, cfg: WebhookConfig) {
    tracing::info!(debounce_secs = cfg.debounce.num_seconds(), "webhook worker started");
    let mut tick = tokio::time::interval(POLL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut last_purge: Option<std::time::Instant> = None;
    loop {
        tick.tick().await;
        if let Err(e) = process_due(&db, &cfg).await {
            tracing::error!(error = %e, "webhook worker poll failed");
        }
        if last_purge.is_none_or(|t| t.elapsed() >= PURGE_EVERY) {
            let before = Utc::now().naive_utc() - RETENTION;
            match WebhookDeliveryRepository::purge_older_than(&db, before).await {
                Ok(n) if n > 0 => tracing::info!(deleted = n, "webhook deliveries purged"),
                Ok(_) => {}
                Err(e) => tracing::error!(error = %e, "webhook purge failed"),
            }
            last_purge = Some(std::time::Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{cleanup_user_with_posts, create_test_user, setup_test_db};
    use crate::webhooks::{dispatch_body, WebhookDeliveryStatus, WebhookHeader, EVENT_CONTENTS_UPDATED};
    use repositories::NewDelivery;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use uuid::Uuid;

    #[test]
    fn test_sign_fixed_vector() {
        assert_eq!(
            sign("whsec_test", 1_700_000_000, r#"{"a":1}"#),
            "t=1700000000,v1=38877139021993b830af32feea6e18a8da83eb2f6e49ee50bd9e4cf4ca4d3789"
        );
    }

    #[test]
    fn test_next_backoff() {
        let s: Vec<_> = (1..=6).map(|a| next_backoff(a).map(|d| d.num_seconds())).collect();
        assert_eq!(s, vec![Some(30), Some(120), Some(600), Some(3600), Some(21600), None]);
    }

    /// One-shot HTTP server; returns `(url, request text)`.
    async fn serve_once(status: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}/hook", l.local_addr().unwrap().port());
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            loop {
                let n = s.read(&mut tmp).await.unwrap();
                buf.extend_from_slice(&tmp[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text[..end]
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length: ").map(|v| v.trim().parse::<usize>().unwrap()))
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len || n == 0 {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let body = "nope";
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nLocation: http://127.0.0.1:9/elsewhere\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&buf).to_string()
        });
        (url, h)
    }

    fn cfg(allow_private: bool) -> WebhookConfig {
        WebhookConfig { debounce: Duration::seconds(30), allow_private_networks: allow_private }
    }

    /// Webhook + one claimed (attempts = n) row.
    async fn fixture(
        db: &DatabaseConnection,
        url: &str,
        attempts: i32,
    ) -> (Uuid, WebhookModel, WebhookDeliveryModel) {
        let user = create_test_user(db, &format!("wh_worker_{}@x.com", Uuid::new_v4()), "p").await;
        let site = crate::sites::ensure_default(db, user.id).await.unwrap();
        let headers = vec![
            WebhookHeader { name: "Authorization".into(), value: "Bearer tok".into() },
            WebhookHeader { name: "User-Agent".into(), value: "custom-ua".into() },
        ];
        let w = WebhookRepository::create(db, site.id, url.into(), "whsec_test".into(), headers).await.unwrap();
        let now = Utc::now().naive_utc();
        let id = Uuid::new_v4();
        let mut d = WebhookDeliveryRepository::enqueue(
            db,
            NewDelivery {
                id,
                webhook_id: w.id,
                event_type: EVENT_CONTENTS_UPDATED.into(),
                payload: dispatch_body(EVENT_CONTENTS_UPDATED, id, now, &site),
                next_attempt_at: now + Duration::hours(1), // keep out of claim_due
                created_at: now,
            },
        )
        .await
        .unwrap();
        d.attempts = attempts;
        (user.id, w, d)
    }

    async fn reload(db: &DatabaseConnection, wid: Uuid) -> WebhookDeliveryModel {
        WebhookDeliveryRepository::list_recent(db, wid, 1).await.unwrap().remove(0)
    }

    #[tokio::test]
    async fn test_deliver_success_sends_signed_request() {
        let db = setup_test_db().await;
        let (url, server) = serve_once("200 OK").await;
        let (uid, w, d) = fixture(&db, &url, 1).await;

        deliver(&db, &cfg(true), d.clone(), Some(w.clone())).await.unwrap();
        let req = server.await.unwrap();
        let lower = req.to_ascii_lowercase();

        let row = reload(&db, w.id).await;
        assert_eq!(row.status, WebhookDeliveryStatus::Succeeded);
        assert_eq!(row.last_status_code, Some(200));
        assert!(row.delivered_at.is_some());

        assert!(req.starts_with("POST /hook "));
        assert!(lower.contains("content-type: application/json"));
        assert!(lower.contains("user-agent: custom-ua"), "custom UA overrides");
        assert!(lower.contains("authorization: bearer tok"));
        assert!(lower.contains("x-soliloquio-event: contents_updated"));
        assert!(lower.contains(&format!("x-soliloquio-delivery: {}", d.id)));

        let body = &req[req.find("\r\n\r\n").unwrap() + 4..];
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(v["event_type"], "contents_updated");
        assert_eq!(v["client_payload"]["id"], d.id.to_string());
        let sig = lower.lines().find_map(|l| l.strip_prefix("x-soliloquio-signature: ")).unwrap().trim();
        let ts: i64 = sig.strip_prefix("t=").unwrap().split(',').next().unwrap().parse().unwrap();
        assert_eq!(sig, sign("whsec_test", ts, body));

        cleanup_user_with_posts(&db, uid).await;
    }

    #[tokio::test]
    async fn test_deliver_failure_backs_off_then_fails() {
        let db = setup_test_db().await;
        let (url, server) = serve_once("500 Internal Server Error").await;
        let (uid, w, d) = fixture(&db, &url, 1).await;
        deliver(&db, &cfg(true), d, Some(w.clone())).await.unwrap();
        server.await.unwrap();
        let row = reload(&db, w.id).await;
        assert_eq!(row.status, WebhookDeliveryStatus::Pending);
        assert_eq!(row.last_status_code, Some(500));
        assert!(row.last_error.as_deref().unwrap().contains("nope"));
        let wait = (row.next_attempt_at - Utc::now().naive_utc()).num_seconds();
        assert!((25..=30).contains(&wait), "{wait}");
        cleanup_user_with_posts(&db, uid).await;

        let (url, server) = serve_once("500 Internal Server Error").await;
        let (uid, w, d) = fixture(&db, &url, MAX_ATTEMPTS).await;
        deliver(&db, &cfg(true), d, Some(w.clone())).await.unwrap();
        server.await.unwrap();
        assert_eq!(reload(&db, w.id).await.status, WebhookDeliveryStatus::Failed);
        cleanup_user_with_posts(&db, uid).await;
    }

    #[tokio::test]
    async fn test_deliver_does_not_follow_redirect() {
        let db = setup_test_db().await;
        let (url, server) = serve_once("302 Found").await;
        let (uid, w, d) = fixture(&db, &url, 1).await;
        deliver(&db, &cfg(true), d, Some(w.clone())).await.unwrap();
        server.await.unwrap();
        let row = reload(&db, w.id).await;
        assert_eq!(row.status, WebhookDeliveryStatus::Pending);
        assert_eq!(row.last_status_code, Some(302));
        cleanup_user_with_posts(&db, uid).await;
    }

    #[tokio::test]
    async fn test_deliver_blocks_private_and_disabled() {
        let db = setup_test_db().await;
        // private dest blocked before connecting (http rejected too)
        let (uid, w, d) = fixture(&db, "https://127.0.0.1:9/hook", 1).await;
        deliver(&db, &cfg(false), d, Some(w.clone())).await.unwrap();
        let row = reload(&db, w.id).await;
        assert_eq!(row.last_status_code, None);
        assert!(row.last_error.unwrap().contains("private"));
        cleanup_user_with_posts(&db, uid).await;

        let (uid, mut w, d) = fixture(&db, "https://127.0.0.1:9/hook", 1).await;
        w.enabled = false;
        deliver(&db, &cfg(true), d, Some(w.clone())).await.unwrap();
        assert_eq!(reload(&db, w.id).await.status, WebhookDeliveryStatus::Failed);
        cleanup_user_with_posts(&db, uid).await;
    }

    #[tokio::test]
    async fn test_resolve_pinned_rejects_private_dns() {
        let url = Url::parse("https://localhost/hook").unwrap();
        assert!(resolve_pinned(&url, false).await.is_err());
        assert!(resolve_pinned(&url, true).await.unwrap().is_some());
        let url = Url::parse("https://[::1]/hook").unwrap();
        assert!(resolve_pinned(&url, false).await.is_err());
    }
}
