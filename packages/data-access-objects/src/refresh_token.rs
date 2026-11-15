use chrono::NaiveDateTime;
use models::refresh_tokens::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::sea_query::Expr;
use sea_orm::*;

pub struct RefreshTokenDao;

impl RefreshTokenDao {
    pub async fn insert(db: &DatabaseConnection, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(db).await
    }

    /// Unexpired token by hash.
    pub async fn find_valid_by_hash(
        db: &DatabaseConnection,
        token_hash: &str,
        now: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::TokenHash.eq(token_hash))
            .filter(Column::ExpiresAt.gt(now))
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

    pub async fn delete_by_hash(db: &DatabaseConnection, token_hash: &str) -> Result<u64, DbErr> {
        let res = Entity::delete_many()
            .filter(Column::TokenHash.eq(token_hash))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn delete_by_user(db: &DatabaseConnection, user_id: Uuid) -> Result<u64, DbErr> {
        let res = Entity::delete_many()
            .filter(Column::UserId.eq(user_id))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn delete_expired(db: &DatabaseConnection, now: NaiveDateTime) -> Result<u64, DbErr> {
        let res = Entity::delete_many()
            .filter(Column::ExpiresAt.lt(now))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }
}
