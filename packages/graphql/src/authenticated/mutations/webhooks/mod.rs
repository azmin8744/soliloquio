use crate::errors::{AuthError, DbError, NotFoundError, ValidationErrorType};
use crate::types::webhook::{DeletedWebhook, Webhook, WebhookDelivery, WebhookHeaderInput, WebhookWithSecret};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::webhooks::{self, WebhookError, WebhookInput, WebhookUpdate};
use uuid::Uuid;

#[derive(InputObject)]
struct CreateWebhookInput {
    site_id: Uuid,
    url: String,
    #[graphql(default)]
    headers: Vec<WebhookHeaderInput>,
}

#[derive(InputObject)]
struct UpdateWebhookInput {
    id: Uuid,
    url: Option<String>,
    enabled: Option<bool>,
    /// Replaces all custom headers; omit to keep
    headers: Option<Vec<WebhookHeaderInput>>,
}

#[derive(InputObject)]
struct WebhookIdInput {
    id: Uuid,
}

#[derive(Union)]
pub enum WebhookMutationResult {
    Webhook(Webhook),
    WebhookWithSecret(WebhookWithSecret),
    DeletedWebhook(DeletedWebhook),
    WebhookDelivery(WebhookDelivery),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    NotFoundError(NotFoundError),
    DbError(DbError),
}

fn err(e: WebhookError) -> WebhookMutationResult {
    let message = e.to_string();
    match e {
        WebhookError::NotFound => WebhookMutationResult::NotFoundError(NotFoundError { message }),
        WebhookError::Validation(_) => WebhookMutationResult::ValidationError(ValidationErrorType { message }),
        WebhookError::Db(_) => WebhookMutationResult::DbError(DbError { message }),
    }
}

fn with_secret(r: Result<(models::webhooks::Model, String), WebhookError>) -> WebhookMutationResult {
    match r {
        Ok((w, secret)) => WebhookMutationResult::WebhookWithSecret(WebhookWithSecret { webhook: w.into(), secret }),
        Err(e) => err(e),
    }
}

fn headers(h: Vec<WebhookHeaderInput>) -> Vec<webhooks::WebhookHeader> {
    h.into_iter().map(Into::into).collect()
}

#[derive(Default)]
pub struct WebhookMutation;

impl RequiresAuth for WebhookMutation {}

macro_rules! auth_or_return {
    ($self:ident, $ctx:ident) => {
        match $self.require_authenticate_as_user($ctx).await {
            Ok(u) => u,
            Err(e) => return Ok(WebhookMutationResult::AuthError(AuthError { message: e.to_string() })),
        }
    };
}

#[Object]
impl WebhookMutation {
    /// Returns secret once
    async fn create_webhook(&self, ctx: &Context<'_>, input: CreateWebhookInput) -> Result<WebhookMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let i = WebhookInput { url: input.url, headers: headers(input.headers) };
        Ok(with_secret(webhooks::create(db, user.id, input.site_id, i).await))
    }

    async fn update_webhook(&self, ctx: &Context<'_>, input: UpdateWebhookInput) -> Result<WebhookMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let u = WebhookUpdate { url: input.url, enabled: input.enabled, headers: input.headers.map(headers) };
        Ok(match webhooks::update(db, user.id, input.id, u).await {
            Ok(w) => WebhookMutationResult::Webhook(w.into()),
            Err(e) => err(e),
        })
    }

    async fn delete_webhook(&self, ctx: &Context<'_>, input: WebhookIdInput) -> Result<WebhookMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(match webhooks::delete(db, user.id, input.id).await {
            Ok(id) => WebhookMutationResult::DeletedWebhook(DeletedWebhook { id }),
            Err(e) => err(e),
        })
    }

    /// New secret, old one invalid immediately
    async fn rotate_webhook_secret(&self, ctx: &Context<'_>, input: WebhookIdInput) -> Result<WebhookMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(with_secret(webhooks::rotate_secret(db, user.id, input.id).await))
    }

    /// Enqueue `ping` for immediate delivery
    async fn send_test_webhook(&self, ctx: &Context<'_>, input: WebhookIdInput) -> Result<WebhookMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(match webhooks::send_test(db, user.id, input.id).await {
            Ok(d) => WebhookMutationResult::WebhookDelivery(d.into()),
            Err(e) => err(e),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use serde_json::Value;
    use services::authentication::Token;

    async fn run(schema: &TestSchema, user: &models::users::Model, q: String) -> Value {
        let res = schema.execute(Request::new(q).data(Token::new(create_access_token(user)))).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        res.data.into_json().unwrap()
    }

    const R: &str = "__typename
        ... on WebhookWithSecret { secret webhook { id url enabled headerNames } }
        ... on Webhook { id url enabled headerNames }
        ... on DeletedWebhook { id }
        ... on WebhookDelivery { id eventType status attempts }
        ... on ValidationErrorType { message }";

    #[tokio::test]
    async fn test_webhook_crud_and_ownership() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let user = create_test_user_with_password(&db, &generate_unique_email("wh_gql"), &valid_password()).await;
        let other = create_test_user_with_password(&db, &generate_unique_email("wh_gql_o"), &valid_password()).await;
        let site_id = default_site_id(&db, user.id).await;

        let data = run(&schema, &user, format!(
            r#"mutation {{ createWebhook(input: {{ siteId: "{site_id}", url: "https://api.example.com/h",
                headers: [{{ name: "Authorization", value: "Bearer secret-tok" }}] }}) {{ {R} }} }}"#
        )).await;
        let c = &data["createWebhook"];
        assert_eq!(c["__typename"], "WebhookWithSecret");
        assert!(c["secret"].as_str().unwrap().starts_with("whsec_"));
        assert_eq!(c["webhook"]["headerNames"], serde_json::json!(["Authorization"]));
        let id = c["webhook"]["id"].as_str().unwrap().to_string();

        let data = run(&schema, &user, format!(
            r#"mutation {{ createWebhook(input: {{ siteId: "{site_id}", url: "http://insecure.example" }}) {{ {R} }} }}"#
        )).await;
        assert_eq!(data["createWebhook"]["__typename"], "ValidationErrorType");
        let data = run(&schema, &user, format!(
            r#"mutation {{ createWebhook(input: {{ siteId: "{site_id}", url: "https://a.example", headers: [{{ name: "Host", value: "x" }}] }}) {{ {R} }} }}"#
        )).await;
        assert_eq!(data["createWebhook"]["__typename"], "ValidationErrorType");

        // values / secret never readable
        let res = schema
            .execute(Request::new(format!(r#"{{ webhooks(siteId: "{site_id}") {{ secret headers {{ value }} }} }}"#)).data(Token::new(create_access_token(&user))))
            .await;
        assert!(!res.errors.is_empty());
        let data = run(&schema, &user, format!(r#"{{ webhooks(siteId: "{site_id}") {{ id headerNames }} }}"#)).await;
        assert_eq!(data["webhooks"].as_array().unwrap().len(), 1);
        assert!(!data.to_string().contains("secret-tok"));

        // other user
        for m in [
            format!(r#"updateWebhook(input: {{ id: "{id}", enabled: false }})"#),
            format!(r#"deleteWebhook(input: {{ id: "{id}" }})"#),
            format!(r#"rotateWebhookSecret(input: {{ id: "{id}" }})"#),
            format!(r#"sendTestWebhook(input: {{ id: "{id}" }})"#),
            format!(r#"createWebhook(input: {{ siteId: "{site_id}", url: "https://a.example" }})"#),
        ] {
            let data = run(&schema, &other, format!("mutation {{ r: {m} {{ __typename }} }}")).await;
            assert_eq!(data["r"]["__typename"], "NotFoundError", "{m}");
        }
        for q in [
            format!(r#"{{ webhooks(siteId: "{site_id}") {{ id }} }}"#),
            format!(r#"{{ webhookDeliveries(webhookId: "{id}") {{ id }} }}"#),
        ] {
            let res = schema.execute(Request::new(q.clone()).data(Token::new(create_access_token(&other)))).await;
            assert!(!res.errors.is_empty(), "{q}");
        }

        // update: headers null keeps, [] clears
        let data = run(&schema, &user, format!(r#"mutation {{ updateWebhook(input: {{ id: "{id}", url: "https://b.example/h" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["updateWebhook"]["url"], "https://b.example/h");
        assert_eq!(data["updateWebhook"]["headerNames"], serde_json::json!(["Authorization"]));
        let data = run(&schema, &user, format!(r#"mutation {{ updateWebhook(input: {{ id: "{id}", headers: [] }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["updateWebhook"]["headerNames"], serde_json::json!([]));

        let data = run(&schema, &user, format!(r#"mutation {{ rotateWebhookSecret(input: {{ id: "{id}" }}) {{ {R} }} }}"#)).await;
        assert_ne!(data["rotateWebhookSecret"]["secret"], c["secret"]);

        let data = run(&schema, &user, format!(r#"mutation {{ sendTestWebhook(input: {{ id: "{id}" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["sendTestWebhook"]["eventType"], "ping");
        assert_eq!(data["sendTestWebhook"]["status"], "PENDING");
        let data = run(&schema, &user, format!(r#"{{ webhookDeliveries(webhookId: "{id}", first: 5) {{ eventType status }} }}"#)).await;
        assert_eq!(data["webhookDeliveries"][0]["eventType"], "ping");

        let data = run(&schema, &user, format!(r#"mutation {{ updateWebhook(input: {{ id: "{id}", enabled: false }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["updateWebhook"]["enabled"], false);
        let data = run(&schema, &user, format!(r#"mutation {{ sendTestWebhook(input: {{ id: "{id}" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["sendTestWebhook"]["__typename"], "ValidationErrorType");

        let data = run(&schema, &user, format!(r#"mutation {{ deleteWebhook(input: {{ id: "{id}" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["deleteWebhook"]["id"], id);

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }

    #[tokio::test]
    async fn test_webhook_unauthenticated() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let res = schema
            .execute(r#"mutation { createWebhook(input: { siteId: "00000000-0000-0000-0000-000000000000", url: "https://a.example" }) { __typename } }"#)
            .await;
        assert_eq!(res.data.into_json().unwrap()["createWebhook"]["__typename"], "AuthError");
    }
}
