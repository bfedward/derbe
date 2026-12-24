use chrono::{Datelike, Days, Utc};
use derbe_core::{
    access_control::Permission, error::AppError, session::AuthenticatedUser, state::AppState,
};
use derbe_leave_requests::{
    dto::{
        request::{AllLeaveRequest, MyLeaveRequest},
        response::{MyLeaveResponse, TeamLeaveResponse},
    },
    permission::LeaveRequestPermission,
    service::requested_days,
};
use derbe_leave_types::dto::response::LeaveTypeResponse;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    claude,
    context::{self, Absences, LeaveType, ModelContext, PendingDecision},
    dto::{
        AgentChatRequest, AgentChatResponse, AgentMessage, AgentProposal, AgentRole,
        MAX_MESSAGE_CHARS,
    },
    in_flight::EmployeeTurn,
    tools, usage,
};

const SYSTEM_PROMPT: &str = include_str!("system-prompt.md");
/// How far back and ahead the assistant can see the user's own leave.
const LEAVE_HISTORY_DAYS: Days = Days::new(365);
/// How far ahead the assistant can see the company calendar.
const ABSENCE_WINDOW_DAYS: Days = Days::new(90);
/// Model calls allowed at once, to bound processes and quota use.
const MAX_CONCURRENT_CALLS: usize = 2;
const INVALID_PROPOSAL_REPLY: &str =
    "I could not prepare that. Tell me the leave type and the dates, or which request you mean.";
const BUSY_MESSAGE: &str = "The assistant is busy, please try again in a moment";
const ALREADY_ANSWERING_MESSAGE: &str =
    "The assistant is still answering your previous message, please wait";
const DAILY_LIMIT_MESSAGE: &str =
    "You have reached today's limit for the assistant. It resets at midnight UTC.";
/// Shown when the model proposes something without any words of its own.
const PROPOSAL_REPLY: &str = "Here is the change for you to confirm.";

static MODEL_CALLS: Semaphore = Semaphore::const_new(MAX_CONCURRENT_CALLS);

pub async fn reply(
    user: &AuthenticatedUser,
    input: AgentChatRequest,
    state: &AppState,
) -> Result<AgentChatResponse, AppError> {
    // Off without an API key: refuse before loading anything or counting the message.
    let Some(agent) = state.agent.as_deref() else {
        return Err(AppError::AgentUnavailable);
    };
    let _turn = EmployeeTurn::try_start(user.unid)
        .ok_or(AppError::TooManyRequests(ALREADY_ANSWERING_MESSAGE))?;
    let _permit = MODEL_CALLS
        .try_acquire()
        .map_err(|_| AppError::Conflict(BUSY_MESSAGE.to_owned()))?;

    let today = Utc::now().date_naive();
    let leave_types = derbe_leave_types::service::list(state).await?;
    let divisions = derbe_divisions::service::list(state).await?;
    let locations = derbe_locations::service::list(state).await?;
    let my_leave = derbe_leave_requests::service::get_my_leave(
        user.unid,
        MyLeaveRequest {
            leave_type_ids: None,
            leave_statuses: None,
            date_from: today - LEAVE_HISTORY_DAYS,
            date_to: today + LEAVE_HISTORY_DAYS,
        },
        state,
    )
    .await?;
    let window_end = today + ABSENCE_WINDOW_DAYS;
    let calendar = derbe_leave_requests::service::get_all_leave(
        AllLeaveRequest {
            date_from: today,
            date_to: window_end,
            division_ids: Vec::new(),
            location_ids: Vec::new(),
        },
        state,
    )
    .await?;
    let pending_decisions = pending_decisions(user, state).await?;

    let absences = Absences::soonest(&calendar, window_end);
    let (listed_decisions, pending_decisions_not_shown) = PendingDecision::list(&pending_decisions);
    let context = ModelContext {
        today,
        weekday: today.weekday().to_string(),
        leave_types: LeaveType::list(&leave_types),
        divisions: divisions
            .iter()
            .map(|division| division.name.as_str())
            .collect(),
        locations: locations
            .iter()
            .map(|location| location.name.as_str())
            .collect(),
        my_leave: &my_leave,
        absences: absences.lines,
        absences_until: absences.complete_until,
        pending_decisions: listed_decisions,
        pending_decisions_not_shown,
        attached_files: &input.attached_files,
    };
    let data = serde_json::to_string(&context).map_err(|error| {
        tracing::error!(%error, "could not serialise the assistant context");
        AppError::AgentUnavailable
    })?;
    let system_prompt = format!("{SYSTEM_PROMPT}\n\nThe data for this request, as JSON:\n{data}");
    let messages = api_messages(context::recent(&input.messages));

    // Counted just before the call: from here on it may use quota, whatever the outcome.
    if !usage::take_message(user.unid, today, state).await? {
        return Err(AppError::TooManyRequests(DAILY_LIMIT_MESSAGE));
    }
    let tool_definitions = tools::definitions();
    let propose = tools::propose();
    let runner = tools::SessionTools { user, state };
    let reply = claude::ask(
        agent,
        &system_prompt,
        messages,
        &tool_definitions,
        &propose,
        &runner,
    )
    .await?;
    usage::record(user.unid, today, reply.usage, state).await;
    let answer = AgentChatResponse {
        reply: if reply.text.is_empty() {
            PROPOSAL_REPLY.to_owned()
        } else {
            reply.text
        },
        proposal: reply.result.map(|input| input.proposal),
    };
    Ok(check_answer(
        answer,
        &leave_types,
        &my_leave,
        &pending_decisions,
    ))
}

/// The requests this user may decide, with the same scope as the Team Leave page.
async fn pending_decisions(
    user: &AuthenticatedUser,
    state: &AppState,
) -> Result<Vec<TeamLeaveResponse>, AppError> {
    if !LeaveRequestPermission::ListTeam.is_granted_to(user.role) {
        return Ok(Vec::new());
    }
    let team = derbe_leave_requests::service::get_team_leave(user, state).await?;
    Ok(without_own(team, user.unid))
}

/// Nobody decides their own leave, and an admin's list includes theirs.
fn without_own(mut team: Vec<TeamLeaveResponse>, user_unid: Uuid) -> Vec<TeamLeaveResponse> {
    team.retain(|leave| leave.employee_unid != user_unid);
    team
}

/// The model output is untrusted: keep the reply short enough to be sent back as history,
/// and drop a proposal the app could not apply.
fn check_answer(
    mut answer: AgentChatResponse,
    leave_types: &[LeaveTypeResponse],
    my_leave: &[MyLeaveResponse],
    pending_decisions: &[TeamLeaveResponse],
) -> AgentChatResponse {
    let max_chars = usize::try_from(MAX_MESSAGE_CHARS).unwrap_or(usize::MAX);
    if let Some((end, _)) = answer.reply.char_indices().nth(max_chars) {
        answer.reply.truncate(end);
    }
    // Schema-constrained output occasionally leaves the start of the next JSON field
    // (`  ,`) inside the string. No reply ends that way on purpose.
    let trimmed = answer
        .reply
        .trim_end_matches(|c: char| c.is_whitespace() || c == ',')
        .len();
    answer.reply.truncate(trimmed);
    let is_valid = answer
        .proposal
        .as_ref()
        .is_none_or(|proposal| match proposal {
            AgentProposal::Create(request) => {
                leave_types.iter().any(|t| t.id == request.leave_type_id)
                    && requested_days(&request.values).is_ok()
            }
            // `my_leave` holds only the signed in user's requests.
            AgentProposal::Cancel { leave_request_id } => my_leave.iter().any(|leave| {
                leave.leave_request_id == *leave_request_id && leave.leave_status.is_undecided()
            }),
            AgentProposal::Decide {
                leave_request_id, ..
            } => pending_decisions
                .iter()
                .any(|leave| leave.leave_request_id == *leave_request_id),
        });
    if is_valid {
        return answer;
    }
    tracing::warn!(proposal = ?answer.proposal, "dropped an invalid assistant proposal");
    AgentChatResponse {
        reply: INVALID_PROPOSAL_REPLY.to_owned(),
        proposal: None,
    }
}

/// The chat as API messages. It must start with the user, and the two sides must take
/// turns, so leading assistant messages are dropped and same-side neighbours are joined.
fn api_messages(conversation: &[AgentMessage]) -> Vec<Value> {
    let mut turns: Vec<(AgentRole, String)> = Vec::new();
    let from_user = conversation
        .iter()
        .skip_while(|message| message.role == AgentRole::Assistant);
    for message in from_user {
        match turns.last_mut() {
            Some((role, content)) if *role == message.role => {
                content.push_str("\n\n");
                content.push_str(&message.content);
            }
            _ => turns.push((message.role, message.content.clone())),
        }
    }
    turns
        .into_iter()
        .map(|(role, content)| json!({ "role": role, "content": content }))
        .collect()
}

#[cfg(test)]
mod tests {
    use derbe_core::model::LeaveStatus;
    use derbe_leave_requests::dto::{
        request::LeaveRequestValues,
        response::{MyLeaveResponse, TeamLeaveResponse},
    };
    use derbe_leave_types::{dto::response::LeaveTypeResponse, model::OthersDaysVisibility};

    use serde_json::json;
    use uuid::Uuid;

    use super::{INVALID_PROPOSAL_REPLY, check_answer, without_own};
    use crate::{
        dto::{
            AgentChatResponse, AgentMessage, AgentProposal, AgentRole, LeaveDecision,
            LeaveProposal, MAX_MESSAGE_CHARS,
        },
        service::api_messages,
    };

    const ANNUAL_LEAVE_ID: i32 = 1;
    const MY_REQUEST_ID: i32 = 7;
    // 2026-12-11 is a Friday, 2026-12-12 a Saturday.
    const FRIDAY: &str = "2026-12-11";
    const SATURDAY: &str = "2026-12-12";

    fn leave_types() -> Vec<LeaveTypeResponse> {
        vec![LeaveTypeResponse {
            id: ANNUAL_LEAVE_ID,
            name: "Annual leave".to_owned(),
            default_quota: None,
            colour: "#000000".to_owned(),
            can_book_in_future: true,
            others_days_visibility: OthersDaysVisibility::default(),
            default_in_leave_request: true,
            show_in_approve_days: true,
        }]
    }

    fn answer(leave_type_id: i32, day: &str) -> AgentChatResponse {
        AgentChatResponse {
            reply: "Here is your request".to_owned(),
            proposal: Some(AgentProposal::Create(LeaveProposal {
                leave_type_id,
                values: LeaveRequestValues {
                    date_from: day.parse().unwrap(),
                    date_to: day.parse().unwrap(),
                    first_day_half: false,
                    last_day_half: false,
                },
                notes: None,
            })),
        }
    }

    fn cancellation(leave_request_id: i32) -> AgentChatResponse {
        AgentChatResponse {
            reply: "Here is the request to cancel".to_owned(),
            proposal: Some(AgentProposal::Cancel { leave_request_id }),
        }
    }

    fn my_leave(leave_status: LeaveStatus) -> Vec<MyLeaveResponse> {
        vec![MyLeaveResponse {
            leave_request_id: MY_REQUEST_ID,
            leave_type: "Annual leave".to_owned(),
            leave_status,
            date_from: FRIDAY.parse().unwrap(),
            date_to: FRIDAY.parse().unwrap(),
            total_duration: 1.0,
        }]
    }

    #[test]
    fn keeps_a_valid_proposal() {
        let checked = check_answer(answer(ANNUAL_LEAVE_ID, FRIDAY), &leave_types(), &[], &[]);
        assert!(checked.proposal.is_some());
    }

    #[test]
    fn drops_an_unknown_leave_type() {
        let checked = check_answer(
            answer(ANNUAL_LEAVE_ID + 1, FRIDAY),
            &leave_types(),
            &[],
            &[],
        );
        assert!(checked.proposal.is_none());
        assert_eq!(checked.reply, INVALID_PROPOSAL_REPLY);
    }

    #[test]
    fn drops_a_request_without_a_working_day() {
        let checked = check_answer(answer(ANNUAL_LEAVE_ID, SATURDAY), &leave_types(), &[], &[]);
        assert!(checked.proposal.is_none());
    }

    #[test]
    fn cuts_a_reply_too_long_to_send_back() {
        let max_chars = usize::try_from(MAX_MESSAGE_CHARS).unwrap();
        let mut long = answer(ANNUAL_LEAVE_ID, FRIDAY);
        long.reply = "é".repeat(max_chars + 1);
        let checked = check_answer(long, &leave_types(), &[], &[]);
        assert_eq!(checked.reply.chars().count(), max_chars);
    }

    #[test]
    fn keeps_the_cancellation_of_a_pending_request() {
        let mine = my_leave(LeaveStatus::Pending);
        let checked = check_answer(cancellation(MY_REQUEST_ID), &leave_types(), &mine, &[]);
        assert!(checked.proposal.is_some());
    }

    #[test]
    fn drops_the_cancellation_of_a_decided_request() {
        let mine = my_leave(LeaveStatus::Accepted);
        let checked = check_answer(cancellation(MY_REQUEST_ID), &leave_types(), &mine, &[]);
        assert!(checked.proposal.is_none());
    }

    #[test]
    fn drops_the_cancellation_of_a_request_that_is_not_mine() {
        let mine = my_leave(LeaveStatus::Pending);
        let checked = check_answer(cancellation(MY_REQUEST_ID + 1), &leave_types(), &mine, &[]);
        assert!(checked.proposal.is_none());
    }

    fn decision(leave_request_id: i32) -> AgentChatResponse {
        AgentChatResponse {
            reply: "Here is the decision".to_owned(),
            proposal: Some(AgentProposal::Decide {
                leave_request_id,
                decision: LeaveDecision::Accepted,
            }),
        }
    }

    fn waiting_request(employee_unid: Uuid) -> TeamLeaveResponse {
        TeamLeaveResponse {
            leave_request_id: MY_REQUEST_ID,
            employee_unid,
            employee_name: "Avery Singh".to_owned(),
            leave_type: "Annual leave".to_owned(),
            leave_status: LeaveStatus::Pending,
            date_from: FRIDAY.parse().unwrap(),
            date_to: FRIDAY.parse().unwrap(),
            total_duration: 1.0,
            date_requested: chrono::Utc::now(),
        }
    }

    #[test]
    fn keeps_a_decision_on_a_listed_request() {
        let team = [waiting_request(Uuid::new_v4())];
        let checked = check_answer(decision(MY_REQUEST_ID), &leave_types(), &[], &team);
        assert!(checked.proposal.is_some());
    }

    #[test]
    fn drops_a_decision_on_a_request_that_is_not_listed() {
        let team = [waiting_request(Uuid::new_v4())];
        let checked = check_answer(decision(MY_REQUEST_ID + 1), &leave_types(), &[], &team);
        assert!(checked.proposal.is_none());
    }

    #[test]
    fn drops_every_decision_for_a_user_with_nothing_to_decide() {
        let mine = my_leave(LeaveStatus::Pending);
        let checked = check_answer(decision(MY_REQUEST_ID), &leave_types(), &mine, &[]);
        assert!(checked.proposal.is_none());
    }

    #[test]
    fn never_lists_the_users_own_request_for_decision() {
        let admin = Uuid::new_v4();
        let team = vec![waiting_request(admin), waiting_request(Uuid::new_v4())];
        let listed = without_own(team, admin);
        assert_eq!(listed.len(), 1);
        assert_ne!(listed[0].employee_unid, admin);
    }

    #[test]
    fn trims_a_stray_comma_at_the_end_of_the_reply() {
        let mut stray = answer(ANNUAL_LEAVE_ID, FRIDAY);
        stray.reply = "Only Monday is a working day.  ,".to_owned();
        let checked = check_answer(stray, &leave_types(), &[], &[]);
        assert_eq!(checked.reply, "Only Monday is a working day.");
    }

    #[test]
    fn sends_the_chat_as_alternating_turns_that_start_with_the_user() {
        let message = |role, content: &str| AgentMessage {
            role,
            content: content.to_owned(),
        };
        let conversation = [
            message(AgentRole::Assistant, "cut off by the budget"),
            message(AgentRole::User, "Hi"),
            message(AgentRole::Assistant, "Hello"),
            message(AgentRole::User, "Book Friday"),
            message(AgentRole::User, "Annual leave"),
        ];
        assert_eq!(
            api_messages(&conversation),
            [
                json!({ "role": "user", "content": "Hi" }),
                json!({ "role": "assistant", "content": "Hello" }),
                json!({ "role": "user", "content": "Book Friday\n\nAnnual leave" }),
            ]
        );
    }
}
