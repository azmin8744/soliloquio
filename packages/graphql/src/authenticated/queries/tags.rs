use crate::errors::AuthError;
use crate::types::tag::Tag;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result};
use sea_orm::DatabaseConnection;
use services::tags;
use uuid::Uuid;

#[derive(Default)]
pub struct TagQueries;

impl RequiresAuth for TagQueries {}

#[Object]
impl TagQueries {
    /// Tags of an owned site, name asc
    async fn tags(&self, ctx: &Context<'_>, site_id: Uuid) -> Result<Vec<Tag>, AuthError> {
        let user = self.require_authenticate_as_user(ctx).await?;
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let list = tags::list(db, user.id, site_id)
            .await
            .map_err(|e| AuthError { message: e.to_string() })?;
        Ok(list.into_iter().map(Tag::from).collect())
    }
}
