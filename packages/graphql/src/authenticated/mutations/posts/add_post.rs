use super::{AddPostInput, PostMutation, PostMutationResult, model_to_post_type, post_error_to_result};
use crate::errors::AuthError;
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, Result};
use sea_orm::*;
use services::posts::{self, PostError};

pub(super) async fn add_post(
    mutation: &PostMutation,
    ctx: &Context<'_>,
    new_post: AddPostInput,
) -> Result<PostMutationResult> {
    let user = match mutation.require_authenticate_as_user(ctx).await {
        Ok(user) => user,
        Err(e) => {
            return Ok(PostMutationResult::AuthError(AuthError {
                message: e.to_string(),
            }));
        }
    };

    let db = ctx.data::<DatabaseConnection>().unwrap();

    let site_id = new_post.site_id;
    match posts::create(db, &user, site_id, new_post.into()).await {
        Ok(p) => Ok(PostMutationResult::ChangedPost(model_to_post_type(&p))),
        Err(e) => {
            if matches!(e, PostError::Db(_)) {
                tracing::error!("failed to insert post");
            }
            Ok(post_error_to_result(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;

    #[tokio::test]
    async fn test_add_post_unauthenticated_returns_auth_error() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());

        let query = r#"mutation {
            addPost(newPost: { siteId: "00000000-0000-0000-0000-000000000000", title: "Test", content: "content" }) {
                ... on AuthError { message }
                ... on Post { id }
            }
        }"#;

        let res = schema.execute(Request::new(query)).await;
        let data = res.data.into_json().unwrap();

        assert!(data["addPost"]["message"].as_str().is_some());
    }

    #[tokio::test]
    async fn test_add_post_invalid_cover_image_returns_validation_error() {
        use services::authentication::Token;
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("add_validation");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let user = mark_email_verified(&db, user).await;

        let query = format!(
            r#"mutation {{
            addPost(newPost: {{ siteId: "{}", title: "Test", content: "c", coverImage: "not a url" }}) {{
                __typename
                ... on ValidationErrorType {{ message }}
            }}
        }}"#,
            default_site_id(&db, user.id).await
        );
        let res = schema
            .execute(Request::new(&query).data(Token::new(create_access_token(&user))))
            .await;
        let data = res.data.into_json().unwrap();

        assert_eq!(data["addPost"]["__typename"], "ValidationErrorType");
        assert_eq!(data["addPost"]["message"], "cover_image must be a valid URL");

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_add_post_to_other_users_site_returns_not_found() {
        use services::authentication::Token;
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let user = create_test_user_with_password(&db, &generate_unique_email("add_site_a"), &valid_password()).await;
        let user = mark_email_verified(&db, user).await;
        let other = create_test_user_with_password(&db, &generate_unique_email("add_site_b"), &valid_password()).await;

        let query = format!(
            r#"mutation {{ addPost(newPost: {{ siteId: "{}", title: "T", content: "c" }}) {{
                __typename
                ... on NotFoundError {{ message }}
            }} }}"#,
            default_site_id(&db, other.id).await
        );
        let res = schema
            .execute(Request::new(&query).data(Token::new(create_access_token(&user))))
            .await;
        let data = res.data.into_json().unwrap();
        assert_eq!(data["addPost"]["__typename"], "NotFoundError");
        assert_eq!(data["addPost"]["message"], "Site not found");

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }

    #[tokio::test]
    async fn test_add_post_sets_site_id() {
        use services::authentication::Token;
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let user = create_test_user_with_password(&db, &generate_unique_email("add_site_ok"), &valid_password()).await;
        let user = mark_email_verified(&db, user).await;
        let site = default_site_id(&db, user.id).await;

        let query = format!(
            r#"mutation {{ addPost(newPost: {{ siteId: "{site}", title: "T", content: "c" }}) {{
                ... on Post {{ siteId }}
            }} }}"#
        );
        let res = schema
            .execute(Request::new(&query).data(Token::new(create_access_token(&user))))
            .await;
        let data = res.data.into_json().unwrap();
        assert_eq!(data["addPost"]["siteId"], site.to_string());

        cleanup_test_user(&db, user.id).await;
    }
}
