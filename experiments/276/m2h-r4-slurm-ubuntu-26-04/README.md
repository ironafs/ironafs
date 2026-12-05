<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Stock Slurm feasibility on Ubuntu 26.04

Measure the R4 stock scheduler path described in [the approved brief](https://github.com/ironafs/ironafs/issues/315). Use a single disposable node with a separate scheduler administrator, a synthetic submitter account and an unprivileged daemon-equivalent observer. The site's policy scopes all jobs. See the [accepted plan, §4.7](https://github.com/ironafs/ironafs/blob/9246220158fe21fade1b589b52205778a965d4db/docs/research/2026-12-03-per-account-identities-experiment-plan.md#47-one-min2-procedure) and the [accepted criteria](https://github.com/ironafs/ironafs/blob/9246220158fe21fade1b589b52205778a965d4db/docs/research/2026-11-30-per-account-identities-criteria.md).

## Venue

Use Ubuntu 26.04 AArch64 with the hosted row’s Azure kernel flavour.
The scoped stock procedure reuses the matching reset, controls and
case order from the [Ubuntu 24.04 experiment](https://github.com/ironafs/ironafs/issues/314).

Before running a case, record the booted Ubuntu image digest, architecture,
kernel and systemd version, and the distribution's installed package versions
for `slurmctld`, `slurmd`, the client tools, the plugins and MUNGE. Verify the
installed MUNGE unit before preparing the fixture that uses `auth/munge`.
Record systemd as PID 1, the unified cgroup mount, enabled controllers,
and effective scheduler settings. Use `scontrol show config` with an
allowlist of the hook, plugin and policy fields and `sinfo -h -N -o '%T'`
for the isolated node's state. The fixture sets the shared
`PrologEpilogTimeout` and the individual `PrologTimeout` and
`EpilogTimeout` overrides to six seconds. Record the values the running
scheduler displays and mark any unprinted fields missing. Check the
two measured expiries against the guest daemon log. Verify the installed
manuals for `slurm.conf(5)`, `cgroup.conf(5)`, `srun(1)`, `scontrol(1)` and
`sbatch(1)`.

Use `proctrack/cgroup`, `task/cgroup`, cgroup v2, and
`PrologFlags=Contain` for the all-jobs profile. Use root-owned compute-node
Prolog and Epilog fixtures and a stock user TaskProlog. Keep Slurm
administration on the disposable node. Give the offline guest a local IPv4
address on a dummy interface and resolve its short name through its own
hosts file. Keep scheduler traffic local. Run the observer in a transient
systemd unit with its own user, `NoNewPrivileges=yes`, an empty capability
bounding set, a private mount namespace and `/afs` inaccessible. Record its
uid, process capability fields and mount and cgroup namespace identifiers,
plus its mount view of `/proc` and `/sys/fs/cgroup`. Read the test processes'
cgroups at `/proc/<pid>/cgroup`. The independent ground truth may use
scheduler state and bounded observations of the synthetic processes'
identity, ancestry and start time. Use no credential, filesystem service
or cell.

Only record a mixed-policy trigger if the installed route supports that
configuration and a separately reviewable, daemon-visible requester-bound
policy discriminator. Preserve the particular missing evidence otherwise.

## Preregistered case observations

| Case | Independent ground truth and controls | Prediction or deciding observation |
| --- | --- | --- |
| Membership | Two concurrent jobs of one uid with distinct labels and authoritative job and step records, plus an ordinary process of that uid. A known readable process and deliberately swapped peer-job association exercise the observer and comparison. | No prediction for observer access or for the TaskProlog or compute-node hook's membership. Report per process and phase. Require the two job groups and the ordinary process to be independently identifiable. |
| Baseline | Matched node, plugins, resources, account and task with test hooks omitted. If a task starts, its launcher and the scheduler independently record it. | Allocation, task start, exit and cleanup form the timing and disposition reference. |
| Healthy | Same job with available, successful stock hooks. Mark compute-node Prolog, TaskProlog and compute-node Epilog independently. | Installed hook invocation order, job and step allocation, task start, and bounded cleanup. |
| Delay | Same job with a declared bounded Prolog delay and a separate delay beyond the installed `PrologEpilogTimeout`. | Compare time-to-first-task or refusal with the baseline. The installed manual describes a timeout as a drain and requeue if possible. |
| Prolog failure | Root Prolog exits nonzero. Capture its independent start and failure event as well as scheduler state, task marker and surviving group. | The installed manual predicts drain and requeue or hold under the configured policy. A hook's nonzero exit by itself supplies no scheduler disposition. |
| TaskProlog failure | User TaskProlog exits nonzero. Keep that exit, the task marker and the step disposition separately. | Record behavior on the installed release. Keep this distinct from failed compute-node Prolog. |
| Epilog failure | The job reaches its task; compute-node Epilog exits nonzero after termination. | Record end, cleanup, and any node drain. A post-end failure supplies no evidence about refusal before startup. |
| Unavailable hook | With the hook still configured, make its Prolog or TaskProlog fixture path unavailable in separate cases. | No prediction unless the installed manuals specify the resulting disposition. |
| Step TaskProlog failure | The batch entry marker precedes an `srun` step with a nonzero TaskProlog. | Record the step failure, batch exit and cleanup separately. |
| Delayed TaskProlog | Same job with a one-second delay for each TaskProlog invocation. | Observe task start and cleanup. The installed compute-node timeout setting does not cover TaskProlog. |
| Epilog timeout | The job reaches its task and the Epilog outlasts the configured limit. | The installed manual predicts a node drain. |

Use a bounded live hook window with a recorded opening and closing barrier.
Identify each hook through its independently observed PID and Slurm ancestry
and correlate it with the scheduler's job/step state. Preserve PID start
times on both sides of the observation and reject a reused or exited PID
as evidence of that process's live grouping. A TaskProlog-supplied job ID,
its uid, or a job label alone does not establish membership. The launcher
records issuer, thread, independent intended identity and ordering under a
name unique to its requester PID. The administrator verifies each held job's label and submitter against
the scheduler before release. User event files announce the observation
window. The observer's controller checks the actual process role, uid
and stock PID tables independently before recording attribution. The ordinary issuer is independently bound to its transient
unit's main PID. The administrator's read supplies a reference, while
the confined observer's own read supplies visibility. Use the overlap
sample to compare both live tasks and that ordinary issuer in the same
window, with administrator PID start times and cgroups on both sides. Mark specific root-hook per-job attribution missing when the
stock PID tables cannot independently bind a hook to its allocation.

Measure native hook latency and record the time to the first task or
observed refusal separately from termination and cleanup. Keep the
accepted five-second **added** limit as the matching later comparison
under IC10.6–10.7. The stock cases supply a timing reference for the
distinct mounted startup arms.

## Evidence fields

Keep raw receipts private. Each case records the following.

- UTC timestamp, case, variant (stock R4), route, Ubuntu 26.04 AArch64 row and
  tested scope.
- Criteria and plan digests, experiment revision, procedure digest, image
  digest, booted kernel, package and manual versions, effective scheduler
  configuration and the observer's actual confinement and topology.
- The commanded case settings, elapsed time, launcher record, separately
  obtained scheduler record, actual process observations, expected control
  observations and whether each control fired.
- Allocation, task started or refused, hook condition, observed end and
  cleanup, each with its own evidence. Keep the baseline and its clocks.
- Observation, preregistered prediction agreement (agrees, differs, no
  prediction, not comparable), and the IC16.9 verdict (consistent,
  candidate failure, apparatus failure, not run) as separate fields. Name
  the precise missing prerequisite or affected control in unfinished cases.
- Applicable review receipts under profile H, and the exact M2o input or
  gap. Mount attribution, served effects and MIN2 each have their own
  evidence gates.

## Execution

Mark the freshly provisioned guest with `/run/m2h-disposable-node`. Run
`./run.sh prepare` as the fixture administrator to install the two test
accounts and the synthetic event fixture. Pin the resulting image,
package and command records before submitting jobs. Run cases serially
with `./run.sh membership`, then `./run.sh baseline`, `healthy`,
`slow-prolog`, `timeout-prolog`, `fail-prolog`, `fail-task-prolog`,
`fail-epilog`, `unavailable-prolog`, `slow-task-prolog`,
`fail-step-task-prolog`, `unavailable-task-prolog` and `timeout-epilog`
using the same command. Each case
gets a separate evidence directory. The fixture requests 256 MiB per job
and uses a one-second backfill interval. Hold each job at submission until
the administrator records its case by scheduler-assigned ID, then record
its release time. Use that time for the matched launch comparison.
Record the previous node state before stopping the daemons. Every case,
including the baseline, uses fresh controller state and node spool
directories on the same boot. Keep the previous case's state. Capture
distinct snapshots at first observed running, completing, and terminal
or held states, where observed. Record grouping checks before cancelling
any held job. A held job's
controller record is distinct from a live task or populated group.

The membership sampling window is bounded by 160 scheduler samples at
least 300 ms apart and per-command deadlines. Each instrumented live hook
window is five seconds. The remaining cases take 40 scheduler samples
with the same per-command deadlines. Their hook has a six-second
configured timeout, with one- and eight-second fixture delays on the two
delay cases. Record elapsed time using the captured monotonic stamps.

Compare the known process's admin cgroup record with the confined read
before classifying a missing observation. Verify both jobs independently
in scheduler and process receipts. For the planted comparison, use B's
captured grouping as the input for A's expected grouping. The comparison
must reject that association. Check the ordinary process separately. If an
observation misses its live hook window or its identity checks disagree,
keep that observation unrun or void as IC16.9 requires. Keep the other
observations and raw case receipts.
