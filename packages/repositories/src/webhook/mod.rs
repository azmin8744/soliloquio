use data_access_objects::WebhookDao;
use models::webhooks::{ActiveModel, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;
use serde::{Deserialize, Serialize};

pub use models::webhooks::Model as WebhookModel;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookHeader {
    pub name: String,
    pub value: String,
}

/// Stored custom headers; `[]` if malformed.
pub fn headers_of(m: &Model) -> Vec<WebhookHeader> {
    serde_json::from_value(m.headers.clone()).unwrap_or_default()
}

/// `None` fields are kept.
#[derive(Debug, Default)]
pub struct WebhookPatch {
    pub url: Option<String>,
    pub enabled: Option<bool>,
    pub headers: Option<Vec<WebhookHeader>>,
    pub secret: Option<String>,
}

fn headers_json(h: Vec<WebhookHeader>) -> serde_json::Value {
    serde_json::to_value(h).expect("headers serialize")
}

pub struct WebhookRepository;

impl WebhookRepository {
    pub async fn create<C: ConnectionTrait>(
        conn: &C,
        site_id: Uuid,
        url: String,
        secret: String,
        headers: Vec<WebhookHeader>,
    ) -> Result<Model, DbErr> {
        let now = chrono::Utc::now().naive_utc();
        let am = ActiveModel {
            id: ActiveValue::set(Uuid::new_v4()),
            site_id: ActiveValue::set(site_id),
            url: ActiveValue::set(url),
            secret: ActiveValue::set(secret),
            enabled: ActiveValue::set(true),
            headers: ActiveValue::set(headers_json(headers)),
            created_at: ActiveValue::set(now),
            updated_at: ActiveValue::set(now),
        };
        WebhookDao::insert(conn, am).await
    }

    /// `None` if missing.
    pub async fn update<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
        p: WebhookPatch,
    ) -> Result<Option<Model>, DbErr> {
        let Some(existing) = WebhookDao::find_by_id(conn, id).await? else {
            return Ok(None);
        };
        let mut am = existing.into_active_model();
        if let Some(v) = p.url {
            am.url = ActiveValue::set(v);
        }
        if let Some(v) = p.enabled {
            am.enabled = ActiveValue::set(v);
        }
        if let Some(v) = p.headers {
            am.headers = ActiveValue::set(headers_json(v));
        }
        if let Some(v) = p.secret {
            am.secret = ActiveValue::set(v);
        }
        am.updated_at = ActiveValue::set(chrono::Utc::now().naive_utc());
        WebhookDao::update(conn, am).await.map(Some)
    }

    pub async fn find_by_id<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<Option<Model>, DbErr> {
        WebhookDao::find_by_id(conn, id).await
    }

    pub async fn find_by_ids<C: ConnectionTrait>(conn: &C, ids: Vec<Uuid>) -> Result<Vec<Model>, DbErr> {
        WebhookDao::find_by_ids(conn, ids).await
    }

    /// Oldest first.
    pub async fn list_by_site<C: ConnectionTrait>(conn: &C, site_id: Uuid) -> Result<Vec<Model>, DbErr> {
        WebhookDao::list_by_site(conn, site_id).await
    }

    /// Locked until txn end: serializes concurrent enqueue per webhook.
    pub async fn list_enabled_by_site_for_update<C: ConnectionTrait>(
        conn: &C,
        site_id: Uuid,
    ) -> Result<Vec<Model>, DbErr> {
        WebhookDao::list_enabled_by_site_for_update(conn, site_id).await
    }

    /// `false` if missing.
    pub async fn delete<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<bool, DbErr> {
        Ok(WebhookDao::delete(conn, id).await? > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    fn h(name: &str, value: &str) -> WebhookHeader {
        WebhookHeader { name: name.into(), value: value.into() }
    }

    #[tokio::test]
    async fn test_create_update_delete() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "webhook_crud").await;
        let site_id = default_site_id(&db, user.id).await;

        let w = WebhookRepository::create(&db, site_id, "https://a.example".into(), "s1".into(), vec![h("A", "1")])
            .await
            .unwrap();
        assert!(w.enabled);
        assert_eq!(headers_of(&w), vec![h("A", "1")]);

        let w2 = WebhookRepository::update(
            &db,
            w.id,
            WebhookPatch { enabled: Some(false), headers: Some(vec![]), ..Default::default() },
        )
        .await
        .unwrap()
        .unwrap();
        assert!(!w2.enabled);
        assert_eq!(w2.url, "https://a.example");
        assert_eq!(w2.secret, "s1");
        assert!(headers_of(&w2).is_empty());

        assert!(WebhookRepository::delete(&db, w.id).await.unwrap());
        assert!(!WebhookRepository::delete(&db, w.id).await.unwrap());
        assert!(WebhookRepository::update(&db, w.id, WebhookPatch::default()).await.unwrap().is_none());

        cleanup_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_list_enabled_by_site_for_update() {
        let db = setup_test_db().await;
        let (user, email) = create_test_user(&db, "webhook_list").await;
        let site_id = default_site_id(&db, user.id).await;
        let a = WebhookRepository::create(&db, site_id, "https://a.example".into(), "s".into(), vec![])
            .await
            .unwrap();
        let b = WebhookRepository::create(&db, site_id, "https://b.example".into(), "s".into(), vec![])
            .await
            .unwrap();
        WebhookRepository::update(&db, b.id, WebhookPatch { enabled: Some(false), ..Default::default() })
            .await
            .unwrap();

        let all: Vec<_> = WebhookRepository::list_by_site(&db, site_id).await.unwrap().iter().map(|w| w.id).collect();
        assert_eq!(all.len(), 2);
        let enabled: Vec<_> =
            WebhookRepository::list_enabled_by_site_for_update(&db, site_id).await.unwrap().iter().map(|w| w.id).collect();
        assert_eq!(enabled, vec![a.id]);

        cleanup_user_by_email(&db, &email).await;
    }
}
