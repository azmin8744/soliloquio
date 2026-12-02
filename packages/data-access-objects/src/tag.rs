use models::post_tags;
use models::tags::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::sea_query::{OnConflict, Query, SimpleExpr};
use sea_orm::*;

pub struct TagDao;

#[derive(Debug, FromQueryResult)]
pub struct TagWithCount {
    pub id: Uuid,
    pub site_id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: chrono::NaiveDateTime,
    pub post_count: i64,
}

impl TagDao {
    /// Name asc.
    pub async fn list_by_site(db: &DatabaseConnection, site_id: Uuid) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .order_by_asc(Column::Name)
            .all(db)
            .await
    }

    pub async fn find_by_id(db: &DatabaseConnection, id: Uuid) -> Result<Option<Model>, DbErr> {
        Entity::find_by_id(id).one(db).await
    }

    pub async fn find_by_site_slug(
        db: &DatabaseConnection,
        site_id: Uuid,
        slug: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Slug.eq(slug))
            .one(db)
            .await
    }

    pub async fn find_by_site_slugs<C: ConnectionTrait>(
        conn: &C,
        site_id: Uuid,
        slugs: Vec<String>,
    ) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::SiteId.eq(site_id))
            .filter(Column::Slug.is_in(slugs))
            .all(conn)
            .await
    }

    pub async fn insert(db: &DatabaseConnection, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(db).await
    }

    /// Skips rows conflicting on any unique index.
    pub async fn insert_many_ignore_conflicts<C: ConnectionTrait>(
        conn: &C,
        models: Vec<ActiveModel>,
    ) -> Result<(), DbErr> {
        if models.is_empty() {
            return Ok(());
        }
        Entity::insert_many(models)
            .on_conflict(OnConflict::new().do_nothing().to_owned())
            .try_insert()
            .exec(conn)
            .await
            .map(|_| ())
    }

    pub async fn update<C: ConnectionTrait>(db: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.update(db).await
    }

    pub async fn delete<C: ConnectionTrait>(db: &C, id: Uuid) -> Result<DeleteResult, DbErr> {
        Entity::delete_by_id(id).exec(db).await
    }

    /// Name asc.
    pub async fn find_by_post(db: &DatabaseConnection, post_id: Uuid) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .inner_join(post_tags::Entity)
            .filter(post_tags::Column::PostId.eq(post_id))
            .order_by_asc(Column::Name)
            .all(db)
            .await
    }

    /// `(post_id, tag)` for all given posts, tag name asc.
    pub async fn find_by_posts(
        db: &DatabaseConnection,
        post_ids: Vec<Uuid>,
    ) -> Result<Vec<(Uuid, Model)>, DbErr> {
        let rows = post_tags::Entity::find()
            .filter(post_tags::Column::PostId.is_in(post_ids))
            .find_also_related(Entity)
            .order_by_asc(Column::Name)
            .all(db)
            .await?;
        Ok(rows.into_iter().filter_map(|(pt, t)| t.map(|t| (pt.post_id, t))).collect())
    }

    /// `(tag_id, published post count)`; tags with no published posts omitted.
    pub async fn count_published_by_tags(
        db: &DatabaseConnection,
        tag_ids: Vec<Uuid>,
    ) -> Result<Vec<(Uuid, i64)>, DbErr> {
        post_tags::Entity::find()
            .select_only()
            .column(post_tags::Column::TagId)
            .column_as(post_tags::Column::PostId.count(), "post_count")
            .inner_join(models::posts::Entity)
            .filter(models::posts::Column::IsPublished.eq(true))
            .filter(post_tags::Column::TagId.is_in(tag_ids))
            .group_by(post_tags::Column::TagId)
            .into_tuple()
            .all(db)
            .await
    }

    /// Replaces post's tag set.
    pub async fn set_post_tags<C: ConnectionTrait>(
        conn: &C,
        post_id: Uuid,
        tag_ids: Vec<Uuid>,
    ) -> Result<(), DbErr> {
        post_tags::Entity::delete_many()
            .filter(post_tags::Column::PostId.eq(post_id))
            .exec(conn)
            .await?;
        if tag_ids.is_empty() {
            return Ok(());
        }
        let rows = tag_ids.into_iter().map(|tag_id| post_tags::ActiveModel {
            post_id: ActiveValue::set(post_id),
            tag_id: ActiveValue::set(tag_id),
        });
        post_tags::Entity::insert_many(rows).exec(conn).await.map(|_| ())
    }

    /// Tags with >=1 published post, name asc.
    pub async fn list_published_with_count(
        db: &DatabaseConnection,
        site_id: Uuid,
    ) -> Result<Vec<TagWithCount>, DbErr> {
        let stmt = Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT t.id, t.site_id, t.name, t.slug, t.created_at, COUNT(p.id) AS post_count
             FROM tags t
             JOIN post_tags pt ON pt.tag_id = t.id
             JOIN posts p ON p.id = pt.post_id AND p.is_published = true
             WHERE t.site_id = $1
             GROUP BY t.id
             ORDER BY t.name ASC",
            [site_id.into()],
        );
        TagWithCount::find_by_statement(stmt).all(db).await
    }
}

/// `posts.id IN (SELECT post_id FROM post_tags WHERE tag_id = ?)`
pub fn post_has_tag(tag_id: Uuid) -> SimpleExpr {
    models::posts::Column::Id.in_subquery(
        Query::select()
            .column(post_tags::Column::PostId)
            .from(post_tags::Entity)
            .and_where(post_tags::Column::TagId.eq(tag_id))
            .to_owned(),
    )
}
