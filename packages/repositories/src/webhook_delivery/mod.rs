use chrono::NaiveDateTime;
use data_access_objects::WebhookDeliveryDao;
use models::webhook_deliveries::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub use models::sea_orm_active_enums::WebhookDeliveryStatus;
pub use models::webhook_deliveries::Model as WebhookDeliveryModel;

pub struct NewDelivery {
    pub id: Uuid,
    pub webhook_id: Uuid,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub next_attempt_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
}

/// Max stored error text, chars.
const ERROR_MAX: usize = 1024;

fn truncate(s: String) -> String {
    if s.chars().count() <= ERROR_MAX {
        s
    } else {
        s.chars().take(ERROR_MAX).collect()
    }
}

pub struct WebhookDeliveryRepository;

impl WebhookDeliveryRepository {
    pub async fn enqueue<C: ConnectionTrait>(conn: &C, d: NewDelivery) -> Result<Model, DbErr> {
        let am = ActiveModel {
            id: ActiveValue::set(d.id),
            webhook_id: ActiveValue::set(d.webhook_id),
            event_type: ActiveValue::set(d.event_type),
            payload: ActiveValue::set(d.payload),
            status: ActiveValue::set(WebhookDeliveryStatus::Pending),
            attempts: ActiveValue::set(0),
            next_attempt_at: ActiveValue::set(d.next_attempt_at),
            created_at: ActiveValue::set(d.created_at),
            ..Default::default()
        };
        WebhookDeliveryDao::insert(conn, am).await
    }

    /// Unsent row to coalesce into, locked until txn end.
    pub async fn find_unsent_for_update<C: ConnectionTrait>(
        conn: &C,
        webhook_id: Uuid,
        event_type: &str,
    ) -> Result<Option<Model>, DbErr> {
        WebhookDeliveryDao::find_unsent_for_update(conn, webhook_id, event_type).await
    }

    pub async fn coalesce<C: ConnectionTrait>(
        conn: &C,
        existing: Model,
        payload: serde_json::Value,
        next_attempt_at: NaiveDateTime,
    ) -> Result<Model, DbErr> {
        let mut am = existing.into_active_model();
        am.payload = ActiveValue::set(payload);
        am.next_attempt_at = ActiveValue::set(next_attempt_at);
        WebhookDeliveryDao::update(conn, am).await
    }

    /// See [`WebhookDeliveryDao::claim_due`].
    pub async fn claim_due<C: ConnectionTrait>(
        conn: &C,
        now: NaiveDateTime,
        lease_until: NaiveDateTime,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        WebhookDeliveryDao::claim_due(conn, now, lease_until, limit).await
    }

    async fn record<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        f: impl FnOnce(&mut ActiveModel),
    ) -> Result<Option<Model>, DbErr> {
        let Some(m) = WebhookDeliveryDao::find_by_id(conn, id).await? else {
            return Ok(None);
        };
        let mut am = m.into_active_model();
        f(&mut am);
        WebhookDeliveryDao::update(conn, am).await.map(Some)
    }

    pub async fn mark_succeeded<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        status_code: i32,
        body: Option<String>,
    ) -> Result<Option<Model>, DbErr> {
        Self::record(conn, id, |am| {
            am.status = ActiveValue::set(WebhookDeliveryStatus::Succeeded);
            am.last_status_code = ActiveValue::set(Some(status_code));
            am.last_error = ActiveValue::set(body.map(truncate));
            am.delivered_at = ActiveValue::set(Some(chrono::Utc::now().naive_utc()));
        })
        .await
    }

    pub async fn mark_retry<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        status_code: Option<i32>,
        error: String,
        next_attempt_at: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Self::record(conn, id, |am| {
            am.last_status_code = ActiveValue::set(status_code);
            am.last_error = ActiveValue::set(Some(truncate(error)));
            am.next_attempt_at = ActiveValue::set(next_attempt_at);
        })
        .await
    }

    pub async fn mark_failed<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        status_code: Option<i32>,
        error: String,
    ) -> Result<Option<Model>, DbErr> {
        Self::record(conn, id, |am| {
            am.status = ActiveValue::set(WebhookDeliveryStatus::Failed);
            am.last_status_code = ActiveValue::set(status_code);
            am.last_error = ActiveValue::set(Some(truncate(error)));
        })
        .await
    }

    /// Newest first.
    pub async fn list_recent<C: ConnectionTrait>(
        conn: &C,
        webhook_id: Uuid,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        WebhookDeliveryDao::list_recent(conn, webhook_id, limit).await
    }

    /// Returns rows deleted.
    pub async fn purge_older_than<C: ConnectionTrait>(
        conn: &C,
        before: NaiveDateTime,
    ) -> Result<u64, DbErr> {
        WebhookDeliveryDao::delete_created_before(conn, before).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;
    use crate::WebhookRepository;
    use chrono::{Duration, Utc};

    async fn webhook(db: &DatabaseConnection, prefix: &str) -> (Uuid, String) {
        let (user, email) = create_test_user(db, prefix).await;
        let site_id = default_site_id(db, user.id).await;
        let w = WebhookRepository::create(db, site_id, "https://x.example".into(), "s".into(), vec![])
            .await
            .unwrap();
        (w.id, email)
    }

    fn new(webhook_id: Uuid, event: &str, next: NaiveDateTime) -> NewDelivery {
        NewDelivery {
            id: Uuid::new_v4(),
            webhook_id,
            event_type: event.into(),
            payload: serde_json::json!({}),
            next_attempt_at: next,
            created_at: Utc::now().naive_utc(),
        }
    }

    #[tokio::test]
    async fn test_find_unsent_skips_attempted_and_other_events() {
        let db = setup_test_db().await;
        let (wid, email) = webhook(&db, "whd_unsent").await;
        let far = Utc::now().naive_utc() + Duration::hours(1);

        WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", far)).await.unwrap();
        assert!(WebhookDeliveryRepository::find_unsent_for_update(&db, wid, "contents_updated")
            .await
            .unwrap()
            .is_none());

        let d = WebhookDeliveryRepository::enqueue(&db, new(wid, "contents_updated", far)).await.unwrap();
        let found = WebhookDeliveryRepository::find_unsent_for_update(&db, wid, "contents_updated")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.id, d.id);

        let mut am = found.into_active_model();
        am.attempts = ActiveValue::set(1);
        am.update(&db).await.unwrap();
        assert!(WebhookDeliveryRepository::find_unsent_for_update(&db, wid, "contents_updated")
            .await
            .unwrap()
            .is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_claim_due_only_due_and_bumps_attempts() {
        let db = setup_test_db().await;
        let (wid, email) = webhook(&db, "whd_claim").await;
        let now = Utc::now().naive_utc();
        let due = WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", now - Duration::days(400)))
            .await
            .unwrap();
        let later = WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", now + Duration::hours(1)))
            .await
            .unwrap();

        let lease = now + Duration::minutes(2);
        let claimed = WebhookDeliveryRepository::claim_due(&db, now, lease, 10_000).await.unwrap();
        let mine = claimed.iter().find(|d| d.id == due.id).expect("due row claimed");
        assert_eq!(mine.attempts, 1);
        assert!((mine.next_attempt_at - lease).num_milliseconds().abs() < 1); // pg µs precision
        assert!(claimed.iter().all(|d| d.id != later.id));

        // leased → not re-claimed
        let again = WebhookDeliveryRepository::claim_due(&db, now, lease, 10_000).await.unwrap();
        assert!(again.iter().all(|d| d.id != due.id));

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_mark_and_list_recent() {
        let db = setup_test_db().await;
        let (wid, email) = webhook(&db, "whd_mark").await;
        let far = Utc::now().naive_utc() + Duration::hours(1);
        let a = WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", far)).await.unwrap();
        let b = WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", far)).await.unwrap();

        let a = WebhookDeliveryRepository::mark_succeeded(&db, a.id, 204, None).await.unwrap().unwrap();
        assert_eq!(a.status, WebhookDeliveryStatus::Succeeded);
        assert_eq!(a.last_status_code, Some(204));
        assert!(a.delivered_at.is_some());

        let b = WebhookDeliveryRepository::mark_retry(&db, b.id, Some(500), "x".repeat(2000), far)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(b.status, WebhookDeliveryStatus::Pending);
        assert_eq!(b.last_error.unwrap().chars().count(), ERROR_MAX);

        let b = WebhookDeliveryRepository::mark_failed(&db, b.id, None, "timeout".into()).await.unwrap().unwrap();
        assert_eq!(b.status, WebhookDeliveryStatus::Failed);
        assert_eq!(b.last_status_code, None);

        let recent = WebhookDeliveryRepository::list_recent(&db, wid, 1).await.unwrap();
        assert_eq!(recent.len(), 1);

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_purge_older_than() {
        let db = setup_test_db().await;
        let (wid, email) = webhook(&db, "whd_purge").await;
        let now = Utc::now().naive_utc();
        let mut old = new(wid, "ping", now);
        old.created_at = now - Duration::days(31);
        let old = WebhookDeliveryRepository::enqueue(&db, old).await.unwrap();
        let fresh = WebhookDeliveryRepository::enqueue(&db, new(wid, "ping", now)).await.unwrap();

        WebhookDeliveryRepository::purge_older_than(&db, now - Duration::days(30)).await.unwrap();

        let ids: Vec<_> = WebhookDeliveryRepository::list_recent(&db, wid, 10).await.unwrap().iter().map(|d| d.id).collect();
        assert_eq!(ids, vec![fresh.id]);
        assert!(!ids.contains(&old.id));

        cleanup_user_by_email(&db, &email).await;
    }
}
