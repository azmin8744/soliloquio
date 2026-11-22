use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::NaiveDateTime;
use services::webhooks::{headers_of, WebhookDeliveryStatus as Status, WebhookHeader};
use uuid::Uuid;

/// Header values are secret: never returned, only names.
#[derive(SimpleObject)]
pub struct Webhook {
    pub id: Uuid,
    pub site_id: Uuid,
    pub url: String,
    pub enabled: bool,
    pub header_names: Vec<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<models::webhooks::Model> for Webhook {
    fn from(w: models::webhooks::Model) -> Self {
        let header_names = headers_of(&w).into_iter().map(|h| h.name).collect();
        Webhook {
            id: w.id,
            site_id: w.site_id,
            url: w.url,
            enabled: w.enabled,
            header_names,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

/// Secret returned only on create / rotate.
#[derive(SimpleObject)]
pub struct WebhookWithSecret {
    pub webhook: Webhook,
    pub secret: String,
}

#[derive(SimpleObject)]
pub struct DeletedWebhook {
    pub id: Uuid,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum WebhookDeliveryStatus {
    Pending,
    Succeeded,
    Failed,
}

impl From<Status> for WebhookDeliveryStatus {
    fn from(s: Status) -> Self {
        match s {
            Status::Pending => Self::Pending,
            Status::Succeeded => Self::Succeeded,
            Status::Failed => Self::Failed,
        }
    }
}

#[derive(SimpleObject)]
pub struct WebhookDelivery {
    pub id: Uuid,
    pub webhook_id: Uuid,
    pub event_type: String,
    pub status: WebhookDeliveryStatus,
    pub attempts: i32,
    pub last_status_code: Option<i32>,
    pub last_error: Option<String>,
    pub next_attempt_at: NaiveDateTime,
    pub delivered_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
}

impl From<models::webhook_deliveries::Model> for WebhookDelivery {
    fn from(d: models::webhook_deliveries::Model) -> Self {
        WebhookDelivery {
            id: d.id,
            webhook_id: d.webhook_id,
            event_type: d.event_type,
            status: d.status.into(),
            attempts: d.attempts,
            last_status_code: d.last_status_code,
            last_error: d.last_error,
            next_attempt_at: d.next_attempt_at,
            delivered_at: d.delivered_at,
            created_at: d.created_at,
        }
    }
}

#[derive(InputObject)]
pub struct WebhookHeaderInput {
    pub name: String,
    pub value: String,
}

impl From<WebhookHeaderInput> for WebhookHeader {
    fn from(h: WebhookHeaderInput) -> Self {
        WebhookHeader { name: h.name, value: h.value }
    }
}
