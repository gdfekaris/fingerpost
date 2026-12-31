//! The routing check: given only the cards, does the model pick the right
//! page?

use crate::pages::{Card, render_cards};
use crate::prompts;
use crate::provider::{Provider, Request};
use crate::questions::{Expected, Question};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteStatus {
    Hit,
    Miss,
    Error,
}

impl RouteStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Miss => "miss",
            Self::Error => "error",
        }
    }
}

/// The field order is the key order of `route` in a run file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteResult {
    pub status: RouteStatus,
    /// The chosen page ID. `None` when the model chose no page, and on error.
    pub chosen: Option<String>,
    /// The model's last reply, as it came.
    pub raw: String,
    /// Why the status is `error`. Written to a run file only when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What a well-formed reply chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// A card number, counted from 1.
    Card(usize),
    NoPage,
}

/// Reads a reply against the output contract: one JSON object,
/// `{"choice": <number>}` or `{"choice": null}`, and nothing else. Whitespace
/// around it and one surrounding code fence are tolerated. Anything else, or
/// a number outside `1..=card_count`, is malformed and returns `None`.
pub fn parse_choice(raw: &str, card_count: usize) -> Option<Choice> {
    let value: serde_json::Value = serde_json::from_str(strip_code_fence(raw.trim())).ok()?;
    let object = value.as_object()?;
    if object.len() != 1 {
        return None;
    }
    match object.get("choice")? {
        serde_json::Value::Null => Some(Choice::NoPage),
        serde_json::Value::Number(number) => {
            let chosen = usize::try_from(number.as_u64()?).ok()?;
            (1..=card_count)
                .contains(&chosen)
                .then_some(Choice::Card(chosen))
        }
        _ => None,
    }
}

fn strip_code_fence(text: &str) -> &str {
    let Some(inside) = text
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
    else {
        return text;
    };
    // The opening fence may carry a language tag, as in ```json.
    match inside.split_once('\n') {
        Some((tag, body)) if tag.trim().chars().all(char::is_alphanumeric) => body.trim(),
        _ => inside.trim(),
    }
}

/// Runs the routing check for one question. A malformed reply is retried
/// once; a second one is recorded as `error`.
pub fn route(provider: &mut dyn Provider, cards: &[Card], question: &Question) -> RouteResult {
    let user = prompts::routing_user(&render_cards(cards), &question.ask);
    let request = Request {
        system: prompts::ROUTING_SYSTEM,
        user: &user,
        max_tokens: prompts::ROUTING_MAX_TOKENS,
    };

    let mut raw = String::new();
    for _attempt in 0..2 {
        raw = match provider.complete(&request) {
            Ok(reply) => reply,
            Err(error) => {
                return RouteResult {
                    status: RouteStatus::Error,
                    chosen: None,
                    raw,
                    reason: Some(format!("provider failure: {error}")),
                };
            }
        };
        let Some(choice) = parse_choice(&raw, cards.len()) else {
            continue;
        };
        let chosen = match choice {
            Choice::Card(number) => Some(cards[number - 1].page.clone()),
            Choice::NoPage => None,
        };
        let hit = match (&question.page, &chosen) {
            (Expected::NoPage, None) => true,
            (Expected::Pages(pages), Some(page)) => pages.contains(page),
            _ => false,
        };
        return RouteResult {
            status: if hit {
                RouteStatus::Hit
            } else {
                RouteStatus::Miss
            },
            chosen,
            raw,
            reason: None,
        };
    }
    RouteResult {
        status: RouteStatus::Error,
        chosen: None,
        raw,
        reason: Some("malformed output twice".to_string()),
    }
}
