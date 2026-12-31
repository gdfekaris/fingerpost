mod common;

use common::{DOCS_GOOD, FakeProvider, QUESTIONS, args, temp_dir};
use fingerpost::cli::{COMMANDS, EXIT_LINT_ERRORS, EXIT_USAGE, Env, VERSION, run, run_with};
use fingerpost::provider::Provider;
use fingerpost::provider::anthropic::Anthropic;
use std::time::Duration;

/// 2026-12-31 19:02:11 UTC.
const NOW: u64 = 1_798_675_200 + 19 * 3_600 + 2 * 60 + 11;

fn env(provider: Option<Box<dyn Provider>>) -> Env {
    Env {
        api_key: None,
        model: None,
        now_unix: NOW,
        provider,
        progress: false,
    }
}

fn nine_replies() -> Option<Box<dyn Provider>> {
    Some(Box::new(FakeProvider::replying(&[
        "{\"choice\": 1}",
        "Add 30 g of citric acid.",
        "{\"choice\": 2}",
        "Use part number KF-20.",
        "{\"choice\": 3}",
        "The longest setting is 60 minutes.",
        "{\"choice\": null}",
        "{\"choice\": 2}",
        "Descale it.",
    ])))
}

#[test]
fn help_lists_the_five_commands() {
    let outcome = run(&args(&["--help"]));
    assert_eq!(outcome.code, 0);
    assert!(outcome.stderr.is_empty());
    for command in COMMANDS {
        assert!(
            outcome.stdout.contains(&format!("fingerpost {command} ")),
            "usage is missing `{command}`"
        );
    }
}

#[test]
fn version_prints_the_package_version() {
    let outcome = run(&args(&["--version"]));
    assert_eq!(outcome.code, 0);
    assert_eq!(outcome.stdout, format!("fingerpost {VERSION}\n"));
}

#[test]
fn no_command_is_a_usage_error() {
    let outcome = run(&[]);
    assert_eq!(outcome.code, EXIT_USAGE);
    assert!(outcome.stdout.is_empty());
    assert!(outcome.stderr.contains("--help"));
}

#[test]
fn unknown_command_is_named_in_the_error() {
    let outcome = run(&args(&["polish"]));
    assert_eq!(outcome.code, EXIT_USAGE);
    assert!(outcome.stderr.contains("`polish`"));
}

#[test]
fn lint_exits_0_on_clean_pages() {
    // A large --stale-days keeps this test true as the fixture dates age.
    let outcome = run(&args(&[
        "lint",
        "tests/fixtures/docs-good",
        "--stale-days",
        "100000",
    ]));
    assert_eq!(outcome.code, 0, "{}", outcome.stdout);
    assert_eq!(outcome.stdout, "0 errors, 0 warnings in 3 pages.\n");
}

#[test]
fn lint_exits_1_on_an_error() {
    let outcome = run(&args(&["lint", "tests/fixtures/lint/link-broken/bad"]));
    assert_eq!(outcome.code, EXIT_LINT_ERRORS);
    assert!(
        outcome
            .stdout
            .starts_with("error link-broken boil-water.md: ")
    );
    assert!(outcome.stdout.ends_with("1 error, 0 warnings in 1 page.\n"));
}

#[test]
fn lint_exits_0_on_warnings_unless_strict() {
    let folder = "tests/fixtures/lint/owner-missing/bad";
    let relaxed = run(&args(&["lint", folder, "--stale-days=100000"]));
    assert_eq!(relaxed.code, 0);
    assert!(
        relaxed
            .stdout
            .starts_with("warning owner-missing boil-water.md: ")
    );

    let strict = run(&args(&["lint", folder, "--strict", "--stale-days=100000"]));
    assert_eq!(strict.code, EXIT_LINT_ERRORS);
    assert!(
        strict
            .stdout
            .starts_with("error owner-missing boil-water.md: ")
    );
}

#[test]
fn exclude_leaves_out_a_file_or_a_folder() {
    let root = "tests/fixtures/lint/title-duplicate";
    let both = run(&args(&["cards", root]));
    assert_eq!(both.stdout.lines().count(), 4);

    let no_folder = run(&args(&["cards", root, "--exclude", "bad/"]));
    assert_eq!(no_folder.stdout.lines().count(), 2);

    let no_file = run(&args(&["cards", root, "--exclude", "bad/boil-water.md"]));
    assert_eq!(no_file.stdout.lines().count(), 3);
}

#[test]
fn cards_prints_three_numbered_cards() {
    let outcome = run(&args(&["cards", "tests/fixtures/docs-good"]));
    assert_eq!(outcome.code, 0);
    assert!(outcome.stderr.is_empty());
    let lines: Vec<&str> = outcome.stdout.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("[1] Descale the kettle — "));
    assert!(lines[2].starts_with("[3] Set the keep-warm timer — "));
}

#[test]
fn cards_names_pages_it_leaves_out() {
    let outcome = run(&args(&["cards", "tests/fixtures/lint/title-missing/bad"]));
    assert_eq!(outcome.code, 0);
    assert!(outcome.stdout.is_empty());
    assert!(outcome.stderr.contains("boil-water.md"));
}

#[test]
fn bad_input_exits_2_and_names_the_problem() {
    let missing = run(&args(&["lint", "tests/fixtures/no-such-folder"]));
    assert_eq!(missing.code, EXIT_USAGE);
    assert!(missing.stderr.contains("tests/fixtures/no-such-folder"));

    let empty = run(&args(&["lint", "src"]));
    assert_eq!(empty.code, EXIT_USAGE);
    assert!(empty.stderr.contains("no `.md` files"));

    let no_root = run(&args(&["lint"]));
    assert_eq!(no_root.code, EXIT_USAGE);

    let bad_option = run(&args(&["lint", "x", "--fast"]));
    assert_eq!(bad_option.code, EXIT_USAGE);
    assert!(bad_option.stderr.contains("`--fast`"));

    let bad_days = run(&args(&["lint", "x", "--stale-days", "soon"]));
    assert_eq!(bad_days.code, EXIT_USAGE);
    assert!(bad_days.stderr.contains("`soon`"));

    let no_value = run(&args(&["lint", "x", "--exclude"]));
    assert_eq!(no_value.code, EXIT_USAGE);
}

#[test]
fn run_writes_a_run_file_and_prints_the_report() {
    let out = temp_dir("run");
    let out_arg = out.to_str().unwrap();
    let md = out.join("report.md");
    let outcome = run_with(
        &args(&[
            "run",
            DOCS_GOOD,
            "--questions",
            QUESTIONS,
            "--label",
            "before",
            "--out",
            out_arg,
            "--md",
            md.to_str().unwrap(),
        ]),
        env(nine_replies()),
    );
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert!(outcome.stdout.starts_with("# Fingerpost run: before\n\n2026-12-31 · fake claude-haiku-5-5 · prompts v1 · 3 pages · 5 questions\n\nRouting: 5/5\nAnswers: 3/3 checked · 1 unchecked · 1 not applicable\n"));
    assert_eq!(std::fs::read_to_string(&md).unwrap(), outcome.stdout);

    let file = out.join("20261231T190211Z-before.json");
    assert!(outcome.stderr.contains(file.to_str().unwrap()));
    let record = fingerpost::run::from_json(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(record.label, "before");
    assert_eq!(record.started_at, "2026-12-31T19:02:11Z");
    assert_eq!(record.docs_root, DOCS_GOOD);
    assert_eq!(record.questions_file, QUESTIONS);
    assert_eq!(record.totals.route_hit, 5);
    // The fixture folder is inside this repository's work tree.
    assert!(record.git.is_some());

    // `report` prints the same Markdown from the saved file.
    let again = run(&args(&["report", file.to_str().unwrap()]));
    assert_eq!(again.code, 0);
    assert_eq!(again.stdout, outcome.stdout);

    // A run file is a record: a second run in the same second does not replace it.
    let clash = run_with(
        &args(&[
            "run",
            DOCS_GOOD,
            "--questions",
            QUESTIONS,
            "--label",
            "before",
            "--out",
            out_arg,
        ]),
        env(nine_replies()),
    );
    assert_eq!(clash.code, EXIT_USAGE);
    assert!(clash.stderr.contains("never overwritten"));
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn run_takes_the_model_from_the_flag_then_the_environment() {
    let out = temp_dir("model");
    let out_arg = out.to_str().unwrap();
    let base = ["run", DOCS_GOOD, "--questions", QUESTIONS, "--out", out_arg];

    let mut from_env = env(nine_replies());
    from_env.model = Some("model-from-env".to_string());
    let outcome = run_with(&args(&[&base[..], &["--label", "a"]].concat()), from_env);
    assert!(outcome.stdout.contains("fake model-from-env"));

    let mut both = env(nine_replies());
    both.model = Some("model-from-env".to_string());
    let outcome = run_with(
        &args(&[&base[..], &["--label", "b", "--model", "model-from-flag"]].concat()),
        both,
    );
    assert!(outcome.stdout.contains("fake model-from-flag"));
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn run_stops_before_any_call_when_input_is_wrong() {
    let out = temp_dir("stops");
    let out_arg = out.to_str().unwrap();

    // No key and no provider.
    let no_key = run_with(
        &args(&["run", DOCS_GOOD, "--questions", QUESTIONS, "--out", out_arg]),
        env(None),
    );
    assert_eq!(no_key.code, EXIT_USAGE);
    assert!(no_key.stderr.contains("ANTHROPIC_API_KEY is not set"));

    // A provider whose script is empty would panic if it were called.
    let untouched = || -> Option<Box<dyn Provider>> { Some(Box::new(FakeProvider::replying(&[]))) };

    let no_questions = run_with(
        &args(&["run", DOCS_GOOD, "--out", out_arg]),
        env(untouched()),
    );
    assert_eq!(no_questions.code, EXIT_USAGE);
    assert!(no_questions.stderr.contains("--questions"));

    let missing_file = run_with(
        &args(&[
            "run",
            DOCS_GOOD,
            "--questions",
            "tests/fixtures/none.yaml",
            "--out",
            out_arg,
        ]),
        env(untouched()),
    );
    assert_eq!(missing_file.code, EXIT_USAGE);
    assert!(missing_file.stderr.contains("tests/fixtures/none.yaml"));

    let bad_label = run_with(
        &args(&[
            "run",
            DOCS_GOOD,
            "--questions",
            QUESTIONS,
            "--label",
            "be fore",
            "--out",
            out_arg,
        ]),
        env(untouched()),
    );
    assert_eq!(bad_label.code, EXIT_USAGE);
    assert!(bad_label.stderr.contains("`be fore`"));

    // The questions name pages of docs-good, which this docs root lacks.
    let wrong_pages = run_with(
        &args(&[
            "run",
            "tests/fixtures/lint/link-broken/good",
            "--questions",
            QUESTIONS,
            "--out",
            out_arg,
        ]),
        env(untouched()),
    );
    assert_eq!(wrong_pages.code, EXIT_USAGE);
    assert!(
        wrong_pages
            .stderr
            .contains("question `q01`: the page `descale-the-kettle.md`")
    );
    assert!(wrong_pages.stderr.contains("No model call was made."));

    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        0,
        "no run file is written"
    );
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn the_api_key_never_reaches_the_run_file_or_the_output() {
    const FAKE_KEY: &str = "sk-ant-test-KNOWN-FAKE-KEY-0123456789";
    let out = temp_dir("key");
    // Nothing listens on this local port, so every call fails on this machine
    // and the run records nine errors.
    let provider = Anthropic::new(FAKE_KEY, "claude-haiku-5-5")
        .with_base_url("http://127.0.0.1:9")
        .with_retry_wait(Duration::ZERO);
    let mut with_key = env(Some(Box::new(provider)));
    with_key.api_key = Some(FAKE_KEY.to_string());

    let outcome = run_with(
        &args(&[
            "run",
            DOCS_GOOD,
            "--questions",
            QUESTIONS,
            "--out",
            out.to_str().unwrap(),
        ]),
        with_key,
    );
    assert_eq!(outcome.code, 0);
    let file = std::fs::read_to_string(out.join("20261231T190211Z-run.json")).unwrap();
    assert!(file.contains("\"provider\": \"anthropic\""));
    assert!(file.contains("\"route_error\": 5"));
    assert!(file.contains("network error"));
    for text in [&file, &outcome.stdout, &outcome.stderr] {
        assert!(!text.contains(FAKE_KEY));
        assert!(!text.contains("KNOWN-FAKE"));
    }
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn report_rejects_a_file_that_is_not_a_run() {
    let missing = run(&args(&["report", "tests/fixtures/runs/none.json"]));
    assert_eq!(missing.code, EXIT_USAGE);
    assert!(missing.stderr.contains("tests/fixtures/runs/none.json"));

    let not_a_run = run(&args(&["report", QUESTIONS]));
    assert_eq!(not_a_run.code, EXIT_USAGE);
    assert!(not_a_run.stderr.contains("is not a Fingerpost run file"));

    let none = run(&args(&["report"]));
    assert_eq!(none.code, EXIT_USAGE);
}
