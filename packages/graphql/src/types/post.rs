use crate::utilities::markdown::{render_markdown_cached, MarkdownCache};
use crate::types::tag::Tag;
use async_graphql::{Context, Object, Result, SimpleObject};
use chrono::NaiveDateTime;
use uuid::Uuid;

pub struct Post {
    pub id: Uuid,
    pub site_id: Uuid,
    pub title: String,
    pub markdown_content: String,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub cover_image: Option<String>,
    pub is_published: bool,
    pub first_published_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[Object]
impl Post {
    async fn id(&self) -> Uuid {
        self.id
    }

    async fn site_id(&self) -> Uuid {
        self.site_id
    }

    async fn title(&self) -> &String {
        &self.title
    }

    async fn is_published(&self) -> bool {
        self.is_published
    }

    async fn first_published_at(&self) -> Option<NaiveDateTime> {
        self.first_published_at
    }

    async fn created_at(&self) -> NaiveDateTime {
        self.created_at
    }

    async fn updated_at(&self) -> NaiveDateTime {
        self.updated_at
    }

    async fn description(&self) -> Option<&String> {
        self.description.as_ref()
    }

    async fn slug(&self) -> Option<&String> {
        self.slug.as_ref()
    }

    async fn cover_image(&self) -> Option<&String> {
        self.cover_image.as_ref()
    }

    /// Name asc
    async fn tags(&self, ctx: &Context<'_>) -> Result<Vec<Tag>> {
        let tags = crate::loaders::tags_of(ctx, self.id).await?;
        Ok(tags.into_iter().map(Tag::from).collect())
    }

    /// Returns the original markdown content for editing
    async fn markdown_content(&self) -> &String {
        &self.markdown_content
    }

    /// Returns the rendered HTML content for display
    async fn content(&self, ctx: &Context<'_>) -> String {
        let default_cache = MarkdownCache::default();
        let cache = ctx.data::<MarkdownCache>().unwrap_or(&default_cache);
        render_markdown_cached(self.id, &self.markdown_content, cache)
    }
}

#[derive(SimpleObject)]
pub struct DeletedPost {
    pub id: Uuid,
}
