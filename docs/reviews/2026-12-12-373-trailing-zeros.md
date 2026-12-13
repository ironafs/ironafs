<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #373, trimming replay choices in one place

Class I. Branch `m2a-373-trailing-zeros`, base `main` at `4442a47f`,
reviewed change `077a60eb`.

## What the change does

INSPECTED at `077a60eb` against #373. In `ironafs-test-support` the
shrinker and the exhaustive sweep now use one `pub(crate)` function in
`source.rs`, which owns `Recording`. Replay supplies zero past the end
of the choices. Dropping trailing zeros preserves the input and sharing
the rule keeps both paths in step. The public API is unchanged.

At pickup the implementer confirmed that the two original bodies were
identical and all four callers allowed trimming. No contradiction was
raised. The acceptance-defect count at pickup is 0, as recorded in the
[brief review](2026-12-12-149c-issue-briefs.md).

## Seats

INSPECTED the review run, transcript and verdict of 2026-12-12 Pacific.
Codex wrote the change through the Codex CLI. GLM was the first reviewer
for this Codex-written Class I change. The lane completed 37 turns and
reported no quota headroom figure.

| Seat | Served model, effort | Range | Verdict |
|---|---|---|---|
| First review and consistency pass, GLM (`glm`) | `glm-5.4`, high | `4442a47f..077a60eb` | PASS, 0 findings, 0 uncertainties (uncalibrated on IronAFS) |

The owner directed two departures from [workflow §2](../workflow.md#2-roles-and-lanes)
on 2026-12-12. GLM used `glm-5.4` in place of the `glm-5.3` pin.
Codex used `gpt-6.3-astra` at xhigh with fast mode off and the default
service tier. Section 2 specifies fast mode.

## Findings and dispositions

GLM accepted the direct call to `crate::shrink::shrink`. The public
`Property::shrink_budget(0)` sets the budget, but `run` and `run_with`
generate cases from a seed. Neither accepts a supplied `Recording`, and
`Property::regression` only replays. The runner passes the raw recording
to the same shrinker and copies its choices into the counterexample
(`property.rs:414–440`). With the raw input asserted, a zero budget,
a callback that always returns `None` and zero runs asserted, only the
initial trim at `shrink.rs:68` can account for the result.

There were no findings or uncertainties and no fix round. The branch
did not merge `main`, so workflow §3 step 8 required no separate
whole-change read. Commit `d11a27f5` added only the batch review and
its index row. The reviewed code and tests are unchanged.

## Reuse and neighbours

EXECUTED on macOS arm64 on 2026-12-12 Pacific,
`cargo xtask reuse-report 4442a47f..077a60eb`, exit 0. The
report lists four additions and the two removed functions, floor 40,
cap 5, cut 0 on every item. INSPECTED GLM’s comparisons of all seven
printed candidates, four for the regression and three for its generator.
The helper and direct test had empty candidate lists. GLM checked the
old bodies, all four calls, the imports, the replay helper `replayed`
and the neighbouring tests. The table follows the existing source tests
and the failure assertion follows `sweep/tests.rs`. GLM found no code
or layout departure.

GLM supplied the four verdicts below for the change’s own report,
`cargo xtask reuse-report 4442a47f..077a60eb`.

## Consistency pass

Commit: 077a60eb81dae9694b86b1a2422ff162040c78e9

- [reuses] crates/ironafs-test-support/src/source.rs:690 - without_trailing_zeros	fn	25492..25647 | consolidates the two identical removed private copies (`shrink.rs:305`, `sweep.rs:211`) into one `pub(crate)` helper in `source.rs` called by `shrink.rs` and `sweep.rs`; workspace grep found no other copy.
- [new] crates/ironafs-test-support/src/source/tests.rs:75 - replay_choices_omit_only_trailing_zeros	fn	2433..2889 | no equivalent found; compared against `source/tests.rs:64` (`replay_past_end_draws_zero_choices`), `sweep/tests.rs:145` (`failed_choices_drop_trailing_zeros`), and `shrink/tests.rs:215` (`shrink_ignores_trailing_zero_choices`), none of which tests `without_trailing_zeros` directly over empty, all-zero, leading-zero, interior-zero, and multi-trailing-zero cases.
- [new] crates/ironafs-test-support/src/source/tests.rs:94 - sweep_and_zero_budget_shrink_omit_the_same_trailing_zeros	fn	2891..3782 | no equivalent found; compared against `sweep/tests.rs:145` (`failed_choices_drop_trailing_zeros`), `source/tests.rs:385` (`vec_of_records_a_span_for_each_element_past_minimum`), `sweep/tests.rs:114` (`run_failing_input_reports_first_in_choice_order`), `sweep/tests.rs:131` (`run_failing_input_by_error_has_no_location`), and `shrink/tests.rs:215` (`shrink_ignores_trailing_zero_choices`), none of which cross-checks `Exhaustive` against zero-budget `shrink` on an independently recorded raw input.
- [new] crates/ironafs-test-support/src/source/tests.rs:96 sweep_and_zero_budget_shrink_omit_the_same_trailing_zeros generate	closure	3003..3110 | no equivalent found; compared against `shrink/tests.rs:303` (`shrink_struct_elements_replay_from_minimal_choices`), `tests/it/property.rs:229` (`run_planted_record_array_shrinks_to_one_record`), and `property/tests.rs:167` (`generator_labels_count_fresh_cases_through_the_first_failure`), none of which generates five binary draws `[u64; 5]`.

## Evidence

All local runs below were on macOS arm64 on 2026-12-12 Pacific.
The implementer tested the candidate on `4442a47f`. Its saved diff
matches `git diff 4442a47f..077a60eb -- crates` byte for byte. For
each focused run the implementer used `cargo nextest run -p
ironafs-test-support --retries 0 --no-tests fail` followed by the
test name below.

1. **One definition and four calls — PASS.** EXECUTED
   `git grep -n 'without_trailing_zeros' -- crates`, exit 0. At
   `077a60eb` the only definition is `pub(crate)` in `source.rs:690`.
   The shrinker trims the initial best, a candidate and a new recording
   at `shrink.rs:68`, `:122` and `:140`. The sweep trims the saved
   failure at `sweep.rs:173`. The other matches are two imports and
   the unit test. INSPECTED both deletions at `shrink.rs:305` and
   `sweep.rs:211` in the base. GLM found no renamed copy and no
   re-export from `lib.rs`. Continuing enumeration keeps all draws.
2. **Direct test — PASS.** EXECUTED by the implementer with
   `source::tests::replay_choices_omit_only_trailing_zeros`.
   Before the move it exited 101 with E0425 for the missing helper.
   A version that removed every zero returned `[1, 2]` for `[1, 0, 2]`
   and failed with exit 100. The shared helper passed with exit 0.
   The test maps `[]`, `[0]` and `[0, 0]` to `[]`, maps `[1, 0, 2]`
   and `[1, 0, 2, 0, 0]` to `[1, 0, 2]`, and keeps `[0, 3]`.
   The existing shrink and sweep path tests are unchanged.
3. **Independent regression — PASS.** EXECUTED by the implementer with
   `source::tests::sweep_and_zero_budget_shrink_omit_the_same_trailing_zeros`.
   Five binary draws fail only on `[1, 0, 1, 0, 0]`. With bound 32 the
   sweep saves `[1, 0, 1]`. The test separately records all five draws
   with `Source::from_choices` and asserts the raw choices before calling
   the shrinker. It gets `[1, 0, 1]` with zero runs. The original copies
   passed. Bypassing each initial trim in turn left all five choices
   in the affected result (exit 100 each). The shared helper passed
   both assertions (exit 0).
4. **Workspace checks — local PASS, hosted CI pending.** EXECUTED the
   checks below. The consistency pass records the shared helper as
   `[reuses]`. MISSING the hosted CI result until the pull request opens.

| Run | Command | Exit and result |
|---|---|---|
| Implementer, candidate | `cargo fmt --all --check` | 0 |
| Implementer, candidate | `cargo clippy --all-targets --workspace` | 0, no warnings |
| Implementer, candidate | `cargo nextest run --workspace --retries 0 --no-tests fail` | 0, 2,073 passed, one ignored subprocess fixture |
| Implementer, candidate | `cargo test --doc --workspace` | 0, 80 passed |
| Implementer, candidate | `cargo xtask check` | 1, the final isolated run stopped at the read-only advisory database lock |
| Controller, `077a60eb` with network access | `cargo xtask check` | 0, 2,073 nextest passes, 80 doc-tests passed and `cargo deny check` passed |

The implementer’s first aggregate stopped at the unstaged files in
`check-length`. An isolated checkout with the same changes staged first
stopped at the workflow lint self-test. That self-test passed separately
and on the next run. A writable cache allowed an offline advisory check,
but the refresh needed network access. EXECUTED by the controller
with network access at `077a60eb`, `cargo xtask check` exited 0.
The host had no applicable ABI row.

Written by codex:gpt-6.3-astra for the maintainer.
