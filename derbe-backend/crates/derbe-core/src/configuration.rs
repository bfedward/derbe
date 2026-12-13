use secrecy::{ExposeSecret, SecretBox};

/// Used when `ANTHROPIC_MODEL` is missing or empty.
pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-sonnet-5-5";

/// Read from environment variables (a local `.env` is loaded first), so dev and prod share one path.
#[derive(serde::Deserialize)]
pub struct Settings {
    pub database_url: SecretBox<String>,
    pub jwt_secret: SecretBox<String>,
    pub app_env: AppEnvironment,
    #[serde(default = "default_host")]
    pub app_host: String,
    #[serde(default = "default_port")]
    pub app_port: u16,
    /// Comma separated in the environment: `CORS_ORIGINS=https://a.com,https://b.com`.
    pub cors_origins: Vec<String>,
    /// Missing or empty means email delivery is off.
    #[serde(default)]
    pub resend_api_key: Option<SecretBox<String>>,
    #[serde(default = "default_email_from")]
    pub email_from: String,
    pub app_base_url: String,
    #[serde(default = "default_resend_base_url")]
    pub resend_base_url: String, // lets tests point at a fake server
    /// S3-compatible storage for uploaded files.
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key: SecretBox<String>,
    pub s3_secret_key: SecretBox<String>,
    /// Claude Console API key for the leave assistant. Missing or empty turns it off.
    #[serde(default)]
    pub anthropic_api_key: Option<SecretBox<String>>,
    /// Missing or empty means `DEFAULT_ANTHROPIC_MODEL`.
    #[serde(default)]
    pub anthropic_model: String,
}

#[derive(serde::Deserialize, Copy, Clone, PartialEq)]
pub enum AppEnvironment {
    Production,
    Development,
}

/// How the leave assistant reaches the Claude API. Only built when there is a key.
pub struct AgentSettings {
    pub api_key: SecretBox<String>,
    pub model: String,
}

impl AgentSettings {
    /// `None` when the key is missing or empty, which turns the assistant off.
    pub fn new(api_key: Option<SecretBox<String>>, model: String) -> Option<Self> {
        let api_key = api_key.filter(|key| !key.expose_secret().trim().is_empty())?;
        let model = if model.trim().is_empty() {
            DEFAULT_ANTHROPIC_MODEL.to_owned()
        } else {
            model
        };
        Some(Self { api_key, model })
    }
}

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    8001
}

fn default_email_from() -> String {
    "Derbe <notifications@notify.derbe.app>".into()
}

fn default_resend_base_url() -> String {
    "https://api.resend.com".into()
}

pub fn get_configuration() -> Result<Settings, envy::Error> {
    dotenvy::dotenv().ok();
    envy::from_env()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(extra: &[(&str, &str)]) -> Vec<(String, String)> {
        [
            ("APP_BASE_URL", "https://derbe.example.com"),
            ("DATABASE_URL", "postgres://u:p@localhost/db"),
            ("JWT_SECRET", "s"),
            ("APP_ENV", "Production"),
            ("S3_ENDPOINT", "http://localhost:9000"),
            ("S3_REGION", "us-east-1"),
            ("S3_BUCKET", "derbe-media-test"),
            ("S3_ACCESS_KEY", "key"),
            ("S3_SECRET_KEY", "secret"),
            (
                "CORS_ORIGINS",
                "https://a.example.com,https://b.example.com",
            ),
        ]
        .iter()
        .chain(extra)
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
    }

    #[test]
    fn cors_origins_are_split_on_commas_and_defaults_apply() {
        let settings: Settings = envy::from_iter(vars(&[])).expect("settings should parse");

        assert_eq!(
            settings.cors_origins,
            vec!["https://a.example.com", "https://b.example.com"]
        );
        assert_eq!(settings.app_host, "127.0.0.1");
        assert_eq!(settings.app_port, 8001);
        assert!(settings.app_env == AppEnvironment::Production);
    }

    #[test]
    fn missing_secret_is_an_error() {
        let without_jwt = vars(&[]).into_iter().filter(|(k, _)| k != "JWT_SECRET");

        assert!(envy::from_iter::<_, Settings>(without_jwt).is_err());
    }

    #[test]
    fn email_settings_are_optional() {
        let settings: Settings = envy::from_iter(vars(&[])).expect("settings should parse");

        assert!(settings.resend_api_key.is_none());
        assert_eq!(
            settings.email_from,
            "Derbe <notifications@notify.derbe.app>"
        );
        assert_eq!(settings.resend_base_url, "https://api.resend.com");
    }

    #[test]
    fn app_base_url_is_required() {
        let without = vars(&[]).into_iter().filter(|(k, _)| k != "APP_BASE_URL");

        assert!(envy::from_iter::<_, Settings>(without).is_err());
    }

    #[test]
    fn the_assistant_is_off_without_a_key() {
        let settings: Settings = envy::from_iter(vars(&[])).expect("settings should parse");
        assert!(AgentSettings::new(settings.anthropic_api_key, settings.anthropic_model).is_none());

        let blank = SecretBox::new(Box::new("  ".to_owned()));
        assert!(AgentSettings::new(Some(blank), String::new()).is_none());
    }

    #[test]
    fn the_assistant_model_has_a_default() {
        let settings: Settings =
            envy::from_iter(vars(&[("ANTHROPIC_API_KEY", "key")])).expect("settings should parse");
        let agent = AgentSettings::new(settings.anthropic_api_key, settings.anthropic_model)
            .expect("a key turns the assistant on");
        assert_eq!(agent.model, DEFAULT_ANTHROPIC_MODEL);

        let chosen: Settings = envy::from_iter(vars(&[
            ("ANTHROPIC_API_KEY", "key"),
            ("ANTHROPIC_MODEL", "claude-haiku-5-5"),
        ]))
        .expect("settings should parse");
        let agent = AgentSettings::new(chosen.anthropic_api_key, chosen.anthropic_model)
            .expect("a key turns the assistant on");
        assert_eq!(agent.model, "claude-haiku-5-5");
    }
}
