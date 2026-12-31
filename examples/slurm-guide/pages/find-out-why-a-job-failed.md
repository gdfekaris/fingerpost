---
title: Find out why a job failed
summary: Look up a finished job's state and exit code with sacct, then read its output file for the error.
owner: gdfekaris
last_tested: 2026-12-31
---

# Find out why a job failed

A failed job leaves the queue like any other job. Slurm does not print a
message. To find out what happened, read the job's record and then its
output file.

## The example job

This script fails on purpose. It prints a line and exits with status 1:

```bash
#!/bin/bash
#SBATCH --job-name=fail
echo "about to fail"
exit 1
```

```
sbatch fail.sh
```

```
Submitted batch job 5
```

## Steps

1. Look up the job's record. Use the job ID that `sbatch` printed:

   ```
   sacct -j 5 --format=JobID,JobName,State,ExitCode,Elapsed
   ```

   ```
   JobID           JobName      State ExitCode    Elapsed 
   ------------ ---------- ---------- -------- ---------- 
   5                  fail     FAILED      1:0   00:00:01 
   5.batch           batch     FAILED      1:0   00:00:01 
   ```

2. Read the `State` and `ExitCode` columns. `FAILED` means the script ended
   with an exit status other than 0. `ExitCode` has two numbers. The first is
   the script's exit status, here `1`. The second is the signal that ended
   the job, or `0` when no signal did.

3. Read the job's output file. It is named `slurm-<jobid>.out` and it is in
   the folder you submitted from. For job 5 that is `slurm-5.out`. Anything
   the script printed before it failed is there, and so is any error
   message.

## If the job did not fail

| State | Meaning |
|---|---|
| `COMPLETED` | The script ended with exit status 0. |
| `FAILED` | The script ended with another exit status. |
| `CANCELLED` | Someone cancelled the job. See [Cancel a job](cancel-a-job.md). |

## Next

- [Check the status of a job](check-job-status.md)
- The [sacct manual](https://slurm.schedmd.com/sacct.html) lists every job
  state.
