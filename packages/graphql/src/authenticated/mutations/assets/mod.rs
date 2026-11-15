use crate::errors::{AuthError, DbError, NotFoundError};
use crate::types::asset::DeletedAsset;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result, Union};
use sea_orm::entity::prelude::Uuid;
use services::assets::{self, AssetError, StorageDriver};
use std::sync::Arc;

#[derive(Union)]
pub enum AssetMutationResult {
    DeletedAsset(DeletedAsset),
    DbError(DbError),
    AuthError(AuthError),
    NotFoundError(NotFoundError),
}

#[derive(Default)]
pub struct AssetMutation;

impl RequiresAuth for AssetMutation {}

#[Object]
impl AssetMutation {
    async fn delete_asset(&self, ctx: &Context<'_>, id: Uuid) -> Result<AssetMutationResult> {
        let user = match self.require_authenticate_as_user(ctx).await {
            Ok(u) => u,
            Err(e) => return Ok(AssetMutationResult::AuthError(AuthError { message: e.to_string() })),
        };

        let db = ctx.data::<sea_orm::DatabaseConnection>().unwrap();
        let driver = ctx.data::<Arc<StorageDriver>>().unwrap();

        match assets::delete(db, driver, user.id, id).await {
            Ok(id) => Ok(AssetMutationResult::DeletedAsset(DeletedAsset { id })),
            Err(e) => {
                let message = e.to_string();
                Ok(match e {
                    AssetError::NotFound => AssetMutationResult::NotFoundError(NotFoundError { message }),
                    _ => AssetMutationResult::DbError(DbError { message }),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use services::assets::{LocalStorageDriver, StorageDriver};
    use services::authentication::Token;
    use std::sync::Arc;

    #[tokio::test]
    async fn test_delete_missing_asset_returns_not_found() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("asset_del_nf");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;

        let query = format!(
            r#"mutation {{ deleteAsset(id: "{}") {{ __typename ... on NotFoundError {{ message }} }} }}"#,
            uuid::Uuid::new_v4()
        );
        let res = schema
            .execute(
                Request::new(query)
                    .data(Token::new(create_access_token(&user)))
                    .data(Arc::new(StorageDriver::Local(LocalStorageDriver::new(
                        std::env::temp_dir().join("slq_gql_asset_test"),
                    )))),
            )
            .await;
        let data = res.data.into_json().unwrap();

        assert_eq!(data["deleteAsset"]["__typename"], "NotFoundError");
        cleanup_test_user_by_email(&db, &email).await;
    }
}
