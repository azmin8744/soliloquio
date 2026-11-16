use crate::errors::AuthError;
use crate::types::site::Site;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result};
use sea_orm::DatabaseConnection;
use services::sites::{self, SiteError};
use uuid::Uuid;

#[derive(Default)]
pub struct SiteQueries;

impl RequiresAuth for SiteQueries {}

#[Object]
impl SiteQueries {
    /// Sites owned by the authenticated user, oldest first
    async fn sites(&self, ctx: &Context<'_>) -> Result<Vec<Site>, AuthError> {
        let user = self.require_authenticate_as_user(ctx).await?;
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let list = sites::list(db, user.id)
            .await
            .map_err(|e| AuthError { message: e.to_string() })?;
        Ok(list.into_iter().map(Site::from).collect())
    }

    /// Owned site by id; null if missing or not owned
    async fn site(&self, ctx: &Context<'_>, id: Uuid) -> Result<Option<Site>, AuthError> {
        let user = self.require_authenticate_as_user(ctx).await?;
        let db = ctx.data::<DatabaseConnection>().unwrap();
        match sites::get_owned(db, user.id, id).await {
            Ok(s) => Ok(Some(s.into())),
            Err(SiteError::NotFound) => Ok(None),
            Err(e) => Err(AuthError { message: e.to_string() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use services::authentication::Token;

    #[tokio::test]
    async fn test_sites_lists_own_only() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("sites_list");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let other_email = generate_unique_email("sites_list_o");
        let other = create_test_user_with_password(&db, &other_email, &valid_password()).await;
        let site_id = default_site_id(&db, user.id).await;
        let other_site = default_site_id(&db, other.id).await;

        let res = schema
            .execute(Request::new("{ sites { id slug } }").data(Token::new(create_access_token(&user))))
            .await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert_eq!(data["sites"].as_array().unwrap().len(), 1);
        assert_eq!(data["sites"][0]["id"], site_id.to_string());

        let q = format!(r#"{{ site(id: "{}") {{ id }} }}"#, other_site);
        let res = schema
            .execute(Request::new(q).data(Token::new(create_access_token(&user))))
            .await;
        assert!(res.data.into_json().unwrap()["site"].is_null());

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }
}
