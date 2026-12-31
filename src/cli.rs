//! Argument parsing and dispatch. This is an edge module: it reads files and
//! the clock, then hands plain values to the pure modules.

use crate::date::Date;
use crate::files;
use crate::lint;
use crate::pages::{self, Page};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Exit code when lint finds errors.
pub const EXIT_LINT_ERRORS: u8 = 1;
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

Options:
  --strict          lint: report every warning as an error.
  --stale-days <n>  lint: days before `last_tested` counts as stale. Default 90.
  --exclude <path>  Leave out a path relative to the docs root. May repeat. A
                    value ending in `/` is a folder; any other value is one
                    file. `node_modules` and folders whose names start with
                    `.` are always left out.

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

    /// The command line itself was wrong.
    fn usage_error(message: impl AsRef<str>) -> Self {
        Self {
            code: EXIT_USAGE,
            stdout: String::new(),
            stderr: format!(
                "fingerpost: {}\nRun `fingerpost --help` to see the commands and their options.\n",
                message.as_ref()
            ),
        }
    }

    /// The command line was fine, but an input could not be used.
    fn input_error(message: impl AsRef<str>) -> Self {
        Self {
            code: EXIT_USAGE,
            stdout: String::new(),
            stderr: format!("fingerpost: {}\n", message.as_ref()),
        }
    }
}

/// Runs the CLI over the arguments that follow the program name.
pub fn run(args: &[String]) -> Outcome {
    let Some(first) = args.first() else {
        return Outcome::usage_error("no command given.");
    };
    let rest = &args[1..];
    match first.as_str() {
        "--help" | "-h" => Outcome::ok(USAGE),
        "--version" | "-V" => Outcome::ok(format!("fingerpost {VERSION}\n")),
        "lint" => lint_command(rest),
        "cards" => cards_command(rest),
        name if COMMANDS.contains(&name) => {
            Outcome::usage_error(format!("the `{name}` command is not built yet."))
        }
        other => Outcome::usage_error(format!("unknown command `{other}`.")),
    }
}

fn lint_command(args: &[String]) -> Outcome {
    let parsed = match parse("lint", args, &["--strict"], &["--stale-days", "--exclude"]) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [root] = parsed.positionals.as_slice() else {
        return Outcome::usage_error("`lint` takes one docs root: fingerpost lint <docs-root>.");
    };
    let stale_days = match parsed.values("--stale-days").last() {
        None => lint::DEFAULT_STALE_DAYS,
        Some(written) => match written.parse::<i64>() {
            Ok(days) if days >= 0 => days,
            _ => {
                return Outcome::usage_error(format!(
                    "`--stale-days` is `{written}`. Give a whole number of days, 0 or more."
                ));
            }
        },
    };

    let root = Path::new(root);
    let pages = match load_pages(root, &parsed.values("--exclude")) {
        Ok(pages) => pages,
        Err(message) => return Outcome::input_error(message),
    };
    let options = lint::Options {
        strict: parsed.has("--strict"),
        stale_days,
        today: today_utc(),
    };
    let findings = lint::lint(&pages, &options, &|relative| {
        files::exists_under(root, relative)
    });
    Outcome {
        code: if lint::has_errors(&findings) {
            EXIT_LINT_ERRORS
        } else {
            0
        },
        stdout: lint::render(&findings, pages.len()),
        stderr: String::new(),
    }
}

fn cards_command(args: &[String]) -> Outcome {
    let parsed = match parse("cards", args, &[], &["--exclude"]) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [root] = parsed.positionals.as_slice() else {
        return Outcome::usage_error("`cards` takes one docs root: fingerpost cards <docs-root>.");
    };
    let pages = match load_pages(Path::new(root), &parsed.values("--exclude")) {
        Ok(pages) => pages,
        Err(message) => return Outcome::input_error(message),
    };
    let untitled: Vec<&str> = pages
        .iter()
        .filter(|page| page.title.is_none())
        .map(|page| page.id.as_str())
        .collect();
    let stderr = if untitled.is_empty() {
        String::new()
    } else {
        format!(
            "fingerpost: left out, because they have no title: {}. Run `fingerpost lint` for details.\n",
            untitled.join(", ")
        )
    };
    Outcome {
        code: 0,
        stdout: pages::render_cards(&pages::build_cards(&pages)),
        stderr,
    }
}

fn load_pages(root: &Path, excludes: &[String]) -> Result<Vec<Page>, String> {
    let sources = files::read_docs(root, excludes)?;
    if sources.is_empty() {
        return Err(format!(
            "no `.md` files under `{}`. Check the docs root and any `--exclude` values.",
            root.display()
        ));
    }
    Ok(sources
        .iter()
        .map(|(id, text)| pages::parse_page(id, text))
        .collect())
}

fn today_utc() -> Date {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    Date::from_unix_seconds(seconds)
}

enum Parsed {
    Help,
    Args(Args),
}

#[derive(Default)]
struct Args {
    positionals: Vec<String>,
    switches: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    fn has(&self, switch: &str) -> bool {
        self.switches.iter().any(|seen| seen == switch)
    }

    fn values(&self, option: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(name, _)| name == option)
            .map(|(_, value)| value.clone())
            .collect()
    }
}

/// Splits a command's arguments into positionals, switches (`--strict`), and
/// options that take a value (`--exclude drafts/` or `--exclude=drafts/`).
fn parse(
    command: &str,
    args: &[String],
    switches: &[&str],
    options: &[&str],
) -> Result<Parsed, String> {
    let mut parsed = Args::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        index += 1;
        if arg == "--help" || arg == "-h" {
            return Ok(Parsed::Help);
        }
        if arg == "--" {
            parsed.positionals.extend(args[index..].iter().cloned());
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            parsed.positionals.push(arg.clone());
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        if switches.contains(&name) {
            if inline.is_some() {
                return Err(format!("`{name}` does not take a value."));
            }
            parsed.switches.push(name.to_string());
        } else if options.contains(&name) {
            let value = match inline {
                Some(value) => value,
                None => {
                    let value = args
                        .get(index)
                        .ok_or_else(|| format!("`{name}` needs a value after it."))?;
                    index += 1;
                    value.clone()
                }
            };
            parsed.options.push((name.to_string(), value));
        } else {
            return Err(format!("`{command}` has no option `{name}`."));
        }
    }
    Ok(Parsed::Args(parsed))
}
