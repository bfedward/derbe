use std::str::FromStr;

use axum::{
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};
use derbe_core::{error::AppError, state::AppState};
use uuid::Uuid;

use crate::profile_picture::{self, Size};

const ENTITY: &str = "Profile picture";

/// Any logged-in employee may see any profile picture, as on the Organisation page.
pub async fn get_profile_picture(
    State(state): State<AppState>,
    Path((id, size)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let id = Uuid::from_str(&id).map_err(|_| AppError::InvalidUuid(id))?;
    let size =
        Size::from_str(&size).map_err(|()| AppError::EntityUnidNotFound(id, ENTITY.to_owned()))?;

    let bytes = match state.media.get(&profile_picture::key(id, size)).await {
        Ok(bytes) => bytes,
        Err(object_store::Error::NotFound { .. }) => {
            return Err(AppError::EntityUnidNotFound(id, ENTITY.to_owned()));
        }
        Err(error) => return Err(error.into()),
    };

    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            // A new picture always gets a new id, so this address never changes content.
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
        ],
        bytes,
    )
        .into_response())
}
