use crate::loaders;
use crate::utilities::markdown::{render_markdown_cached, MarkdownCache};
use async_graphql::{Context, Object, Result, SimpleObject};
use chrono::NaiveDateTime;
use services::posts;
use sea_orm::DatabaseConnection;
use uuid::Uuid;

pub struct PublicPost {
    pub id: Uuid,
    pub site_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub cover_image: Option<String>,
    pub markdown_content: String,
    pub first_published_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[Object]
impl PublicPost {
    async fn id(&self) -> Uuid { self.id }
    async fn title(&self) -> &str { &self.title }
    async fn description(&self) -> Option<&str> { self.description.as_deref() }
    async fn slug(&self) -> Option<&str> { self.slug.as_deref() }
    async fn cover_image(&self) -> Option<&str> { self.cover_image.as_deref() }
    async fn first_published_at(&self) -> Option<NaiveDateTime> { self.first_published_at }
    async fn created_at(&self) -> NaiveDateTime { self.created_at }
    async fn updated_at(&self) -> NaiveDateTime { self.updated_at }

    /// Rendered HTML content
    #[graphql(complexity = 5)]
    async fn content(&self, ctx: &Context<'_>) -> String {
        let default_cache = MarkdownCache::default();
        let cache = ctx.data::<MarkdownCache>().unwrap_or(&default_cache);
        render_markdown_cached(self.id, &self.markdown_content, cache)
    }

    #[graphql(complexity = 2)]
    async fn prev_post(&self, ctx: &Context<'_>) -> Result<Option<PublicPostSummary>> {
        let Some(pub_at) = self.first_published_at else { return Ok(None) };
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let post = posts::prev_published(db, self.site_id, pub_at)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        Ok(post.map(|p| PublicPostSummary {
            id: p.id,
            title: p.title,
            slug: p.slug,
            first_published_at: p.first_published_at,
        }))
    }

    #[graphql(complexity = 2)]
    async fn next_post(&self, ctx: &Context<'_>) -> Result<Option<PublicPostSummary>> {
        let Some(pub_at) = self.first_published_at else { return Ok(None) };
        let db = ctx.data::<DatabaseConnection>().unwrap();
        let post = posts::next_published(db, self.site_id, pub_at)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        Ok(post.map(|p| PublicPostSummary {
            id: p.id,
            title: p.title,
            slug: p.slug,
            first_published_at: p.first_published_at,
        }))
    }

    #[graphql(complexity = 2)]
    async fn tags(&self, ctx: &Context<'_>) -> Result<Vec<PublicTag>> {
        let list = loaders::tags_of(ctx, self.id).await?;
        Ok(list.into_iter().map(PublicTag::from).collect())
    }

    #[graphql(complexity = 3)]
    async fn author(&self, ctx: &Context<'_>) -> Result<PublicAuthor> {
        let site = loaders::site(ctx, self.site_id)
            .await?
            .ok_or_else(|| async_graphql::Error::new("Author not found"))?;
        Ok(site.into())
    }
}

#[derive(SimpleObject)]
pub struct PublicPostSummary {
    pub id: Uuid,
    pub title: String,
    pub slug: Option<String>,
    pub first_published_at: Option<NaiveDateTime>,
}

/// Site persona. `id` = site id.
#[derive(SimpleObject)]
pub struct PublicAuthor {
    pub id: Uuid,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

impl From<models::sites::Model> for PublicAuthor {
    fn from(s: models::sites::Model) -> Self {
        PublicAuthor { id: s.id, display_name: s.display_name, bio: s.bio }
    }
}

pub struct PublicTag {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    /// Precomputed by `tags` query; else batched via loader.
    pub post_count: Option<i64>,
}

impl From<models::tags::Model> for PublicTag {
    fn from(t: models::tags::Model) -> Self {
        PublicTag { id: t.id, name: t.name, slug: t.slug, post_count: None }
    }
}

#[Object]
impl PublicTag {
    async fn id(&self) -> Uuid { self.id }
    async fn name(&self) -> &str { &self.name }
    async fn slug(&self) -> &str { &self.slug }

    /// Published posts with this tag
    #[graphql(complexity = 2)]
    async fn post_count(&self, ctx: &Context<'_>) -> Result<i64> {
        if let Some(n) = self.post_count {
            return Ok(n);
        }
        loaders::published_count(ctx, self.id).await
    }
}
