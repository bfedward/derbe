use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::model::EmploymentType;
use derbe_core::model::EmployeeRole;

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployeeResponse {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub job_title: String,
    pub division_id: i32,
    pub employment_type: EmploymentType,
    pub location_id: i32,
    #[ts(type = "string | null")]
    pub manager_unid: Option<Uuid>,
    pub email: String,
    pub role: EmployeeRole,
    #[ts(type = "string | null")]
    pub profile_picture_id: Option<Uuid>,
}

/// The logged-in employee's own profile, with names instead of ids.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct EmployeeProfileResponse {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub job_title: String,
    pub role: EmployeeRole,
    pub employment_type: EmploymentType,
    pub division: String,
    pub location: String,
    pub manager: Option<String>,
    #[ts(type = "string | null")]
    pub profile_picture_id: Option<Uuid>,
}

/// A current employee as the leave assistant may show them: no email, role or ids.
#[derive(Serialize)]
pub struct DirectoryEntry {
    pub name: String,
    pub job_title: String,
    pub division: String,
    pub location: String,
    pub manager: Option<String>,
}

/// A row of the Organisation list: names instead of ids for the manager, division and
/// location, so a page shows them without loading every employee.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct EmployeeRow {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub job_title: String,
    pub role: EmployeeRole,
    pub employment_type: EmploymentType,
    #[ts(type = "string | null")]
    pub manager_unid: Option<Uuid>,
    pub manager_name: Option<String>,
    pub division: String,
    pub location: String,
    #[ts(type = "string | null")]
    pub profile_picture_id: Option<Uuid>,
}

/// One page of the Organisation list.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct EmployeePage {
    pub rows: Vec<EmployeeRow>,
    /// Pass as `after` for the next page. `null` on the last page.
    #[ts(type = "string | null")]
    pub next_cursor: Option<Uuid>,
}

/// An employee as pickers and the organisation chart show them: no email, division,
/// location or employment type, which the full list doesn't need.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct EmployeeSummary {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub job_title: String,
    pub role: EmployeeRole,
    #[ts(type = "string | null")]
    pub manager_unid: Option<Uuid>,
    #[ts(type = "string | null")]
    pub profile_picture_id: Option<Uuid>,
}
