use derbe_core::error::AppError;
use sqlx::PgConnection;
use uuid::Uuid;

pub struct NewMediaFile<'a> {
    pub id: Uuid,
    pub purpose: &'a str,
    pub content_type: &'a str,
    pub byte_size: i32,
    pub original_filename: &'a str,
    pub uploaded_by: Uuid,
}

pub async fn insert(conn: &mut PgConnection, file: NewMediaFile<'_>) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO media_files (id, purpose, content_type, byte_size, original_filename, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
        file.id,
        file.purpose,
        file.content_type,
        file.byte_size,
        file.original_filename,
        file.uploaded_by,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut PgConnection, id: Uuid) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM media_files WHERE id = $1", id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}
