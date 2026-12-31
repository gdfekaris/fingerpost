use fingerpost::cli::{COMMANDS, EXIT_USAGE, VERSION, run};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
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
