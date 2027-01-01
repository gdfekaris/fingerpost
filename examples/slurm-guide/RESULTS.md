# Results: the Slurm guide

This file reports three Fingerpost runs on the six pages in [`pages/`](pages/).
All three ran on 2026-12-31 with the model `claude-haiku-5-5` and version 1 of
the prompts. Each question ran once in each run.

The sample is small: 13 questions, one model, one run each. Read the numbers
as a worked example of the method. They do not measure how good the guide is.

## The guide and the questions

The six pages cover a first batch job, job status, waiting jobs, cancelling,
failed jobs, and partitions. Every command and every block of output in them
comes from one recorded session on a Slurm 26.05.5 test cluster that runs in
Docker with one compute node
([slurm-docker-cluster](https://github.com/giovtorres/slurm-docker-cluster)).

[`questions.yaml`](questions.yaml) holds the 13 questions. Each one names the
page that should answer it, or `none`. Ten also name a string that a correct
answer must contain.

## The three runs

| Run | Questions | Routing | Answers checked | Run file |
|---|---|---|---|---|
| `before` | 6 | 6/6 | 6/6 | [`20261231T220714Z-before.json`](runs/20261231T220714Z-before.json) |
| `baseline` | 13 | 9/13 | 9/10 | [`20261231T222457Z-baseline.json`](runs/20261231T222457Z-baseline.json) |
| `after` | 13 | 11/13 | 9/11 | [`20261231T222837Z-after.json`](runs/20261231T222837Z-after.json) |

The first run used six questions, one for each page, and every one passed.
That result says little. Six pages on six different subjects are easy to tell
apart, and each question was close to its page's subject.

Seven harder questions were then added: vaguer wording, symptoms in place of
Slurm's terms, and two questions that no page should answer. The `baseline`
run is the first run of that 13-question set. The `after` run followed two
changes to page summaries and one added sentence. `baseline` and `after` use
the same questions, so they can be compared. The full comparison is in
[`RESULTS-table.md`](RESULTS-table.md).

## What changed between baseline and after

| Page | Change |
|---|---|
| `check-job-status.md` | The summary now names the case where `squeue` shows nothing. |
| `find-out-why-a-job-is-waiting.md` | The summary now says "slow to start or stuck in the queue". One sentence in the first paragraph says the same. |

## The questions that missed

| ID | Question | Baseline | After |
|---|---|---|---|
| q12 | No output is shown | Routed to the failed-job page | Routed to the status page, as expected |
| q10 | My job is too slow | No page chosen | Routed to the waiting page, which then did not answer it |
| q07 | What is Slurm? | No page chosen | No page chosen |
| q11 | How do I find my gpus | Routing error | Routing error |

**q12 was fixed.** The status page's summary did not mention an empty queue.
After the change, the question reached the right page.

**q10 was half fixed, and it shows a limit of the method.** The new summary
draws the question to the waiting page. That page explains why a job has not
started. It does not explain why a job runs slowly, so the model replied
`NOT_FOUND`. A summary can be tuned to win the routing while the page still
lacks the answer. The answer check caught that. The fix is new
content, and none was written.

**q07 was not fixed.** The guide has no page that says what Slurm is. The
question expects the first-job page, and the model chose no page in both runs.
That choice is defensible. The miss remains a gap in the guide.

**q11 is an error in both runs.** The question expects no page. The model
must reply with JSON, and both times it replied with a sentence instead,
twice in a row. Fingerpost does not guess at malformed output, so the result
is `error`. The sentence shows that the model leaned toward the partitions
page, which does mention the `gpu` partition.

## Limits and known problems

- **One false pass in the baseline.** For q12, the model wrote a paragraph
  that contained the required string `squeue` and ended with `NOT_FOUND`.
  Fingerpost treats a reply as not found only when `NOT_FOUND` is the whole
  reply, so it scored a pass. The true baseline answer score is 8/10. The
  tool was left unchanged between the runs so that they stay comparable.
  Version 0.1.1 fixes this: a reply with a line that is exactly `NOT_FOUND`
  now counts as not found. The run files here predate the fix.
- **Output varies between runs.** The first-job page did not change, and q07's
  answer on it went from a short description of Slurm in the baseline to
  `NOT_FOUND` in the after run.
- **The baseline run file records a dirty work tree.** One edit to q13 was
  saved and not yet committed when the run started. The questions that ran
  are the ones in the next commit.
- **The answer check is a string search.** It confirms that an answer
  contains a given string. It does not confirm that the answer is correct.
- **The questions are a blend, made on one afternoon.** Some were written by someone new to Slurm. Others were created by an Agent and then revised. They are not drawn from real support requests.

## How this example was made

A cluster session was run, questions were generated, and three runs were performed. The six pages from the
recording of that session were drafted, proposals for the summary changes after the baseline were generated along with this file. A human was in the loop at review and testing stages for these processes. No run file was edited.
