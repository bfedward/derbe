use crate::dto::request::DivisionCreate;
use derbe_core::pagination::Page;
use derbe_core::state::AppState;
use derbe_core::{error::AppError, pagination::PageQuery};

use crate::{dto::response::DivisionResponse, repository};

pub async fn get_by_id(id: i32, ctx: &AppState) -> Result<DivisionResponse, AppError> {
    repository::get_by_id(id, ctx).await
}

pub async fn list(ctx: &AppState) -> Result<Vec<DivisionResponse>, AppError> {
    repository::list(ctx).await
}

pub async fn page(query: &PageQuery, ctx: &AppState) -> Result<Page<DivisionResponse>, AppError> {
    let rows = repository::page(
        query.search_pattern().as_deref(),
        query.after,
        query.fetch_limit(),
        ctx,
    )
    .await?;
    Ok(Page::from_rows(rows, query, |division| division.id))
}

pub async fn ensure_exists(id: i32, ctx: &AppState) -> Result<(), AppError> {
    repository::ensure_exists(id, ctx).await
}

pub async fn create(dto: DivisionCreate, ctx: &AppState) -> Result<DivisionResponse, AppError> {
    repository::create(dto, ctx).await
}
