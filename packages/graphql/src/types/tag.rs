use async_graphql::SimpleObject;
use chrono::NaiveDateTime;
use uuid::Uuid;

#[derive(SimpleObject)]
pub struct Tag {
    pub id: Uuid,
    pub site_id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: NaiveDateTime,
}

impl From<models::tags::Model> for Tag {
    fn from(t: models::tags::Model) -> Self {
        Tag { id: t.id, site_id: t.site_id, name: t.name, slug: t.slug, created_at: t.created_at }
    }
}

#[derive(SimpleObject)]
pub struct DeletedTag {
    pub id: Uuid,
}
