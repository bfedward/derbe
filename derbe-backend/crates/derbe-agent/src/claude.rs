//! One model call through the `claude` CLI, with no tools. It knows nothing about leave:
//! the caller picks the instructions and the answer type.

use std::{process::Stdio, time::Duration};

use derbe_core::error::AppError;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, de::DeserializeOwned};
use tokio::{io::AsyncWriteExt, process::Command};

const BINARY: &str = "claude";
const MODEL: &str = "sonnet";
/// Below the proxy's 60 seconds, so a slow call ends with our error and not a gateway one.
const TIMEOUT: Duration = Duration::from_secs(45);
/// The only variables the CLI receives. Database, JWT and storage secrets stay out.
/// It signs in with a Claude subscription: the local login, or the token from
/// `claude setup-token`. An API key is left out on purpose, so no call is billed per token.
const FORWARDED_ENV: [&str; 4] = ["PATH", "HOME", "USER", "CLAUDE_CODE_OAUTH_TOKEN"];
/// No telemetry, error reports or self update.
const QUIET_CLI_ENV: (&str, &str) = ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");

#[derive(Deserialize)]
struct CliOutput<T> {
    is_error: bool,
    structured_output: Option<T>,
    #[serde(default)]
    total_cost_usd: f64,
    #[serde(default)]
    usage: CliUsage,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CliUsage {
    input_tokens: i64,
    cache_creation_input_tokens: i64,
    cache_read_input_tokens: i64,
    output_tokens: i64,
}

/// What one call used. The cost is the CLI's own estimate at list price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelUsage {
    /// Includes the tokens written to and read from the prompt cache.
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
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
    let schema = answer_schema::<T>();
    let stdout = tokio::time::timeout(TIMEOUT, run(system_prompt, &schema, prompt))
        .await
        .map_err(|_| unavailable("the model call timed out"))??;
    parse(&stdout)
}

/// Derived from the Rust type, so the two cannot drift apart. Draft 7 with everything
/// inlined is the plainest form for the CLI to read.
fn answer_schema<T: JsonSchema>() -> String {
    SchemaSettings::draft07()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
        .to_string()
}

async fn run(system_prompt: &str, schema: &str, prompt: &str) -> Result<Vec<u8>, AppError> {
    let forwarded = FORWARDED_ENV
        .iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (*name, value)));

    let mut child = Command::new(BINARY)
        .arg("--print")
        .args(["--output-format", "json"])
        .args(["--model", MODEL])
        .args(["--system-prompt", system_prompt])
        .args(["--json-schema", schema])
        // No built-in tools, MCP servers, user or project settings, or saved session.
        .args(["--tools", ""])
        .arg("--strict-mcp-config")
        .args(["--setting-sources", ""])
        .arg("--no-session-persistence")
        .env_clear()
        .envs(forwarded)
        .env(QUIET_CLI_ENV.0, QUIET_CLI_ENV.1)
        // Outside the repository, so no project instructions are picked up.
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // A timed out or abandoned request must not leave the process running.
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| unavailable(&format!("could not start the CLI: {error}")))?;

    // The prompt goes through stdin so employee data never shows in the process list.
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| unavailable("the CLI has no stdin"))?;
    stdin
        .write_all(prompt.as_bytes())
        .await
        .map_err(|error| unavailable(&format!("could not send the prompt: {error}")))?;
    drop(stdin);

    let output = child
        .wait_with_output()
        .await
        .map_err(|error| unavailable(&format!("the CLI did not finish: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(unavailable(&format!(
            "the CLI exited with {}: {stderr}",
            output.status
        )));
    }
    Ok(output.stdout)
}

fn parse<T: DeserializeOwned>(stdout: &[u8]) -> Result<ModelReply<T>, AppError> {
    let output: CliOutput<T> = serde_json::from_slice(stdout)
        .map_err(|error| unavailable(&format!("unreadable CLI output: {error}")))?;
    let answer = output
        .structured_output
        .filter(|_| !output.is_error)
        .ok_or_else(|| unavailable("the model returned no answer"))?;
    let usage = ModelUsage {
        input_tokens: output.usage.input_tokens
            + output.usage.cache_creation_input_tokens
            + output.usage.cache_read_input_tokens,
        output_tokens: output.usage.output_tokens,
        cost_usd: output.total_cost_usd,
    };
    Ok(ModelReply { answer, usage })
}

/// Logs the real cause; the user only learns that the assistant is unavailable.
fn unavailable(cause: &str) -> AppError {
    tracing::error!(cause, "assistant model call failed");
    AppError::AgentUnavailable
}

#[cfg(test)]
mod tests {
    use super::{FORWARDED_ENV, ModelUsage, parse};
    use crate::dto::AgentChatResponse;

    #[test]
    fn reads_the_structured_answer() {
        let stdout =
            br#"{"is_error":false,"structured_output":{"reply":"Which dates?","proposal":null}}"#;
        let reply = parse::<AgentChatResponse>(stdout).unwrap();
        assert_eq!(reply.answer.reply, "Which dates?");
    }

    #[test]
    fn counts_cached_tokens_as_input() {
        let stdout = br#"{"is_error":false,"total_cost_usd":0.5,
            "usage":{"input_tokens":2,"cache_creation_input_tokens":30,
                     "cache_read_input_tokens":400,"output_tokens":7},
            "structured_output":{"reply":"Hi","proposal":null}}"#;
        let usage = parse::<AgentChatResponse>(stdout).unwrap().usage;
        let expected = ModelUsage {
            input_tokens: 432,
            output_tokens: 7,
            cost_usd: 0.5,
        };
        assert_eq!(usage, expected);
    }

    #[test]
    fn never_hands_an_api_key_to_the_cli() {
        assert!(
            FORWARDED_ENV
                .iter()
                .all(|name| !name.starts_with("ANTHROPIC_"))
        );
    }

    #[test]
    fn rejects_a_failed_call() {
        let stdout = br#"{"is_error":true,"structured_output":null}"#;
        assert!(parse::<AgentChatResponse>(stdout).is_err());
    }
}
