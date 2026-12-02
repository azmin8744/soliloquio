use chrono::NaiveDateTime;
use models::sea_orm_active_enums::WebhookDeliveryStatus;
use models::webhook_deliveries::{ActiveModel, Column, Entity, Model};
use sea_orm::entity::prelude::Uuid;
use sea_orm::*;

pub struct WebhookDeliveryDao;

impl WebhookDeliveryDao {
    pub async fn insert<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update<C: ConnectionTrait>(conn: &C, model: ActiveModel) -> Result<Model, DbErr> {
        model.update(conn).await
    }

    pub async fn find_by_id<C: ConnectionTrait>(conn: &C, id: Uuid) -> Result<Option<Model>, DbErr> {
        Entity::find_by_id(id).one(conn).await
    }

    /// Unsent (`pending`, `attempts = 0`) row of `event_type`, locked `FOR UPDATE`.
    pub async fn find_unsent_for_update<C: ConnectionTrait>(
        conn: &C,
        webhook_id: Uuid,
        event_type: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::WebhookId.eq(webhook_id))
            .filter(Column::EventType.eq(event_type))
            .filter(Column::Status.eq(WebhookDeliveryStatus::Pending))
            .filter(Column::Attempts.eq(0))
            .order_by_asc(Column::CreatedAt)
            .lock_exclusive()
            .one(conn)
            .await
    }

    /// Due pending rows: `attempts += 1`, `next_attempt_at = lease_until`.
    /// `SKIP LOCKED` so concurrent workers don't double-claim.
    pub async fn claim_due<C: ConnectionTrait>(
        conn: &C,
        now: NaiveDateTime,
        lease_until: NaiveDateTime,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        let stmt = Statement::from_sql_and_values(
            DbBackend::Postgres,
            r#"update webhook_deliveries
               set attempts = attempts + 1, next_attempt_at = $1
               where id in (
                   select id from webhook_deliveries
                   where status = 'pending' and next_attempt_at <= $2
                   order by next_attempt_at
                   limit $3
                   for update skip locked
               )
               returning id"#,
            [lease_until.into(), now.into(), (limit as i64).into()],
        );
        // enum column can't decode from raw rows → re-fetch by id
        let ids: Vec<Uuid> = conn
            .query_all_raw(stmt)
            .await?
            .iter()
            .map(|r| r.try_get("", "id"))
            .collect::<Result<_, _>>()?;
        if ids.is_empty() {
            return Ok(vec![]);
        }
        Entity::find()
            .filter(Column::Id.is_in(ids))
            .order_by_asc(Column::CreatedAt)
            .all(conn)
            .await
    }

    /// Newest first.
    pub async fn list_recent<C: ConnectionTrait>(
        conn: &C,
        webhook_id: Uuid,
        limit: u64,
    ) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::WebhookId.eq(webhook_id))
            .order_by_desc(Column::CreatedAt)
            .order_by_desc(Column::Id)
            .limit(limit)
            .all(conn)
            .await
    }

    /// Returns rows deleted.
    pub async fn delete_created_before<C: ConnectionTrait>(
        conn: &C,
        before: NaiveDateTime,
    ) -> Result<u64, DbErr> {
        Ok(Entity::delete_many()
            .filter(Column::CreatedAt.lt(before))
            .exec(conn)
            .await?
            .rows_affected)
    }
}
