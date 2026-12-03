//! Profile pictures: who may set them, what's accepted, and that the bucket and the
//! media_files table stay in step with the employee's picture.

use std::io::Cursor;

use derbe_core::model::EmployeeRole::{Admin, Manager, RegularUser};
use derbe_media::profile_picture::{self, MAX_BYTES, Size};
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use reqwest::{
    Client, StatusCode,
    header::{CACHE_CONTROL, CONTENT_TYPE},
    multipart::{Form, Part},
};
use serde_json::Value;
use test_helpers::{
    TestApp, cleanup_test_app, get_response_body_as_json, login_as, login_client, seed_employee,
    spawn_app,
};
use uuid::Uuid;

mod test_helpers;

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = ImageBuffer::from_pixel(width, height, Rgba([30u8, 120, 200, 255]));
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

async fn upload(
    app: &TestApp,
    client: &Client,
    unid: Uuid,
    bytes: Vec<u8>,
    filename: &str,
    mime: &str,
) -> StatusCode {
    let part = Part::bytes(bytes)
        .file_name(filename.to_owned())
        .mime_str(mime)
        .unwrap();
    client
        .put(format!("{}/employees/{}/profilePicture", app.address, unid))
        .multipart(Form::new().part("file", part))
        .send()
        .await
        .expect("Failed to upload a profile picture")
        .status()
}

async fn upload_png(app: &TestApp, client: &Client, unid: Uuid) -> StatusCode {
    upload(app, client, unid, png(640, 480), "me.png", "image/png").await
}

async fn remove(app: &TestApp, client: &Client, unid: Uuid) -> StatusCode {
    client
        .delete(format!("{}/employees/{}/profilePicture", app.address, unid))
        .send()
        .await
        .unwrap()
        .status()
}

/// The employee's current picture, read straight from the database.
async fn picture_id(app: &TestApp, unid: Uuid) -> Option<Uuid> {
    sqlx::query_scalar("SELECT profile_picture_id FROM employees WHERE unid = $1")
        .bind(unid)
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap()
}

async fn media_rows(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM media_files")
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap()
}

/// Whether both sizes of a picture are in the (in-memory) bucket.
async fn files_stored(app: &TestApp, id: Uuid) -> [bool; 2] {
    [
        app.ctx
            .media
            .get(&profile_picture::key(id, Size::Small))
            .await
            .is_ok(),
        app.ctx
            .media
            .get(&profile_picture::key(id, Size::Large))
            .await
            .is_ok(),
    ]
}

#[tokio::test]
async fn an_employee_sets_their_own_picture_and_it_comes_back_in_two_sizes() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    assert_eq!(
        upload_png(&app, &client, user.unid).await,
        StatusCode::NO_CONTENT
    );

    let id = picture_id(&app, user.unid)
        .await
        .expect("the picture is set");
    assert_eq!(files_stored(&app, id).await, [true, true]);
    assert_eq!(media_rows(&app).await, 1);

    for (size, pixels) in [("small", 96), ("large", 400)] {
        let response = client
            .get(format!("{}/profilePictures/{}/{}", app.address, id, size))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{size}");
        assert_eq!(response.headers()[CONTENT_TYPE], "image/jpeg", "{size}");
        assert!(
            response.headers()[CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("immutable"),
            "{size}"
        );
        let picture = image::load_from_memory(&response.bytes().await.unwrap()).unwrap();
        assert_eq!(
            (picture.width(), picture.height()),
            (pixels, pixels),
            "{size}"
        );
    }

    // The current user carries the picture, for the sidebar.
    let me = client
        .get(format!("{}/me", app.address))
        .send()
        .await
        .unwrap();
    let me: Value = get_response_body_as_json(me).await;
    assert_eq!(me["profile_picture_id"], id.to_string());

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn their_manager_and_an_admin_can_set_a_picture_but_no_one_else() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let boss = seed_employee(&app, "Boss", Manager, None).await;
    let report = seed_employee(&app, "Report", RegularUser, Some(boss.unid)).await;
    let other_boss = seed_employee(&app, "Otherboss", Manager, None).await;
    let colleague = seed_employee(&app, "Colleague", RegularUser, Some(boss.unid)).await;

    for (who, client, expected) in [
        (
            "another manager",
            login_client(&app, &other_boss).await,
            StatusCode::FORBIDDEN,
        ),
        (
            "a colleague",
            login_client(&app, &colleague).await,
            StatusCode::FORBIDDEN,
        ),
        (
            "their manager",
            login_client(&app, &boss).await,
            StatusCode::NO_CONTENT,
        ),
        ("an admin", admin_client, StatusCode::NO_CONTENT),
    ] {
        assert_eq!(
            upload_png(&app, &client, report.unid).await,
            expected,
            "{who}"
        );
    }

    // The two refusals stored nothing; the admin's upload replaced the manager's.
    assert_eq!(media_rows(&app).await, 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_new_picture_deletes_the_old_one() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    upload_png(&app, &client, user.unid).await;
    let first = picture_id(&app, user.unid).await.unwrap();
    upload_png(&app, &client, user.unid).await;
    let second = picture_id(&app, user.unid).await.unwrap();

    assert_ne!(
        first, second,
        "a new picture gets a new id, so caches can't show the old one"
    );
    assert_eq!(files_stored(&app, first).await, [false, false]);
    assert_eq!(files_stored(&app, second).await, [true, true]);
    assert_eq!(media_rows(&app).await, 1);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn removing_a_picture_clears_it_everywhere() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;
    upload_png(&app, &client, user.unid).await;
    let id = picture_id(&app, user.unid).await.unwrap();

    assert_eq!(
        remove(&app, &client, user.unid).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(picture_id(&app, user.unid).await, None);
    assert_eq!(files_stored(&app, id).await, [false, false]);
    assert_eq!(media_rows(&app).await, 0);

    // Removing when there's no picture is fine too.
    assert_eq!(
        remove(&app, &client, user.unid).await,
        StatusCode::NO_CONTENT
    );

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn only_jpeg_png_and_webp_images_are_accepted() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    for (bytes, filename, mime) in [
        (
            b"%PDF-1.7\n%\xe2\xe3".to_vec(),
            "sick-note.pdf",
            "application/pdf",
        ),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            "me.svg",
            "image/svg+xml",
        ),
        // Named and labelled as a PNG, but it isn't one: the contents decide.
        (
            b"name,email\nEmma,emma@derbe.test\n".to_vec(),
            "me.png",
            "image/png",
        ),
    ] {
        let status = upload(&app, &client, user.unid, bytes, filename, mime).await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{filename}");
    }

    assert_eq!(picture_id(&app, user.unid).await, None);
    assert_eq!(media_rows(&app).await, 0);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_picture_over_5_mb_is_refused() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    // Just over the limit, but within the request size the route accepts, so the request
    // is read in full and the 5 MB check answers.
    let status = upload(
        &app,
        &client,
        user.unid,
        vec![0; MAX_BYTES + 1],
        "big.png",
        "image/png",
    )
    .await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(media_rows(&app).await, 0);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn a_request_without_a_file_is_refused() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;

    let response = client
        .put(format!(
            "{}/employees/{}/profilePicture",
            app.address, user.unid
        ))
        .multipart(Form::new().text("note", "no file here"))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    cleanup_test_app(app).await;
}

#[tokio::test]
async fn unknown_pictures_and_sizes_are_not_found_and_anonymous_requests_refused() {
    let app = spawn_app().await;
    let (user, client) = login_as(&app, RegularUser).await;
    upload_png(&app, &client, user.unid).await;
    let id = picture_id(&app, user.unid).await.unwrap();

    let get = |client: Client, path: String| {
        let address = app.address.clone();
        async move {
            client
                .get(format!("{address}{path}"))
                .send()
                .await
                .unwrap()
                .status()
        }
    };

    assert_eq!(
        get(client.clone(), format!("/profilePictures/{id}/huge")).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get(
            client.clone(),
            format!("/profilePictures/{}/small", Uuid::new_v4())
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get(client, "/profilePictures/not-a-uuid/small".to_owned()).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get(Client::new(), format!("/profilePictures/{id}/small")).await,
        StatusCode::UNAUTHORIZED
    );

    cleanup_test_app(app).await;
}
