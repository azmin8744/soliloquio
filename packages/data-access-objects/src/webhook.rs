use models::webhooks::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub struct WebhookDao;

impl WebhookDao {
    pub async fn insert<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.update(conn).await
    }

    pub async fn find_by_id<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<Option<Model>, DbErr> {
        Entity::find_by_id(id).one(conn).await
    }

    pub async fn find_by_ids<C: ConnectionTrait>(conn: &C, ids: Vec<Uuid>) -> Result<Vec<Model>, DbErr> {
        Entity::find().filter(Column::Id.is_in(ids)).all(conn).await
    }

    /// Oldest first.
    pub async fn list_by_site<C: ConnectionTrait>(conn: &C, site_id: Uuid) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .order_by_asc(Column::CreatedAt)
            .order_by_asc(Column::Id)
            .all(conn)
            .await
    }

    /// Locked `FOR UPDATE`, id order (no deadlock between writers).
    pub async fn list_enabled_by_site_for_update<C: ConnectionTrait>(
        conn: &C,
        site_id: Uuid,
    ) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Enabled.eq(true))
            .order_by_asc(Column::Id)
            .lock_exclusive()
            .all(conn)
            .await
    }

    /// Returns rows affected.
    pub async fn delete<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<u64, DbErr> {
        Ok(Entity::delete_by_id(id).exec(conn).await?.rows_affected)
    }
}
