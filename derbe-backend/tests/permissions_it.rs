//! One integration test per permission rule, through the real router,
//! with a real session cookie per role.

use derbe_core::model::EmployeeRole::{Admin, Demo, Manager, RegularUser};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use test_helpers::{
    TestApp, cleanup_test_app, create_division, create_leave_type, get_response_body_as_json,
    leave_type_body, login_as, login_client, seed_employee, spawn_app,
};
use uuid::Uuid;

use crate::test_helpers::{post_leave_request, put_status};

mod test_helpers;

fn employee_body(division: &Value, location: &Value, email: &str) -> Value {
    json!({
        "first_name": "Newcomer",
        "last_name": "Testerson",
        "job_title": "Tester",
        "division_id": division["id"],
        "employment_type": "Permanent",
        "location_id": location["id"],
        "manager_unid": null,
        "email": email,
    })
}

/// A pending leave request owned by `owner`, created by an admin.
async fn pending_leave_request(
    app: &TestApp,
    admin: &Client,
    owner: Uuid,
    leave_type_id: &Value,
) -> Value {
    let response = post_leave_request(admin, app, owner, leave_type_id).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    get_response_body_as_json(response).await
}

// Authentication

#[tokio::test]
async fn protected_routes_return_401_without_a_session() {
    let app = spawn_app().await;
    let client = Client::new();

    for path in ["/divisions", "/locations", "/employees", "/leaveTypes"] {
        let response = client
            .get(format!("{}{}", app.address, path))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "GET {path}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn login_fails_with_a_wrong_password() {
    let app = spawn_app().await;
    let user = seed_employee(&app, "Wrongpass", RegularUser, None).await;

    let response = Client::new()
        .post(format!("{}/login", app.address))
        .json(&json!({ "email": user.email, "password": "not-the-password" }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_deleted_employee_cannot_log_in() {
    let app = spawn_app().await;
    let user = seed_employee(&app, "Leaver", RegularUser, None).await;

    sqlx::query("UPDATE employees SET deleted_at = now() WHERE unid = $1")
        .bind(user.unid)
        .execute(&app.ctx.pool)
        .await
        .unwrap();

    let response = Client::new()
        .post(format!("{}/login", app.address))
        .json(&json!({ "email": user.email, "password": "test-password" }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn me_returns_the_role_of_the_logged_in_employee() {
    let app = spawn_app().await;

    for role in [Admin, Manager, RegularUser, Demo] {
        let (user, client) = login_as(&app, role).await;
        let response = client
            .get(format!("{}/me", app.address))
            .send()
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let me = get_response_body_as_json(response).await;
        assert_eq!(me["role"], role.to_string());
        assert_eq!(me["first_name"], user.first_name);
        assert_eq!(me["last_name"], user.last_name);
        assert_eq!(me["unid"], user.unid.to_string());
    }

    cleanup_test_app(app).await;
}

// Divisions, locations and leave types: Admin creates, every role reads

#[tokio::test]
async fn only_admin_can_create_divisions() {
    let app = spawn_app().await;

    for (role, expected) in [
        (Admin, StatusCode::CREATED),
        (Manager, StatusCode::FORBIDDEN),
        (RegularUser, StatusCode::FORBIDDEN),
        (Demo, StatusCode::FORBIDDEN),
    ] {
        let (_user, client) = login_as(&app, role).await;
        let response = client
            .post(format!("{}/divisions", app.address))
            .json(&json!({ "name": format!("Division of {role}") }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{role} creating a division");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_admin_can_create_locations() {
    let app = spawn_app().await;

    for (role, expected) in [
        (Admin, StatusCode::CREATED),
        (Manager, StatusCode::FORBIDDEN),
        (RegularUser, StatusCode::FORBIDDEN),
        (Demo, StatusCode::FORBIDDEN),
    ] {
        let (_user, client) = login_as(&app, role).await;
        let response = client
            .post(format!("{}/locations", app.address))
            .json(&json!({ "name": format!("Location of {role}") }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{role} creating a location");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_admin_can_create_leave_types() {
    let app = spawn_app().await;

    for (role, expected) in [
        (Admin, StatusCode::CREATED),
        (Manager, StatusCode::FORBIDDEN),
        (RegularUser, StatusCode::FORBIDDEN),
        (Demo, StatusCode::FORBIDDEN),
    ] {
        let (_user, client) = login_as(&app, role).await;
        let response = client
            .post(format!("{}/leaveTypes", app.address))
            .json(&leave_type_body(&format!("Type of {role}")))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{role} creating a leave type");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn every_role_can_read_divisions_locations_and_leave_types() {
    let app = spawn_app().await;

    for role in [Admin, Manager, RegularUser, Demo] {
        let (_user, client) = login_as(&app, role).await;
        for path in ["/divisions", "/locations", "/leaveTypes"] {
            let response = client
                .get(format!("{}{}", app.address, path))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{role} reading {path}");
        }
    }

    cleanup_test_app(app).await;
}

// Employees

#[tokio::test]
async fn manager_creates_employees_but_regular_user_and_demo_cannot() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let division = create_division("Ops", &admin_client, &app).await;
    let location = test_helpers::create_location("HQ", &admin_client, &app).await;

    for (role, expected) in [
        (Manager, StatusCode::CREATED),
        (RegularUser, StatusCode::FORBIDDEN),
        (Demo, StatusCode::FORBIDDEN),
    ] {
        let (user, client) = login_as(&app, role).await;
        let mut body = employee_body(
            &division,
            &location,
            &format!("new-{}@derbe.test", role.to_string().to_lowercase()),
        );
        // A manager's new hire must report to them.
        body["manager_unid"] = user.unid.to_string().into();
        let response = client
            .post(format!("{}/employees", app.address))
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        let body = response.text().await.unwrap();
        assert_eq!(status, expected, "{role} creating an employee: {body}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn demo_cannot_update_an_employee_but_can_list_them() {
    let app = spawn_app().await;
    let (demo, client) = login_as(&app, Demo).await;

    let list = client
        .get(format!("{}/employees", app.address))
        .send()
        .await
        .unwrap();
    assert_eq!(list.status(), StatusCode::OK);

    let update = client
        .put(format!("{}/employees/{}", app.address, demo.unid))
        .json(&json!({
            "first_name": "Renamed",
            "last_name": "Testerson",
            "job_title": "Tester",
            "division_id": 1,
            "employment_type": "Permanent",
            "location_id": 1,
            "manager_unid": null,
            "email": demo.email,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(update.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_cannot_update_someone_else() {
    let app = spawn_app().await;
    let (_user, client) = login_as(&app, RegularUser).await;
    let other = seed_employee(&app, "Colleague", RegularUser, None).await;

    let response = client
        .put(format!("{}/employees/{}", app.address, other.unid))
        .json(&json!({
            "first_name": "Renamed",
            "last_name": "Testerson",
            "job_title": "Tester",
            "division_id": 1,
            "employment_type": "Permanent",
            "location_id": 1,
            "manager_unid": null,
            "email": other.email,
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

// Leave requests

#[tokio::test]
async fn regular_user_creates_their_own_leave_request_but_not_someone_elses() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;
    let other = seed_employee(&app, "Colleague", RegularUser, None).await;

    let own = post_leave_request(&client, &app, user.unid, &leave_type["id"]).await;
    assert_eq!(own.status(), StatusCode::CREATED);

    let someone_elses = post_leave_request(&client, &app, other.unid, &leave_type["id"]).await;
    assert_eq!(someone_elses.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn demo_cannot_create_a_leave_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (demo, client) = login_as(&app, Demo).await;

    let response = post_leave_request(&client, &app, demo.unid, &leave_type["id"]).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_approves_a_report_but_not_their_own_leave() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let manager = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(manager.unid)).await;
    let manager_client = login_client(&app, &manager).await;

    let reports_leave =
        pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    let own_leave =
        pending_leave_request(&app, &admin_client, manager.unid, &leave_type["id"]).await;

    let approve_report = put_status(&manager_client, &app, &reports_leave["id"], "Accepted").await;
    assert_eq!(approve_report.status(), StatusCode::OK);

    let approve_own = put_status(&manager_client, &app, &own_leave["id"], "Accepted").await;
    assert_eq!(approve_own.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_cannot_approve_the_leave_of_someone_who_is_not_a_report() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (_manager, manager_client) = login_as(&app, Manager).await;
    let stranger = seed_employee(&app, "Stranger", RegularUser, None).await;

    let leave = pending_leave_request(&app, &admin_client, stranger.unid, &leave_type["id"]).await;
    let response = put_status(&manager_client, &app, &leave["id"], "Accepted").await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_cannot_approve_even_their_own_leave() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;
    let response = put_status(&client, &app, &leave["id"], "Accepted").await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_can_cancel_their_own_leave_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;
    let response = put_status(&client, &app, &leave["id"], "Cancelled").await;

    assert_eq!(response.status(), StatusCode::OK);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_rejected_leave_request_cannot_go_back_to_pending() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;
    let rejected = put_status(&admin_client, &app, &leave["id"], "Rejected").await;
    assert_eq!(rejected.status(), StatusCode::OK);

    let back_to_pending = put_status(&client, &app, &leave["id"], "Pending").await;

    assert_eq!(back_to_pending.status(), StatusCode::BAD_REQUEST);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_cannot_view_someone_elses_leave_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let owner = seed_employee(&app, "Owner", RegularUser, None).await;
    let snoop = seed_employee(&app, "Snoop", RegularUser, None).await;
    let leave = pending_leave_request(&app, &admin_client, owner.unid, &leave_type["id"]).await;

    let owner_client = login_client(&app, &owner).await;
    let snoop_client = login_client(&app, &snoop).await;
    let url = format!("{}/leaveRequests/{}", app.address, leave["id"]);

    let response = owner_client.get(&url).send().await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = get_response_body_as_json(response).await;

    assert_eq!(body["employee_name"], "Owner Testerson");
    assert_eq!(body["leave_type"], "Annual");
    assert_eq!(
        body["id"], leave["id"],
        "the existing fields are still at the top level"
    );

    assert_eq!(
        snoop_client.get(&url).send().await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_can_view_a_reports_leave_request_but_not_a_strangers() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let stranger = seed_employee(&app, "Stranger", RegularUser, None).await;
    let reports_leave =
        pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    let strangers_leave =
        pending_leave_request(&app, &admin_client, stranger.unid, &leave_type["id"]).await;

    let boss_client = login_client(&app, &boss).await;
    let get = |id: &Value| {
        boss_client
            .get(format!("{}/leaveRequests/{}", app.address, id))
            .send()
    };

    assert_eq!(
        get(&reports_leave["id"]).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(
        get(&strangers_leave["id"]).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    cleanup_test_app(app).await;
}

// Leave request status changes: who may make each one

/// Sets the status as `client` and checks it worked, for arranging a test.
async fn set_status(app: &TestApp, client: &Client, id: &Value, status: &str) {
    let response = put_status(client, app, id, status).await;
    let code = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(code, StatusCode::OK, "setting {status}: {body}");
}

/// The details response for a leave request, as `client` sees it.
async fn leave_details(app: &TestApp, client: &Client, id: &Value) -> Value {
    let response = client
        .get(format!("{}/leaveRequests/{}", app.address, id))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response).await
}

#[tokio::test]
async fn employee_resubmits_their_more_info_required_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;
    let report_client = login_client(&app, &report).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    set_status(&app, &boss_client, &leave["id"], "MoreInfoReq").await;

    let response = put_status(&report_client, &app, &leave["id"], "Pending").await;

    assert_eq!(response.status(), StatusCode::OK);
    let body = get_response_body_as_json(response).await;
    assert_eq!(body["leave_status"], "Pending");

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_the_employee_can_resubmit_their_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    set_status(&app, &boss_client, &leave["id"], "MoreInfoReq").await;

    for (who, client) in [("their manager", &boss_client), ("an admin", &admin_client)] {
        let response = put_status(client, &app, &leave["id"], "Pending").await;
        assert_eq!(
            response.status(),
            StatusCode::FORBIDDEN,
            "{who} re-submitting"
        );
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn employee_cannot_decide_their_own_leave_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;

    for status in ["Rejected", "MoreInfoReq"] {
        let response = put_status(&client, &app, &leave["id"], status).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "setting {status}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_can_cancel_their_own_pending_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (manager, manager_client) = login_as(&app, Manager).await;

    let leave = pending_leave_request(&app, &admin_client, manager.unid, &leave_type["id"]).await;
    let response = put_status(&manager_client, &app, &leave["id"], "Cancelled").await;

    assert_eq!(response.status(), StatusCode::OK);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_cannot_cancel_a_reports_request() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    let response = put_status(&boss_client, &app, &leave["id"], "Cancelled").await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

// Leave request details: what the logged-in user may do

#[tokio::test]
async fn details_say_who_can_decide_and_who_can_cancel() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;
    let report_client = login_client(&app, &report).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;

    // (who, client, can_decide, can_cancel) while the request is pending.
    for (who, client, can_decide, can_cancel) in [
        ("the employee", &report_client, false, true),
        ("their manager", &boss_client, true, false),
        ("an admin", &admin_client, true, false),
    ] {
        let details = leave_details(&app, client, &leave["id"]).await;
        assert_eq!(details["can_decide"], can_decide, "{who}: can_decide");
        assert_eq!(details["can_cancel"], can_cancel, "{who}: can_cancel");
        assert_eq!(details["can_resubmit"], false, "{who}: can_resubmit");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn details_offer_resubmit_only_to_the_employee_while_more_info_is_required() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;
    let report_client = login_client(&app, &report).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    set_status(&app, &boss_client, &leave["id"], "MoreInfoReq").await;

    let employee_view = leave_details(&app, &report_client, &leave["id"]).await;
    assert_eq!(employee_view["can_resubmit"], true);
    assert_eq!(employee_view["can_cancel"], true);

    let manager_view = leave_details(&app, &boss_client, &leave["id"]).await;
    assert_eq!(manager_view["can_resubmit"], false);
    assert_eq!(manager_view["can_decide"], true);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn details_offer_nothing_once_the_request_is_accepted() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;
    let report_client = login_client(&app, &report).await;

    let leave = pending_leave_request(&app, &admin_client, report.unid, &leave_type["id"]).await;
    set_status(&app, &boss_client, &leave["id"], "Accepted").await;

    for (who, client) in [
        ("the employee", &report_client),
        ("their manager", &boss_client),
        ("an admin", &admin_client),
    ] {
        let details = leave_details(&app, client, &leave["id"]).await;
        for flag in ["can_decide", "can_cancel", "can_resubmit"] {
            assert_eq!(details[flag], false, "{who}: {flag}");
        }
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_pending_leave_request_cannot_be_edited() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;

    let response = client
        .put(format!("{}/leaveRequests/{}", app.address, leave["id"]))
        .json(&json!({
            "employee_unid": user.unid,
            "leave_type_id": leave_type["id"],
            "values": {
                "date_from": "2030-05-20",
                "date_to": "2030-05-21",
                "first_day_half": false,
                "last_day_half": false
            },
            "date_requested": "2030-05-11T13:48:48.739+00:00",
            "notes": "Trying to change it",
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_update_cannot_move_a_request_to_another_employee() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;
    let other = seed_employee(&app, "Sam", RegularUser, None).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;
    set_status(&app, &admin_client, &leave["id"], "MoreInfoReq").await;

    let response = client
        .put(format!("{}/leaveRequests/{}", app.address, leave["id"]))
        .json(&json!({
            "employee_unid": other.unid,
            "leave_type_id": leave_type["id"],
            "values": {
                "date_from": "2030-05-20",
                "date_to": "2030-05-21",
                "first_day_half": false,
                "last_day_half": false
            },
            "date_requested": "2030-05-11T13:48:48.739+00:00",
            "notes": null,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let owner: Uuid = sqlx::query_scalar("SELECT employee_unid FROM leave_requests WHERE id = $1")
        .bind(leave["id"].as_i64().unwrap() as i32)
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap();
    assert_eq!(owner, user.unid);
    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_update_can_change_the_leave_type() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let annual = create_leave_type("Annual", &admin_client, &app).await;
    let sick = create_leave_type("Sick", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;

    // The only leave request has id 1, and Sick has id 2, so the two ids can't line up by chance.
    let leave = pending_leave_request(&app, &admin_client, user.unid, &annual["id"]).await;
    set_status(&app, &admin_client, &leave["id"], "MoreInfoReq").await;

    let response = client
        .put(format!("{}/leaveRequests/{}", app.address, leave["id"]))
        .json(&json!({
            "leave_type_id": sick["id"],
            "values": {
                "date_from": "2030-05-20",
                "date_to": "2030-05-21",
                "first_day_half": false,
                "last_day_half": false
            },
            "notes": null,
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = get_response_body_as_json(response).await;
    assert_eq!(body["leave_type_id"], sick["id"]);
    cleanup_test_app(app).await;
}

// Employee details: who may open and edit whom

async fn get_employee(app: &TestApp, client: &Client, unid: Uuid) -> reqwest::Response {
    client
        .get(format!("{}/employees/{}", app.address, unid))
        .send()
        .await
        .unwrap()
}

/// The employee as an admin sees them, to build an update from or check afterwards.
async fn employee_as_admin(app: &TestApp, admin: &Client, unid: Uuid) -> Value {
    let response = get_employee(app, admin, unid).await;
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response).await
}

/// An update body that keeps everything about `employee` as it is.
fn unchanged_update(employee: &Value) -> Value {
    json!({
        "first_name": employee["first_name"],
        "last_name": employee["last_name"],
        "job_title": employee["job_title"],
        "division_id": employee["division_id"],
        "employment_type": employee["employment_type"],
        "location_id": employee["location_id"],
        "manager_unid": employee["manager_unid"],
        "email": employee["email"],
    })
}

async fn put_employee(
    app: &TestApp,
    client: &Client,
    unid: Uuid,
    body: &Value,
) -> (StatusCode, String) {
    let response = client
        .put(format!("{}/employees/{}", app.address, unid))
        .json(body)
        .send()
        .await
        .unwrap();
    (response.status(), response.text().await.unwrap())
}

#[tokio::test]
async fn manager_can_open_themselves_and_their_reports_but_not_another_team() {
    let app = spawn_app().await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let other_report = seed_employee(&app, "Otherreport", RegularUser, Some(other_boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;

    for (who, unid, expected) in [
        ("their direct report", report.unid, StatusCode::OK),
        ("themselves", boss.unid, StatusCode::OK),
        (
            "another manager's report",
            other_report.unid,
            StatusCode::FORBIDDEN,
        ),
        ("another manager", other_boss.unid, StatusCode::FORBIDDEN),
    ] {
        let response = get_employee(&app, &boss_client, unid).await;
        assert_eq!(response.status(), expected, "manager opening {who}");
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn admin_can_open_anyone() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let loner = seed_employee(&app, "Loner", RegularUser, None).await;

    for unid in [boss.unid, report.unid, loner.unid] {
        let response = get_employee(&app, &admin_client, unid).await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn regular_user_cannot_open_an_employee_even_themselves() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    let response = get_employee(&app, &client, user.unid).await;

    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_cannot_move_a_report_to_another_manager() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;

    let before = employee_as_admin(&app, &admin_client, report.unid).await;
    let mut body = unchanged_update(&before);
    body["manager_unid"] = other_boss.unid.to_string().into();

    let (status, response) = put_employee(&app, &boss_client, report.unid, &body).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{response}");
    let after = employee_as_admin(&app, &admin_client, report.unid).await;
    assert_eq!(
        after["manager_unid"],
        boss.unid.to_string(),
        "the manager is unchanged"
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn manager_can_change_a_reports_division_and_location() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let division = create_division("Moved division", &admin_client, &app).await;
    let location = test_helpers::create_location("Moved location", &admin_client, &app).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(&app, &boss).await;

    let before = employee_as_admin(&app, &admin_client, report.unid).await;
    let mut body = unchanged_update(&before);
    body["division_id"] = division["id"].clone();
    body["location_id"] = location["id"].clone();

    let (status, response) = put_employee(&app, &boss_client, report.unid, &body).await;

    assert_eq!(status, StatusCode::OK, "{response}");
    let after = employee_as_admin(&app, &admin_client, report.unid).await;
    assert_eq!(after["division_id"], division["id"]);
    assert_eq!(after["location_id"], location["id"]);
    assert_eq!(after["manager_unid"], boss.unid.to_string());

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn admin_can_move_an_employee_to_another_manager() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;

    let before = employee_as_admin(&app, &admin_client, report.unid).await;
    let mut body = unchanged_update(&before);
    body["manager_unid"] = other_boss.unid.to_string().into();

    let (status, response) = put_employee(&app, &admin_client, report.unid, &body).await;

    assert_eq!(status, StatusCode::OK, "{response}");
    let after = employee_as_admin(&app, &admin_client, report.unid).await;
    assert_eq!(after["manager_unid"], other_boss.unid.to_string());

    cleanup_test_app(app).await;
}
