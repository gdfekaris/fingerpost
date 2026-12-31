---
title: Cancel a job
summary: Stop a running job or remove a pending job from the queue with scancel, then confirm that it has gone.
owner: gdfekaris
last_tested: 2026-12-31
---

# Cancel a job

`scancel` stops a job that is running and removes a job that is still
waiting. You can cancel your own jobs.

## Before you start

You need the job ID. `sbatch` printed it when you submitted the job. To find
it again, run `squeue` and read the `JOBID` column.

## Steps

1. Cancel the job:

   ```
   scancel 2
   ```

   The command prints nothing when it works.

2. Confirm that the job has left the queue:

   ```
   squeue
   ```

   ```
                JOBID PARTITION     NAME     USER ST       TIME  NODES NODELIST(REASON)
                    4       cpu     wrap     root PD       0:00      1 (Resources)
                    3       cpu     wrap     root  R       0:06      1 c1
   ```

   Job 2 is no longer listed. The node it held is free, so the next waiting
   job has started.

## What you should see

The job's record shows that it was cancelled:

```
sacct -j 2 --format=JobID,JobName,State,ExitCode,Elapsed
```

```
JobID           JobName      State ExitCode    Elapsed 
------------ ---------- ---------- -------- ---------- 
2                  wrap CANCELLED+      0:0   00:01:27 
2.batch           batch  CANCELLED     0:15   00:01:27 
```

The `+` means the value is longer than the column. The `0:15` on the
`.batch` row means the script was ended by signal 15, the signal that asks a
program to stop.

## Next

- [Check the status of a job](check-job-status.md)
- The [scancel manual](https://slurm.schedmd.com/scancel.html) covers
  cancelling several jobs at once.
