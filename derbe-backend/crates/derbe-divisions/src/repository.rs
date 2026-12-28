use crate::dto::request::{DivisionCreate, DivisionUpdate};
use derbe_core::error::AppError;
use derbe_core::state::AppState;

use crate::dto::response::DivisionResponse;

const ENTITY: &str = "Division";

pub async fn get_by_id(id: i32, ctx: &AppState) -> Result<DivisionResponse, AppError> {
    sqlx::query_as!(
        DivisionResponse,
        r#"
            SELECT id, name
            FROM divisions
            WHERE id = $1
            "#,
        id
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

/// Every division, by name.
pub async fn list(ctx: &AppState) -> Result<Vec<DivisionResponse>, AppError> {
    Ok(sqlx::query_as!(
        DivisionResponse,
        r#"
            SELECT id, name
            FROM divisions
            ORDER BY name, id
            "#,
    )
    .fetch_all(&ctx.pool)
    .await?)
}

/// Up to `limit` divisions by name, after the one whose id is `after`, whose names match the
/// `ILIKE` pattern `search`. A deleted `after` row ends the list.
pub async fn page(
    search: Option<&str>,
    after: Option<i32>,
    limit: i64,
    ctx: &AppState,
) -> Result<Vec<DivisionResponse>, AppError> {
    Ok(sqlx::query_as!(
        DivisionResponse,
        r#"
            SELECT id, name
            FROM divisions
            WHERE ($1::text IS NULL OR name ILIKE $1)
              AND ($2::int IS NULL OR (name, id) >
                   (SELECT name, id FROM divisions WHERE id = $2))
            ORDER BY name, id
            LIMIT $3
            "#,
        search,
        after,
        limit
    )
    .fetch_all(&ctx.pool)
    .await?)
}

pub async fn create(
    create_dto: DivisionCreate,
    ctx: &AppState,
) -> Result<DivisionResponse, AppError> {
    sqlx::query_as!(
        DivisionResponse,
        r#"
            INSERT INTO divisions (name)
            VALUES ($1)
            RETURNING id, name
            "#,
        create_dto.name,
    )
    .fetch_one(&ctx.pool)
    .await
    .map_err(|error| AppError::duplicate_name_or_db(error, ENTITY))
}

pub async fn update(
    id: i32,
    dto: DivisionUpdate,
    ctx: &AppState,
) -> Result<DivisionResponse, AppError> {
    sqlx::query_as!(
        DivisionResponse,
        r#"
            UPDATE divisions
            SET name = $1
            WHERE id = $2
            RETURNING id,
                name
            "#,
        dto.name,
        id
    )
    .fetch_optional(&ctx.pool)
    .await
    .map_err(|error| AppError::duplicate_name_or_db(error, ENTITY))?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}

pub async fn delete(id: i32, ctx: &AppState) -> Result<(), AppError> {
    let _ = sqlx::query_scalar!("DELETE FROM divisions WHERE id = $1 RETURNING id", id)
        .fetch_optional(&ctx.pool)
        .await?;

    Ok(())
}
pub async fn ensure_exists(id: i32, ctx: &AppState) -> Result<(), AppError> {
    let exists = sqlx::query_scalar!("SELECT EXISTS(SELECT 1 FROM divisions WHERE id = $1)", id)
        .fetch_one(&ctx.pool)
        .await?
        .unwrap_or(false);

    if exists {
        Ok(())
    } else {
        Err(AppError::EntityNotFound(id, ENTITY.to_owned()))
    }
}

pub async fn ensure_not_referenced(id: i32, ctx: &AppState) -> Result<(), AppError> {
    let count = sqlx::query_scalar!(
        "
            SELECT COUNT(*) FROM employees WHERE division_id = $1
            ",
        id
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
