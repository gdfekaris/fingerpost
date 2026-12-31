//! Lint: checks on page metadata and relative links. No model.

use crate::date::Date;
use crate::pages::{FrontMatter, LastTested, Page, Source, body_lines};
use std::collections::BTreeMap;

pub const DEFAULT_STALE_DAYS: i64 = 90;
pub const SUMMARY_MAX: usize = 200;

/// Every rule, in the order the spec lists them.
pub const RULES: [&str; 11] = [
    "front-matter-invalid",
    "title-missing",
    "title-duplicate",
    "summary-missing",
    "summary-fallback",
    "summary-long",
    "owner-missing",
    "last-tested-missing",
    "last-tested-invalid",
    "last-tested-stale",
    "link-broken",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub rule: &'static str,
    pub page: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Report every warning as an error.
    pub strict: bool,
    pub stale_days: i64,
    /// Today's date in UTC.
    pub today: Date,
}

/// Lints a set of pages. `exists` answers whether a path relative to the docs
/// root (forward slashes, possibly starting with `../`) is on disk.
///
/// Findings come back sorted by page, then rule.
pub fn lint(pages: &[Page], options: &Options, exists: &dyn Fn(&str) -> bool) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut titles: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for page in pages {
        if let Some(title) = &page.title {
            titles
                .entry(title.to_lowercase())
                .or_default()
                .push(&page.id);
        }
    }

    for page in pages {
        let mut add = |level: Level, rule: &'static str, message: String| {
            findings.push(Finding {
                level,
                rule,
                page: page.id.clone(),
                message,
            });
        };

        if let FrontMatter::Invalid(reason) = &page.front_matter {
            // The metadata rules would only repeat this one, so they are
            // skipped until the front matter can be read.
            add(
                Level::Error,
                "front-matter-invalid",
                format!("the front matter is {reason}. Fix the block between the `---` lines."),
            );
        } else {
            check_metadata(page, options, &mut add);
        }

        if let Some(title) = &page.title {
            let others: Vec<&str> = titles[&title.to_lowercase()]
                .iter()
                .copied()
                .filter(|id| *id != page.id)
                .collect();
            if !others.is_empty() {
                add(
                    Level::Error,
                    "title-duplicate",
                    format!(
                        "the title \"{title}\" is also the title of {}. Give each page its own title.",
                        list_some(&others)
                    ),
                );
            }
        }

        let mut seen = Vec::new();
        for link in extract_links(&page.body) {
            let Some(target) = resolve_link(&page.id, &link) else {
                continue;
            };
            if seen.contains(&target) {
                continue;
            }
            if !exists(&target) {
                add(
                    Level::Error,
                    "link-broken",
                    format!(
                        "the link `{link}` points to {target}, which does not exist. Fix the path or remove the link."
                    ),
                );
            }
            seen.push(target);
        }
    }

    if options.strict {
        for finding in &mut findings {
            finding.level = Level::Error;
        }
    }
    findings.sort_by(|a, b| a.page.cmp(&b.page).then_with(|| a.rule.cmp(b.rule)));
    findings
}

fn check_metadata(
    page: &Page,
    options: &Options,
    add: &mut dyn FnMut(Level, &'static str, String),
) {
    if page.title_source == Source::None {
        add(
            Level::Error,
            "title-missing",
            "no title. Add `title` to the front matter or a level-1 heading to the page."
                .to_string(),
        );
    }

    match page.summary_source {
        Source::None => add(
            Level::Error,
            "summary-missing",
            "no summary. Add a one-sentence `summary` to the front matter.".to_string(),
        ),
        Source::Fallback => add(
            Level::Warning,
            "summary-fallback",
            "the summary is the page's first paragraph. Add a one-sentence `summary` to the front matter."
                .to_string(),
        ),
        Source::FrontMatter => {}
    }
    if let Some(summary) = &page.summary {
        let length = summary.chars().count();
        if length > SUMMARY_MAX {
            add(
                Level::Warning,
                "summary-long",
                format!("the summary is {length} characters. Cut it to {SUMMARY_MAX} or fewer."),
            );
        }
    }

    if page.owner.is_none() {
        add(
            Level::Warning,
            "owner-missing",
            "no `owner`. Add the person or team who answers for the page to the front matter."
                .to_string(),
        );
    }

    match &page.last_tested {
        LastTested::Missing => add(
            Level::Warning,
            "last-tested-missing",
            "no `last_tested`. Add the day the page's commands were last run, as YYYY-MM-DD."
                .to_string(),
        ),
        LastTested::Invalid(written) => add(
            Level::Error,
            "last-tested-invalid",
            format!(
                "`last_tested` is `{written}`, which is not a real date. Write it as YYYY-MM-DD."
            ),
        ),
        LastTested::Valid(date) => {
            let age = options.today.days_since(*date);
            // One day of slack: `today` is UTC, and the writer's own date can
            // be a day ahead of it.
            if age < -1 {
                add(
                    Level::Error,
                    "last-tested-invalid",
                    format!(
                        "`last_tested` is {date}, which is in the future (today is {} UTC). Correct the date.",
                        options.today
                    ),
                );
            } else if age > options.stale_days {
                add(
                    Level::Warning,
                    "last-tested-stale",
                    format!(
                        "`last_tested` is {date}, {age} days ago; the limit is {} days. Run the page's commands again and update the date.",
                        options.stale_days
                    ),
                );
            }
        }
    }
}

/// One line per finding, then a count line.
pub fn render(findings: &[Finding], page_count: usize) -> String {
    let mut out = String::new();
    for finding in findings {
        out.push_str(&format!(
            "{} {} {}: {}\n",
            finding.level.as_str(),
            finding.rule,
            finding.page,
            finding.message
        ));
    }
    let errors = findings.iter().filter(|f| f.level == Level::Error).count();
    let warnings = findings.len() - errors;
    out.push_str(&format!(
        "{} {}, {} {} in {} {}.\n",
        errors,
        plural(errors, "error"),
        warnings,
        plural(warnings, "warning"),
        page_count,
        plural(page_count, "page"),
    ));
    out
}

pub fn has_errors(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.level == Level::Error)
}

/// Names up to three pages, then counts the rest.
fn list_some(pages: &[&str]) -> String {
    const SHOWN: usize = 3;
    if pages.len() <= SHOWN {
        return pages.join(", ");
    }
    format!(
        "{} and {} more",
        pages[..SHOWN].join(", "),
        pages.len() - SHOWN
    )
}

fn plural(count: usize, word: &str) -> String {
    if count == 1 {
        word.to_string()
    } else {
        format!("{word}s")
    }
}

/// The destinations of inline Markdown links and images, in order. Links
/// inside code fences and code spans are skipped.
pub fn extract_links(body: &str) -> Vec<String> {
    let mut links = Vec::new();
    for (line, in_code) in body_lines(body) {
        if in_code {
            continue;
        }
        let line = blank_code_spans(line);
        let mut rest = line.as_str();
        while let Some(found) = rest.find("](") {
            rest = &rest[found + 2..];
            let destination = read_destination(rest);
            if !destination.is_empty() {
                links.push(destination.to_string());
            }
        }
    }
    links
}

/// Reads a link destination from just after `](`.
fn read_destination(text: &str) -> &str {
    let text = text.trim_start();
    if let Some(angled) = text.strip_prefix('<') {
        return angled.find('>').map_or("", |end| &angled[..end]);
    }
    let mut depth = 0usize;
    for (index, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &text[..index],
            ')' => depth -= 1,
            c if c.is_whitespace() => return &text[..index],
            _ => {}
        }
    }
    ""
}

/// Replaces the contents of `code spans` with spaces.
fn blank_code_spans(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let run_at = |start: usize| chars[start..].iter().take_while(|c| **c == '`').count();
    let mut out = String::with_capacity(line.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '`' {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let opening = run_at(index);
        let mut cursor = index + opening;
        let mut closing = None;
        while cursor < chars.len() {
            if chars[cursor] == '`' {
                let run = run_at(cursor);
                if run == opening {
                    closing = Some(cursor);
                    break;
                }
                cursor += run;
            } else {
                cursor += 1;
            }
        }
        match closing {
            Some(close) => {
                out.extend(std::iter::repeat_n(' ', close + opening - index));
                index = close + opening;
            }
            None => {
                out.extend(std::iter::repeat_n('`', opening));
                index += opening;
            }
        }
    }
    out
}

/// Turns a link destination into a path relative to the docs root. Returns
/// `None` for links lint does not check: any URL with a scheme (`https:`,
/// `mailto:`), protocol-relative URLs, and links that are only a fragment or
/// a query.
///
/// A destination that starts with `/` is read from the docs root.
pub fn resolve_link(page_id: &str, destination: &str) -> Option<String> {
    let destination = destination.trim();
    if destination.starts_with("//") || has_scheme(destination) {
        return None;
    }
    let path = destination.split(['#', '?']).next().unwrap_or("");
    if path.is_empty() {
        return None;
    }
    let path = percent_decode(path);

    let mut parts: Vec<&str> = Vec::new();
    if !path.starts_with('/') {
        let mut folders: Vec<&str> = page_id.split('/').collect();
        folders.pop();
        parts = folders;
    }
    let mut above_root = 0;
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    above_root += 1;
                }
            }
            name => parts.push(name),
        }
    }
    let resolved = format!("{}{}", "../".repeat(above_root), parts.join("/"));
    Some(if resolved.is_empty() {
        ".".to_string()
    } else {
        resolved
    })
}

fn has_scheme(destination: &str) -> bool {
    let Some((scheme, _)) = destination.split_once(':') else {
        return false;
    };
    // Two letters or more, so a Windows drive letter is not a scheme.
    scheme.len() >= 2
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let decoded = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match decoded {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{extract_links, resolve_link};

    #[test]
    fn extracts_links_and_images_outside_code() {
        let body = "See [one](a.md) and ![two](img/b.png \"B\").\n\
                    `[not](code.md)` but [three](<my file.md>).\n\
                    ```\n[fenced](nope.md)\n```\n\
                    [![badge](https://x.test/b.svg)](c.md#top)\n";
        assert_eq!(
            extract_links(body),
            [
                "a.md",
                "img/b.png",
                "my file.md",
                "https://x.test/b.svg",
                "c.md#top"
            ]
        );
    }

    #[test]
    fn keeps_parentheses_inside_a_destination() {
        assert_eq!(extract_links("[w](notes_(old).md) end"), ["notes_(old).md"]);
    }

    #[test]
    fn resolves_against_the_page_folder() {
        assert_eq!(resolve_link("a/b.md", "c.md").as_deref(), Some("a/c.md"));
        assert_eq!(resolve_link("a/b.md", "../c.md#x").as_deref(), Some("c.md"));
        assert_eq!(
            resolve_link("a/b.md", "../../c.md").as_deref(),
            Some("../c.md")
        );
        assert_eq!(
            resolve_link("a/b.md", "/c.md?raw=1").as_deref(),
            Some("c.md")
        );
        assert_eq!(
            resolve_link("b.md", "./my%20file.md").as_deref(),
            Some("my file.md")
        );
        assert_eq!(resolve_link("a/b.md", "..").as_deref(), Some("."));
    }

    #[test]
    fn ignores_urls_and_fragments() {
        for link in [
            "http://x.test",
            "https://x.test/a.md",
            "mailto:a@x.test",
            "#section",
            "?q=1",
            "//x.test/a",
        ] {
            assert_eq!(resolve_link("a.md", link), None, "{link}");
        }
    }
}
