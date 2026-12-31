---
title: List the partitions and nodes
summary: Use sinfo to see the cluster's partitions, which one is the default, and whether its nodes are free.
owner: gdfekaris
last_tested: 2026-12-31
---

# List the partitions and nodes

A partition is a named group of compute nodes. Every job runs in one
partition. `sinfo` lists the partitions and the state of their nodes.

## Steps

1. Run `sinfo`:

   ```
   sinfo
   ```

   ```
   PARTITION AVAIL  TIMELIMIT  NODES  STATE NODELIST
   cpu*         up   infinite      1   idle c1
   gpu          up   infinite      0    n/a 
   ```

2. Read the columns:

   | Column | Meaning |
   |---|---|
   | `PARTITION` | The partition's name. The `*` marks the default. |
   | `AVAIL` | `up` means the partition accepts jobs. |
   | `TIMELIMIT` | The longest a job may run there. `infinite` means no limit. |
   | `NODES` | How many nodes the row describes. |
   | `STATE` | The state of those nodes. `idle` means free. |
   | `NODELIST` | The names of those nodes. |

## What this cluster has

The test cluster has two partitions. `cpu` is the default, so a job that
names no partition runs there. It has one node, `c1`. The `gpu` partition
exists and has no nodes, so a job sent there cannot start.

To check the Slurm version:

```
sinfo --version
```

```
slurm 26.05.5
```

## Next

- [Run a first job](run-a-first-job.md)
- The [sinfo manual](https://slurm.schedmd.com/sinfo.html) lists every node
  state.
