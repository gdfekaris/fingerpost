mod common;

use common::args;
use fingerpost::cli::{COMMANDS, EXIT_LINT_ERRORS, EXIT_USAGE, VERSION, run};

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
