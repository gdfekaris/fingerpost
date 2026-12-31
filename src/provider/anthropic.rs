//! The Anthropic provider: the Messages API over HTTPS.
//!
//! The API key is held here and goes nowhere but the `x-api-key` header. It
//! is never put in an error message, a note, or `Debug` output.

use super::{Provider, ProviderError, Request};
use serde_json::{Value, json};
use std::fmt;
use std::time::Duration;

/// The default model: the current small model, as listed in the Claude docs
/// on 2026-12-30.
pub const DEFAULT_MODEL: &str = "claude-haiku-5-5";

pub const API_KEY_VARIABLE: &str = "ANTHROPIC_API_KEY";
pub const MODEL_VARIABLE: &str = "FINGERPOST_MODEL";

const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const RETRY_WAIT: Duration = Duration::from_secs(2);

pub struct Anthropic {
    agent: ureq::Agent,
    api_key: String,
    model: String,
    base_url: String,
    retry_wait: Duration,
}

impl fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Anthropic")
            .field("api_key", &"<hidden>")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Anthropic {
    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        let agent = ureq::Agent::config_builder()
            // Error statuses come back as responses, so the body can be read.
            .http_status_as_error(false)
            .timeout_global(Some(REQUEST_TIMEOUT))
            .build()
            .into();
        Self {
            agent,
            api_key: api_key.into(),
            model: model.into(),
            base_url: DEFAULT_BASE_URL.to_string(),
            retry_wait: RETRY_WAIT,
        }
    }

    /// Sends requests to another host. Tests use this to stay off the network.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    pub fn with_retry_wait(mut self, wait: Duration) -> Self {
        self.retry_wait = wait;
        self
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    fn send(&self, body: &str) -> Result<String, Failure> {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let mut response = self
            .agent
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .send(body)
            .map_err(|error| Failure {
                retry: true,
                message: format!("network error: {error}"),
            })?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| Failure {
                retry: true,
                message: format!("network error while reading the reply: {error}"),
            })?;
        read_reply(status, &text)
    }
}

impl Provider for Anthropic {
    fn name(&self) -> &str {
        "anthropic"
    }

    fn notes(&self) -> Vec<String> {
        vec![
            "No sampling parameter is sent: the Messages API rejects temperature, top_p, and top_k, so output is not forced to be deterministic.".to_string(),
            "Thinking is disabled, so that the token limits apply to the reply alone.".to_string(),
        ]
    }

    /// One retry, after a short wait, on a network error, a rate-limit
    /// response, or a server error.
    fn complete(&mut self, request: &Request) -> Result<String, ProviderError> {
        let body = build_body(&self.model, request).to_string();
        match self.send(&body) {
            Ok(reply) => Ok(reply),
            Err(first) if first.retry => {
                std::thread::sleep(self.retry_wait);
                self.send(&body).map_err(|second| {
                    ProviderError::new(format!("{} (after one retry)", second.message))
                })
            }
            Err(first) => Err(ProviderError::new(first.message)),
        }
    }
}

/// The JSON body of one Messages API request.
pub fn build_body(model: &str, request: &Request) -> Value {
    json!({
        "model": model,
        "max_tokens": request.max_tokens,
        "system": request.system,
        "messages": [{ "role": "user", "content": request.user }],
        "thinking": { "type": "disabled" },
    })
}

/// A failed call, and whether sending it again could help.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub retry: bool,
    pub message: String,
}

/// Turns an HTTP status and body into the reply's text, or a failure.
pub fn read_reply(status: u16, body: &str) -> Result<String, Failure> {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    if !(200..300).contains(&status) {
        let kind = parsed
            .as_ref()
            .and_then(|value| value["error"]["type"].as_str())
            .unwrap_or("error");
        let detail = parsed
            .as_ref()
            .and_then(|value| value["error"]["message"].as_str())
            .unwrap_or("no detail given");
        let advice = match status {
            401 => " Check that ANTHROPIC_API_KEY holds a valid key.",
            404 => " Check the model ID passed with --model or FINGERPOST_MODEL.",
            _ => "",
        };
        return Err(Failure {
            retry: status == 408 || status == 429 || status >= 500,
            message: format!("HTTP {status} {kind}: {detail}.{advice}"),
        });
    }

    let Some(reply) = parsed else {
        return Err(Failure {
            retry: false,
            message: "the API reply was not JSON".to_string(),
        });
    };
    if reply["stop_reason"] == "refusal" {
        return Err(Failure {
            retry: false,
            message: "the model declined the request (stop_reason: refusal)".to_string(),
        });
    }
    let text: String = reply["content"]
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|block| block["type"] == "text")
                .filter_map(|block| block["text"].as_str())
                .collect()
        })
        .unwrap_or_default();
    Ok(text)
}
