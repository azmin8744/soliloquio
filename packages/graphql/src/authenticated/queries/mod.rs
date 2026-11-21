use async_graphql::MergedObject;
mod assets;
mod posts;
mod sites;
mod tags;
mod users;

#[derive(MergedObject, Default)]
pub struct Queries(
    users::UserQueries,
    posts::PostQueries,
    assets::AssetQueries,
    sites::SiteQueries,
    tags::TagQueries,
);
