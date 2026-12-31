//! A run: every question through the routing check and the answer check,
//! gathered into the record that is saved as a run file.
//!
//! This module reads no files and no clock. The caller passes in the pages,
//! the questions, the provider, and the facts about the moment.

use crate::answer::{AnswerResult, AnswerStatus, answer};
use crate::pages::{Card, Page, build_cards};
use crate::prompts::PROMPT_VERSION;
use crate::provider::Provider;
use crate::questions::{Expected, Question, questions_hash};
use crate::route::{RouteResult, RouteStatus, route};
use serde::{Deserialize, Serialize};

/// One run. The field order here, and in the types it holds, is the key
/// order of the run file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub fingerpost: String,
    pub prompt_version: u32,
    pub label: String,
    pub started_at: String,
    pub docs_root: String,
    pub git: Option<GitState>,
    pub provider: String,
    pub model: String,
    pub provider_notes: Vec<String>,
    pub questions_file: String,
    pub questions_hash: String,
    pub cards: Vec<Card>,
    pub results: Vec<QuestionResult>,
    pub totals: Totals,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitState {
    pub commit: String,
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionResult {
    pub id: String,
    pub ask: String,
    pub page: Expected,
    pub route: RouteResult,
    pub answer: AnswerResult,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub questions: usize,
    pub route_hit: usize,
    pub route_error: usize,
    /// Answers with status `pass`, `fail`, or `not_found`.
    pub answer_checked: usize,
    pub answer_pass: usize,
    pub answer_unchecked: usize,
    pub answer_skipped: usize,
}

/// The facts about a run that the checks do not produce.
#[derive(Clone, Debug)]
pub struct RunInfo {
    pub label: String,
    /// UTC, as `2026-12-31T19:02:11Z`.
    pub started_at: String,
    pub docs_root: String,
    pub git: Option<GitState>,
    pub model: String,
    pub questions_file: String,
}

/// Runs every question, one at a time, in file order. `progress` is called
/// once per question, after both of its checks.
pub fn run(
    provider: &mut dyn Provider,
    pages: &[Page],
    questions: &[Question],
    info: RunInfo,
    progress: &mut dyn FnMut(&QuestionResult, usize, usize),
) -> RunRecord {
    let cards = build_cards(pages);
    let mut results = Vec::with_capacity(questions.len());
    for (index, question) in questions.iter().enumerate() {
        let result = QuestionResult {
            id: question.id.clone(),
            ask: question.ask.clone(),
            page: question.page.clone(),
            route: route(provider, &cards, question),
            answer: answer(provider, pages, question),
        };
        progress(&result, index + 1, questions.len());
        results.push(result);
    }
    RunRecord {
        fingerpost: env!("CARGO_PKG_VERSION").to_string(),
        prompt_version: PROMPT_VERSION,
        label: info.label,
        started_at: info.started_at,
        docs_root: info.docs_root,
        git: info.git,
        provider: provider.name().to_string(),
        model: info.model,
        provider_notes: provider.notes(),
        questions_file: info.questions_file,
        questions_hash: questions_hash(questions),
        cards,
        totals: totals(&results),
        results,
    }
}

pub fn totals(results: &[QuestionResult]) -> Totals {
    let routes = |status: RouteStatus| results.iter().filter(|r| r.route.status == status).count();
    let answers =
        |status: AnswerStatus| results.iter().filter(|r| r.answer.status == status).count();
    Totals {
        questions: results.len(),
        route_hit: routes(RouteStatus::Hit),
        route_error: routes(RouteStatus::Error),
        answer_checked: answers(AnswerStatus::Pass)
            + answers(AnswerStatus::Fail)
            + answers(AnswerStatus::NotFound),
        answer_pass: answers(AnswerStatus::Pass),
        answer_unchecked: answers(AnswerStatus::Unchecked),
        answer_skipped: answers(AnswerStatus::Skipped),
    }
}

/// The run file's text: pretty-printed JSON with a two-space indent.
pub fn to_json(record: &RunRecord) -> String {
    let mut text = serde_json::to_string_pretty(record).expect("a run record is plain data");
    text.push('\n');
    text
}

/// Reads a run file's text. The error says what is wrong with it.
pub fn from_json(text: &str) -> Result<RunRecord, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// `<UTC timestamp>-<label>.json`, as in `20261231T190211Z-before.json`.
pub fn file_name(compact_timestamp: &str, label: &str) -> String {
    format!("{compact_timestamp}-{label}.json")
}

/// A label may hold letters, digits, `-`, and `_`.
pub fn is_valid_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
