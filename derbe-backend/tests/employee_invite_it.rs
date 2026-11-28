//! New employees get an invitation email with a one-use link to set their password.

use derbe_core::model::EmployeeRole::Admin;
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use test_helpers::{
    TestApp, cleanup_test_app, create_division, create_employee, create_location, do_post,
    employee_body, get_response_body_as_json, login_as, spawn_app,
};
use uuid::Uuid;

mod test_helpers;

const INVALID_LINK: &str = "This link is invalid or has expired.";
const GOOD_PASSWORD: &str = "a-good-long-password";

/// An admin creates "Nina". Returns her employee JSON and the raw token from her invitation.
async fn invite_nina(app: &TestApp) -> (Value, String) {
    let (_admin, admin) = login_as(app, Admin).await;
    let nina = create_employee("Nina", &admin, app).await;
    let token = invite_token(app, nina["email"].as_str().unwrap()).await;
    (nina, token)
}

/// The token in the queued invitation for `email`. The worker never runs in tests,
/// so it's still in the payload.
async fn invite_token(app: &TestApp, email: &str) -> String {
    sqlx::query_scalar(
        "SELECT payload->>'token' FROM email_outbox
         WHERE template = 'employee_invite' AND recipient = $1",
    )
    .bind(email)
    .fetch_one(&app.ctx.pool)
    .await
    .expect("no invitation was queued")
}

async fn set_password(app: &TestApp, token: &str, password: &str) -> Response {
    Client::new()
        .post(format!("{}/setPassword", app.address))
        .json(&json!({ "token": token, "password": password }))
        .send()
        .await
        .expect("Failed to post setPassword")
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

fn unid(employee: &Value) -> Uuid {
    employee["employee_unid"].as_str().unwrap().parse().unwrap()
}

async fn error_message(response: Response) -> String {
    get_response_body_as_json(response).await["error"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

// ---- Creating an employee ----

#[tokio::test]
async fn creating_an_employee_queues_one_invitation_with_a_token() {
    let app = spawn_app().await;
    let (nina, token) = invite_nina(&app).await;

    let invitations: Vec<(String, String)> = sqlx::query_as(
        "SELECT event_key, recipient FROM email_outbox WHERE template = 'employee_invite'",
    )
    .fetch_all(&app.ctx.pool)
    .await
    .unwrap();

    assert_eq!(invitations.len(), 1);
    assert_eq!(invitations[0].1, nina["email"].as_str().unwrap());
    assert!(
        invitations[0]
            .0
            .starts_with(&format!("employee:{}:invite:", unid(&nina)))
    );
    assert_eq!(token.len(), 64);
    assert!(token.chars().all(|c| c.is_ascii_hexdigit()));

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_new_employee_has_no_password_and_cannot_log_in() {
    let app = spawn_app().await;
    let (nina, _token) = invite_nina(&app).await;

    let has_password: bool =
        sqlx::query_scalar("SELECT password IS NOT NULL FROM employees WHERE unid = $1")
            .bind(unid(&nina))
            .fetch_one(&app.ctx.pool)
            .await
            .unwrap();

    assert!(!has_password);
    let email = nina["email"].as_str().unwrap();
    assert_eq!(
        login_status(&app, email, GOOD_PASSWORD).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login_status(&app, email, "").await,
        StatusCode::UNAUTHORIZED
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_a_hash_of_the_token_is_stored() {
    let app = spawn_app().await;
    let (nina, token) = invite_nina(&app).await;

    let (token_hash, purpose, unused, expires_in_about_a_day): (String, String, bool, bool) =
        sqlx::query_as(
            "SELECT token_hash, purpose, used_at IS NULL,
                    expires_at BETWEEN now() + interval '23 hours' AND now() + interval '25 hours'
             FROM employee_tokens WHERE employee_unid = $1",
        )
        .bind(unid(&nina))
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap();

    assert_eq!(token_hash, derbe_core::token::hash_token(&token));
    assert_ne!(token_hash, token, "the raw token must never be stored");
    assert_eq!(purpose, "set_password");
    assert!(unused);
    assert!(expires_in_about_a_day);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn no_employee_is_created_if_the_invitation_cannot_be_queued() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let division = create_division("Division", &admin, &app).await;
    let location = create_location("Location", &admin, &app).await;

    // From now on every outbox insert fails.
    sqlx::query("ALTER TABLE email_outbox ADD CONSTRAINT reject_all CHECK (false) NOT VALID")
        .execute(&app.ctx.pool)
        .await
        .unwrap();

    let response = do_post(
        &admin,
        format!("{}/employees", app.address),
        employee_body("Nina", "nina@derbe.test", &division, &location),
        "Failed to post employee",
    )
    .await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let (employees, tokens): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM employees WHERE email = 'nina@derbe.test'),
                (SELECT COUNT(*) FROM employee_tokens)",
    )
    .fetch_one(&app.ctx.pool)
    .await
    .unwrap();
    assert_eq!(employees, 0, "the employee must roll back with the email");
    assert_eq!(tokens, 0, "the token must roll back with the email");

    cleanup_test_app(app).await;
}

// ---- Setting the password ----

#[tokio::test]
async fn setting_a_password_with_the_token_lets_the_employee_log_in() {
    let app = spawn_app().await;
    let (nina, token) = invite_nina(&app).await;

    let response = set_password(&app, &token, GOOD_PASSWORD).await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        login_status(&app, nina["email"].as_str().unwrap(), GOOD_PASSWORD).await,
        StatusCode::OK
    );
    let (verified, token_used): (bool, bool) = sqlx::query_as(
        "SELECT e.email_verified_at IS NOT NULL, t.used_at IS NOT NULL
         FROM employees e JOIN employee_tokens t ON t.employee_unid = e.unid
         WHERE e.unid = $1",
    )
    .bind(unid(&nina))
    .fetch_one(&app.ctx.pool)
    .await
    .unwrap();
    assert!(
        verified,
        "following the link proves the email address works"
    );
    assert!(token_used);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_token_cannot_be_used_twice() {
    let app = spawn_app().await;
    let (nina, token) = invite_nina(&app).await;
    assert_eq!(
        set_password(&app, &token, GOOD_PASSWORD).await.status(),
        StatusCode::NO_CONTENT
    );

    let again = set_password(&app, &token, "a-different-password").await;

    assert_eq!(again.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_message(again).await, INVALID_LINK);
    let email = nina["email"].as_str().unwrap();
    assert_eq!(
        login_status(&app, email, GOOD_PASSWORD).await,
        StatusCode::OK
    );
    assert_eq!(
        login_status(&app, email, "a-different-password").await,
        StatusCode::UNAUTHORIZED,
        "the second attempt must not change the password"
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_expired_token_is_refused() {
    let app = spawn_app().await;
    let (nina, token) = invite_nina(&app).await;
    sqlx::query("UPDATE employee_tokens SET expires_at = now() - interval '1 minute'")
        .execute(&app.ctx.pool)
        .await
        .unwrap();

    let response = set_password(&app, &token, GOOD_PASSWORD).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_message(response).await, INVALID_LINK);
    assert_eq!(
        login_status(&app, nina["email"].as_str().unwrap(), GOOD_PASSWORD).await,
        StatusCode::UNAUTHORIZED
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_made_up_token_is_refused_with_the_same_message() {
    let app = spawn_app().await;
    let (_nina, _token) = invite_nina(&app).await;

    let response = set_password(&app, &derbe_core::token::new_token(), GOOD_PASSWORD).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        error_message(response).await,
        INVALID_LINK,
        "an unknown token must look the same as an expired or used one"
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn passwords_outside_12_to_72_characters_are_refused_without_using_up_the_token() {
    let app = spawn_app().await;
    let (_nina, token) = invite_nina(&app).await;

    for password in ["a".repeat(11), "a".repeat(73)] {
        let response = set_password(&app, &token, &password).await;
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "{} characters",
            password.len()
        );
        assert_ne!(
            error_message(response).await,
            INVALID_LINK,
            "should be a validation error"
        );
    }

    // The refused attempts didn't consume the token, and 12 characters is enough.
    let response = set_password(&app, &token, &"a".repeat(12)).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    cleanup_test_app(app).await;
}
