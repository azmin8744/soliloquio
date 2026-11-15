use super::EmailVerifySuccess;
use crate::errors::AuthError;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::email::EmailService;
use services::users;

#[derive(Union)]
pub enum ResendVerificationEmailResult {
    EmailVerifySuccess(EmailVerifySuccess),
    AuthError(AuthError),
}

#[derive(Default)]
pub struct ResendVerificationEmailMutation;

impl RequiresAuth for ResendVerificationEmailMutation {}

#[Object]
impl ResendVerificationEmailMutation {
    async fn resend_verification_email(
        &self,
        ctx: &Context<'_>,
    ) -> Result<ResendVerificationEmailResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let user = match self.require_authenticate_as_user(ctx).await {
            Ok(u) => u,
            Err(e) => {
                return Ok(ResendVerificationEmailResult::AuthError(AuthError {
                    message: e.to_string(),
                }))
            }
        };

        if user.email_verified_at.is_some() {
            return Ok(ResendVerificationEmailResult::EmailVerifySuccess(
                EmailVerifySuccess {
                    message: "Email is already verified".to_string(),
                },
            ));
        }

        if let Ok(email_service) = ctx.data::<EmailService>() {
            users::send_verification_email(db, email_service, user.id, &user.email).await;
        }

        Ok(ResendVerificationEmailResult::EmailVerifySuccess(
            EmailVerifySuccess {
                message: "Verification email sent".to_string(),
            },
        ))
    }
}
