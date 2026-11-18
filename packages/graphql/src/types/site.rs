use async_graphql::SimpleObject;
use chrono::NaiveDateTime;
use uuid::Uuid;

#[derive(SimpleObject)]
pub struct Site {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub site_title: Option<String>,
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<models::sites::Model> for Site {
    fn from(s: models::sites::Model) -> Self {
        Site {
            id: s.id,
            name: s.name,
            slug: s.slug,
            site_title: s.site_title,
            display_name: s.display_name,
            bio: s.bio,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}
