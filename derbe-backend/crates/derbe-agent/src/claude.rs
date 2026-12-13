//! Calls to the Claude API. It knows nothing about leave: the caller picks the instructions
//! and the tools, runs the tools itself, and says which tool hands over the result.
//!
//! The model answers in plain text. A structured result, such as a proposal, comes through
//! a final tool, so free text is never escaped inside JSON, where the model can slip and
//! leak the rest of the object into the string.
//!
//! It uses an API key from the Claude Console, under Anthropic's Commercial Terms, so every
//! call is billed to Derbe's own account. Never a Claude subscription login: a subscription
//! may not answer requests on behalf of other people.

use std::{marker::PhantomData, ops::AddAssign, sync::LazyLock, time::Duration};

use derbe_core::{configuration::AgentSettings, error::AppError};
use schemars::{JsonSchema, generate::SchemaSettings};
use secrecy::ExposeSecret;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
/// Room for the longest reply the app accepts back (2,000 characters) and a proposal.
const MAX_TOKENS: u32 = 2_048;
/// Requests per message. The last one may not call tools, so it can't propose either:
/// four leaves room for two lookups and then a proposal.
const MAX_ROUNDS: usize = 4;
/// For the whole conversation with the model, tool calls included. Below the proxy's 60
/// seconds, so a slow answer ends with our error and not a gateway one.
const TIMEOUT: Duration = Duration::from_secs(45);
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

/// A function the model may ask for while answering.
pub struct Tool {
    name: &'static str,
    description: &'static str,
    input_schema: Value,
}

impl Tool {
    /// The arguments are described by `I`, so the schema and the code that reads them agree.
    pub fn new<I: JsonSchema>(name: &'static str, description: &'static str) -> Self {
        Self {
            name,
            description,
            input_schema: schema_for::<I>(),
        }
    }

    fn definition(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "input_schema": self.input_schema,
            // The API checks every call's input against the schema.
            "strict": true,
        })
    }
}

/// A tool the model calls to hand over its result, not to ask for data. The loop runs
/// nothing for it: it reads the input as `P` and ends the conversation.
pub struct FinalTool<P> {
    tool: Tool,
    input: PhantomData<fn() -> P>,
}

impl<P: JsonSchema> FinalTool<P> {
    pub fn new(name: &'static str, description: &'static str) -> Self {
        Self {
            tool: Tool::new::<P>(name, description),
            input: PhantomData,
        }
    }
}

#[derive(Deserialize)]
struct ApiTurn {
    /// Kept as JSON: a turn that calls tools is sent back to the API exactly as it came.
    content: Vec<Value>,
    stop_reason: Option<String>,
    #[serde(default)]
    usage: ApiUsage,
}

#[derive(Deserialize)]
struct ToolCall {
    id: String,
    name: String,
    input: Value,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ApiUsage {
    input_tokens: i64,
    cache_creation_input_tokens: i64,
    cache_read_input_tokens: i64,
    output_tokens: i64,
}

/// What one message used, over all its requests. The cost is on the Console's usage page.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ModelUsage {
    /// Includes the tokens written to and read from the prompt cache.
    pub input_tokens: i64,
    pub output_tokens: i64,
}

impl From<&ApiUsage> for ModelUsage {
    fn from(usage: &ApiUsage) -> Self {
        Self {
            input_tokens: usage.input_tokens
                + usage.cache_creation_input_tokens
                + usage.cache_read_input_tokens,
            output_tokens: usage.output_tokens,
        }
    }
}

impl AddAssign for ModelUsage {
    fn add_assign(&mut self, other: Self) {
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
    }
}

pub struct ModelReply<P> {
    /// The model's words for the user. Empty only when it handed over a result without any.
    pub text: String,
    /// The final tool's input, if the model called it.
    pub result: Option<P>,
    pub usage: ModelUsage,
}

/// Runs the tools the model asks for. A trait rather than a closure: its future is
/// declared `Send`, which axum needs from a handler and the compiler can't always work
/// out through an async closure.
pub trait ToolRunner: Sync {
    /// The result, or a short reason the model can act on.
    fn run(&self, name: &str, input: Value) -> impl Future<Output = Result<Value, String>> + Send;
}

/// Where requests go: the API, or recorded answers in the tests.
trait Transport: Send {
    fn send(&mut self, body: &Value) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
}

struct Api<'a> {
    key: &'a str,
}

impl Transport for Api<'_> {
    async fn send(&mut self, body: &Value) -> Result<Vec<u8>, AppError> {
        post(self.key, body).await
    }
}

/// What stays the same in every request of one conversation.
struct Request<'a> {
    model: &'a str,
    system_prompt: &'a str,
    tools: Vec<Value>,
    final_tool: &'a str,
}

impl Request<'_> {
    fn body(&self, messages: &[Value], must_answer: bool) -> Value {
        let mut body = json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "system": self.system_prompt,
            "messages": messages,
        });
        if !self.tools.is_empty() {
            body["tools"] = Value::Array(self.tools.clone());
            // The last request may not call tools, so every conversation ends in an answer.
            let choice = if must_answer { "none" } else { "auto" };
            body["tool_choice"] = json!({ "type": choice });
        }
        body
    }
}

/// Asks the model to answer `prompt`. It may first call `tools`, which `runner` runs, and
/// may hand over a result through `final_tool`.
pub async fn ask<P: DeserializeOwned>(
    settings: &AgentSettings,
    system_prompt: &str,
    messages: Vec<Value>,
    tools: &[Tool],
    final_tool: &FinalTool<P>,
    runner: &impl ToolRunner,
) -> Result<ModelReply<P>, AppError> {
    let request = Request {
        model: &settings.model,
        system_prompt,
        tools: tools
            .iter()
            .chain([&final_tool.tool])
            .map(Tool::definition)
            .collect(),
        final_tool: final_tool.tool.name,
    };
    let mut api = Api {
        key: settings.api_key.expose_secret(),
    };
    tokio::time::timeout(TIMEOUT, converse(&request, messages, &mut api, runner))
        .await
        .map_err(|_| unavailable("the model call timed out"))?
}

/// Sends requests until the model answers or hands over a result, running the tools it
/// asks for in between.
async fn converse<P: DeserializeOwned>(
    request: &Request<'_>,
    mut messages: Vec<Value>,
    transport: &mut impl Transport,
    runner: &impl ToolRunner,
) -> Result<ModelReply<P>, AppError> {
    let mut usage = ModelUsage::default();
    for round in 1..=MAX_ROUNDS {
        let turn = read(
            &transport
                .send(&request.body(&messages, round == MAX_ROUNDS))
                .await?,
        )?;
        usage += ModelUsage::from(&turn.usage);
        match turn.stop_reason.as_deref() {
            Some("end_turn") => return finish(&turn.content, None, usage),
            Some("tool_use") => {}
            // Cut off at max_tokens, or a refusal: the answer may be incomplete.
            other => {
                let reason = other.unwrap_or_default();
                return Err(unavailable(&format!("the model stopped early: {reason}")));
            }
        }

        let calls = tool_calls(&turn.content);
        if let Some(call) = calls.iter().find(|call| call.name == request.final_tool) {
            let result = serde_json::from_value(call.input.clone()).map_err(|error| {
                unavailable(&format!(
                    "the {} input is not in its schema: {error}",
                    call.name
                ))
            })?;
            return finish(&turn.content, Some(result), usage);
        }
        if calls.is_empty() {
            return Err(unavailable("the model asked for a tool but named none"));
        }

        let mut results = Vec::new();
        for call in calls {
            let (content, is_error) = match runner.run(&call.name, call.input).await {
                Ok(value) => (value.to_string(), false),
                Err(reason) => (reason, true),
            };
            results.push(json!({
                "type": "tool_result",
                "tool_use_id": call.id,
                "content": content,
                "is_error": is_error,
            }));
        }
        // The results must come right after the turn that asked for them.
        messages.push(json!({ "role": "assistant", "content": turn.content }));
        messages.push(json!({ "role": "user", "content": results }));
    }
    Err(unavailable("the model kept asking for tools"))
}

fn finish<P>(
    content: &[Value],
    result: Option<P>,
    usage: ModelUsage,
) -> Result<ModelReply<P>, AppError> {
    let text = text_of(content);
    if text.is_empty() && result.is_none() {
        return Err(unavailable("the model returned no text"));
    }
    Ok(ModelReply {
        text,
        result,
        usage,
    })
}

/// All the text of a turn, in order.
fn text_of(content: &[Value]) -> String {
    content
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

async fn post(api_key: &str, body: &Value) -> Result<Vec<u8>, AppError> {
    let response = CLIENT
        .post(API_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", API_VERSION)
        .json(body)
        .send()
        .await
        .map_err(|error| unavailable(&format!("the API call failed: {error}")))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| unavailable(&format!("the API answer was cut off: {error}")))?;
    if !status.is_success() {
        // The API's error says what was wrong, for example with a schema. It never
        // contains the key.
        let detail = String::from_utf8_lossy(&bytes);
        return Err(unavailable(&format!("the API answered {status}: {detail}")));
    }
    Ok(bytes.to_vec())
}

fn read(body: &[u8]) -> Result<ApiTurn, AppError> {
    serde_json::from_slice(body)
        .map_err(|error| unavailable(&format!("unreadable API answer: {error}")))
}

fn tool_calls(content: &[Value]) -> Vec<ToolCall> {
    content
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .filter_map(|block| serde_json::from_value(block.clone()).ok())
        .collect()
}

/// Derived from the Rust type, so the two can't drift apart, then fitted to what the API
/// accepts.
fn schema_for<T: JsonSchema>() -> Value {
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
    use std::collections::VecDeque;

    use derbe_core::error::AppError;
    use serde_json::{Value, json};

    use super::{
        MAX_ROUNDS, ModelReply, ModelUsage, Request, SUPPORTED_FORMATS, ToolRunner, Transport,
        converse,
    };
    use crate::tools;

    fn body(stop_reason: &str) -> String {
        format!(
            r#"{{"content":[{{"type":"text","text":"Which dates?"}}],
            "stop_reason":"{stop_reason}",
            "usage":{{"input_tokens":2,"cache_creation_input_tokens":30,
                     "cache_read_input_tokens":400,"output_tokens":7}}}}"#
        )
    }

    const TOOL_CALL: &str = r#"{"content":[{"type":"text","text":"Let me look."},
        {"type":"tool_use","id":"toolu_1","name":"search_employees","input":{"name":"Emma"}}],
        "stop_reason":"tool_use","usage":{"input_tokens":10,"output_tokens":5}}"#;

    const PROPOSAL: &str = r#"{"content":[{"type":"text","text":"Here is the cancellation."},
        {"type":"tool_use","id":"toolu_2","name":"propose",
         "input":{"proposal":{"action":"cancel","leave_request_id":7}}}],
        "stop_reason":"tool_use","usage":{"input_tokens":3,"output_tokens":4}}"#;

    /// Recorded API answers, and everything that was sent.
    struct Recorded {
        answers: VecDeque<String>,
        sent: Vec<Value>,
    }

    impl Transport for Recorded {
        async fn send(&mut self, body: &Value) -> Result<Vec<u8>, AppError> {
            self.sent.push(body.clone());
            let next = self
                .answers
                .pop_front()
                .expect("an answer for every request");
            Ok(next.into_bytes())
        }
    }

    /// Answers the same way every time, and checks it was asked what `TOOL_CALL` asks.
    /// The final tool must never reach it.
    struct FixedTool(Result<Value, String>);

    impl ToolRunner for FixedTool {
        async fn run(&self, name: &str, input: Value) -> Result<Value, String> {
            assert_eq!(name, "search_employees");
            assert_eq!(input["name"], "Emma");
            self.0.clone()
        }
    }

    /// Runs a conversation against recorded API answers, and returns what was sent.
    async fn converse_with(
        answers: Vec<String>,
        tool: FixedTool,
    ) -> (Result<ModelReply<Value>, AppError>, Vec<Value>) {
        let mut recorded = Recorded {
            answers: answers.into(),
            sent: Vec::new(),
        };
        let request = Request {
            model: "test-model",
            system_prompt: "rules",
            tools: vec![
                json!({ "name": "search_employees" }),
                json!({ "name": "propose" }),
            ],
            final_tool: "propose",
        };
        let first = vec![json!({ "role": "user", "content": "Who is Emma?" })];
        let result = converse(&request, first, &mut recorded, &tool).await;
        (result, recorded.sent)
    }

    #[tokio::test]
    async fn answers_in_plain_text_and_counts_cached_tokens_as_input() {
        let (result, sent) = converse_with(vec![body("end_turn")], FixedTool(Ok(json!({})))).await;

        let reply = result.unwrap();
        assert_eq!(reply.text, "Which dates?");
        assert!(reply.result.is_none());
        let expected = ModelUsage {
            input_tokens: 432,
            output_tokens: 7,
        };
        assert_eq!(reply.usage, expected);
        assert_eq!(sent[0]["model"], "test-model");
        assert!(sent[0].get("output_config").is_none());
    }

    #[tokio::test]
    async fn rejects_an_answer_that_was_cut_off() {
        let (result, _) = converse_with(vec![body("max_tokens")], FixedTool(Ok(json!({})))).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn a_proposal_ends_the_conversation_without_running_anything() {
        let (result, sent) =
            converse_with(vec![PROPOSAL.to_owned()], FixedTool(Ok(json!({})))).await;

        let reply = result.unwrap();
        assert_eq!(reply.text, "Here is the cancellation.");
        assert_eq!(
            reply.result,
            Some(json!({ "proposal": { "action": "cancel", "leave_request_id": 7 } }))
        );
        assert_eq!(sent.len(), 1);
    }

    #[tokio::test]
    async fn runs_a_tool_and_sends_its_result_back() {
        let (result, sent) = converse_with(
            vec![TOOL_CALL.to_owned(), body("end_turn")],
            FixedTool(Ok(json!({ "employees": [] }))),
        )
        .await;

        let reply = result.unwrap();
        // Only the final turn's text is the reply, not "Let me look.".
        assert_eq!(reply.text, "Which dates?");
        // Both requests count: 10 + 432 in, 5 + 7 out.
        let expected = ModelUsage {
            input_tokens: 442,
            output_tokens: 12,
        };
        assert_eq!(reply.usage, expected);

        let messages = sent[1]["messages"].as_array().unwrap();
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["content"][1]["id"], "toolu_1");
        let tool_result = &messages[2]["content"][0];
        assert_eq!(tool_result["type"], "tool_result");
        assert_eq!(tool_result["tool_use_id"], "toolu_1");
        assert_eq!(tool_result["is_error"], false);
        assert_eq!(tool_result["content"], r#"{"employees":[]}"#);
    }

    #[tokio::test]
    async fn tells_the_model_when_a_tool_fails() {
        let (result, sent) = converse_with(
            vec![TOOL_CALL.to_owned(), body("end_turn")],
            FixedTool(Err("date_to is before date_from.".to_owned())),
        )
        .await;

        assert!(result.is_ok());
        let tool_result = &sent[1]["messages"][2]["content"][0];
        assert_eq!(tool_result["is_error"], true);
        assert_eq!(tool_result["content"], "date_to is before date_from.");
    }

    #[tokio::test]
    async fn the_last_request_may_not_call_tools() {
        let (result, sent) = converse_with(
            vec![TOOL_CALL.to_owned(); MAX_ROUNDS],
            FixedTool(Ok(json!({}))),
        )
        .await;

        assert!(result.is_err());
        assert_eq!(sent.len(), MAX_ROUNDS);
        assert_eq!(sent[0]["tool_choice"]["type"], "auto");
        assert_eq!(sent[MAX_ROUNDS - 1]["tool_choice"]["type"], "none");
    }

    /// Strict tool use checks inputs against these schemas, and the API refuses the whole
    /// call if one uses something it doesn't support. A tool's input must be an object.
    #[test]
    fn every_tool_schema_uses_only_what_the_api_accepts() {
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
        let definitions = tools::definitions();
        let propose = tools::propose();
        for tool in definitions.iter().chain([&propose.tool]) {
            assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
            check(&tool.input_schema, tool.name);
        }
    }
}
