use std::sync::Arc;

use secrecy::SecretBox;
use sqlx::PgPool;

use crate::{
    configuration::{AgentSettings, AppEnvironment},
    storage::MediaStore,
};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub jwt_secret: Arc<SecretBox<String>>,
    pub app_env: AppEnvironment,
    pub media: MediaStore,
    /// `None` when there is no API key: the assistant answers "unavailable".
    pub agent: Option<Arc<AgentSettings>>,
}
