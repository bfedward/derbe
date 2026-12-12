//! One call to the Claude API, with no tools. It knows nothing about leave: the caller
//! picks the instructions and the answer type.
//!
//! It uses an API key from the Claude Console, under Anthropic's Commercial Terms, so every
//! call is billed to Derbe's own account. Never a Claude subscription login: a subscription
//! may not answer requests on behalf of other people.

use std::{sync::LazyLock, time::Duration};

use derbe_core::error::AppError;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
const MODEL: &str = "claude-sonnet-5-5";
/// Room for the longest reply the app accepts back (2,000 characters) and a proposal.
const MAX_TOKENS: u32 = 2_048;
/// Below the proxy's 60 seconds, so a slow call ends with our error and not a gateway one.
const TIMEOUT: Duration = Duration::from_secs(45);
/// Missing or empty turns the assistant off.
const API_KEY_VAR: &str = "ANTHROPIC_API_KEY";
/// The string formats the API accepts in a schema. schemars adds others, such as `int32`.
const SUPPORTED_FORMATS: [&str; 10] = [
    "date-time",
    "time",
    "date",
    "duration",
    "email",
    "hostname",
    "uri",
    "ipv4",
    "ipv6",
    "uuid",
];
/// Keywords schemars may write that the API's schemas don't accept. None of our field names
/// is one of these, which matters because `fit_to_api` also walks `properties` maps.
const UNSUPPORTED_KEYWORDS: [&str; 7] = [
    "$schema",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "minLength",
    "maxLength",
];

/// One client for every call, so connections are reused.
static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

#[derive(Deserialize)]
struct ApiResponse {
    content: Vec<ContentBlock>,
    stop_reason: Option<String>,
    usage: ApiUsage,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ContentBlock {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct ApiUsage {
    input_tokens: i64,
    cache_creation_input_tokens: i64,
    cache_read_input_tokens: i64,
    output_tokens: i64,
}

/// What one call used. The cost is on the Console's usage page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelUsage {
    /// Includes the tokens written to and read from the prompt cache.
    pub input_tokens: i64,
    pub output_tokens: i64,
}

pub struct ModelReply<T> {
    pub answer: T,
    pub usage: ModelUsage,
}

/// Asks for an answer shaped like `T`.
pub async fn ask<T>(system_prompt: &str, prompt: &str) -> Result<ModelReply<T>, AppError>
where
    T: DeserializeOwned + JsonSchema,
{
    let api_key = std::env::var(API_KEY_VAR)
        .ok()
        .filter(|key| !key.is_empty())
        .ok_or_else(|| unavailable("ANTHROPIC_API_KEY is not set"))?;
    let body = json!({
        "model": MODEL,
        "max_tokens": MAX_TOKENS,
        "system": system_prompt,
        "messages": [{ "role": "user", "content": prompt }],
        "output_config": {
            "format": { "type": "json_schema", "schema": answer_schema::<T>() }
        },
    });

    let response = CLIENT
        .post(API_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", API_VERSION)
        .timeout(TIMEOUT)
        .json(&body)
        .send()
        .await
        .map_err(|error| unavailable(&format!("the API call failed: {error}")))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| unavailable(&format!("the API answer was cut off: {error}")))?;
    if !status.is_success() {
        // The API's error says what was wrong, for example with the schema. It never
        // contains the key.
        let detail = String::from_utf8_lossy(&bytes);
        return Err(unavailable(&format!("the API answered {status}: {detail}")));
    }
    parse(&bytes)
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<ModelReply<T>, AppError> {
    let response: ApiResponse = serde_json::from_slice(body)
        .map_err(|error| unavailable(&format!("unreadable API answer: {error}")))?;
    // Anything but a finished answer (cut off at max_tokens, a refusal) may not be valid.
    if response.stop_reason.as_deref() != Some("end_turn") {
        let reason = response.stop_reason.unwrap_or_default();
        return Err(unavailable(&format!("the model stopped early: {reason}")));
    }
    let text = response
        .content
        .iter()
        .find_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            ContentBlock::Other => None,
        })
        .ok_or_else(|| unavailable("the model returned no text"))?;
    let answer = serde_json::from_str(text)
        .map_err(|error| unavailable(&format!("the answer is not in the schema: {error}")))?;
    let usage = ModelUsage {
        input_tokens: response.usage.input_tokens
            + response.usage.cache_creation_input_tokens
            + response.usage.cache_read_input_tokens,
        output_tokens: response.usage.output_tokens,
    };
    Ok(ModelReply { answer, usage })
}

/// Derived from the Rust type, so the two can't drift apart, then fitted to what the API
/// accepts.
fn answer_schema<T: JsonSchema>() -> Value {
    let mut schema = SchemaSettings::draft07()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    fit_to_api(&mut schema);
    schema
}

/// `anyOf` instead of `oneOf`, closed objects, and no keywords or formats the API refuses.
fn fit_to_api(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if let Some(variants) = map.remove("oneOf") {
                map.insert("anyOf".to_owned(), variants);
            }
            let unsupported_format = map
                .get("format")
                .and_then(Value::as_str)
                .is_some_and(|format| !SUPPORTED_FORMATS.contains(&format));
            if unsupported_format {
                map.remove("format");
            }
            for keyword in UNSUPPORTED_KEYWORDS {
                map.remove(keyword);
            }
            if map.contains_key("properties") {
                map.insert("additionalProperties".to_owned(), Value::Bool(false));
            }
            map.values_mut().for_each(fit_to_api);
        }
        Value::Array(items) => items.iter_mut().for_each(fit_to_api),
        _ => {}
    }
}

/// Logs the real cause. The user only learns that the assistant is unavailable.
fn unavailable(cause: &str) -> AppError {
    tracing::error!(cause, "assistant model call failed");
    AppError::AgentUnavailable
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{ModelUsage, SUPPORTED_FORMATS, answer_schema, parse};
    use crate::dto::AgentChatResponse;

    fn body(stop_reason: &str) -> String {
        format!(
            r#"{{"content":[{{"type":"text","text":"{{\"reply\":\"Which dates?\",\"proposal\":null}}"}}],
            "stop_reason":"{stop_reason}",
            "usage":{{"input_tokens":2,"cache_creation_input_tokens":30,
                     "cache_read_input_tokens":400,"output_tokens":7}}}}"#
        )
    }

    #[test]
    fn reads_the_answer_and_counts_cached_tokens_as_input() {
        let reply = parse::<AgentChatResponse>(body("end_turn").as_bytes()).unwrap();
        assert_eq!(reply.answer.reply, "Which dates?");
        let expected = ModelUsage {
            input_tokens: 432,
            output_tokens: 7,
        };
        assert_eq!(reply.usage, expected);
    }

    #[test]
    fn rejects_an_answer_that_was_cut_off() {
        assert!(parse::<AgentChatResponse>(body("max_tokens").as_bytes()).is_err());
    }

    #[test]
    fn rejects_text_that_is_not_the_answer_shape() {
        let body = br#"{"content":[{"type":"text","text":"Sure!"}],
            "stop_reason":"end_turn","usage":{}}"#;
        assert!(parse::<AgentChatResponse>(body).is_err());
    }

    /// The API refuses the whole call if the schema uses something it doesn't support.
    #[test]
    fn the_schema_uses_only_what_the_api_accepts() {
        fn check(schema: &Value, path: &str) {
            match schema {
                Value::Object(map) => {
                    assert!(!map.contains_key("oneOf"), "oneOf at {path}");
                    if map.contains_key("properties") {
                        assert_eq!(
                            map.get("additionalProperties"),
                            Some(&Value::Bool(false)),
                            "open object at {path}"
                        );
                    }
                    if let Some(format) = map.get("format").and_then(Value::as_str) {
                        assert!(SUPPORTED_FORMATS.contains(&format), "{format} at {path}");
                    }
                    for (key, value) in map {
                        check(value, &format!("{path}/{key}"));
                    }
                }
                Value::Array(items) => {
                    for (index, item) in items.iter().enumerate() {
                        check(item, &format!("{path}/{index}"));
                    }
                }
                _ => {}
            }
        }
        check(&answer_schema::<AgentChatResponse>(), "");
    }
}
