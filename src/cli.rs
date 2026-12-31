//! Argument parsing and dispatch.

/// Exit code for bad usage, unreadable input, or an invalid question set.
pub const EXIT_USAGE: u8 = 2;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const COMMANDS: [&str; 5] = ["lint", "cards", "run", "report", "compare"];

pub const USAGE: &str = "\
Fingerpost tests a folder of Markdown documentation against a list of
questions written in a reader's own words.

Usage:
  fingerpost lint    <docs-root> [--strict] [--stale-days <n>] [--exclude <path>]...
  fingerpost cards   <docs-root> [--exclude <path>]...
  fingerpost run     <docs-root> --questions <file> [--label <name>] [--out <dir>]
                     [--model <id>] [--md <file>] [--exclude <path>]...
  fingerpost report  <run.json> [--md <file>]
  fingerpost compare <before.json> <after.json> [--md <file>]
  fingerpost --help | --version

Commands:
  lint     Check page titles, summaries, owners, dates, and links. No model.
  cards    Print the numbered card list exactly as the routing prompt shows it.
  run      Run the routing and answer checks, write a run file, print the report.
  report   Print the report for a saved run.
  compare  Print a before-and-after report for two saved runs.

Exit codes:
  0  success
  1  lint found errors
  2  bad usage, unreadable input, or an invalid question set
";

/// What a command produced. `main` prints it and exits; tests read it.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    fn ok(stdout: impl Into<String>) -> Self {
        Self {
            code: 0,
            stdout: stdout.into(),
            stderr: String::new(),
        }
    }

    fn usage_error(message: impl AsRef<str>) -> Self {
        Self {
            code: EXIT_USAGE,
            stdout: String::new(),
            stderr: format!(
                "fingerpost: {}\nRun `fingerpost --help` to see the commands.\n",
                message.as_ref()
            ),
        }
    }
}

/// Runs the CLI over the arguments that follow the program name.
pub fn run(args: &[String]) -> Outcome {
    let Some(first) = args.first() else {
        return Outcome::usage_error("no command given.");
    };
    match first.as_str() {
        "--help" | "-h" => Outcome::ok(USAGE),
        "--version" | "-V" => Outcome::ok(format!("fingerpost {VERSION}\n")),
        name if COMMANDS.contains(&name) => {
            Outcome::usage_error(format!("the `{name}` command is not built yet."))
        }
        other => Outcome::usage_error(format!("unknown command `{other}`.")),
    }
}
