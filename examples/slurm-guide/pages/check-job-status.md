---
title: Check the status of a job
summary: See whether a job is waiting, running, or finished, including when squeue shows nothing, using squeue for current jobs and sacct for finished ones.
owner: gdfekaris
last_tested: 2026-12-31
---

# Check the status of a job

Slurm has two commands for this. `squeue` shows jobs that are waiting or
running. `sacct` shows the record of a job, including one that has finished.

## Jobs that are waiting or running

```
squeue
```

```
             JOBID PARTITION     NAME     USER ST       TIME  NODES NODELIST(REASON)
                 4       cpu     wrap     root PD       0:00      1 (Resources)
                 3       cpu     wrap     root  R       0:06      1 c1
```

The `ST` column is the job's state:

| Code | State | Meaning |
|---|---|---|
| `R` | Running | The job is running on the node in the last column. |
| `PD` | Pending | The job is waiting. The last column gives the reason in brackets. |

`TIME` is how long the job has run so far.

A job leaves this list as soon as it ends. If `squeue` prints only the header
row, you have no jobs waiting or running. Use `sacct` to see what happened to
a job that is no longer listed.

## Jobs that have finished

Give `sacct` the job ID that `sbatch` printed:

```
sacct -j 5 --format=JobID,JobName,State,ExitCode,Elapsed
```

```
JobID           JobName      State ExitCode    Elapsed 
------------ ---------- ---------- -------- ---------- 
5                  fail     FAILED      1:0   00:00:01 
5.batch           batch     FAILED      1:0   00:00:01 
```

The `State` column says how the job ended. `FAILED` means the script exited
with an error. `CANCELLED` means someone cancelled it. The row that ends in
`.batch` is the step that ran your script.

## Next

- [Find out why a job is waiting](find-out-why-a-job-is-waiting.md)
- [Find out why a job failed](find-out-why-a-job-failed.md)
- The [squeue manual](https://slurm.schedmd.com/squeue.html) and the
  [sacct manual](https://slurm.schedmd.com/sacct.html) list every state and
  column.
