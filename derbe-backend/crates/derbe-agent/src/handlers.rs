use axum::{Extension, Json, extract::State};
use derbe_core::{
    access_control::authorize, error::AppError, session::AuthenticatedUser, state::AppState,
};
use derbe_leave_requests::permission::LeaveRequestPermission;
use validator::Validate;

use crate::{
    dto::{AgentChatRequest, AgentChatResponse},
    service,
};

pub async fn send_message(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Json(input): Json<AgentChatRequest>,
) -> Result<Json<AgentChatResponse>, AppError> {
    // The assistant is about requesting leave, so it is open to who may create it.
    authorize(&user, LeaveRequestPermission::Create)?;
    input
        .validate()
        .map_err(AppError::RequestValidationFailed)?;
    service::reply(&user, input, &state).await.map(Json)
}
