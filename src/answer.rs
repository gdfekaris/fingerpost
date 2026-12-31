//! The answer check: given the expected page and nothing else, does the
//! model's answer contain what the writer said it must?

use crate::pages::Page;
use crate::prompts;
use crate::provider::{Provider, Request};
use crate::questions::Question;
use serde::{Deserialize, Serialize};

/// A longer body is recorded as `error`. It is never cut to fit.
pub const MAX_BODY_CHARS: usize = 40_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerStatus {
    Pass,
    Fail,
    NotFound,
    Unchecked,
    Skipped,
    Error,
}

impl AnswerStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::NotFound => "not_found",
            Self::Unchecked => "unchecked",
            Self::Skipped => "skipped",
            Self::Error => "error",
        }
    }
}

/// The field order is the key order of `answer` in a run file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerResult {
    pub status: AnswerStatus,
    /// The `must_say` strings that the answer lacks.
    pub missing: Vec<String>,
    /// The model's reply, as it came.
    pub text: String,
    /// Why the status is `error`. Written to a run file only when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl AnswerResult {
    fn without_text(status: AnswerStatus, reason: Option<String>) -> Self {
        Self {
            status,
            missing: Vec::new(),
            text: String::new(),
            reason,
        }
    }
}

/// Runs the answer check for one question against its expected page, or the
/// first of them. No call is made when the question's `page` is `none`.
pub fn answer(provider: &mut dyn Provider, pages: &[Page], question: &Question) -> AnswerResult {
    let Some(page_id) = question.page.pages().first() else {
        return AnswerResult::without_text(AnswerStatus::Skipped, None);
    };
    let Some(page) = pages.iter().find(|page| &page.id == page_id) else {
        return AnswerResult::without_text(
            AnswerStatus::Error,
            Some(format!("page `{page_id}` is not in the docs root")),
        );
    };
    if page.body.chars().count() > MAX_BODY_CHARS {
        return AnswerResult::without_text(AnswerStatus::Error, Some("page too long".to_string()));
    }

    // A page with no title is still answerable; its ID stands in.
    let title = page.title.as_deref().unwrap_or(&page.id);
    let user = prompts::answer_user(title, &page.body, &question.ask);
    let request = Request {
        system: prompts::ANSWER_SYSTEM,
        user: &user,
        max_tokens: prompts::ANSWER_MAX_TOKENS,
    };
    let text = match provider.complete(&request) {
        Ok(reply) => reply,
        Err(error) => {
            return AnswerResult::without_text(
                AnswerStatus::Error,
                Some(format!("provider failure: {error}")),
            );
        }
    };

    if says_not_found(&text) {
        return AnswerResult {
            status: AnswerStatus::NotFound,
            missing: Vec::new(),
            text,
            reason: None,
        };
    }
    let missing = missing_strings(&text, &question.must_say);
    let status = if question.must_say.is_empty() {
        AnswerStatus::Unchecked
    } else if missing.is_empty() {
        AnswerStatus::Pass
    } else {
        AnswerStatus::Fail
    };
    AnswerResult {
        status,
        missing,
        text,
        reason: None,
    }
}

/// True when any line of the reply is exactly `NOT_FOUND`. A model sometimes
/// explains itself before or after the marker, and that explanation can
/// contain a `must_say` string. A sentence that only mentions the marker is
/// still an answer.
pub fn says_not_found(reply: &str) -> bool {
    reply.lines().any(|line| line.trim() == prompts::NOT_FOUND)
}

/// The `must_say` strings that do not appear in the answer, ignoring case.
pub fn missing_strings(answer: &str, must_say: &[String]) -> Vec<String> {
    let answer = answer.to_lowercase();
    must_say
        .iter()
        .filter(|wanted| !answer.contains(&wanted.to_lowercase()))
        .cloned()
        .collect()
}
