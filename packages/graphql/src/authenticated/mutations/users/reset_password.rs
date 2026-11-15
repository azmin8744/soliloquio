use super::PasswordChangeSuccess;
use crate::errors::{AuthError, DbError, ValidationErrorType};
use async_graphql::{Context, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::users::{self, UserError};

#[derive(Union)]
pub enum ResetPasswordResult {
    PasswordChangeSuccess(PasswordChangeSuccess),
    ValidationError(ValidationErrorType),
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
                    UserError::Validation(_) => {
                        ResetPasswordResult::ValidationError(ValidationErrorType { message })
                    }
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

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use services::verification_token::{create_token, TokenKind};

    // same selection as client/src/services/auth/api.ts
    const QUERY: &str = r#"mutation R($token: String!, $pw: String!) {
        resetPassword(token: $token, newPassword: $pw) {
            __typename
            ... on PasswordChangeSuccess { message }
            ... on ValidationErrorType { message }
            ... on AuthError { message }
            ... on DbError { message }
        }
    }"#;

    async fn run(schema: &TestSchema, token: &str, pw: &str) -> serde_json::Value {
        let vars = async_graphql::Variables::from_json(serde_json::json!({ "token": token, "pw": pw }));
        let res = schema.execute(Request::new(QUERY).variables(vars)).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        res.data.into_json().unwrap()["resetPassword"].clone()
    }

    #[tokio::test]
    async fn test_reset_password_weak_password_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("reset_weak");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_token(&db, user.id, TokenKind::PasswordReset, 3600).await.unwrap();

        let data = run(&schema, &token, "weak").await;

        assert_eq!(data["__typename"], "ValidationErrorType");
        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_reset_password_weak_password_keeps_token_usable() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("reset_weak_retry");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_token(&db, user.id, TokenKind::PasswordReset, 3600).await.unwrap();

        run(&schema, &token, "weak").await;
        let data = run(&schema, &token, "AnotherSecure@456!").await;

        assert_eq!(data["__typename"], "PasswordChangeSuccess");
        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_reset_password_invalid_token_returns_auth_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db);

        let data = run(&schema, "nope", &valid_password()).await;

        assert_eq!(data["__typename"], "AuthError");
    }

    #[tokio::test]
    async fn test_reset_password_success() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("reset_ok");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_token(&db, user.id, TokenKind::PasswordReset, 3600).await.unwrap();

        let data = run(&schema, &token, "AnotherSecure@456!").await;

        assert_eq!(data["__typename"], "PasswordChangeSuccess");
        cleanup_test_user_by_email(&db, &email).await;
    }
}
