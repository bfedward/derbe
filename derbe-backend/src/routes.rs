use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post, put},
};

use derbe_agent::handlers as agent_handlers;
use derbe_core::state::AppState;
use derbe_divisions::handlers as division_handlers;
use derbe_employees::handlers as employee_handlers;
use derbe_leave_requests::handlers as leave_request_handlers;
use derbe_leave_types::handlers as leave_type_handlers;
use derbe_locations::handlers as location_handlers;
use derbe_media::handlers as media_handlers;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/divisions/all", get(division_handlers::list_all_divisions))
        .route(
            "/divisions",
            get(division_handlers::list_divisions).post(division_handlers::create_division),
        )
        .route("/divisions/{id}", get(division_handlers::get_division))
        .route("/employees/all", get(employee_handlers::list_all_employees))
        .route(
            "/employees",
            get(employee_handlers::list_employees).post(employee_handlers::create_employee),
        )
        .route("/employees/me", get(employee_handlers::get_my_profile))
        .route(
            "/employees/{id}",
            get(employee_handlers::get_employee).put(employee_handlers::update_employee),
        )
        .route(
            "/employees/{id}/resetPassword",
            post(employee_handlers::reset_password),
        )
        .route(
            "/employees/{id}/profilePicture",
            put(employee_handlers::set_profile_picture)
                // axum refuses bodies over 2 MB by default. 5 MB, plus room for the form's own wrapping.
                .layer(DefaultBodyLimit::max(5 * 1024 * 1024 + 64 * 1024))
                .delete(employee_handlers::remove_profile_picture),
        )
        .route(
            "/profilePictures/{id}/{size}",
            get(media_handlers::get_profile_picture),
        )
        .route(
            "/leaveTypes/all",
            get(leave_type_handlers::list_all_leave_types),
        )
        .route(
            "/leaveTypes",
            get(leave_type_handlers::list_leave_types).post(leave_type_handlers::create_leave_type),
        )
        .route("/leaveTypes/{id}", get(leave_type_handlers::get_leave_type))
        .route("/locations/all", get(location_handlers::list_all_locations))
        .route(
            "/locations",
            get(location_handlers::list_locations).post(location_handlers::create_location),
        )
        .route("/locations/{id}", get(location_handlers::get_location))
        .route(
            "/leaveRequests",
            post(leave_request_handlers::create_leave_request),
        )
        .route(
            "/leaveRequests/{id}",
            get(leave_request_handlers::get_leave_request)
                .put(leave_request_handlers::update_leave_request),
        )
        .route(
            "/leaveRequests/{id}/status",
            put(leave_request_handlers::update_leave_request_status),
        )
        .route(
            "/leaveRequests/{id}/attachments",
            post(leave_request_handlers::add_attachment)
                // 10 MB for a PDF, plus room for the form's own wrapping.
                .layer(DefaultBodyLimit::max(10 * 1024 * 1024 + 64 * 1024)),
        )
        .route(
            "/leaveRequests/{id}/attachments/{attachment_id}",
            get(leave_request_handlers::open_attachment)
                .delete(leave_request_handlers::remove_attachment),
        )
        .route("/myLeave", post(leave_request_handlers::get_my_leave))
        .route("/teamLeave", get(leave_request_handlers::get_team_leave))
        .route("/allLeave", post(leave_request_handlers::get_all_leave))
        .route("/agent/messages", post(agent_handlers::send_message))
}
