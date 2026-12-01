//! GET /employees/me: every logged-in employee can see their own profile, with names
//! filled in instead of ids.

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::Value;
use test_helpers::{
    TestApp, cleanup_test_app, get_response_body_as_json, login_as, login_client, seed_employee,
    spawn_app,
};

mod test_helpers;

async fn my_profile(app: &TestApp, client: &Client) -> (StatusCode, Value) {
    let response = client
        .get(format!("{}/employees/me", app.address))
        .send()
        .await
        .expect("Failed to get /employees/me");
    let status = response.status();
    (status, get_response_body_as_json(response).await)
}

#[tokio::test]
async fn every_role_can_see_their_own_profile() {
    let app = spawn_app().await;

    for role in [Admin, Manager, RegularUser] {
        let (user, client) = login_as(&app, role).await;

        let (status, profile) = my_profile(&app, &client).await;

        assert_eq!(status, StatusCode::OK, "{role}: {profile}");
        assert_eq!(profile["employee_unid"], user.unid.to_string(), "{role}");
        assert_eq!(profile["first_name"], user.first_name, "{role}");
        assert_eq!(profile["last_name"], user.last_name, "{role}");
        assert_eq!(profile["email"], user.email, "{role}");
        assert_eq!(profile["role"], user.role, "{role}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_profile_has_names_instead_of_ids() {
    let app = spawn_app().await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let client = login_client(&app, &report).await;

    let (status, profile) = my_profile(&app, &client).await;

    assert_eq!(status, StatusCode::OK, "{profile}");
    assert_eq!(profile["job_title"], "Tester");
    assert_eq!(profile["employment_type"], "Permanent");
    assert_eq!(profile["division"], "Seed division");
    assert_eq!(profile["location"], "Seed location");
    assert_eq!(profile["manager"], "Boss Testerson");
    // Only names: none of the ids the edit form uses.
    for id_field in ["division_id", "location_id", "manager_unid"] {
        assert!(profile.get(id_field).is_none(), "unexpected {id_field}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn someone_without_a_manager_gets_null_not_a_blank_name() {
    let app = spawn_app().await;
    let (_user, client) = login_as(&app, RegularUser).await;

    let (status, profile) = my_profile(&app, &client).await;

    assert_eq!(status, StatusCode::OK, "{profile}");
    assert!(
        profile["manager"].is_null(),
        "manager was {}",
        profile["manager"]
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_profile_needs_a_session() {
    let app = spawn_app().await;

    let response = Client::new()
        .get(format!("{}/employees/me", app.address))
        .send()
        .await
        .expect("Failed to get /employees/me");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    cleanup_test_app(app).await;
}
