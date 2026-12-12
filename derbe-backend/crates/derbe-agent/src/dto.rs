use derbe_leave_requests::dto::request::LeaveRequestValues;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use validator::{Validate, ValidationError};

const MAX_MESSAGES: u64 = 20;
pub(crate) const MAX_MESSAGE_CHARS: u64 = 2_000;
/// Same as the files one leave request can hold.
const MAX_ATTACHED_FILES: u64 = 5;
const MAX_FILE_NAME_CHARS: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum AgentRole {
    User,
    Assistant,
}

#[derive(Debug, Serialize, Deserialize, Validate, TS)]
#[ts(export)]
pub struct AgentMessage {
    pub role: AgentRole,
    #[validate(length(min = 1, max = MAX_MESSAGE_CHARS))]
    pub content: String,
}

/// The conversation so far, newest message last. The server keeps no chat history.
#[derive(Debug, Deserialize, Validate, TS)]
#[ts(export)]
pub struct AgentChatRequest {
    #[validate(
        length(min = 1, max = MAX_MESSAGES),
        custom(function = ends_with_user_message),
        nested
    )]
    pub messages: Vec<AgentMessage>,
    /// Names of the files waiting in the chat. The files themselves are uploaded
    /// to the request once the user confirms it, and never reach the model.
    #[serde(default)]
    #[validate(
        length(max = MAX_ATTACHED_FILES),
        custom(function = file_names_are_short)
    )]
    pub attached_files: Vec<String>,
}

fn file_names_are_short(names: &[String]) -> Result<(), ValidationError> {
    if names
        .iter()
        .all(|name| name.chars().count() <= MAX_FILE_NAME_CHARS)
    {
        Ok(())
    } else {
        Err(ValidationError::new("file_name_too_long"))
    }
}

fn ends_with_user_message(messages: &[AgentMessage]) -> Result<(), ValidationError> {
    match messages.last() {
        Some(message) if message.role == AgentRole::User => Ok(()),
        _ => Err(ValidationError::new("last_message_must_be_from_user")),
    }
}

/// A change for the user to confirm. The assistant never applies it itself.
#[derive(Debug, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
#[ts(export)]
pub enum AgentProposal {
    Create(LeaveProposal),
    /// Only the id: the app loads what it shows from the database, not from the model.
    Cancel {
        leave_request_id: i32,
    },
    /// A manager's or admin's answer to someone else's request.
    Decide {
        leave_request_id: i32,
        decision: LeaveDecision,
    },
}

/// The leave statuses a decision can lead to. Same names as `LeaveStatus`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub enum LeaveDecision {
    Accepted,
    Rejected,
    MoreInfoReq,
}

/// A new leave request. It has no employee or status on purpose:
/// those come from the session and the normal create flow, never from the model.
#[derive(Debug, Serialize, Deserialize, TS, JsonSchema)]
#[schemars(deny_unknown_fields)]
#[ts(export)]
pub struct LeaveProposal {
    pub leave_type_id: i32,
    pub values: LeaveRequestValues,
    pub notes: Option<String>,
}

/// Also the shape the model must answer in: its JSON schema is derived from this type.
#[derive(Debug, Serialize, Deserialize, TS, JsonSchema)]
#[schemars(deny_unknown_fields)]
#[ts(export)]
pub struct AgentChatResponse {
    pub reply: String,
    pub proposal: Option<AgentProposal>,
}
