use crate::ownership::{verify_ownership, OwnedEntity};
use crate::tag::post_has_tag;
use chrono::NaiveDateTime;
use models::posts::{ActiveModel, Column, Entity, Model};
use models::prelude::Posts;
use sea_orm::entity::prelude::Uuid;
use sea_orm::sea_query::OnConflict;
use sea_orm::*;

impl OwnedEntity for Entity {
    type UserIdColumn = Column;
    fn user_id_column() -> Self::UserIdColumn {
        Column::UserId
    }
}

pub struct PostDao;

impl PostDao {
    pub async fn find_by_id<C: ConnectionTrait>(
        db: &C,
        id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find_by_id(id).one(db).await
    }

    pub async fn find_by_id_for_user<C: ConnectionTrait>(
        db: &C,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        verify_ownership::<Entity, _>(db, id, user_id).await
    }

    pub async fn find_paginated(
        db: &DatabaseConnection,
        site_id: Uuid,
        sort_col: Column,
        order: Order,
        filter: Option<Condition>,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        let mut q = Posts::find().filter(Column::SiteId.eq(site_id));

        if let Some(cond) = filter {
            q = q.filter(cond);
        }

        q.order_by(sort_col, order.clone())
            .order_by(Column::Id, order)
            .limit(limit)
            .all(db)
            .await
    }

    pub async fn insert<C: ConnectionTrait>(
        db: &C,
        model: ActiveModel,
    ) -> Result<Model, DbErr> {
        let res = Posts::insert(model).exec(db).await?;
        Self::find_inserted(db, res.last_insert_id).await
    }

    /// `None` if `(site_id, slug)` taken. No error raised, so safe inside a txn.
    pub async fn insert_unless_slug_taken<C: ConnectionTrait>(
        db: &C,
        model: ActiveModel,
    ) -> Result<Option<Model>, DbErr> {
        let res = Posts::insert(model)
            .on_conflict(OnConflict::columns([Column::SiteId, Column::Slug]).do_nothing().to_owned())
            .try_insert()
            .exec(db)
            .await?;
        match res {
            TryInsertResult::Inserted(r) => Self::find_inserted(db, r.last_insert_id).await.map(Some),
            TryInsertResult::Conflicted | TryInsertResult::Empty => Ok(None),
        }
    }

    async fn find_inserted<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<Model, DbErr> {
        Posts::find_by_id(id)
            .one(db)
            .await?
            .ok_or(DbErr::Custom("Inserted post not found".to_string()))
    }

    pub async fn update<C: ConnectionTrait>(
        db: &C,
        model: ActiveModel,
    ) -> Result<Model, DbErr> {
        Entity::update(model).exec(db).await
    }

    pub async fn delete<C: ConnectionTrait>(
        db: &C,
        model: ActiveModel,
    ) -> Result<DeleteResult, DbErr> {
        Entity::delete(model).exec(db).await
    }

    pub async fn count_published(
        db: &DatabaseConnection,
        site_id: Uuid,
        tag_id: Option<Uuid>,
    ) -> Result<u64, DbErr> {
        Posts::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::IsPublished.eq(true))
            .apply_if(tag_id, |q, t| q.filter(post_has_tag(t)))
            .count(db)
            .await
    }

    pub async fn find_paginated_published(
        db: &DatabaseConnection,
        site_id: Uuid,
        tag_id: Option<Uuid>,
        sort_col: Column,
        order: Order,
        limit: u64,
        offset: u64,
    ) -> Result<Vec<Model>, DbErr> {
        Posts::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::IsPublished.eq(true))
            .apply_if(tag_id, |q, t| q.filter(post_has_tag(t)))
            .order_by(sort_col, order.clone())
            .order_by(Column::Id, order)
            .limit(limit)
            .offset(offset)
            .all(db)
            .await
    }

    pub async fn find_published_by_id(
        db: &DatabaseConnection,
        site_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find_by_id(id)
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::IsPublished.eq(true))
            .one(db)
            .await
    }

    pub async fn find_published_by_slug(
        db: &DatabaseConnection,
        site_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Slug.eq(slug))
            .filter(Column::IsPublished.eq(true))
            .one(db)
            .await
    }

    pub async fn find_prev_published(
        db: &DatabaseConnection,
        site_id: Uuid,
        before: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::IsPublished.eq(true))
            .filter(Column::FirstPublishedAt.lt(before))
            .order_by_desc(Column::FirstPublishedAt)
            .one(db)
            .await
    }

    pub async fn find_next_published(
        db: &DatabaseConnection,
        site_id: Uuid,
        after: NaiveDateTime,
    ) -> Result<Option<Model>, DbErr> {
        Posts::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::IsPublished.eq(true))
            .filter(Column::FirstPublishedAt.gt(after))
            .order_by_asc(Column::FirstPublishedAt)
            .one(db)
            .await
    }

    pub async fn search_bm25(
        db: &DatabaseConnection,
        site_id: Uuid,
        q: &str,
    ) -> Result<Vec<Model>, DbErr> {
        Self::search_bm25_inner(db, site_id, q, false, None).await
    }

    pub async fn search_bm25_published(
        db: &DatabaseConnection,
        site_id: Uuid,
        q: &str,
        tag_id: Option<Uuid>,
    ) -> Result<Vec<Model>, DbErr> {
        Self::search_bm25_inner(db, site_id, q, true, tag_id).await
    }

    // filter in SQL so LIMIT applies to published rows only
    async fn search_bm25_inner(
        db: &DatabaseConnection,
        site_id: Uuid,
        q: &str,
        published_only: bool,
        tag_id: Option<Uuid>,
    ) -> Result<Vec<Model>, DbErr> {
        use sea_orm::{DbBackend, Statement};
        let stmt = Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT id, title, markdown_content, description, slug, cover_image, user_id, site_id,
                    is_published, first_published_at, created_at, updated_at
             FROM posts
             WHERE (title ||| $1 or markdown_content ||| $1 or description ||| $1) AND site_id = $2
               AND ($3 = false OR is_published = true)
               AND ($4::uuid IS NULL OR id IN (SELECT post_id FROM post_tags WHERE tag_id = $4))
             ORDER BY paradedb.score(id) DESC
             LIMIT 50",
            [q.into(), site_id.into(), published_only.into(), tag_id.into()],
        );
        Posts::find().from_raw_sql(stmt).all(db).await
    }
}
