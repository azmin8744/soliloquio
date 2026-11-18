use crate::authentication::refresh_token::{cleanup_expired_tokens, revoke_all_refresh_tokens};
use crate::email::EmailService;
use crate::validation::field_validators::FieldValidator;
use crate::validation::input_validator::{InputValidator, ValidationErrors};
use crate::verification_token::{self, TokenKind};
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use repositories::UserModel as Model;
use repositories::UserRepository;
use sea_orm::{DatabaseConnection, TransactionTrait};
use std::fmt;
use uuid::Uuid;

const EMAIL_VERIFICATION_TTL_SECS: i64 = 86400;

#[derive(Debug, PartialEq)]
pub enum UserError {
    Validation(String),
    InvalidCredentials,
    InvalidToken(String),
    EmailTaken,
    RegistrationDisabled,
    Internal(String),
    Db(String),
}

impl fmt::Display for UserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UserError::InvalidCredentials => f.write_str("Email or password incorrect"),
            UserError::EmailTaken => f.write_str("Email already in use"),
            UserError::RegistrationDisabled => f.write_str("Registration is disabled"),
            UserError::Validation(m)
            | UserError::InvalidToken(m)
            | UserError::Internal(m)
            | UserError::Db(m) => f.write_str(m),
        }
    }
}

pub struct SignUpInput {
    pub email: String,
    pub password: String,
}

pub struct SignInInput {
    pub email: String,
    pub password: String,
}

pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

pub struct UpdateUserInput {
    pub email: String,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

fn finish(errors: ValidationErrors) -> Result<(), ValidationErrors> {
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

impl InputValidator for SignUpInput {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        FieldValidator::validate_max_length(&self.email, "email", 254, &mut errors);
        FieldValidator::validate_email(&self.email, &mut errors);
        FieldValidator::validate_password_field(&self.password, "password", &mut errors);
        finish(errors)
    }
}

impl InputValidator for SignInInput {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        FieldValidator::validate_required_string(&self.email, "email", &mut errors);
        FieldValidator::validate_required_string(&self.password, "password", &mut errors);
        finish(errors)
    }
}

impl InputValidator for ChangePasswordInput {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        FieldValidator::validate_required_string(
            &self.current_password,
            "current_password",
            &mut errors,
        );
        FieldValidator::validate_password_field(&self.new_password, "new_password", &mut errors);
        FieldValidator::validate_passwords_different(
            &self.current_password,
            &self.new_password,
            &mut errors,
        );
        finish(errors)
    }
}

impl InputValidator for UpdateUserInput {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        FieldValidator::validate_max_length(&self.email, "email", 254, &mut errors);
        FieldValidator::validate_email(&self.email, &mut errors);
        if let Some(ref v) = self.display_name {
            FieldValidator::validate_max_length(v, "display_name", 100, &mut errors);
        }
        if let Some(ref v) = self.bio {
            FieldValidator::validate_max_length(v, "bio", 1000, &mut errors);
        }
        finish(errors)
    }
}

fn to_validation_error(errors: ValidationErrors) -> UserError {
    UserError::Validation(errors.into_values().flatten().collect::<Vec<_>>().join(", "))
}

fn validate(input: &impl InputValidator) -> Result<(), UserError> {
    input.validate().map_err(to_validation_error)
}

fn hash_password(password: &str) -> Result<String, UserError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| UserError::Internal("Failed to hash password".into()))
}

/// Ok(true) = match. Err = stored hash unparsable.
fn verify_password(password: &str, hash: &str) -> Result<bool, UserError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|_| UserError::Internal("Invalid password hash in database".into()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

pub async fn sign_up(
    db: &DatabaseConnection,
    input: SignUpInput,
    single_user_mode: bool,
) -> Result<Model, UserError> {
    validate(&input)?;
    // fail closed: count error must not open registration
    if single_user_mode
        && UserRepository::count(db)
            .await
            .map_err(|e| UserError::Db(e.to_string()))?
            >= 1
    {
        return Err(UserError::RegistrationDisabled);
    }
    let hash = hash_password(&input.password)?;
    UserRepository::create(db, Uuid::new_v4(), input.email, hash)
        .await
        .map_err(UserError::Db)
}

/// Credential check for sign in.
pub async fn authenticate(db: &DatabaseConnection, input: SignInInput) -> Result<Model, UserError> {
    validate(&input)?;
    let user = UserRepository::find_by_email_for_login(db, &input.email)
        .await
        .map_err(|e| UserError::Db(e.to_string()))?
        .ok_or(UserError::InvalidCredentials)?;
    if !verify_password(&input.password, &user.password)? {
        return Err(UserError::InvalidCredentials);
    }
    Ok(user)
}

/// Also revokes all refresh tokens.
pub async fn change_password(
    db: &DatabaseConnection,
    user: &Model,
    input: ChangePasswordInput,
) -> Result<(), UserError> {
    validate(&input)?;
    if !verify_password(&input.current_password, &user.password)? {
        return Err(UserError::Validation("Current password is incorrect".into()));
    }
    let hash = hash_password(&input.new_password)?;
    UserRepository::update_password(db, user.id, hash)
        .await
        .map_err(UserError::Db)?;
    if revoke_all_refresh_tokens(db, user.id).await.is_err() {
        tracing::warn!("failed to revoke refresh tokens on password change");
    }
    let _ = cleanup_expired_tokens(db).await;
    Ok(())
}

fn db_err(e: sea_orm::DbErr) -> UserError {
    UserError::Db(e.to_string())
}

fn token_err(e: verification_token::TokenError) -> UserError {
    match e {
        verification_token::TokenError::Invalid(m) => UserError::InvalidToken(m),
        verification_token::TokenError::Db(m) => UserError::Db(m),
    }
}

/// Returns user id. Also revokes all refresh tokens.
/// Password checked before token so a weak pw doesn't consume it.
pub async fn reset_password(
    db: &DatabaseConnection,
    token: &str,
    new_password: &str,
) -> Result<Uuid, UserError> {
    let mut errors = ValidationErrors::new();
    FieldValidator::validate_password_field(new_password, "new_password", &mut errors);
    finish(errors).map_err(to_validation_error)?;
    let hash = hash_password(new_password)?;
    // consume + update in one txn: failed update keeps token usable
    let txn = db.begin().await.map_err(db_err)?;
    let record = verification_token::consume_token(&txn, token, TokenKind::PasswordReset)
        .await
        .map_err(token_err)?;
    UserRepository::update_password(&txn, record.user_id, hash)
        .await
        .map_err(UserError::Db)?;
    txn.commit().await.map_err(db_err)?;
    if revoke_all_refresh_tokens(db, record.user_id).await.is_err() {
        tracing::warn!("failed to revoke refresh tokens on password reset");
    }
    let _ = cleanup_expired_tokens(db).await;
    Ok(record.user_id)
}

/// Returns user id.
pub async fn verify_email(db: &DatabaseConnection, token: &str) -> Result<Uuid, UserError> {
    let txn = db.begin().await.map_err(db_err)?;
    let record = verification_token::consume_token(&txn, token, TokenKind::EmailVerification)
        .await
        .map_err(token_err)?;
    UserRepository::verify_email(&txn, record.user_id)
        .await
        .map_err(UserError::Db)?;
    txn.commit().await.map_err(db_err)?;
    let _ = verification_token::cleanup_expired(db).await;
    Ok(record.user_id)
}

/// Returns (updated user, email_changed).
pub async fn update(
    db: &DatabaseConnection,
    user: &Model,
    input: UpdateUserInput,
) -> Result<(Model, bool), UserError> {
    validate(&input)?;
    let existing = UserRepository::find_by_email(db, &input.email)
        .await
        .map_err(|e| UserError::Db(e.to_string()))?;
    if existing.is_some_and(|u| u.id != user.id) {
        return Err(UserError::EmailTaken);
    }
    let email_changed = user.email != input.email;
    let updated = UserRepository::update_email(db, user.clone(), input.email, email_changed)
        .await
        .map_err(UserError::Db)?;
    if input.display_name.is_none() && input.bio.is_none() {
        return Ok((updated, email_changed));
    }
    let updated = UserRepository::update_profile(db, user.id, input.display_name, input.bio)
        .await
        .map_err(UserError::Db)?;
    Ok((updated, email_changed))
}

pub async fn get(db: &DatabaseConnection, id: Uuid) -> Result<Option<Model>, UserError> {
    UserRepository::find_by_id(db, id)
        .await
        .map_err(|e| UserError::Db(e.to_string()))
}

/// Oldest first.
pub async fn list_all(db: &DatabaseConnection) -> Result<Vec<Model>, UserError> {
    UserRepository::list_all(db)
        .await
        .map_err(|e| UserError::Db(e.to_string()))
}

pub async fn find_by_email(
    db: &DatabaseConnection,
    email: &str,
) -> Result<Option<Model>, UserError> {
    UserRepository::find_by_email(db, email)
        .await
        .map_err(|e| UserError::Db(e.to_string()))
}

/// Best effort; failures logged only.
pub async fn send_verification_email(
    db: &DatabaseConnection,
    email_service: &EmailService,
    user_id: Uuid,
    email: &str,
) {
    match verification_token::create_token(
        db,
        user_id,
        TokenKind::EmailVerification,
        EMAIL_VERIFICATION_TTL_SECS,
    )
    .await
    {
        Ok(raw) => {
            if let Err(e) = email_service.send_email_verification(email, &raw).await {
                tracing::warn!(user_id = %user_id, error = %e, "failed to send verification email");
            }
        }
        Err(e) => {
            tracing::warn!(user_id = %user_id, error = %e, "failed to create verification token")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::*;

    #[test]
    fn test_signup_input_validation() {
        let ok = SignUpInput {
            email: "test@example.com".into(),
            password: "SecureP@ssw0rd123!".into(),
        };
        assert!(ok.validate().is_ok());
        let bad_email = SignUpInput { email: "not-an-email".into(), ..ok };
        assert!(bad_email.validate().is_err());
        let bad_pw = SignUpInput {
            email: "test@example.com".into(),
            password: "short".into(),
        };
        assert!(bad_pw.validate().is_err());
    }

    #[test]
    fn test_signin_input_validation() {
        let ok = SignInInput {
            email: "test@example.com".into(),
            password: "anypassword".into(),
        };
        assert!(ok.validate().is_ok());
        let empty_email = SignInInput { email: "".into(), ..ok };
        assert!(empty_email.validate().is_err());
        let empty_pw = SignInInput {
            email: "test@example.com".into(),
            password: "".into(),
        };
        assert!(empty_pw.validate().is_err());
    }

    #[test]
    fn test_change_password_input_validation() {
        let ok = ChangePasswordInput {
            current_password: "OldP@ssw0rd123!".into(),
            new_password: "NewSecureP@ssw0rd456!".into(),
        };
        assert!(ok.validate().is_ok());
        let same = ChangePasswordInput {
            current_password: "SameP@ssw0rd123!".into(),
            new_password: "SameP@ssw0rd123!".into(),
        };
        assert!(same.validate().is_err());
        let weak = ChangePasswordInput {
            current_password: "OldP@ssw0rd123!".into(),
            new_password: "weak".into(),
        };
        assert!(weak.validate().is_err());
    }

    #[test]
    fn test_update_input_counts_chars_not_bytes() {
        // 100 Japanese chars = 300 bytes; must pass
        let ok = UpdateUserInput {
            email: "a@example.com".into(),
            display_name: Some("あ".repeat(100)),
            bio: Some("あ".repeat(1000)),
        };
        assert!(ok.validate().is_ok());
        let ng = UpdateUserInput { display_name: Some("あ".repeat(101)), ..ok };
        assert!(ng.validate().is_err());
    }

    #[test]
    fn test_validate_joins_messages() {
        let input = SignInInput { email: "".into(), password: "x".into() };
        assert_eq!(
            validate(&input),
            Err(UserError::Validation("email cannot be empty".into()))
        );
    }

    #[test]
    fn test_hash_then_verify() {
        let h = hash_password("SecureP@ssw0rd123!").unwrap();
        assert!(h.starts_with("$argon2"));
        assert_eq!(verify_password("SecureP@ssw0rd123!", &h), Ok(true));
        assert_eq!(verify_password("wrong", &h), Ok(false));
        assert!(matches!(verify_password("x", "garbage"), Err(UserError::Internal(_))));
    }

    #[tokio::test]
    async fn test_authenticate_wrong_password_is_invalid_credentials() {
        let db = setup_test_db().await;
        let email = format!("svc_auth_{}@example.com", Uuid::new_v4());
        let hash = hash_password("SecureP@ssw0rd123!").unwrap();
        let user = create_test_user(&db, &email, &hash).await;

        let res = authenticate(
            &db,
            SignInInput { email: email.clone(), password: "Wrong".into() },
        )
        .await;
        assert_eq!(res, Err(UserError::InvalidCredentials));

        let ok = authenticate(
            &db,
            SignInInput { email, password: "SecureP@ssw0rd123!".into() },
        )
        .await
        .unwrap();
        assert_eq!(ok.id, user.id);

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_reset_password_token_single_use() {
        let db = setup_test_db().await;
        let email = format!("svc_reset_once_{}@example.com", Uuid::new_v4());
        let user = create_test_user(&db, &email, "x").await;
        let raw = verification_token::create_token(&db, user.id, TokenKind::PasswordReset, 60)
            .await
            .unwrap();

        let ok = reset_password(&db, &raw, "SecureP@ssw0rd123!").await;
        assert_eq!(ok, Ok(user.id));
        let again = reset_password(&db, &raw, "OtherP@ssw0rd456!").await;
        assert!(matches!(again, Err(UserError::InvalidToken(_))));

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_verify_email_token_single_use() {
        let db = setup_test_db().await;
        let email = format!("svc_verify_once_{}@example.com", Uuid::new_v4());
        let user = create_test_user(&db, &email, "x").await;
        let raw = verification_token::create_token(&db, user.id, TokenKind::EmailVerification, 60)
            .await
            .unwrap();

        assert_eq!(verify_email(&db, &raw).await, Ok(user.id));
        assert!(matches!(verify_email(&db, &raw).await, Err(UserError::InvalidToken(_))));

        cleanup_test_user(&db, user.id).await;
    }

    #[tokio::test]
    async fn test_update_rejects_taken_email() {
        let db = setup_test_db().await;
        let a = create_test_user(&db, &format!("svc_upd_a_{}@example.com", Uuid::new_v4()), "x").await;
        let b = create_test_user(&db, &format!("svc_upd_b_{}@example.com", Uuid::new_v4()), "x").await;

        let res = update(
            &db,
            &a,
            UpdateUserInput { email: b.email.clone(), display_name: None, bio: None },
        )
        .await;
        assert_eq!(res, Err(UserError::EmailTaken));

        cleanup_test_user(&db, a.id).await;
        cleanup_test_user(&db, b.id).await;
    }

    #[tokio::test]
    async fn test_update_same_email_keeps_verified_and_sets_profile() {
        let db = setup_test_db().await;
        let u = create_test_user(&db, &format!("svc_upd_p_{}@example.com", Uuid::new_v4()), "x").await;
        let u = UserRepository::verify_email(&db, u.id).await.unwrap();
        assert!(u.email_verified_at.is_some());

        let (updated, changed) = update(
            &db,
            &u,
            UpdateUserInput {
                email: u.email.clone(),
                display_name: Some("名前".into()),
                bio: None,
            },
        )
        .await
        .unwrap();
        assert!(!changed);
        assert!(updated.email_verified_at.is_some());
        assert_eq!(updated.display_name.as_deref(), Some("名前"));

        cleanup_test_user(&db, u.id).await;
    }
}
