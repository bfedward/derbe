use std::str::FromStr;

use axum::{
    Extension, Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::Redirect,
};
use axum_extra::extract::Query;
use derbe_core::{
    access_control::{authorize, authorize_on},
    error::AppError,
    model::{
        EmployeeAccess,
        LeaveStatus::{Accepted, Cancelled, MoreInfoReq, Pending, Rejected},
    },
    pagination::Page,
    session::AuthenticatedUser,
    state::AppState,
};
use derbe_employees as employees;
use derbe_media::{attachment, upload};
use uuid::Uuid;
use validator::Validate;

use crate::{
    dto::{
        request::{
            AllLeaveRequest, LeaveRequestCreate, LeaveRequestStatusUpdate, LeaveRequestUpdate,
            MyLeavePageQuery, TeamLeavePageQuery,
        },
        response::{
            AllLeaveResponse, AttachmentResponse, LeaveRequestDetailsResponse,
            LeaveRequestResponse, MyLeaveResponse, TeamLeaveResponse,
        },
    },
    permission::{LeaveRequestPermission, authorize_approve},
    service,
};

const MAX_ALL_LEAVE_DAYS: i64 = 30;

pub async fn get_my_leave(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Query(query): Query<MyLeavePageQuery>,
) -> Result<Json<Page<MyLeaveResponse>>, AppError> {
    authorize(&user, LeaveRequestPermission::List)?;
    Ok(Json(
        service::my_leave_page(user.unid, &query, &state).await?,
    ))
}

pub async fn get_team_leave(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Query(query): Query<TeamLeavePageQuery>,
) -> Result<Json<Page<TeamLeaveResponse>>, AppError> {
    authorize(&user, LeaveRequestPermission::ListTeam)?;
    Ok(Json(service::team_leave_page(&user, &query, &state).await?))
}

pub async fn get_all_leave(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Json(input): Json<AllLeaveRequest>,
) -> Result<Json<Vec<AllLeaveResponse>>, AppError> {
    authorize(&user, LeaveRequestPermission::List)?;
    let days = (input.date_to - input.date_from).num_days();
    if !(0..=MAX_ALL_LEAVE_DAYS).contains(&days) {
        return Err(AppError::ValidationFailed(
            "The range must be one month at most, and end on or after it starts.".to_owned(),
        ));
    }
    Ok(Json(service::get_all_leave(input, &state).await?))
}

pub async fn get_leave_request(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<LeaveRequestDetailsResponse>, AppError> {
    let leave_request = service::get_by_id(id, &state).await?;
    let target = employees::service::get_access_by_id(leave_request.employee_unid, &state).await?;
    authorize_on(&user, &target, LeaveRequestPermission::View)?;
    let names = service::get_names(id, &state).await?;

    // Only an undecided request can be decided or cancelled from this page.
    let undecided = leave_request.leave_status.is_undecided();
    let is_own = user.unid == target.unid;
    let can_decide = undecided && !is_own && authorize_approve(&user, &target).is_ok();
    let can_cancel = undecided && is_own;
    let can_resubmit = is_own && leave_request.leave_status == MoreInfoReq;

    let attachments = service::list_attachments(id, &state).await?;

    Ok(Json(LeaveRequestDetailsResponse {
        request: leave_request.into(),
        employee_name: names.employee_name,
        leave_type: names.leave_type,
        can_decide,
        can_cancel,
        can_resubmit,
        attachments,
        // Everyone who can see the request may change its attachments while it's undecided.
        can_change_attachments: undecided,
    }))
}

pub async fn create_leave_request(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Json(input): Json<LeaveRequestCreate>,
) -> Result<(StatusCode, Json<LeaveRequestResponse>), AppError> {
    let target = employees::service::get_access_by_id(input.employee_unid, &state).await?;
    authorize_on(&user, &target, LeaveRequestPermission::Create)?;
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;
    let leave_request = service::create(input, user.unid, &state).await?;
    Ok((StatusCode::CREATED, Json(leave_request.into())))
}

pub async fn update_leave_request(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<LeaveRequestUpdate>,
) -> Result<Json<LeaveRequestResponse>, AppError> {
    let leave_request = service::get_by_id(id, &state).await?;
    let target = employees::service::get_access_by_id(leave_request.employee_unid, &state).await?;
    authorize_on(&user, &target, LeaveRequestPermission::Update)?;
    if leave_request.leave_status != MoreInfoReq {
        return Err(AppError::ValidationFailed(
            "Only a request waiting for more information can be changed.".to_owned(),
        ));
    }
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;
    let leave_request = service::update(id, input, &state).await?;
    Ok(Json(leave_request.into()))
}

pub async fn update_leave_request_status(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(input): Json<LeaveRequestStatusUpdate>,
) -> Result<Json<LeaveRequestResponse>, AppError> {
    let leave_request = service::get_by_id(id, &state).await?;
    if !leave_request.leave_status.can_become(input.leave_status) {
        return Err(AppError::ValidationFailed(format!(
            "Cannot change a {} leave request to {}",
            leave_request.leave_status, input.leave_status
        )));
    }
    let target = employees::service::get_access_by_id(leave_request.employee_unid, &state).await?;
    let is_own = user.unid == target.unid;

    match input.leave_status {
        // Only the employee withdraws or re-submits their own request.
        Pending | Cancelled if is_own => {}
        Pending | Cancelled => return Err(AppError::Forbidden),
        // Deciding is for an admin or the employee's manager, never on their own request.
        Accepted | Rejected | MoreInfoReq if !is_own => authorize_approve(&user, &target)?,
        Accepted | Rejected | MoreInfoReq => return Err(AppError::Forbidden),
    }

    let leave_request = service::update_leave_request_status(id, input, user.unid, &state).await?;
    Ok(Json(leave_request.into()))
}

/// The employee a leave request belongs to, for permission checks.
async fn owner_of(id: i32, state: &AppState) -> Result<EmployeeAccess, AppError> {
    let leave_request = service::get_by_id(id, state).await?;
    employees::service::get_access_by_id(leave_request.employee_unid, state).await
}

fn parse_attachment_id(raw: String) -> Result<Uuid, AppError> {
    Uuid::from_str(&raw).map_err(|_| AppError::InvalidUuid(raw))
}

pub async fn add_attachment(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<AttachmentResponse>), AppError> {
    let owner = owner_of(id, &state).await?;
    authorize_on(&user, &owner, LeaveRequestPermission::ChangeAttachments)?;
    let file = upload::read_file(&mut multipart, attachment::TOO_LARGE).await?;
    let added = service::add_attachment(id, user.unid, file, &state).await?;
    Ok((StatusCode::CREATED, Json(added)))
}

pub async fn remove_attachment(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path((id, attachment_id)): Path<(i32, String)>,
) -> Result<StatusCode, AppError> {
    let attachment_id = parse_attachment_id(attachment_id)?;
    let owner = owner_of(id, &state).await?;
    authorize_on(&user, &owner, LeaveRequestPermission::ChangeAttachments)?;
    service::remove_attachment(id, attachment_id, &state).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends the browser to a 5-minute link to the file, which it then shows in the tab.
pub async fn open_attachment(
    Extension(user): Extension<AuthenticatedUser>,
    State(state): State<AppState>,
    Path((id, attachment_id)): Path<(i32, String)>,
) -> Result<Redirect, AppError> {
    let attachment_id = parse_attachment_id(attachment_id)?;
    let owner = owner_of(id, &state).await?;
    authorize_on(&user, &owner, LeaveRequestPermission::View)?;
    let link = service::attachment_link(id, attachment_id, &state).await?;
    Ok(Redirect::to(link.as_str()))
}
