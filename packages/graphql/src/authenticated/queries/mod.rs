use async_graphql::MergedObject;
mod assets;
mod posts;
mod sites;
mod tags;
mod users;
mod webhooks;

#[derive(MergedObject, Default)]
pub struct Queries(
    users::UserQueries,
    posts::PostQueries,
    assets::AssetQueries,
    sites::SiteQueries,
    tags::TagQueries,
    webhooks::WebhookQueries,
);
