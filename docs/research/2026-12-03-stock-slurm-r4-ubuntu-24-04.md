<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stock Slurm job and hook feasibility on Ubuntu 24.04

**MEASURED, 2026-12-03 Pacific.** R4/M2h on one disposable Ubuntu 24.04
AArch64 node. Under the all-jobs policy, a confined, unprivileged observer
read distinct scheduler groups for two concurrent tasks from one account
and distinguished both from an ordinary process of that account.
Separate observer samples placed the independently identified batch and
task-step TaskProlog processes in their respective job groups. Separate
samples placed compute-node Prolog and Epilog in the service cgroup.
Stock PID tables did not independently associate the concurrent root
hooks with their individual jobs. [Approved experiment](https://github.com/ironafs/ironafs/issues/314)
· [Reviewed procedure and evidence](../reviews/2026-12-03-314-stock-slurm.md)

## Venue

The guest ran kernel `7.0.0-1017-azure`, systemd `255.4-1ubuntu8.18`
as PID 1, and distribution Slurm `23.11.4-1.2ubuntu5`. Slurm used
`proctrack/cgroup`, `task/cgroup`, `CgroupPlugin=cgroup/v2`,
`ConstrainCores=yes` and `PrologFlags=Contain`. The VM used an isolated
dummy IPv4 interface for local scheduler traffic. The observer had a
separate synthetic uid and mount namespace, zero capabilities,
`NoNewPrivs=1`, a mounted `/proc` and unified cgroup view, and denied
access to `/afs`. The installer and scheduler administration ran
outside the observer. [Exact procedure](https://github.com/ironafs/ironafs/tree/ca0fc783c4697779e0313e889aaa8e624d240bc3/experiments/276/m2h-r4-slurm-ubuntu-24-04)

The signed procedure is `ca0fc783c4697779e0313e889aaa8e624d240bc3`.
The raw evidence archive remains private. Its SHA-256
`bd6f29c15cff5329445c0b9733bed22eb2b252a694e0f5f2cbf9f4bc2fa25f07`
matches the in-guest serial receipt. The same committed scheduler reset
and fresh case-specific controller and node state applied to all 13
cases, including the no-hook baseline, on one continuous boot.

## Membership

The scheduler's held-submission records independently established job
IDs, labels and submitter. Stock scheduler PID tables and process role,
parent and uid established live task and TaskProlog attribution. The
ordinary process was independently identified by its systemd unit's
MainPID. Event files announced when to sample. The administrator recorded
the same PID start times and cgroups on either side of the confined
observer's overlapping read. The known-readable process control agreed.
The pinned validator accepted the original. It rejected a peer job's
cgroup, a changed PID start time and a duplicate job label when each
was substituted separately.

Per-job association for concurrent compute-node root hooks remains
**MISSING**. Their service-cgroup placement was observed independently of
the unrun per-job attribution. The all-jobs setup provides no attested
per-job policy discriminator for mixed policy. Mixed policy therefore
remains unrun, as does a separate TaskProlog timeout. The installed
compute-node timeout covers Prolog and Epilog.

## Lifecycle and native timing

Elapsed times use guest monotonic time from job release to a task marker
or first observed scheduler state. Each is a single observation on this
profile. Prediction agreement below is based on the pinned procedure and
the installed hook manuals. `Consistent` refers to the covered stock
observation under IC16.9.

| Case | Observed | Prediction agreement | IC16.9 verdict |
| --- | --- | --- | --- |
| Membership | Both jobs ran in their distinct groups and completed. The ordinary control stayed outside both. | No prediction | Consistent for observed membership. Per-job root-hook association unrun. |
| Baseline | Task marker at 1.02 s, completion at 1.26 s. | Agrees with successful control | Consistent |
| Healthy | In order, Prolog, batch-bound TaskProlog, batch marker, task-step TaskProlog, task marker at 1.06 s, then Epilog. Job completed. | Agrees | Consistent |
| Delayed Prolog | Task marker at 2.08 s after a one-second hook delay. Job completed. | No elapsed-time prediction | Consistent |
| Prolog timeout | Requeued and held at 7.24 s. Node drained. No task marker. | Agrees | Consistent |
| Prolog failure | Requeued and held at 1.26 s. Node drained. No task marker. | Agrees | Consistent |
| Prolog unavailable | Requeued and held at 1.25 s. Node drained. No task marker. | No prediction | Consistent |
| Batch TaskProlog failure | Failed at 1.25 s. No batch or task marker. | No prediction | Consistent |
| Step TaskProlog failure | Batch marker present. No task marker. Failed at 1.25 s. | No prediction | Consistent |
| TaskProlog unavailable | Failed at 1.26 s. No batch or task marker. | No prediction | Consistent |
| Delayed TaskProlog | Task marker at 3.08 s after a one-second delay in each invocation. Job completed. | No elapsed-time prediction | Consistent |
| Epilog failure | Task marker present. Job completed and node drained. | No prediction for the recorded post-end disposition | Consistent |
| Epilog timeout | Task marker present. `COMPLETING` at 1.26 s and `COMPLETED` at 7.20 s. Node drained. | Agrees | Consistent |

Each job had its own terminal or held snapshot before cancellation.
The cleanup check after cancellation found no matching job cgroup.
For the Epilog timeout, the sampled hook PID was present at the
`COMPLETING` observation and absent at the first terminal observation.
The guest scheduler log corroborated the configured six-second
timeout for Prolog and Epilog. The short baseline completed before the
controller observed `RUNNING` or `COMPLETING`.

## Use in the matched R4 experiment

M2o can take the observed requester grouping and TaskProlog placement,
and the same-profile native startup reference, as its stock input.
It still requires the permitted mount, actual requester and connection
observation, and its own startup and cleanup controls. M2s has additional
authority and service prerequisites. Mixed policy, Ubuntu 26.04,
filesystem attribution, stand-in installation, served effects, MIN2,
and the five-second added-latency limit remain outside this stock result.
[Accepted R4 plan and group gates](https://github.com/ironafs/ironafs/blob/9246220158fe21fade1b589b52205778a965d4db/docs/research/2026-12-03-per-account-identities-experiment-plan.md#47-one-min2-procedure)
