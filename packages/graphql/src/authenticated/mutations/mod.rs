use async_graphql::MergedObject;
mod assets;
mod posts;
mod sites;
mod tags;
mod users;
mod webhooks;

#[derive(MergedObject, Default)]
pub struct Mutations(
    posts::PostMutation,
    users::UserMutation,
    assets::AssetMutation,
    sites::SiteMutation,
    tags::TagMutation,
    webhooks::WebhookMutation,
);
