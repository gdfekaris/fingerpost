mod common;

use common::{lint_folder, today};
use fingerpost::lint::{self, Level, Options, RULES};
use fingerpost::pages::parse_page;

#[test]
fn each_bad_fixture_fires_its_rule_and_no_other() {
    for rule in RULES {
        let findings = lint_folder(&format!("tests/fixtures/lint/{rule}/bad"), false);
        assert!(!findings.is_empty(), "{rule}: the bad fixture is clean");
        for finding in &findings {
            assert_eq!(finding.rule, rule, "{rule}: also fired {finding:?}");
        }
    }
}

#[test]
fn each_good_fixture_is_clean() {
    for rule in RULES {
        let findings = lint_folder(&format!("tests/fixtures/lint/{rule}/good"), false);
        assert!(findings.is_empty(), "{rule}: {findings:?}");
    }
}

#[test]
fn docs_good_is_clean_even_when_strict() {
    assert_eq!(lint_folder("tests/fixtures/docs-good", true), []);
}

#[test]
fn rules_have_the_levels_the_spec_gives_them() {
    let warnings = [
        "summary-fallback",
        "summary-long",
        "owner-missing",
        "last-tested-missing",
        "last-tested-stale",
    ];
    for rule in RULES {
        let expected = if warnings.contains(&rule) {
            Level::Warning
        } else {
            Level::Error
        };
        for finding in lint_folder(&format!("tests/fixtures/lint/{rule}/bad"), false) {
            assert_eq!(finding.level, expected, "{rule}");
        }
    }
}

#[test]
fn strict_reports_warnings_as_errors() {
    let findings = lint_folder("tests/fixtures/lint/owner-missing/bad", true);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].level, Level::Error);
    assert!(lint::has_errors(&findings));
}

#[test]
fn title_duplicate_names_the_other_page() {
    let findings = lint_folder("tests/fixtures/lint/title-duplicate/bad", false);
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].page, "boil-water-again.md");
    assert!(findings[0].message.contains("boil-water.md"));
}

fn lint_one(text: &str, stale_days: i64) -> Vec<&'static str> {
    let options = Options {
        strict: false,
        stale_days,
        today: today(),
    };
    lint::lint(&[parse_page("page.md", text)], &options, &|_| true)
        .iter()
        .map(|finding| finding.rule)
        .collect()
}

fn page_tested_on(date: &str) -> String {
    format!("---\ntitle: T\nsummary: S.\nowner: o\nlast_tested: {date}\n---\n\nBody.\n")
}

#[test]
fn a_future_date_is_invalid_with_one_day_of_slack() {
    // Today is 2026-12-31 UTC; a writer east of UTC may already be on the 1st.
    assert_eq!(lint_one(&page_tested_on("2027-01-01"), 90), [] as [&str; 0]);
    assert_eq!(
        lint_one(&page_tested_on("2027-01-02"), 90),
        ["last-tested-invalid"]
    );
}

#[test]
fn stale_days_sets_the_limit() {
    // 2026-10-02 is exactly 90 days before 2026-12-31.
    assert_eq!(lint_one(&page_tested_on("2026-10-02"), 90), [] as [&str; 0]);
    assert_eq!(
        lint_one(&page_tested_on("2026-10-01"), 90),
        ["last-tested-stale"]
    );
    assert_eq!(
        lint_one(&page_tested_on("2026-10-01"), 365),
        [] as [&str; 0]
    );
}

#[test]
fn a_non_date_value_is_invalid() {
    assert_eq!(
        lint_one(&page_tested_on("last Tuesday"), 90),
        ["last-tested-invalid"]
    );
    assert_eq!(
        lint_one(&page_tested_on("20261230"), 90),
        ["last-tested-invalid"]
    );
}

#[test]
fn findings_are_sorted_by_page_then_rule_and_counted() {
    let options = Options {
        strict: false,
        stale_days: 90,
        today: today(),
    };
    let pages = [
        parse_page("b.md", "# B\n\nText with a [link](gone.md).\n"),
        parse_page("a.md", "No heading here.\n"),
    ];
    let findings = lint::lint(&pages, &options, &|_| false);
    let seen: Vec<(&str, &str)> = findings
        .iter()
        .map(|finding| (finding.page.as_str(), finding.rule))
        .collect();
    assert_eq!(
        seen,
        [
            ("a.md", "last-tested-missing"),
            ("a.md", "owner-missing"),
            ("a.md", "summary-fallback"),
            ("a.md", "title-missing"),
            ("b.md", "last-tested-missing"),
            ("b.md", "link-broken"),
            ("b.md", "owner-missing"),
            ("b.md", "summary-fallback"),
        ]
    );
    let report = lint::render(&findings, 2);
    assert!(report.starts_with("warning last-tested-missing a.md: "));
    assert!(report.ends_with("2 errors, 6 warnings in 2 pages.\n"));
}
