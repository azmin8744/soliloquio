use crate::errors::AuthError;
use crate::types::webhook::{Webhook, WebhookDelivery};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result};
use sea_orm::DatabaseConnection;
use services::webhooks;
use uuid::Uuid;

#[derive(Default)]
pub struct WebhookQueries;

impl RequiresAuth for WebhookQueries {}

#[Object]
impl WebhookQueries {
    /// Webhooks of an owned site, oldest first
    async fn webhooks(&self, ctx: &Context<'_>, site_id: Uuid) -> Result<Vec<Webhook>, AuthError> {
        let user = self.require_authenticate_as_user(ctx).await?;
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let list = webhooks::list(db, user.id, site_id)
            .await
            .map_err(|e| AuthError { message: e.to_string() })?;
        Ok(list.into_iter().map(Webhook::from).collect())
    }

    /// Recent deliveries of an owned webhook, newest first (max 100)
    async fn webhook_deliveries(
        &self,
        ctx: &Context<'_>,
        webhook_id: Uuid,
        #[graphql(default = 20)] first: u32,
    ) -> Result<Vec<WebhookDelivery>, AuthError> {
        let user = self.require_authenticate_as_user(ctx).await?;
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let list = webhooks::recent_deliveries(db, user.id, webhook_id, first as u64)
            .await
            .map_err(|e| AuthError { message: e.to_string() })?;
        Ok(list.into_iter().map(WebhookDelivery::from).collect())
    }
}
