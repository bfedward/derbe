use derbe_core::error::AppError;
use std::str::FromStr;

use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::EmploymentType;
use derbe_core::model::EmployeeRole;

use validator::Validate;

#[derive(Validate, Clone, Deserialize, Default, TS)]
#[serde(try_from = "EmployeeCreateRaw")]
#[ts(export)]
pub struct EmployeeCreate {
    #[validate(length(min = 1))]
    pub first_name: String,
    #[validate(length(min = 1))]
    pub last_name: String,
    #[validate(length(min = 1))]
    pub job_title: String,
    pub division_id: i32,
    pub employment_type: EmploymentType,
    pub location_id: i32,
    #[ts(type = "string | null")]
    pub manager_unid: Option<Uuid>,
    #[validate(email)]
    pub email: String,
    pub role: EmployeeRole,
}

#[derive(Deserialize)]
struct EmployeeCreateRaw {
    first_name: String,
    last_name: String,
    job_title: String,
    division_id: i32,
    employment_type: EmploymentType,
    location_id: i32,
    manager_unid: Option<String>,
    email: String,
    #[serde(default)]
    role: EmployeeRole,
}

impl TryFrom<EmployeeCreateRaw> for EmployeeCreate {
    type Error = AppError;

    fn try_from(raw: EmployeeCreateRaw) -> Result<Self, Self::Error> {
        let manager_unid: Option<Uuid> = raw
            .manager_unid
            .as_deref()
            .map(Uuid::from_str)
            .transpose()
            .map_err(|_| AppError::InvalidUuid(raw.manager_unid.clone().unwrap_or_default()))?;

        Ok(Self {
            first_name: raw.first_name,
            last_name: raw.last_name,
            job_title: raw.job_title,
            division_id: raw.division_id,
            employment_type: raw.employment_type,
            location_id: raw.location_id,
            manager_unid,
            email: raw.email.trim().to_lowercase(),
            role: raw.role,
        })
    }
}

#[derive(Validate, Deserialize, Clone, TS)]
#[serde(try_from = "EmployeeUpdateRaw")]
#[ts(export)]
pub struct EmployeeUpdate {
    #[validate(length(min = 1))]
    pub first_name: String,
    #[validate(length(min = 1))]
    pub last_name: String,
    #[validate(length(min = 1))]
    pub job_title: String,
    pub division_id: i32,
    pub employment_type: EmploymentType,
    pub location_id: i32,
    #[ts(type = "string | null")]
    pub manager_unid: Option<Uuid>,
    #[validate(email)]
    pub email: String,
}

#[derive(Deserialize)]
struct EmployeeUpdateRaw {
    first_name: String,
    last_name: String,
    job_title: String,
    division_id: i32,
    employment_type: EmploymentType,
    location_id: i32,
    manager_unid: Option<String>,
    email: String,
}

impl TryFrom<EmployeeUpdateRaw> for EmployeeUpdate {
    type Error = AppError;

    fn try_from(raw: EmployeeUpdateRaw) -> Result<Self, Self::Error> {
        let manager_unid: Option<Uuid> = raw
            .manager_unid
            .as_deref()
            .map(Uuid::from_str)
            .transpose()
            .map_err(|_| AppError::InvalidUuid(raw.manager_unid.clone().unwrap_or_default()))?;

        Ok(Self {
            first_name: raw.first_name,
            last_name: raw.last_name,
            job_title: raw.job_title,
            division_id: raw.division_id,
            employment_type: raw.employment_type,
            location_id: raw.location_id,
            manager_unid,
            email: raw.email.trim().to_lowercase(),
        })
    }
}

/// One page of the Organisation list. A list filter keeps employees matching any of its
/// values; employees must match every filter that is set. Repeat a parameter for more than
/// one value: `location_id=7&location_id=9`.
#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct EmployeePageQuery {
    /// The `next_cursor` of the previous page.
    #[ts(type = "string | null")]
    pub after: Option<Uuid>,
    /// Rows per page: 20 if left out, kept between 1 and 100.
    pub limit: Option<u32>,
    /// Only employees whose full name contains this, in any case.
    pub search: Option<String>,
    #[serde(default)]
    pub division_id: Vec<i32>,
    #[serde(default)]
    pub location_id: Vec<i32>,
    #[serde(default)]
    #[ts(type = "Array<string>")]
    pub manager_unid: Vec<Uuid>,
}
