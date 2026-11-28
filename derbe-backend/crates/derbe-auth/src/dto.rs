use serde::{Deserialize, Serialize};
use ts_rs::TS;
use validator::Validate;

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize, Validate, TS)]
#[ts(export)]
pub struct SetPasswordRequest {
    pub token: String,
    /// bcrypt only uses the first 72 bytes, so longer passwords are refused rather than silently cut.
    #[validate(length(min = 12, max = 72, message = "Use 12 to 72 characters."))]
    pub password: String,
}
