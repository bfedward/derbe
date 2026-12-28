//! Paged lists: `?after=` follows the cursor in name order, `?limit=` stays between 1 and
//! 100, and `?search=` matches part of the name.

use derbe_core::model::EmployeeRole::Admin;
use reqwest::{Client, StatusCode};
use test_helpers::{
    TestApp, cleanup_test_app, create_division, create_leave_type, create_location,
    get_response_body_as_json, login_as, spawn_app,
};

mod test_helpers;

/// The names on one page, and its `next_cursor`.
async fn page(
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
    assert_eq!(response.status(), StatusCode::OK, "GET {path}?{query}");
    let body = get_response_body_as_json(response).await;
    let names = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_owned())
        .collect();
    (names, body["next_cursor"].as_i64())
}

/// Every location name, in the server's order. The tests compare pages with this rather
/// than guess which locations the migrations and `login_as` have already added.
async fn all_locations(app: &TestApp, client: &Client) -> Vec<String> {
    let response = client
        .get(format!("{}/locations/all", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_owned())
        .collect()
}

fn numbered(prefix: &str, numbers: std::ops::RangeInclusive<u32>) -> Vec<String> {
    numbers.map(|n| format!("{prefix} {n:02}")).collect()
}

#[tokio::test]
async fn pages_follow_the_cursor_in_name_order() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    // Created in reverse, so the order can only come from the query.
    for n in (1..=25).rev() {
        create_location(&format!("Branch {n:02}"), &admin, &app).await;
    }
    let everything = all_locations(&app, &admin).await;
    assert!(everything.len() <= 40, "the test expects exactly two pages");

    let (first, cursor) = page(&app, &admin, "/locations", "").await;
    assert_eq!(first, everything[..20]);
    let cursor = cursor.expect("a second page");

    let (second, end) = page(&app, &admin, "/locations", &format!("after={cursor}")).await;
    assert_eq!(second, everything[20..]);
    assert_eq!(end, None);

    // And the full list itself is in name order.
    let branches: Vec<String> = everything
        .into_iter()
        .filter(|name| name.starts_with("Branch "))
        .collect();
    assert_eq!(branches, numbered("Branch", 1..=25));

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_row_added_earlier_in_the_order_does_not_shift_the_next_page() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    for n in 1..=21 {
        create_location(&format!("Branch {n:02}"), &admin, &app).await;
    }
    let everything = all_locations(&app, &admin).await;
    let (_, cursor) = page(&app, &admin, "/locations", "").await;

    create_location("Branch 00", &admin, &app).await;

    let query = format!("after={}", cursor.expect("a second page"));
    let (second, _) = page(&app, &admin, "/locations", &query).await;
    // Exactly what came after row 20 before "Branch 00" was added.
    assert_eq!(second, everything[20..]);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_limit_stays_between_1_and_100() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    for n in 1..=25 {
        create_location(&format!("Branch {n:02}"), &admin, &app).await;
    }
    let everything = all_locations(&app, &admin).await;

    assert_eq!(page(&app, &admin, "/locations", "limit=0").await.0.len(), 1);
    assert_eq!(page(&app, &admin, "/locations", "limit=2").await.0.len(), 2);
    let (all, cursor) = page(&app, &admin, "/locations", "limit=1000").await;
    assert_eq!(all, everything);
    assert_eq!(cursor, None);

    let negative = admin
        .get(format!("{}/locations?limit=-1", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(negative.status(), StatusCode::BAD_REQUEST);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn search_matches_part_of_the_name_in_any_case_and_wildcards_literally() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    for name in ["50% Office", "500 Office", "A_B Office", "AxB Office"] {
        create_location(name, &admin, &app).await;
    }

    // `%25` is a URL-encoded `%`.
    let (percent, _) = page(&app, &admin, "/locations", "search=50%25").await;
    assert_eq!(percent, ["50% Office"]);
    let (underscore, _) = page(&app, &admin, "/locations", "search=a_b").await;
    assert_eq!(underscore, ["A_B Office"]);
    let (any_case, _) = page(&app, &admin, "/locations", "search=OFFICE").await;
    assert_eq!(any_case.len(), 4);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn all_returns_every_location_in_name_order() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let before = all_locations(&app, &admin).await.len();
    create_location("Zeta", &admin, &app).await;
    create_location("Alpha", &admin, &app).await;

    let names = all_locations(&app, &admin).await;

    assert_eq!(names.len(), before + 2);
    assert_eq!(names.first().map(String::as_str), Some("Alpha"));
    assert_eq!(names.last().map(String::as_str), Some("Zeta"));

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn divisions_and_leave_types_are_paged_the_same_way() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    for n in 1..=21 {
        create_division(&format!("Area {n:02}"), &admin, &app).await;
        create_leave_type(&format!("Kind {n:02}"), &admin, &app).await;
    }

    let (divisions, cursor) = page(&app, &admin, "/divisions", "").await;
    assert_eq!(divisions, numbered("Area", 1..=20));
    assert!(cursor.is_some());

    let (leave_types, cursor) = page(&app, &admin, "/leaveTypes", "").await;
    assert_eq!(leave_types, numbered("Kind", 1..=20));
    assert!(cursor.is_some());

    cleanup_test_app(app).await;
}
