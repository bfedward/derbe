use derbe_core::error::AppError;
use derbe_core::state::AppState;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::dto::request::{EmployeeCreate, EmployeePageQuery, EmployeeUpdate};
use crate::dto::response::{
    DirectoryEntry, EmployeeProfileResponse, EmployeeResponse, EmployeeRow, EmployeeSummary,
};

use crate::model::EmploymentType;
use derbe_core::model::{EmployeeAccess, EmployeeRole};

const ENTITY: &str = "Employee";

const EMAIL_UNIQUE_INDEX: &str = "employees_email_active_key";

pub async fn get_by_id(unid: Uuid, ctx: &AppState) -> Result<EmployeeResponse, AppError> {
    sqlx::query_as!(
        EmployeeResponse,
        r#"
            SELECT unid AS employee_unid, 
                    first_name, 
                    last_name, 
                    job_title, 
                    division_id, 
                    employment_type AS "employment_type!: EmploymentType", 
                    location_id, 
                    manager_unid, 
                    email,
                    role AS "role!: EmployeeRole",
                    profile_picture_id
            FROM employees
            WHERE unid = $1
            "#,
        unid
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))
}

pub async fn get_access_by_id(unid: Uuid, ctx: &AppState) -> Result<EmployeeAccess, AppError> {
    sqlx::query_as!(
        EmployeeAccess,
        r#"
            SELECT unid,  
                    manager_unid            
            FROM employees
            WHERE unid = $1
            "#,
        unid
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))
}

pub async fn get_profile(unid: Uuid, ctx: &AppState) -> Result<EmployeeProfileResponse, AppError> {
    sqlx::query_as!(
        EmployeeProfileResponse,
        r#"
            SELECT e.unid AS employee_unid,
                   e.first_name,
                   e.last_name,
                   e.email,
                   e.job_title,
                   e.role AS "role!: EmployeeRole",
                   e.employment_type AS "employment_type!: EmploymentType",
                   d.name AS "division!",
                   l.name AS "location!",
                   m.first_name || ' ' || m.last_name AS "manager?",
                   e.profile_picture_id                   
            FROM employees e
            JOIN divisions d ON d.id = e.division_id
            JOIN locations l ON l.id = e.location_id
            LEFT JOIN employees m ON m.unid = e.manager_unid
            WHERE e.unid = $1
        "#,
        unid
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))
}

/// Every employee, with only what pickers and the organisation chart show.
pub async fn summaries(ctx: &AppState) -> Result<Vec<EmployeeSummary>, AppError> {
    Ok(sqlx::query_as!(
        EmployeeSummary,
        r#"
            SELECT unid AS employee_unid,
                   first_name,
                   last_name,
                   job_title,
                   role AS "role!: EmployeeRole",
                   manager_unid,
                   profile_picture_id
            FROM employees
            ORDER BY last_name, first_name, unid
            "#
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// Up to `limit` current employees, ordered by surname, first name and id, starting after
/// the one whose unid is `after`.
pub async fn page(
    query: &EmployeePageQuery,
    search: Option<&str>,
    limit: i64,
    ctx: &AppState,
) -> Result<Vec<EmployeeRow>, AppError> {
    Ok(sqlx::query_as!(
        EmployeeRow,
        r#"
            SELECT
                e.unid AS employee_unid,
                e.first_name,
                e.last_name,
                e.email,
                e.job_title,
                e.role AS "role!: EmployeeRole",
                e.employment_type AS "employment_type!: EmploymentType",
                e.manager_unid,
                m.first_name || ' ' || m.last_name AS "manager_name?",
                d.name AS "division!",
                l.name AS "location!",
                e.profile_picture_id
            FROM employees e
            JOIN divisions d ON d.id = e.division_id
            JOIN locations l ON l.id = e.location_id
            LEFT JOIN employees m ON m.unid = e.manager_unid
            WHERE e.deleted_at IS NULL
              AND ($1::text IS NULL OR (e.first_name || ' ' || e.last_name) ILIKE $1)
              AND (cardinality($2::int[]) = 0 OR e.division_id = ANY($2))
              AND (cardinality($3::int[]) = 0 OR e.location_id = ANY($3))
              AND (cardinality($4::uuid[]) = 0 OR e.manager_unid = ANY($4))
              AND ($5::uuid IS NULL OR (e.last_name, e.first_name, e.unid) >
                   (SELECT last_name, first_name, unid FROM employees WHERE unid = $5))
            ORDER BY e.last_name, e.first_name, e.unid
            LIMIT $6
            "#,
        search,
        &query.division_id[..],
        &query.location_id[..],
        &query.manager_unid[..],
        query.after,
        limit
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// Current employees with names instead of ids, for the leave assistant's search.
pub async fn directory(ctx: &AppState) -> Result<Vec<DirectoryEntry>, AppError> {
    Ok(sqlx::query_as!(
        DirectoryEntry,
        r#"
            SELECT
                e.first_name || ' ' || e.last_name AS "name!",
                e.job_title,
                d.name AS "division!",
                l.name AS "location!",
                m.first_name || ' ' || m.last_name AS "manager?"
            FROM employees e
            JOIN divisions d ON e.division_id = d.id
            JOIN locations l ON e.location_id = l.id
            LEFT JOIN employees m ON e.manager_unid = m.unid AND m.deleted_at IS NULL
            WHERE e.deleted_at IS NULL
            ORDER BY e.last_name, e.first_name, e.unid
        "#
    )
    .fetch_all(&ctx.pool)
    .await?)
}

pub async fn create(
    conn: &mut PgConnection,
    dto: EmployeeCreate,
) -> Result<EmployeeResponse, AppError> {
    sqlx::query_as!(
        EmployeeResponse,
        r#"
            INSERT INTO employees (first_name, last_name, job_title, division_id,
                                   employment_type, location_id, manager_unid, email, role)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING unid AS employee_unid, first_name, last_name, job_title, division_id,
                      employment_type AS "employment_type!: EmploymentType",
                      location_id, manager_unid, email, role AS "role!: EmployeeRole",
                      profile_picture_id
        "#,
        dto.first_name,
        dto.last_name,
        dto.job_title,
        dto.division_id,
        dto.employment_type as EmploymentType,
        dto.location_id,
        dto.manager_unid,
        dto.email,
        dto.role as EmployeeRole
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(duplicate_email_or_db)
}

/// Stores a set-password token (hashed) valid for 24 hours. Returns its id.
pub async fn create_set_password_token(
    conn: &mut PgConnection,
    employee_unid: Uuid,
    token_hash: &str,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar!(
        r#"
            INSERT INTO employee_tokens (employee_unid, purpose, token_hash, expires_at)
            VALUES ($1, 'set_password', $2, now() + interval '24 hours')
            RETURNING id
        "#,
        employee_unid,
        token_hash
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// Marks every unused set-password link for the employee as used, so only the newest one works.
pub async fn revoke_set_password_tokens(
    conn: &mut PgConnection,
    employee_unid: Uuid,
) -> Result<(), AppError> {
    sqlx::query!(
        "UPDATE employee_tokens SET used_at = now()
         WHERE employee_unid = $1 AND purpose = 'set_password' AND used_at IS NULL",
        employee_unid
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn update(
    unid: Uuid,
    dto: EmployeeUpdate,
    ctx: &AppState,
) -> Result<EmployeeResponse, AppError> {
    sqlx::query_as!(
        EmployeeResponse,
        r#"
            UPDATE employees
            SET first_name = $1,
                last_name = $2,
                job_title = $3,
                division_id = $4,
                employment_type = $5,
                location_id = $6,
                manager_unid = $7,
                email = $8
            WHERE unid = $9
            RETURNING unid AS employee_unid, 
                first_name, 
                last_name, 
                job_title, 
                division_id, 
                employment_type AS "employment_type!: EmploymentType", 
                location_id, 
                manager_unid, 
                email,
                role AS "role!: EmployeeRole",
                profile_picture_id
            "#,
        dto.first_name,
        dto.last_name,
        dto.job_title,
        dto.division_id,
        dto.employment_type as EmploymentType,
        dto.location_id,
        dto.manager_unid,
        dto.email,
        unid
    )
    .fetch_optional(&ctx.pool)
    .await
    .map_err(duplicate_email_or_db)?
    .ok_or_else(|| AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))
}

/// A clash on the active-email index becomes a 409. Any other database error stays a 500.
fn duplicate_email_or_db(error: sqlx::Error) -> AppError {
    match &error {
        sqlx::Error::Database(db_error) if db_error.constraint() == Some(EMAIL_UNIQUE_INDEX) => {
            AppError::DuplicateEmail
        }
        _ => AppError::DatabaseQueryError(error),
    }
}

pub async fn delete(unid: Uuid, ctx: &AppState) -> Result<(), AppError> {
    let _ = sqlx::query_scalar!("DELETE FROM employees WHERE unid = $1 RETURNING unid", unid)
        .fetch_optional(&ctx.pool)
        .await?;

    Ok(())
}
pub async fn ensure_exists(unid: Uuid, ctx: &AppState) -> Result<(), AppError> {
    let exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM employees WHERE unid = $1)",
        unid
    )
    .fetch_one(&ctx.pool)
    .await?
    .unwrap_or(false);

    if exists {
        Ok(())
    } else {
        Err(AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))
    }
}

pub async fn ensure_not_referenced(unid: Uuid, ctx: &AppState) -> Result<(), AppError> {
    let count = sqlx::query_scalar!(
        "
            SELECT ((SELECT COUNT(*) FROM employees WHERE manager_unid = $1) +
            (SELECT COUNT(*) FROM leave_requests WHERE employee_unid = $1)) AS count
            ",
        unid
    )
    .fetch_one(&ctx.pool)
    .await?
    .unwrap_or(0);

    if count > 0 {
        Err(AppError::RelatedEntity(ENTITY.to_owned()))
    } else {
        Ok(())
    }
}

/// Points the employee at a new picture (or none), returning the one it replaces.
pub async fn set_profile_picture(
    conn: &mut PgConnection,
    unid: Uuid,
    picture: Option<Uuid>,
) -> Result<Option<Uuid>, AppError> {
    // Lock the row, so two uploads at once can't both think they replaced the same picture.
    let old = sqlx::query_scalar!(
        "SELECT profile_picture_id FROM employees WHERE unid = $1 FOR UPDATE",
        unid
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| AppError::EntityUnidNotFound(unid, ENTITY.to_owned()))?;

    sqlx::query!(
        "UPDATE employees SET profile_picture_id = $2 WHERE unid = $1",
        unid,
        picture
    )
    .execute(&mut *conn)
    .await?;
    Ok(old)
}
