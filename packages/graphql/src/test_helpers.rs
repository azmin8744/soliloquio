use async_graphql::{EmptySubscription, Schema};
use chrono::Utc;
use models::users;
use sea_orm::*;
use uuid::Uuid;

use crate::config::SingleUserMode;
use crate::authenticated::mutations::Mutations;
use crate::authenticated::queries::Queries;
use crate::utilities::MarkdownCache;

const DATABASE_URL: &str = "postgres://postgres:password@localhost:5432/soliloquio";

pub type TestSchema = Schema<Queries, Mutations, EmptySubscription>;

pub async fn setup_test_db() -> DatabaseConnection {
    dotenvy::dotenv().ok();
    Database::connect(DATABASE_URL)
        .await
        .expect("Failed to connect to test database")
}

pub fn create_test_schema(db: DatabaseConnection) -> TestSchema {
    let markdown_cache = MarkdownCache::new();
    let builder = Schema::build(Queries::default(), Mutations::default(), EmptySubscription);
    crate::loaders::register(builder, &db)
        .data(db)
        .data(markdown_cache)
        .data(SingleUserMode(false))
        .finish()
}

pub fn create_test_schema_single_user(db: DatabaseConnection) -> TestSchema {
    let markdown_cache = MarkdownCache::new();
    let builder = Schema::build(Queries::default(), Mutations::default(), EmptySubscription);
    crate::loaders::register(builder, &db)
        .data(db)
        .data(markdown_cache)
        .data(SingleUserMode(true))
        .finish()
}

pub async fn create_test_user_with_password(
    db: &DatabaseConnection,
    email: &str,
    password: &str,
) -> users::Model {
    use argon2::{
        password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
        Argon2,
    };

    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string();

    let user = users::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        email: ActiveValue::Set(email.to_string()),
        password: ActiveValue::Set(password_hash),
        created_at: ActiveValue::Set(Some(Utc::now().naive_utc())),
        updated_at: ActiveValue::Set(None),
        ..Default::default()
    };

    user.insert(db).await.expect("Failed to create test user")
}

/// User's default site id, created if missing.
pub async fn default_site_id(db: &DatabaseConnection, user_id: Uuid) -> Uuid {
    services::sites::ensure_default(db, user_id).await.unwrap().id
}

pub async fn mark_email_verified(db: &DatabaseConnection, user: users::Model) -> users::Model {
    let mut am = user.into_active_model();
    am.email_verified_at = ActiveValue::Set(Some(Utc::now().naive_utc()));
    am.update(db).await.expect("Failed to verify test user")
}

/// Deletes user's posts first (posts FKs don't cascade).
pub async fn cleanup_test_user(db: &DatabaseConnection, user_id: Uuid) {
    use models::posts;
    posts::Entity::delete_many()
        .filter(posts::Column::UserId.eq(user_id))
        .exec(db)
        .await
        .ok();
    users::Entity::delete_by_id(user_id).exec(db).await.ok();
}

pub async fn cleanup_test_user_by_email(db: &DatabaseConnection, email: &str) {
    if let Ok(Some(u)) = users::Entity::find().filter(users::Column::Email.eq(email)).one(db).await {
        cleanup_test_user(db, u.id).await;
    }
}

pub fn generate_unique_email(prefix: &str) -> String {
    format!("{}_{}_@example.com", prefix, Uuid::new_v4())
}

pub fn valid_password() -> String {
    "SecureP@ssw0rd123!".to_string()
}

pub async fn create_test_post(
    db: &DatabaseConnection,
    user_id: Uuid,
    title: &str,
    content: &str,
    is_published: bool,
) -> models::posts::Model {
    use models::posts;

    let first_published_at = if is_published {
        Some(chrono::Utc::now().naive_utc())
    } else {
        None
    };

    let post = posts::ActiveModel {
        id: ActiveValue::Set(Uuid::new_v4()),
        title: ActiveValue::Set(title.to_string()),
        markdown_content: ActiveValue::Set(Some(content.to_string())),
        user_id: ActiveValue::Set(user_id),
        site_id: ActiveValue::Set(default_site_id(db, user_id).await),
        is_published: ActiveValue::Set(is_published),
        first_published_at: ActiveValue::Set(first_published_at),
        created_at: ActiveValue::Set(chrono::Utc::now().naive_utc()),
        updated_at: ActiveValue::Set(chrono::Utc::now().naive_utc()),
        ..Default::default()
    };

    post.insert(db).await.expect("Failed to create test post")
}

pub async fn cleanup_test_post(db: &DatabaseConnection, post_id: Uuid) {
    use models::posts;
    posts::Entity::delete_by_id(post_id).exec(db).await.ok();
}

pub fn create_access_token(user: &models::users::Model) -> String {
    services::authentication::token::generate_token(user)
}

pub fn create_expired_access_token(user: &models::users::Model) -> String {
    use chrono::{Duration, Utc};
    use jsonwebtoken::{encode, EncodingKey, Header};
    use services::authentication::claims::Claims;

    dotenvy::dotenv().ok();
    let secret = std::env::var("TOKEN_SECRET").unwrap_or_else(|_| "secret".to_string());

    let expiration = Utc::now().checked_sub_signed(Duration::hours(1)).unwrap();

    let claims = Claims {
        iss: "localhost".to_string(),
        sub: user.id.to_string(),
        exp: expiration.timestamp(),
        iat: Utc::now().timestamp(),
        jti: Uuid::new_v4().to_string(),
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_ref()),
    )
    .unwrap()
}
