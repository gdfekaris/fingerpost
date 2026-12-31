//! Pages and cards: front matter, the title and summary fallbacks, and the
//! numbered card list that the routing check shows to the model.

use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

/// The summary fallback is cut at this many characters.
pub const SUMMARY_FALLBACK_MAX: usize = 300;

/// Where a card's title or summary came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    FrontMatter,
    Fallback,
    None,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FrontMatter => "front-matter",
            Self::Fallback => "fallback",
            Self::None => "none",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrontMatter {
    Absent,
    Valid,
    /// Present, but not usable. Holds the reason.
    Invalid(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LastTested {
    Missing,
    Valid(Date),
    /// Present, but not a real `YYYY-MM-DD` date. Holds the value as written.
    Invalid(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Path relative to the docs root, with forward slashes.
    pub id: String,
    pub front_matter: FrontMatter,
    pub title: Option<String>,
    pub title_source: Source,
    pub summary: Option<String>,
    pub summary_source: Source,
    pub owner: Option<String>,
    pub last_tested: LastTested,
    /// The file with front matter removed.
    pub body: String,
}

/// A page's title and summary. The routing check sees cards only.
///
/// The field order is the key order of a card in a run file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub page: String,
    pub title: String,
    pub summary: Option<String>,
    pub title_source: Source,
    pub summary_source: Source,
}

/// Parses one Markdown file into a page.
pub fn parse_page(id: &str, text: &str) -> Page {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (front_matter, fields, body) = match split_front_matter(text) {
        Split::Absent => (FrontMatter::Absent, Fields::default(), text),
        Split::Unclosed => (
            FrontMatter::Invalid("the opening `---` line has no closing `---` line".to_string()),
            Fields::default(),
            text,
        ),
        Split::Found { yaml, body } => match read_fields(yaml) {
            Ok(fields) => (FrontMatter::Valid, fields, body),
            Err(reason) => (FrontMatter::Invalid(reason), Fields::default(), body),
        },
    };

    let lines = body_lines(body);
    let heading = first_level_one_heading(&lines);

    let (title, title_source) = match (&fields.title, &heading) {
        (Some(title), _) => (Some(title.clone()), Source::FrontMatter),
        (None, Some(heading)) => (Some(heading.text.clone()), Source::Fallback),
        (None, None) => (None, Source::None),
    };

    let (summary, summary_source) = match &fields.summary {
        Some(summary) => (Some(summary.clone()), Source::FrontMatter),
        None => {
            let start = match (&heading, title_source) {
                (Some(heading), Source::Fallback) => heading.next_line,
                _ => 0,
            };
            match first_paragraph(&lines[start.min(lines.len())..]) {
                Some(paragraph) => (Some(paragraph), Source::Fallback),
                None => (None, Source::None),
            }
        }
    };

    Page {
        id: id.to_string(),
        front_matter,
        title,
        title_source,
        summary,
        summary_source,
        owner: fields.owner,
        last_tested: fields.last_tested.unwrap_or(LastTested::Missing),
        body: body.to_string(),
    }
}

/// The cards for every page that has a title, in page ID order.
pub fn build_cards(pages: &[Page]) -> Vec<Card> {
    let mut cards: Vec<Card> = pages
        .iter()
        .filter_map(|page| {
            Some(Card {
                page: page.id.clone(),
                title: page.title.clone()?,
                summary: page.summary.clone(),
                title_source: page.title_source,
                summary_source: page.summary_source,
            })
        })
        .collect();
    cards.sort_by(|a, b| a.page.cmp(&b.page));
    cards
}

/// The numbered list exactly as the routing prompt shows it: one line per
/// card, numbered from 1. A card with no summary shows the title alone.
pub fn render_cards(cards: &[Card]) -> String {
    let mut out = String::new();
    for (index, card) in cards.iter().enumerate() {
        let number = index + 1;
        match &card.summary {
            Some(summary) => out.push_str(&format!("[{number}] {} — {summary}\n", card.title)),
            None => out.push_str(&format!("[{number}] {}\n", card.title)),
        }
    }
    out
}

/// The lines of a body, each marked `true` when it is part of a fenced code
/// block (the fence lines included).
pub fn body_lines(body: &str) -> Vec<(&str, bool)> {
    let mut fence: Option<(char, usize)> = None;
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        match fence {
            None => {
                fence = fence_opening(trimmed);
                out.push((line, fence.is_some()));
            }
            Some((marker, length)) => {
                out.push((line, true));
                let run = trimmed.chars().take_while(|c| *c == marker).count();
                if run >= length && run == trimmed.chars().count() {
                    fence = None;
                }
            }
        }
    }
    out
}

fn fence_opening(trimmed: &str) -> Option<(char, usize)> {
    ['`', '~'].into_iter().find_map(|marker| {
        let run = trimmed.chars().take_while(|c| *c == marker).count();
        (run >= 3).then_some((marker, run))
    })
}

enum Split<'a> {
    Absent,
    Unclosed,
    Found { yaml: &'a str, body: &'a str },
}

fn split_front_matter(text: &str) -> Split<'_> {
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return Split::Absent;
    };
    if first.trim_end() != "---" {
        return Split::Absent;
    }
    let yaml_start = first.len();
    let mut offset = yaml_start;
    for line in lines {
        if line.trim_end() == "---" {
            return Split::Found {
                yaml: &text[yaml_start..offset],
                body: &text[offset + line.len()..],
            };
        }
        offset += line.len();
    }
    Split::Unclosed
}

#[derive(Default)]
struct Fields {
    title: Option<String>,
    summary: Option<String>,
    owner: Option<String>,
    last_tested: Option<LastTested>,
}

fn read_fields(yaml: &str) -> Result<Fields, String> {
    let value: Value =
        serde_yaml_ng::from_str(yaml).map_err(|error| format!("not valid YAML ({error})"))?;
    let map = match value {
        Value::Null => return Ok(Fields::default()),
        Value::Mapping(map) => map,
        _ => return Err("not a set of `key: value` lines".to_string()),
    };
    let text = |key: &str| -> Option<String> {
        let found = collapse_whitespace(map.get(key)?.as_str()?);
        (!found.is_empty()).then_some(found)
    };
    let last_tested = map.get("last_tested").and_then(|value| match value {
        Value::Null => None,
        Value::String(written) => Some(match Date::parse(written.trim()) {
            Some(date) => LastTested::Valid(date),
            None => LastTested::Invalid(written.trim().to_string()),
        }),
        other => Some(LastTested::Invalid(
            serde_yaml_ng::to_string(other)
                .unwrap_or_default()
                .trim()
                .to_string(),
        )),
    });
    Ok(Fields {
        title: text("title"),
        summary: text("summary"),
        owner: text("owner"),
        last_tested,
    })
}

struct Heading {
    text: String,
    /// Index of the first line after the heading.
    next_line: usize,
}

fn first_level_one_heading(lines: &[(&str, bool)]) -> Option<Heading> {
    for (index, (line, in_code)) in lines.iter().enumerate() {
        if *in_code {
            continue;
        }
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('#') {
            // `# Title`, and not `## Section` or `#hashtag`.
            if rest.starts_with([' ', '\t']) {
                let text = collapse_whitespace(rest.trim().trim_end_matches('#'));
                if !text.is_empty() {
                    return Some(Heading {
                        text,
                        next_line: index + 1,
                    });
                }
            }
            continue;
        }
        // A line of text underlined with `===`.
        if let Some((next, false)) = lines.get(index + 1)
            && is_run_of(next, '=')
            && is_paragraph_text(trimmed)
        {
            return Some(Heading {
                text: collapse_whitespace(trimmed),
                next_line: index + 2,
            });
        }
    }
    None
}

/// The first paragraph of plain text, with whitespace collapsed and cut at
/// `SUMMARY_FALLBACK_MAX` characters on a word boundary.
fn first_paragraph(lines: &[(&str, bool)]) -> Option<String> {
    let mut collected: Vec<&str> = Vec::new();
    for (line, in_code) in lines {
        let trimmed = line.trim();
        if !collected.is_empty() && (is_run_of(trimmed, '=') || is_run_of(trimmed, '-')) {
            // The lines above were a heading, not a paragraph.
            collected.clear();
            continue;
        }
        if *in_code || !is_paragraph_text(trimmed) {
            if collected.is_empty() {
                continue;
            }
            break;
        }
        collected.push(trimmed);
    }
    let paragraph = cut_on_word_boundary(
        &collapse_whitespace(&collected.join(" ")),
        SUMMARY_FALLBACK_MAX,
    );
    (!paragraph.is_empty()).then_some(paragraph)
}

/// False for blank lines, headings, lists, tables, HTML lines, rules, link
/// definitions, and lines that are only images or badges.
fn is_paragraph_text(trimmed: &str) -> bool {
    if trimmed.is_empty() || trimmed.starts_with(['#', '|', '<']) {
        return false;
    }
    if ["- ", "* ", "+ "]
        .iter()
        .any(|bullet| trimmed.starts_with(bullet))
    {
        return false;
    }
    let after_digits = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    if after_digits.len() < trimmed.len()
        && (after_digits.starts_with(". ") || after_digits.starts_with(") "))
    {
        return false;
    }
    if ['=', '-', '*', '_']
        .iter()
        .any(|marker| is_run_of(trimmed, *marker))
    {
        return false;
    }
    if trimmed.starts_with('[') && trimmed.contains("]: ") {
        return false;
    }
    !is_only_images(trimmed)
}

/// True for a line made of one repeated marker, spaces allowed: `===`, `---`,
/// `* * *`.
fn is_run_of(line: &str, marker: char) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && trimmed.contains(marker)
        && trimmed.chars().all(|c| c == marker || c == ' ')
}

/// True when a line holds nothing but images, or images wrapped in links,
/// which is how badges are written.
fn is_only_images(line: &str) -> bool {
    let mut rest = line.trim();
    if rest.is_empty() {
        return false;
    }
    while !rest.is_empty() {
        match take_image(rest).or_else(|| take_linked_image(rest)) {
            Some(after) => rest = after.trim_start(),
            None => return false,
        }
    }
    true
}

/// Consumes `![alt](url)` or `![alt][ref]` and returns what follows.
fn take_image(text: &str) -> Option<&str> {
    let after_alt = text.strip_prefix("![")?;
    take_target(&after_alt[after_alt.find(']')? + 1..])
}

/// Consumes `[![alt](url)](url)` and returns what follows.
fn take_linked_image(text: &str) -> Option<&str> {
    let after_image = take_image(text.strip_prefix('[')?)?;
    take_target(after_image.strip_prefix(']')?)
}

/// Consumes `(url)` or `[ref]` and returns what follows.
fn take_target(text: &str) -> Option<&str> {
    let close = match text.chars().next()? {
        '(' => ')',
        '[' => ']',
        _ => return None,
    };
    Some(&text[text.find(close)? + 1..])
}

pub(crate) fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut_on_word_boundary(text: &str, max_chars: usize) -> String {
    let Some((cut, _)) = text.char_indices().nth(max_chars) else {
        return text.to_string();
    };
    let head = &text[..cut];
    if text[cut..].starts_with(' ') {
        return head.trim_end().to_string();
    }
    match head.rfind(' ') {
        Some(space) => head[..space].trim_end().to_string(),
        None => head.to_string(),
    }
}
