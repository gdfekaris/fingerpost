#![allow(dead_code)]

use fingerpost::date::Date;
use fingerpost::files;
use fingerpost::lint::{self, Finding};
use fingerpost::pages::{self, Page};
use std::path::Path;

/// The fixed "today" for tests, so fixture dates never go stale.
pub fn today() -> Date {
    Date::parse("2026-12-31").unwrap()
}

pub fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

pub fn load(folder: &str) -> Vec<Page> {
    let sources = files::read_docs(Path::new(folder), &[]).unwrap();
    assert!(!sources.is_empty(), "no pages in {folder}");
    sources
        .iter()
        .map(|(id, text)| pages::parse_page(id, text))
        .collect()
}

pub fn lint_folder(folder: &str, strict: bool) -> Vec<Finding> {
    let options = lint::Options {
        strict,
        stale_days: lint::DEFAULT_STALE_DAYS,
        today: today(),
    };
    lint::lint(&load(folder), &options, &|relative| {
        files::exists_under(Path::new(folder), relative)
    })
}

/// A provider that returns scripted replies in order and records what it was
/// asked. It makes no network call.
pub struct FakeProvider {
    script: std::collections::VecDeque<Result<String, String>>,
    pub requests: Vec<SentRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentRequest {
    pub system: String,
    pub user: String,
    pub max_tokens: u32,
}

impl FakeProvider {
    /// Each reply is returned as written.
    pub fn replying(replies: &[&str]) -> Self {
        Self::scripted(
            replies
                .iter()
                .map(|reply| Ok((*reply).to_string()))
                .collect(),
        )
    }

    /// `Ok` is a reply; `Err` is a provider failure with that message.
    pub fn scripted(script: Vec<Result<String, String>>) -> Self {
        Self {
            script: script.into(),
            requests: Vec::new(),
        }
    }

    pub fn calls(&self) -> usize {
        self.requests.len()
    }
}

impl fingerpost::provider::Provider for FakeProvider {
    fn name(&self) -> &str {
        "fake"
    }

    fn complete(
        &mut self,
        request: &fingerpost::provider::Request,
    ) -> Result<String, fingerpost::provider::ProviderError> {
        self.requests.push(SentRequest {
            system: request.system.to_string(),
            user: request.user.to_string(),
            max_tokens: request.max_tokens,
        });
        self.script
            .pop_front()
            .expect("the fake provider's script ran out")
            .map_err(fingerpost::provider::ProviderError::new)
    }
}

pub fn question(
    id: &str,
    ask: &str,
    pages: &[&str],
    must_say: &[&str],
) -> fingerpost::questions::Question {
    use fingerpost::questions::{Expected, Question};
    Question {
        id: id.to_string(),
        ask: ask.to_string(),
        page: if pages.is_empty() {
            Expected::NoPage
        } else {
            Expected::Pages(pages.iter().map(|page| (*page).to_string()).collect())
        },
        must_say: must_say.iter().map(|s| (*s).to_string()).collect(),
    }
}

/// Compares text with a saved file. Run the tests with
/// `FINGERPOST_UPDATE_FIXTURES=1` to write the file instead, then read the
/// diff before committing it.
pub fn assert_matches_file(path: &str, actual: &str) {
    if std::env::var_os("FINGERPOST_UPDATE_FIXTURES").is_some() {
        std::fs::write(path, actual).unwrap();
        return;
    }
    let saved =
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"));
    assert_eq!(saved, actual, "{path} does not match");
}

pub const DOCS_GOOD: &str = "tests/fixtures/docs-good";
pub const QUESTIONS: &str = "tests/fixtures/questions.yaml";

pub fn fixture_questions() -> Vec<fingerpost::questions::Question> {
    let pages = load(DOCS_GOOD);
    let ids: Vec<&str> = pages.iter().map(|page| page.id.as_str()).collect();
    fingerpost::questions::parse_questions(&std::fs::read_to_string(QUESTIONS).unwrap(), &ids)
        .unwrap()
}

fn fixture_info(label: &str, started_at: &str) -> fingerpost::run::RunInfo {
    fingerpost::run::RunInfo {
        label: label.to_string(),
        started_at: started_at.to_string(),
        docs_root: DOCS_GOOD.to_string(),
        git: Some(fingerpost::run::GitState {
            commit: "abc1234".to_string(),
            dirty: false,
        }),
        model: "fake-model".to_string(),
        questions_file: QUESTIONS.to_string(),
    }
}

/// The scripted "before" run: one page has a vague title and summary, and
/// the replies include a routing miss, a retry, a failed answer, a
/// NOT_FOUND, and an unchecked answer.
pub fn before_run() -> fingerpost::run::RunRecord {
    let mut pages = load(DOCS_GOOD);
    pages[0].title = Some("Kettle maintenance".to_string());
    pages[0].summary = Some("Notes on looking after the kettle.".to_string());
    let mut provider = FakeProvider::replying(&[
        "{\"choice\": 2}",
        "Add 30 g of citric acid, boil the kettle once, and leave it for 20 minutes.",
        "{\"choice\": 2}",
        "Pull the filter up by its tab and slide a new one in.",
        "I would pick page 3.",
        "{\"choice\": 3}",
        "NOT_FOUND",
        "{\"choice\": 1}",
        "{\"choice\": null}",
        "Descale the kettle with citric acid.\nThen rinse it three times.",
    ]);
    let record = fingerpost::run::run(
        &mut provider,
        &pages,
        &fixture_questions(),
        fixture_info("before", "2026-12-31T19:02:11Z"),
        &mut |_, _, _| {},
    );
    assert_eq!(provider.calls(), 10);
    record
}

/// The scripted "after" run over the pages as they are in the fixture.
pub fn after_run() -> fingerpost::run::RunRecord {
    let mut provider = FakeProvider::replying(&[
        "{\"choice\": 1}",
        "Add 30 g of citric acid, boil the kettle once, and leave it for 20 minutes.",
        "{\"choice\": 2}",
        "Slide the new filter, part number KF-20, down into the guide rails.",
        "{\"choice\": 3}",
        "The longest setting is 60 minutes.",
        "{\"choice\": null}",
        "{\"choice\": 1}",
        "Descale the kettle with citric acid.",
    ]);
    let record = fingerpost::run::run(
        &mut provider,
        &load(DOCS_GOOD),
        &fixture_questions(),
        fixture_info("after", "2026-12-31T21:40:05Z"),
        &mut |_, _, _| {},
    );
    assert_eq!(provider.calls(), 9);
    record
}

/// A fresh, empty folder under the system temp folder.
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fingerpost-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
