//! The one door to a language model. Checks call `Provider::complete` and
//! never a model API directly, so tests can script the replies.

pub mod anthropic;

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    pub system: &'a str,
    pub user: &'a str,
    pub max_tokens: u32,
}

/// A call that failed after the provider's own retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub message: String,
}

impl ProviderError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ProviderError {}

pub trait Provider {
    fn name(&self) -> &str;

    /// Anything a reader of the run file should know about how the model was
    /// called, such as a sampling parameter that was left out.
    fn notes(&self) -> Vec<String> {
        Vec::new()
    }

    /// Returns the model's reply as text. A provider retries once by itself
    /// on a network error or a rate-limit response before it returns `Err`.
    fn complete(&mut self, request: &Request) -> Result<String, ProviderError>;
}
