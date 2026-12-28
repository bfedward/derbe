use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
use derbe_core::error::AppError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::HalfDayOptions;
use derbe_core::model::LeaveStatus;

use validator::Validate;

#[derive(Debug, Validate, Deserialize, Clone, TS)]
#[serde(try_from = "LeaveRequestCreateRaw")]
#[ts(export)]
pub struct LeaveRequestCreate {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub leave_type_id: i32,
    pub leave_status: LeaveStatus,
    #[validate(nested)]
    pub values: LeaveRequestValues,
    pub date_requested: DateTime<Utc>,
    pub date_finalised: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
struct LeaveRequestCreateRaw {
    employee_unid: String,
    leave_type_id: i32,
    leave_status: LeaveStatus,
    values: LeaveRequestValues,
    date_requested: DateTime<Utc>,
    date_finalised: Option<DateTime<Utc>>,
    notes: Option<String>,
}

impl TryFrom<LeaveRequestCreateRaw> for LeaveRequestCreate {
    type Error = AppError;

    fn try_from(raw: LeaveRequestCreateRaw) -> Result<Self, Self::Error> {
        let employee_unid = Uuid::parse_str(&raw.employee_unid)
            .map_err(|_| AppError::InvalidUuid(raw.employee_unid))?;

        Ok(Self {
            employee_unid,
            leave_type_id: raw.leave_type_id,
            leave_status: raw.leave_status,
            values: raw.values,
            date_requested: raw.date_requested,
            date_finalised: raw.date_finalised,
            notes: raw.notes,
        })
    }
}

#[derive(Debug, Validate, Serialize, Deserialize, Clone, TS, JsonSchema)]
#[schemars(deny_unknown_fields)]
#[ts(export)]
pub struct LeaveRequestValues {
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    pub first_day_half: bool,
    pub last_day_half: bool,
}

impl LeaveRequestValues {
    /// The working days requested: weekdays from `date_from` to `date_to`, less half a day
    /// for each half-day option. Never negative.
    pub fn working_days(&self) -> f64 {
        let mut days = 0.0;
        let mut date = self.date_from;
        while date <= self.date_to {
            if !matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
                days += 1.0;
            }
            date += Duration::days(1);
        }
        let half_days = HalfDayOptions::from_bools((self.first_day_half, self.last_day_half));
        (days - half_days.to_f64()).max(0.0)
    }
}

#[derive(Validate, Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct LeaveRequestUpdate {
    pub leave_type_id: i32,
    #[validate(nested)]
    pub values: LeaveRequestValues,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct LeaveRequestStatusUpdate {
    pub leave_status: LeaveStatus,
    pub notes: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct AllLeaveRequest {
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    /// Only employees in any of these divisions, or every division if empty.
    #[serde(default)]
    pub division_ids: Vec<i32>,
    /// Only employees at any of these locations, or every location if empty.
    #[serde(default)]
    pub location_ids: Vec<i32>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct MyLeaveRequest {
    pub leave_type_ids: Option<Vec<i32>>,
    pub leave_statuses: Option<Vec<LeaveStatus>>,
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
}

/// One page of My Leave. Leave that overlaps the dates is included: with only `date_from`,
/// leave ending on or after it; with only `date_to`, leave starting on or before it.
#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct MyLeavePageQuery {
    /// The `next_cursor` of the previous page.
    pub after: Option<i32>,
    /// Rows per page: 20 if left out, kept between 1 and 100.
    pub limit: Option<u32>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    /// Any of these statuses, or all if empty. Repeat for more than one:
    /// `status=Pending&status=Accepted`.
    #[serde(default)]
    pub status: Vec<LeaveStatus>,
}

/// One page of Team Leave, with the same date rule as My Leave.
#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct TeamLeavePageQuery {
    pub after: Option<i32>,
    pub limit: Option<u32>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
}

#[cfg(test)]
mod tests {
    use super::LeaveRequestValues;

    fn days(from: &str, to: &str, first_half: bool, last_half: bool) -> f64 {
        LeaveRequestValues {
            date_from: from.parse().unwrap(),
            date_to: to.parse().unwrap(),
            first_day_half: first_half,
            last_day_half: last_half,
        }
        .working_days()
    }

    #[test]
    fn counts_weekdays_only() {
        // Monday 3 June to Monday 10 June 2030: six weekdays, the weekend not counted.
        assert_eq!(days("2030-06-03", "2030-06-10", false, false), 6.0);
    }

    #[test]
    fn half_days_take_off_half_a_day_each() {
        assert_eq!(days("2030-06-03", "2030-06-03", true, false), 0.5);
        assert_eq!(days("2030-06-03", "2030-06-07", true, true), 4.0);
    }

    #[test]
    fn a_weekend_or_both_halves_of_one_day_is_zero() {
        assert_eq!(days("2030-06-08", "2030-06-09", false, false), 0.0);
        assert_eq!(days("2030-06-03", "2030-06-03", true, true), 0.0);
    }

    #[test]
    fn dates_in_the_wrong_order_are_zero() {
        assert_eq!(days("2030-06-07", "2030-06-03", false, false), 0.0);
    }
}
