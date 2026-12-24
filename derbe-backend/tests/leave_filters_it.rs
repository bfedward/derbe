//! My Leave and Team Leave filters: leave overlapping the dates is included (either date
//! may be left out), My Leave filters by any of several statuses, and pages follow the
//! cursor (My Leave newest first, Team Leave oldest first).

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use test_helpers::{
    SeededUser, TestApp, cleanup_test_app, create_leave_type, get_response_body_as_json,
    leave_request, login_as, login_client, put_status, seed_employee, spawn_app,
};

mod test_helpers;

// All Mondays to Tuesdays or Fridays, so every request has working days.
const EARLY: (&str, &str) = ("2031-03-03", "2031-03-04");
const MIDDLE: (&str, &str) = ("2031-03-10", "2031-03-14");
const LATE: (&str, &str) = ("2031-04-07", "2031-04-08");

/// The `date_from` of each row, and the page's `next_cursor`.
async fn starts(
    app: &TestApp,
    client: &Client,
    path: &str,
    query: &str,
) -> (Vec<String>, Option<i64>) {
    let response = client
        .get(format!("{}{path}?{query}", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{path}?{query}");
    let body = get_response_body_as_json(response).await;
    let starts = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["date_from"].as_str().unwrap().to_owned())
        .collect();
    (starts, body["next_cursor"].as_i64())
}

struct Mine {
    admin: Client,
    client: Client,
    early: Value,
    late: Value,
}

/// An employee with three pending requests, plus a colleague with one of their own.
async fn mine(app: &TestApp) -> Mine {
    let (_admin, admin) = login_as(app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, app).await;
    let me = seed_employee(app, "Me", RegularUser, None).await;
    let colleague = seed_employee(app, "Colleague", RegularUser, None).await;
    let early = leave_request(app, &admin, me.unid, &leave_type["id"], EARLY.0, EARLY.1).await;
    leave_request(app, &admin, me.unid, &leave_type["id"], MIDDLE.0, MIDDLE.1).await;
    let late = leave_request(app, &admin, me.unid, &leave_type["id"], LATE.0, LATE.1).await;
    leave_request(
        app,
        &admin,
        colleague.unid,
        &leave_type["id"],
        MIDDLE.0,
        MIDDLE.1,
    )
    .await;
    let client = login_client(app, &me).await;
    Mine {
        admin,
        client,
        early,
        late,
    }
}

#[tokio::test]
async fn my_leave_includes_leave_that_overlaps_the_dates_newest_first() {
    let app = spawn_app().await;
    let m = mine(&app).await;
    let my_leave = async |query: &str| starts(&app, &m.client, "/myLeave", query).await.0;

    assert_eq!(my_leave("").await, [LATE.0, MIDDLE.0, EARLY.0]);
    // EARLY ends on the 4th, so it overlaps a range that starts that day.
    assert_eq!(
        my_leave("date_from=2031-03-04").await,
        [LATE.0, MIDDLE.0, EARLY.0]
    );
    assert_eq!(my_leave("date_from=2031-03-05").await, [LATE.0, MIDDLE.0]);
    // MIDDLE starts on the 10th, so it overlaps a range that ends that day.
    assert_eq!(my_leave("date_to=2031-03-10").await, [MIDDLE.0, EARLY.0]);
    assert_eq!(
        my_leave("date_from=2031-03-04&date_to=2031-03-10").await,
        [MIDDLE.0, EARLY.0]
    );
    // Between EARLY and MIDDLE there is nothing.
    assert!(
        my_leave("date_from=2031-03-05&date_to=2031-03-09")
            .await
            .is_empty()
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn my_leave_filters_by_any_of_the_statuses() {
    let app = spawn_app().await;
    let m = mine(&app).await;
    let accepted = put_status(&m.admin, &app, &m.early["id"], "Accepted").await;
    assert_eq!(accepted.status(), StatusCode::OK);
    let cancelled = put_status(&m.client, &app, &m.late["id"], "Cancelled").await;
    assert_eq!(cancelled.status(), StatusCode::OK);
    let my_leave = async |query: &str| starts(&app, &m.client, "/myLeave", query).await.0;

    assert_eq!(my_leave("status=Pending").await, [MIDDLE.0]);
    assert_eq!(
        my_leave("status=Pending&status=Accepted").await,
        [MIDDLE.0, EARLY.0]
    );
    assert_eq!(my_leave("status=Cancelled").await, [LATE.0]);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn my_leave_pages_follow_the_cursor_and_hold_only_my_own() {
    let app = spawn_app().await;
    let m = mine(&app).await;

    let (first, cursor) = starts(&app, &m.client, "/myLeave", "limit=2").await;
    assert_eq!(first, [LATE.0, MIDDLE.0]);
    let query = format!("limit=2&after={}", cursor.expect("a second page"));
    let (second, end) = starts(&app, &m.client, "/myLeave", &query).await;
    // Only my EARLY request: the colleague's MIDDLE request is never shown.
    assert_eq!(second, [EARLY.0]);
    assert_eq!(end, None);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_range_that_ends_before_it_starts_is_refused() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;

    for path in ["/myLeave", "/teamLeave"] {
        let response = admin
            .get(format!(
                "{}{path}?date_from=2031-03-10&date_to=2031-03-01",
                app.address
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{path}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn team_leave_filters_by_dates_and_pages_soonest_first() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let boss: SeededUser = seed_employee(&app, "Boss", Manager, None).await;
    let ann = seed_employee(&app, "Ann", RegularUser, Some(boss.unid)).await;
    let ben = seed_employee(&app, "Ben", RegularUser, Some(boss.unid)).await;
    leave_request(&app, &admin, ann.unid, &leave_type["id"], EARLY.0, EARLY.1).await;
    leave_request(
        &app,
        &admin,
        ben.unid,
        &leave_type["id"],
        MIDDLE.0,
        MIDDLE.1,
    )
    .await;
    leave_request(&app, &admin, ann.unid, &leave_type["id"], LATE.0, LATE.1).await;
    let boss = login_client(&app, &boss).await;
    let team = async |query: &str| starts(&app, &boss, "/teamLeave", query).await.0;

    assert_eq!(team("").await, [EARLY.0, MIDDLE.0, LATE.0]);
    assert_eq!(team("date_from=2031-03-05").await, [MIDDLE.0, LATE.0]);
    assert_eq!(team("date_to=2031-03-10").await, [EARLY.0, MIDDLE.0]);

    let (first, cursor) = starts(&app, &boss, "/teamLeave", "limit=2").await;
    assert_eq!(first, [EARLY.0, MIDDLE.0]);
    let query = format!("limit=2&after={}", cursor.expect("a second page"));
    assert_eq!(starts(&app, &boss, "/teamLeave", &query).await.0, [LATE.0]);

    cleanup_test_app(app).await;
}
