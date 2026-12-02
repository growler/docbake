//! Tool loop of the API translator, a client of an OpenAI-compatible chat
//! completions API.
//!
//! The model changes the target text in memory only through the tools.
//! The loop ends when the model calls `finish`, or sends a response with no
//! tool calls.

use std::fmt;
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Map, Value};

use super::config::Api;
use super::task::{self, Task};

/// The paragraph after the rules in the system message.
const TOOL_RULES: &str = "Change the target text only with the tools edit_target and \
    write_target. Text in a reply does not change the target file. When the target text \
    is complete, call finish.";

/// The paragraph after the findings in the repair message.
const REPAIR_NOTE: &str = "Docbake wrote the front matter of the target text again. A line \
    number of the target file is a line of the current target text. Call read_target to \
    read it.";

/// The name of the tool that ends the loop.
const FINISH: &str = "finish";

/// The error for a response body that has no assistant message.
const MALFORMED: &str = "the server sent a malformed response";

/// The maximum number of characters of server text in an error message.
const MAX_ERROR_TEXT: usize = 500;

/// A conversation with the model about one target file.
pub(crate) struct Conversation<'a> {
    api: &'a Api,
    agent: ureq::Agent,
    /// The messages of the conversation, in order. Each assistant message
    /// is as the server sent it.
    messages: Vec<Value>,
    /// The current target text.
    target: String,
    /// The number of model responses.
    turns: u32,
}

impl<'a> Conversation<'a> {
    /// Returns a conversation with the system message and the user message
    /// of `task`. `target` is the start target text. The agent uses the
    /// proxy of the environment.
    pub(crate) fn new(api: &'a Api, task: &Task, target: String) -> Self {
        let agent = ureq::Agent::new_with_config(agent_config(api).build());
        Self::with_agent(api, task, target, agent)
    }

    /// Returns a conversation that sends its requests with `agent`.
    fn with_agent(api: &'a Api, task: &Task, target: String, agent: ureq::Agent) -> Self {
        let rules = task.rules.trim_end_matches('\n');
        let messages = vec![
            json!({"role": "system", "content": format!("{rules}\n\n{TOOL_RULES}")}),
            json!({"role": "user", "content": task.body}),
        ];
        Self {
            api,
            agent,
            messages,
            target,
            turns: 0,
        }
    }

    /// Returns the current target text. The text is available also after
    /// an error.
    pub(crate) fn target(&self) -> &str {
        &self.target
    }

    /// Sends requests and runs the tool calls of each response until the
    /// model calls `finish` or sends a response with no tool calls.
    ///
    /// The function runs all tool calls of a response, also the calls after
    /// `finish`. A failed tool call gives an error result to the model, and
    /// the loop continues.
    ///
    /// Errors: the number of responses reaches `max-turns` before the loop
    /// ends, a request fails, the server sends a status other than 2xx, or
    /// the response has no assistant message.
    pub(crate) fn run(&mut self) -> Result<()> {
        loop {
            if self.turns >= self.api.max_turns {
                bail!("the translator reached max-turns ({})", self.api.max_turns);
            }
            let message = self.request()?;
            self.turns += 1;
            let calls = match message.get("tool_calls") {
                Some(Value::Array(calls)) => calls.clone(),
                _ => Vec::new(),
            };
            self.messages.push(message);
            if calls.is_empty() {
                return Ok(());
            }
            let mut finished = false;
            for call in &calls {
                let name = call["function"]["name"].as_str().unwrap_or_default();
                finished |= name == FINISH;
                let content = self
                    .call_tool(name, &call["function"]["arguments"])
                    .unwrap_or_else(|reason| format!("error: {reason}"));
                self.messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call.get("id").cloned().unwrap_or(Value::Null),
                    "content": content,
                }));
            }
            if finished {
                return Ok(());
            }
        }
    }

    /// Replaces the target text with `target`, sends the findings as a new
    /// user message, and continues the loop. The turns of `run` count
    /// against `max-turns`.
    ///
    /// Errors: each error of `run`.
    pub(crate) fn repair<F: fmt::Display>(&mut self, target: String, findings: &[F]) -> Result<()> {
        self.target = target;
        let findings = task::repair_message(findings);
        let content = format!("{}\n\n{REPAIR_NOTE}", findings.trim_end_matches('\n'));
        self.messages
            .push(json!({"role": "user", "content": content}));
        self.run()
    }

    /// Sends the conversation and returns the assistant message of the
    /// response as received.
    ///
    /// Errors: a transport error, a status other than 2xx, a body that is
    /// not JSON, or a body with no message object in `choices[0]`.
    fn request(&self) -> Result<Value> {
        let url = format!(
            "{}/chat/completions",
            self.api.endpoint.trim_end_matches('/')
        );
        let mut body = json!({
            "model": self.api.model,
            "messages": self.messages,
            "tools": tool_definitions(),
            "tool_choice": "auto",
        });
        if let Some(temperature) = self.api.temperature {
            body["temperature"] = json!(temperature);
        }
        let mut request = self.agent.post(&url);
        if let Some(key) = self.api.api_key.as_deref().filter(|key| !key.is_empty()) {
            request = request.header("Authorization", format!("Bearer {key}"));
        }
        for (name, value) in &self.api.headers {
            request = request.header(name, value);
        }
        let response = request
            .send_json(&body)
            .map_err(|err| self.transport_error(err))?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            bail!(
                "HTTP {status}: the server sent a redirect, and docbake does not follow \
                 redirects. Set `endpoint` to the final URL."
            );
        }
        if !(200..300).contains(&status) {
            let text = response.into_body().read_to_string().unwrap_or_default();
            bail!("{}", self.http_error(status, &text));
        }
        let text = response
            .into_body()
            .read_to_string()
            .map_err(|err| self.transport_error(err))?;
        let response: Value = serde_json::from_str(&text).map_err(|_| anyhow!(MALFORMED))?;
        match response["choices"].get(0).map(|choice| &choice["message"]) {
            Some(message @ Value::Object(_)) => Ok(message.clone()),
            _ => bail!(MALFORMED),
        }
    }

    /// Returns the error message for a response with the status `status`
    /// and the body `body`: `error.message` of a JSON body, or the trimmed
    /// body. The server text is redacted and cut to 500 characters.
    fn http_error(&self, status: u16, body: &str) -> String {
        let text = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|json| json["error"]["message"].as_str().map(str::to_string))
            .unwrap_or_else(|| body.trim().to_string());
        // Redact before the cut, so that the cut leaves no part of a value.
        let text = self.redact(&text);
        let text = match text.char_indices().nth(MAX_ERROR_TEXT) {
            Some((end, _)) => &text[..end],
            None => &text,
        };
        if text.is_empty() {
            format!("HTTP {status}")
        } else {
            format!("HTTP {status}: {text}")
        }
    }

    /// Returns the error for a failed request. A timeout and an endpoint
    /// that is not a valid URL give a fixed text. Each other error gives
    /// its redacted text.
    fn transport_error(&self, err: ureq::Error) -> anyhow::Error {
        match err {
            ureq::Error::Timeout(_) => {
                anyhow!("the request timed out after {} s", self.api.timeout)
            }
            ureq::Error::BadUri(_) => anyhow!("`endpoint` is not a valid URL"),
            other => anyhow!("{}", self.redact(&other.to_string())),
        }
    }

    /// Returns `text` with each occurrence of the API key and of each item
    /// of `substituted` replaced with `***`. Empty values are skipped.
    /// Occurrences can overlap. Each run of text that occurrences cover
    /// gives one `***`.
    fn redact(&self, text: &str) -> String {
        let values: Vec<&str> = self
            .api
            .substituted
            .iter()
            .map(String::as_str)
            .chain(self.api.api_key.as_deref())
            .filter(|value| !value.is_empty())
            .collect();
        // `secret[i]` is true when byte `i` is in an occurrence.
        let mut secret = vec![false; text.len()];
        for (start, _) in text.char_indices() {
            for value in &values {
                if text[start..].starts_with(value) {
                    secret[start..start + value.len()].fill(true);
                }
            }
        }
        let mut out = String::new();
        for (index, ch) in text.char_indices() {
            if !secret[index] {
                out.push(ch);
            } else if index == 0 || !secret[index - 1] {
                out.push_str("***");
            }
        }
        out
    }

    /// Runs the tool `name` with `arguments` and returns its output, or the
    /// reason of the failure. `read_target` and `finish` do not read
    /// `arguments`.
    fn call_tool(&mut self, name: &str, arguments: &Value) -> Result<String, String> {
        match name {
            FINISH => Ok("ok".to_string()),
            "read_target" => Ok(self.target.clone()),
            "edit_target" => {
                let arguments = parse_arguments(arguments)?;
                let old = string_argument(&arguments, "old")?;
                let new = string_argument(&arguments, "new")?;
                self.edit_target(old, new)
            }
            "write_target" => {
                let arguments = parse_arguments(arguments)?;
                self.target = string_argument(&arguments, "content")?.to_string();
                Ok("ok".to_string())
            }
            _ => Err(format!("unknown tool `{name}`")),
        }
    }

    /// Replaces the one occurrence of `old` in the target text with `new`.
    /// Overlapping occurrences count. On an error, the text does not
    /// change.
    fn edit_target(&mut self, old: &str, new: &str) -> Result<String, String> {
        if old.is_empty() {
            return Err("`old` is empty".to_string());
        }
        let Some(start) = self.target.find(old) else {
            return Err("`old` does not occur in the target text".to_string());
        };
        // `rfind` gives the start of the last occurrence, also of one that
        // overlaps the first, so a second occurrence gives another start.
        if self.target.rfind(old) != Some(start) {
            return Err(
                "`old` occurs more than one time in the target text; give more text around it"
                    .to_string(),
            );
        }
        self.target.replace_range(start..start + old.len(), new);
        Ok("ok".to_string())
    }
}

/// Returns the agent configuration for `api`: the timeout of `api` for each
/// request, no redirects, and 3xx, 4xx, and 5xx responses as `Ok`, so that
/// `request` can make the error message from the response. The agent uses
/// the proxy of the environment.
fn agent_config(api: &Api) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    // With `max_redirects(0)` the agent gives the 3xx response, never
    // `Error::TooManyRedirects`.
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(api.timeout)))
        .http_status_as_error(false)
        .max_redirects(0)
}

/// Returns the arguments of a tool call. A JSON string must contain a JSON
/// object. A JSON object is used as is.
fn parse_arguments(arguments: &Value) -> Result<Map<String, Value>, String> {
    let parsed = match arguments {
        Value::String(text) => serde_json::from_str(text).ok(),
        other => Some(other.clone()),
    };
    match parsed {
        Some(Value::Object(map)) => Ok(map),
        _ => Err("the arguments are not a JSON object".to_string()),
    }
}

/// Returns the string argument `name`.
fn string_argument<'m>(arguments: &'m Map<String, Value>, name: &str) -> Result<&'m str, String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("`{name}` is missing or is not a string"))
}

/// Returns the function definitions of the tools.
fn tool_definitions() -> Value {
    json!([
        tool(
            "read_target",
            "Returns the current target text, with all edits applied.",
            &[],
        ),
        tool(
            "edit_target",
            "Replaces `old` with `new` in the target text. `old` must occur exactly one \
             time in the target text.",
            &[
                (
                    "old",
                    "The text to replace. It must occur exactly one time."
                ),
                ("new", "The replacement text."),
            ],
        ),
        tool(
            "write_target",
            "Replaces the full target text with `content`. Use it to create the target \
             text or for a full update.",
            &[("content", "The full target text.")],
        ),
        tool(
            FINISH,
            "Ends the work on the target text. Call it when the target text is complete.",
            &[("summary", "A short summary of the work.")],
        ),
    ])
}

/// Returns the definition of a function tool with required string
/// parameters. Each parameter is a name and a description.
fn tool(name: &str, description: &str, parameters: &[(&str, &str)]) -> Value {
    let properties: Map<String, Value> = parameters
        .iter()
        .map(|(name, description)| {
            (
                name.to_string(),
                json!({"type": "string", "description": description}),
            )
        })
        .collect();
    let required: Vec<&str> = parameters.iter().map(|(name, _)| *name).collect();
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": {
                "type": "object",
                "properties": properties,
                "required": required,
            },
        },
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::thread;

    use super::*;

    /// A request that the test server received.
    struct Seen {
        path: String,
        /// Header names in lower case, with their values, in order.
        headers: Vec<(String, String)>,
        body: Value,
    }

    impl Seen {
        /// Returns the values of the header `name` (lower case).
        fn header(&self, name: &str) -> Vec<&str> {
            self.headers
                .iter()
                .filter(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
                .collect()
        }

        /// Returns the `tool_call_id` and the content of each tool message.
        fn tool_results(&self) -> Vec<(Value, String)> {
            self.body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|message| message["role"] == "tool")
                .map(|message| {
                    (
                        message["tool_call_id"].clone(),
                        message["content"].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        }

        /// Returns the last message of the request.
        fn last_message(&self) -> &Value {
            self.body["messages"].as_array().unwrap().last().unwrap()
        }
    }

    /// Returns a server on a free local port and its endpoint.
    fn server() -> (tiny_http::Server, String) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v1", server.server_addr().to_ip().unwrap());
        (server, endpoint)
    }

    /// Starts a server that sends `replies` (status and body) in order, one
    /// for each request. Returns the endpoint and the thread that gives the
    /// received requests.
    fn serve(replies: Vec<(u16, String)>) -> (String, thread::JoinHandle<Vec<Seen>>) {
        let (server, endpoint) = server();
        (endpoint, serve_with(server, replies))
    }

    /// Starts a thread that sends `replies` from `server` and gives the
    /// received requests. The thread waits at most 10 s for each request.
    fn serve_with(
        server: tiny_http::Server,
        replies: Vec<(u16, String)>,
    ) -> thread::JoinHandle<Vec<Seen>> {
        thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body) in replies {
                let Some(mut request) = server.recv_timeout(Duration::from_secs(10)).unwrap()
                else {
                    break;
                };
                let mut text = String::new();
                request.as_reader().read_to_string(&mut text).unwrap();
                seen.push(Seen {
                    path: request.url().to_string(),
                    headers: request
                        .headers()
                        .iter()
                        .map(|header| {
                            (
                                header.field.as_str().as_str().to_ascii_lowercase(),
                                header.value.as_str().to_string(),
                            )
                        })
                        .collect(),
                    body: serde_json::from_str(&text).unwrap(),
                });
                let _ = request
                    .respond(tiny_http::Response::from_string(body).with_status_code(status));
            }
            seen
        })
    }

    /// Returns the translator settings for `endpoint` with no key, no
    /// temperature, no headers, 10 turns, and a 10 s timeout.
    fn api(endpoint: &str) -> Api {
        Api {
            endpoint: endpoint.to_string(),
            model: "m-1".to_string(),
            api_key: None,
            temperature: None,
            max_turns: 10,
            timeout: 10,
            headers: BTreeMap::new(),
            substituted: Vec::new(),
        }
    }

    /// Returns a conversation with the task "RULES\n" and "BODY" and the
    /// agent of `Conversation::new`, but with no proxy.
    fn conversation<'a>(api: &'a Api, target: &str) -> Conversation<'a> {
        let agent = ureq::Agent::new_with_config(agent_config(api).proxy(None).build());
        let task = Task {
            rules: "RULES\n".to_string(),
            body: "BODY".to_string(),
        };
        Conversation::with_agent(api, &task, target.to_string(), agent)
    }

    /// Returns a 200 response with the assistant message `message`.
    fn assistant(message: Value) -> (u16, String) {
        let body = json!({"choices": [{"index": 0, "message": message, "finish_reason": "stop"}]});
        (200, body.to_string())
    }

    /// Returns a 200 response with a text reply and no tool calls.
    fn text_reply() -> (u16, String) {
        assistant(json!({"role": "assistant", "content": "done"}))
    }

    /// Returns a 200 response with the tool calls `calls`.
    fn calls(calls: Vec<Value>) -> (u16, String) {
        assistant(json!({"role": "assistant", "content": null, "tool_calls": calls}))
    }

    /// Returns a tool call with the arguments as a JSON string.
    fn call(id: &str, name: &str, arguments: Value) -> Value {
        raw_call(id, name, Value::String(arguments.to_string()))
    }

    /// Returns a tool call with `arguments` as given.
    fn raw_call(id: &str, name: &str, arguments: Value) -> Value {
        json!({"id": id, "type": "function", "function": {"name": name, "arguments": arguments}})
    }

    #[test]
    fn request_has_the_model_the_messages_the_tools_and_tool_choice_auto() {
        let (endpoint, server) = serve(vec![text_reply()]);
        let api = Api {
            temperature: Some(0.3),
            ..api(&endpoint)
        };

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].path, "/v1/chat/completions");
        let body = &seen[0].body;
        assert_eq!(body["model"], "m-1");
        assert_eq!(body["temperature"], 0.3);
        assert_eq!(body["tool_choice"], "auto");
        assert!(body.get("stream").is_none());
        assert!(body.get("parallel_tool_calls").is_none());
        let names: Vec<&str> = body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| {
                assert_eq!(tool["type"], "function");
                tool["function"]["name"].as_str().unwrap()
            })
            .collect();
        assert_eq!(
            names,
            ["read_target", "edit_target", "write_target", "finish"]
        );
        assert_eq!(
            body["messages"],
            json!([
                {
                    "role": "system",
                    "content": "RULES\n\nChange the target text only with the tools \
                        edit_target and write_target. Text in a reply does not change the \
                        target file. When the target text is complete, call finish.",
                },
                {"role": "user", "content": "BODY"},
            ])
        );
    }

    #[test]
    fn request_has_no_temperature_when_the_configuration_has_none() {
        let (endpoint, server) = serve(vec![text_reply()]);
        let api = api(&endpoint);

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert!(seen[0].body.get("temperature").is_none());
    }

    #[test]
    fn request_has_the_bearer_key_and_the_extra_headers() {
        let (endpoint, server) = serve(vec![text_reply()]);
        let api = Api {
            api_key: Some("sk-1".to_string()),
            headers: BTreeMap::from([
                ("X-Org".to_string(), "org-1".to_string()),
                ("X-Project".to_string(), "p-1".to_string()),
            ]),
            ..api(&endpoint)
        };

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen[0].header("authorization"), ["Bearer sk-1"]);
        assert_eq!(seen[0].header("x-org"), ["org-1"]);
        assert_eq!(seen[0].header("x-project"), ["p-1"]);
    }

    #[test]
    fn empty_or_absent_key_sends_no_authorization_header() {
        for key in [Some(String::new()), None] {
            let (endpoint, server) = serve(vec![text_reply()]);
            let api = Api {
                api_key: key.clone(),
                ..api(&endpoint)
            };

            conversation(&api, "").run().unwrap();

            let seen = server.join().unwrap();
            assert!(seen[0].header("authorization").is_empty(), "{key:?}");
        }
    }

    #[test]
    fn slash_at_the_end_of_the_endpoint_is_removed() {
        let (endpoint, server) = serve(vec![text_reply()]);
        let api = api(&format!("{endpoint}/"));

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen[0].path, "/v1/chat/completions");
    }

    #[test]
    fn response_with_no_tool_calls_ends_the_loop() {
        let (endpoint, server) = serve(vec![text_reply()]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");

        conversation.run().unwrap();

        assert_eq!(server.join().unwrap().len(), 1);
        assert_eq!(conversation.target(), "old");
    }

    #[test]
    fn write_target_then_finish_ends_the_loop() {
        let (endpoint, server) = serve(vec![
            calls(vec![call(
                "c1",
                "write_target",
                json!({"content": "new text"}),
            )]),
            calls(vec![call("c2", "finish", json!({"summary": "done"}))]),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");

        conversation.run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[1].tool_results(), [(json!("c1"), "ok".to_string())]);
        assert_eq!(conversation.target(), "new text");
    }

    #[test]
    fn edit_target_replaces_the_one_occurrence() {
        let (endpoint, server) = serve(vec![
            calls(vec![call(
                "c1",
                "edit_target",
                json!({"old": "world", "new": "there"}),
            )]),
            text_reply(),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "Hello world, hello");

        conversation.run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen[1].tool_results(), [(json!("c1"), "ok".to_string())]);
        assert_eq!(conversation.target(), "Hello there, hello");
    }

    #[test]
    fn edit_target_errors_leave_the_text_unchanged() {
        let (endpoint, server) = serve(vec![
            calls(vec![
                call("c1", "edit_target", json!({"old": "", "new": "x"})),
                call("c2", "edit_target", json!({"old": "b", "new": "x"})),
                call("c3", "edit_target", json!({"old": "aa", "new": "x"})),
            ]),
            text_reply(),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "aaa");

        conversation.run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(
            seen[1].tool_results(),
            [
                (json!("c1"), "error: `old` is empty".to_string()),
                (
                    json!("c2"),
                    "error: `old` does not occur in the target text".to_string()
                ),
                (
                    json!("c3"),
                    "error: `old` occurs more than one time in the target text; give more \
                     text around it"
                        .to_string()
                ),
            ]
        );
        assert_eq!(conversation.target(), "aaa");
    }

    #[test]
    fn read_target_gives_the_text_after_an_edit_in_the_same_response() {
        let (endpoint, server) = serve(vec![
            calls(vec![
                call("c1", "edit_target", json!({"old": "one", "new": "two"})),
                call("c2", "read_target", json!({})),
            ]),
            text_reply(),
        ]);
        let api = api(&endpoint);

        conversation(&api, "step one").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(
            seen[1].tool_results()[1],
            (json!("c2"), "step two".to_string())
        );
    }

    #[test]
    fn bad_arguments_give_error_results_and_the_loop_continues() {
        let (endpoint, server) = serve(vec![
            calls(vec![
                raw_call("c1", "write_target", json!("{not json")),
                raw_call("c2", "write_target", json!("[\"a\"]")),
                raw_call("c3", "write_target", json!(5)),
                raw_call("c4", "write_target", json!({"content": "from object"})),
                call("c5", "edit_target", json!({"old": "from"})),
                call("c6", "edit_target", json!({"old": 1, "new": "x"})),
                call("c7", "write_target", json!({})),
                call("c8", "delete_target", json!({})),
            ]),
            text_reply(),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");

        conversation.run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        let results = seen[1].tool_results();
        assert_eq!(results.len(), 8);
        for (index, (id, content)) in results.iter().enumerate() {
            assert_eq!(*id, json!(format!("c{}", index + 1)));
            if index == 3 {
                assert_eq!(content, "ok");
            } else {
                assert!(content.starts_with("error: "), "{content}");
            }
        }
        assert_eq!(conversation.target(), "from object");
    }

    #[test]
    fn calls_after_finish_in_the_same_response_run() {
        let (endpoint, server) = serve(vec![calls(vec![
            raw_call("c1", "finish", json!("not json")),
            call("c2", "write_target", json!({"content": "after"})),
        ])]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");

        conversation.run().unwrap();

        assert_eq!(server.join().unwrap().len(), 1);
        assert_eq!(conversation.target(), "after");
    }

    #[test]
    fn unknown_tool_with_bad_arguments_reports_the_unknown_tool() {
        let (endpoint, server) = serve(vec![
            calls(vec![raw_call("c1", "delete_target", json!("{not json"))]),
            text_reply(),
        ]);
        let api = api(&endpoint);

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(
            seen[1].tool_results(),
            [(
                json!("c1"),
                "error: unknown tool `delete_target`".to_string()
            )]
        );
    }

    #[test]
    fn read_target_and_finish_do_not_read_the_arguments() {
        let (endpoint, server) = serve(vec![
            calls(vec![
                raw_call("c1", "read_target", json!("")),
                raw_call("c2", "write_target", json!("")),
            ]),
            calls(vec![raw_call("c3", "finish", json!(""))]),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");

        conversation.run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            seen[1].tool_results(),
            [
                (json!("c1"), "old".to_string()),
                (
                    json!("c2"),
                    "error: the arguments are not a JSON object".to_string()
                ),
            ]
        );
        assert_eq!(
            conversation.messages.last().unwrap(),
            &json!({"role": "tool", "tool_call_id": "c3", "content": "ok"})
        );
        assert_eq!(conversation.target(), "old");
    }

    #[test]
    fn finish_and_the_calls_after_it_get_tool_messages_before_the_repair() {
        let (endpoint, server) = serve(vec![
            calls(vec![
                call("c1", "finish", json!({"summary": "done"})),
                call("c2", "read_target", json!({})),
            ]),
            text_reply(),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "old");
        conversation.run().unwrap();

        conversation
            .repair("new".to_string(), &["problem"])
            .unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
        let roles: Vec<&str> = seen[1].body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["role"].as_str().unwrap())
            .collect();
        assert_eq!(
            roles,
            ["system", "user", "assistant", "tool", "tool", "user"]
        );
        assert_eq!(
            seen[1].tool_results(),
            [
                (json!("c1"), "ok".to_string()),
                (json!("c2"), "old".to_string()),
            ]
        );
    }

    #[test]
    fn loop_stops_with_an_error_at_max_turns() {
        let read = || calls(vec![call("c", "read_target", json!({}))]);
        let (endpoint, server) = serve(vec![read(), read(), read()]);
        let api = Api {
            max_turns: 3,
            ..api(&endpoint)
        };
        let mut conversation = conversation(&api, "kept");

        let err = conversation.run().unwrap_err();

        assert_eq!(err.to_string(), "the translator reached max-turns (3)");
        assert_eq!(server.join().unwrap().len(), 3);
        assert_eq!(conversation.target(), "kept");
    }

    #[test]
    fn finish_on_the_last_turn_succeeds() {
        let (endpoint, server) = serve(vec![
            calls(vec![call("c1", "read_target", json!({}))]),
            calls(vec![call("c2", "finish", json!({}))]),
        ]);
        let api = Api {
            max_turns: 2,
            ..api(&endpoint)
        };

        conversation(&api, "").run().unwrap();

        assert_eq!(server.join().unwrap().len(), 2);
    }

    #[test]
    fn max_turns_zero_fails_with_no_request() {
        let (endpoint, server) = serve(Vec::new());
        let api = Api {
            max_turns: 0,
            ..api(&endpoint)
        };

        let task = Task {
            rules: String::new(),
            body: String::new(),
        };

        let err = Conversation::new(&api, &task, String::new())
            .run()
            .unwrap_err();

        assert_eq!(err.to_string(), "the translator reached max-turns (0)");
        assert!(server.join().unwrap().is_empty());
    }

    #[test]
    fn assistant_message_goes_back_to_the_server_as_received() {
        let message = json!({
            "role": "assistant",
            "content": null,
            "reasoning_content": "think",
            "provider": {"x": 1},
            "tool_calls": [call("c1", "read_target", json!({}))],
        });
        let (endpoint, server) = serve(vec![assistant(message.clone()), text_reply()]);
        let api = api(&endpoint);

        conversation(&api, "").run().unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen[1].body["messages"][2], message);
    }

    #[test]
    fn repair_continues_the_conversation_with_the_findings() {
        let (endpoint, server) = serve(vec![
            text_reply(),
            calls(vec![call("c1", "read_target", json!({}))]),
            text_reply(),
        ]);
        let api = api(&endpoint);
        let mut conversation = conversation(&api, "first");
        conversation.run().unwrap();

        conversation
            .repair("---\nfront\n---\nrebuilt".to_string(), &["line 4: problem"])
            .unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 3);
        let messages = seen[1].body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[2]["content"], "done");
        assert_eq!(
            messages[3],
            json!({
                "role": "user",
                "content": "The checks found these problems:\n\n1. line 4: problem\n\n\
                    Fix only these problems. Do not change other text.\n\n\
                    Docbake wrote the front matter of the target text again. A line number \
                    of the target file is a line of the current target text. Call \
                    read_target to read it.",
            })
        );
        assert_eq!(
            seen[2].last_message()["content"],
            "---\nfront\n---\nrebuilt"
        );
    }

    #[test]
    fn repair_shares_the_turn_counter() {
        let (endpoint, server) = serve(vec![
            text_reply(),
            calls(vec![call("c1", "read_target", json!({}))]),
        ]);
        let api = Api {
            max_turns: 2,
            ..api(&endpoint)
        };
        let mut conversation = conversation(&api, "");
        conversation.run().unwrap();

        let err = conversation
            .repair("text".to_string(), &["problem"])
            .unwrap_err();

        assert_eq!(err.to_string(), "the translator reached max-turns (2)");
        assert_eq!(server.join().unwrap().len(), 2);
    }

    /// Returns the error of a run against a server that sends `reply`.
    fn error_for(api: impl FnOnce(&str) -> Api, reply: (u16, String)) -> String {
        let (endpoint, server) = serve(vec![reply]);
        let api = api(&endpoint);

        let err = conversation(&api, "").run().unwrap_err();

        server.join().unwrap();
        err.to_string()
    }

    #[test]
    fn http_error_gives_the_status_and_the_error_message() {
        let body = json!({"error": {"message": "Invalid API key", "type": "auth"}});

        let message = error_for(api, (401, body.to_string()));

        assert_eq!(message, "HTTP 401: Invalid API key");
    }

    #[test]
    fn http_error_text_has_no_api_key_and_keeps_a_literal_header_value() {
        let api = |endpoint: &str| Api {
            api_key: Some("sk-secret".to_string()),
            headers: BTreeMap::from([("X-Org".to_string(), "org-1".to_string())]),
            ..api(endpoint)
        };

        let message = error_for(
            api,
            (500, "key sk-secret, org org-1, model m-1".to_string()),
        );

        assert_eq!(message, "HTTP 500: key ***, org org-1, model m-1");
    }

    #[test]
    fn substituted_part_of_the_endpoint_is_redacted() {
        let (server, base) = server();
        let endpoint = format!("{}/tok-1/v1", base.trim_end_matches("/v1"));
        let server = serve_with(
            server,
            vec![(404, "no route /tok-1/v1/chat/completions".to_string())],
        );
        let api = Api {
            substituted: vec!["tok-1".to_string()],
            ..api(&endpoint)
        };

        let err = conversation(&api, "").run().unwrap_err();

        let seen = server.join().unwrap();
        assert_eq!(seen[0].path, "/tok-1/v1/chat/completions");
        assert_eq!(
            err.to_string(),
            "HTTP 404: no route /***/v1/chat/completions"
        );
    }

    #[test]
    fn substituted_token_of_a_header_is_redacted() {
        let body = json!({"error": {"message": "token tok-2 is not valid"}});
        let (endpoint, server) = serve(vec![(401, body.to_string())]);
        let api = Api {
            headers: BTreeMap::from([("Authorization".to_string(), "Bearer tok-2".to_string())]),
            substituted: vec!["tok-2".to_string()],
            ..api(&endpoint)
        };

        let err = conversation(&api, "").run().unwrap_err();

        let seen = server.join().unwrap();
        assert_eq!(seen[0].header("authorization"), ["Bearer tok-2"]);
        assert_eq!(err.to_string(), "HTTP 401: token *** is not valid");
    }

    #[test]
    fn empty_api_key_keeps_the_http_error_text_intact() {
        let api = |endpoint: &str| Api {
            api_key: Some(String::new()),
            ..api(endpoint)
        };

        let message = error_for(api, (502, "Bad gateway".to_string()));

        assert_eq!(message, "HTTP 502: Bad gateway");
    }

    #[test]
    fn overlapping_secrets_give_one_mask() {
        for (key, substituted, text, want) in [
            ("abcdef", vec!["defghi"], "x abcdefghi y", "x *** y"),
            ("abab", vec![], "ababab", "***"),
            (
                "sk-secret-1",
                vec!["secret"],
                "key sk-secret-1, org secret",
                "key ***, org ***",
            ),
        ] {
            let api = Api {
                api_key: Some(key.to_string()),
                substituted: substituted.iter().map(|part| part.to_string()).collect(),
                ..api("http://127.0.0.1:1/v1")
            };

            let got = conversation(&api, "").redact(text);

            assert_eq!(got, want, "{text}");
        }
    }

    #[test]
    fn http_error_with_a_body_that_is_not_json_gives_the_trimmed_body() {
        let message = error_for(api, (502, "  Bad gateway\n".to_string()));

        assert_eq!(message, "HTTP 502: Bad gateway");
    }

    #[test]
    fn long_http_error_text_is_cut_to_500_characters() {
        let message = error_for(api, (500, "é".repeat(600)));

        assert_eq!(message, format!("HTTP 500: {}", "é".repeat(500)));
    }

    #[test]
    fn http_error_with_an_empty_body_gives_only_the_status() {
        for body in ["", " \n", r#"{"error": {"message": ""}}"#] {
            let message = error_for(api, (503, body.to_string()));

            assert_eq!(message, "HTTP 503", "{body:?}");
        }
    }

    #[test]
    fn request_with_no_response_times_out() {
        let (server, endpoint) = server();
        let holder = thread::spawn(move || {
            let request = server.recv_timeout(Duration::from_secs(10)).unwrap();
            thread::sleep(Duration::from_secs(2));
            drop(request);
        });
        let api = Api {
            timeout: 1,
            ..api(&endpoint)
        };

        let err = conversation(&api, "").run().unwrap_err();

        assert_eq!(err.to_string(), "the request timed out after 1 s");
        holder.join().unwrap();
    }

    #[test]
    fn malformed_response_is_an_error() {
        for body in [
            "not json".to_string(),
            json!({}).to_string(),
            json!({"choices": []}).to_string(),
            json!({"choices": [{"message": "text"}]}).to_string(),
        ] {
            let message = error_for(api, (200, body.clone()));

            assert_eq!(message, MALFORMED, "{body}");
        }
    }

    #[test]
    fn redirect_is_an_error_and_is_not_followed() {
        let (first, endpoint) = server();
        let (second, second_endpoint) = server();
        let location = format!("{second_endpoint}/chat/completions");
        let holder = thread::spawn(move || {
            let request = first
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
                .unwrap();
            let header = tiny_http::Header::from_bytes("Location", location).unwrap();
            let response = tiny_http::Response::from_string("moved to the secret place")
                .with_status_code(302)
                .with_header(header);
            request.respond(response).unwrap();
        });
        let api = api(&endpoint);

        let err = conversation(&api, "").run().unwrap_err();

        holder.join().unwrap();
        assert_eq!(
            err.to_string(),
            "HTTP 302: the server sent a redirect, and docbake does not follow redirects. \
             Set `endpoint` to the final URL."
        );
        assert!(second.try_recv().unwrap().is_none());
    }

    #[test]
    fn endpoint_that_is_not_a_valid_url_gives_a_fixed_text() {
        // ureq gives `BadUri` with the URL for "/secret/v1" ("... is missing
        // scheme") and with the scheme for "ftp://".
        for endpoint in ["/secret/v1", "ftp://secret.invalid/v1"] {
            let api = api(endpoint);

            let err = conversation(&api, "").run().unwrap_err();

            assert_eq!(
                err.to_string(),
                "`endpoint` is not a valid URL",
                "{endpoint}"
            );
        }
    }

    #[test]
    fn other_transport_error_gives_its_text() {
        let api = api("http://secret host/v1");

        let err = conversation(&api, "").run().unwrap_err();

        assert_eq!(err.to_string(), "http: invalid uri character");
    }

    #[test]
    fn invalid_endpoint_error_does_not_contain_the_endpoint() {
        for endpoint in [
            "secret.invalid/v1",
            "ftp://secret.invalid/v1",
            "http://secret host/v1",
        ] {
            let api = api(endpoint);

            let err = conversation(&api, "").run().unwrap_err();

            let message = format!("{err:#}");
            assert!(!message.contains("secret"), "{endpoint}: {message}");
        }
    }
}
