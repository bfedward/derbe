use derbe_core::error::AppError;
use derbe_core::state::AppState;

use crate::dto::request::{
    AllLeaveRequest, LeaveRequestCreate, LeaveRequestStatusUpdate, LeaveRequestUpdate,
    MyLeavePageQuery, MyLeaveRequest, TeamLeavePageQuery,
};
use crate::dto::response::{
    AllLeaveInnerResponse, AllLeaveResponse, AttachmentResponse, MyLeaveResponse, TeamLeaveResponse,
};
use crate::model::{EmailDetails, LeaveRequestNames};
use chrono::{NaiveDate, Utc};
use derbe_core::model::LeaveStatus;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::model::LeaveRequest;

const ENTITY: &str = "Leave Request";

struct AllLeaveRow {
    employee_unid: Uuid,
    employee_name: String,
    date_from: NaiveDate,
    date_to: NaiveDate,
    first_day_half: bool,
    last_day_half: bool,
    colour: String,
}

pub async fn get_by_id(id: i32, ctx: &AppState) -> Result<LeaveRequest, AppError> {
    sqlx::query_as!(
        LeaveRequest,
        r#"
             SELECT id, 
                     employee_unid, 
                     leave_type_id, 
                     leave_status AS "leave_status!: LeaveStatus", 
                     date_from,
                     date_to,
                     first_day_half, 
                     last_day_half, 
                     total_duration,
                     date_requested,
                     date_finalised,
                     notes
             FROM leave_requests
             WHERE id = $1
             "#,
        id,
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

/// The leave request as it is now, with its row locked until the transaction ends.
/// An edit to the same request waits until then.
pub async fn get_for_update(conn: &mut PgConnection, id: i32) -> Result<LeaveRequest, AppError> {
    sqlx::query_as!(
        LeaveRequest,
        r#"
            SELECT id,
                   employee_unid,
                   leave_type_id,
                   leave_status AS "leave_status!: LeaveStatus",
                   date_from,
                   date_to,
                   first_day_half,
                   last_day_half,
                   total_duration,
                   date_requested,
                   date_finalised,
                   notes
            FROM leave_requests
            WHERE id = $1
            FOR UPDATE
        "#,
        id,
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

pub async fn list(ctx: &AppState) -> Result<Vec<LeaveRequest>, AppError> {
    Ok(sqlx::query_as!(
        LeaveRequest,
        r#"
            SELECT id, 
                employee_unid, 
                leave_type_id, 
                leave_status AS "leave_status!: LeaveStatus", 
                date_from,
                date_to,
                first_day_half, 
                last_day_half, 
                total_duration,
                date_requested,
                date_finalised,
                notes
            FROM leave_requests
            "#
    )
    .fetch_all(&ctx.pool)
    .await?)
}

pub async fn get_names(id: i32, ctx: &AppState) -> Result<LeaveRequestNames, AppError> {
    sqlx::query_as!(
        LeaveRequestNames,
        r#"
            SELECT e.first_name || ' ' || e.last_name AS "employee_name!",
                   lt.name AS leave_type
            FROM leave_requests lr
            JOIN employees e ON e.unid = lr.employee_unid
            JOIN leave_types lt ON lt.id = lr.leave_type_id
            WHERE lr.id = $1
        "#,
        id
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

pub async fn create(
    conn: &mut PgConnection,
    dto: LeaveRequestCreate,
    total_duration: f64,
) -> Result<LeaveRequest, AppError> {
    Ok(sqlx::query_as!(
        LeaveRequest,
        r#"
            INSERT INTO leave_requests (employee_unid, 
                                        leave_type_id, 
                                        leave_status,
                                        date_from, 
                                        date_to,
                                        first_day_half, 
                                        last_day_half,
                                        total_duration,
                                        date_requested,
                                        date_finalised,
                                        notes)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING id, 
                        employee_unid, 
                        leave_type_id, 
                        leave_status AS "leave_status!: LeaveStatus", 
                        date_from, 
                        date_to,
                        first_day_half, 
                        last_day_half, 
                        total_duration,
                        date_requested,
                        date_finalised,
                        notes
            "#,
        dto.employee_unid,
        dto.leave_type_id,
        dto.leave_status as LeaveStatus,
        dto.values.date_from,
        dto.values.date_to,
        dto.values.first_day_half,
        dto.values.last_day_half,
        total_duration,
        dto.date_requested,
        dto.date_finalised,
        dto.notes
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn update(
    id: i32,
    dto: LeaveRequestUpdate,
    total_duration: f64,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    sqlx::query_as!(
        LeaveRequest,
        r#"
            UPDATE leave_requests
            SET leave_type_id = $1,
                date_from = $2,
                date_to = $3,
                first_day_half = $4,
                last_day_half = $5,
                total_duration = $6,
                notes = $7
            WHERE id = $8
              AND leave_status = $9
            RETURNING id, 
                employee_unid, 
                leave_type_id, 
                leave_status AS "leave_status!: LeaveStatus", 
                date_from, 
                date_to,
                first_day_half, 
                last_day_half, 
                total_duration,
                date_requested,
                date_finalised,
                notes
            "#,
        dto.leave_type_id,
        dto.values.date_from,
        dto.values.date_to,
        dto.values.first_day_half,
        dto.values.last_day_half,
        total_duration,
        dto.notes,
        id,
        LeaveStatus::MoreInfoReq as LeaveStatus
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| {
        AppError::Conflict(
            "This leave request was changed by someone else. Reload and try again.".to_owned(),
        )
    })
}

pub async fn update_status(
    conn: &mut PgConnection,
    id: i32,
    expected: LeaveStatus,
    dto: LeaveRequestStatusUpdate,
) -> Result<LeaveRequest, AppError> {
    let date_finalised = match dto.leave_status {
        LeaveStatus::Accepted | LeaveStatus::Rejected => Some(Utc::now()),
        _ => None,
    };

    sqlx::query_as!(
        LeaveRequest,
        r#"
            UPDATE leave_requests
            SET leave_status = $1,
                date_finalised = $2,
                notes = $3
            WHERE id = $4
              AND leave_status = $5
            RETURNING id,
                employee_unid,
                leave_type_id,
                leave_status AS "leave_status!: LeaveStatus",
                date_from,
                date_to,
                first_day_half,
                last_day_half,
                total_duration,
                date_requested,
                date_finalised,
                notes
            "#,
        dto.leave_status as LeaveStatus,
        date_finalised,
        dto.notes,
        id,
        expected as LeaveStatus
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| {
        AppError::Conflict(
            "This leave request was changed by someone else. Reload and try again.".to_owned(),
        )
    })
}

pub async fn delete(id: i32, ctx: &AppState) -> Result<(), AppError> {
    let _ = sqlx::query_scalar!("DELETE FROM leave_requests WHERE id = $1 RETURNING id", id)
        .fetch_optional(&ctx.pool)
        .await?;

    Ok(())
}
pub async fn ensure_exists(id: i32, ctx: &AppState) -> Result<(), AppError> {
    let exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM leave_requests WHERE id = $1)",
        id
    )
    .fetch_one(&ctx.pool)
    .await?
    .unwrap_or(false);

    if exists {
        Ok(())
    } else {
        Err(AppError::EntityNotFound(id, ENTITY.to_owned()))
    }
}

pub async fn ensure_not_referenced(_id: i32, _ctx: &AppState) -> Result<(), AppError> {
    Ok(())
}

pub async fn get_my_leave(
    employee_unid: Uuid,
    dto: MyLeaveRequest,
    ctx: &AppState,
) -> Result<Vec<MyLeaveResponse>, AppError> {
    Ok(sqlx::query_as!(
        MyLeaveResponse,
        r#"
            SELECT
                lr.id AS "leave_request_id", 
                lt.name AS "leave_type",
                lr.leave_status AS "leave_status!: LeaveStatus", 
                lr.date_from,
                lr.date_to,
                lr.total_duration
            FROM
                leave_requests lr
            JOIN
                leave_types lt ON lr.leave_type_id = lt.id
            WHERE
                lr.employee_unid = $1
                AND ($2::int[] IS NULL OR lr.leave_type_id = ANY($2))
                AND ($3::valid_leave_statuses[] IS NULL OR lr.leave_status = ANY($3))
                AND lr.date_from <= $5
                AND lr.date_to >= $4
            ORDER BY lr.date_from DESC
            "#,
        employee_unid,
        dto.leave_type_ids.as_deref(),
        dto.leave_statuses as Option<Vec<LeaveStatus>>,
        dto.date_from,
        dto.date_to
    )
    .fetch_all(&ctx.pool)
    .await?)
}

pub async fn get_team_leave(
    manager_unid: Option<Uuid>,
    ctx: &AppState,
) -> Result<Vec<TeamLeaveResponse>, AppError> {
    Ok(sqlx::query_as!(
        TeamLeaveResponse,
        r#"
            SELECT
                lr.id AS leave_request_id,
                e.unid AS employee_unid,
                e.first_name || ' ' || e.last_name AS "employee_name!",
                lt.name AS leave_type,
                lr.leave_status AS "leave_status!: LeaveStatus",
                lr.date_from,
                lr.date_to,
                lr.total_duration,
                lr.date_requested
            FROM leave_requests lr
            JOIN employees e ON e.unid = lr.employee_unid
            JOIN leave_types lt ON lt.id = lr.leave_type_id
            WHERE lr.leave_status = 'Pending'
              AND e.deleted_at IS NULL
              AND ($1::uuid IS NULL OR e.manager_unid = $1)
            ORDER BY lr.date_from, lr.id
        "#,
        manager_unid
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// One page of the employee's own leave, newest first. Each filter is skipped when it's
/// `None`. The cursor row is looked up among the employee's own requests only.
pub async fn get_my_leave_page(
    employee_unid: Uuid,
    statuses: Option<Vec<LeaveStatus>>,
    query: &MyLeavePageQuery,
    limit: i64,
    ctx: &AppState,
) -> Result<Vec<MyLeaveResponse>, AppError> {
    Ok(sqlx::query_as!(
        MyLeaveResponse,
        r#"
            SELECT
                lr.id AS "leave_request_id",
                lt.name AS "leave_type",
                lr.leave_status AS "leave_status!: LeaveStatus",
                lr.date_from,
                lr.date_to,
                lr.total_duration
            FROM leave_requests lr
            JOIN leave_types lt ON lr.leave_type_id = lt.id
            WHERE lr.employee_unid = $1
              AND ($2::valid_leave_statuses[] IS NULL OR lr.leave_status = ANY($2))
              AND ($3::date IS NULL OR lr.date_to >= $3)
              AND ($4::date IS NULL OR lr.date_from <= $4)
              -- Newest first, so the next page is *earlier* in (date_from, id).
              AND ($5::int IS NULL OR (lr.date_from, lr.id) <
                   (SELECT date_from, id FROM leave_requests WHERE id = $5 AND employee_unid = $1))
            ORDER BY lr.date_from DESC, lr.id DESC
            LIMIT $6
            "#,
        employee_unid,
        statuses as Option<Vec<LeaveStatus>>,
        query.date_from,
        query.date_to,
        query.after,
        limit
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// One page of the pending requests in `manager_unid`'s team (everyone's when `None`),
/// soonest first.
pub async fn get_team_leave_page(
    manager_unid: Option<Uuid>,
    query: &TeamLeavePageQuery,
    limit: i64,
    ctx: &AppState,
) -> Result<Vec<TeamLeaveResponse>, AppError> {
    Ok(sqlx::query_as!(
        TeamLeaveResponse,
        r#"
            SELECT
                lr.id AS leave_request_id,
                e.unid AS employee_unid,
                e.first_name || ' ' || e.last_name AS "employee_name!",
                lt.name AS leave_type,
                lr.leave_status AS "leave_status!: LeaveStatus",
                lr.date_from,
                lr.date_to,
                lr.total_duration,
                lr.date_requested
            FROM leave_requests lr
            JOIN employees e ON e.unid = lr.employee_unid
            JOIN leave_types lt ON lt.id = lr.leave_type_id
            WHERE lr.leave_status = 'Pending'
              AND e.deleted_at IS NULL
              AND ($1::uuid IS NULL OR e.manager_unid = $1)
              AND ($2::date IS NULL OR lr.date_to >= $2)
              AND ($3::date IS NULL OR lr.date_from <= $3)
              AND ($4::int IS NULL OR (lr.date_from, lr.id) >
                   (SELECT date_from, id FROM leave_requests WHERE id = $4))
            ORDER BY lr.date_from, lr.id
            LIMIT $5
        "#,
        manager_unid,
        query.date_from,
        query.date_to,
        query.after,
        limit
    )
    .fetch_all(&ctx.pool)
    .await?)
}

pub async fn ensure_no_accepted_leave_conflict(
    conn: &mut PgConnection,
    employee_unid: Uuid,
    date_from: NaiveDate,
    date_to: NaiveDate,
) -> Result<(), AppError> {
    let exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1
                FROM leave_requests
                WHERE employee_unid = $1
                AND leave_status = $2
                AND date_from <= $4
                AND date_to >= $3)",
        employee_unid,
        LeaveStatus::Accepted as LeaveStatus,
        date_from,
        date_to
    )
    .fetch_one(&mut *conn)
    .await?
    .unwrap_or(false);

    if !exists {
        Ok(())
    } else {
        Err(AppError::ValidationFailed(
            "Employee has an Accepted leave request within this date range".to_owned(),
        ))
    }
}

pub async fn lock_employee(conn: &mut PgConnection, unid: Uuid) -> Result<(), AppError> {
    sqlx::query_scalar!(
        "SELECT unid FROM employees WHERE unid = $1 FOR NO KEY UPDATE",
        unid
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(())
}

pub async fn get_all_leave(
    all_leave_request: AllLeaveRequest,
    ctx: &AppState,
) -> Result<Vec<AllLeaveResponse>, AppError> {
    let leave_requests = sqlx::query_as!(
        AllLeaveRow,
        r#"
            SELECT
                e.unid AS employee_unid,
                e.first_name || ' ' || e.last_name AS "employee_name!",
                lr.date_from,
                lr.date_to,
                lr.first_day_half,
                lr.last_day_half,
                lt.colour
            FROM leave_requests lr
            JOIN employees e ON lr.employee_unid = e.unid
            JOIN leave_types lt ON lr.leave_type_id = lt.id
            WHERE lr.leave_status = 'Accepted'
              AND e.deleted_at IS NULL
              AND lr.date_from <= $2
              AND lr.date_to >= $1
              AND (cardinality($3::int[]) = 0 OR e.division_id = ANY($3))
              AND (cardinality($4::int[]) = 0 OR e.location_id = ANY($4))
            -- e.unid separates people with the same name and keeps each person's rows together.
            ORDER BY e.last_name, e.first_name, e.unid, lr.date_from DESC
            "#,
        all_leave_request.date_from,
        all_leave_request.date_to,
        &all_leave_request.division_ids,
        &all_leave_request.location_ids
    )
    .fetch_all(&ctx.pool)
    .await?;

    let mut responses: Vec<AllLeaveResponse> = Vec::new();
    // Rows arrive sorted by employee, so a new id means a new person.
    for row in leave_requests {
        if responses.last().map(|group| group.employee_unid) != Some(row.employee_unid) {
            responses.push(AllLeaveResponse {
                employee_unid: row.employee_unid,
                employee_name: row.employee_name,
                leaves: Vec::new(),
            });
        }
        if let Some(group) = responses.last_mut() {
            group.leaves.push(AllLeaveInnerResponse {
                date_from: row.date_from,
                date_to: row.date_to,
                first_day_half: row.first_day_half,
                last_day_half: row.last_day_half,
                colour: row.colour,
            });
        }
    }
    Ok(responses)
}

pub async fn get_email_details(
    conn: &mut PgConnection,
    id: i32,
    actor: Uuid,
) -> Result<EmailDetails, AppError> {
    sqlx::query_as!(
        EmailDetails,
        r#"
            SELECT
                e.first_name || ' ' || e.last_name AS "employee_name!",
                e.email AS employee_email,
                lt.name AS leave_type,
                m.unid AS "manager_unid?",
                m.email AS "manager_email?",
                a.first_name || ' ' || a.last_name AS "actor_name!"
            FROM leave_requests lr
            JOIN employees e ON e.unid = lr.employee_unid
            JOIN leave_types lt ON lt.id = lr.leave_type_id
            JOIN employees a ON a.unid = $2
            LEFT JOIN employees m ON m.unid = e.manager_unid AND m.deleted_at IS NULL
            WHERE lr.id = $1
        "#,
        id,
        actor
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

pub async fn list_attachments(
    id: i32,
    ctx: &AppState,
) -> Result<Vec<AttachmentResponse>, AppError> {
    Ok(sqlx::query_as!(
        AttachmentResponse,
        r#"
            SELECT m.id,
                   m.original_filename AS filename,
                   m.content_type,
                   m.byte_size,
                   e.first_name || ' ' || e.last_name AS "uploaded_by!",
                   m.created_at AS uploaded_at
            FROM leave_request_attachments a
            JOIN media_files m ON m.id = a.media_file_id
            JOIN employees e ON e.unid = m.uploaded_by
            WHERE a.leave_request_id = $1
            ORDER BY m.created_at, m.id
        "#,
        id
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// One attachment, only if it belongs to this request.
pub async fn get_attachment(
    id: i32,
    attachment_id: Uuid,
    ctx: &AppState,
) -> Result<AttachmentResponse, AppError> {
    sqlx::query_as!(
        AttachmentResponse,
        r#"
            SELECT m.id,
                   m.original_filename AS filename,
                   m.content_type,
                   m.byte_size,
                   e.first_name || ' ' || e.last_name AS "uploaded_by!",
                   m.created_at AS uploaded_at
            FROM leave_request_attachments a
            JOIN media_files m ON m.id = a.media_file_id
            JOIN employees e ON e.unid = m.uploaded_by
            WHERE a.leave_request_id = $1 AND a.media_file_id = $2
        "#,
        id,
        attachment_id
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityUnidNotFound(attachment_id, "Attachment".to_owned()))
}

pub async fn count_attachments(conn: &mut PgConnection, id: i32) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM leave_request_attachments WHERE leave_request_id = $1"#,
        id
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn insert_attachment(
    conn: &mut PgConnection,
    id: i32,
    attachment_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO leave_request_attachments (media_file_id, leave_request_id) VALUES ($1, $2)",
        attachment_id,
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Removes the link to the request. False if the file isn't attached to this request.
pub async fn delete_attachment(
    conn: &mut PgConnection,
    id: i32,
    attachment_id: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar!(
        "DELETE FROM leave_request_attachments
         WHERE leave_request_id = $1 AND media_file_id = $2
         RETURNING media_file_id",
        id,
        attachment_id
    )
    .fetch_optional(&mut *conn)
    .await?
    .is_some())
}
