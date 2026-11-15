use chrono::NaiveDateTime;
use models::api_keys::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::sea_query::Expr;
use sea_orm::*;

pub struct ApiKeyDao;

impl ApiKeyDao {
    pub async fn insert(db: &DatabaseConnection, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(db).await
    }

    pub async fn find_by_hash(
        db: &DatabaseConnection,
        key_hash: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::KeyHash.eq(key_hash))
            .one(db)
            .await
    }

    pub async fn set_last_used(
        db: &DatabaseConnection,
        id: Uuid,
        at: NaiveDateTime,
    ) -> Result<u64, DbErr> {
        let res = Entity::update_many()
            .col_expr(Column::LastUsedAt, Expr::value(at))
            .filter(Column::Id.eq(id))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }

    /// Sets `site_id` on user's keys lacking one. Returns rows affected.
    pub async fn assign_site_where_null<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        site_id: Uuid,
    ) -> Result<u64, DbErr> {
        let res = Entity::update_many()
            .col_expr(Column::SiteId, Expr::value(site_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::SiteId.is_null())
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    /// Returns rows affected.
    pub async fn delete_owned(
        db: &DatabaseConnection,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<u64, DbErr> {
        let res = Entity::delete_many()
            .filter(Column::Id.eq(id))
            .filter(Column::UserId.eq(user_id))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }

    /// Newest first.
    pub async fn list_by_user(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::UserId.eq(user_id))
            .order_by_desc(Column::CreatedAt)
            .all(db)
            .await
    }
}
