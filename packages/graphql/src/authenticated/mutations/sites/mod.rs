use crate::errors::{AuthError, DbError, NotFoundError, ValidationErrorType};
use crate::types::site::Site;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::sites::{self, SiteError, SiteInput};
use uuid::Uuid;

#[derive(InputObject)]
struct CreateSiteInput {
    name: String,
    slug: String,
    site_title: Option<String>,
    display_name: Option<String>,
    bio: Option<String>,
}

/// Full replace: omitted optional fields are cleared.
#[derive(InputObject)]
struct UpdateSiteInput {
    id: Uuid,
    name: String,
    slug: String,
    site_title: Option<String>,
    display_name: Option<String>,
    bio: Option<String>,
}

impl From<CreateSiteInput> for SiteInput {
    fn from(i: CreateSiteInput) -> Self {
        SiteInput {
            name: i.name,
            slug: i.slug,
            site_title: i.site_title,
            display_name: i.display_name,
            bio: i.bio,
        }
    }
}

impl From<UpdateSiteInput> for SiteInput {
    fn from(i: UpdateSiteInput) -> Self {
        SiteInput {
            name: i.name,
            slug: i.slug,
            site_title: i.site_title,
            display_name: i.display_name,
            bio: i.bio,
        }
    }
}

#[derive(Union)]
pub enum SiteMutationResult {
    Site(Site),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    NotFoundError(NotFoundError),
    DbError(DbError),
}

fn to_result(r: Result<models::sites::Model, SiteError>) -> SiteMutationResult {
    match r {
        Ok(s) => SiteMutationResult::Site(s.into()),
        Err(e) => {
            let message = e.to_string();
            match e {
                SiteError::NotFound => SiteMutationResult::NotFoundError(NotFoundError { message }),
                SiteError::Validation(_) => {
                    SiteMutationResult::ValidationError(ValidationErrorType { message })
                }
                SiteError::Db(_) => SiteMutationResult::DbError(DbError { message }),
            }
        }
    }
}

#[derive(Default)]
pub struct SiteMutation;

impl RequiresAuth for SiteMutation {}

#[Object]
impl SiteMutation {
    async fn create_site(
        &self,
        ctx: &Context<'_>,
        input: CreateSiteInput,
    ) -> Result<SiteMutationResult> {
        let user = match self.require_authenticate_as_user(ctx).await {
            Ok(u) => u,
            Err(e) => return Ok(SiteMutationResult::AuthError(AuthError { message: e.to_string() })),
        };
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(to_result(sites::create(db, user.id, input.into()).await))
    }

    async fn update_site(
        &self,
        ctx: &Context<'_>,
        input: UpdateSiteInput,
    ) -> Result<SiteMutationResult> {
        let user = match self.require_authenticate_as_user(ctx).await {
            Ok(u) => u,
            Err(e) => return Ok(SiteMutationResult::AuthError(AuthError { message: e.to_string() })),
        };
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let id = input.id;
        Ok(to_result(sites::update(db, user.id, id, input.into()).await))
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use services::authentication::Token;

    const RESULT: &str = r#"__typename
        ... on Site { id slug displayName bio }
        ... on ValidationErrorType { message }
        ... on NotFoundError { message }"#;

    #[tokio::test]
    async fn test_create_and_update_site() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("site_mut");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = || Token::new(create_access_token(&user));

        let q = format!(
            r#"mutation {{ createSite(input: {{ name: "Tech", slug: "tech", displayName: "Al" }}) {{ {RESULT} }} }}"#
        );
        let data = schema.execute(Request::new(q).data(token())).await.data.into_json().unwrap();
        assert_eq!(data["createSite"]["__typename"], "Site");
        let id = data["createSite"]["id"].as_str().unwrap().to_string();

        let dup = format!(r#"mutation {{ createSite(input: {{ name: "X", slug: "tech" }}) {{ {RESULT} }} }}"#);
        let data = schema.execute(Request::new(dup).data(token())).await.data.into_json().unwrap();
        assert_eq!(data["createSite"]["__typename"], "ValidationErrorType");

        let upd = format!(
            r#"mutation {{ updateSite(input: {{ id: "{id}", name: "Tech", slug: "tech2", bio: "b" }}) {{ {RESULT} }} }}"#
        );
        let data = schema.execute(Request::new(upd).data(token())).await.data.into_json().unwrap();
        assert_eq!(data["updateSite"]["slug"], "tech2");
        assert_eq!(data["updateSite"]["bio"], "b");
        assert!(data["updateSite"]["displayName"].is_null());

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_update_other_users_site_not_found() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("site_mut_a");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let other_email = generate_unique_email("site_mut_b");
        let other = create_test_user_with_password(&db, &other_email, &valid_password()).await;
        let other_site = default_site_id(&db, other.id).await;

        let q = format!(
            r#"mutation {{ updateSite(input: {{ id: "{other_site}", name: "H", slug: "h" }}) {{ {RESULT} }} }}"#
        );
        let data = schema
            .execute(Request::new(q).data(Token::new(create_access_token(&user))))
            .await
            .data
            .into_json()
            .unwrap();
        assert_eq!(data["updateSite"]["__typename"], "NotFoundError");

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }
}
