mod common;

use common::{after_run, args, assert_matches_file, before_run, temp_dir};
use fingerpost::cli::{EXIT_USAGE, run};
use fingerpost::report::render_compare;

const BEFORE: &str = "tests/fixtures/runs/before.json";
const AFTER: &str = "tests/fixtures/runs/after.json";

#[test]
fn compare_matches_the_expected_markdown() {
    let markdown = render_compare(&before_run(), &after_run());
    assert_matches_file("tests/fixtures/runs/compare.md", &markdown);

    assert!(markdown.contains("Routing: 2/5 → 5/5\n"));
    assert!(markdown.contains("Answers: 1/3 → 3/3\n"));
    assert!(
        markdown.contains(
            "| descale-the-kettle.md | title | Kettle maintenance | Descale the kettle |\n"
        )
    );
    assert!(markdown.contains("## Warnings\n\nNone.\n"));
}

#[test]
fn rows_that_changed_status_come_first() {
    let markdown = render_compare(&before_run(), &after_run());
    let ids: Vec<&str> = markdown
        .lines()
        .filter_map(|line| line.strip_prefix("| q"))
        .map(|rest| &rest[..2])
        .collect();
    // q05's answer is unchecked in both runs, but its routing changed, so
    // every question changed here.
    assert_eq!(ids, ["01", "02", "03", "04", "05"]);

    let same = render_compare(&after_run(), &after_run());
    assert!(same.contains("0 of 5 questions changed status."));
    assert!(same.contains("## Cards that changed\n\nNone.\n"));

    let mut partly = before_run();
    partly.results[1] = after_run().results[1].clone();
    let markdown = render_compare(&partly, &after_run());
    let first_row = markdown
        .lines()
        .find(|line| line.starts_with("| q"))
        .unwrap();
    assert!(first_row.starts_with("| q01 "));
    let last_row = markdown
        .lines()
        .rfind(|line| line.starts_with("| q"))
        .unwrap();
    assert!(
        last_row.starts_with("| q02 "),
        "the unchanged row comes last"
    );
}

#[test]
fn compare_warns_when_the_runs_are_not_like_for_like() {
    let before = before_run();
    let mut after = after_run();
    after.questions_hash = format!("sha256:{}", "0".repeat(64));
    after.model = "another-model".to_string();
    after.prompt_version = 2;
    after.cards.remove(2);
    after.cards.push(fingerpost::pages::Card {
        page: "boil-water.md".to_string(),
        title: "Boil water".to_string(),
        summary: None,
        title_source: fingerpost::pages::Source::Fallback,
        summary_source: fingerpost::pages::Source::None,
    });
    after.results.remove(4);
    after.totals = fingerpost::run::totals(&after.results);

    let markdown = render_compare(&before, &after);
    assert_matches_file("tests/fixtures/runs/compare-warnings.md", &markdown);

    assert!(
        markdown
            .contains("- The two runs used different question sets (the questions hashes differ)")
    );
    assert!(
        markdown.contains("- The two runs used different models: fake-model and another-model.\n")
    );
    assert!(markdown.contains("- The two runs used different prompts: v1 and v2.\n"));
    assert!(markdown.contains(
        "- The page set-the-keep-warm-timer.md is in the before run and not in the after run.\n"
    ));
    assert!(
        markdown
            .contains("- The page boil-water.md is in the after run and not in the before run.\n")
    );
    assert!(markdown.contains("| q05 | my water tastes chalky | miss | — | unchecked | — |\n"));
    assert!(markdown.contains("5 questions and 4 questions are a small sample."));
}

#[test]
fn the_compare_command_prints_and_writes_the_markdown() {
    let out = temp_dir("compare");
    let md = out.join("table.md");
    let outcome = run(&args(&[
        "compare",
        BEFORE,
        AFTER,
        "--md",
        md.to_str().unwrap(),
    ]));
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert_eq!(
        outcome.stdout,
        std::fs::read_to_string("tests/fixtures/runs/compare.md").unwrap()
    );
    assert_eq!(std::fs::read_to_string(&md).unwrap(), outcome.stdout);
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn the_compare_command_needs_two_run_files() {
    let one = run(&args(&["compare", BEFORE]));
    assert_eq!(one.code, EXIT_USAGE);
    assert!(one.stderr.contains("two run files"));

    let missing = run(&args(&["compare", BEFORE, "tests/fixtures/runs/none.json"]));
    assert_eq!(missing.code, EXIT_USAGE);
    assert!(missing.stderr.contains("tests/fixtures/runs/none.json"));
}
