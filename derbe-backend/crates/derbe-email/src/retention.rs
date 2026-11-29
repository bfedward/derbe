//! Deletes sent emails once they're no longer needed. Pending and failed rows are kept.

use std::time::Duration;

use sqlx::PgPool;

/// How long a sent email is kept. Deleting a row frees its event_key, so this must be longer
/// than any chance of the same event being queued again.
pub const SENT_RETENTION_DAYS: i32 = 30;
const RUN_EVERY: Duration = Duration::from_secs(60 * 60);

pub fn spawn(pool: PgPool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(RUN_EVERY);
        loop {
            ticker.tick().await;
            match delete_sent_older_than(&pool, SENT_RETENTION_DAYS).await {
                Ok(0) => {}
                Ok(count) => tracing::info!(count, "deleted old sent emails"),
                Err(error) => tracing::error!(%error, "email retention cleanup failed"),
            }
        }
    });
}

pub async fn delete_sent_older_than(pool: &PgPool, days: i32) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        "DELETE FROM email_outbox WHERE sent_at < now() - make_interval(days => $1)",
        days
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}
