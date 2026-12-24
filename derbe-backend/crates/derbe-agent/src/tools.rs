//! Read-only tools the model can call while answering. Each one runs as the signed in user,
//! with the same permission as the page that shows the same data, and returns a capped list
//! that says how much was left out.

use chrono::NaiveDate;
use derbe_core::{
    access_control::authorize, error::AppError, session::AuthenticatedUser, state::AppState,
};
use derbe_employees::{dto::response::DirectoryEntry, permission::EmployeePermission};
use derbe_leave_requests::{
    dto::request::{AllLeaveRequest, MyLeaveRequest},
    permission::LeaveRequestPermission,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use crate::{
    claude::{FinalTool, Tool, ToolRunner},
    context::Absences,
    dto::AgentProposal,
};

/// Days a date range may cover, both ends included.
const MAX_RANGE_DAYS: i64 = 366;
const MAX_ROWS: usize = 50;

/// Find current colleagues. Every filter is optional; give at least one.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EmployeeSearch {
    /// Part of a first or last name, in any case.
    name: Option<String>,
    /// A division from `divisions`, or part of one.
    division: Option<String>,
    /// A location from `locations`, or part of one.
    location: Option<String>,
}

/// Two dates, YYYY-MM-DD, at most 366 days apart.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DateRange {
    date_from: NaiveDate,
    date_to: NaiveDate,
}

pub(crate) fn definitions() -> Vec<Tool> {
    vec![
        Tool::new::<EmployeeSearch>(
            "search_employees",
            "Finds current colleagues by part of their name, and by division or location. \
             Returns each one's name, job title, division, location and manager. Use it to \
             answer who someone is, or who works in a division or location.",
        ),
        Tool::new::<DateRange>(
            "get_company_absences",
            "Approved leave of everyone that overlaps two dates, one line per person. Use it \
             for dates after `absences_until`.",
        ),
        Tool::new::<DateRange>(
            "get_my_leave",
            "The signed in user's own leave requests, of every status, that overlap two \
             dates. Use it for dates outside `my_leave`.",
        ),
    ]
}

/// The input of `propose`. A wrapper, because a tool's input must be a JSON object, and a
/// proposal is one of several shapes.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProposalInput {
    pub(crate) proposal: AgentProposal,
}

/// Hands a change to the user to confirm. Nothing runs: the app shows it as a card.
pub(crate) fn propose() -> FinalTool<ProposalInput> {
    FinalTool::new(
        "propose",
        "Shows the user a change to confirm: a new leave request, the cancellation of one of \
         their own requests, or a decision on a request waiting for them. Call it at most \
         once, after any lookups, together with one or two sentences for the user. Nothing \
         changes until the user confirms it in the app.",
    )
}

/// The tools, run as one signed in user.
pub(crate) struct SessionTools<'a> {
    pub(crate) user: &'a AuthenticatedUser,
    pub(crate) state: &'a AppState,
}

impl ToolRunner for SessionTools<'_> {
    async fn run(&self, name: &str, input: Value) -> Result<Value, String> {
        call(self.user, name, input, self.state).await
    }
}

/// Runs one tool for `user`, who comes from the session, never from the model's arguments.
/// An error is a short reason for the model; the details are only logged.
pub async fn call(
    user: &AuthenticatedUser,
    name: &str,
    input: Value,
    state: &AppState,
) -> Result<Value, String> {
    let result = match name {
        "search_employees" => search_employees(user, parse(input)?, state).await,
        "get_company_absences" => company_absences(user, parse_range(input)?, state).await,
        "get_my_leave" => my_leave(user, parse_range(input)?, state).await,
        _ => return Err(format!("There is no tool called {name}.")),
    };
    result.map_err(|error| {
        tracing::warn!(%error, tool = name, "assistant tool failed");
        match error {
            AppError::Forbidden => "This user may not see that.".to_owned(),
            _ => "The tool failed. Answer without it.".to_owned(),
        }
    })
}

async fn search_employees(
    user: &AuthenticatedUser,
    search: EmployeeSearch,
    state: &AppState,
) -> Result<Value, AppError> {
    authorize(user, EmployeePermission::List)?;
    let directory = derbe_employees::service::directory(state).await?;
    Ok(limited("employees", matching(directory, &search)))
}

async fn company_absences(
    user: &AuthenticatedUser,
    range: DateRange,
    state: &AppState,
) -> Result<Value, AppError> {
    authorize(user, LeaveRequestPermission::List)?;
    let calendar = derbe_leave_requests::service::get_all_leave(
        AllLeaveRequest {
            date_from: range.date_from,
            date_to: range.date_to,
            division_ids: Vec::new(),
            location_ids: Vec::new(),
        },
        state,
    )
    .await?;
    // The same lines and limit as the preloaded calendar.
    let absences = Absences::soonest(&calendar, range.date_to);
    Ok(json!({ "absences": absences.lines, "complete_until": absences.complete_until }))
}

async fn my_leave(
    user: &AuthenticatedUser,
    range: DateRange,
    state: &AppState,
) -> Result<Value, AppError> {
    authorize(user, LeaveRequestPermission::List)?;
    let leave = derbe_leave_requests::service::get_my_leave(
        user.unid,
        MyLeaveRequest {
            leave_type_ids: None,
            leave_statuses: None,
            date_from: range.date_from,
            date_to: range.date_to,
        },
        state,
    )
    .await?;
    Ok(limited("leave", leave))
}

fn matching(directory: Vec<DirectoryEntry>, search: &EmployeeSearch) -> Vec<DirectoryEntry> {
    let contains = |value: &str, filter: Option<&str>| {
        filter.is_none_or(|filter| value.to_lowercase().contains(&filter.trim().to_lowercase()))
    };
    directory
        .into_iter()
        .filter(|entry| {
            contains(&entry.name, search.name.as_deref())
                && contains(&entry.division, search.division.as_deref())
                && contains(&entry.location, search.location.as_deref())
        })
        .collect()
}

/// The first `MAX_ROWS` rows, and how many were left out, so the model knows a list was cut.
fn limited<T: Serialize>(key: &str, mut rows: Vec<T>) -> Value {
    let not_shown = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    let mut object = Map::new();
    object.insert(key.to_owned(), json!(rows));
    object.insert("not_shown".to_owned(), json!(not_shown));
    Value::Object(object)
}

fn parse<I: DeserializeOwned>(input: Value) -> Result<I, String> {
    serde_json::from_value(input).map_err(|error| format!("Invalid arguments: {error}"))
}

fn parse_range(input: Value) -> Result<DateRange, String> {
    let range: DateRange = parse(input)?;
    let days = (range.date_to - range.date_from).num_days();
    if days < 0 {
        return Err("date_to is before date_from.".to_owned());
    }
    if days >= MAX_RANGE_DAYS {
        return Err(format!("Ask for at most {MAX_RANGE_DAYS} days at a time."));
    }
    Ok(range)
}

#[cfg(test)]
mod tests {
    use derbe_employees::dto::response::DirectoryEntry;
    use serde_json::json;

    use super::{EmployeeSearch, matching, parse_range};

    fn entry(name: &str, division: &str, location: &str) -> DirectoryEntry {
        DirectoryEntry {
            name: name.to_owned(),
            job_title: "Engineer".to_owned(),
            division: division.to_owned(),
            location: location.to_owned(),
            manager: None,
        }
    }

    fn names(found: &[DirectoryEntry]) -> Vec<&str> {
        found.iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn searches_any_part_of_a_name_in_any_case() {
        let directory = vec![
            entry("Emma Stone", "Finance", "Leeds"),
            entry("Zoe Adams", "Finance", "York"),
        ];
        let search = EmployeeSearch {
            name: Some(" STONE ".to_owned()),
            division: None,
            location: None,
        };
        assert_eq!(names(&matching(directory, &search)), ["Emma Stone"]);
    }

    #[test]
    fn needs_every_filter_given_to_match() {
        let directory = vec![
            entry("Emma Stone", "Finance", "Leeds"),
            entry("Emma Jones", "Sales", "Leeds"),
        ];
        let search = EmployeeSearch {
            name: Some("emma".to_owned()),
            division: Some("fin".to_owned()),
            location: Some("leeds".to_owned()),
        };
        assert_eq!(names(&matching(directory, &search)), ["Emma Stone"]);
    }

    #[test]
    fn refuses_a_reversed_or_too_long_date_range() {
        let range = |from: &str, to: &str| parse_range(json!({ "date_from": from, "date_to": to }));
        assert!(range("2027-01-10", "2027-01-09").is_err());
        // 2027-01-01 to 2028-01-02 is 367 days, both ends included.
        assert!(range("2027-01-01", "2028-01-02").is_err());
        assert!(range("2027-01-01", "2027-12-31").is_ok());
    }

    #[test]
    fn refuses_arguments_it_does_not_know() {
        let input = json!({
            "date_from": "2027-01-01",
            "date_to": "2027-01-31",
            "employee_unid": "someone-else",
        });
        assert!(parse_range(input).is_err());
    }
}
