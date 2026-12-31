---
title: Run a first job
summary: Write a three-line batch script, submit it with sbatch, and read the output file that Slurm writes.
owner: gdfekaris
last_tested: 2026-12-31
---

# Run a first job

A batch job is a script that Slurm runs for you on a compute node. You submit
the script, Slurm runs it when a node is free, and the output goes to a file.

## Before you start

You need a shell on the cluster's login or controller node. Work in a folder
that the compute nodes can also see. On the test cluster that folder is
`/data`.

## Steps

1. Create a file named `hello.sh` with these three lines:

   ```bash
   #!/bin/bash
   #SBATCH --job-name=hello
   hostname
   ```

   The first line must start with `#!`. A line that starts with `#SBATCH`
   passes an option to Slurm. Here it names the job `hello`.

2. Submit the script:

   ```
   sbatch hello.sh
   ```

   Slurm prints the job ID:

   ```
   Submitted batch job 1
   ```

3. List the folder:

   ```
   ls -l
   ```

   Slurm wrote the job's output to `slurm-1.out`. The file is named
   `slurm-<jobid>.out` and it lands in the folder you submitted from.

4. Read the output file:

   ```
   cat slurm-1.out
   ```

## What you should see

The file holds the name of the compute node that ran the job:

```
c1
```

## If the queue is empty

A job this short finishes in under a second. If you run `squeue` after you
submit, you may see only the header row. An empty queue does not mean the job
was lost. To confirm that it ran, see [Check the status of a job](check-job-status.md).

## Next

- [Check the status of a job](check-job-status.md)
- [Find out why a job failed](find-out-why-a-job-failed.md)
- The [sbatch manual](https://slurm.schedmd.com/sbatch.html) lists every option.
