use crate::config::SingleUserMode;
use crate::errors::{AuthError, DbError, ValidationErrorType};
use crate::types::authorized_user::AuthorizedUser;
use crate::utilities::cookies::set_auth_cookies;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::authentication::refresh_token::{cleanup_expired_tokens, create_refresh_token};
use services::authentication::token::generate_token;
use services::email::EmailService;
use services::users::{self, UserError};

#[derive(InputObject)]
struct SignUpInput {
    email: String,
    password: String,
}

impl From<SignUpInput> for users::SignUpInput {
    fn from(i: SignUpInput) -> Self {
        users::SignUpInput { email: i.email, password: i.password }
    }
}

#[derive(Union)]
pub enum SignUpResult {
    AuthorizedUser(AuthorizedUser),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    DbError(DbError),
}

fn user_error_to_result(e: UserError) -> SignUpResult {
    let message = e.to_string();
    match e {
        UserError::Validation(_) => SignUpResult::ValidationError(ValidationErrorType { message }),
        UserError::Db(_) => SignUpResult::DbError(DbError { message }),
        _ => SignUpResult::AuthError(AuthError { message }),
    }
}

#[derive(Default)]
pub struct SignUpMutation;

#[Object]
impl SignUpMutation {
    async fn sign_up(&self, ctx: &Context<'_>, input: SignUpInput) -> Result<SignUpResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let single_user_mode = ctx.data::<SingleUserMode>().map(|s| s.0).unwrap_or(false);

        let user = match users::sign_up(db, input.into(), single_user_mode).await {
            Ok(u) => u,
            Err(e) => {
                if matches!(e, UserError::Db(_)) {
                    tracing::warn!("signup DB error");
                }
                return Ok(user_error_to_result(e));
            }
        };

        let refresh_token = match create_refresh_token(db, user.id, None).await {
            Ok(token) => token,
            Err(e) => {
                return Ok(SignUpResult::AuthError(AuthError {
                    message: e.to_string(),
                }))
            }
        };

        let _ = cleanup_expired_tokens(db).await;

        if let Ok(email_service) = ctx.data::<EmailService>() {
            users::send_verification_email(db, email_service, user.id, &user.email).await;
        }

        let access_token = generate_token(&user);

        set_auth_cookies(ctx, &access_token, &refresh_token);

        tracing::info!(user_id = %user.id, "signup success");
        Ok(SignUpResult::AuthorizedUser(AuthorizedUser {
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
    use models::prelude::Users;
    use models::users;

    #[tokio::test]
    async fn test_signup_valid_input_creates_user() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_valid");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token refreshToken }}
                ... on ValidationErrorType {{ message }}
                ... on DbError {{ message }}
            }} }}"#,
            email,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);

        let data = res.data.into_json().unwrap();
        assert!(data["signUp"]["token"].as_str().is_some());
        assert!(data["signUp"]["refreshToken"].as_str().is_some());

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signup_returns_access_and_refresh_tokens() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_tokens");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token refreshToken }}
            }} }}"#,
            email,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        let token = data["signUp"]["token"].as_str().unwrap();
        let refresh_token = data["signUp"]["refreshToken"].as_str().unwrap();

        assert!(!token.is_empty());
        assert!(!refresh_token.is_empty());
        assert_ne!(token, refresh_token);

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signup_hashes_password_with_argon2() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_hash");
        let password = valid_password();

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email, password
        );

        schema.execute(Request::new(&query)).await;

        let user = Users::find()
            .filter(users::Column::Email.eq(&email))
            .one(&db)
            .await
            .unwrap()
            .unwrap();

        assert!(user.password.starts_with("$argon2"));
        assert_ne!(user.password, password);

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signup_invalid_email_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "not-an-email", password: "{}" }}) {{
                ... on ValidationErrorType {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["signUp"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_signup_weak_password_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_weak");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "weak" }}) {{
                ... on ValidationErrorType {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email
        );

        let res = schema.execute(Request::new(&query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["signUp"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_signup_duplicate_email_returns_db_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_dup");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email,
            valid_password()
        );
        schema.execute(Request::new(&query)).await;

        let query2 = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on DbError {{ message }}
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email,
            valid_password()
        );

        let res = schema.execute(Request::new(&query2)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["signUp"]["message"].as_str().is_some());

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signup_creates_refresh_token_in_db() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("signup_rt");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token }}
            }} }}"#,
            email,
            valid_password()
        );

        schema.execute(Request::new(&query)).await;

        let user = Users::find()
            .filter(users::Column::Email.eq(&email))
            .one(&db)
            .await
            .unwrap()
            .unwrap();

        let token_count = RefreshTokens::find()
            .filter(refresh_tokens::Column::UserId.eq(user.id))
            .count(&db)
            .await
            .unwrap();

        assert!(token_count >= 1);

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_signup_single_user_mode_rejects_when_user_exists() {
        let db = setup_test_db().await;
        let schema = create_test_schema_single_user(db.clone());
        let existing_email = generate_unique_email("sum_existing");
        let existing_user =
            create_test_user_with_password(&db, &existing_email, &valid_password()).await;

        let new_email = generate_unique_email("sum_new");
        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token }}
                ... on AuthError {{ message }}
            }} }}"#,
            new_email,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert_eq!(data["signUp"]["message"], "Registration is disabled");

        cleanup_test_user(&db, existing_user.id).await;
    }

    #[tokio::test]
    async fn test_signup_single_user_mode_disabled_allows_signup() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("sum_disabled");

        let query = format!(
            r#"mutation {{ signUp(input: {{ email: "{}", password: "{}" }}) {{
                ... on AuthorizedUser {{ token refreshToken }}
                ... on AuthError {{ message }}
            }} }}"#,
            email,
            valid_password()
        );

        let res = schema.execute(Request::new(&query)).await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert!(data["signUp"]["token"].as_str().is_some());

        cleanup_test_user_by_email(&db, &email).await;
    }
}
