use derbe_core::pagination::{clamp_page_size, like_pattern, split_page};
use derbe_core::state::AppState;
use derbe_core::{
    error::AppError,
    model::{EmployeeAccess, EmployeeRole},
};
use derbe_email::model::{EmailTemplate, EmployeeInvitePayload, PasswordResetPayload};
use uuid::Uuid;

use crate::dto::request::EmployeePageQuery;
use crate::dto::response::{
    DirectoryEntry, EmployeePage, EmployeeProfileResponse, EmployeeSummary,
};
use crate::dto::{
    request::{EmployeeCreate, EmployeeUpdate},
    response::EmployeeResponse,
};

use crate::repository;

use derbe_divisions as divisions;
use derbe_locations as locations;

pub async fn ensure_exists(unid: Uuid, ctx: &AppState) -> Result<(), AppError> {
    repository::ensure_exists(unid, ctx).await
}

pub async fn get_by_id(unid: Uuid, ctx: &AppState) -> Result<EmployeeResponse, AppError> {
    repository::get_by_id(unid, ctx).await
}

pub async fn get_profile(unid: Uuid, ctx: &AppState) -> Result<EmployeeProfileResponse, AppError> {
    repository::get_profile(unid, ctx).await
}

pub async fn get_access_by_id(unid: Uuid, ctx: &AppState) -> Result<EmployeeAccess, AppError> {
    repository::get_access_by_id(unid, ctx).await
}

pub async fn summaries(ctx: &AppState) -> Result<Vec<EmployeeSummary>, AppError> {
    repository::summaries(ctx).await
}

pub async fn page(query: &EmployeePageQuery, ctx: &AppState) -> Result<EmployeePage, AppError> {
    let page_size = clamp_page_size(query.limit);
    let search = like_pattern(query.search.as_deref());
    let rows = repository::page(query, search.as_deref(), i64::from(page_size) + 1, ctx).await?;
    let (rows, next_cursor) = split_page(rows, page_size, |row| row.employee_unid);
    Ok(EmployeePage { rows, next_cursor })
}

pub async fn directory(ctx: &AppState) -> Result<Vec<DirectoryEntry>, AppError> {
    repository::directory(ctx).await
}

pub async fn create(
    dto: EmployeeCreate,
    created_by: Uuid,
    ctx: &AppState,
) -> Result<EmployeeResponse, AppError> {
    validate_create(&dto, ctx).await?;
    let creator = get_by_id(created_by, ctx).await?;

    let mut tx = ctx.pool.begin().await?;
    let employee = repository::create(&mut tx, dto).await?;

    let token = derbe_core::token::new_token();
    let token_id = repository::create_set_password_token(
        &mut tx,
        employee.employee_unid,
        &derbe_core::token::hash_token(&token),
    )
    .await?;

    derbe_email::repository::enqueue(
        &mut tx,
        &format!("employee:{}:invite:{token_id}", employee.employee_unid),
        &employee.email,
        EmailTemplate::EmployeeInvite,
        &EmployeeInvitePayload {
            first_name: employee.first_name.clone(),
            invited_by: format!("{} {}", creator.first_name, creator.last_name),
            token,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(employee)
}

pub async fn validate_create(dto: &EmployeeCreate, ctx: &AppState) -> Result<(), AppError> {
    ensure_related_entities_exist(dto.location_id, dto.division_id, dto.manager_unid, ctx).await?;

    Ok(())
}

pub async fn update(
    unid: Uuid,
    dto: EmployeeUpdate,
    ctx: &AppState,
) -> Result<EmployeeResponse, AppError> {
    validate_update(unid, &dto, ctx).await?;
    repository::update(unid, dto, ctx).await
}

pub async fn validate_update(
    unid: Uuid,
    dto: &EmployeeUpdate,
    ctx: &AppState,
) -> Result<(), AppError> {
    validate_update_rules(unid, dto)?;

    ensure_related_entities_exist(dto.location_id, dto.division_id, dto.manager_unid, ctx).await?;

    Ok(())
}

pub async fn ensure_related_entities_exist(
    location_id: i32,
    division_id: i32,
    manager_id: Option<Uuid>,
    ctx: &AppState,
) -> Result<(), AppError> {
    locations::service::ensure_exists(location_id, ctx).await?;
    divisions::service::ensure_exists(division_id, ctx).await?;
    if let Some(manager_id) = manager_id {
        let manager = get_by_id(manager_id, ctx).await?;
        if !matches!(manager.role, EmployeeRole::Admin | EmployeeRole::Manager) {
            return Err(AppError::ValidationFailed(
                "An employee's manager must be an admin or a manager".to_owned(),
            ));
        }
    }
    Ok(())
}

pub fn validate_update_rules(unid: Uuid, dto: &EmployeeUpdate) -> Result<(), AppError> {
    if let Some(manager_unid) = dto.manager_unid
        && unid == manager_unid
    {
        return Err(AppError::ConstraintError(
            "An employee cannot be their own manager!".to_owned(),
        ));
    }
    Ok(())
}

/// Emails the employee a link to set a new password. Their current password keeps working until they do.
pub async fn send_password_reset(
    unid: Uuid,
    requested_by: Uuid,
    ctx: &AppState,
) -> Result<(), AppError> {
    let employee = get_by_id(unid, ctx).await?;
    let requester = get_by_id(requested_by, ctx).await?;

    let mut tx = ctx.pool.begin().await?;
    repository::revoke_set_password_tokens(&mut tx, unid).await?;

    let token = derbe_core::token::new_token();
    let token_id = repository::create_set_password_token(
        &mut tx,
        unid,
        &derbe_core::token::hash_token(&token),
    )
    .await?;

    derbe_email::repository::enqueue(
        &mut tx,
        &format!("employee:{unid}:password-reset:{token_id}"),
        &employee.email,
        EmailTemplate::PasswordReset,
        &PasswordResetPayload {
            first_name: employee.first_name,
            requested_by: format!("{} {}", requester.first_name, requester.last_name),
            token,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

use derbe_media::{
    profile_picture,
    repository::{self as media_repository, NewMediaFile},
    upload::Upload,
};

pub async fn set_profile_picture(
    unid: Uuid,
    uploaded_by: Uuid,
    upload: Upload,
    ctx: &AppState,
) -> Result<(), AppError> {
    let resized = profile_picture::resize(upload.bytes).await?;
    let byte_size = i32::try_from(resized.large.len()).unwrap_or(i32::MAX);
    let id = Uuid::new_v4();

    // Files first: if saving the row then fails, they're deleted again below.
    profile_picture::store(&ctx.media, id, resized).await?;

    let saved = async {
        let mut tx = ctx.pool.begin().await?;
        media_repository::insert(
            &mut tx,
            NewMediaFile {
                id,
                purpose: "profile_picture",
                content_type: "image/jpeg",
                byte_size,
                original_filename: &upload.filename,
                uploaded_by,
            },
        )
        .await?;
        let old = repository::set_profile_picture(&mut tx, unid, Some(id)).await?;
        if let Some(old) = old {
            media_repository::delete(&mut tx, old).await?;
        }
        tx.commit().await?;
        Ok::<Option<Uuid>, AppError>(old)
    }
    .await;

    match saved {
        Ok(old) => {
            if let Some(old) = old {
                profile_picture::delete_files(&ctx.media, old).await;
            }
            Ok(())
        }
        Err(error) => {
            profile_picture::delete_files(&ctx.media, id).await;
            Err(error)
        }
    }
}

pub async fn remove_profile_picture(unid: Uuid, ctx: &AppState) -> Result<(), AppError> {
    let mut tx = ctx.pool.begin().await?;
    let old = repository::set_profile_picture(&mut tx, unid, None).await?;
    if let Some(old) = old {
        media_repository::delete(&mut tx, old).await?;
    }
    tx.commit().await?;
    if let Some(old) = old {
        profile_picture::delete_files(&ctx.media, old).await;
    }
    Ok(())
}
