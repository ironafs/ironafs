<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the planted verdict cases as independent tests

Class I. The change has no issue number yet. Implementation commit
`460585f983c14dcb079e8b81568244c899019dfb`
(tree `9c28a563b35cf6ac03fade97796a71e4b3ef1031`) on base
`6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`.

**State: no review seat has run.** This record holds the author's evidence
only. The code review, the consistency pass with its verdicts and the full
`cargo xtask check` are MISSING.

## What the change does

`reuse_report_plants_enforce_verdicts` ran 50 planted cases in sequence and
reached the test runner's limit of 60 seconds in at least three full checks
on a busy Mac. The cases are now in eight groups, each with its own repository,
scratch directory and test. The limit, the inputs of the cases and their
expected results are unchanged.

| Seat | Agent, served model and effort | Result |
|---|---|---|
| Implementation | `claude-code`, `claude-opus-5-6` | Implemented the commit above |

## Measurements

EXECUTED on macOS Arm64 on 2026-12-24. A wrapper in front of `git` and
`cargo` counted the processes.

| Test | Git | `cargo metadata` |
|---|---|---|
| Before: `reuse_report_plants_enforce_verdicts` | 782 | 94 |
| `records_must_be_current_at_the_head` | 188 | 18 |
| `records_without_exact_verdicts_are_refused` | 144 | 16 |
| `a_new_verdict_is_refused_from_the_threshold_up` | 127 | 14 |
| `records_without_a_valid_section_are_refused` | 112 | 12 |
| `ranges_ask_for_verdicts_on_definitions_only` | 100 | 16 |
| `other_labels_are_accepted_at_the_threshold` | 90 | 8 |
| `an_edited_item_keeps_its_origin` | 47 | 6 |
| `doctored_reports_are_refused` | 32 | 6 |

`cargo metadata` took about 37 ms and each Git command about 10 ms, 11 of
the 16 seconds of the counted run. Only a few of these processes are set-up.
The rest belong to the check under test, so none was removed.

Other builds ran on the machine, with a load average between 67 and 84. The
old test alone took 21.5, 10.6 and 10.6 seconds. A few minutes later the
slowest new test took 5.1, 5.2 and 5.7 seconds, with all of the self-test's
tests running side by side. MISSING: a time on a quiet machine.

In 85 recorded runs of the old test on this machine the times were between
3.3 and 60 seconds, with a median of 10.7. Fourteen took more than 40, and
three of those reached the limit.

## Evidence

| What | Result |
|---|---|
| `cargo clippy --all-targets -p xtask` | no warnings |
| `cargo nextest run -p xtask --retries 0 --no-tests fail reuse_report` | 55 passed, one reported as leaky (`sections_preserve_identity_and_stop_at_a_peer_or_parent`, not changed here) |
| `cargo fmt --all --check`, `cargo xtask check-length`, `reuse lint` | exit 0 |
| `cargo xtask reuse-report --self-test` | exit 0, the same line as before |
| one wrong expected result planted in each group | all eight group tests failed; the command exited 1 and named the planted cases |
| the case `finding` taken out of its group's list | `verdict_groups_hold_every_case_once` and the group's test failed |
| the case `finding` also listed in a second group | the same completeness test and the second group's test failed |
| the group `Edits` without a test, its cases taken off the full list | `verdict_groups_hold_every_case_once` failed |

Each planted fault was removed again before the commit.

The cases now start from a clean repository. Before, a case could find
files that an earlier group had left in the working tree. The author
compared the lines of the old and the new file: every case keeps its name,
input and expected result.

## Reuse

`cargo xtask reuse-report --worktree HEAD` ran on the base with the change
in the working tree, and again on the commit's range with the same rows. The
report's floor is 40 and its cap five. No added or changed definition has a match that scores
100 or more. The highest score is 93, for `self_test.rs` `run` against the
`run` of `fuzz/self_test.rs`, another check's entry point. The callers were
traced by hand: `self_test::run` is called by `reuse_report::run` only, and
`requirement::run` by `self_test::run` and `check_group`. The many other
callers in the report call different functions named `run`.

Written by claude-code:claude-opus-5-6.
