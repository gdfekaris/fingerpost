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
