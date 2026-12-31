---
title: Find out why a job is waiting
summary: Find out why a job is slow to start or stuck in the queue by reading the reason Slurm gives for a pending job with squeue and scontrol show job.
owner: gdfekaris
last_tested: 2026-12-31
---

# Find out why a job is waiting

If a job seems slow or stuck, check first whether it has started at all. A job
that has not started is in the pending state. Slurm records a reason
for every pending job. This page covers the two reasons seen on the test
cluster.

## Steps

1. List the queue:

   ```
   squeue
   ```

   ```
                JOBID PARTITION     NAME     USER ST       TIME  NODES NODELIST(REASON)
                    3       cpu     wrap     root PD       0:00      1 (Resources)
                    4       cpu     wrap     root PD       0:00      1 (Priority)
                    2       cpu     wrap     root  R       0:29      1 c1
   ```

   A pending job has `PD` in the `ST` column. Its reason is in brackets in
   the last column.

2. For the full record of one job, give its ID to `scontrol`:

   ```
   scontrol show job 4
   ```

   Find the line that holds `JobState` and `Reason`:

   ```
   JobState=PENDING Reason=Priority Dependency=(null)
   ```

## What the reason means

| Reason | Meaning | What to do |
|---|---|---|
| `Resources` | The job is next in line. The nodes it needs are busy. | Wait. It starts when a running job ends. |
| `Priority` | Another pending job is ahead of this one. | Wait. It moves up as the jobs ahead of it start. |

In the example, the cluster has one compute node and job 2 holds it. Job 3
is next, so its reason is `Resources`. Job 4 is behind job 3, so its reason
is `Priority`. When job 2 ended, job 3 started and the reason for job 4
changed to `Resources`.

Neither reason is an error. If you no longer want the job,
[cancel it](cancel-a-job.md).

## Next

- [List the partitions and nodes](list-partitions-and-nodes.md) to see which
  nodes are busy.
- The [squeue manual](https://slurm.schedmd.com/squeue.html) lists every
  reason code.
