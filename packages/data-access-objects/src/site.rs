use crate::ownership::{verify_ownership, OwnedEntity};
use models::sites::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

impl OwnedEntity for Entity {
    type UserIdColumn = Column;
    fn user_id_column() -> Self::UserIdColumn {
        Column::UserId
    }
}

pub struct SiteDao;

impl SiteDao {
    pub async fn insert<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update<C: ConnectionTrait>(db: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.update(db).await
    }

    pub async fn find_by_id<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Option<Model>, DbErr> {
        Entity::find_by_id(id).one(db).await
    }

    pub async fn find_by_ids(db: &DatabaseConnection, ids: Vec<Uuid>) -> Result<Vec<Model>, DbErr> {
        Entity::find().filter(Column::Id.is_in(ids)).all(db).await
    }

    pub async fn find_by_id_for_user<C: ConnectionTrait>(
        db: &C,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        verify_ownership::<Entity, _>(db, id, user_id).await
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

    /// Oldest first.
    pub async fn list_by_user(db: &DatabaseConnection, user_id: Uuid) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::UserId.eq(user_id))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id)
            .all(db)
            .await
    }
}
