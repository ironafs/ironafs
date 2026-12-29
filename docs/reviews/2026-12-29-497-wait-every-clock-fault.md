<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# A wait notices a fault on every clock (#497): reviews

Class S. The change implements [#497](https://github.com/ironafs/ironafs/issues/497).

- Base: `main` at `569afcbd0d132c064dcfb22602f4a2528f19b86e`, tree `de7837f33533b7641a2aa8c0b885c58c17d0ce26`
- Head of the code and the comparison list: `5ab404104066f5ed6d9fa74d8773f00a3b48c002`, tree `a0703b7e2e43d467dfcfee5748fd9f602475dcc7`
- First join with `main`: `3625ca86330a8e0f66b2dd92850e3776717d6e19`, tree `cc0a2edcaa8aae445f967f957000f70cdb4d0c4b`. It brings in `main` at `2403a7e639382a1af667bbe0d660481e7c0ad078`, tree `e3c2c5a4aea6e44f9c566be368366c035fdd2671`

## What changes

- **Before,** a wait read only the clock of its own deadline. A wait on the boot clock could accept a raised signal although the awake clock could not be read, or had gone back. In the simulator, a task that waited on the awake clock could be judged before another read found the boot clock failing. The run could then end as stuck.
- **Now** each evaluation checks the cancel token, takes a snapshot of the signal, and takes one full sample of all clocks. A failed sample or a clock in doubt comes first, then a passed deadline, then the signal. This order stands in one function, `Deadline::evaluate_wait`. The seeded clock, the lab clock and the deadline check of the Rx machine use it.
- **A read failure on any clock** ends a wait on either clock. **A clock that goes back** ends only waits on the boot clock, by the same rule as before.
- **The simulator** finds the ready tasks and the next jump in time in one scan.
- **The price:** four clock reads for each evaluation instead of one. A lab wait that repeats its sample because of skew can take twelve. A cancelled wait still reads no clock.
- **The client** already handled a failed clock in its wait. That path now also runs when another clock than the deadline's fails.
- **Not changed:** a fault that comes and goes with no read in between is seen by nobody.

The text of `docs/specs/seams-and-scheduling.md` changes with the code: 5.3, points 1 and 4; 5.6, point 5; and 10.5, point 8. ADR 0004, C37 is unchanged.

## Seats

| Round | Revision and tree | Seat | Verdict | Security |
|---|---|---|---|---|
| 1, code | `f911ccef`, tree `54d0c582` | `gemini:gemini-4-neon-high` | PASS 0/0/1 | PASS* |
| 1, code | `f911ccef` | `claude-code:claude-opus-5-6`* | PASS 0/0/3 | PASS* |
| 2, fix round 1; security for the whole change | `50066c6d`, tree `5dae2f50` | `gemini:gemini-4-neon-high`* | PASS 0/0/1 | PASS* |
| 2, fix round 1; security for the whole change | `50066c6d` | `claude-code:claude-opus-5-6`* | PASS 0/0/0 | PASS* |
| comparison list, first check | `a97644e3`, tree `fd5a7473` | `claude-code:claude-opus-5-6`*, second seat of the list | FAIL 0/0/2, 7 of 20 lines corrected | not asked |
| 3, fix round 2, and the whole change | `73a62df1`, tree `cc2bcc79` | `gemini:gemini-4-neon-high`* | PASS 0/0/0 | PASS* |
| comparison list, second check | `73a62df1` | `claude-code:claude-opus-5-6`*, second seat of the list | FAIL 0/0/1, 1 of 22 lines corrected | not asked |
| comparison list, third check, with fix round 3 | `5ab40410`, tree `a0703b7e` | `claude-code:claude-opus-5-6`*, second seat of the list | PASS 0/0/0, no line of 23 corrected | not asked |
| whole-change read after the first join with `main` | `dfba5cab`, tree `ccb86bcd` | `gemini:gemini-4-neon-high`*, fresh session | PASS 0/0/2 | PASS* |

Counts are blockers, majors and minors. `*` marks a use that is uncalibrated on IronAFS. Every seat had the repository. Quota headroom was not reported.

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the code, the tests and the specification text at `f911ccef`, `50066c6d` and `73a62df1`. The maintainer's session, `claude-code:claude-opus-5-6`, wrote one assertion at `a97644e3`, moved one older test to the shared helper at `5ab40410`, and wrote this record. `codex:gpt-6.3-astra` wrote the issue.
- **First seat and security review.** `gemini:gemini-4-neon-high`, effort high. It also wrote the comparison list. Its family wrote none of the change.
- **The second seat is the fallback** of `docs/workflow.md`, section 2, "The second seat", for the code and for the comparison list. `claude-code:claude-opus-5-6` held each in a session of its own; its effort was not reported. Its family wrote the two test edits named above. Of the independent families left, GLM's quota was scarce until 2026-12-31, and DeepSeek was not asked (departure 5). The issue sets no stricter plan for its reviews. This seat is not listed in `AI-Reviewed-by:`.
- **What was run and what was read.** In round 1 Gemini also ran tests, Clippy and the seam check on five crates, without the socket tests. The second seat judged the code by reading. For the list it tried its proposed repairs and one planted fault in a copy at `a97644e3`; its two later checks were by reading and by script.

## Departures for the owner to accept

1. **No design review before the code is on record.** Class S asks for one by a family that is not the author's. The issue fixed the design, and the contract text changed together with the code. Both seats first read that text in round 1, with the code.
2. **The comparison list came late.** The workflow wants it before any review seat starts. It was first written at `a97644e3`, after two code rounds. Fix rounds 2 and 3 removed the repeated code that it then showed.
3. **Fix round 3 had no request of its own.** After two fix rounds the workflow asks for the owner's permission for that change alone. The maintainer's session relied on what the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". That names no change and was not given for this one. There was no separate request, recommendation or convergence note before the round, so the owner accepts its use here with the merge.
4. **Fix round 3 was checked late by an independent family.** The maintainer's session wrote it, and a seat of the same family verified it first. Gemini then checked it in the whole-change read below and found that the older test keeps its full strength.
5. **DeepSeek was passed over for the second seat.** The fallback is for the case that no independent family can take the seat at its pin without using scarce quota. DeepSeek is used in this project only when the owner asks for it, and was not asked for here. That is a choice and not a lack of quota, so the owner accepts the fallback's use here with the merge.

The assertion at `a97644e3` and the repairs at `73a62df1` are counted as one fix round, because round 3 verified them together.

## Whole-change read

`gemini:gemini-4-neon-high`, effort high, in a fresh session. Base `2403a7e639382a1af667bbe0d660481e7c0ad078`, head `dfba5cab58740163f48d928893eaddd9f333014b`, candidate tree `ccb86bcded12d478da6616974e1e850032648e22`. **PASS 0/0/2, SECURITY PASS.** It is uncalibrated on IronAFS for this use.

It found nothing against the code, the tests or the contract text. It checked every implementation and caller of the wait, the order of the locks, the converted test of fix round 3, and the agreement with the callback rules that the join brought in (#476). It ran the tests of five crates, the doc-tests, Clippy, the seam and length checks and the report on repeated code; only the socket tests of `ironafs-rx-lab` could not run in its sandbox. It read:

- `AGENTS.md`, `coding-standards.md`, `workflow.md`, ADR 0004 part 1, `docs/reviews/README.md`, this record, the record of #476 and the issue;
- `seams-and-scheduling.md`, `callbacks.md`, `first-read-only-mount.md` and `rx.md`;
- in `ironafs-time`: `wait.rs` and its tests, `seam.rs` and its tests, `instant.rs`;
- in `ironafs-rx`: `machine.rs`, `machine/call.rs`, `machine/types.rs`;
- in `ironafs-rx-lab`: `clock.rs`, and the tests `clock.rs` and `link.rs`;
- in `ironafs-test-support`: `clock.rs` and its tests;
- in `ironafs-sim`: `sched.rs`, its tests and `sched/task.rs`;
- in `ironafs-client`: `calls.rs`, `send_limit.rs` and `transport.rs` of `owner`, their tests, and `tests/it/script.rs`.

`main` was joined three times after this read: at `5a9d41da90a595afb7dae1bd937127147549f920` with the measurement of an aborted FUSE connection (#554, `625a40e7`), at `578b6b9dd58e63e591b80934568d603fbaf5909c` with the idle service of the lab mount (#66, `28c2866e`), and at `45fcaf35c60ce2b9422b9bc78abf7246b2b7100c` with the approval of one wait for the Linux mount (#632, `8d9070d1`). Only the last shares a file with this change: it adds section 5.7a and pointers to `seams-and-scheduling.md`, in other places than this change, and 5.7a's rule that a failed clock ends the mount agrees with it. Of the crates it touches only the inventory of `ironafs-os` and one test of it. The lines that this change adds and removes stayed the same. So the verdicts are carried forward. The maintainer's session made this comparison. No seat has read the joined tree.

Its two findings, both contract, are about this record. Both are corrected, and it has not read the corrections:

- **minor, introduced by the join:** the head of this record named only the state before the join, and "What is owed" still listed the join. The pins stand above now.
- **minor, pre-existing:** no reason was given why DeepSeek did not take the second seat. It is departure 5 now.

## Findings and what became of them

There was no blocker and no major. The controller had every finding repaired; none was refuted or deferred.

| Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|
| 1, Gemini, minor, first half, and Claude, minor (m1) · the specification's list of the `Deadline` methods left out `evaluate_wait`; Claude added that it still called the four views the means for writing a wait | pre-existing | contract | Fixed at `50066c6d`: 5.3, point 1 lists the method, and the old sentence is corrected. Both seats confirmed it in round 2. |
| 1, Gemini, the same minor, second half · `ironafs-time` had no test of its own for `evaluate_wait` | pre-existing | missing mechanism | Fixed at `50066c6d`: two tests, for both clocks. Each failed under its own planted fault: doubt and expiry exchanged, and a pending time of zero. |
| 1, Claude, minor (m2) · `deadline_failure` in the Rx machine repeated the rule | pre-existing | other (repeated code) | Fixed at `50066c6d`: it calls `evaluate_wait`. Both seats found the same result as before for every input. `remaining` stays apart, because it gives the time left whatever the doubt. |
| 1, Claude, minor (m3) · a step back of the awake clock was tested on the seeded clock only, although 10.5, point 8 asks for it with tasks waiting on both clocks | pre-existing | contract | Fixed at `50066c6d`: one test in the simulator and one of the lab clock. Each failed when the detection of the step back was reversed in its clock. |
| 2, Gemini, minor · the new simulator test did not check that time stood still, so it could pass although a wait read only its own clock | introduced by fix round 1 | correctness | Fixed at `a97644e3`: the test refuses a time jump at that decision. With the old evaluation planted, it failed on a jump of 4,980,000 ns. Gemini confirmed it in round 3. |
| list, first check, Claude, minor (F1) · the simulator's scan wrote out what `MonotonicDeadline::remaining` does | pre-existing | other (repeated code) | Fixed at `73a62df1`: it calls that function. Gemini found the behaviour the same for every input in round 3, and the second seat agreed. |
| list, first check, Claude, minor (F2) · three new tests wrote out the same run with a clock fault, and an older test held it too | pre-existing for two of the new tests; the third was introduced by fix round 1 | other (repeated code) | Fixed at `73a62df1` for the three new tests, with one helper. All three failed with the old evaluation planted, and the planted fault was taken out again. The older test was left; see the next row. |
| list, second check, Claude, minor (F3) · the older test still wrote out the run that the new helper holds | introduced by fix round 2, which added the helper; the older test is on `main` | other (repeated code) | Fixed at `5ab40410`: the test uses the helper. With `evaluate_wait` changed to ignore a doubt count, its old and its new form both failed. The fault was taken out again. The second seat confirmed the repair, and Gemini confirmed it in the whole-change read. |

In round 3 Gemini counted F2 as fixed for the three new tests. At the same revision the second seat asked for the older test as well. The controller followed the second seat.

## Convergence note

| Seat | Blockers and majors | Findings of any severity | Of these, correctness or contract |
|---|---|---|---|
| Gemini, code, rounds 1, 2, 3 | 0, 0, 0 | 1, 1, 0 | 1, 1, 0 |
| Claude, code, rounds 1, 2 | 0, 0 | 3, 0 | 2, 0 |
| Claude, comparison list, checks 1, 2, 3 | 0, 0, 0 | 2, 1, 0 | 0, 0, 0 |

All counted findings were confirmed. Corrections to lines of the list are not counted here; they stand under "Consistency pass".

- Fix round 1 introduced one finding of round 2 and one of the three copies in F2.
- Fix round 2 introduced one finding, F3.
- Fix round 3, the last, introduced none that the third check of the list found. The whole-change read found nothing against it.
- The kind of finding moved from the contract text and missing tests, through one weak test, to repeated test code. No finding was about wrong behaviour of the code that ships.

## What was run

- EXECUTED by the author on macOS Arm64, before the repair: the new tests showed the old faults. A step back gave `DeadlinePassed`, and a failed awake clock gave `Signalled`, on the seeded clock. The lab clock also gave `Signalled`. The simulator ended a lone awake waiter as `Stuck`, and left the awake task out when it came first. Each test then passed with the repair. Seven planted faults were each caught and taken out again.
- EXECUTED at `f911ccefb89d108d43ea997310a36d2267d7c946`, macOS Arm64: 3,901 of 3,901 tests of the workspace pass, 3 skipped.
- EXECUTED at `50066c6d399b6520c5b93ca7ae81053ea9e70f10`, macOS Arm64: 3,905 of 3,905 tests pass, 3 skipped. The doc-tests, Clippy and the format check end with exit 0.
- EXECUTED at both of these revisions, Linux Arm64, in a container without outside network: the tests of `ironafs-client`, `ironafs-net`, `ironafs-rx` and `ironafs-rx-lab` pass, with the slowed network, the refused routes and the ignored lab tests.
- The author's own runs of the workspace had 16 failures at each of these two stages. All 16 were socket tests that its sandbox refused. They pass in the runs above.
- EXECUTED at `73a62df19d0f65f7c14ea7e4d0bda8de59ebb7d5`, and again at `5ab404104066f5ed6d9fa74d8773f00a3b48c002`: the 557 tests of `ironafs-sim`, `ironafs-time` and `ironafs-test-support` pass.
- MISSING at `5ab40410`: a run of the whole workspace and the Linux runs. After `50066c6d` only `ironafs-sim` changed: one expression in the scheduler, and tests.
- EXECUTED at `5a9d41da90a595afb7dae1bd937127147549f920`, the second join with `main` (`625a40e7`), macOS Arm64: `cargo xtask check` ends with exit 0, with 3,905 of 3,905 tests passed and 3 skipped.
- EXECUTED at the same revision, Linux Arm64, in a container without outside network: the tests of `ironafs-client`, `ironafs-net`, `ironafs-rx` and `ironafs-rx-lab` pass, with the slowed network, the refused routes and the ignored lab tests.

## Consistency pass

Commit: 45fcaf35c60ce2b9422b9bc78abf7246b2b7100c

The report is `cargo xtask reuse-report 569afcbd0d132c064dcfb22602f4a2528f19b86e..5ab404104066f5ed6d9fa74d8773f00a3b48c002`, with floor 40 and at most 5 candidates for each definition. It has 23 added or changed definitions, and there is one line for each. It left out lower matches for 8 of them, 39 in all; the line of each says how many ("Cut").

First seat: `gemini:gemini-4-neon-high`, high, wrote the list. Second seat: `claude-code:claude-opus-5-6`, in sessions apart from the code review, checked it. Each covered every line. The candidates that were inspected are named in the lines.

- **First check, at `a97644e3`, 20 lines.** The second seat corrected seven. Four became findings (F1, and F2 in three lines), one of them also with three wrong line numbers. One line said something wrong about what a test proves, and two gave a wrong line number. It also corrected three positions and one claim in the prose, and asked for the callers.
- **Second check, at `73a62df1`, 22 lines.** One line was corrected: the new helper was labelled `[new]` while an older test still held the same code (F3).
- **Third check, at `5ab40410`, 23 lines.** The eight lines that had changed were read against the code, and the other 15 had not changed. A script compared all identities with the report. No line was corrected, and no finding is open.

The commit named above is the fourth join with `main`. Its report against `8d9070d1` has the same 23 identities, and no file under `crates/` that this change touches differs from `5ab40410`. The maintainer's session compared them by script. No seat read the lines again.

The labels are 16 `[reuses]`, 2 `[extends]` and 5 `[new]`.

- [reuses] crates/ironafs-rx-lab/src/clock.rs:154 impl(<,S,:,Source,>,SystemClock,<,S,>) look	fn	4842..5358 | Calls `SystemClock::sample` at clock.rs:164 and `Deadline::evaluate_wait` (crates/ironafs-time/src/wait.rs:221) at clock.rs:165 after checking `cancel` and snapshotting `signal`, matching `SeededClock::evaluate_wait` (crates/ironafs-test-support/src/clock.rs:390) while taking `&dyn Watch` parameters. Top candidate: `FakeHost::look` (crates/xtask/src/cell/machine/tests.rs:168, score 42), which inspects fake host files rather than clocks.
- [reuses] crates/ironafs-rx-lab/tests/it/clock.rs:298 - boot_wait_detects_awake_failure_before_accepting_a_signal	fn	9646..10053 | Calls `Script::start`, `after` and `Flag` at clock.rs:299–308 to verify that `SystemClock::wait` returns `Waited::ClockFailed` on an awake-clock failure even with a raised signal. Top candidate: `boot_wait_detects_awake_failure_before_accepting_a_signal` (crates/ironafs-test-support/src/clock/tests.rs:333, score 80), which tests the separate `SeededClock` implementation in `ironafs-test-support` with `at`, `boot_deadline` and `counts`. Cut 4.
- [reuses] crates/ironafs-rx-lab/tests/it/clock.rs:314 - an_awake_regression_fails_the_boot_wait_and_extends_the_awake_wait	fn	10055..10662 | Calls `Script::start`, `after` and `Flag` at clock.rs:315–324 to check that an awake step back fails a boot wait despite a raised signal and extends an awake wait across two sleep slices. Top candidate: `boot_wait_detects_awake_failure_before_accepting_a_signal` (crates/ironafs-rx-lab/tests/it/clock.rs:298, score 53), which tests a failed read rather than a regression. Cut 3.
- [reuses] crates/ironafs-rx/src/machine/call.rs:39 - deadline_failure	fn	1143..1530 | Calls `Deadline::evaluate_wait` (crates/ironafs-time/src/wait.rs:221) at call.rs:40 with `raised = false` to share doubt and expiry precedence instead of repeating the checks inline. Compared with `remaining` (crates/ironafs-rx/src/machine/call.rs:27), which returns raw remaining time without checking doubt, and `Limit::missed` (crates/ironafs-rx/tests/it/machine_invariants/call.rs:33), which is the independent test oracle.
- [new] crates/ironafs-sim/src/sched.rs:686 - Readiness	struct	23001..23104 | Bundles the enabled entries, earliest pending jump duration and boot instant returned by `Run::readiness` (sched.rs:916) and unpacked by `Run::drive` (sched.rs:854). Compared with sibling scheduler structs in `crates/ironafs-sim/src/sched.rs` (`Wait`, `Polled`, `State`, `Run`); none holds the results of a single readiness scan.
- [reuses] crates/ironafs-sim/src/sched.rs:837 impl(Run) drive	fn	28037..30960 | Calls `Run::readiness` at sched.rs:854, passes its `next` duration to `Run::jump` (sched.rs:1013) at sched.rs:856, and reuses its `now` instant at sched.rs:870 instead of taking another boot-clock read. Top candidates: `count_fault` (crates/ironafs-client/src/mount_tables.rs:406, score 40) and `Connection::count_abort` (crates/ironafs-rx/src/machine.rs:45, score 40), which only increment `u64` counters.
- [extends] crates/ironafs-sim/src/sched.rs:916 impl(Run) readiness	fn	31252..33304 | Extends the removed `Run::enabled` (base crates/ironafs-sim/src/sched.rs:911) by folding in the earliest-wait scan from base `Run::jump` (base sched.rs:993), calling `State::outcome` (sched.rs:675) at sched.rs:930, `SeededClock::boot` once at sched.rs:953, and `BootDeadline::at(pending.due).remaining(now)` (`MonotonicDeadline::remaining`, crates/ironafs-time/src/instant.rs:175) at sched.rs:956 instead of repeating `checked_duration_since`/`unwrap_or` inline. Top candidates: `CancelOnSample::boot` (crates/ironafs-client/src/owner/calls/tests.rs:139, score 40), `DeadlineClock::boot` (crates/ironafs-client/src/owner/send_limit.rs:203, score 40) and `Time::boot` (crates/ironafs-client/tests/it/script.rs:320, score 40), all one-line `Clock::boot` forwarders.
- [new] crates/ironafs-sim/src/sched.rs:920 impl(Run)::readiness consider	closure	31438..31555 | Replaces the removed `consider` closure from `Run::jump` (base crates/ironafs-sim/src/sched.rs:996) inside `Run::readiness`, updating `next` with the smallest pending duration across both parked tasks (sched.rs:933) and world events (sched.rs:964). Compared with `Run::choose`'s local `age` closure (sched.rs:975); no shared `Option<Duration>` minimum helper exists in `crates/ironafs-sim`.
- [reuses] crates/ironafs-sim/src/sched.rs:1013 impl(Run) jump	fn	35068..35659 | Reuses the `next` duration computed by `Run::readiness` (sched.rs:916) instead of rescanning tasks and events, while keeping `Failure::Stuck` checks, `SeededClock::advance` (crates/ironafs-test-support/src/clock.rs:169) and `VIRTUAL_TIME_OVERFLOW`. Compared with `Run::drive` (sched.rs:837), which advances by `step_cost` after a chosen step rather than jumping while idle.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:338 - a_parked_waiter_stays_enabled_after_a_clock_failure_clears	fn	11517..12483 | Calls `boot_in` (sched/tests.rs:27) at sched/tests.rs:343 and `run_with_parked_clock_fault` (sched/tests.rs:365) at sched/tests.rs:349, replacing its inline `Run::new` / `start` / `drive` / `finish` harness with the shared helper so the cleared `ClockKind::Wall` fault runs once after the waiter parks instead of on every step (both the old and new forms fail when `Deadline::evaluate_wait` ignores a doubt count). Top candidate: `a_boot_failure_wakes_a_lone_awake_waiter_without_a_jump` (crates/ironafs-sim/src/sched/tests.rs:390, score 53), which leaves a boot failure active on an awake waiter rather than clearing a wall-clock failure on a boot waiter; remaining displayed candidates (`lowering_a_raised_signal_clears_it_for_the_next_wait` at sched/tests.rs:289, score 48; `teardown_skips_the_lost_baton_after_a_lower_id_task` at sched/tests.rs:1088, score 48; `sample` at crates/ironafs-test-support/src/clock/tests.rs:154, score 48; `an_awake_regression_wakes_only_the_boot_waiter` at sched/tests.rs:461, score 44) exercise signal lowering, lost-baton teardown, clock sampling or an awake regression on two waiters. Cut 4.
- [new] crates/ironafs-sim/src/sched/tests.rs:365 - run_with_parked_clock_fault	fn	12563..13239 | Extracts the `Run::new(&Config::new("clock", 1), ...)` / cloned `SeededClock` / `start` / `drive` (firing `fault(&clock)` once `steps == tasks.len()`) / `finish` harness, used by all four clock-fault tests (sched/tests.rs:349, 402, 444 and 486). No report candidates at floor 40 (cut 0), as `a_parked_waiter_stays_enabled_after_a_clock_failure_clears` (sched/tests.rs:338) now calls this helper. Compared with neighbours: `run_shared` (sched/tests.rs:1166) does not serve because `prepare` (sched.rs:436) builds `Setup` before `Run::new`, its only step hook is `slow` for the latency-overflow plant, and it returns `Arc<Shared>` only after `run.complete(setup)`; `run_push_into` (sched/tests.rs:1203) wraps `run_shared` for `caller_and_acceptor` over `SharedWorld` with `slow` and a trace `sink` and cannot expose `SeededClock` or inject a clock fault; `run_without_threads` (sched/tests.rs:127) leaves slots unspawned and returns an undriven `Run`.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:390 - a_boot_failure_wakes_a_lone_awake_waiter_without_a_jump	fn	13241..13982 | Calls `awake_in` (sched/tests.rs:36) at sched/tests.rs:392 and `run_with_parked_clock_fault` (sched/tests.rs:365) at sched/tests.rs:402 to verify that a boot read failure wakes a lone awake waiter without a time jump. Top candidates: `an_awake_regression_wakes_only_the_boot_waiter` (crates/ironafs-sim/src/sched/tests.rs:461, score 58), which injects an awake regression on two waiters; `a_parked_waiter_stays_enabled_after_a_clock_failure_clears` (sched/tests.rs:338, score 53), which tests a cleared wall-clock failure on a boot waiter; and `a_boot_failure_enables_both_waiters_in_either_order_and_replays` (sched/tests.rs:413, score 52), which tests two waiters with recovery and replay. Cut 4.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:413 - a_boot_failure_enables_both_waiters_in_either_order_and_replays	fn	13984..15748 | Calls `once` (sched/tests.rs:443, which calls `run_with_parked_clock_fault` at sched/tests.rs:444), `decisions` at sched/tests.rs:451 and `assert_replays` (sched/tests.rs:1156) at sched/tests.rs:456 for both `[Awake, Boot]` and `[Boot, Awake]` task orders to check that both waiters are enabled at decision 2 and replay identically. Top candidates: `a_boot_failure_wakes_a_lone_awake_waiter_without_a_jump` (crates/ironafs-sim/src/sched/tests.rs:390, score 52), which runs one awake waiter without recovery or replay, and `an_awake_regression_wakes_only_the_boot_waiter` (sched/tests.rs:461, score 44), which injects an awake regression rather than a boot failure. Cut 2.
- [new] crates/ironafs-sim/src/sched/tests.rs:418 a_boot_failure_enables_both_waiters_in_either_order_and_replays tasks	closure	14188..15225 | Builds the replayable two-task vector for `run_with_parked_clock_fault` (sched/tests.rs:365) via `once` (sched/tests.rs:443), cloning `&Arc<SeededClock>` into each task so the first woken waiter clears the boot failure while its sibling is still parked. Top and only candidate: `waiter` (crates/ironafs-sim/src/sched/tests.rs:419, score 57), its own nested task-body factory; compared with the one-shot `|_| vec![...]` closures at sched/tests.rs:351, 404 and 488, which need neither `&Arc<SeededClock>` nor replay reuse.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:419 a_boot_failure_enables_both_waiters_in_either_order_and_replays::tasks waiter	closure	14241..15102 | Calls `boot_in` (sched/tests.rs:27) at sched/tests.rs:424 or `awake_in` (sched/tests.rs:36) at sched/tests.rs:426 for each task's `ClockKind`, asserts `Waited::ClockFailed` and clears the boot failure while the sibling task is still parked. Top and only candidate: `tasks` (crates/ironafs-sim/src/sched/tests.rs:418, score 57), which is its enclosing task-list factory closure.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:443 a_boot_failure_enables_both_waiters_in_either_order_and_replays once	closure	15234..15404 | Calls `run_with_parked_clock_fault` (sched/tests.rs:365) at sched/tests.rs:444 with `replay`, `tasks` (sched/tests.rs:418) and the boot-failure injector so `assert_replays` (sched/tests.rs:1156) can replay the scenario. Candidates: `an_overflowing_push_does_not_stop_a_release_of_the_same_poll::once` (crates/ironafs-sim/src/sched/tests.rs:1441, score 42), `a_world_push_reaches_an_accepting_task_and_its_answer_settles_it::once` (sched/tests.rs:925, score 40) and `run_push_into::once` (sched/tests.rs:1210, score 40), which run `SharedWorld` push scenarios via `run_shared` or `run_push` rather than clock-fault runs.
- [reuses] crates/ironafs-sim/src/sched/tests.rs:461 - an_awake_regression_wakes_only_the_boot_waiter	fn	15750..17128 | Calls `boot_in` (sched/tests.rs:27) at sched/tests.rs:468, `awake_in` (sched/tests.rs:36) at sched/tests.rs:479, `run_with_parked_clock_fault` (sched/tests.rs:365) at sched/tests.rs:486 and `decisions` at sched/tests.rs:502 to check that an awake regression enables only the boot waiter without a d2 time jump while the awake waiter finishes after `delay`. Top candidate: `a_boot_failure_wakes_a_lone_awake_waiter_without_a_jump` (crates/ironafs-sim/src/sched/tests.rs:390, score 58), which injects a boot read failure on one awake waiter instead of an awake regression on two waiters; remaining displayed candidates (`sample` at crates/ironafs-test-support/src/clock/tests.rs:154, score 48; `assert_push_only_expired` at sched/tests.rs:1266, score 46; `expiring_one_push_keeps_the_next_push_signalled` at sched/tests.rs:1009, score 45; `lowering_a_raised_signal_clears_it_for_the_next_wait` at sched/tests.rs:289, score 44) exercise unrelated clock, push or signal paths. Cut 8.
- [reuses] crates/ironafs-test-support/src/clock.rs:390 impl(SeededClock) evaluate_wait	fn	14360..14802 | Calls `SeededClock::sample` at clock.rs:400 and `Deadline::evaluate_wait` (crates/ironafs-time/src/wait.rs:221) at clock.rs:401 after checking `cancelled` and calling `signal()`, while keeping the bool-and-closure interface used by `State::outcome` (crates/ironafs-sim/src/sched.rs:675) and `SeededClock::wait` (clock.rs:371). Top candidate: `Deadline::evaluate_wait` (crates/ironafs-time/src/wait.rs:221, score 42), which this method delegates to.
- [reuses] crates/ironafs-test-support/src/clock/tests.rs:333 - boot_wait_detects_awake_failure_before_accepting_a_signal	fn	10975..11423 | Calls `at`, `boot_deadline`, `Flag` and `counts` at clock/tests.rs:334–343 to verify `SeededClock::wait` returns `Waited::ClockFailed` on an awake failure despite a raised signal and records one doubt on each count and one episode. Top candidate: `boot_wait_detects_awake_failure_before_accepting_a_signal` (crates/ironafs-rx-lab/tests/it/clock.rs:298, score 80), which tests the separate `SystemClock` implementation in `ironafs-rx-lab` over `Script`. Cut 11.
- [extends] crates/ironafs-test-support/src/clock/tests.rs:419 - wait_after_a_regression_fails_boot_deadlines_only	fn	13638..14351 | Extends the removed `wait_after_a_regression_fails_boot_deadlines_and_not_awake_ones` (base crates/ironafs-test-support/src/clock/tests.rs:405) to loop over both `ClockKind::Awake` and `ClockKind::Boot` regressions, reusing `at`, `boot_deadline` and `awake_deadline`. Top candidate: `wait_on_a_latched_deadline_fails_after_the_fault_clears` (crates/ironafs-test-support/src/clock/tests.rs:403, score 57), which tests a cleared read failure that fails both deadlines. Cut 3.
- [new] crates/ironafs-time/src/wait.rs:221 impl(Deadline) evaluate_wait	fn	7763..8337 | Defines the single post-cancel, post-sample wait evaluation rule on `Deadline` using `MonotonicDeadline::remaining` (crates/ironafs-time/src/instant.rs:175), now shared by `SystemClock::look`, `SeededClock::evaluate_wait`, `deadline_failure` and the `Stopped::wait` doc example. Top candidate: `SeededClock::evaluate_wait` (crates/ironafs-test-support/src/clock.rs:390, score 42), which performs the cancel check, signal snapshot and `Clock::sample` before calling this method.
- [reuses] crates/ironafs-time/src/wait/tests.rs:159 - evaluate_wait_orders_doubt_before_expiry_before_signal	fn	5394..6118 | Calls the local `stamp` helper (wait/tests.rs:17), `Deadline::boot_after` and `Deadline::awake_after` to check that `Deadline::evaluate_wait` orders excess doubt before expiry before a raised signal for both clocks. Top candidate: `evaluate_wait_returns_the_pending_time_on_the_deadline_clock` (crates/ironafs-time/src/wait/tests.rs:182, score 50), which checks pending `Continue(Duration)` results instead of terminal `Break(Waited)` outcomes.
- [reuses] crates/ironafs-time/src/wait/tests.rs:182 - evaluate_wait_returns_the_pending_time_on_the_deadline_clock	fn	6120..6667 | Calls the local `stamp` helper (wait/tests.rs:17), `Deadline::boot_after` and `Deadline::awake_after` to verify `Deadline::evaluate_wait` returns the remaining time on the deadline's own clock while ignoring doubt on the other clock. Top candidate: `evaluate_wait_orders_doubt_before_expiry_before_signal` (crates/ironafs-time/src/wait/tests.rs:159, score 50), which checks terminal outcomes; `boot_deadline` and `awake_deadline` (crates/ironafs-test-support/src/clock/tests.rs:288, 298, score 43) wrap `SeededClock` sampling.

### Compared by hand

- **`crates/ironafs-time/src/seam.rs`:** only doc comments changed. The example clock `Stopped` now takes a full sample and calls `evaluate_wait`, like the seeded clock and the lab clock. The other clocks in the workspace were compared too. The test clocks and `DeadlineClock` pass a wait on to an inner clock, some after a scripted step, or always fail. None evaluates a deadline itself.
- **Moved:** none.
- **Removed:** `Run::enabled` and the closure `consider` of `Run::jump`, both now in `Run::readiness`; and the test `wait_after_a_regression_fails_boot_deadlines_and_not_awake_ones`, which became `wait_after_a_regression_fails_boot_deadlines_only` and covers both clocks.
- **Context:** `Waited` changed only in its doc comments.
- **Callers.** The seven places that call `deadline_failure`, five in `ironafs-rx` and two in `ironafs-client`, are unchanged and get the same result as before for every input. `State::outcome` is called by `Run::readiness` and `TaskCx::wait`, and both follow the new rule. The client's one call of `Clock::wait`, in `owner/calls.rs`, can now end as `ClockFailed` because of another clock than the deadline's. It already handles that outcome.
- **Left as they are:** the two tests with the same name and a score of 80 check two different clocks with different fixtures. `Limit::missed`, in the tests of the Rx machine, keeps its own copy of the rule on purpose, to check the machine against it.

## What is owed

- The owner's answer on the departures above, with the merge.

Written by claude-code:claude-opus-5-6 for the maintainer.
