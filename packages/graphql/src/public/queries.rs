use super::types::{PublicAuthor, PublicPost};
use crate::types::sort::SortDirection;
use async_graphql::connection::{Connection, Edge, EmptyFields};
use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use sea_orm::*;
use services::api_keys as api_key_service;
use services::posts;
use models::sites::Model as SiteModel;
use sea_orm::entity::prelude::Uuid;

#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
pub enum PublicPostSortBy {
    #[graphql(name = "CREATED_AT")]
    CreatedAt,
    #[graphql(name = "UPDATED_AT")]
    UpdatedAt,
    #[graphql(name = "TITLE")]
    Title,
    #[graphql(name = "FIRST_PUBLISHED_AT")]
    FirstPublishedAt,
}

impl From<PublicPostSortBy> for posts::PostSortBy {
    fn from(v: PublicPostSortBy) -> Self {
        match v {
            PublicPostSortBy::CreatedAt => Self::CreatedAt,
            PublicPostSortBy::UpdatedAt => Self::UpdatedAt,
            PublicPostSortBy::Title => Self::Title,
            PublicPostSortBy::FirstPublishedAt => Self::FirstPublishedAt,
        }
    }
}

#[derive(SimpleObject, Default)]
struct PostConnectionExtra {
    page_number: Option<i32>,
    total_pages: Option<i32>,
}

pub struct PublicApiKey(pub String);

/// Site bound to `X-API-Key`.
async fn require_site(ctx: &Context<'_>) -> Result<SiteModel, async_graphql::Error> {
    let api_key_str = ctx
        .data::<PublicApiKey>()
        .map_err(|_| async_graphql::Error::new("Missing API key"))?;
    let db = ctx.data::<DatabaseConnection>().unwrap();
    api_key_service::validate(db, &api_key_str.0)
        .await
        .ok_or_else(|| async_graphql::Error::new("Invalid API key"))
}

fn model_to_public_post(p: &models::posts::Model) -> PublicPost {
    PublicPost {
        id: p.id,
        site_id: p.site_id,
        title: p.title.clone(),
        description: p.description.clone(),
        slug: p.slug.clone(),
        cover_image: p.cover_image.clone(),
        markdown_content: p.markdown_content.clone().unwrap_or_default(),
        first_published_at: p.first_published_at,
        created_at: p.created_at,
        updated_at: p.updated_at,
    }
}

#[derive(Default)]
pub struct PublicQueryRoot;

#[Object]
impl PublicQueryRoot {
    #[graphql(complexity = "first.unwrap_or(10) as usize * child_complexity")]
    async fn posts(
        &self,
        ctx: &Context<'_>,
        page: Option<i32>,
        first: Option<i32>,
        sort_by: Option<PublicPostSortBy>,
        sort_direction: Option<SortDirection>,
        search: Option<String>,
    ) -> Result<Connection<String, PublicPost, PostConnectionExtra, EmptyFields>> {
        let site_id = require_site(ctx).await?.id;
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let search = search.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if let Some(q) = search {
            let found = posts::search_published(db, site_id, q)
                .await
                .map_err(|e| async_graphql::Error::new(e.to_string()))?;
            let mut conn = Connection::with_additional_fields(false, false, PostConnectionExtra::default());
            for post in &found {
                conn.edges.push(Edge::new(post.id.to_string(), model_to_public_post(post)));
            }
            return Ok(conn);
        }

        let sort_by = sort_by.unwrap_or(PublicPostSortBy::CreatedAt);
        let sort_dir = sort_direction.unwrap_or(SortDirection::Desc);

        let result = posts::list_published(
            db,
            site_id,
            page,
            first,
            sort_by.into(),
            sort_dir.into(),
        )
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let extra = PostConnectionExtra {
            page_number: result.page_number.map(|n| n as i32),
            total_pages: result.total_pages.map(|n| n as i32),
        };
        let mut conn = Connection::with_additional_fields(result.has_previous_page, result.has_next_page, extra);
        for post in &result.posts {
            conn.edges.push(Edge::new(post.id.to_string(), model_to_public_post(post)));
        }
        Ok(conn)
    }

    async fn post(
        &self,
        ctx: &Context<'_>,
        id: Option<Uuid>,
        slug: Option<String>,
    ) -> Result<Option<PublicPost>> {
        let site_id = require_site(ctx).await?.id;
        let db = ctx.data::<DatabaseConnection>().unwrap();

        let post = if let Some(post_id) = id {
            posts::get_published(db, site_id, post_id).await
        } else if let Some(s) = slug {
            posts::get_published_by_slug(db, site_id, &s).await
        } else {
            return Err(async_graphql::Error::new("Provide id or slug"));
        }
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        Ok(post.as_ref().map(model_to_public_post))
    }

    async fn author(&self, ctx: &Context<'_>) -> Result<PublicAuthor> {
        Ok(PublicAuthor::from(require_site(ctx).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::PublicApiKey;
    use crate::public::build_public_schema;
    use crate::test_helpers::*;
    use crate::utilities::markdown::MarkdownCache;
    use async_graphql::Request;
    use services::api_keys;

    use models::posts;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set};
    use services::sites::{self, SiteInput};
    use uuid::Uuid;

    fn site_input(slug: &str, display_name: &str) -> SiteInput {
        SiteInput {
            name: slug.into(),
            slug: slug.into(),
            site_title: None,
            display_name: Some(display_name.into()),
            bio: Some(format!("{slug} bio")),
        }
    }

    async fn publish(db: &sea_orm::DatabaseConnection, user_id: Uuid, site_id: Uuid, title: &str, slug: &str) -> posts::Model {
        let now = chrono::Utc::now().naive_utc();
        posts::ActiveModel {
            id: Set(Uuid::new_v4()),
            title: Set(title.into()),
            markdown_content: Set(Some("c".into())),
            slug: Set(Some(slug.into())),
            user_id: Set(user_id),
            site_id: Set(site_id),
            is_published: Set(true),
            first_published_at: Set(Some(now)),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap()
    }

    async fn key_for(db: &sea_orm::DatabaseConnection, user_id: Uuid, site_id: Uuid) -> String {
        let (raw, hash) = api_keys::generate();
        api_keys::create(db, user_id, site_id, "t".into(), hash).await.unwrap();
        raw
    }

    #[tokio::test]
    async fn test_author_returns_key_site_profile() {
        let db = setup_test_db().await;
        let schema = build_public_schema(db.clone(), MarkdownCache::new());
        let email = generate_unique_email("public_author");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let site = sites::create(&db, user.id, site_input("a", "Alice A")).await.unwrap();
        let raw = key_for(&db, user.id, site.id).await;

        let res = schema
            .execute(Request::new("{ author { id displayName bio } }").data(PublicApiKey(raw)))
            .await;
        let data = res.data.into_json().unwrap();

        assert_eq!(data["author"]["id"], site.id.to_string());
        assert_eq!(data["author"]["displayName"], "Alice A");
        assert_eq!(data["author"]["bio"], "a bio");
        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_site_key_isolates_posts_slugs_and_adjacent() {
        let db = setup_test_db().await;
        let schema = build_public_schema(db.clone(), MarkdownCache::new());
        let email = generate_unique_email("public_iso");
        let user = create_test_user_with_password(&db, &email, &valid_password()).await;
        let a = sites::create(&db, user.id, site_input("a", "A")).await.unwrap();
        let b = sites::create(&db, user.id, site_input("b", "B")).await.unwrap();

        let a_about = publish(&db, user.id, a.id, "A about", "about").await;
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        let b_about = publish(&db, user.id, b.id, "B about", "about").await;
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        publish(&db, user.id, b.id, "B only", "b-only").await;
        let key_a = key_for(&db, user.id, a.id).await;
        let run = |q: String| {
            let schema = schema.clone();
            let key = key_a.clone();
            async move { schema.execute(Request::new(q).data(PublicApiKey(key))).await.data.into_json().unwrap() }
        };

        let data = run("{ posts { edges { node { title } } } }".into()).await;
        let titles: Vec<_> = data["posts"]["edges"].as_array().unwrap().iter().map(|e| e["node"]["title"].clone()).collect();
        assert_eq!(titles, vec!["A about"]);

        let data = run(r#"{ post(slug: "about") { id title author { displayName } prevPost { id } nextPost { id } } }"#.into()).await;
        assert_eq!(data["post"]["id"], a_about.id.to_string());
        assert_eq!(data["post"]["author"]["displayName"], "A");
        assert!(data["post"]["prevPost"].is_null());
        assert!(data["post"]["nextPost"].is_null());

        assert!(run(r#"{ post(slug: "b-only") { id } }"#.into()).await["post"].is_null());
        assert!(run(format!(r#"{{ post(id: "{}") {{ id }} }}"#, b_about.id)).await["post"].is_null());
        let data = run(r#"{ posts(search: "only") { edges { node { id } } } }"#.into()).await;
        assert!(data["posts"]["edges"].as_array().unwrap().is_empty());

        cleanup_test_user_by_email(&db, &email).await;
    }

    #[tokio::test]
    async fn test_author_without_key_errors() {
        let db = setup_test_db().await;
        let schema = build_public_schema(db, MarkdownCache::new());

        let res = schema.execute(Request::new("{ author { id } }")).await;

        assert_eq!(res.errors[0].message, "Missing API key");
    }
}
