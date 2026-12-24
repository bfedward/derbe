//! The All Leave calendar returns accepted leave that overlaps the month,
//! including requests that start or end in another month.

use derbe_core::model::EmployeeRole::{Admin, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use test_helpers::{
    TestApp, accepted_leave, cleanup_test_app, create_leave_type, get_response_body_as_json,
    leave_request, login_as, seed_employee, spawn_app,
};
use uuid::Uuid;

use crate::test_helpers::{create_division, create_location, place};

mod test_helpers;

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

/// (employee_unid, employee_name, each leave's date_from) exactly as returned, in order.
async fn all_leave_groups(
    app: &TestApp,
    client: &Client,
    date_from: &str,
    date_to: &str,
) -> Vec<(String, String, Vec<String>)> {
    let response = client
        .post(format!("{}/allLeave", app.address))
        .json(&json!({ "date_from": date_from, "date_to": date_to }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|employee| {
            (
                employee["employee_unid"].as_str().unwrap().to_owned(),
                employee["employee_name"].as_str().unwrap().to_owned(),
                employee["leaves"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|leave| leave["date_from"].as_str().unwrap().to_owned())
                    .collect(),
            )
        })
        .collect()
}

/// `seed_employee` builds the email from the first name, so two people with the same name
/// are seeded with different names, then renamed.
async fn rename(app: &TestApp, unid: Uuid, first_name: &str, last_name: &str) {
    sqlx::query("UPDATE employees SET first_name = $1, last_name = $2 WHERE unid = $3")
        .bind(first_name)
        .bind(last_name)
        .bind(unid)
        .execute(&app.ctx.pool)
        .await
        .expect("Failed to rename the employee");
}

/// The first names of everyone with leave in June 2030, with the given filters.
async fn names_in_june(
    app: &TestApp,
    client: &Client,
    division_ids: Value,
    location_ids: Value,
) -> Vec<String> {
    let response = client
        .post(format!("{}/allLeave", app.address))
        .json(&json!({
            "date_from": "2030-06-01",
            "date_to": "2030-06-30",
            "division_ids": division_ids,
            "location_ids": location_ids,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|employee| employee["employee_name"].as_str().unwrap().to_owned())
        .collect()
}

/// The status of `POST /allLeave` for the range.
async fn all_leave_status(
    app: &TestApp,
    client: &Client,
    date_from: &str,
    date_to: &str,
) -> StatusCode {
    client
        .post(format!("{}/allLeave", app.address))
        .json(&json!({ "date_from": date_from, "date_to": date_to }))
        .send()
        .await
        .unwrap()
        .status()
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

#[tokio::test]
async fn employees_with_the_same_name_are_listed_separately_in_name_order() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let emma = seed_employee(&app, "Emma", RegularUser, None).await;
    let other_emma = seed_employee(&app, "Otheremma", RegularUser, None).await;
    rename(&app, other_emma.unid, "Emma", "Testerson").await;
    let zoe = seed_employee(&app, "Zoe", RegularUser, None).await;
    rename(&app, zoe.unid, "Zoe", "Adams").await;

    let annual = &leave_type["id"];
    accepted_leave(&app, &admin, emma.unid, annual, "2030-06-03", "2030-06-04").await;
    accepted_leave(&app, &admin, emma.unid, annual, "2030-06-17", "2030-06-18").await;
    accepted_leave(
        &app,
        &admin,
        other_emma.unid,
        annual,
        "2030-06-10",
        "2030-06-11",
    )
    .await;
    accepted_leave(&app, &admin, zoe.unid, annual, "2030-06-24", "2030-06-25").await;

    // Zoe Adams sorts first by surname. The two Emma Testersons sort by id, which is how
    // the query breaks the tie. Each person's leave is newest first.
    let mut emmas = vec![
        (
            emma.unid.to_string(),
            "Emma Testerson".to_owned(),
            vec!["2030-06-17".to_owned(), "2030-06-03".to_owned()],
        ),
        (
            other_emma.unid.to_string(),
            "Emma Testerson".to_owned(),
            vec!["2030-06-10".to_owned()],
        ),
    ];
    emmas.sort();
    let mut expected = vec![(
        zoe.unid.to_string(),
        "Zoe Adams".to_owned(),
        vec!["2030-06-24".to_owned()],
    )];
    expected.extend(emmas);

    assert_eq!(
        all_leave_groups(&app, &admin, "2030-06-01", "2030-06-30").await,
        expected
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn leave_of_deleted_employees_is_left_out() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let staying = seed_employee(&app, "Staying", RegularUser, None).await;
    let leaving = seed_employee(&app, "Leaving", RegularUser, None).await;
    accepted_leave(
        &app,
        &admin,
        staying.unid,
        &leave_type["id"],
        "2030-06-03",
        "2030-06-04",
    )
    .await;
    accepted_leave(
        &app,
        &admin,
        leaving.unid,
        &leave_type["id"],
        "2030-06-10",
        "2030-06-11",
    )
    .await;

    sqlx::query("UPDATE employees SET deleted_at = now() WHERE unid = $1")
        .bind(leaving.unid)
        .execute(&app.ctx.pool)
        .await
        .expect("Failed to delete the employee");

    assert_eq!(
        all_leave(&app, &admin, "2030-06-01", "2030-06-30").await,
        vec![leave("Staying Testerson", "2030-06-03", "2030-06-04")]
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn all_leave_filters_by_any_of_the_divisions_and_locations() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let sales = create_division("Sales", &admin, &app).await;
    let support = create_division("Support", &admin, &app).await;
    let paris = create_location("Paris", &admin, &app).await;
    let rome = create_location("Rome", &admin, &app).await;

    for (name, division, location) in [
        ("Ana", &sales, &paris),
        ("Bo", &sales, &rome),
        ("Cy", &support, &rome),
    ] {
        let employee = seed_employee(&app, name, RegularUser, None).await;
        place(&app, &employee, division, location).await;
        accepted_leave(
            &app,
            &admin,
            employee.unid,
            &leave_type["id"],
            "2030-06-03",
            "2030-06-04",
        )
        .await;
    }
    let (ana, bo, cy) = ("Ana Testerson", "Bo Testerson", "Cy Testerson");

    assert_eq!(
        names_in_june(&app, &admin, json!([]), json!([])).await,
        [ana, bo, cy]
    );
    assert_eq!(
        names_in_june(&app, &admin, json!([sales["id"]]), json!([])).await,
        [ana, bo]
    );
    assert_eq!(
        names_in_june(&app, &admin, json!([]), json!([rome["id"]])).await,
        [bo, cy]
    );
    assert_eq!(
        names_in_june(
            &app,
            &admin,
            json!([sales["id"], support["id"]]),
            json!([paris["id"]])
        )
        .await,
        [ana]
    );
    assert_eq!(
        names_in_june(&app, &admin, json!([support["id"]]), json!([paris["id"]])).await,
        Vec::<String>::new()
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn all_leave_accepts_at_most_a_month_that_ends_on_or_after_it_starts() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;

    for (from, to) in [
        ("2030-05-01", "2030-05-31"), // a 31-day month: the longest allowed
        ("2030-02-01", "2030-02-28"), // the shortest month
        ("2030-05-15", "2030-05-15"), // a single day
    ] {
        assert_eq!(
            all_leave_status(&app, &admin, from, to).await,
            StatusCode::OK,
            "{from} to {to}"
        );
    }

    for (from, to) in [
        ("2030-05-01", "2030-06-01"), // one day too long
        ("2030-05-01", "2030-06-30"), // two months
        ("1900-01-01", "2999-12-31"), // everything
        ("2030-05-31", "2030-05-01"), // ends before it starts
    ] {
        assert_eq!(
            all_leave_status(&app, &admin, from, to).await,
            StatusCode::BAD_REQUEST,
            "{from} to {to}"
        );
    }

    cleanup_test_app(app).await;
}
