use crate::errors::{AuthError, DbError, NotFoundError, ValidationErrorType};
use crate::types::post::{DeletedPost, Post as PostType};
use crate::utilities::requires_auth::RequiresAuth;
use async_graphql::{Context, InputObject, Object, Result, Union};
use sea_orm::entity::prelude::Uuid;
use services::posts::{PostError, PostInput};

mod add_post;
mod delete_post;
mod update_post;

#[derive(Union)]
pub enum PostMutationResult {
    ChangedPost(PostType),
    DeletedPost(DeletedPost),
    DbError(DbError),
    AuthError(AuthError),
    ValidationError(ValidationErrorType),
    NotFoundError(NotFoundError),
}

#[derive(InputObject)]
struct AddPostInput {
    site_id: Uuid,
    title: String,
    content: String,
    is_published: Option<bool>,
    description: Option<String>,
    slug: Option<String>,
    cover_image: Option<String>,
    /// Replaces post tags; omit to keep. Missing tags are created.
    tag_names: Option<Vec<String>>,
}

#[derive(InputObject)]
struct UpdatePostInput {
    id: Uuid,
    title: String,
    content: String,
    is_published: Option<bool>,
    description: Option<String>,
    slug: Option<String>,
    cover_image: Option<String>,
    /// Replaces post tags; omit to keep. Missing tags are created.
    tag_names: Option<Vec<String>>,
}

impl From<AddPostInput> for PostInput {
    fn from(i: AddPostInput) -> Self {
        PostInput {
            title: i.title,
            content: i.content,
            is_published: i.is_published,
            description: i.description,
            slug: i.slug,
            cover_image: i.cover_image,
            tag_names: i.tag_names,
        }
    }
}

impl From<UpdatePostInput> for PostInput {
    fn from(i: UpdatePostInput) -> Self {
        PostInput {
            title: i.title,
            content: i.content,
            is_published: i.is_published,
            description: i.description,
            slug: i.slug,
            cover_image: i.cover_image,
            tag_names: i.tag_names,
        }
    }
}

#[derive(InputObject)]
struct DeletePostInput {
    id: Uuid,
}

fn post_error_to_result(e: PostError) -> PostMutationResult {
    let message = e.to_string();
    match e {
        PostError::EmailNotVerified => PostMutationResult::AuthError(AuthError { message }),
        PostError::NotFound | PostError::SiteNotFound => {
            PostMutationResult::NotFoundError(NotFoundError { message })
        }
        PostError::Validation(_) => {
            PostMutationResult::ValidationError(ValidationErrorType { message })
        }
        PostError::Db(_) => PostMutationResult::DbError(DbError { message }),
    }
}

fn model_to_post_type(p: &models::posts::Model) -> PostType {
    PostType {
        id: p.id,
        site_id: p.site_id,
        title: p.title.clone(),
        markdown_content: p.markdown_content.clone().unwrap_or_default(),
        description: p.description.clone(),
        slug: p.slug.clone(),
        cover_image: p.cover_image.clone(),
        is_published: p.is_published,
        first_published_at: p.first_published_at,
        created_at: p.created_at,
        updated_at: p.updated_at,
    }
}

#[derive(Default)]
pub struct PostMutation;

impl RequiresAuth for PostMutation {}

#[Object]
impl PostMutation {
    async fn add_post(
        &self,
        ctx: &Context<'_>,
        new_post: AddPostInput,
    ) -> Result<PostMutationResult> {
        add_post::add_post(self, ctx, new_post).await
    }

    async fn update_post(
        &self,
        ctx: &Context<'_>,
        post: UpdatePostInput,
    ) -> Result<PostMutationResult> {
        update_post::update_post(self, ctx, post).await
    }

    async fn delete_post(
        &self,
        ctx: &Context<'_>,
        post: DeletePostInput,
    ) -> Result<PostMutationResult> {
        delete_post::delete_post(self, ctx, post).await
    }
}
