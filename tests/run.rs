mod common;

use common::{FakeProvider, after_run, assert_matches_file, before_run, load, question};
use fingerpost::report::render_report;
use fingerpost::run::{self, RunInfo, Totals};

/// The keys at one indent level of pretty-printed JSON, in file order.
fn keys_at(json: &str, indent: usize) -> Vec<String> {
    let prefix = format!("{}\"", " ".repeat(indent));
    let mut keys = Vec::new();
    for line in json.lines() {
        if let Some(rest) = line.strip_prefix(&prefix)
            && let Some((key, _)) = rest.split_once("\":")
            && !keys.iter().any(|seen| seen == key)
        {
            keys.push(key.to_string());
        }
    }
    keys
}

#[test]
fn the_run_file_keeps_the_key_order_of_the_spec() {
    let json = run::to_json(&before_run());
    assert_eq!(
        keys_at(&json, 2),
        [
            "fingerpost",
            "prompt_version",
            "label",
            "started_at",
            "docs_root",
            "git",
            "provider",
            "model",
            "provider_notes",
            "questions_file",
            "questions_hash",
            "cards",
            "results",
            "totals",
        ]
    );
    assert_eq!(
        keys_at(&json, 4),
        [
            "commit",
            "dirty",
            "questions",
            "route_hit",
            "route_error",
            "answer_checked",
            "answer_pass",
            "answer_unchecked",
            "answer_skipped",
        ]
    );
    assert_eq!(
        keys_at(&json, 6),
        [
            "page",
            "title",
            "summary",
            "title_source",
            "summary_source",
            "id",
            "ask",
            "route",
            "answer",
        ]
    );
    assert_eq!(
        keys_at(&json, 8),
        ["status", "chosen", "raw", "missing", "text"]
    );
    assert!(json.ends_with("}\n"));
}

#[test]
fn totals_count_each_status() {
    assert_eq!(
        before_run().totals,
        Totals {
            questions: 5,
            route_hit: 2,
            route_error: 0,
            answer_checked: 3,
            answer_pass: 1,
            answer_unchecked: 1,
            answer_skipped: 1,
        }
    );
    assert_eq!(
        after_run().totals,
        Totals {
            questions: 5,
            route_hit: 5,
            route_error: 0,
            answer_checked: 3,
            answer_pass: 3,
            answer_unchecked: 1,
            answer_skipped: 1,
        }
    );
}

#[test]
fn the_record_names_the_provider_the_prompts_and_the_questions() {
    let record = before_run();
    assert_eq!(record.fingerpost, env!("CARGO_PKG_VERSION"));
    assert_eq!(record.prompt_version, 1);
    assert_eq!(record.provider, "fake");
    assert_eq!(record.model, "fake-model");
    assert!(record.questions_hash.starts_with("sha256:"));
    assert_eq!(record.questions_hash, after_run().questions_hash);
    assert_eq!(record.cards.len(), 3);
    assert_eq!(record.cards[0].title, "Kettle maintenance");
    assert_eq!(record.results[2].route.raw, "{\"choice\": 3}");
}

#[test]
fn a_run_file_reads_back_as_the_same_record() {
    for record in [before_run(), after_run()] {
        assert_eq!(run::from_json(&run::to_json(&record)).unwrap(), record);
    }
    assert!(run::from_json("{\"label\": \"x\"}").is_err());
}

#[test]
fn the_saved_fixture_runs_match_what_the_code_writes() {
    assert_matches_file(
        "tests/fixtures/runs/before.json",
        &run::to_json(&before_run()),
    );
    assert_matches_file(
        "tests/fixtures/runs/after.json",
        &run::to_json(&after_run()),
    );
}

#[test]
fn reports_match_the_expected_markdown() {
    for name in ["before", "after"] {
        let json = std::fs::read_to_string(format!("tests/fixtures/runs/{name}.json")).unwrap();
        let record = run::from_json(&json).unwrap();
        assert_matches_file(
            &format!("tests/fixtures/runs/{name}.report.md"),
            &render_report(&record),
        );
    }
}

#[test]
fn errors_are_counted_listed_and_given_a_reason() {
    let pages = load("tests/fixtures/docs-good");
    let questions = [
        question(
            "q1",
            "scale | flakes",
            &["descale-the-kettle.md"],
            &["citric"],
        ),
        question("q2", "coffee", &[], &[]),
    ];
    let mut provider = FakeProvider::scripted(vec![
        Ok("page one".to_string()),
        Ok("page one again".to_string()),
        Err("HTTP 529 overloaded_error: Overloaded.".to_string()),
        Ok("{\"choice\": null}".to_string()),
    ]);
    let info = RunInfo {
        label: "errors".to_string(),
        started_at: "2026-12-31T19:02:11Z".to_string(),
        docs_root: "docs".to_string(),
        git: None,
        model: "fake-model".to_string(),
        questions_file: "q.yaml".to_string(),
    };
    let mut seen = Vec::new();
    let record = run::run(
        &mut provider,
        &pages,
        &questions,
        info,
        &mut |result, done, total| {
            seen.push((result.id.clone(), done, total));
        },
    );
    assert_eq!(seen, [("q1".to_string(), 1, 2), ("q2".to_string(), 2, 2)]);
    assert_eq!(record.totals.route_error, 1);
    assert_eq!(record.totals.answer_checked, 0);

    let json = run::to_json(&record);
    assert!(json.contains("\"git\": null"));
    assert!(json.contains("\"reason\": \"malformed output twice\""));

    let report = render_report(&record);
    assert!(report.contains("Routing: 1/2\n"));
    assert!(report.contains("Answers: 0/0 checked · 0 unchecked · 1 not applicable\n"));
    assert!(report.contains("Errors: 1 routing · 1 answer\n"));
    assert!(
        report.contains("| q1 | scale \\| flakes | descale-the-kettle.md | — | error | error |")
    );
    assert!(report.contains("- q1 routing: error, malformed output twice.\n"));
    assert!(report.contains(
        "- q1 answer: error, provider failure: HTTP 529 overloaded_error: Overloaded.\n"
    ));
    assert!(report.contains("2 questions is a small sample."));
}

#[test]
fn labels_and_file_names_follow_the_spec() {
    assert_eq!(
        run::file_name("20261231T190211Z", "before"),
        "20261231T190211Z-before.json"
    );
    for good in ["run", "before", "after-2", "a_b", "X9"] {
        assert!(run::is_valid_label(good), "{good}");
    }
    for bad in ["", "a b", "a/b", "é", "a.b"] {
        assert!(!run::is_valid_label(bad), "{bad}");
    }
}
