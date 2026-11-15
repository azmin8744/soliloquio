use chrono::NaiveDateTime;
use models::sea_orm_active_enums::TokenKind;
use models::verification_tokens::{ActiveModel, Column, Entity, Model};
use sea_orm::sea_query::Expr;
use sea_orm::*;

pub struct VerificationTokenDao;

impl VerificationTokenDao {
    pub async fn insert(db: &DatabaseConnection, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(db).await
    }

    /// Atomically mark unused, unexpired token as used. `None` if no such token.
    pub async fn consume<C: ConnectionTrait>(
        conn: &C,
        token_hash: &str,
        kind: TokenKind,
        now: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        let rows = Entity::update_many()
            .col_expr(Column::UsedAt, Expr::value(now))
            .filter(Column::TokenHash.eq(token_hash))
            .filter(Column::Kind.eq(kind))
            .filter(Column::UsedAt.is_null())
            .filter(Column::ExpiresAt.gt(now))
            .exec_with_returning(conn)
            .await?;
        Ok(rows.into_iter().next())
    }

    pub async fn delete_expired(db: &DatabaseConnection, now: NaiveDateTime) -> Result<u64, DbErr> {
        let res = Entity::delete_many()
            .filter(Column::ExpiresAt.lt(now))
            .exec(db)
            .await?;
        Ok(res.rows_affected)
    }
}
