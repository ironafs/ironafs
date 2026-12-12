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

## Consistency pass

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
