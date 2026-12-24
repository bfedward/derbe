use derbe_auth::{dto::SetPasswordRequest, model::CurrentUser};
use derbe_core::{
    model::{EmployeeRole, LeaveStatus},
    pagination::{Page, PageQuery},
};
use derbe_divisions::dto::{
    request::{DivisionCreate, DivisionUpdate},
    response::DivisionResponse,
};
use derbe_employees::{
    dto::{
        request::{EmployeeCreate, EmployeePageQuery, EmployeeUpdate},
        response::{
            EmployeePage, EmployeeProfileResponse, EmployeeResponse, EmployeeRow, EmployeeSummary,
        },
    },
    model::EmploymentType,
};
use derbe_leave_requests::{
    dto::{
        request::{
            AllLeaveRequest, LeaveRequestCreate, LeaveRequestStatusUpdate, LeaveRequestUpdate,
            LeaveRequestValues, MyLeavePageQuery, MyLeaveRequest, TeamLeavePageQuery,
        },
        response::{
            AllLeaveInnerResponse, AllLeaveResponse, AttachmentResponse,
            LeaveRequestDetailsResponse, LeaveRequestResponse, MyLeaveResponse, TeamLeaveResponse,
        },
    },
    model::HalfDayOptions,
};
use derbe_leave_types::dto::{
    request::{LeaveTypeCreate, LeaveTypeUpdate},
    response::LeaveTypeResponse,
};
use derbe_locations::dto::{
    request::{LocationCreate, LocationUpdate},
    response::LocationResponse,
};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env();
    CurrentUser::export_all(&config)?;
    SetPasswordRequest::export_all(&config)?;
    EmployeeRole::export_all(&config)?;
    PageQuery::export_all(&config)?;
    Page::<LocationResponse>::export_all(&config)?; // Page is generic. LocationResponse is used here
    DivisionCreate::export_all(&config)?;
    DivisionUpdate::export_all(&config)?;
    EmployeeCreate::export_all(&config)?;
    EmployeeUpdate::export_all(&config)?;
    EmployeeProfileResponse::export_all(&config)?;
    EmployeePageQuery::export_all(&config)?;
    EmployeeRow::export_all(&config)?;
    EmployeePage::export_all(&config)?;
    EmployeeSummary::export_all(&config)?;
    LocationCreate::export_all(&config)?;
    LocationUpdate::export_all(&config)?;
    LeaveTypeCreate::export_all(&config)?;
    LeaveTypeUpdate::export_all(&config)?;
    LeaveRequestDetailsResponse::export_all(&config)?;
    LeaveRequestCreate::export_all(&config)?;
    LeaveRequestValues::export_all(&config)?;
    LeaveRequestUpdate::export_all(&config)?;
    AttachmentResponse::export_all(&config)?;
    AllLeaveRequest::export_all(&config)?;
    MyLeaveRequest::export_all(&config)?;
    MyLeavePageQuery::export_all(&config)?;
    TeamLeaveResponse::export_all(&config)?;
    TeamLeavePageQuery::export_all(&config)?;
    LeaveRequestStatusUpdate::export_all(&config)?;
    DivisionResponse::export_all(&config)?;
    EmployeeResponse::export_all(&config)?;
    LeaveRequestResponse::export_all(&config)?;
    AllLeaveResponse::export_all(&config)?;
    AllLeaveInnerResponse::export_all(&config)?;
    MyLeaveResponse::export_all(&config)?;
    LeaveTypeResponse::export_all(&config)?;
    LocationResponse::export_all(&config)?;
    EmploymentType::export_all(&config)?;
    LeaveStatus::export_all(&config)?;
    HalfDayOptions::export_all(&config)?;
    Ok(())
}
