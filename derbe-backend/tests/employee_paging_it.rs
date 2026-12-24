//! The Organisation list: filters keep employees matching any value of each filter and
//! every filter set, search matches part of the full name, deleted employees are left out,
//! and pages follow the cursor.

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use test_helpers::{
    SeededUser, TestApp, cleanup_test_app, create_division, create_location,
    get_response_body_as_json, login_as, seed_employee, spawn_app,
};

mod test_helpers;

/// "First Last" for each row, the page's `next_cursor`, and the whole body.
async fn employees(
    app: &TestApp,
    client: &Client,
    query: &str,
) -> (Vec<String>, Option<String>, Value) {
    let response = client
        .get(format!("{}/employees?{query}", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{query}");
    let body = get_response_body_as_json(response).await;
    let names = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            format!(
                "{} {}",
                row["first_name"].as_str().unwrap(),
                row["last_name"].as_str().unwrap()
            )
        })
        .collect();
    let cursor = body["next_cursor"].as_str().map(str::to_owned);
    (names, cursor, body)
}

fn id(entity: &Value) -> i32 {
    i32::try_from(entity["id"].as_i64().unwrap()).unwrap()
}

/// `seed_employee` puts everyone in the seeded division and location.
async fn place(app: &TestApp, employee: &SeededUser, division: &Value, location: &Value) {
    sqlx::query("UPDATE employees SET division_id = $1, location_id = $2 WHERE unid = $3")
        .bind(id(division))
        .bind(id(location))
        .bind(employee.unid)
        .execute(&app.ctx.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn filters_match_any_value_of_each_filter_and_every_filter_set() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let technology = create_division("Technology", &admin, &app).await;
    let sales = create_division("Sales", &admin, &app).await;
    let london = create_location("London", &admin, &app).await;
    let cardiff = create_location("Cardiff", &admin, &app).await;
    let york = create_location("York", &admin, &app).await;
    for (name, division, location) in [
        ("Ann", &technology, &london),
        ("Ben", &technology, &cardiff),
        ("Cat", &technology, &york),
        ("Dan", &sales, &london),
    ] {
        let employee = seed_employee(&app, name, RegularUser, None).await;
        place(&app, &employee, division, location).await;
    }

    // Technology, and London or Cardiff.
    let query = format!(
        "division_id={}&location_id={}&location_id={}",
        id(&technology),
        id(&london),
        id(&cardiff)
    );
    assert_eq!(
        employees(&app, &admin, &query).await.0,
        ["Ann Testerson", "Ben Testerson"]
    );

    // Technology or Sales, and London.
    let query = format!(
        "division_id={}&division_id={}&location_id={}",
        id(&technology),
        id(&sales),
        id(&london)
    );
    assert_eq!(
        employees(&app, &admin, &query).await.0,
        ["Ann Testerson", "Dan Testerson"]
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_manager_filter_finds_direct_reports_and_rows_carry_names() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    seed_employee(&app, "Ann", RegularUser, Some(boss.unid)).await;
    seed_employee(&app, "Ben", RegularUser, Some(boss.unid)).await;
    seed_employee(&app, "Cat", RegularUser, Some(other_boss.unid)).await;

    let (names, _, body) = employees(&app, &admin, &format!("manager_unid={}", boss.unid)).await;
    assert_eq!(names, ["Ann Testerson", "Ben Testerson"]);
    let row = &body["rows"][0];
    assert_eq!(row["manager_name"], "Boss Testerson");
    assert_eq!(row["division"], "Seed division");
    assert_eq!(row["location"], "Seed location");

    let both = format!(
        "manager_unid={}&manager_unid={}",
        boss.unid, other_boss.unid
    );
    assert_eq!(
        employees(&app, &admin, &both).await.0,
        ["Ann Testerson", "Ben Testerson", "Cat Testerson"]
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn search_matches_part_of_the_full_name_and_deleted_employees_are_left_out() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let team = create_division("Search Team", &admin, &app).await;
    let office = create_location("Search Office", &admin, &app).await;
    for name in ["Anna", "Annie", "Bob"] {
        let employee = seed_employee(&app, name, RegularUser, None).await;
        place(&app, &employee, &team, &office).await;
        if name == "Annie" {
            sqlx::query("UPDATE employees SET deleted_at = now() WHERE unid = $1")
                .bind(employee.unid)
                .execute(&app.ctx.pool)
                .await
                .unwrap();
        }
    }

    let in_team = format!("division_id={}", id(&team));
    assert_eq!(
        employees(&app, &admin, &format!("{in_team}&search=ANN"))
            .await
            .0,
        ["Anna Testerson"]
    );
    // The full name, first and last together.
    assert_eq!(
        employees(&app, &admin, &format!("{in_team}&search=bob%20tes"))
            .await
            .0,
        ["Bob Testerson"]
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn pages_follow_the_cursor() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let team = create_division("Paging Team", &admin, &app).await;
    let office = create_location("Paging Office", &admin, &app).await;
    // Created in reverse, so the order can only come from the query.
    for n in (1..=12).rev() {
        let employee = seed_employee(&app, &format!("P{n:02}"), RegularUser, None).await;
        place(&app, &employee, &team, &office).await;
    }
    let in_team = format!("division_id={}&limit=10", id(&team));

    let (first, cursor, _) = employees(&app, &admin, &in_team).await;
    let expected: Vec<String> = (1..=10).map(|n| format!("P{n:02} Testerson")).collect();
    assert_eq!(first, expected);

    let cursor = cursor.expect("a second page");
    let (second, end, _) = employees(&app, &admin, &format!("{in_team}&after={cursor}")).await;
    assert_eq!(second, ["P11 Testerson", "P12 Testerson"]);
    assert_eq!(end, None);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn all_returns_every_employee_with_only_the_fields_pickers_need() {
    let app = spawn_app().await;
    let (admin_user, admin) = login_as(&app, Admin).await;

    let response = admin
        .get(format!("{}/employees/all", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = get_response_body_as_json(response).await;
    let me = body
        .as_array()
        .unwrap()
        .iter()
        .find(|employee| employee["employee_unid"] == admin_user.unid.to_string())
        .expect("the admin is in the list");

    assert_eq!(me["role"], "Admin");
    for left_out in ["email", "division_id", "location_id", "employment_type"] {
        assert!(me.get(left_out).is_none(), "{left_out} should not be sent");
    }

    cleanup_test_app(app).await;
}
