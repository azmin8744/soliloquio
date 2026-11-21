use crate::errors::{AuthError, DbError, NotFoundError, ValidationErrorType};
use crate::types::tag::{DeletedTag, Tag};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::DatabaseConnection;
use services::tags::{self, TagError};
use uuid::Uuid;

#[derive(InputObject)]
struct CreateTagInput {
    site_id: Uuid,
    name: String,
}

#[derive(InputObject)]
struct RenameTagInput {
    id: Uuid,
    name: String,
}

#[derive(InputObject)]
struct DeleteTagInput {
    id: Uuid,
}

#[derive(Union)]
pub enum TagMutationResult {
    Tag(Tag),
    DeletedTag(DeletedTag),
    ValidationError(ValidationErrorType),
    AuthError(AuthError),
    NotFoundError(NotFoundError),
    DbError(DbError),
}

fn err(e: TagError) -> TagMutationResult {
    let message = e.to_string();
    match e {
        TagError::NotFound | TagError::SiteNotFound => {
            TagMutationResult::NotFoundError(NotFoundError { message })
        }
        TagError::Validation(_) => TagMutationResult::ValidationError(ValidationErrorType { message }),
        TagError::Db(_) => TagMutationResult::DbError(DbError { message }),
    }
}

fn tag_result(r: Result<models::tags::Model, TagError>) -> TagMutationResult {
    r.map(|t| TagMutationResult::Tag(t.into())).unwrap_or_else(err)
}

#[derive(Default)]
pub struct TagMutation;

impl RequiresAuth for TagMutation {}

macro_rules! auth_or_return {
    ($self:ident, $ctx:ident) => {
        match $self.require_authenticate_as_user($ctx).await {
            Ok(u) => u,
            Err(e) => return Ok(TagMutationResult::AuthError(AuthError { message: e.to_string() })),
        }
    };
}

#[Object]
impl TagMutation {
    async fn create_tag(&self, ctx: &Context<'_>, input: CreateTagInput) -> Result<TagMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(tag_result(tags::create(db, user.id, input.site_id, &input.name).await))
    }

    /// Also regenerates slug
    async fn rename_tag(&self, ctx: &Context<'_>, input: RenameTagInput) -> Result<TagMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(tag_result(tags::rename(db, user.id, input.id, &input.name).await))
    }

    /// Detaches from all posts
    async fn delete_tag(&self, ctx: &Context<'_>, input: DeleteTagInput) -> Result<TagMutationResult> {
        let user = auth_or_return!(self, ctx);
        let db = ctx.data::<DatabaseConnection>().unwrap();
        Ok(match tags::delete(db, user.id, input.id).await {
            Ok(id) => TagMutationResult::DeletedTag(DeletedTag { id }),
            Err(e) => err(e),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::test_helpers::*;
    use async_graphql::Request;
    use serde_json::Value;
    use services::authentication::Token;

    async fn run(schema: &TestSchema, user: &models::users::Model, q: String) -> Value {
        let res = schema.execute(Request::new(q).data(Token::new(create_access_token(user)))).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        res.data.into_json().unwrap()
    }

    fn names(v: &Value) -> Vec<String> {
        v.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    }

    #[tokio::test]
    async fn test_post_tag_names_add_update_clear() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("tag_post");
        let user = mark_email_verified(&db, create_test_user_with_password(&db, &email, &valid_password()).await).await;
        let site_id = default_site_id(&db, user.id).await;

        let data = run(&schema, &user, format!(
            r#"mutation {{ addPost(newPost: {{ siteId: "{site_id}", title: "t", content: "c", tagNames: ["Rust", " rust ", "Web"] }}) {{
                ... on Post {{ id tags {{ name slug }} }} }} }}"#
        )).await;
        let id = data["addPost"]["id"].as_str().unwrap().to_string();
        assert_eq!(names(&data["addPost"]["tags"]), vec!["Rust", "Web"]);

        // omitted tagNames keeps tags
        let data = run(&schema, &user, format!(
            r#"mutation {{ updatePost(post: {{ id: "{id}", title: "t2", content: "c" }}) {{ ... on Post {{ tags {{ name }} }} }} }}"#
        )).await;
        assert_eq!(names(&data["updatePost"]["tags"]), vec!["Rust", "Web"]);

        let data = run(&schema, &user, format!(
            r#"mutation {{ updatePost(post: {{ id: "{id}", title: "t2", content: "c", tagNames: ["Go"] }}) {{ ... on Post {{ tags {{ name }} }} }} }}"#
        )).await;
        assert_eq!(names(&data["updatePost"]["tags"]), vec!["Go"]);

        let data = run(&schema, &user, format!(
            r#"mutation {{ updatePost(post: {{ id: "{id}", title: "t2", content: "c", tagNames: [] }}) {{ ... on Post {{ tags {{ name }} }} }} }}"#
        )).await;
        assert!(names(&data["updatePost"]["tags"]).is_empty());

        let data = run(&schema, &user, format!(r#"{{ tags(siteId: "{site_id}") {{ name }} }}"#)).await;
        assert_eq!(names(&data["tags"]), vec!["Go", "Rust", "Web"]);

        let data = run(&schema, &user, format!(
            r#"mutation {{ updatePost(post: {{ id: "{id}", title: "t2", content: "c", tagNames: ["+++"] }}) {{ __typename }} }}"#
        )).await;
        assert_eq!(data["updatePost"]["__typename"], "ValidationErrorType");

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_tag_crud_and_ownership() {
        let db = setup_test_db().await;
        let schema = create_test_schema(db.clone());
        let email = generate_unique_email("tag_crud");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let other_email = generate_unique_email("tag_crud_o");
        let other = create_test_user_with_password(&db, &other_email, &valid_password()).await;
        let site_id = default_site_id(&db, user.id).await;
        const R: &str = "__typename ... on Tag { id name slug } ... on ValidationErrorType { message }";

        let data = run(&schema, &user, format!(r#"mutation {{ createTag(input: {{ siteId: "{site_id}", name: "Web Dev" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["createTag"]["slug"], "web-dev");
        let id = data["createTag"]["id"].as_str().unwrap().to_string();

        let data = run(&schema, &user, format!(r#"mutation {{ createTag(input: {{ siteId: "{site_id}", name: "web dev" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["createTag"]["message"], "tag already exists");

        let data = run(&schema, &other, format!(r#"mutation {{ renameTag(input: {{ id: "{id}", name: "x" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["renameTag"]["__typename"], "NotFoundError");
        let data = run(&schema, &other, format!(r#"mutation {{ createTag(input: {{ siteId: "{site_id}", name: "x" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["createTag"]["__typename"], "NotFoundError");

        let res = schema
            .execute(Request::new(format!(r#"{{ tags(siteId: "{site_id}") {{ id }} }}"#)).data(Token::new(create_access_token(&other))))
            .await;
        assert_eq!(res.errors[0].message, "Site not found");

        let data = run(&schema, &user, format!(r#"mutation {{ renameTag(input: {{ id: "{id}", name: "日本語" }}) {{ {R} }} }}"#)).await;
        assert_eq!(data["renameTag"]["slug"], "日本語");

        let data = run(&schema, &other, format!(r#"mutation {{ deleteTag(input: {{ id: "{id}" }}) {{ __typename }} }}"#)).await;
        assert_eq!(data["deleteTag"]["__typename"], "NotFoundError");
        let data = run(&schema, &user, format!(r#"mutation {{ deleteTag(input: {{ id: "{id}" }}) {{ ... on DeletedTag {{ id }} }} }}"#)).await;
        assert_eq!(data["deleteTag"]["id"], id);

        cleanup_test_user(&db, user.id).await;
        cleanup_test_user(&db, other.id).await;
    }
}
