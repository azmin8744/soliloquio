use crate::errors::{AuthError, DbError};
use async_graphql::{Context, Object, Result, SimpleObject, Union};
use sea_orm::DatabaseConnection;
use services::users::{self, UserError};

#[derive(SimpleObject)]
pub struct EmailVerifySuccess {
    pub message: String,
}

#[derive(Union)]
pub enum VerifyEmailResult {
    EmailVerifySuccess(EmailVerifySuccess),
    AuthError(AuthError),
    DbError(DbError),
}

#[derive(Default)]
pub struct VerifyEmailMutation;

#[Object]
impl VerifyEmailMutation {
    async fn verify_email(&self, ctx: &Context<'_>, token: String) -> Result<VerifyEmailResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let user_id = match users::verify_email(db, &token).await {
            Ok(id) => id,
            Err(e) => {
                let message = e.to_string();
                return Ok(match e {
                    UserError::Db(_) => VerifyEmailResult::DbError(DbError { message }),
                    _ => VerifyEmailResult::AuthError(AuthError { message }),
                });
            }
        };

        tracing::info!(user_id = %user_id, "email verified");
        Ok(VerifyEmailResult::EmailVerifySuccess(EmailVerifySuccess {
            message: "Email verified successfully".to_string(),
        }))
    }
}
