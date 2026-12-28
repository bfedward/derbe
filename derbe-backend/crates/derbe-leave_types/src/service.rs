use crate::dto::request::LeaveTypeCreate;
use derbe_core::pagination::Page;
use derbe_core::state::AppState;
use derbe_core::{error::AppError, pagination::PageQuery};

use crate::{dto::response::LeaveTypeResponse, repository};

pub async fn get_by_id(id: i32, ctx: &AppState) -> Result<LeaveTypeResponse, AppError> {
    repository::get_by_id(id, ctx).await
}

pub async fn list(ctx: &AppState) -> Result<Vec<LeaveTypeResponse>, AppError> {
    repository::list(ctx).await
}

pub async fn page(query: &PageQuery, ctx: &AppState) -> Result<Page<LeaveTypeResponse>, AppError> {
    let rows = repository::page(
        query.search_pattern().as_deref(),
        query.after,
        query.fetch_limit(),
        ctx,
    )
    .await?;
    Ok(Page::from_rows(rows, query, |leave_type| leave_type.id))
}

pub async fn ensure_exists(id: i32, ctx: &AppState) -> Result<(), AppError> {
    repository::ensure_exists(id, ctx).await
}

pub async fn create(dto: LeaveTypeCreate, ctx: &AppState) -> Result<LeaveTypeResponse, AppError> {
    repository::create(dto, ctx).await
}
