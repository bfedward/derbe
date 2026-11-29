//! The worker against a fake Resend server: sent, retried, and given-up paths.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU16, Ordering},
};

use axum::{Json, Router, extract::State, http::HeaderMap, http::StatusCode, routing::post};
use derbe_email::{
    sender::ResendClient,
    worker::{EmailWorker, MAX_ATTEMPTS},
};
use secrecy::SecretBox;
use serde_json::{Value, json};
use sqlx::PgPool;
use test_helpers::{cleanup_test_app, spawn_app};
use tokio::net::TcpListener;

mod test_helpers;

struct RecordedRequest {
    idempotency_key: Option<String>,
    authorization: Option<String>,
    body: Value,
}

#[derive(Clone)]
struct FakeResend {
    status: Arc<AtomicU16>,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl FakeResend {
    fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

/// Starts a fake Resend that answers every `POST /emails` with `status`.
async fn spawn_fake_resend(status: u16) -> (String, FakeResend) {
    let fake = FakeResend {
        status: Arc::new(AtomicU16::new(status)),
        requests: Arc::default(),
    };
    let router = Router::new()
        .route("/emails", post(fake_send))
        .with_state(fake.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (url, fake)
}

async fn fake_send(
    State(fake): State<FakeResend>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    fake.requests.lock().unwrap().push(RecordedRequest {
        idempotency_key: header("idempotency-key"),
        authorization: header("authorization"),
        body,
    });
    let status = StatusCode::from_u16(fake.status.load(Ordering::SeqCst)).unwrap();
    let body = if status == StatusCode::CONFLICT {
        json!({
            "statusCode": 409,
            "name": "concurrent_idempotent_requests",
            "message": "Another request with the same idempotency key is still in progress.",
        })
    } else {
        json!({ "id": "fake-email-id" })
    };
    (status, Json(body))
}

fn worker(pool: &PgPool, resend_url: String) -> EmailWorker {
    let client = ResendClient::new(
        resend_url,
        SecretBox::new(Box::new("re_test".to_owned())),
        "Derbe <test@notify.derbe.app>".to_owned(),
    );
    EmailWorker::new(pool.clone(), client, "https://derbe.test".to_owned())
}

async fn queue_email(pool: &PgPool, event_key: &str, template: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO email_outbox (event_key, recipient, template, payload)
         VALUES ($1, 'mandy@derbe.test', $2, $3) RETURNING id",
    )
    .bind(event_key)
    .bind(template)
    .bind(json!({
        "request_id": 7,
        "employee_name": "Emma Testerson",
        "leave_type": "Annual",
        "date_from": "2030-05-20",
        "date_to": "2030-05-24",
        "total_duration": 5.0,
        "notes": null,
    }))
    .fetch_one(pool)
    .await
    .unwrap()
}

/// (sent, attempt_count, retry_is_in_the_future, last_error)
async fn row_state(pool: &PgPool, id: i64) -> (bool, i32, bool, Option<String>) {
    sqlx::query_as(
        "SELECT sent_at IS NOT NULL, attempt_count, next_attempt_at > now(), last_error
         FROM email_outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn backdate(pool: &PgPool, id: i64, interval: &str, attempt_count: i32) {
    sqlx::query(
        "UPDATE email_outbox
         SET created_at = now() - $2::interval, attempt_count = $3
         WHERE id = $1",
    )
    .bind(id)
    .bind(interval)
    .bind(attempt_count)
    .execute(pool)
    .await
    .unwrap();
}

async fn is_failed(pool: &PgPool, id: i64) -> bool {
    sqlx::query_scalar("SELECT failed_at IS NOT NULL FROM email_outbox WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_successful_send_marks_the_row_sent_and_uses_the_event_key() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(200).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;

    let worker = worker(pool, url);
    worker.process_batch().await.unwrap();

    let (sent, attempts, _, last_error) = row_state(pool, id).await;
    assert!(sent);
    assert_eq!(attempts, 0);
    assert_eq!(last_error, None);

    {
        let requests = fake.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(
            request.idempotency_key.as_deref(),
            Some("leave-request:7:created")
        );
        assert_eq!(request.authorization.as_deref(), Some("Bearer re_test"));
        assert_eq!(request.body["to"], json!(["mandy@derbe.test"]));
        assert_eq!(
            request.body["subject"],
            "New leave request from Emma Testerson"
        );
        assert!(
            request.body["html"]
                .as_str()
                .unwrap()
                .contains("https://derbe.test/leave-request/7")
        );
    }

    // A sent row is never sent again.
    worker.process_batch().await.unwrap();
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_server_error_stays_pending_and_is_retried_later() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(500).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    let worker = worker(pool, url);

    worker.process_batch().await.unwrap();

    let (sent, attempts, retry_later, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert_eq!(attempts, 1);
    assert!(
        retry_later,
        "next_attempt_at should be pushed into the future"
    );
    assert!(last_error.unwrap().contains("500"));

    // Not due yet, so an immediate second batch doesn't call Resend again.
    worker.process_batch().await.unwrap();
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_client_error_gives_up_without_retrying() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(422).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    let worker = worker(pool, url);

    worker.process_batch().await.unwrap();

    let (sent, attempts, _, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert_eq!(attempts, 1);
    assert!(is_failed(pool, id).await);
    assert!(last_error.is_some());

    // Even when due, a given-up row is not claimed again.
    sqlx::query("UPDATE email_outbox SET next_attempt_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    worker.process_batch().await.unwrap();
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_unknown_template_is_never_marked_sent() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(200).await;
    let id = queue_email(pool, "mystery:1", "does_not_exist").await;

    worker(pool, url).process_batch().await.unwrap();

    let (sent, attempts, _, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert_eq!(attempts, 0);
    assert!(is_failed(pool, id).await);
    assert!(last_error.unwrap().contains("unknown template"));
    assert_eq!(fake.request_count(), 0);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_worker_does_not_start_without_an_api_key() {
    let app = spawn_app().await;

    // Neither a missing nor a blank key should panic or start the loop.
    derbe_email::worker::spawn(
        app.ctx.pool.clone(),
        None,
        "Derbe <test@notify.derbe.app>".to_owned(),
        "http://127.0.0.1:1".to_owned(),
        "https://derbe.test".to_owned(),
    );
    derbe_email::worker::spawn(
        app.ctx.pool.clone(),
        Some(SecretBox::new(Box::new("   ".to_owned()))),
        "Derbe <test@notify.derbe.app>".to_owned(),
        "http://127.0.0.1:1".to_owned(),
        "https://derbe.test".to_owned(),
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_retry_past_the_idempotency_cutoff_is_given_up_without_sending() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(200).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    backdate(pool, id, "23 hours 30 minutes", 2).await;

    worker(pool, url).process_batch().await.unwrap();

    let (sent, attempts, _, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert_eq!(attempts, 2);
    assert!(is_failed(pool, id).await);
    assert!(last_error.unwrap().contains("idempotency key"));
    assert_eq!(fake.request_count(), 0);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_retry_inside_the_cutoff_is_still_sent() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(200).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    backdate(pool, id, "12 hours", 4).await;

    worker(pool, url).process_batch().await.unwrap();

    let (sent, _, _, _) = row_state(pool, id).await;
    assert!(sent);
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_token_is_removed_from_an_invitation_once_it_is_sent() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(200).await;
    let token = "ab".repeat(32);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO email_outbox (event_key, recipient, template, payload)
         VALUES ('employee:x:invite:1', 'nina@derbe.test', 'employee_invite', $1)
         RETURNING id",
    )
    .bind(json!({ "first_name": "Nina", "invited_by": "Ada Testerson", "token": token }))
    .fetch_one(pool)
    .await
    .unwrap();

    worker(pool, url).process_batch().await.unwrap();

    let (sent, token_left, first_name): (bool, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT sent_at IS NOT NULL, payload->>'token', payload->>'first_name'
         FROM email_outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(sent);
    assert_eq!(
        token_left, None,
        "the raw token must not stay in the outbox"
    );
    assert_eq!(
        first_name.as_deref(),
        Some("Nina"),
        "only the token is removed"
    );

    // The email itself did carry the link.
    {
        let requests = fake.requests.lock().unwrap();
        let html = requests[0].body["html"].as_str().unwrap();
        assert!(html.contains(&format!("https://derbe.test/set-password#token={token}")));
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_concurrent_idempotency_conflict_is_retried_later() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(409).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    let worker = worker(pool, url);

    worker.process_batch().await.unwrap();

    let (sent, attempts, retry_later, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert!(!is_failed(pool, id).await, "this 409 is safe to retry");
    assert_eq!(attempts, 1);
    assert!(retry_later);
    assert!(
        last_error
            .unwrap()
            .contains("concurrent_idempotent_requests")
    );
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn running_out_of_retries_marks_the_row_failed_with_the_real_count() {
    let app = spawn_app().await;
    let pool = &app.ctx.pool;
    let (url, fake) = spawn_fake_resend(500).await;
    let id = queue_email(pool, "leave-request:7:created", "leave_request_submitted").await;
    // One attempt left, still well inside the idempotency cutoff.
    backdate(pool, id, "1 hour", MAX_ATTEMPTS - 1).await;
    let worker = worker(pool, url);

    worker.process_batch().await.unwrap();

    let (sent, attempts, _, last_error) = row_state(pool, id).await;
    assert!(!sent);
    assert!(is_failed(pool, id).await);
    assert_eq!(attempts, MAX_ATTEMPTS);
    assert!(last_error.unwrap().contains("500"));

    // A failed row is never claimed again, even when due.
    sqlx::query("UPDATE email_outbox SET next_attempt_at = now() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    worker.process_batch().await.unwrap();
    assert_eq!(fake.request_count(), 1);

    cleanup_test_app(app).await;
}
