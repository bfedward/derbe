//! The daily limit and what each call cost, in `agent_usage`.

use chrono::NaiveDate;
use derbe_core::{error::AppError, state::AppState};
use uuid::Uuid;

use crate::claude::ModelUsage;

pub const DAILY_MESSAGE_LIMIT: i32 = 30;

/// Counts one message if the employee is under the limit, and says whether it did.
/// One statement, so requests arriving together cannot both take the last message.
pub async fn take_message(
    employee_unid: Uuid,
    day: NaiveDate,
    state: &AppState,
) -> Result<bool, AppError> {
    let taken = sqlx::query_scalar!(
        r#"
        INSERT INTO agent_usage (employee_unid, day, messages)
        VALUES ($1, $2, 1)
        ON CONFLICT (employee_unid, day)
        DO UPDATE SET messages = agent_usage.messages + 1
        WHERE agent_usage.messages < $3
        RETURNING messages
        "#,
        employee_unid,
        day,
        DAILY_MESSAGE_LIMIT
    )
    .fetch_optional(&state.pool)
    .await?;
    Ok(taken.is_some())
}

/// Adds the cost of an answered call. A failure here must not lose the answer, so it only logs.
pub async fn record(employee_unid: Uuid, day: NaiveDate, usage: ModelUsage, state: &AppState) {
    let result = sqlx::query!(
        r#"
        UPDATE agent_usage
        SET input_tokens = input_tokens + $3,
            output_tokens = output_tokens + $4,
            cost_usd = cost_usd + $5
        WHERE employee_unid = $1 AND day = $2
        "#,
        employee_unid,
        day,
        usage.input_tokens,
        usage.output_tokens,
        usage.cost_usd
    )
    .execute(&state.pool)
    .await;
    if let Err(error) = result {
        tracing::error!(%error, "could not record the assistant usage");
    }
}
