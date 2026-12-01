use std::time::Duration;

use derbe_core::{
    error::AppError,
    model::EmployeeRole::{Admin, RegularUser},
};
use derbe_leave_requests::dto::request::{LeaveRequestUpdate, LeaveRequestValues};
use reqwest::StatusCode;
use test_helpers::{cleanup_test_app, login_as, spawn_app};

use crate::test_helpers::{
    accepted_leave, create_leave_type, leave_request, put_status, seed_employee,
};

mod test_helpers;

#[tokio::test]
async fn a_partly_overlapping_request_cannot_be_accepted() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    accepted_leave(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-14",
    )
    .await;
    let second = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-12",
        "2030-06-18",
    )
    .await;

    let response = put_status(&admin, &app, &second["id"], "Accepted").await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_fully_overlapping_request_cannot_be_accepted() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    accepted_leave(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-14",
    )
    .await;
    let second = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-12",
        "2030-06-13",
    )
    .await;

    let response = put_status(&admin, &app, &second["id"], "Accepted").await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_one_of_two_overlapping_requests_can_be_accepted() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;
    let first = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-14",
    )
    .await;
    let second = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-12",
        "2030-06-18",
    )
    .await;

    let (a, b) = tokio::join!(
        put_status(&admin, &app, &first["id"], "Accepted"),
        put_status(&admin, &app, &second["id"], "Accepted"),
    );

    let accepted = [a.status(), b.status()]
        .iter()
        .filter(|status| **status == StatusCode::OK)
        .count();
    assert_eq!(accepted, 1);
    cleanup_test_app(app).await;
}

#[tokio::test]
async fn acceptance_checks_dates_saved_while_it_waited() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    accepted_leave(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-14",
    )
    .await;
    // Doesn't overlap yet.
    let second = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-20",
        "2030-06-24",
    )
    .await;

    // Like an employee's edit still in progress: the row is locked and the new,
    // overlapping dates aren't committed yet.
    let mut edit = app.ctx.pool.begin().await.unwrap();
    sqlx::query("UPDATE leave_requests SET date_from = '2030-06-12' WHERE id = $1")
        .bind(second["id"].as_i64().unwrap() as i32)
        .execute(&mut *edit)
        .await
        .unwrap();

    let (response, ()) = tokio::join!(put_status(&admin, &app, &second["id"], "Accepted"), async {
        // Give the acceptance time to start and reach the locked row.
        tokio::time::sleep(Duration::from_millis(300)).await;
        edit.commit().await.unwrap();
    },);

    // The acceptance waited for the edit, then saw the overlap.
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_edit_cannot_change_a_request_that_was_decided_in_the_meantime() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;
    let leave = leave_request(
        &app,
        &admin,
        owner.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-14",
    )
    .await;
    let id = leave["id"].as_i64().unwrap() as i32;
    put_status(&admin, &app, &leave["id"], "Accepted").await;

    // Calls the repository directly: like an edit that passed the handler's
    // More Info Required check just before the request was accepted.
    let result = derbe_leave_requests::repository::update(
        id,
        LeaveRequestUpdate {
            leave_type_id: leave_type["id"].as_i64().unwrap() as i32,
            values: LeaveRequestValues {
                date_from: "2030-06-01".parse().unwrap(),
                date_to: "2030-06-30".parse().unwrap(),
                first_day_half: false,
                last_day_half: false,
            },
            notes: None,
        },
        20.0,
        &app.ctx,
    )
    .await;

    assert!(matches!(result, Err(AppError::Conflict(_))));
    let date_to: String =
        sqlx::query_scalar("SELECT date_to::text FROM leave_requests WHERE id = $1")
            .bind(id)
            .fetch_one(&app.ctx.pool)
            .await
            .unwrap();
    assert_eq!(date_to, "2030-06-14", "the accepted dates are unchanged");
    cleanup_test_app(app).await;
}
