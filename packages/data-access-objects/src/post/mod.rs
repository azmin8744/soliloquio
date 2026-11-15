use crate::ownership::{verify_ownership, OwnedEntity};
use chrono::NaiveDateTime;
use models::posts::{ActiveModel, Column, Entity, Model};
use models::prelude::Posts;
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

impl OwnedEntity for Entity {
    type UserIdColumn = Column;
    fn user_id_column() -> Self::UserIdColumn {
        Column::UserId
    }
}

pub struct PostDao;

impl PostDao {
    pub async fn find_by_id(
        db: &DatabaseConnection,
        id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find_by_id(id).one(db).await
    }

    pub async fn find_by_id_for_user(
        db: &DatabaseConnection,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        verify_ownership::<Entity>(db, id, user_id).await
    }

    pub async fn find_paginated(
        db: &DatabaseConnection,
        user_id: Uuid,
        sort_col: Column,
        order: Order,
        filter: Option<Condition>,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        let mut q = Posts::find().filter(Column::UserId.eq(user_id));

        if let Some(cond) = filter {
            q = q.filter(cond);
        }

        q.order_by(sort_col, order.clone())
            .order_by(Column::Id, order)
            .limit(limit)
            .all(db)
            .await
    }

    pub async fn insert(
        db: &DatabaseConnection,
        model: ActiveModel,
    ) -> Result<Model, DbErr> {
        let res = Posts::insert(model).exec(db).await?;
        Posts::find_by_id(res.last_insert_id)
            .one(db)
            .await?
            .ok_or(DbErr::Custom("Inserted post not found".to_string()))
    }

    pub async fn update(
        db: &DatabaseConnection,
        model: ActiveModel,
    ) -> Result<Model, DbErr> {
        Entity::update(model).exec(db).await
    }

    pub async fn delete(
        db: &DatabaseConnection,
        model: ActiveModel,
    ) -> Result<DeleteResult, DbErr> {
        Entity::delete(model).exec(db).await
    }

    pub async fn count_published(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<u64, DbErr> {
        Posts::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::IsPublished.eq(true))
            .count(db)
            .await
    }

    pub async fn find_paginated_published(
        db: &DatabaseConnection,
        user_id: Uuid,
        sort_col: Column,
        order: Order,
        limit: u64,
        offset: u64,
    ) -> Result<Vec<Model>, DbErr> {
        Posts::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::IsPublished.eq(true))
            .order_by(sort_col, order.clone())
            .order_by(Column::Id, order)
            .limit(limit)
            .offset(offset)
            .all(db)
            .await
    }

    pub async fn find_published_by_id(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find_by_id(id)
            .filter(Column::UserId.eq(user_id))
            .filter(Column::IsPublished.eq(true))
            .one(db)
            .await
    }

    pub async fn find_published_by_slug(
        db: &DatabaseConnection,
        user_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Slug.eq(slug))
            .filter(Column::IsPublished.eq(true))
            .one(db)
            .await
    }

    pub async fn find_prev_published(
        db: &DatabaseConnection,
        user_id: Uuid,
        before: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::IsPublished.eq(true))
            .filter(Column::FirstPublishedAt.lt(before))
            .order_by_desc(Column::FirstPublishedAt)
            .one(db)
            .await
    }

    pub async fn find_next_published(
        db: &DatabaseConnection,
        user_id: Uuid,
        after: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::IsPublished.eq(true))
            .filter(Column::FirstPublishedAt.gt(after))
            .order_by_asc(Column::FirstPublishedAt)
            .one(db)
            .await
    }

    /// Sets `site_id` on user's posts lacking one. Returns rows affected.
    pub async fn assign_site_where_null<C: ConnectionTrait>(
        conn: &C,
        user_id: Uuid,
        site_id: Uuid,
    ) -> Result<u64, DbErr> {
        let res = Posts::update_many()
            .col_expr(Column::SiteId, sea_query::Expr::value(site_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::SiteId.is_null())
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn search_bm25(
        db: &DatabaseConnection,
        user_id: Uuid,
        q: &str,
    ) -> Result<Vec<Model>, DbErr> {
        Self::search_bm25_inner(db, user_id, q, false).await
    }

    pub async fn search_bm25_published(
        db: &DatabaseConnection,
        user_id: Uuid,
        q: &str,
    ) -> Result<Vec<Model>, DbErr> {
        Self::search_bm25_inner(db, user_id, q, true).await
    }

    // filter in SQL so LIMIT applies to published rows only
    async fn search_bm25_inner(
        db: &DatabaseConnection,
        user_id: Uuid,
        q: &str,
        published_only: bool,
    ) -> Result<Vec<Model>, DbErr> {
        use sea_orm::{DbBackend, Statement};
        let stmt = Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT id, title, markdown_content, description, slug, user_id,
                    is_published, first_published_at, created_at, updated_at
             FROM posts
             WHERE (title ||| $1 or markdown_content ||| $1 or description ||| $1) AND user_id = $2
               AND ($3 = false OR is_published = true)
             ORDER BY paradedb.score(id) DESC
             LIMIT 50",
            [q.into(), user_id.into(), published_only.into()],
        );
        Posts::find().from_raw_sql(stmt).all(db).await
    }
}
