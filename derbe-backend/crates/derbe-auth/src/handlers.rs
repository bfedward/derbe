use axum::{Json, extract::State, http::StatusCode};
use axum_extra::extract::CookieJar;
use derbe_core::error::AppError;
use derbe_core::state::AppState;
use serde_json::{Value, json};
use validator::Validate;

use crate::{
    dto::{LoginRequest, SetPasswordRequest},
    middleware::session_claims,
    model::CurrentUser,
    service,
};

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(input): Json<LoginRequest>,
) -> Result<(CookieJar, Json<Value>), AppError> {
    let token = service::login(input, &state).await?;
    let jar = jar.add(service::session_cookie(token, &state));
    Ok((jar, Json(json!({"ok": true}))))
}

pub async fn set_password(
    State(state): State<AppState>,
    Json(input): Json<SetPasswordRequest>,
) -> Result<StatusCode, AppError> {
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;
    service::set_password(input, &state).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Json<CurrentUser>, AppError> {
    let claims = session_claims(&jar, &state)?;
    let user = service::get_current_user(claims.sub, &state).await?;
    Ok(Json(user))
}

pub async fn logout(jar: CookieJar) -> (CookieJar, Json<Value>) {
    (
        jar.add(service::expired_session_cookie()),
        Json(json!({"ok": true})),
    )
}
