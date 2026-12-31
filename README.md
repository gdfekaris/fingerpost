# Fingerpost

A command-line test for Markdown documentation.

Fingerpost takes a folder of pages and a list of questions written in a
reader's own words. For each question it checks two things. Does a language
model that sees only each page's title and summary pick the right page? Does
that page then give an answer that contains what it should? It also checks
each page's metadata.

On the worked example, a six-page Slurm guide with 13 questions, two reworded
summaries moved routing from 9/13 to 11/13. One of those two questions then
reached a page that could not answer it, and the answer check caught that.

Fingerpost is a first version. The sample is small, each question runs once,
and the answer check is a string search. The numbers show how the method
works. They do not prove that a set of docs is good.

## Install

Fingerpost is a Rust program. You need Rust 1.88 or later and Git.

```
git clone https://github.com/gdfekaris/fingerpost.git
cd fingerpost
cargo install --path .
fingerpost --help
```

`cargo install` puts the `fingerpost` command in `~/.cargo/bin`. To build
without installing, run `cargo build --release` and use
`target/release/fingerpost`.

The `lint`, `cards`, `report`, and `compare` commands work offline. The `run`
command calls the Anthropic API and needs a key in your shell:

```
export ANTHROPIC_API_KEY="sk-ant-..."
```

Fingerpost reads the key from the environment and nowhere else. It never
writes the key to a run file or a report.

> A run sends the title, summary, and full text of your pages to Anthropic.
> Do not run Fingerpost on pages you are not free to send.

## Use

The examples below use the three kettle pages in `tests/fixtures/docs-good`
and the questions in `tests/fixtures/questions.yaml`.

### Check page metadata: `lint`

```
fingerpost lint <docs-root> [--strict] [--stale-days <n>] [--exclude <path>]...
```

`lint` needs no model. It prints one line per finding, then a count:

```
$ fingerpost lint tests/fixtures/lint/link-broken/bad
error link-broken boil-water.md: the link `pour-water.md` points to pour-water.md, which does not exist. Fix the path or remove the link.
1 error, 0 warnings in 1 page.
```

| Rule | Level | Fires when |
|---|---|---|
| `front-matter-invalid` | error | The front matter is not valid YAML, or its opening `---` has no closing `---`. |
| `title-missing` | error | The page has no `title` and no level-1 heading. |
| `title-duplicate` | error | Two pages share a title, ignoring case. |
| `summary-missing` | error | The page has no `summary` and no paragraph to fall back on. |
| `summary-fallback` | warning | The summary came from the page's first paragraph. |
| `summary-long` | warning | The summary is over 200 characters. |
| `owner-missing` | warning | The page has no `owner`. |
| `last-tested-missing` | warning | The page has no `last_tested`. |
| `last-tested-invalid` | error | `last_tested` is not a real date, or is in the future. |
| `last-tested-stale` | warning | `last_tested` is more than `--stale-days` days old. The default is 90. |
| `link-broken` | error | A relative link or image points to a file that does not exist. |

`--strict` reports every warning as an error. Links to websites, links that
are only a `#fragment`, and links inside code are not checked.

### See what the model sees: `cards`

```
fingerpost cards <docs-root> [--exclude <path>]...
```

A card is a page's title and summary. The routing check shows the model the
cards and nothing else. `cards` prints them exactly as the model gets them:

```
$ fingerpost cards tests/fixtures/docs-good
[1] Descale the kettle — Remove limescale from the kettle with citric acid so that it boils quickly again.
[2] Replace the filter — Swap the kettle's mesh spout filter for a new one when it is torn or clogged.
[3] Set the keep-warm timer — Keep boiled water hot for up to 60 minutes with the kettle's keep-warm button.
```

### Test the pages against questions: `run`

```
fingerpost run <docs-root> --questions <file> [--label <name>] [--out <dir>]
               [--model <id>] [--md <file>] [--exclude <path>]...
```

For each question, `run` makes two checks:

1. **Routing.** The model sees the cards and picks the page it expects to hold
   the answer, or no page. The result is `hit`, `miss`, or `error`.
2. **Answer.** The model reads the page you named for the question, and only
   that page, and answers. Fingerpost then looks for your `must_say` strings in
   the answer, ignoring case.

| Answer status | Meaning |
|---|---|
| `pass` | Every `must_say` string is in the answer. |
| `fail` | At least one `must_say` string is absent. |
| `not_found` | The model said the page does not answer the question. |
| `unchecked` | The question has no `must_say`. Read the answer yourself. |
| `skipped` | The question's `page` is `none`, so there is no page to read. |
| `error` | The page is over 40,000 characters, or the API call failed. |

```
fingerpost run tests/fixtures/docs-good \
  --questions tests/fixtures/questions.yaml --label before
```

`run` checks the pages and the questions before it makes any call. It then
prints a line per question as it goes, prints the report, and saves a run
file:

- `--label` names the run. Use letters, digits, `-`, and `_`. The default is
  `run`.
- `--out` is the folder for the run file. The default is `fingerpost-runs`.
  The file is named `<UTC timestamp>-<label>.json`. Fingerpost never
  overwrites a run file.
- `--model` sets the model ID. Without it, Fingerpost uses the
  `FINGERPOST_MODEL` environment variable, then `claude-haiku-5-5`.
- `--md` also writes the report to a Markdown file.

`run` exits with `0` however the questions score.

The report shows every count with its total, names the model and the date,
and lists every miss:

```
# Fingerpost run: before

2026-12-31 · fake fake-model · prompts v1 · 3 pages · 5 questions

Routing: 2/5
Answers: 1/3 checked · 1 unchecked · 1 not applicable
```

That sample is from `tests/fixtures/runs/before.report.md`, a scripted test
fixture and not a real model run.

Notes on the model call:

- Fingerpost calls the Anthropic Messages API directly over HTTPS.
- It sends no sampling settings, because the API rejects them. Output can vary
  from one run to the next.
- It turns thinking off. A model that cannot run with thinking off fails every
  question with the API's error message.
- Questions run one at a time. A call that fails on a network error, a rate
  limit, or a server error is retried once.

### Print a saved run again: `report`

```
fingerpost report <run.json> [--md <file>]
```

### Set two runs side by side: `compare`

```
fingerpost compare <before.json> <after.json> [--md <file>]
```

`compare` prints both scores, a row per question with the rows that changed
first, the titles and summaries that changed between the runs, and the misses
that remain:

```
$ fingerpost compare tests/fixtures/runs/before.json tests/fixtures/runs/after.json
# Fingerpost compare: before → after
...
Routing: 2/5 → 5/5
Answers: 1/3 → 3/3
...
## Cards that changed

| Page | Field | Before | After |
|---|---|---|---|
| descale-the-kettle.md | title | Kettle maintenance | Descale the kettle |
```

It warns when the two runs used different questions, models, or prompts, and
when a page is in one run and not the other.

### Leave files out: `--exclude`

`--exclude` takes a path relative to the docs root and may repeat. A value
that ends in `/` leaves out a folder. Any other value leaves out one file.
`node_modules` and folders whose names start with `.` are always left out.

```
fingerpost lint docs --exclude drafts/ --exclude CHANGELOG.md
```

### Exit codes

| Code | Meaning |
|---|---|
| `0` | Success. |
| `1` | `lint` found errors. |
| `2` | Bad usage, unreadable input, or an invalid question set. |

## File formats

### Pages

A page is a `.md` file under the docs root. Its ID is its path from the docs
root, such as `guides/first-job.md`. A page may open with front matter:

```yaml
---
title: Descale the kettle
summary: Remove limescale from the kettle with citric acid so that it boils quickly again.
owner: kitchen-team
last_tested: 2026-12-30
---
```

| Key | Meaning |
|---|---|
| `title` | Names the task or the thing. Shown on the card. |
| `summary` | One sentence. Shown on the card. |
| `owner` | The person or team who answers for the page. |
| `last_tested` | The day every command on the page was last run, as `YYYY-MM-DD`. |

Other keys are ignored.

Fingerpost also works on a plain README with no front matter. The title falls
back to the first level-1 heading. The summary falls back to the first
paragraph of text, cut at 300 characters; headings, lists, tables, code,
HTML, and badge lines are skipped. `lint` warns when a summary is a fallback.
A page with no title is left out of the routing check.

### Question set

A question set is a YAML list:

```yaml
- id: q01
  ask: how do I get rid of the white flakes in my water
  page: descale-the-kettle.md
  must_say: ["citric acid"]

- id: q04
  ask: can I make coffee with it
  page: none

- id: q05
  ask: my water tastes chalky
  page: [descale-the-kettle.md, replace-the-filter.md]
```

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | Unique within the file. |
| `ask` | yes | The question in the reader's own words. |
| `page` | yes | The page ID that should answer it, a list of acceptable page IDs, or `none` when no page should. With a list, the answer check reads the first page. |
| `must_say` | no | Strings that a correct answer contains. |

Any other key is an error, so a misspelled `must_say` cannot pass unnoticed.
Fingerpost reports every problem in the file at once and names the question.

### Run file

A run file is JSON. It records the Fingerpost version, the prompts version,
the label, the start time, the docs root, the Git commit, the provider and
model, a hash of the questions, every card as it was, every result with the
model's reply, and the totals. Treat run files as records: to correct a run,
run it again under a new label.

## Worked example

[`examples/slurm-guide/`](examples/slurm-guide/) holds a short Slurm guide,
its questions, and its runs.

### Findings

Three runs are recorded. The first used six easy questions and scored 6/6,
which said little. Seven harder questions were added. On that set, routing
went from 9/13 to 11/13 after two summaries were reworded, and checked
answers went from 9/10 to 9/11. Two misses were left unfixed, and the runs
exposed one false pass in the tool. [`RESULTS.md`](examples/slurm-guide/RESULTS.md)
lists every miss and every known problem.

### Where SI/AI was used

An Agent was used throughout the generation of this project. Every file has been handled by the agent. Human-in-the-loop design, review, and testing was performed at each stage of development.

Fingerpost itself calls a language model (Haiku). A run sends the text of your pages
to Anthropic.

Integrations with other models will be released in future versions.

## Develop

```
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` makes no call to the API. The tests script the model's replies.

## License

MIT. See [`LICENSE`](LICENSE).
