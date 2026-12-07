//! The data of one request, as the model receives it. The rules are in `system-prompt.md`.

use chrono::NaiveDate;
use derbe_leave_requests::dto::response::{AllLeaveResponse, MyLeaveResponse, TeamLeaveResponse};
use derbe_leave_types::dto::response::LeaveTypeResponse;
use serde::Serialize;

use crate::dto::AgentMessage;

/// Everything the model knows, already limited to what this user may see in the app.
#[derive(Serialize)]
pub struct ModelContext<'a> {
    pub today: NaiveDate,
    pub weekday: String,
    pub leave_types: &'a [LeaveTypeResponse],
    pub my_leave: &'a [MyLeaveResponse],
    /// The company calendar of approved leave, which every user can see.
    pub absences: Vec<Absence<'a>>,
    pub absences_until: NaiveDate,
    /// Empty for users who decide nothing.
    pub pending_decisions: &'a [TeamLeaveResponse],
    pub conversation: &'a [AgentMessage],
}

#[derive(Serialize)]
pub struct Absence<'a> {
    employee_name: &'a str,
    date_from: NaiveDate,
    date_to: NaiveDate,
    first_day_half: bool,
    last_day_half: bool,
}

impl<'a> Absence<'a> {
    /// Only names and dates: the model needs no ids or colours.
    pub fn list(calendar: &'a [AllLeaveResponse]) -> Vec<Self> {
        calendar
            .iter()
            .flat_map(|person| {
                person.leaves.iter().map(|leave| Self {
                    employee_name: &person.employee_name,
                    date_from: leave.date_from,
                    date_to: leave.date_to,
                    first_day_half: leave.first_day_half,
                    last_day_half: leave.last_day_half,
                })
            })
            .collect()
    }
}
