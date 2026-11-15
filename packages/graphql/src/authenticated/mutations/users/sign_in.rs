use crate::errors::{AuthError, DbError, ValidationErrorType};
use crate::types::authorized_user::AuthorizedUser;
use crate::utilities::cookies::set_auth_cookies;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::authentication::refresh_token::{cleanup_expired_tokens, create_refresh_token};
use services::authentication::token::generate_token;
use services::users::{self, UserError};

#[derive(InputObject)]
struct SignInInput {
    email: String,
    password: String,
}

impl From<SignInInput> for users::SignInInput {
    fn from(i: SignInInput) -> Self {
        users::SignInInput { email: i.email, password: i.password }
    }
}

#[derive(Union)]
pub enum SignInResult {
    AuthorizedUser(AuthorizedUser),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    DbError(DbError),
}

fn user_error_to_result(e: UserError) -> SignInResult {
    let message = e.to_string();
    match e {
        UserError::Validation(_) | UserError::InvalidCredentials => {
            SignInResult::ValidationError(ValidationErrorType { message })
        }
        UserError::Db(_) => SignInResult::DbError(DbError { message }),
        _ => SignInResult::AuthError(AuthError { message }),
    }
}

#[derive(Default)]
pub struct SignInMutation;

#[Object]
impl SignInMutation {
    async fn sign_in(&self, ctx: &Context<'_>, input: SignInInput) -> Result<SignInResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let user = match users::authenticate(db, input.into()).await {
            Ok(u) => u,
            Err(e) => {
                if e == UserError::InvalidCredentials {
                    tracing::warn!("signin failed: bad credentials");
                }
                return Ok(user_error_to_result(e));
            }
        };

        let refresh_token = match create_refresh_token(db, user.id, None).await {
            Ok(token) => token,
            Err(e) => {
                return Ok(SignInResult::AuthError(AuthError {
                    message: e.to_string(),
                }))
            }
        };

        let _ = cleanup_expired_tokens(db).await;

        let access_token = generate_token(&user);

        set_auth_cookies(ctx, &access_token, &refresh_token);

        tracing::info!(user_id = %user.id, "signin success");
        Ok(SignInResult::AuthorizedUser(AuthorizedUser {
            token: access_token,
            refresh_token,
        }))
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::*;
    use crate::test_helpers::*;
    use async_graphql::Request;
    use models::refresh_tokens::{self, Entity as RefreshTokens};

    #[tokio::test]
    async fn test_signin_valid_credentials_returns_tokens() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signin_valid");
        let password = valid_password();

        create_test_user_with_password(&db, &email, &password).await;

        let query = format!(
            r#"mutation {{ signIn(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token refreshToken }}
                ... on ValidationErrorType {{ message }}
            }} }}"#,
            email, password
        );

        let res = schema.execute(Request::new(&query)).await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);

        let data = res.data.into_json().unwrap();
        assert!(data["signIn"]["token"].as_str().is_some());
        assert!(data["signIn"]["refreshToken"].as_str().is_some());

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signin_wrong_password_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signin_wrong_pw");

        create_test_user_with_password(&db, &email, &valid_password()).await;

        let query = format!(
            r#"mutation {{ signIn(input: {{ email: "{}", password: "WrongP@ss123!" }}) {{
                ... on ValidationErrorType {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        let msg = data["signIn"]["message"].as_str().unwrap();
        assert_eq!(msg, "Email or password incorrect");

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signin_nonexistent_email_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = format!(
            r#"mutation {{ signIn(input: {{ email: "nonexistent_{}@example.com", password: "{}" }}) {{
                ... on ValidationErrorType {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            uuid::Uuid::new_v4(),
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        let msg = data["signIn"]["message"].as_str().unwrap();
        assert_eq!(msg, "Email or password incorrect");
    }

    #[tokio::test]
    async fn test_signin_empty_email_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = format!(
            r#"mutation {{ signIn(input: {{ email: "", password: "{}" }}) {{
                ... on ValidationErrorType {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["signIn"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_signin_empty_password_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = r#"mutation { signIn(input: { email: "test@example.com", password: "" }) {
            ... on ValidationErrorType { message }
            ... on AuthorizedUser { token }
        } }"#;

        let res = schema.execute(Request::new(query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["signIn"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_signin_creates_new_refresh_token() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signin_new_rt");
        let password = valid_password();

        let user = create_test_user_with_password(&db, &email, &password).await;

        let before_count = RefreshTokens::find()
            .filter(refresh_tokens::Column::UserId.eq(user.id))
            .count(&db)
            .await
            .unwrap();

        let query = format!(
            r#"mutation {{ signIn(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email, password
        );

        schema.execute(Request::new(&query)).await;

        let after_count = RefreshTokens::find()
            .filter(refresh_tokens::Column::UserId.eq(user.id))
            .count(&db)
            .await
            .unwrap();

        assert_eq!(after_count, before_count + 1);

        cleanup_test_user_by_email(&db, &email).await;
    }
}
