use crate::errors::{AuthError, DbError, ValidationErrorType};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, SimpleObject, Union};
use sea_orm::DatabaseConnection;
use services::users::{self, UserError};

#[derive(SimpleObject)]
pub struct PasswordChangeSuccess {
    pub message: String,
}

#[derive(InputObject)]
struct ChangePasswordInput {
    current_password: String,
    new_password: String,
}

impl From<ChangePasswordInput> for users::ChangePasswordInput {
    fn from(i: ChangePasswordInput) -> Self {
        users::ChangePasswordInput {
            current_password: i.current_password,
            new_password: i.new_password,
        }
    }
}

#[derive(Union)]
pub enum ChangePasswordResult {
    PasswordChangeSuccess(PasswordChangeSuccess),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    DbError(DbError),
}

fn user_error_to_result(e: UserError) -> ChangePasswordResult {
    let message = e.to_string();
    match e {
        UserError::Validation(_) => {
            ChangePasswordResult::ValidationError(ValidationErrorType { message })
        }
        UserError::Db(_) => ChangePasswordResult::DbError(DbError { message }),
        _ => ChangePasswordResult::AuthError(AuthError { message }),
    }
}

#[derive(Default)]
pub struct ChangePasswordMutation;

impl RequiresAuth for ChangePasswordMutation {}

#[Object]
impl ChangePasswordMutation {
    async fn change_password(
        &self,
        ctx: &Context<'_>,
        input: ChangePasswordInput,
    ) -> Result<ChangePasswordResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let current_user = match self.require_authenticate_as_user(ctx).await {
            Ok(user) => user,
            Err(e) => {
                return Ok(ChangePasswordResult::AuthError(AuthError {
                    message: e.to_string(),
                }));
            }
        };

        if let Err(e) = users::change_password(db, &current_user, input.into()).await {
            return Ok(user_error_to_result(e));
        }

        tracing::info!(user_id = %current_user.id, "password changed");
        Ok(ChangePasswordResult::PasswordChangeSuccess(PasswordChangeSuccess {
            message: "Password changed successfully. Please sign in again on other devices."
                .to_string(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;

    #[tokio::test]
    async fn test_change_password_unauthenticated_returns_auth_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = format!(
            r#"mutation {{ changePassword(input: {{ currentPassword: "{}", newPassword: "NewSecure@123!" }}) {{
                ... on AuthError {{ message }}
                ... on PasswordChangeSuccess {{ message }}
            }} }}"#,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["changePassword"]["message"]
            .as_str()
            .unwrap()
            .contains("Token not found"));
    }
}
