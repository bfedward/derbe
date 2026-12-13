//! The assistant's read-only tools, against a real database.

use derbe_agent::tools;
use derbe_core::{
    model::EmployeeRole::{Admin, RegularUser},
    session::AuthenticatedUser,
};
use serde_json::json;
use test_helpers::{
    SeededUser, accepted_leave, cleanup_test_app, create_leave_type, leave_request, login_as,
    seed_employee, spawn_app,
};

mod test_helpers;

fn session(user: &SeededUser) -> AuthenticatedUser {
    AuthenticatedUser {
        unid: user.unid,
        role: RegularUser,
    }
}

#[tokio::test]
async fn search_finds_current_colleagues_without_their_email() {
    let app = spawn_app().await;
    let emma = seed_employee(&app, "Emma", RegularUser, None).await;
    let gone = seed_employee(&app, "Emmanuel", RegularUser, None).await;
    sqlx::query("UPDATE employees SET deleted_at = now() WHERE unid = $1")
        .bind(gone.unid)
        .execute(&app.ctx.pool)
        .await
        .unwrap();

    let found = tools::call(
        &session(&emma),
        "search_employees",
        json!({ "name": "emma" }),
        &app.ctx,
    )
    .await
    .unwrap();

    let employees = found["employees"].as_array().unwrap();
    assert_eq!(employees.len(), 1, "{found}");
    assert_eq!(employees[0]["name"], "Emma Testerson");
    assert_eq!(employees[0]["division"], "Seed division");
    assert!(employees[0].get("email").is_none());
    assert_eq!(found["not_shown"], 0);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn my_leave_is_only_the_signed_in_users_own() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let me = seed_employee(&app, "Me", RegularUser, None).await;
    let other = seed_employee(&app, "Other", RegularUser, None).await;
    leave_request(
        &app,
        &admin,
        me.unid,
        &leave_type["id"],
        "2031-03-03",
        "2031-03-04",
    )
    .await;
    leave_request(
        &app,
        &admin,
        other.unid,
        &leave_type["id"],
        "2031-03-03",
        "2031-03-04",
    )
    .await;

    let range = json!({ "date_from": "2031-01-01", "date_to": "2031-12-31" });
    let found = tools::call(&session(&me), "get_my_leave", range, &app.ctx)
        .await
        .unwrap();

    assert_eq!(found["leave"].as_array().unwrap().len(), 1, "{found}");

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn company_absences_cover_any_range_up_to_a_year() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let me = seed_employee(&app, "Me", RegularUser, None).await;
    let other = seed_employee(&app, "Other", RegularUser, None).await;
    accepted_leave(
        &app,
        &admin,
        other.unid,
        &leave_type["id"],
        "2031-03-03",
        "2031-03-04",
    )
    .await;

    let range = json!({ "date_from": "2031-03-01", "date_to": "2031-03-31" });
    let found = tools::call(&session(&me), "get_company_absences", range, &app.ctx)
        .await
        .unwrap();

    assert_eq!(
        found["absences"],
        json!(["Other Testerson: 2031-03-03 to 2031-03-04"])
    );

    cleanup_test_app(app).await;
}
