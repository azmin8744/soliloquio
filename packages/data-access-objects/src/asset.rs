use crate::ownership::{verify_ownership, OwnedEntity};
use chrono::NaiveDateTime;
use models::assets::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

impl OwnedEntity for Entity {
    type UserIdColumn = Column;
    fn user_id_column() -> Self::UserIdColumn {
        Column::UserId
    }
}

pub struct AssetDao;

impl AssetDao {
    pub async fn insert(db: &DatabaseConnection, model: ActiveModel) -> Result<Model, DbErr> {
        Entity::insert(model).exec_with_returning(db).await
    }

    /// Newest first. Keyset cursor on (created_at, id), both desc.
    pub async fn list_page(
        db: &DatabaseConnection,
        user_id: Uuid,
        after: Option<(NaiveDateTime, Uuid)>,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        let mut q = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id);

        if let Some((at, aid)) = after {
            q = q.filter(
                Condition::any()
                    .add(Column::CreatedAt.lt(at))
                    .add(
                        Condition::all()
                            .add(Column::CreatedAt.eq(at))
                            .add(Column::Id.lt(aid)),
                    ),
            );
        }

        q.limit(limit).all(db).await
    }

    pub async fn find_by_id_for_user(
        db: &DatabaseConnection,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        verify_ownership::<Entity, _>(db, id, user_id).await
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
}
