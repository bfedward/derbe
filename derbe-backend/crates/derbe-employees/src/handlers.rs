use std::str::FromStr;

use axum::{
    Extension, Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use axum_extra::extract::Query;
use derbe_core::{
    access_control::{authorize, authorize_on},
    error::AppError,
    model::EmployeeRole,
    session::AuthenticatedUser,
    state::AppState,
};
use derbe_media::{profile_picture, upload};
use uuid::Uuid;
use validator::Validate;

use crate::{
    dto::{
        request::{EmployeeCreate, EmployeePageQuery, EmployeeUpdate},
        response::{EmployeePage, EmployeeProfileResponse, EmployeeResponse, EmployeeSummary},
    },
    permission::{self, EmployeePermission},
    service,
};

/// One page of the Organisation list, filtered. `axum_extra`'s `Query` reads repeated
/// parameters, such as `location_id=7&location_id=9`, into a `Vec`.
pub async fn list_employees(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Query(query): Query<EmployeePageQuery>,
) -> Result<Json<EmployeePage>, AppError> {
    authorize(&user, EmployeePermission::List)?;
    Ok(Json(service::page(&query, &state).await?))
}

/// Every employee, for pickers and the organisation chart.
pub async fn list_all_employees(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
) -> Result<Json<Vec<EmployeeSummary>>, AppError> {
    authorize(&user, EmployeePermission::List)?;
    Ok(Json(service::summaries(&state).await?))
}

pub async fn get_employee(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(unid): Path<String>,
) -> Result<Json<EmployeeResponse>, AppError> {
    let unid = Uuid::from_str(&unid).map_err(|_| AppError::InvalidUuid(unid))?;
    let target = service::get_access_by_id(unid, &state).await?;
    authorize_on(&user, &target, EmployeePermission::View)?;
    let employee = service::get_by_id(unid, &state).await?;
    Ok(Json(employee))
}

/// The logged-in employee's own profile. Every role may see their own, so there's no
/// permission check: the id comes from the session, never from the request.
pub async fn get_my_profile(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
) -> Result<Json<EmployeeProfileResponse>, AppError> {
    Ok(Json(service::get_profile(user.unid, &state).await?))
}

pub async fn create_employee(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Json(input): Json<EmployeeCreate>,
) -> Result<(StatusCode, Json<EmployeeResponse>), AppError> {
    permission::authorize_create(&user, &input)?;
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;

    let employee = service::create(input, user.unid, &state).await?;

    Ok((StatusCode::CREATED, Json(employee)))
}

pub async fn update_employee(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(unid): Path<String>,
    Json(input): Json<EmployeeUpdate>,
) -> Result<Json<EmployeeResponse>, AppError> {
    let employee_unid = Uuid::from_str(&unid).map_err(|_| AppError::InvalidUuid(unid))?;
    let employee = service::get_access_by_id(employee_unid, &state).await?;
    authorize_on(&user, &employee, EmployeePermission::Update)?;
    // Only an admin moves someone to a different manager.
    if user.role != EmployeeRole::Admin && input.manager_unid != employee.manager_unid {
        return Err(AppError::Forbidden);
    }
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;
    let employee = service::update(employee_unid, input, &state).await?;
    Ok(Json(employee))
}

pub async fn reset_password(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(unid): Path<String>,
) -> Result<StatusCode, AppError> {
    let employee_unid = Uuid::from_str(&unid).map_err(|_| AppError::InvalidUuid(unid))?;
    let target = service::get_access_by_id(employee_unid, &state).await?;
    authorize_on(&user, &target, EmployeePermission::ResetPassword)?;
    service::send_password_reset(employee_unid, user.unid, &state).await?;
    tracing::info!(by = %user.unid, employee = %employee_unid, "password reset link queued");
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_profile_picture(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(unid): Path<String>,
    mut multipart: Multipart,
) -> Result<StatusCode, AppError> {
    let employee_unid = Uuid::from_str(&unid).map_err(|_| AppError::InvalidUuid(unid))?;
    let target = service::get_access_by_id(employee_unid, &state).await?;
    authorize_on(&user, &target, EmployeePermission::SetProfilePicture)?;
    let file = upload::read_file(&mut multipart, profile_picture::TOO_LARGE).await?;
    service::set_profile_picture(employee_unid, user.unid, file, &state).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_profile_picture(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(unid): Path<String>,
) -> Result<StatusCode, AppError> {
    let employee_unid = Uuid::from_str(&unid).map_err(|_| AppError::InvalidUuid(unid))?;
    let target = service::get_access_by_id(employee_unid, &state).await?;
    authorize_on(&user, &target, EmployeePermission::SetProfilePicture)?;
    service::remove_profile_picture(employee_unid, &state).await?;
    Ok(StatusCode::NO_CONTENT)
}
