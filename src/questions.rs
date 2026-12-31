//! Question sets: parsing, validation, and the questions hash.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_yaml_ng::Value;
use sha2::{Digest, Sha256};

/// The page, or pages, that should answer a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expected {
    /// `page: none`. No page should answer.
    NoPage,
    /// One or more acceptable page IDs. The answer check uses the first.
    Pages(Vec<String>),
}

impl Expected {
    pub fn pages(&self) -> &[String] {
        match self {
            Self::NoPage => &[],
            Self::Pages(pages) => pages,
        }
    }
}

/// In a run file, `page` is written the way a question set writes it:
/// `"none"`, one page ID, or a list of page IDs.
impl Serialize for Expected {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::NoPage => serializer.serialize_str("none"),
            Self::Pages(pages) if pages.len() == 1 => serializer.serialize_str(&pages[0]),
            Self::Pages(pages) => pages.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Expected {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            One(String),
            Many(Vec<String>),
        }
        Ok(match Written::deserialize(deserializer)? {
            Written::One(page) if page == "none" => Self::NoPage,
            Written::One(page) => Self::Pages(vec![page]),
            Written::Many(pages) => Self::Pages(pages),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub ask: String,
    pub page: Expected,
    pub must_say: Vec<String>,
}

const KEYS: [&str; 4] = ["id", "ask", "page", "must_say"];

/// Parses and validates a question set. `page_ids` holds every page ID in the
/// docs root.
///
/// On failure, returns one message per problem. Each message names the
/// question and says what to do.
pub fn parse_questions(yaml: &str, page_ids: &[&str]) -> Result<Vec<Question>, Vec<String>> {
    let value: Value = serde_yaml_ng::from_str(yaml)
        .map_err(|error| vec![format!("the question set is not valid YAML ({error}).")])?;
    let items = match value {
        Value::Sequence(items) if !items.is_empty() => items,
        Value::Sequence(_) | Value::Null => {
            return Err(vec![
                "the question set is empty. Add at least one question.".to_string(),
            ]);
        }
        _ => {
            return Err(vec![
                "the question set is not a list. Start each question with `- id:`.".to_string(),
            ]);
        }
    };

    let mut questions = Vec::new();
    let mut errors = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match read_question(index + 1, item, page_ids) {
            Ok(question) => questions.push(question),
            Err(mut found) => errors.append(&mut found),
        }
    }
    for (index, question) in questions.iter().enumerate() {
        if questions[..index]
            .iter()
            .any(|earlier| earlier.id == question.id)
        {
            errors.push(format!(
                "question `{}`: the id is used more than once. Give each question its own id.",
                question.id
            ));
        }
    }
    if errors.is_empty() {
        Ok(questions)
    } else {
        Err(errors)
    }
}

fn read_question(number: usize, item: &Value, page_ids: &[&str]) -> Result<Question, Vec<String>> {
    let Value::Mapping(map) = item else {
        return Err(vec![format!(
            "question {number}: not a set of `key: value` lines. Give it `id`, `ask`, and `page`."
        )]);
    };
    let id = map.get("id").and_then(scalar_text);
    let name = match &id {
        Some(id) => format!("question `{id}`"),
        None => format!("question {number}"),
    };
    let mut errors = Vec::new();

    if id.is_none() {
        errors.push(format!("{name}: no `id`. Add a short id such as `q01`."));
    }

    let ask = map.get("ask").and_then(scalar_text);
    if ask.is_none() {
        errors.push(format!(
            "{name}: no `ask`. Add the question in the reader's words."
        ));
    }

    let page = match map.get("page") {
        None | Some(Value::Null) => {
            errors.push(format!(
                "{name}: no `page`. Add the page ID that should answer it, or `page: none`."
            ));
            None
        }
        Some(Value::Sequence(listed)) => {
            let pages: Vec<String> = listed.iter().filter_map(scalar_text).collect();
            if pages.is_empty() || pages.len() != listed.len() {
                errors.push(format!(
                    "{name}: `page` is a list, and every item in it must be a page ID."
                ));
                None
            } else {
                Some(Expected::Pages(pages))
            }
        }
        Some(value) => match scalar_text(value) {
            Some(text) if text == "none" => Some(Expected::NoPage),
            Some(text) => Some(Expected::Pages(vec![text])),
            None => {
                errors.push(format!(
                    "{name}: `page` must be a page ID, a list of page IDs, or `none`."
                ));
                None
            }
        },
    };
    if let Some(Expected::Pages(pages)) = &page {
        for wanted in pages {
            if wanted == "none" {
                errors.push(format!(
                    "{name}: `none` cannot sit in a list of pages. Write `page: none` by itself."
                ));
            } else if !page_ids.contains(&wanted.as_str()) {
                errors.push(format!(
                    "{name}: the page `{wanted}` is not in the docs root. Write the path relative to the docs root, such as `{}`.",
                    page_ids.first().unwrap_or(&"page.md")
                ));
            }
        }
    }

    let must_say = match map.get("must_say") {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Sequence(listed)) => {
            let strings: Vec<String> = listed.iter().filter_map(scalar_text).collect();
            (strings.len() == listed.len()).then_some(strings)
        }
        Some(value) => scalar_text(value).map(|text| vec![text]),
    };
    if must_say.is_none() {
        errors.push(format!(
            "{name}: `must_say` must be a list of strings with no empty items, such as `[\"squeue\", \"REASON\"]`."
        ));
    }

    for key in map.keys() {
        let known = key.as_str().is_some_and(|key| KEYS.contains(&key));
        if !known {
            let written = scalar_text(key).unwrap_or_else(|| "?".to_string());
            errors.push(format!(
                "{name}: unknown key `{written}`. The keys are `id`, `ask`, `page`, and `must_say`."
            ));
        }
    }

    match (id, ask, page, must_say) {
        (Some(id), Some(ask), Some(page), Some(must_say)) if errors.is_empty() => Ok(Question {
            id,
            ask,
            page,
            must_say,
        }),
        _ => Err(errors),
    }
}

/// A string or a number as trimmed text. Empty strings and every other kind
/// of value are `None`.
fn scalar_text(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// `sha256:<hex>` over the questions in file order.
///
/// The hashed text is compact JSON: a list with one `[id, ask, page,
/// must_say]` entry per question, where `page` is the list of acceptable page
/// IDs (empty for `page: none`) and `must_say` is a list of strings.
pub fn questions_hash(questions: &[Question]) -> String {
    let rows: Vec<serde_json::Value> = questions
        .iter()
        .map(|question| {
            serde_json::json!([
                question.id,
                question.ask,
                question.page.pages(),
                question.must_say
            ])
        })
        .collect();
    let digest = Sha256::digest(serde_json::Value::Array(rows).to_string().as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}
