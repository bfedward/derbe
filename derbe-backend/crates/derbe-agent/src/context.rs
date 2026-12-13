//! The data of one request, as the model receives it. The rules are in `system-prompt.md`.
//!
//! Every message sends all of it again, so it holds only what the rules use, and each list
//! that grows with the company or the chat has a limit. A cut list says that it was cut.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use derbe_core::model::LeaveStatus;
use derbe_leave_requests::dto::response::{
    AllLeaveInnerResponse, AllLeaveResponse, MyLeaveResponse, TeamLeaveResponse,
};
use derbe_leave_types::dto::response::LeaveTypeResponse;
use serde::Serialize;

use crate::dto::AgentMessage;

const MAX_ABSENCES: usize = 100;
const MAX_PENDING_DECISIONS: usize = 50;
/// Characters of conversation sent. Higher than the longest message, so the newest always fits.
const HISTORY_CHAR_BUDGET: usize = 8_000;
const HALF_DAY_MARK: &str = " (half day)";

/// Everything the model knows, already limited to what this user may see in the app.
#[derive(Serialize)]
pub struct ModelContext<'a> {
    pub today: NaiveDate,
    pub weekday: String,
    pub leave_types: Vec<LeaveType<'a>>,
    /// The names `search_employees` can filter by.
    pub divisions: Vec<&'a str>,
    pub locations: Vec<&'a str>,
    pub my_leave: &'a [MyLeaveResponse],
    /// The company calendar of approved leave, which every user can see.
    pub absences: Vec<String>,
    pub absences_until: NaiveDate,
    /// Empty for users who decide nothing.
    pub pending_decisions: Vec<PendingDecision<'a>>,
    pub pending_decisions_not_shown: usize,
    pub attached_files: &'a [String],
}

#[derive(Serialize)]
pub struct LeaveType<'a> {
    id: i32,
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_quota: Option<f64>,
    can_book_in_future: bool,
}

impl<'a> LeaveType<'a> {
    pub fn list(leave_types: &'a [LeaveTypeResponse]) -> Vec<Self> {
        leave_types
            .iter()
            .map(|leave_type| Self {
                id: leave_type.id,
                name: &leave_type.name,
                default_quota: leave_type.default_quota,
                can_book_in_future: leave_type.can_book_in_future,
            })
            .collect()
    }
}

#[derive(Serialize)]
pub struct PendingDecision<'a> {
    leave_request_id: i32,
    employee_name: &'a str,
    leave_type: &'a str,
    leave_status: &'a LeaveStatus,
    date_from: NaiveDate,
    date_to: NaiveDate,
    total_duration: f64,
}

impl<'a> PendingDecision<'a> {
    /// The listed requests, and how many did not fit.
    pub fn list(requests: &'a [TeamLeaveResponse]) -> (Vec<Self>, usize) {
        let listed: Vec<Self> = requests
            .iter()
            .take(MAX_PENDING_DECISIONS)
            .map(|request| Self {
                leave_request_id: request.leave_request_id,
                employee_name: &request.employee_name,
                leave_type: &request.leave_type,
                leave_status: &request.leave_status,
                date_from: request.date_from,
                date_to: request.date_to,
                total_duration: request.total_duration,
            })
            .collect();
        let not_shown = requests.len() - listed.len();
        (listed, not_shown)
    }
}

/// One line per person, so a name is sent once however many periods they have.
pub struct Absences {
    pub lines: Vec<String>,
    /// Every absence starting up to this day is listed.
    pub complete_until: NaiveDate,
}

impl Absences {
    /// Keeps the soonest absences when there are too many, and moves `complete_until` back,
    /// so the model never reads a missing line as "nobody is off".
    pub fn soonest(calendar: &[AllLeaveResponse], window_end: NaiveDate) -> Self {
        let mut periods: Vec<(&AllLeaveResponse, &AllLeaveInnerResponse)> = calendar
            .iter()
            .flat_map(|person| person.leaves.iter().map(move |leave| (person, leave)))
            .collect();
        periods.sort_by_key(|(_, leave)| leave.date_from);
        let complete_until = periods
            .get(MAX_ABSENCES)
            .and_then(|(_, first_left_out)| first_left_out.date_from.pred_opt())
            .unwrap_or(window_end);

        // The id separates people who share a name.
        let mut people = BTreeMap::<_, Vec<String>>::new();
        for (person, leave) in periods.into_iter().take(MAX_ABSENCES) {
            people
                .entry((&person.employee_name, person.employee_unid))
                .or_default()
                .push(period(leave));
        }
        let lines = people
            .into_iter()
            .map(|((name, _), periods)| format!("{name}: {}", periods.join(", ")))
            .collect();
        Self {
            lines,
            complete_until,
        }
    }
}

fn period(leave: &AllLeaveInnerResponse) -> String {
    let mark = |is_half| if is_half { HALF_DAY_MARK } else { "" };
    let from = leave.date_from;
    if from == leave.date_to {
        return format!(
            "{from}{}",
            mark(leave.first_day_half || leave.last_day_half)
        );
    }
    format!(
        "{from}{} to {}{}",
        mark(leave.first_day_half),
        leave.date_to,
        mark(leave.last_day_half)
    )
}

/// The newest messages that fit in the budget.
pub fn recent(conversation: &[AgentMessage]) -> &[AgentMessage] {
    let mut used = 0;
    let kept = conversation
        .iter()
        .rev()
        .take_while(|message| {
            used += message.content.chars().count();
            used <= HISTORY_CHAR_BUDGET
        })
        .count();
    &conversation[conversation.len() - kept..]
}

#[cfg(test)]
mod tests {
    use chrono::{Days, NaiveDate};
    use derbe_leave_requests::dto::response::{AllLeaveInnerResponse, AllLeaveResponse};
    use uuid::Uuid;

    use super::{Absences, HISTORY_CHAR_BUDGET, MAX_ABSENCES, recent};
    use crate::dto::{AgentMessage, AgentRole, MAX_MESSAGE_CHARS};

    fn day(offset: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 7).unwrap() + Days::new(offset)
    }

    fn leave(from: u64, to: u64, first_day_half: bool) -> AllLeaveInnerResponse {
        AllLeaveInnerResponse {
            date_from: day(from),
            date_to: day(to),
            first_day_half,
            last_day_half: false,
            colour: "#000000".to_owned(),
        }
    }

    fn person(name: &str, leaves: Vec<AllLeaveInnerResponse>) -> AllLeaveResponse {
        AllLeaveResponse {
            employee_unid: Uuid::new_v4(),
            employee_name: name.to_owned(),
            leaves,
        }
    }

    #[test]
    fn writes_one_line_per_person_in_date_order() {
        let calendar = [person(
            "Avery Singh",
            vec![leave(7, 9, true), leave(1, 1, false)],
        )];
        let absences = Absences::soonest(&calendar, day(90));
        assert_eq!(
            absences.lines,
            ["Avery Singh: 2026-12-08, 2026-12-14 (half day) to 2026-12-16"]
        );
        assert_eq!(absences.complete_until, day(90));
    }

    #[test]
    fn says_how_far_a_cut_calendar_is_complete() {
        let too_many = u64::try_from(MAX_ABSENCES).unwrap() + 1;
        let calendar: Vec<_> = (0..too_many)
            .map(|offset| person("Sam", vec![leave(offset, offset, false)]))
            .collect();
        let absences = Absences::soonest(&calendar, day(365));
        assert_eq!(absences.lines.len(), MAX_ABSENCES);
        assert_eq!(absences.complete_until, day(too_many - 2));
    }

    #[test]
    fn sends_only_the_newest_messages_that_fit() {
        let longest = usize::try_from(MAX_MESSAGE_CHARS).unwrap();
        let conversation: Vec<_> = (0..10)
            .map(|_| AgentMessage {
                role: AgentRole::User,
                content: "a".repeat(longest),
            })
            .collect();
        assert_eq!(recent(&conversation).len(), HISTORY_CHAR_BUDGET / longest);
    }
}
