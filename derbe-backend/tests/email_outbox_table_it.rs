//! The email_outbox table's own rules: shape constraints (W4 item 5) and retention (item 6).

use derbe_email::retention::{SENT_RETENTION_DAYS, delete_sent_older_than};
use serde_json::{Value, json};
use sqlx::PgPool;
use test_helpers::{cleanup_test_app, spawn_app};

mod test_helpers;

async fn insert(
    pool: &PgPool,
    event_key: &str,
    recipient: &str,
    template: &str,
    payload: Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO email_outbox (event_key, recipient, template, payload)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(event_key)
    .bind(recipient)
    .bind(template)
    .bind(payload)
    .execute(pool)
    .await
    .map(|_| ())
}

/// The name of the constraint a failed insert broke.
fn broken_constraint(result: Result<(), sqlx::Error>) -> String {
    let error = result.expect_err("the insert should have been refused");
    error
        .as_database_error()
        .and_then(|e| e.constraint())
        .unwrap_or_else(|| panic!("not a constraint error: {error}"))
        .to_owned()
}

#[tokio::test]
async fn the_outbox_refuses_blank_fields_and_non_object_payloads() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;

    insert(
        pool,
        "ok:1",
        "a@derbe.test",
        "leave_request_submitted",
        json!({}),
    )
    .await
    .expect("a well-formed row is accepted");

    for (event_key, recipient, template, payload, constraint) in [
        (
            "  ",
            "a@derbe.test",
            "leave_request_submitted",
            json!({}),
            "email_outbox_event_key_not_blank",
        ),
        (
            "bad:2",
            "",
            "leave_request_submitted",
            json!({}),
            "email_outbox_recipient_not_blank",
        ),
        (
            "bad:3",
            "a@derbe.test",
            " ",
            json!({}),
            "email_outbox_template_not_blank",
        ),
        (
            "bad:4",
            "a@derbe.test",
            "leave_request_submitted",
            json!([1, 2]),
            "email_outbox_payload_is_object",
        ),
        (
            "bad:5",
            "a@derbe.test",
            "leave_request_submitted",
            json!("text"),
            "email_outbox_payload_is_object",
        ),
    ] {
        let result = insert(pool, event_key, recipient, template, payload).await;
        assert_eq!(broken_constraint(result), constraint);
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_row_cannot_be_both_sent_and_failed() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;

    let result = sqlx::query(
        "INSERT INTO email_outbox (event_key, recipient, template, payload, sent_at, failed_at)
         VALUES ('both:1', 'a@derbe.test', 'leave_request_submitted', '{}', now(), now())",
    )
    .execute(pool)
    .await
    .map(|_| ());

    assert_eq!(broken_constraint(result), "email_outbox_sent_or_failed");

    cleanup_test_app(app).await;
}

/// Inserts a row sent or failed this many days ago (`None` for neither). Returns its event key.
async fn aged_row(
    pool: &PgPool,
    event_key: &str,
    sent_days_ago: Option<i32>,
    failed_days_ago: Option<i32>,
) {
    sqlx::query(
        "INSERT INTO email_outbox (event_key, recipient, template, payload, sent_at, failed_at)
         VALUES ($1, 'a@derbe.test', 'leave_request_submitted', '{}',
                 now() - make_interval(days => $2), now() - make_interval(days => $3))",
    )
    .bind(event_key)
    .bind(sent_days_ago)
    .bind(failed_days_ago)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn retention_deletes_only_old_sent_rows() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let keep = SENT_RETENTION_DAYS;

    aged_row(pool, "old-sent", Some(keep + 1), None).await;
    aged_row(pool, "recent-sent", Some(keep - 1), None).await;
    aged_row(pool, "old-failed", None, Some(keep * 2)).await;
    aged_row(pool, "pending", None, None).await;

    let deleted = delete_sent_older_than(pool, keep).await.unwrap();

    assert_eq!(deleted, 1);
    let mut left: Vec<String> = sqlx::query_scalar("SELECT event_key FROM email_outbox")
        .fetch_all(pool)
        .await
        .unwrap();
    left.sort();
    assert_eq!(left, vec!["old-failed", "pending", "recent-sent"]);

    cleanup_test_app(app).await;
}
