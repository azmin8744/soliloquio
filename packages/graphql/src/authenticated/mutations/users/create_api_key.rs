use crate::errors::{AuthError, DbError, NotFoundError};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result, SimpleObject, Union};
use sea_orm::DatabaseConnection;
use services::api_keys;
use services::sites::SiteError;
use uuid::Uuid;

#[derive(SimpleObject)]
pub struct CreateApiKeyResult {
    pub id: Uuid,
    pub site_id: Uuid,
    pub label: String,
    pub raw_key: String,
}

#[derive(Union)]
pub enum CreateApiKeyMutationResult {
    CreateApiKey(CreateApiKeyResult),
    AuthError(AuthError),
    NotFoundError(NotFoundError),
    DbError(DbError),
}

#[derive(Default)]
pub struct CreateApiKeyMutation;

impl RequiresAuth for CreateApiKeyMutation {}

#[Object]
impl CreateApiKeyMutation {
    async fn create_api_key(
        &self,
        ctx: &Context<'_>,
        site_id: Uuid,
        label: String,
    ) -> Result<CreateApiKeyMutationResult> {
        let user = match self.require_authenticate_as_user(ctx).await {
            Ok(u) => u,
            Err(e) => {
                return Ok(CreateApiKeyMutationResult::AuthError(AuthError {
                    message: e.to_string(),
                }))
            }
        };
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let (raw_key, key_hash) = api_keys::generate();
        match api_keys::create(db, user.id, site_id, label.clone(), key_hash).await {
            Ok(record) => Ok(CreateApiKeyMutationResult::CreateApiKey(CreateApiKeyResult {
                id: record.id,
                site_id: record.site_id,
                label: record.label,
                raw_key,
            })),
            Err(e @ SiteError::NotFound) => Ok(CreateApiKeyMutationResult::NotFoundError(
                NotFoundError { message: e.to_string() },
            )),
            Err(e) => Ok(CreateApiKeyMutationResult::DbError(DbError {
                message: e.to_string(),
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;
    use async_graphql::Request;
    use models::api_keys::Entity as ApiKeys;
    use sea_orm::EntityTrait;

    #[tokio::test]
    async fn test_create_api_key_success() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("cak_success");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = format!(
            r#"mutation {{ createApiKey(siteId: "{site}", label: "my-key") {{
                ... on CreateApiKeyResult {{ id label rawKey }}
                ... on AuthError {{ message }}
                ... on DbError {{ message }}
            }} }}"#,
            site = default_site_id(&db, user.id).await
        );

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);

        let data = res.data.into_json().unwrap();
        assert!(data["createApiKey"]["id"].as_str().is_some());
        assert_eq!(data["createApiKey"]["label"], "my-key");
        assert!(data["createApiKey"]["rawKey"].as_str().is_some());

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_create_api_key_unauthenticated_returns_auth_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = r#"mutation { createApiKey(siteId: "00000000-0000-0000-0000-000000000000", label: "key") {
            ... on AuthError { message }
            ... on CreateApiKeyResult { id }
        } }"#;

        let res = schema.execute(Request::new(query)).await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);

        let data = res.data.into_json().unwrap();
        assert!(data["createApiKey"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_create_api_key_raw_key_has_slq_prefix() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("cak_prefix");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = format!(r#"mutation {{ createApiKey(siteId: "{}", label: "prefix-test") {{
            ... on CreateApiKeyResult {{ rawKey }}
        }} }}"#, default_site_id(&db, user.id).await);

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        let data = res.data.into_json().unwrap();
        let raw_key = data["createApiKey"]["rawKey"].as_str().unwrap();
        assert!(raw_key.starts_with("slq_"), "Expected slq_ prefix, got: {}", raw_key);

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_create_api_key_stores_hash_not_raw_key() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("cak_hash");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = format!(r#"mutation {{ createApiKey(siteId: "{}", label: "hash-test") {{
            ... on CreateApiKeyResult {{ id rawKey }}
        }} }}"#, default_site_id(&db, user.id).await);

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        let data = res.data.into_json().unwrap();
        let raw_key = data["createApiKey"]["rawKey"].as_str().unwrap().to_string();
        let id: Uuid = data["createApiKey"]["id"].as_str().unwrap().parse().unwrap();

        let record = ApiKeys::find_by_id(id).one(&db).await.unwrap().unwrap();
        assert_ne!(record.key_hash, raw_key);

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_create_api_key_other_users_site_returns_not_found() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let user = create_test_user_with_password(&db, &generate_unique_email("cak_a"), &valid_password()).await;
        let other = create_test_user_with_password(&db, &generate_unique_email("cak_b"), &valid_password()).await;

        let query = format!(
            r#"mutation {{ createApiKey(siteId: "{}", label: "x") {{
                __typename
                ... on NotFoundError {{ message }}
            }} }}"#,
            default_site_id(&db, other.id).await
        );
        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(create_access_token(&user))))
            .await;
        let data = res.data.into_json().unwrap();
        assert_eq!(data["createApiKey"]["__typename"], "NotFoundError");
        assert_eq!(data["createApiKey"]["message"], "Site not found");

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }
}
