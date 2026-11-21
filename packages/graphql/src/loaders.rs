//! Batch loaders; one DB query per resolver wave instead of per item.
//! Uncached, so safe to share across requests (registered on the schema).

use async_graphql::dataloader::{DataLoader, Loader};
use async_graphql::SchemaBuilder;
use models::sites::Model as SiteModel;
use models::tags::Model as TagModel;
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

type LoadError = Arc<String>;

fn err(e: impl ToString) -> LoadError {
    Arc::new(e.to_string())
}

/// post_id -> tags (name asc).
pub struct TagsByPost(DatabaseConnection);

impl Loader<Uuid> for TagsByPost {
    type Value = Vec<TagModel>;
    type Error = LoadError;

    async fn load(&self, keys: &[Uuid]) -> Result<HashMap<Uuid, Self::Value>, Self::Error> {
        services::tags::for_posts(&self.0, keys).await.map_err(err)
    }
}

/// tag_id -> published post count.
pub struct PublishedCountByTag(DatabaseConnection);

impl Loader<Uuid> for PublishedCountByTag {
    type Value = i64;
    type Error = LoadError;

    async fn load(&self, keys: &[Uuid]) -> Result<HashMap<Uuid, Self::Value>, Self::Error> {
        services::tags::published_counts(&self.0, keys).await.map_err(err)
    }
}

/// site_id -> site.
pub struct SiteById(DatabaseConnection);

impl Loader<Uuid> for SiteById {
    type Value = SiteModel;
    type Error = LoadError;

    async fn load(&self, keys: &[Uuid]) -> Result<HashMap<Uuid, Self::Value>, Self::Error> {
        let sites = services::sites::get_many(&self.0, keys).await.map_err(err)?;
        Ok(sites.into_iter().map(|s| (s.id, s)).collect())
    }
}

/// Registers all loaders on a schema.
pub fn register<Q, M, S>(builder: SchemaBuilder<Q, M, S>, db: &DatabaseConnection) -> SchemaBuilder<Q, M, S> {
    builder
        .data(DataLoader::new(TagsByPost(db.clone()), tokio::spawn))
        .data(DataLoader::new(PublishedCountByTag(db.clone()), tokio::spawn))
        .data(DataLoader::new(SiteById(db.clone()), tokio::spawn))
}

fn gql(e: LoadError) -> async_graphql::Error {
    async_graphql::Error::new(e.as_str())
}

pub async fn tags_of(ctx: &async_graphql::Context<'_>, post_id: Uuid) -> async_graphql::Result<Vec<TagModel>> {
    let l = ctx.data_unchecked::<DataLoader<TagsByPost>>();
    Ok(l.load_one(post_id).await.map_err(gql)?.unwrap_or_default())
}

pub async fn published_count(ctx: &async_graphql::Context<'_>, tag_id: Uuid) -> async_graphql::Result<i64> {
    let l = ctx.data_unchecked::<DataLoader<PublishedCountByTag>>();
    Ok(l.load_one(tag_id).await.map_err(gql)?.unwrap_or(0))
}

pub async fn site(ctx: &async_graphql::Context<'_>, id: Uuid) -> async_graphql::Result<Option<SiteModel>> {
    ctx.data_unchecked::<DataLoader<SiteById>>().load_one(id).await.map_err(gql)
}
