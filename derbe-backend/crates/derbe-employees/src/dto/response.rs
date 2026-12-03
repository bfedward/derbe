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

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EmployeeDetailsResponse {
    pub employee_unid: String,
    pub name: String,
    pub job_title: String,
    pub division: String,
    pub employment_type: String,
    pub location: String,
    pub manager: Option<String>,
    pub email: String,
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
