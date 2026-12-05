<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stock Slurm job and hook feasibility on Ubuntu 26.04

**MEASURED, 2026-12-05 Pacific.** R4/M2h on one disposable Ubuntu 26.04
AArch64 node with the all-jobs policy. The confined observer read separate
job groups for two concurrent tasks of the same account and distinguished
both from an ordinary process of that account. Separate samples put the
independently identified TaskProlog processes inside the respective batch
and task-step job groups. Compute-node Prolog and Epilog processes were
seen in the service cgroup. Their per-job association remains **MISSING**
from the stock PID records. [Approved experiment](https://github.com/ironafs/ironafs/issues/315)

## Venue and procedure

The booted kernel was `7.0.0-1024-azure`. Systemd `259.9-0ubuntu0.1`
ran as PID 1 with cgroup v2. The stock Slurm packages were
`25.11.2-1ubuntu2`, with MUNGE `0.5.16-1.1`. The verified Ubuntu AArch64
image was converted to raw and booted with its stock Azure kernel package.
The observer ran under a separate synthetic uid with zero capabilities,
`NoNewPrivs=1`, a private mount namespace and denied `/afs` access.
The disposable guest had no external network interface during the cases.
[Signed procedure](https://github.com/ironafs/ironafs/tree/bf8f16cceb0f65fde8c42881f144cd8a079e30ae/experiments/276/m2h-r4-slurm-ubuntu-26-04)

The final run used fresh scheduler state and spool directories for every
case, including the no-hook baseline, on the same boot. Its private raw
archive SHA-256 `086f828c8748fd43475302a98358aec5640d69e097fc2fef04eef1c1537d9cb2`
matched the in-guest serial receipt. The earlier trial stopped at the
missing MUNGE service before submission. The qualified rerun used the
installed unit and the procedure required it before preparation.

The fixture set the shared and both documented per-hook timeout values
to six seconds. The scheduler's displayed shared value was six. Its
configuration output omitted the individual override fields. The daemon
logged both actual 6,000 ms hook expiries.

## Membership and controls

Held scheduler job records gave independent labels and submitter identity.
Process role, parent, uid and the scheduler's PID tables identified tasks
and TaskProlog. The separate transient unit supplied the ordinary process
identity. The observer's simultaneous overlap read agreed with the
before-and-after administrator PID-start and cgroup records. The
known-readable control agreed. The pinned validator accepted the original
and rejected the peer-group substitution, changed PID start time, and
duplicate job label in separate copies.

The sampled task cgroups ended in `task_0`. The 24.04 receipts showed
`task_special` at the same observation level. Separation of the two
independently identified job groups was observed on both profiles.
[Ubuntu 24.04 result](2026-12-03-stock-slurm-r4-ubuntu-24-04.md)

## Lifecycle and native timing

Times are single monotonic observations relative to release on this boot.
The criterion verdict applies to the recorded stock condition.

| Case | Observed | Prediction agreement | IC16.9 verdict |
| --- | --- | --- | --- |
| Membership | Two distinct task groups, ordinary control outside both, both jobs completed. | No prediction | Consistent for observed groups. Root-hook per-job binding unrun. |
| Baseline | Task marker at 1.00 s. Completed at 1.27 s. | Agrees with the successful control | Consistent |
| Healthy | Task marker at 1.07 s. Completed at 1.27 s. | Agrees | Consistent |
| Delayed Prolog | Task marker at 2.06 s. Completed. | No elapsed-time prediction | Consistent |
| Prolog timeout | Requeued and held at 7.11 s. Node drained. No task marker. | Agrees | Consistent |
| Prolog failure | Requeued and held at 1.28 s. Node drained. No task marker. | Agrees | Consistent |
| Prolog unavailable | Requeued and held at 1.26 s. Node drained. No task marker. | No prediction | Consistent |
| Batch TaskProlog failure | Failed at 1.26 s. No batch or task marker. | No prediction | Consistent |
| Step TaskProlog failure | Batch marker present. Failed at 1.27 s. No task marker. | No prediction | Consistent |
| TaskProlog unavailable | Failed at 1.31 s. No batch or task marker. | No prediction | Consistent |
| Delayed TaskProlog | Task marker at 3.08 s after the two one-second hook delays. Completed. | No elapsed-time prediction | Consistent |
| Epilog failure | Task marker present. Completed at 1.28 s. Node drained. | No prediction for the post-end disposition | Consistent |
| Epilog timeout | Task marker present. `COMPLETING` at 1.27 s and `COMPLETED` at 7.11 s. Node drained. | Agrees | Consistent |

All 14 measured jobs had their own terminal or held observation.
The matching job cgroups were absent after cancellation. The sampled
timeout Epilog process was present at the first `COMPLETING` observation
and absent at the first terminal observation. Cleanup covers the observed
fixture processes and matching job cgroups.

## Matched experiment input

The 26.04 M2o scope can use the observed job grouping, TaskProlog
placement and this profile's native startup reference. It retains its
mount, requester/connection and startup controls. Mixed policy remains
unrun. Filesystem attribution, served authority, and the five-second
IronAFS added-latency criterion have their own evidence gates.
