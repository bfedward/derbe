use derbe_core::model::EmployeeRole::{Admin, RegularUser};
use reqwest::StatusCode;
use serde_json::json;
use test_helpers::{cleanup_test_app, get_response_body_as_json, seed_employee};

use crate::test_helpers::{create_leave_type, login_as, spawn_app};

mod test_helpers;

#[tokio::test]
async fn create_leave_request_fails_with_unknown_employee() {
    let app = test_helpers::spawn_app().await;
    let (_admin, client) =
        test_helpers::login_as(&app, derbe_core::model::EmployeeRole::Admin).await;

    let body = serde_json::json!({
        "employee_unid": uuid::Uuid::nil(),
        "leave_type_id": 1,
        "leave_status": "Pending",
        "values": serde_json::json!({
            "date_from": "2024-05-20",
            "date_to": "2024-05-24",
            "first_day_half": false,
            "last_day_half": false
        }),
        "date_requested": "2024-05-11T13:48:48.739+00:00",
        "date_finalised": null,
        "notes": null
    });

    let response = client
        .post(format!("{}/leaveRequests", app.address))
        .json(&body)
        .send()
        .await
        .expect("Failed to create leave request");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Print the raw response text
    let response_text = response.text().await.expect("Failed to get response text");

    // Attempt to parse the response as JSON
    let error_message: serde_json::Value =
        serde_json::from_str(&response_text).expect("Failed to parse JSON");
    assert_eq!(
        error_message["error"],
        format!("Employee with id {} not found!", uuid::Uuid::nil())
    );

    test_helpers::cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_server_computes_the_duration() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    // (date_to, first_day_half, expected)
    for (date_to, half, expected) in [("2030-06-03", true, 0.5), ("2030-06-04", false, 2.0)] {
        let response = admin
            .post(format!("{}/leaveRequests", app.address))
            .json(&json!({
                "employee_unid": owner.unid,
                "leave_type_id": leave_type["id"],
                "leave_status": "Pending",
                "values": {
                    "date_from": "2030-06-03",
                    "date_to": date_to,
                    "first_day_half": half,
                    "last_day_half": false,
                },
                "date_requested": "2030-01-10T09:00:00+00:00",
                "date_finalised": null,
                "notes": null,
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::CREATED);
        let body = get_response_body_as_json(response).await;
        let stored: f64 =
            sqlx::query_scalar("SELECT total_duration FROM leave_requests WHERE id = $1")
                .bind(body["id"].as_i64().unwrap() as i32)
                .fetch_one(&app.ctx.pool)
                .await
                .unwrap();
        assert_eq!(stored, expected);
    }
    cleanup_test_app(app).await;
}
