<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #365, workflow lint and aggregate jobs

Class I. Branch `m2a-365-workflow-lint`, base `main` at `d85ac2ab`. Both
seats reviewed the implementation at `6f0f6d00`.

## What the change does

INSPECTED at `6f0f6d00` under `.github/workflows/` and `crates/xtask/src/`.

- The `lint` jobs in `ci.yml` and `ci-main.yml` verify both archives by
  SHA-256 before extraction. They pass the two executable paths to
  `cargo xtask lint-workflows` and its `--self-test`. The command gives
  actionlint the ShellCheck path and every workflow file. It requires
  exactly one clean result per file. Locally, `cargo xtask check` runs
  both commands when both tools are present and names any missing tool
  when it skips them.
- A new job could previously be left out of both the aggregate and the
  fixed `NEEDS` list. `check-workflows` now derives the dependencies of
  `ci-pr-ok` and `ci-main-ok` from each workflow's job keys, excluding
  the aggregate itself and `ci-ok`. Each dependency must appear once in
  `needs`, supply one distinct result and be tested once for `success`
  in the final `[[ … ]]` conjunction. Only the PR origin guard and the
  unchanged result `printf` may precede it. The separate `ci-ok` check
  still requires just `ci-pr-ok`. All three workflow pins were updated.

## Seats

The implementer was codex, `gpt-6.3-astra` at xhigh through the codex CLI.
OpenAI held no review seat. Both off-peak runs reported `GATE OK` and
neither reported quota headroom (INSPECTED, 2026-12-12).

| Seat | Agent, served model, effort | Range | Verdict |
|---|---|---|---|
| First review and consistency pass | GLM (`glm`), `glm-5.3`, high | `d85ac2ab..6f0f6d00` | PASS, 0 findings (consistency pass uncalibrated on IronAFS) |
| Second review and consistency pass | DeepSeek (`deepseek`), `deepseek-flash`, max | `d85ac2ab..6f0f6d00` | PASS, 0 findings (uncalibrated on IronAFS) |

GLM 5.3 high passed the [code-review calibration](2026-11-21-lane-calibration.md#what-the-pass-covers).

## Findings and dispositions

Neither seat raised a finding. GLM marked five items `uncertain` and
DeepSeek seven. They appear below in each seat's order. The local runs
were on macOS arm64 on 2026-12-12.

| Seat | Question or observation | Evidence | Disposition |
|---|---|---|---|
| GLM | Second PR pin without `ci-ok` | EXECUTED | Removing just the compatibility job from `6f0f6d00` gives blob `335e516d`, matching the pin. The self-test accepted that variant. |
| GLM | Format of actionlint's verbose output | EXECUTED | The pinned version produced the per-file totals accepted at `6f0f6d00`. The separate probe below also reproduced the disabled-rule message. |
| GLM | Licence check in the PR | INSPECTED | The PR description names both licences and checks this use against each release's licence file. |
| GLM | Hosted evidence for both workflows | MISSING | The final PR head's lint log is pending. The first `ci-main.yml` log follows the merge. |
| GLM | GLM did not rerun the checks | EXECUTED | The controller repeated both lint runs at `6f0f6d00`. The implementer's full batch passed only with cargo-deny offline. |
| DeepSeek | Hosted download, verification and extraction | MISSING | The controller verified the downloads separately. The complete Linux step awaits the final PR head. |
| DeepSeek | A synthetic test supplied the disabled-rule message | EXECUTED | On clean input with a nonexistent ShellCheck path at `6f0f6d00`, actionlint 1.7.12 exited 0 and printed `Rule "shellcheck" was disabled` on stderr. |
| DeepSeek | Could a local `.shellcheckrc` suppress SC2086? | EXECUTED | Refuted by the controller's probe with both pins. SC2086 still appeared with the repository exclusion. Attempts to disable it through the home and configuration directories still exited 1. |
| DeepSeek | Could job-level `continue-on-error` hide a failed aggregate check? | INSPECTED | Refuted by the controller's probe. The job's check run still fails, `check_terminal` requires `always()`, and a job edit needs a reviewed pin. |
| DeepSeek | Workflow fixes counted without rerunning the baseline | EXECUTED | At `d85ac2ab` each file had one SC2016, two SC2086 and two SC2024 findings. At `6f0f6d00` both had zero, with no exclusions. |
| DeepSeek | Workflow pins and parsing of the real aggregates | EXECUTED | The PR and main blobs match `e8a28fad` and `f7a5ca8a`. Both workflows passed `check-workflows`. Its self-test also accepted the PR without `ci-ok`. |
| DeepSeek | Reuse, runner labels and sibling steps | INSPECTED | Both seats accepted the departures below and found no missed reuse. |

## Whole-change read

The branch merged `main` after review began, so a fresh session read the
whole change (`docs/workflow.md` §3 step 8). The merge, `16e01cfe`,
brought in #149 stage B and #366. It resolved conflicts in `args.rs` and
`workflows/policy.rs`, recomputed the workflow pins and adapted the
self-test's approved-base fixture to `main`'s `ci.yml`.

| Pin | Value |
|---|---|
| Target base | `998b6f9f20bea575e46d35652e630ae78489a278` |
| Pull request head | `16e01cfee7cca9f4d514a54befe080ed72d7f099` |
| Candidate squash tree | `f412dede6599ab52c18f4e977e3c1db00057963f` |

GLM (`glm-5.3`, high; uncalibrated on IronAFS) read the entire diff from
the base to that tree in a fresh session: PASS, no findings. Its four
uncertainties concern evidence it could not reach without network (the
tool checksums and hosted logs, which the controller verified or which
come with the pull request) and the second base pin, which only explicit
manifest admission uses.

EXECUTED by the controller at `16e01cfe`: `cargo xtask check` exited 0
with a live advisory refresh, and `cargo xtask lint-workflows` with
actionlint 1.7.12 and ShellCheck 0.11.0 reported zero findings in both
workflows.

Known limitation, present on both parents and unchanged here: explicit
`check-workflows --manifest` admission refuses `main`'s historical
`ci-main.yml`, because `ci-main.yml` has one pin for every role. No CI job
and no `cargo xtask check` step runs manifest admission (INSPECTED and
EXECUTED by the implementer on `8a1d02f3`, `998b6f9f` and the merge).

## Consistency pass

Commit: 16e01cfee7cca9f4d514a54befe080ed72d7f099

The verdicts below are the whole-change seat's, for
`cargo xtask reuse-report 998b6f9f..16e01cfe` (45 added or changed rows,
one removed, two manual; floor 40, cap 5). The controller checked them by
identity against its own run of that report: 45 of 45, none missing,
unknown or duplicated.

- [new] crates/xtask/src/args.rs:147 parse tool	closure	5094..5381 | filter for the two tool arguments; sites compared: parse_report's rev() filter and parse_workflows' manifest-path filter, which reject empty and dash-prefixed arguments the same way
- [extends] crates/xtask/src/args/tests.rs:332 - parse_workflow_lint_requires_both_tools_and_only_allows_self_test	fn	9884..11030 | extends the parse_* table tests in the same file (parse_rejects_unknown_command, parse_requires_hooks_subcommand, parse_accepts_force_only_for_install)
- [reuses] crates/xtask/src/check.rs:93 - workflow_lint	fn	3245..3803 | reuses in_path and report_skipped exactly as check.rs already reports the missing reuse and cargo-deny tools
- [extends] crates/xtask/src/check/tests.rs:14 - workflow_lint_reports_every_absent_tool_and_skips_both_checks	fn	284..824 | extends check_reports_each_missing_optional_tool_by_name's present/expected table to the new skip combinations
- [new] crates/xtask/src/workflows.rs:25 - DIRECTORY	const	526..570 | single definition of the workflow path; compared LOCAL_ACTION_FILES and MAX_FILES beside it and the two joined literals it replaces
- [reuses] crates/xtask/src/workflows/lint.rs:16 - CHECK	const	374..411 | reuses the per-module `const CHECK` pattern the report scores against abi.rs, bans.rs, deps/self_test.rs and fuzz.rs
- [reuses] crates/xtask/src/workflows/lint.rs:23 - run	fn	586..1602 | reuses fixture::fresh_dir/build_dir_of/write_file/remove_dir and matrix::LABELS, the scratch-directory pattern of the existing xtask self-tests
- [new] crates/xtask/src/workflows/lint.rs:54 - tool_path	fn	1705..1941 | sites compared: check.rs run_command and the parent-directory resolution in pure.rs toolchain_sysroot; the report's other candidates (wipe/capture.rs canonical, os/pin.rs rustup_path, bans.rs clippy_driver) I did not open myself
- [new] crates/xtask/src/workflows/lint.rs:62 - invoke	fn	1943..4249 | reuses inspect() for the file set and output_text() for the version probes; compared check.rs run's command handling and Error::check_status; no equivalent file-selection-and-invoke helper existed
- [reuses] crates/xtask/src/workflows/lint.rs:83 invoke report	closure	2557..2619 | reuses the Error::io("report …") write-failure mapper used at the writeln sites in check.rs and the self-tests
- [new] crates/xtask/src/workflows/lint.rs:136 - completed	fn	4320..4960 | sites compared: the Error::UnexpectedOutput refusals of unparsable output in lib.rs output_text and json.rs parse (report score); no existing per-file completion proof found
- [new] crates/xtask/src/workflows/lint/self_test.rs:12 - CLEAN	const	308..432 | sites compared: the minimal job shape of the parked/measurement fixtures and matrix::LABELS for the ubuntu-24.04 label
- [extends] crates/xtask/src/workflows/lint/self_test.rs:14 - run	fn	434..2347 | extends the plant-assert-Error::self_test pattern the report scores against fuzz_deny.rs run and deps/self_test.rs run
- [new] crates/xtask/src/workflows/lint/self_test.rs:26 run lint	closure	793..874 | output-discarding closure for repeated invocations; no equivalent opened by me, only the report's scores (fuzz_deny/self_test.rs run)
- [reuses] crates/xtask/src/workflows/lint/self_test.rs:27 run report	closure	879..951 | reuses the Error::io("report workflow lint self-test") mapper as self_test.rs check() does
- [new] crates/xtask/src/workflows/lint/tests.rs:8 - FILE	const	207..253 | plain unit-test fixture; compared fuzz/registry.rs FILE (report score) and the consts in the sibling lint module
- [new] crates/xtask/src/workflows/lint/tests.rs:9 - DONE	const	254..342 | pins the exact verbose total line completed() must accept; no existing equivalent (report lists cell/archive tests CLEAN and the unscanned_case consts)
- [extends] crates/xtask/src/workflows/lint/tests.rs:12 - workflow_lint_requires_an_unambiguous_result_per_file	fn	344..647 | extends the table-assertion shape of the args/tests.rs parse_* tests to the duplicate-total refusal
- [extends] crates/xtask/src/workflows/lint/tests.rs:22 - workflow_lint_refuses_a_silent_skip_or_incomplete_output	fn	649..1184 | same table shape; four refusals plus the acceptance, asserting Error::UnexpectedOutput("actionlint")
- [departure] crates/xtask/src/workflows/policy.rs:112 - RESULT_PRINTF	const	4314..4559 | replaces the removed NEEDS constant with pinned diagnostic text; coverage stays derived from the job keys, so this is the departure the issue itself names ("the result printf, unchanged")
- [reuses] crates/xtask/src/workflows/policy.rs:546 check_content is_candidate	closure	19808..19876 | factors the two `name != terminal && name != "ci-ok"` predicates already in check_content into one shared closure
- [extends] crates/xtask/src/workflows/policy.rs:668 - result_variables	fn	24074..25068 | extends check_terminal's ORIGIN_ENV exact-binding checks to needs-result bindings, reusing BTreeSet bookkeeping and the literal-set idea
- [reuses] crates/xtask/src/workflows/policy.rs:696 - shell_variable	fn	25070..25171 | delegates to matrix::identifier, whose visibility this change widens
- [extends] crates/xtask/src/workflows/policy/tests.rs:12 - terminal_step_refuses_overrides_that_skip_or_mask_the_check	fn	403..1124 | extends the check_content-driven unit-test pattern of review_compatibility_job_* in the same file
- [new] crates/xtask/src/workflows/policy/tests.rs:34 - terminal_refuses_incomplete_or_ambiguous_coverage_before_pin_matching	fn	1126..3075 | sites compared: the replace()-based CASES table in workflows/self_test.rs and the existing check_content assertions in this file
- [extends] crates/xtask/src/workflows/self_test.rs:557 - check_terminals	fn	19114..20964 | extends the check_admission/check_parked stage pattern, reusing replace/check/inspect/Error::self_test
- [new] crates/xtask/src/workflows/self_test.rs:606 - approved_pr_base	fn	21172..22317 | replaces check_admission's inline base construction; reuses PR and the MIXED fixture; no equivalent existed
- [new] crates/xtask/src/workflows/self_test.rs:625 approved_pr_base body	closure	21946..22233 | shared range extractor for the two swapped step bodies; compared replace()'s split_once usage (trailers.rs head_message in the report's score)
- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1269 | adds the LintWorkflows variant beside CheckWorkflows(mode)
- [extends] crates/xtask/src/args.rs:83 - UsageError	enum	1565..2018 | adds MissingWorkflowTool beside MissingWorkflowManifest
- [extends] crates/xtask/src/args.rs:101 impl(fmt,::,Display,for,UsageError) fmt	fn	2059..4471 | usage string gains the lint-workflows clause in the existing single write!; the reuse-report --require text is untouched
- [extends] crates/xtask/src/args.rs:140 - parse	fn	4627..7210 | routes the new command through parse_self_test like the check-bans and check-workflows arms; parse_report untouched
- [extends] crates/xtask/src/check.rs:20 - run	fn	500..3243 | inserts workflow_lint after the workflows checks, in the position the reuse and cargo-deny checks already occupy; reuses in_path
- [extends] crates/xtask/src/lib.rs:187 - run_task	fn	5481..7264 | adds the LintWorkflows dispatch arm shaped like the neighboring CheckWorkflows arm
- [reuses] crates/xtask/src/workflows.rs:293 - inspect	fn	9062..10415 | now joins root.join(DIRECTORY), the constant the lint module shares; behavior identical to the old join
- [reuses] crates/xtask/src/workflows/matrix.rs:17 - LABELS	const	420..548 | content unchanged; visibility widened to pub(super) for lint's actionlint runner configuration
- [reuses] crates/xtask/src/workflows/matrix.rs:76 - identifier	fn	2529..2908 | content unchanged; visibility widened for policy::shell_variable
- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | repinned to the merged candidate blobs (42cce578 and the no-ci-ok variant) by the established roll-forward
- [extends] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	912..1044 | takes the previous PR_BLOBS pair as approved Base/Default/Prior snapshots; role gating in reviewed_blob unchanged
- [extends] crates/xtask/src/workflows/policy.rs:28 - MAIN_BLOB	const	1045..1112 | repinned to f7a5ca8a, the merged ci-main.yml blob, which I verified with rev-parse
- [extends] crates/xtask/src/workflows/policy.rs:530 - check_content	fn	19263..21342 | derives expected from jobs.keys() minus the terminal and ci-ok, passed to check_terminal in place of NEEDS; visibility opened for the self-test
- [extends] crates/xtask/src/workflows/policy.rs:590 - check_terminal	fn	21344..23992 | keeps the always(), literal_set and single-step checks; adds the env-binding, pinned printf and conjunction rules via result_variables
- [extends] crates/xtask/src/workflows/self_test.rs:26 - CASES	const	1003..11881 | appends ten terminal-rule cases to the existing before/after fixture table
- [extends] crates/xtask/src/workflows/self_test.rs:492 - run	fn	17091..19112 | adds the check_terminals stage between the baseline inspect and the CASES loop
- [extends] crates/xtask/src/workflows/self_test.rs:637 - check_admission	fn	22319..25024 | re-roots the approved base on approved_pr_base(), keeps the without-review and no-ci-ok pin cases, reuses admission_inventories

The first review, at `6f0f6d00` before the merge, found:

Both seats compared the change with its neighbours. The change's own
`cargo xtask reuse-report d85ac2ab..6f0f6d00` (INSPECTED, 141 lines)
lists 26 added items, 15 changed and one removed. It marks both workflows
for manual comparison.

- The command reuses `parse_self_test`, `in_path`, `report_skipped`, the
  workflow inventory, `fixture` scratch directories, `output_text` and
  the existing errors. The aggregate rule extends `check_terminal` with
  the existing YAML reader, `literal_set` and `matrix::identifier`.
  `RESULT_PRINTF` pins the diagnostic. Job keys alone determine coverage.
- Neither seat found an equivalent for `tool_path`, `invoke` or `completed`.
  Comparisons included `wipe/capture.rs`, `os/pin.rs`, `reuse_report.rs`
  and the dependency and fuzz self-tests.
- In `workflows/self_test.rs`, `check_terminals` scored 100 against
  `check_admission` (five candidates cut). Both seats judged it an
  extension of the `check_admission` and `check_parked` pattern. It uses
  the same fixture and assertion helpers to test whether adding a job
  changes the required coverage before pin admission.
- The installer repeats the `Install cargo-deny` download and verification
  pattern in two independently pinned workflows. Both call the same
  `xtask` code. Both seats compared the lint steps and found them
  byte-identical. The four other edited steps also match across workflows.
- actionlint 1.7.12 lacks the Ubuntu 26.04 labels. The generated runner
  configuration takes its labels from `matrix::LABELS`, the same measured
  set that `matrix::check` enforces. No runner check is disabled.

## Evidence

EXECUTED on 2026-12-12 on macOS arm64. The implementer ran the checks
before committing. A SHA-256 comparison of all 16 changed files matched
the tested candidate to `6f0f6d00`.

- The controller checked the Linux downloads against both SHA-256 pins
  and actionlint against its release checksums file. At `6f0f6d00` the
  controller ran `cargo xtask lint-workflows` with actionlint 1.7.12 and
  ShellCheck 0.11.0. It named `ci-main.yml` and `ci.yml` with zero findings
  and exited 0. `--self-test` exited 0 after accepting clean files and
  catching SC2086, an undefined `needs` reference and missing ShellCheck
  by their separate diagnostics.
- The implementer checked shell syntax, collector contents and test
  filters. With stand-ins, both logging steps printed the log on success
  and failure and propagated failure. Corrupting either local fixture
  archive stopped the step before use.
- Before the change, an omitted job reached only the pin refusal and a
  fully covered extra job failed the fixed list. On the candidate,
  `cargo xtask check-workflows` and `--self-test` exited 0. The rule
  accepted full coverage before the pin check and caught an omitted job,
  an untested or repeated result, a comparison with `failure`, a masked
  comparison, a different command form, an early exit and a reassignment
  by their own diagnostics. Both aggregate scripts accepted all successes
  and rejected failure, cancellation, a skip or an empty result for each
  dependency in turn.
- Formatting, workspace Clippy and Clippy for Linux, macOS and Windows
  passed. Both final `cargo xtask check` runs passed 1,973 workspace tests,
  80 doc-tests and REUSE. The default run exited 1 when cargo-deny
  could not lock the read-only advisory database. A temporary launcher
  ran cargo-deny offline on a writable copy of the 2026-12-11 snapshot.
  That batch exited 0 with 11 unused licence allowance warnings.

MISSING before landing are a default `cargo xtask check` pass and green
hosted CI. The PR lint log at the final head decides landing. It must
show both versions, both verified checksums and every workflow file with
zero findings. Confirmation from the first `ci-main.yml` log is pending
until after the merge.
