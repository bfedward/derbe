use std::sync::LazyLock;

use axum_extra::extract::cookie::{Cookie, SameSite};
use derbe_core::configuration::AppEnvironment;
use derbe_core::error::AppError;
use derbe_core::model::EmployeeRole;
use derbe_core::state::AppState;
use secrecy::ExposeSecret;
use time::Duration;
use uuid::Uuid;

use crate::{
    dto::{LoginRequest, SetPasswordRequest},
    jwt::make_token,
    middleware::SESSION_COOKIE,
    model::CurrentUser,
    repository,
};

/// Checked when there's no real hash (unknown email, or no password set yet), so the
/// reply takes as long as a wrong password and doesn't reveal which emails exist.
static PLACEHOLDER_HASH: LazyLock<String> = LazyLock::new(|| {
    pwhash::bcrypt::hash("placeholder-password-never-matches").expect("bcrypt should hash")
});

pub async fn set_password(input: SetPasswordRequest, ctx: &AppState) -> Result<(), AppError> {
    let invalid = || AppError::ValidationFailed("This link is invalid or has expired.".to_owned());
    let password_hash = pwhash::bcrypt::hash(&input.password).map_err(|e| {
        tracing::error!("Failed to hash password: {e}");
        AppError::HashFailure
    })?;

    let mut tx = ctx.pool.begin().await?;

    // Marking it used in the same statement that checks it means a token can't be used twice,
    // even by two requests at the same moment.
    let employee_unid = sqlx::query_scalar!(
        r#"
            UPDATE employee_tokens
            SET used_at = now()
            WHERE token_hash = $1
              AND purpose = 'set_password'
              AND used_at IS NULL
              AND expires_at > now()
            RETURNING employee_unid
        "#,
        derbe_core::token::hash_token(&input.token)
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        tracing::warn!("set_password: no unused, unexpired set_password token matches");
        invalid()
    })?;

    let updated = sqlx::query!(
        r#"
            UPDATE employees
            SET password = $2,
                email_verified_at = COALESCE(email_verified_at, now()),
                updated_at = now()
            WHERE unid = $1 AND deleted_at IS NULL
        "#,
        employee_unid,
        password_hash
    )
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        tracing::warn!(%employee_unid, "set_password: token is valid but the employee is deleted");
        return Err(invalid());
    }

    // Any other outstanding invitation for this employee is no longer needed.
    sqlx::query!(
        "UPDATE employee_tokens SET used_at = now()
         WHERE employee_unid = $1 AND purpose = 'set_password' AND used_at IS NULL",
        employee_unid
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Checks the credentials and returns a session token.
pub async fn login(input: LoginRequest, ctx: &AppState) -> Result<String, AppError> {
    let invalid = || AppError::Unauthorized("invalid credentials");
    let credentials =
        repository::find_login_by_email(&input.email.trim().to_lowercase(), ctx).await?;

    let real_hash = credentials.as_ref().and_then(|c| c.password.as_deref());
    // Always do one bcrypt check, so every failure takes the same time.
    let password_matches =
        pwhash::unix::verify(&input.password, real_hash.unwrap_or(&PLACEHOLDER_HASH));

    let credentials = match credentials {
        Some(credentials) if real_hash.is_some() && password_matches => credentials,
        _ => return Err(invalid()),
    };

    make_token(credentials.unid, ctx.jwt_secret.expose_secret()).map_err(|e| {
        tracing::error!("jwt encode: {e}");
        AppError::TokenFailure
    })
}

pub async fn get_role(unid: Uuid, ctx: &AppState) -> Result<EmployeeRole, AppError> {
    repository::find_role_by_unid(unid, ctx)
        .await?
        .ok_or(AppError::Unauthorized("employee not found"))
}

pub async fn get_current_user(unid: Uuid, ctx: &AppState) -> Result<CurrentUser, AppError> {
    repository::find_current_user_by_unid(unid, ctx)
        .await?
        .ok_or(AppError::Unauthorized("user not found"))
}

pub fn session_cookie(token: String, ctx: &AppState) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token))
        .http_only(true)
        .secure(ctx.app_env == AppEnvironment::Production)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(Duration::days(30))
        .build()
}

pub fn expired_session_cookie() -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, ""))
        .http_only(true)
        .path("/")
        .max_age(Duration::seconds(0))
        .build()
}
