//! Argument parsing and dispatch. This is an edge module: it reads files and
//! the clock, then hands plain values to the pure modules.

use crate::date::{Date, Timestamp};
use crate::files;
use crate::lint;
use crate::pages::{self, Page};
use crate::provider::Provider;
use crate::provider::anthropic::{API_KEY_VARIABLE, Anthropic, DEFAULT_MODEL, MODEL_VARIABLE};
use crate::questions;
use crate::report;
use crate::run::{self, GitState, QuestionResult, RunInfo, RunRecord};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_OUT: &str = "fingerpost-runs";
pub const DEFAULT_LABEL: &str = "run";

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
  --strict            lint: report every warning as an error.
  --stale-days <n>    lint: days before `last_tested` counts as stale. Default 90.
  --questions <file>  run: the question set, a YAML file.
  --label <name>      run: a name for the run. Letters, digits, `-`, `_`.
                      Default `run`.
  --out <dir>         run: where the run file goes. Default `fingerpost-runs`.
  --model <id>        run: the model ID. Default: $FINGERPOST_MODEL, then
                      `claude-haiku-5-5`.
  --md <file>         Also write the printed Markdown to a file.
  --exclude <path>    Leave out a path relative to the docs root. May repeat.
                      A value ending in `/` is a folder; any other value is
                      one file. `node_modules` and folders whose names start
                      with `.` are always left out.

Environment:
  ANTHROPIC_API_KEY   run: the API key. A run sends page text to the model
                      provider.
  FINGERPOST_MODEL    run: the model ID, when --model is not given.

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

/// What the CLI takes from the process around it. Tests pass their own.
pub struct Env {
    /// The value of `ANTHROPIC_API_KEY`.
    pub api_key: Option<String>,
    /// The value of `FINGERPOST_MODEL`.
    pub model: Option<String>,
    /// The time now, in seconds since the Unix epoch.
    pub now_unix: u64,
    /// A provider to use in place of the Anthropic one. Tests set this.
    pub provider: Option<Box<dyn Provider>>,
    /// Print one line per question to stderr while a run is under way.
    pub progress: bool,
}

impl Env {
    pub fn from_process() -> Self {
        let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            api_key: variable(API_KEY_VARIABLE),
            model: variable(MODEL_VARIABLE),
            now_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs()),
            provider: None,
            progress: true,
        }
    }
}

/// Runs the CLI over the arguments that follow the program name.
pub fn run(args: &[String]) -> Outcome {
    run_with(args, Env::from_process())
}

pub fn run_with(args: &[String], env: Env) -> Outcome {
    let Some(first) = args.first() else {
        return Outcome::usage_error("no command given.");
    };
    let rest = &args[1..];
    match first.as_str() {
        "--help" | "-h" => Outcome::ok(USAGE),
        "--version" | "-V" => Outcome::ok(format!("fingerpost {VERSION}\n")),
        "lint" => lint_command(rest, &env),
        "cards" => cards_command(rest),
        "run" => run_command(rest, env),
        "report" => report_command(rest),
        "compare" => compare_command(rest),
        other => Outcome::usage_error(format!("unknown command `{other}`.")),
    }
}

fn lint_command(args: &[String], env: &Env) -> Outcome {
    let parsed = match parse("lint", args, &["--strict"], &["--stale-days", "--exclude"]) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [root] = parsed.positionals.as_slice() else {
        return Outcome::usage_error("`lint` takes one docs root: fingerpost lint <docs-root>.");
    };
    let stale_days = match parsed.last("--stale-days") {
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
        today: Date::from_unix_seconds(env.now_unix),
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

fn run_command(args: &[String], env: Env) -> Outcome {
    let parsed = match parse(
        "run",
        args,
        &[],
        &[
            "--questions",
            "--label",
            "--out",
            "--model",
            "--md",
            "--exclude",
        ],
    ) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [root] = parsed.positionals.as_slice() else {
        return Outcome::usage_error(
            "`run` takes one docs root: fingerpost run <docs-root> --questions <file>.",
        );
    };
    let Some(questions_file) = parsed.last("--questions") else {
        return Outcome::usage_error("`run` needs `--questions <file>`.");
    };
    let label = parsed
        .last("--label")
        .unwrap_or_else(|| DEFAULT_LABEL.to_string());
    if !run::is_valid_label(&label) {
        return Outcome::usage_error(format!(
            "`--label` is `{label}`. Use letters, digits, `-`, and `_` only."
        ));
    }
    let out_dir = PathBuf::from(
        parsed
            .last("--out")
            .unwrap_or_else(|| DEFAULT_OUT.to_string()),
    );

    let pages = match load_pages(Path::new(root), &parsed.values("--exclude")) {
        Ok(pages) => pages,
        Err(message) => return Outcome::input_error(message),
    };
    let questions_text = match fs::read_to_string(&questions_file) {
        Ok(text) => text,
        Err(error) => {
            return Outcome::input_error(format!(
                "cannot read the question set `{questions_file}` ({error}). Check the path given to `--questions`."
            ));
        }
    };
    let page_ids: Vec<&str> = pages.iter().map(|page| page.id.as_str()).collect();
    let questions = match questions::parse_questions(&questions_text, &page_ids) {
        Ok(questions) => questions,
        Err(problems) => {
            return Outcome::input_error(format!(
                "the question set `{questions_file}` is not valid. No model call was made.\n  {}",
                problems.join("\n  ")
            ));
        }
    };

    // Everything above is checked before the key is read or a call is made.
    let model = parsed
        .last("--model")
        .or(env.model)
        .unwrap_or_else(|| DEFAULT_MODEL.to_string());
    let mut provider: Box<dyn Provider> = match (env.provider, env.api_key) {
        (Some(provider), _) => provider,
        (None, Some(key)) => Box::new(Anthropic::new(key, model.clone())),
        (None, None) => {
            return Outcome::input_error(format!(
                "{API_KEY_VARIABLE} is not set. Set it in your shell, then run the command again. No model call was made."
            ));
        }
    };

    let started = Timestamp::from_unix_seconds(env.now_unix);
    let info = RunInfo {
        label: label.clone(),
        started_at: started.iso(),
        docs_root: root.clone(),
        git: git_state(Path::new(root)),
        model,
        questions_file,
    };
    let show_progress = env.progress;
    let mut progress = |result: &QuestionResult, done: usize, total: usize| {
        if show_progress {
            eprintln!(
                "[{done}/{total}] {}: routing {}, answer {}",
                result.id,
                result.route.status.as_str(),
                result.answer.status.as_str()
            );
        }
    };
    let record = run::run(provider.as_mut(), &pages, &questions, info, &mut progress);

    let path = out_dir.join(run::file_name(&started.compact(), &label));
    if let Err(message) = write_run_file(&out_dir, &path, &record) {
        return Outcome::input_error(message);
    }
    let markdown = report::render_report(&record);
    let mut stderr = format!("fingerpost: wrote the run file {}\n", path.display());
    if let Err(message) = write_markdown(parsed.last("--md"), &markdown, &mut stderr) {
        return Outcome::input_error(message);
    }
    Outcome {
        code: 0,
        stdout: markdown,
        stderr,
    }
}

fn report_command(args: &[String]) -> Outcome {
    let parsed = match parse("report", args, &[], &["--md"]) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [file] = parsed.positionals.as_slice() else {
        return Outcome::usage_error("`report` takes one run file: fingerpost report <run.json>.");
    };
    let record = match read_run_file(file) {
        Ok(record) => record,
        Err(message) => return Outcome::input_error(message),
    };
    let markdown = report::render_report(&record);
    let mut stderr = String::new();
    if let Err(message) = write_markdown(parsed.last("--md"), &markdown, &mut stderr) {
        return Outcome::input_error(message);
    }
    Outcome {
        code: 0,
        stdout: markdown,
        stderr,
    }
}

fn compare_command(args: &[String]) -> Outcome {
    let parsed = match parse("compare", args, &[], &["--md"]) {
        Ok(Parsed::Help) => return Outcome::ok(USAGE),
        Ok(Parsed::Args(parsed)) => parsed,
        Err(message) => return Outcome::usage_error(message),
    };
    let [before, after] = parsed.positionals.as_slice() else {
        return Outcome::usage_error(
            "`compare` takes two run files: fingerpost compare <before.json> <after.json>.",
        );
    };
    let (before, after) = match (read_run_file(before), read_run_file(after)) {
        (Ok(before), Ok(after)) => (before, after),
        (Err(message), _) | (_, Err(message)) => return Outcome::input_error(message),
    };
    let markdown = report::render_compare(&before, &after);
    let mut stderr = String::new();
    if let Err(message) = write_markdown(parsed.last("--md"), &markdown, &mut stderr) {
        return Outcome::input_error(message);
    }
    Outcome {
        code: 0,
        stdout: markdown,
        stderr,
    }
}

fn read_run_file(file: &str) -> Result<RunRecord, String> {
    let text = fs::read_to_string(file)
        .map_err(|error| format!("cannot read the run file `{file}` ({error}). Check the path."))?;
    run::from_json(&text).map_err(|error| {
        format!(
            "`{file}` is not a Fingerpost run file ({error}). Pass a file that `fingerpost run` wrote."
        )
    })
}

/// Writes a run file. A run file is a record, so an existing file is never
/// overwritten.
fn write_run_file(out_dir: &Path, path: &Path, record: &RunRecord) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|error| {
        format!(
            "cannot create the folder `{}` ({error}). Pass another folder with `--out`. The run was not saved.",
            out_dir.display()
        )
    })?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!(
                "cannot create the run file `{}` ({error}). Run files are never overwritten: use another `--label` or `--out`. The run was not saved.",
                path.display()
            )
        })?;
    file.write_all(run::to_json(record).as_bytes())
        .map_err(|error| {
            format!(
                "cannot write the run file `{}` ({error}). The run was not saved.",
                path.display()
            )
        })
}

fn write_markdown(
    target: Option<String>,
    markdown: &str,
    stderr: &mut String,
) -> Result<(), String> {
    let Some(target) = target else {
        return Ok(());
    };
    fs::write(&target, markdown).map_err(|error| {
        format!(
            "cannot write the Markdown file `{target}` ({error}). Check the path given to `--md`."
        )
    })?;
    stderr.push_str(&format!("fingerpost: wrote the report {target}\n"));
    Ok(())
}

/// The commit and state of the Git work tree that holds the docs root, or
/// `None` when there is none or `git` is not installed.
fn git_state(root: &Path) -> Option<GitState> {
    let git = |args: &[&str]| -> Option<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let commit = git(&["rev-parse", "--short", "HEAD"])?;
    let dirty = !git(&["status", "--porcelain"])?.is_empty();
    Some(GitState { commit, dirty })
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

    /// The value of an option given once, or the last one given.
    fn last(&self, option: &str) -> Option<String> {
        self.values(option).pop()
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
