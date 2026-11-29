//! Admins and managers for their own team, can email an employee a link to set a new password.

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use test_helpers::{
    SeededUser, TestApp, cleanup_test_app, create_employee, login_as, login_client, outbox_rows,
    seed_employee, spawn_app,
};
use uuid::Uuid;

mod test_helpers;

/// The password `seed_employee` gives every seeded employee.
const SEEDED_PASSWORD: &str = "test-password";
const NEW_PASSWORD: &str = "a-brand-new-password";

async fn reset(app: &TestApp, client: &Client, unid: Uuid) -> Response {
    client
        .post(format!("{}/employees/{}/resetPassword", app.address, unid))
        .send()
        .await
        .expect("Failed to post resetPassword")
}

/// Raw tokens from the reset emails queued for `email`, oldest first. The worker never runs
/// in tests, so they're still in the payload.
async fn reset_tokens(app: &TestApp, email: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT payload->>'token' FROM email_outbox
         WHERE template = 'password_reset' AND recipient = $1
         ORDER BY id",
    )
    .bind(email)
    .fetch_all(&app.ctx.pool)
    .await
    .unwrap()
}

async fn set_password(app: &TestApp, token: &str, password: &str) -> StatusCode {
    Client::new()
        .post(format!("{}/setPassword", app.address))
        .json(&json!({ "token": token, "password": password }))
        .send()
        .await
        .expect("Failed to post setPassword")
        .status()
}

async fn login_status(app: &TestApp, email: &str, password: &str) -> StatusCode {
    Client::new()
        .post(format!("{}/login", app.address))
        .json(&json!({ "email": email, "password": password }))
        .send()
        .await
        .expect("Failed to post login")
        .status()
}

/// A manager and their direct report.
async fn team(app: &TestApp) -> (SeededUser, Client, SeededUser) {
    let boss = seed_employee(app, "Boss", Manager, None).await;
    let report = seed_employee(app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(app, &boss).await;
    (boss, boss_client, report)
}

#[tokio::test]
async fn manager_resetting_their_report_queues_one_reset_email() {
    let app = spawn_app().await;
    let (_boss, boss_client, report) = team(&app).await;

    let response = reset(&app, &boss_client, report.unid).await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let rows = outbox_rows(&app).await;
    assert_eq!(rows.len(), 1);
    let (event_key, recipient, template) = &rows[0];
    assert!(event_key.starts_with(&format!("employee:{}:password-reset:", report.unid)));
    assert_eq!(recipient, &report.email);
    assert_eq!(template, "password_reset");

    let payload: Value = sqlx::query_scalar("SELECT payload FROM email_outbox")
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap();
    assert_eq!(payload["first_name"], "Report");
    assert_eq!(payload["requested_by"], "Boss Testerson");
    let token = payload["token"].as_str().unwrap();
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn another_manager_cannot_reset_a_report() {
    let app = spawn_app().await;
    let (_boss, _boss_client, report) = team(&app).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let other_client = login_client(&app, &other_boss).await;

    let response = reset(&app, &other_client, report.unid).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(outbox_rows(&app).await.is_empty());

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_cannot_reset_a_password_even_their_own() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;
    let colleague = seed_employee(&app, "Colleague", RegularUser, None).await;

    for unid in [user.unid, colleague.unid] {
        let response = reset(&app, &client, unid).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    assert!(outbox_rows(&app).await.is_empty());

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn admin_can_reset_anyone() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let (boss, _boss_client, report) = team(&app).await;

    for unid in [boss.unid, report.unid] {
        let response = reset(&app, &admin_client, unid).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    assert_eq!(outbox_rows(&app).await.len(), 2);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_old_password_works_until_the_reset_link_sets_a_new_one() {
    let app = spawn_app().await;
    let (_boss, boss_client, report) = team(&app).await;
    reset(&app, &boss_client, report.unid).await;

    // Sending the reset doesn't lock them out.
    assert_eq!(
        login_status(&app, &report.email, SEEDED_PASSWORD).await,
        StatusCode::OK
    );

    let token = &reset_tokens(&app, &report.email).await[0];
    assert_eq!(
        set_password(&app, token, NEW_PASSWORD).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        login_status(&app, &report.email, NEW_PASSWORD).await,
        StatusCode::OK
    );
    assert_eq!(
        login_status(&app, &report.email, SEEDED_PASSWORD).await,
        StatusCode::UNAUTHORIZED
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_second_reset_replaces_the_first_link() {
    let app = spawn_app().await;
    let (_boss, boss_client, report) = team(&app).await;
    reset(&app, &boss_client, report.unid).await;
    reset(&app, &boss_client, report.unid).await;

    let tokens = reset_tokens(&app, &report.email).await;
    assert_eq!(tokens.len(), 2, "each reset is its own email");

    assert_eq!(
        set_password(&app, &tokens[0], NEW_PASSWORD).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        set_password(&app, &tokens[1], NEW_PASSWORD).await,
        StatusCode::NO_CONTENT
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_reset_replaces_an_unaccepted_invitation() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let nina = create_employee("Nina", &admin_client, &app).await;
    let nina_unid: Uuid = nina["employee_unid"].as_str().unwrap().parse().unwrap();
    let email = nina["email"].as_str().unwrap();
    let invite_token: String = sqlx::query_scalar(
        "SELECT payload->>'token' FROM email_outbox
         WHERE template = 'employee_invite' AND recipient = $1",
    )
    .bind(email)
    .fetch_one(&app.ctx.pool)
    .await
    .unwrap();

    reset(&app, &admin_client, nina_unid).await;

    assert_eq!(
        set_password(&app, &invite_token, NEW_PASSWORD).await,
        StatusCode::BAD_REQUEST
    );
    let reset_token = &reset_tokens(&app, email).await[0];
    assert_eq!(
        set_password(&app, reset_token, NEW_PASSWORD).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        login_status(&app, email, NEW_PASSWORD).await,
        StatusCode::OK
    );

    cleanup_test_app(app).await;
}
