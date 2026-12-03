use axum::extract::Multipart;
use axum::http::StatusCode;
use derbe_core::error::AppError;

/// A file sent as the `file` field of a multipart form.
pub struct Upload {
    pub filename: String,
    pub bytes: Vec<u8>,
}

pub async fn read_file(multipart: &mut Multipart, too_large: &str) -> Result<Upload, AppError> {
    let bad_request = |error: axum::extract::multipart::MultipartError| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            AppError::PayloadTooLarge(too_large.to_owned())
        } else {
            AppError::ValidationFailed(error.body_text())
        }
    };

    while let Some(field) = multipart.next_field().await.map_err(bad_request)? {
        if field.name() != Some("file") {
            continue;
        }
        // Only used for display, never as a storage key, so it just needs tidying.
        let filename: String = field
            .file_name()
            .unwrap_or("upload")
            .chars()
            .filter(|c| !c.is_control())
            .take(255)
            .collect();
        let bytes = field.bytes().await.map_err(bad_request)?.to_vec();
        if bytes.is_empty() {
            return Err(AppError::ValidationFailed("The file is empty.".to_owned()));
        }
        return Ok(Upload { filename, bytes });
    }
    Err(AppError::ValidationFailed("No file was sent.".to_owned()))
}
