//! Leave request attachments: who may add, open and remove them, what's accepted, when they
//! can change, and that the bucket and the database stay in step.

use std::io::Cursor;

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use derbe_media::{attachment, testing};
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use reqwest::{
    Client, Response, StatusCode,
    header::LOCATION,
    multipart::{Form, Part},
};
use serde_json::Value;
use test_helpers::{
    SeededUser, TestApp, cleanup_test_app, create_leave_type, get_response_body_as_json,
    leave_request, login_as, login_client, put_status, seed_employee, spawn_app,
};
use uuid::Uuid;

mod test_helpers;

const MB: usize = 1024 * 1024;

/// A real, ordinary PDF of exactly `size` bytes.
fn pdf(size: usize) -> Vec<u8> {
    testing::pdf_of_size(size)
}

fn png() -> Vec<u8> {
    let image = ImageBuffer::from_pixel(8, 8, Rgba([10u8, 20, 30, 255]));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

async fn attach(
    app: &TestApp,
    client: &Client,
    leave: &Value,
    bytes: Vec<u8>,
    filename: &str,
    mime: &str,
) -> Response {
    let part = Part::bytes(bytes)
        .file_name(filename.to_owned())
        .mime_str(mime)
        .unwrap();
    client
        .post(format!(
            "{}/leaveRequests/{}/attachments",
            app.address, leave["id"]
        ))
        .multipart(Form::new().part("file", part))
        .send()
        .await
        .expect("Failed to upload an attachment")
}

/// Attaches a small PDF, checks it was accepted, and returns its id.
async fn attach_pdf(app: &TestApp, client: &Client, leave: &Value) -> String {
    let response = attach(app, client, leave, pdf(1024), "note.pdf", "application/pdf").await;
    assert_eq!(response.status(), StatusCode::CREATED);
    get_response_body_as_json(response).await["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn open(app: &TestApp, client: &Client, leave: &Value, attachment_id: &str) -> Response {
    client
        .get(format!(
            "{}/leaveRequests/{}/attachments/{}",
            app.address, leave["id"], attachment_id
        ))
        .send()
        .await
        .unwrap()
}

async fn remove(app: &TestApp, client: &Client, leave: &Value, attachment_id: &str) -> StatusCode {
    client
        .delete(format!(
            "{}/leaveRequests/{}/attachments/{}",
            app.address, leave["id"], attachment_id
        ))
        .send()
        .await
        .unwrap()
        .status()
}

async fn details(app: &TestApp, client: &Client, leave: &Value) -> Value {
    let response = client
        .get(format!("{}/leaveRequests/{}", app.address, leave["id"]))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    get_response_body_as_json(response).await
}

/// The file's bytes in the (in-memory) bucket, if it's there.
async fn stored(app: &TestApp, attachment_id: &str) -> Option<Vec<u8>> {
    let id: Uuid = attachment_id.parse().unwrap();
    app.ctx.media.get(&attachment::key(id)).await.ok()
}

async fn attachment_rows(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM media_files WHERE purpose = 'leave_attachment'")
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap()
}

/// An employee with a manager, a pending leave request, and an admin.
struct Team {
    admin: Client,
    boss: SeededUser,
    boss_client: Client,
    report: SeededUser,
    report_client: Client,
    leave_type: Value,
    leave: Value,
}

async fn team(app: &TestApp) -> Team {
    let (_admin, admin) = login_as(app, Admin).await;
    let leave_type = create_leave_type("Sick", &admin, app).await;
    let boss = seed_employee(app, "Boss", Manager, None).await;
    let report = seed_employee(app, "Report", RegularUser, Some(boss.unid)).await;
    let boss_client = login_client(app, &boss).await;
    let report_client = login_client(app, &report).await;
    let leave = leave_request(
        app,
        &admin,
        report.unid,
        &leave_type["id"],
        "2030-06-03",
        "2030-06-04",
    )
    .await;
    Team {
        admin,
        boss,
        boss_client,
        report,
        report_client,
        leave_type,
        leave,
    }
}

#[tokio::test]
async fn an_employee_attaches_a_pdf_and_it_shows_on_the_request() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let bytes = pdf(2048);

    let response = attach(
        &app,
        &t.report_client,
        &t.leave,
        bytes.clone(),
        "Sick note é.pdf",
        "application/pdf",
    )
    .await;

    assert_eq!(response.status(), StatusCode::CREATED);
    let added = get_response_body_as_json(response).await;
    assert_eq!(added["filename"], "Sick note é.pdf");
    assert_eq!(added["content_type"], "application/pdf");
    assert_eq!(added["byte_size"], 2048);
    assert_eq!(added["uploaded_by"], "Report Testerson");

    let id = added["id"].as_str().unwrap();
    assert_eq!(
        stored(&app, id).await.as_deref(),
        Some(&bytes[..]),
        "stored exactly as uploaded"
    );

    let request = details(&app, &t.report_client, &t.leave).await;
    assert_eq!(request["attachments"].as_array().unwrap().len(), 1);
    assert_eq!(request["attachments"][0]["id"], id);
    assert_eq!(request["can_change_attachments"], true);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn the_employee_their_manager_and_an_admin_can_attach_open_and_remove() {
    let app = spawn_app().await;
    let t = team(&app).await;

    for (who, client) in [
        ("the employee", &t.report_client),
        ("their manager", &t.boss_client),
        ("an admin", &t.admin),
    ] {
        let id = attach_pdf(&app, client, &t.leave).await;
        assert_eq!(
            open(&app, client, &t.leave, &id).await.status(),
            StatusCode::SEE_OTHER,
            "{who}"
        );
        assert_eq!(
            remove(&app, client, &t.leave, &id).await,
            StatusCode::NO_CONTENT,
            "{who}"
        );
    }

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn another_manager_and_a_colleague_cannot_attach_open_or_remove() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let id = attach_pdf(&app, &t.report_client, &t.leave).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let colleague = seed_employee(&app, "Colleague", RegularUser, Some(t.boss.unid)).await;

    for (who, client) in [
        ("another manager", login_client(&app, &other_boss).await),
        ("a colleague", login_client(&app, &colleague).await),
    ] {
        let response = attach(
            &app,
            &client,
            &t.leave,
            pdf(1024),
            "x.pdf",
            "application/pdf",
        )
        .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{who} attaching");
        assert_eq!(
            open(&app, &client, &t.leave, &id).await.status(),
            StatusCode::FORBIDDEN,
            "{who} opening"
        );
        assert_eq!(
            remove(&app, &client, &t.leave, &id).await,
            StatusCode::FORBIDDEN,
            "{who} removing"
        );
    }

    assert_eq!(
        attachment_rows(&app).await,
        1,
        "the refusals changed nothing"
    );
    assert!(stored(&app, &id).await.is_some());

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn opening_redirects_to_a_short_lived_link_for_that_file() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let id = attach_pdf(&app, &t.report_client, &t.leave).await;

    let response = open(&app, &t.boss_client, &t.leave, &id).await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    // In the tests the store is in memory, so the link names the file rather than signing it.
    assert_eq!(
        response.headers()[LOCATION],
        format!("memory://media/leave-attachments/{id}").as_str()
    );

    // Opening needs a session.
    let anonymous = open(&app, &Client::new(), &t.leave, &id).await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_pdfs_and_jpeg_png_or_webp_images_are_accepted() {
    let app = spawn_app().await;
    let t = team(&app).await;

    for (bytes, filename, mime) in [
        (
            b"PK\x03\x04 a .docx is a zip".to_vec(),
            "note.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        (
            b"PK\x03\x04 so is a .xlsx".to_vec(),
            "rota.xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            "x.svg",
            "image/svg+xml",
        ),
        (
            b"<html><script>alert(1)</script></html>".to_vec(),
            "x.html",
            "text/html",
        ),
        (
            b"name,email\nEmma,emma@derbe.test".to_vec(),
            "x.csv",
            "text/csv",
        ),
        (
            b"\x00\x00\x00\x18ftypmp42 a video".to_vec(),
            "x.mp4",
            "video/mp4",
        ),
        // Named and labelled as a PDF, but it isn't one: the contents decide.
        (
            b"<html>not a pdf</html>".to_vec(),
            "note.pdf",
            "application/pdf",
        ),
    ] {
        let response = attach(&app, &t.report_client, &t.leave, bytes, filename, mime).await;
        assert_eq!(
            response.status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "{filename}"
        );
    }

    // An image is fine.
    let image = attach(
        &app,
        &t.report_client,
        &t.leave,
        png(),
        "x.png",
        "image/png",
    )
    .await;
    assert_eq!(image.status(), StatusCode::CREATED);

    assert_eq!(attachment_rows(&app).await, 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_6_mb_pdf_is_fine_but_a_6_mb_image_is_not() {
    let app = spawn_app().await;
    let t = team(&app).await;

    let big_pdf = attach(
        &app,
        &t.report_client,
        &t.leave,
        pdf(6 * MB),
        "big.pdf",
        "application/pdf",
    )
    .await;
    assert_eq!(big_pdf.status(), StatusCode::CREATED);

    let mut big_png = png();
    big_png.resize(6 * MB, 0);
    let response = attach(
        &app,
        &t.report_client,
        &t.leave,
        big_png,
        "big.png",
        "image/png",
    )
    .await;
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    assert_eq!(attachment_rows(&app).await, 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_request_can_have_at_most_5_attachments() {
    let app = spawn_app().await;
    let t = team(&app).await;

    for _ in 0..5 {
        attach_pdf(&app, &t.report_client, &t.leave).await;
    }
    let sixth = attach(
        &app,
        &t.report_client,
        &t.leave,
        pdf(1024),
        "6.pdf",
        "application/pdf",
    )
    .await;

    assert_eq!(sixth.status(), StatusCode::BAD_REQUEST);
    assert_eq!(attachment_rows(&app).await, 5);
    // The refused file was stored first, then deleted again: nothing is left behind.
    let request = details(&app, &t.report_client, &t.leave).await;
    assert_eq!(request["attachments"].as_array().unwrap().len(), 5);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn attachments_cannot_change_once_the_request_is_decided_but_can_still_be_opened() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let id = attach_pdf(&app, &t.report_client, &t.leave).await;
    let accepted = put_status(&t.boss_client, &app, &t.leave["id"], "Accepted").await;
    assert_eq!(accepted.status(), StatusCode::OK);

    let response = attach(
        &app,
        &t.report_client,
        &t.leave,
        pdf(1024),
        "late.pdf",
        "application/pdf",
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        remove(&app, &t.report_client, &t.leave, &id).await,
        StatusCode::BAD_REQUEST
    );

    let request = details(&app, &t.report_client, &t.leave).await;
    assert_eq!(request["can_change_attachments"], false);
    assert_eq!(request["attachments"].as_array().unwrap().len(), 1);
    assert_eq!(
        open(&app, &t.boss_client, &t.leave, &id).await.status(),
        StatusCode::SEE_OTHER
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn attachments_can_change_while_more_information_is_required() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let more_info = put_status(&t.boss_client, &app, &t.leave["id"], "MoreInfoReq").await;
    assert_eq!(more_info.status(), StatusCode::OK);

    let id = attach_pdf(&app, &t.report_client, &t.leave).await;
    assert_eq!(
        remove(&app, &t.report_client, &t.leave, &id).await,
        StatusCode::NO_CONTENT
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn removing_an_attachment_deletes_the_file_and_its_record() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let id = attach_pdf(&app, &t.report_client, &t.leave).await;

    assert_eq!(
        remove(&app, &t.boss_client, &t.leave, &id).await,
        StatusCode::NO_CONTENT
    );

    assert!(stored(&app, &id).await.is_none());
    assert_eq!(attachment_rows(&app).await, 0);
    let request = details(&app, &t.report_client, &t.leave).await;
    assert!(request["attachments"].as_array().unwrap().is_empty());

    // It's gone, so removing or opening it again finds nothing.
    assert_eq!(
        remove(&app, &t.boss_client, &t.leave, &id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        open(&app, &t.boss_client, &t.leave, &id).await.status(),
        StatusCode::NOT_FOUND
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn an_attachment_cannot_be_reached_through_another_requests_address() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let other_leave = leave_request(
        &app,
        &t.admin,
        t.report.unid,
        &t.leave_type["id"],
        "2030-07-01",
        "2030-07-02",
    )
    .await;
    let id = attach_pdf(&app, &t.report_client, &t.leave).await;

    // Allowed to see both requests, but the file belongs to the first.
    assert_eq!(
        open(&app, &t.boss_client, &other_leave, &id).await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        remove(&app, &t.boss_client, &other_leave, &id).await,
        StatusCode::NOT_FOUND
    );

    assert!(
        stored(&app, &id).await.is_some(),
        "still attached to the first request"
    );
    assert_eq!(attachment_rows(&app).await, 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_malformed_attachment_id_is_a_bad_request() {
    let app = spawn_app().await;
    let t = team(&app).await;

    let response = open(&app, &t.report_client, &t.leave, "not-a-uuid").await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_pdf_with_a_script_is_refused_and_nothing_is_kept() {
    let app = spawn_app().await;
    let t = team(&app).await;
    let scripted = testing::pdf("/OpenAction << /S /JavaScript /JS (app.alert(1)) >>", &[]);

    let response = attach(
        &app,
        &t.report_client,
        &t.leave,
        scripted,
        "note.pdf",
        "application/pdf",
    )
    .await;

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(attachment_rows(&app).await, 0);
    let request = details(&app, &t.report_client, &t.leave).await;
    assert!(request["attachments"].as_array().unwrap().is_empty());

    cleanup_test_app(app).await;
}
