//! The All Leave calendar returns accepted leave that overlaps the month,
//! including requests that start or end in another month.

use derbe_core::model::EmployeeRole::{Admin, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use test_helpers::{
    TestApp, cleanup_test_app, create_leave_type, get_response_body_as_json, login_as, put_status,
    seed_employee, spawn_app,
};
use uuid::Uuid;

mod test_helpers;

/// Creates a pending leave request for `owner` from `date_from` to `date_to`.
async fn leave_request(
    app: &TestApp,
    admin: &Client,
    owner: Uuid,
    leave_type_id: &Value,
    date_from: &str,
    date_to: &str,
) -> Value {
    let response = admin
        .post(format!("{}/leaveRequests", app.address))
        .json(&json!({
            "employee_unid": owner,
            "leave_type_id": leave_type_id,
            "leave_status": "Pending",
            "values": {
                "date_from": date_from,
                "date_to": date_to,
                "first_day_half": false,
                "last_day_half": false,
                "total_duration": 5.0,
            },
            "date_requested": "2030-01-10T09:00:00+00:00",
            "date_finalised": null,
            "notes": null,
        }))
        .send()
        .await
        .unwrap();
    let status = response.status();
    let body = get_response_body_as_json(response).await;
    assert_eq!(status, StatusCode::CREATED, "creating leave: {body}");
    body
}

/// Creates a leave request for `owner` and accepts it as the admin.
async fn accepted_leave(
    app: &TestApp,
    admin: &Client,
    owner: Uuid,
    leave_type_id: &Value,
    date_from: &str,
    date_to: &str,
) {
    let leave = leave_request(app, admin, owner, leave_type_id, date_from, date_to).await;
    let response = put_status(admin, app, &leave["id"], "Accepted").await;
    assert_eq!(response.status(), StatusCode::OK, "accepting leave");
}

/// (employee_name, date_from, date_to) for every leave in the range, sorted.
async fn all_leave(
    app: &TestApp,
    client: &Client,
    date_from: &str,
    date_to: &str,
) -> Vec<(String, String, String)> {
    let response = client
        .post(format!("{}/allLeave", app.address))
        .json(&json!({ "date_from": date_from, "date_to": date_to }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = get_response_body_as_json(response).await;

    let mut leaves: Vec<(String, String, String)> = body
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|employee| {
            let name = employee["employee_name"].as_str().unwrap().to_owned();
            employee["leaves"]
                .as_array()
                .unwrap()
                .iter()
                .map(move |leave| {
                    (
                        name.clone(),
                        leave["date_from"].as_str().unwrap().to_owned(),
                        leave["date_to"].as_str().unwrap().to_owned(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    leaves.sort();
    leaves
}

fn leave(name: &str, date_from: &str, date_to: &str) -> (String, String, String) {
    (name.to_owned(), date_from.to_owned(), date_to.to_owned())
}

#[tokio::test]
async fn all_leave_includes_accepted_leave_that_overlaps_the_month() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;

    // Different employees, because one employee can't have overlapping accepted leave.
    let spanning = seed_employee(&app, "Spanning", RegularUser, None).await;
    let long = seed_employee(&app, "Long", RegularUser, None).await;
    let waiting = seed_employee(&app, "Waiting", RegularUser, None).await;

    // Starts in May and ends in June.
    accepted_leave(
        &app,
        &admin,
        spanning.unid,
        &leave_type["id"],
        "2030-05-28",
        "2030-06-03",
    )
    .await;
    // Starts in April and runs through all of May into June.
    accepted_leave(
        &app,
        &admin,
        long.unid,
        &leave_type["id"],
        "2030-04-25",
        "2030-06-10",
    )
    .await;
    // Overlaps June but is still pending, so it never appears.
    leave_request(
        &app,
        &admin,
        waiting.unid,
        &leave_type["id"],
        "2030-06-12",
        "2030-06-14",
    )
    .await;

    let both = vec![
        leave("Long Testerson", "2030-04-25", "2030-06-10"),
        leave("Spanning Testerson", "2030-05-28", "2030-06-03"),
    ];

    assert_eq!(
        all_leave(&app, &admin, "2030-05-01", "2030-05-31").await,
        both,
        "May"
    );
    assert_eq!(
        all_leave(&app, &admin, "2030-06-01", "2030-06-30").await,
        both,
        "June"
    );
    assert_eq!(
        all_leave(&app, &admin, "2030-07-01", "2030-07-31").await,
        vec![],
        "July"
    );
    assert_eq!(
        all_leave(&app, &admin, "2030-04-01", "2030-04-30").await,
        vec![leave("Long Testerson", "2030-04-25", "2030-06-10")],
        "April"
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn all_leave_includes_leave_that_starts_or_ends_on_the_edge_of_the_month() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let ends = seed_employee(&app, "Ends", RegularUser, None).await;
    let starts = seed_employee(&app, "Starts", RegularUser, None).await;

    // Ends on the first day of June, and starts on the last day of June.
    accepted_leave(
        &app,
        &admin,
        ends.unid,
        &leave_type["id"],
        "2030-05-27",
        "2030-06-01",
    )
    .await;
    accepted_leave(
        &app,
        &admin,
        starts.unid,
        &leave_type["id"],
        "2030-06-30",
        "2030-07-02",
    )
    .await;

    assert_eq!(
        all_leave(&app, &admin, "2030-06-01", "2030-06-30").await,
        vec![
            leave("Ends Testerson", "2030-05-27", "2030-06-01"),
            leave("Starts Testerson", "2030-06-30", "2030-07-02"),
        ]
    );

    cleanup_test_app(app).await;
}
