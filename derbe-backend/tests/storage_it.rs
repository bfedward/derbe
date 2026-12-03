//! Checks the storage configured in .env really works: upload, signed link, delete.
//! Skipped by default, because it needs the storage server:
//!     cargo test --test storage_it -- --ignored

use std::time::Duration;

use derbe_core::{configuration::get_configuration, storage::MediaStore};
use reqwest::StatusCode;

#[tokio::test]
#[ignore = "needs the S3 server configured in .env"]
async fn upload_sign_fetch_and_delete() {
    let settings = get_configuration().expect("configuration");
    let store = MediaStore::from_settings(&settings).expect("storage settings");
    let key = format!("test/{}.txt", uuid::Uuid::new_v4());

    store
        .put(&key, b"hello derbe".to_vec(), "text/plain", "inline")
        .await
        .unwrap();

    // A signed link works, and carries the type and disposition the file was stored with.
    let signed = store
        .signed_url(&key, Duration::from_secs(60))
        .await
        .unwrap();
    let response = reqwest::get(signed.as_str()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/plain");
    assert_eq!(response.headers()["content-disposition"], "inline");
    assert_eq!(response.text().await.unwrap(), "hello derbe");

    // The same address without the signature is refused: the bucket is private.
    let mut unsigned = signed.clone();
    unsigned.set_query(None);
    let response = reqwest::get(unsigned.as_str()).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    store.delete(&key).await.unwrap();
}
