use chrono::NaiveDate;
use derbe_core::{
    error::AppError,
    model::{EmployeeRole, LeaveStatus},
    pagination::{Page, clamp_page_size, split_page},
    session::AuthenticatedUser,
    state::AppState,
};
use derbe_email::{
    model::{EmailTemplate, LeaveRequestDecisionPayload, LeaveRequestSubmittedPayload},
    repository as email_repository,
};
use derbe_employees as employees;
use derbe_leave_types as leave_types;
use derbe_media::{
    attachment,
    repository::{self as media_repository, NewMediaFile},
    upload::Upload,
};
use url::Url;
use uuid::Uuid;

use crate::{
    dto::{
        request::{
            AllLeaveRequest, LeaveRequestCreate, LeaveRequestStatusUpdate, LeaveRequestUpdate,
            LeaveRequestValues, MyLeavePageQuery, MyLeaveRequest, TeamLeavePageQuery,
        },
        response::{AllLeaveResponse, AttachmentResponse, MyLeaveResponse, TeamLeaveResponse},
    },
    model::{LeaveRequest, LeaveRequestNames},
    repository,
};

pub async fn get_by_id(id: i32, ctx: &AppState) -> Result<LeaveRequest, AppError> {
    repository::get_by_id(id, ctx).await
}

pub async fn get_names(id: i32, ctx: &AppState) -> Result<LeaveRequestNames, AppError> {
    repository::get_names(id, ctx).await
}

pub async fn ensure_exists(id: i32, ctx: &AppState) -> Result<(), AppError> {
    repository::ensure_exists(id, ctx).await
}

pub async fn ensure_related_entities_exist(
    employee_unid: Uuid,
    leave_type_id: i32,
    ctx: &AppState,
) -> Result<(), AppError> {
    employees::service::ensure_exists(employee_unid, ctx).await?;
    leave_types::service::ensure_exists(leave_type_id, ctx).await?;
    Ok(())
}

pub async fn create(
    dto: LeaveRequestCreate,
    created_by: Uuid,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    validate_create(&dto, ctx).await?;
    let total_duration = requested_days(&dto.values)?;

    let mut tx = ctx.pool.begin().await?;
    let leave_request = repository::create(&mut tx, dto, total_duration).await?;
    let details = repository::get_email_details(&mut tx, leave_request.id, created_by).await?;

    match (details.manager_unid, details.manager_email.as_deref()) {
        // A manager filing leave for their own report doesn't need an email about it.
        (Some(manager), _) if manager == created_by => {}
        (Some(_), Some(manager_email)) => {
            let payload = LeaveRequestSubmittedPayload {
                request_id: leave_request.id,
                employee_name: details.employee_name,
                leave_type: details.leave_type,
                date_from: leave_request.date_from,
                date_to: leave_request.date_to,
                total_duration: leave_request.total_duration,
                notes: leave_request.notes.clone(),
            };
            email_repository::enqueue(
                &mut tx,
                &format!("leave-request:{}:created", leave_request.id),
                manager_email,
                EmailTemplate::LeaveRequestSubmitted,
                &payload,
            )
            .await?;
        }
        _ => tracing::warn!(
            leave_request_id = leave_request.id,
            "employee has no active manager, no submission email queued"
        ),
    }

    tx.commit().await?;
    Ok(leave_request)
}

pub async fn validate_create(dto: &LeaveRequestCreate, ctx: &AppState) -> Result<(), AppError> {
    ensure_related_entities_exist(dto.employee_unid, dto.leave_type_id, ctx).await?;
    validate_new_request(dto)?;
    Ok(())
}

pub fn validate_new_request(dto: &LeaveRequestCreate) -> Result<(), AppError> {
    if dto.leave_status != LeaveStatus::Pending {
        return Err(AppError::ValidationFailed(
            "New leave requests must have Pending status".to_owned(),
        ));
    }

    if dto.date_finalised.is_some() {
        return Err(AppError::ValidationFailed(
            "New leave requests cannot have a finalised date".to_owned(),
        ));
    };

    Ok(())
}

async fn validate_status_update_rules(
    id: i32,
    dto: &LeaveRequestStatusUpdate,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    let existing_entity = get_by_id(id, ctx).await?;

    if !&existing_entity.leave_status.can_become(dto.leave_status) {
        return Err(AppError::ValidationFailed(format!(
            "Cannot move from {} to {}",
            existing_entity.leave_status, dto.leave_status
        )));
    }

    Ok(existing_entity)
}

pub async fn get_my_leave(
    employee_unid: Uuid,
    my_leave_request: MyLeaveRequest,
    ctx: &AppState,
) -> Result<Vec<MyLeaveResponse>, AppError> {
    repository::get_my_leave(employee_unid, my_leave_request, ctx).await
}

/// Whose pending requests a user may decide: everyone's for an admin (`None`), a manager's
/// own reports.
fn team_scope(user: &AuthenticatedUser) -> Result<Option<Uuid>, AppError> {
    match user.role {
        EmployeeRole::Admin => Ok(None),
        EmployeeRole::Manager => Ok(Some(user.unid)),
        // The handler's permission check already rejects these. This is a second guard.
        EmployeeRole::RegularUser | EmployeeRole::Demo => Err(AppError::Forbidden),
    }
}

pub async fn get_team_leave(
    user: &AuthenticatedUser,
    ctx: &AppState,
) -> Result<Vec<TeamLeaveResponse>, AppError> {
    repository::get_team_leave(team_scope(user)?, ctx).await
}

/// Either date may be left out, but a range can't end before it starts.
fn check_dates(from: Option<NaiveDate>, to: Option<NaiveDate>) -> Result<(), AppError> {
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(AppError::ValidationFailed(
            "The from date must be on or before the to date.".to_owned(),
        ));
    }
    Ok(())
}

pub async fn my_leave_page(
    employee_unid: Uuid,
    query: &MyLeavePageQuery,
    ctx: &AppState,
) -> Result<Page<MyLeaveResponse>, AppError> {
    check_dates(query.date_from, query.date_to)?;
    let page_size = clamp_page_size(query.limit);
    let statuses = (!query.status.is_empty()).then(|| query.status.clone());
    let rows = repository::get_my_leave_page(
        employee_unid,
        statuses,
        query,
        i64::from(page_size) + 1,
        ctx,
    )
    .await?;
    let (rows, next_cursor) = split_page(rows, page_size, |row| row.leave_request_id);
    Ok(Page { rows, next_cursor })
}

pub async fn team_leave_page(
    user: &AuthenticatedUser,
    query: &TeamLeavePageQuery,
    ctx: &AppState,
) -> Result<Page<TeamLeaveResponse>, AppError> {
    check_dates(query.date_from, query.date_to)?;
    let page_size = clamp_page_size(query.limit);
    let rows =
        repository::get_team_leave_page(team_scope(user)?, query, i64::from(page_size) + 1, ctx)
            .await?;
    let (rows, next_cursor) = split_page(rows, page_size, |row| row.leave_request_id);
    Ok(Page { rows, next_cursor })
}

pub async fn get_all_leave(
    all_leave_request: AllLeaveRequest,
    ctx: &AppState,
) -> Result<Vec<AllLeaveResponse>, AppError> {
    repository::get_all_leave(all_leave_request, ctx).await
}

pub async fn update(
    id: i32,
    dto: LeaveRequestUpdate,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    validate_update(&dto, ctx).await?;
    let total_duration = requested_days(&dto.values)?;
    repository::update(id, dto, total_duration, ctx).await
}

pub async fn update_leave_request_status(
    id: i32,
    request: LeaveRequestStatusUpdate,
    decided_by: Uuid,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    let existing = validate_status_update_rules(id, &request, ctx).await?;
    let old_status = existing.leave_status;

    let mut tx = ctx.pool.begin().await?;
    if request.leave_status == LeaveStatus::Accepted {
        // The employee lock makes decisions for one employee run one at a time.
        repository::lock_employee(&mut tx, existing.employee_unid).await?;
        // The request's dates may have been edited since `existing` was read, so check
        // them as they are now. The row lock makes any new edit wait until this commits.
        let current = repository::get_for_update(&mut tx, id).await?;
        repository::ensure_no_accepted_leave_conflict(
            &mut tx,
            current.employee_unid,
            current.date_from,
            current.date_to,
        )
        .await?;
    }
    let updated = repository::update_status(&mut tx, id, old_status, request).await?;

    let is_decision = matches!(
        updated.leave_status,
        LeaveStatus::Accepted | LeaveStatus::Rejected
    );
    if is_decision && updated.leave_status != old_status {
        let details = repository::get_email_details(&mut tx, id, decided_by).await?;
        let payload = LeaveRequestDecisionPayload {
            request_id: id,
            leave_type: details.leave_type,
            date_from: updated.date_from,
            date_to: updated.date_to,
            total_duration: updated.total_duration,
            decision: updated.leave_status,
            decided_by: details.actor_name,
        };
        email_repository::enqueue(
            &mut tx,
            &format!(
                "leave-request:{id}:{}",
                updated.leave_status.to_string().to_lowercase()
            ),
            &details.employee_email,
            EmailTemplate::LeaveRequestDecision,
            &payload,
        )
        .await?;
    }

    tx.commit().await?;
    Ok(updated)
}

pub async fn validate_update(dto: &LeaveRequestUpdate, ctx: &AppState) -> Result<(), AppError> {
    leave_types::service::ensure_exists(dto.leave_type_id, ctx).await
}

/// The working days the request covers. A request must cover at least half a day.
pub fn requested_days(values: &LeaveRequestValues) -> Result<f64, AppError> {
    let days = values.working_days();
    if days <= 0.0 {
        return Err(AppError::ValidationFailed(
            "The request does not cover any working day".to_owned(),
        ));
    }
    Ok(days)
}

fn ensure_attachments_can_change(status: LeaveStatus) -> Result<(), AppError> {
    if matches!(status, LeaveStatus::Pending | LeaveStatus::MoreInfoReq) {
        Ok(())
    } else {
        Err(AppError::ValidationFailed(
            "Attachments can only be changed while a request is pending or waiting for more information."
                .to_owned(),
        ))
    }
}

pub async fn list_attachments(
    id: i32,
    ctx: &AppState,
) -> Result<Vec<AttachmentResponse>, AppError> {
    repository::list_attachments(id, ctx).await
}

pub async fn add_attachment(
    id: i32,
    uploaded_by: Uuid,
    upload: Upload,
    ctx: &AppState,
) -> Result<AttachmentResponse, AppError> {
    // A quick check before storing anything, so a refusal doesn't upload the file first.
    // It's checked again under the lock below, which is the check that counts. It also
    // comes first because it's cheap, so a decided request isn't refused only after
    // reading a 10 MB PDF.
    ensure_attachments_can_change(repository::get_by_id(id, ctx).await?.leave_status)?;

    let (kind, bytes) = attachment::check_upload(upload.bytes).await?;
    let byte_size = i32::try_from(bytes.len()).unwrap_or(i32::MAX);

    let attachment_id = Uuid::new_v4();
    attachment::store(&ctx.media, attachment_id, kind, &upload.filename, bytes).await?;

    let saved = async {
        let mut tx = ctx.pool.begin().await?;
        // Locks the request: a decision, or another upload, waits until this commits.
        let request = repository::get_for_update(&mut tx, id).await?;
        ensure_attachments_can_change(request.leave_status)?;
        if repository::count_attachments(&mut tx, id).await? >= attachment::MAX_PER_REQUEST {
            return Err(AppError::ValidationFailed(format!(
                "A leave request can have up to {} attachments.",
                attachment::MAX_PER_REQUEST
            )));
        }
        media_repository::insert(
            &mut tx,
            NewMediaFile {
                id: attachment_id,
                purpose: "leave_attachment",
                content_type: kind.content_type(),
                byte_size,
                original_filename: &upload.filename,
                uploaded_by,
            },
        )
        .await?;
        repository::insert_attachment(&mut tx, id, attachment_id).await?;
        tx.commit().await?;
        Ok(())
    }
    .await;

    if let Err(error) = saved {
        attachment::delete_file(&ctx.media, attachment_id).await;
        return Err(error);
    }
    repository::get_attachment(id, attachment_id, ctx).await
}

pub async fn remove_attachment(
    id: i32,
    attachment_id: Uuid,
    ctx: &AppState,
) -> Result<(), AppError> {
    let mut tx = ctx.pool.begin().await?;
    let request = repository::get_for_update(&mut tx, id).await?;
    ensure_attachments_can_change(request.leave_status)?;
    if !repository::delete_attachment(&mut tx, id, attachment_id).await? {
        return Err(AppError::EntityUnidNotFound(
            attachment_id,
            "Attachment".to_owned(),
        ));
    }
    media_repository::delete(&mut tx, attachment_id).await?;
    tx.commit().await?;

    attachment::delete_file(&ctx.media, attachment_id).await;
    Ok(())
}

/// A short-lived link to the file, only if it's attached to this request.
pub async fn attachment_link(
    id: i32,
    attachment_id: Uuid,
    ctx: &AppState,
) -> Result<Url, AppError> {
    repository::get_attachment(id, attachment_id, ctx).await?;
    Ok(ctx
        .media
        .signed_url(&attachment::key(attachment_id), attachment::LINK_LIFETIME)
        .await?)
}
