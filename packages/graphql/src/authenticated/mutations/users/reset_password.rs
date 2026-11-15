use super::PasswordChangeSuccess;
use crate::errors::{AuthError, DbError};
use async_graphql::{Context, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::users::{self, UserError};

#[derive(Union)]
pub enum ResetPasswordResult {
    PasswordChangeSuccess(PasswordChangeSuccess),
    AuthError(AuthError),
    DbError(DbError),
}

#[derive(Default)]
pub struct ResetPasswordMutation;

#[Object]
impl ResetPasswordMutation {
    async fn reset_password(
        &self,
        ctx: &Context<'_>,
        token: String,
        new_password: String,
    ) -> Result<ResetPasswordResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let user_id = match users::reset_password(db, &token, &new_password).await {
            Ok(id) => id,
            Err(e) => {
                let message = e.to_string();
                return Ok(match e {
                    UserError::Db(_) => ResetPasswordResult::DbError(DbError { message }),
                    _ => ResetPasswordResult::AuthError(AuthError { message }),
                });
            }
        };

        tracing::info!(user_id = %user_id, "password reset");
        Ok(ResetPasswordResult::PasswordChangeSuccess(PasswordChangeSuccess {
            message: "Password reset successfully. Please sign in.".to_string(),
        }))
    }
}
