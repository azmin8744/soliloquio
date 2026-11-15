use crate::errors::{AuthError, DbError};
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
                    AssetError::Db(_) => AssetMutationResult::DbError(DbError { message }),
                    _ => AssetMutationResult::AuthError(AuthError { message }),
                })
            }
        }
    }
}
