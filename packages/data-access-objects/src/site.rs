use models::sites::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub struct SiteDao;

impl SiteDao {
    pub async fn insert<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn find_by_user_slug<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Slug.eq(slug))
            .one(conn)
            .await
    }
}
