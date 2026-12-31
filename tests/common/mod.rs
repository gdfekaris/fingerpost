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
