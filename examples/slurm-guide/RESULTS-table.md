# Fingerpost compare: baseline → after

Before: 2026-12-31 · anthropic claude-haiku-5-5 · prompts v1 · 6 pages · 13 questions
After: 2026-12-31 · anthropic claude-haiku-5-5 · prompts v1 · 6 pages · 13 questions

Routing: 9/13 → 11/13
Answers: 9/10 → 9/11

3 of 13 questions changed status. Those rows come first.

| ID | Question | Routing before | Routing after | Answer before | Answer after |
|---|---|---|---|---|---|
| q07 | What is Slurm? | miss | miss | unchecked | not_found |
| q10 | My job is too slow | miss | hit | not_found | not_found |
| q12 | No output is shown | miss | hit | pass | pass |
| q01 | How do I submit a job in Slurm? | hit | hit | pass | pass |
| q02 | Where is my job? | hit | hit | pass | pass |
| q03 | My job seems to be not executing? | hit | hit | pass | pass |
| q04 | How do I cancel? | hit | hit | pass | pass |
| q05 | My job failed. | hit | hit | pass | pass |
| q06 | I don't understand partitions. | hit | hit | pass | pass |
| q08 | When will the new version release? | hit | hit | skipped | skipped |
| q09 | Why is there a job error? | hit | hit | pass | pass |
| q11 | How do I find my gpus | error | error | skipped | skipped |
| q13 | Where is my work? | hit | hit | pass | pass |

## Cards that changed

| Page | Field | Before | After |
|---|---|---|---|
| check-job-status.md | summary | Use squeue to see jobs that are waiting or running, and sacct to see how a finished job ended. | See whether a job is waiting, running, or finished, including when squeue shows nothing, using squeue for current jobs and sacct for finished ones. |
| find-out-why-a-job-is-waiting.md | summary | Read the reason Slurm gives for a pending job with squeue and scontrol show job. | Find out why a job is slow to start or stuck in the queue by reading the reason Slurm gives for a pending job with squeue and scontrol show job. |

## Misses after

- q07 routing: expected run-a-first-job.md, chose no page.
- q07 answer: the model replied NOT_FOUND for run-a-first-job.md.
- q10 answer: the model replied NOT_FOUND for find-out-why-a-job-is-waiting.md.
- q11 routing: error, malformed output twice.

## Warnings

None.

13 questions is a small sample. Each question ran once in each run; model output
can vary between runs.
