use crate::errors::{AuthError, DbError, ValidationErrorType};
use crate::types::user::User;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::email::EmailService;
use services::users::{self, UserError};

#[derive(InputObject)]
struct UpdateUserInput {
    email: String,
    display_name: Option<String>,
    bio: Option<String>,
}

impl From<UpdateUserInput> for users::UpdateUserInput {
    fn from(i: UpdateUserInput) -> Self {
        users::UpdateUserInput {
            email: i.email,
            display_name: i.display_name,
            bio: i.bio,
        }
    }
}

#[derive(Union)]
pub enum UpdateUserResult {
    User(User),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    DbError(DbError),
}

fn user_error_to_result(e: UserError) -> UpdateUserResult {
    let message = e.to_string();
    match e {
        UserError::Validation(_) | UserError::EmailTaken => UpdateUserResult::ValidationError(ValidationErrorType { message }),
        UserError::Db(_) => UpdateUserResult::DbError(DbError { message }),
        _ => UpdateUserResult::AuthError(AuthError { message }),
    }
}

#[derive(Default)]
pub struct UpdateUserMutation;

impl RequiresAuth for UpdateUserMutation {}

#[Object]
impl UpdateUserMutation {
    async fn update_user(
        &self,
        ctx: &Context<'_>,
        input: UpdateUserInput,
    ) -> Result<UpdateUserResult> {
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let current_user = match self.require_authenticate_as_user(ctx).await {
            Ok(user) => user,
            Err(e) => return Ok(UpdateUserResult::AuthError(AuthError { message: e.to_string() })),
        };

        let (user, email_changed) = match users::update(db, &current_user, input.into()).await {
            Ok(r) => r,
            Err(e) => return Ok(user_error_to_result(e)),
        };

        if email_changed {
            if let Ok(email_service) = ctx.data::<EmailService>() {
                users::send_verification_email(db, email_service, user.id, &user.email).await;
            }
        }

        tracing::info!(user_id = %user.id, "user updated");
        Ok(UpdateUserResult::User(User {
            id: user.id,
            email: user.email,
            email_verified_at: user.email_verified_at,
            display_name: user.display_name,
            bio: user.bio,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;

    #[tokio::test]
    async fn test_update_user_updates_email() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("update_user");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);
        let new_email = generate_unique_email("update_user_new");

        let query = format!(
            r#"mutation {{ updateUser(input: {{ email: "{}" }}) {{
                ... on User {{ id email }}
                ... on AuthError {{ message }}
                ... on ValidationErrorType {{ message }}
            }} }}"#,
            new_email
        );

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert_eq!(data["updateUser"]["email"], new_email);

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_update_user_unauthenticated_returns_auth_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = r#"mutation { updateUser(input: { email: "new@example.com" }) {
            ... on AuthError { message }
            ... on User { email }
        } }"#;

        let res = schema.execute(Request::new(query)).await;
        let data = res.data.into_json().unwrap();
        assert!(data["updateUser"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_update_user_invalid_email_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("update_user_invalid");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = r#"mutation { updateUser(input: { email: "not-an-email" }) {
            ... on ValidationErrorType { message }
            ... on User { email }
        } }"#;

        let res = schema
            .execute(Request::new(query).data(services::authentication::Token::new(token)))
            .await;
        let data = res.data.into_json().unwrap();
        assert!(data["updateUser"]["message"].as_str().is_some());

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_update_user_taken_email_returns_validation_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email1 = generate_unique_email("update_taken_1");
        let email2 = generate_unique_email("update_taken_2");
        let user1 = create_test_user_with_password(&db, &email1, &valid_password()).await;
        let user2 = create_test_user_with_password(&db, &email2, &valid_password()).await;
        let token = create_access_token(&user1);

        let query = format!(
            r#"mutation {{ updateUser(input: {{ email: "{}" }}) {{
                __typename
                ... on ValidationErrorType {{ message }}
                ... on User {{ email }}
            }} }}"#,
            email2
        );

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        let data = res.data.into_json().unwrap();
        assert_eq!(data["updateUser"]["__typename"], "ValidationErrorType");
        assert_eq!(data["updateUser"]["message"], "Email already in use");

        cleanup_test_user(&db, user1.id).await;
        cleanup_test_user(&db, user2.id).await;
    }

    #[tokio::test]
    async fn test_update_user_updates_display_name() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("update_display_name");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = format!(
            r#"mutation {{ updateUser(input: {{ email: "{}", displayName: "Test Name" }}) {{
                ... on User {{ displayName bio }}
                ... on AuthError {{ message }}
            }} }}"#,
            email
        );

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert_eq!(data["updateUser"]["displayName"], "Test Name");

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_update_user_updates_bio() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("update_bio");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let token = create_access_token(&user);

        let query = format!(
            r#"mutation {{ updateUser(input: {{ email: "{}", bio: "My bio" }}) {{
                ... on User {{ displayName bio }}
                ... on AuthError {{ message }}
            }} }}"#,
            email
        );

        let res = schema
            .execute(Request::new(&query).data(services::authentication::Token::new(token)))
            .await;
        assert!(res.errors.is_empty(), "Errors: {:?}", res.errors);
        let data = res.data.into_json().unwrap();
        assert_eq!(data["updateUser"]["bio"], "My bio");

        cleanup_test_user(&db, user.id).await;
    }
}
