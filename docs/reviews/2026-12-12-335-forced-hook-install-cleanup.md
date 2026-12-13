<!-- SPDX-FileCopyrightText: 2026 Adrian Ana -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #335, cleanup after a forced hook install

Draft PR #361, class I, closes #335. `claude-code:claude-fable-5-2` wrote
the tests-only commit `1661800a` on `66d10a13` and the implementation
`332d77be` (reviewed tree `51a056b3`). `claude-code:claude-opus-5-5`
wrote the test fix `b3546abc`. The branch merged `main` at `cf596e63`
(tree `079c8ab3`), with merge base `998b6f9f`.

## What the change does

After a forced install renamed a hook into place, cleanup could delete a
file that had taken the old staged name. A directory there made a successful
install report “remove temporary file”. `Staged::rename` now records when
the rename takes effect. From then on `files::publish_staged` leaves that
name alone, even if reporting the backup fails. A failed write or rename
still triggers cleanup and preserves the first error. An ordinary install
still hard-links the hook and removes the staged file.

## Seats

| Round and seat | Served model, effort | Range | Verdict |
|---|---|---|---|
| 1, first code review and consistency pass | `glm:glm-5.4`, high | `66d10a13..332d77be` | PASS, 0 findings (uncalibrated on IronAFS for the consistency pass) |
| 1, independent second review and consistency pass | `codex:gpt-6.2-astra`, xhigh | `66d10a13..332d77be` | PASS, 1 minor, 0 majors or blockers (uncalibrated on IronAFS) |
| 2, verification of fix round 1 | `codex:gpt-6.2-astra`, xhigh | `332d77be..b3546abc` | PASS, minor fixed, 0 new findings (uncalibrated on IronAFS) |

Neither seat reported quota headroom. The route (codex CLI or API) of
the round 1 GPT-6.2 Astra review is unrecorded. The round 2
verification ran on the codex CLI, which served `gpt-6.2-astra`. The [GLM 5.4 high
calibration](2026-11-24-glm54-pin.md) covers code review.

INSPECTED on 2026-12-11. Both seats checked the issue and PR contracts and
all four changed files under `crates/xtask/src/` — `files.rs`,
`files/tests.rs`, `hooks.rs` and `hooks/tests.rs`. GLM had the inlined
diff only. It checked both publication paths, first-error handling, the
backup report, both staging wrappers and the eight new tests. Astra and
the controller also read the unchanged staging helpers and the cell state
and wipe callers. The controller reconciled both inventories. Neither
seat found a production defect.

## Finding and fix round 1

**Astra, minor, fixed** (`origin: pre-existing` at first review,
`kind: consistency between parts`). The tests-only commit `1661800a`
introduced the copy. At `332d77be`, `hooks/tests.rs:14` duplicated
`files/tests.rs:203` apart from the parameter name. The controller
confirmed the rule 15 finding.

INSPECTED on 2026-12-12. In `b3546abc` the hook tests import
`crate::files::tests::entries`, following the cell tests' imports from
that module. Astra verified that sorting and error handling are identical
and that `pub(crate)` is confined to the existing `#[cfg(test)]` module.
The controller reran all 29 hook and staging tests at the fix (see Evidence).
The owner approved in chat.

## Evidence

### Author on Linux x86_64, Rust 1.100.0, 2026-12-11

- EXECUTED at `1661800a`. `cargo test -p xtask --lib hooks::tests::`
  passed 7 of 9. The directory case reported “remove temporary file”
  and the file case detected the removal of its replacement.
- EXECUTED at `332d77be`. `cargo test -p xtask --lib -- hooks::tests:: files::tests::`
  passed 29 of 29 and all 250 repeats. All 1,015 `xtask` unit tests passed.
  `cargo fmt --all --check` and `cargo clippy --all-targets --workspace`
  with warnings denied passed, with Clippy run for the host,
  `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc`. All `cargo xtask check-*` commands passed
  with and without `--self-test`. `cargo xtask fuzz --self-test` passed.
- EXECUTED with cleanup temporarily enabled after a successful rename
  (no separate revision recorded). Both hook regressions failed, along
  with two new `publish_staged` tests and two existing `replace_staged`
  tests, six failures in all. The author removed the mutation.
- EXECUTED at `332d77be`. `cargo test --workspace` passed except for
  `ironafs-os`. The container lacked IPv6 and the descriptor-counting
  tests shared a process. The same failures reproduced on `66d10a13`.
  The container lacked nextest, REUSE and Cargo Deny.

### Controller on macOS arm64

- EXECUTED on 2026-12-11 at `1661800a`. The same two assertions failed
  and the other seven hook tests passed.
- EXECUTED on 2026-12-11 at `332d77be`. All 29 hook and staging tests
  passed under nextest. Formatting and diff checks passed.
  `cargo xtask check` exited 0 without an advisory-cache override,
  including 1,772 workspace tests under nextest, doc-tests, Clippy,
  REUSE, Cargo Deny and the repository self-tests.
- EXECUTED on 2026-12-12 at `b3546abc`. All 1,012 `xtask` tests passed
  under nextest, including all 29 hook and staging tests.
  `cargo fmt --all --check` passed and `cargo clippy -p xtask --all-targets`
  was clean.

### Hosted CI

EXECUTED on 2026-12-11 at `332d77be`. Hosted run `48752640252` passed
15 jobs. `trailers` and its dependent `ci-ok` failed. The controller reproduced
the failure locally. The generated footer followed the trailer block,
which must be the last paragraph. The description edit moved the footer
above the block and the same local check passed.

INSPECTED in the [#366 record](2026-12-12-366-check-rollup.md#evidence).
On 2026-12-12 the rollup at `b3546abc` listed cancelled runs and neither
aggregate was green. Hosted results for `cf596e63` are MISSING here.

## Consistency pass

Commit: 9bc945f1c2dada87eb979bb74172a249f5230e9b

EXECUTED locally on 2026-12-12. `xtask reuse-report 998b6f9f..cf596e63`
reproduced the saved report byte for byte. It lists 21 added and 5
changed definitions, with floor 40 and cap 5. There are no manual,
moved, removed, declaration or context rows.

INSPECTED while preparing this record. The comparisons below cover all
85 displayed candidates (56 distinct sites). The original seats' inventories
predate this report. GLM compared the changed wrappers, hook branches and
tests in the diff. Astra also compared `stage`, `remove_staged`, `Disk`,
`Faults`, the state and capture callers and the existing hook fixtures.

| Item in report order | Candidates cut |
|---|---|
| `files/tests.rs` line 204 (`entries`) | 6 |
| `files/tests.rs` lines 454, 486, 515, 543 (publication tests) | 11, 10, 7, 11 |
| `hooks/tests.rs` lines 65, 79 (`Obstructing::new`, `write`) | 48, 5 |
| `hooks/tests.rs` lines 104, 107 (`Unwritable`, `write`) | 17, 4 |
| `hooks/tests.rs` lines 259, 290, 311 (forced installs) | 1, 1, 7 |
| All other items | 0 |

### Shared staging and its tests

- [new] crates/xtask/src/files.rs:119 - Staged	struct	3771..3882 | `stage` returns a path and write result. Neither that pair nor the path passed by `write_staged` records whether a later rename took effect.
- [new] crates/xtask/src/files.rs:127 impl(<,S,:,Staging,>,Staged,<,'_,,,S,>) path	fn	3995..4055 | `PrivateDir::path` borrows a directory path and `Table::path` returns key segments. The hard link needs the file path held by `Staged`.
- [reuses] crates/xtask/src/files.rs:139 impl(<,S,:,Staging,>,Staged,<,'_,,,S,>) rename	fn	4392..4557 | Calls `Staging::rename` through the same `Disk` or `Faults` implementation and sets `renamed` only on success.
- [extends] crates/xtask/src/files.rs:159 - publish_staged	fn	5310..5991 | Extends the `write_staged` sequence of `stage`, publication and `remove_staged` with a check for a completed rename, even on a later error.
- [reuses] crates/xtask/src/files.rs:190 - write_staged	fn	6411..6811 | Delegates to `publish_staged` with `Disk` and passes `Staged::path` to the existing link callback, retaining unconditional cleanup.
- [reuses] crates/xtask/src/files.rs:228 - replace_staged	fn	8128..8866 | Calls `publish_staged` with the existing `Staging::write` and `make_readable` steps and maps `Staged::rename` failures to the target path.
- [extends] crates/xtask/src/files/tests.rs:204 - entries	fn	6337..6586 | Makes the existing sorted `files::tests::entries` available to the hook tests within the test build. Its body is unchanged.
- [reuses] crates/xtask/src/files/tests.rs:454 - publish_staged_removes_nothing_after_a_rename_that_took_effect	fn	13939..14943 | Arms `Fault::RemoveAfterRename` on `Faults` and uses `staged_of` and `calls` to check that the replacement file survives without a removal attempt.
- [reuses] crates/xtask/src/files/tests.rs:486 - publish_staged_reports_an_error_that_follows_the_rename_and_removes_nothing	fn	14945..15863 | Uses `Faults::unused`, `calls` and `entries` to distinguish a failed report after a successful rename from a cleanup failure.
- [reuses] crates/xtask/src/files/tests.rs:515 - publish_staged_failed_rename_removes_the_staged_file_and_reports_the_rename	fn	15865..16645 | Uses `Fault::Rename` and `calls` to check the failed rename followed by removal, with the caller’s error preserved.
- [reuses] crates/xtask/src/files/tests.rs:543 - publish_staged_link_publishes_and_removes_the_staged_file	fn	16647..17353 | Uses `fresh`, `Faults`, `calls` and `entries` to check that the hard link survives removal of the staged file.

### Hook installation and its tests

- [departure] crates/xtask/src/hooks.rs:87 - install_hook	fn	2605..3020 | Calls `publish_staged` directly. The `replace_staged` helper preferred by #335 sets Unix mode `0o600` and ends at the rename. Hooks need `0o755`, a foreign hook backup before replacement and a report afterwards.
- [extends] crates/xtask/src/hooks.rs:116 - publish_hook	fn	3331..4290 | Routes forced replacement through `Staged::rename` with the existing “replace hook” error. The ordinary branch uses `Staged::path` for `fs::hard_link` and keeps the managed-hook check.
- [reuses] crates/xtask/src/hooks/tests.rs:17 - staged_name	fn	605..1211 | Captures the path from `files::write_staged` as in the cleanup-failure test, then splits off the counter to get the real prefix.
- [new] crates/xtask/src/hooks/tests.rs:42 - Obstacle	enum	1261..1447 | `files::tests::Fault` selects a staging failure. Neither it nor `Call` describes a file or a populated directory taking the old name.
- [new] crates/xtask/src/hooks/tests.rs:55 - Obstructing	struct	1880..2037 | The existing `Vec<u8>` report sink only collects bytes and `Faults` intercepts staging calls. Neither can place an obstacle on the first report.
- [reuses] crates/xtask/src/hooks/tests.rs:65 impl(Obstructing) new	fn	2062..2392 | Takes the lower counter bound from `staged_name` before calling the installer.
- [reuses] crates/xtask/src/hooks/tests.rs:79 impl(Write,for,Obstructing) write	fn	2429..3164 | Calls `staged_name` for the upper bound on the first write and collects the report with `Vec::extend_from_slice`.
- [new] crates/xtask/src/hooks/tests.rs:98 impl(Write,for,Obstructing) flush	fn	3170..3230 | Like `Unwritable::flush`, this required `Write` method returns `Ok(())`. `Obstructing::write` has already saved the bytes in memory.
- [new] crates/xtask/src/hooks/tests.rs:104 - Unwritable	struct	3281..3299 | Compared with the `Vec<u8>` sink and `Obstructing`. Both accept reports, so the failed-report case needs a writer that refuses them.
- [new] crates/xtask/src/hooks/tests.rs:107 impl(Write,for,Unwritable) write	fn	3333..3447 | `Faults::write` fails a staged file write and `Obstructing::write` accepts the report. This method injects an I/O error only on the report.
- [new] crates/xtask/src/hooks/tests.rs:111 impl(Write,for,Unwritable) flush	fn	3453..3513 | Like `Obstructing`, this writer needs its own `Write::flush`. It has nothing to flush because `Unwritable::write` fails immediately.
- [reuses] crates/xtask/src/hooks/tests.rs:247 - install_links_both_hooks_and_leaves_nothing_staged	fn	8294..8669 | Calls `install_in` in a `fixture::test_dir` and checks both final names with `files::tests::entries`.
- [reuses] crates/xtask/src/hooks/tests.rs:259 - forced_install_succeeds_when_a_directory_then_holds_its_staged_name	fn	8671..9911 | Runs `install_in` with `Obstructing` and `Obstacle::Directory`, then checks the contents of each directory, the backup, its report and both hooks.
- [reuses] crates/xtask/src/hooks/tests.rs:290 - forced_install_leaves_a_file_that_then_holds_its_staged_name	fn	9913..10734 | Uses the same `Obstructing` writer with `Obstacle::File` to verify that every replacement file keeps its contents after `commit-msg` installation.
- [reuses] crates/xtask/src/hooks/tests.rs:311 - forced_install_reports_a_failed_backup_report_and_leaves_nothing_staged	fn	10736..11547 | Passes `Unwritable` to `install_in` and uses `files::tests::entries` to check that only the installed hook and backup remain after the report fails.

### Manual comparisons

- `stage` drops the file before publication. `remove_staged` tolerates a
  missing name. `cell/state.rs::write_replacing` still uses `replace_staged`
  for the latest marker and state file. Its rename ends publication.
  `wipe/capture.rs` hard-links the argument record through `write_staged`,
  whose path-only callback cannot mark a rename. The unchanged
  `files::tests::write_staged_cleanup_failure_after_publish_is_still_reported`
  covers that cleanup rule and passed in the 29-test runs.
- Compared `install_in`, `needs_install`, `write_hook`,
  `backup_foreign_hook` and `managed_hook_exists` with `publish_hook`.
  Both destinations are checked first. Backup reservation, hook contents,
  conflict handling and the backup message are unchanged. A failed
  rename reports “replace hook” here and “rename temporary file” in
  `replace_staged`. A rename error takes precedence over a report error.
  The report error reaches the caller when replacement succeeded. The
  matches in `retried`, `cargo_env::check`, `RunDir::latest` and
  `State::load_with` share error guards only.
- The hook tests drive `install_in` on disk. The two probes bracket
  the install using `staged_path`'s atomic counter. A concurrent write
  can widen the range in the test's private directory. Placing obstacles
  on the first backup report puts them after the rename without a timer.
  The shared `Faults` double separately checks staging calls and order.
- `cell/state/tests.rs::entries` and `cell/tests.rs::PinRun::runs`
  also sort names, but take a run directory and a pin fixture respectively.
  The existing path-based helper fits both changed test modules directly.
  The other matches for paths, constructors, writers, unit structs and
  empty method bodies in the configuration, OS, event, time, test support
  and XDR crates supply no staging or backup-report helper. No sibling
  input reader, workflow or operational configuration changed.

## Review credits and whole-change read

INSPECTED under [ADR 0002](../adr/0002-ai-use-and-attribution.md) and
[ADR 0003](../adr/0003-branch-work-and-ai-disclosure.md). The full
`66d10a13..b3546abc` and `998b6f9f..cf596e63` diffs are byte-identical.
The merge preserved all four files. Both reviews cover this diff.

- `AI-Reviewed-by: glm:glm-5.4` for the full first review. The only
  subsequent change to the four files was the fix verified by Astra.
- `AI-Reviewed-by: codex:gpt-6.2-astra` for the independent review and
  verification of its own minor at the original effort.

INSPECTED, the whole-change read of
[workflow §3, step 8](../workflow.md#3-how-a-change-runs). Merging `main`
after review began required it. `glm:glm-5.3`, high, in a fresh session,
read the full substantive diff from target base `998b6f9f` to PR head
`a21354e8` (candidate squash tree `7f80e590`): `crates/xtask/src/files.rs`,
`files/tests.rs`, `hooks.rs`, `hooks/tests.rs` and this record. It also
carried out step 3's contract re-check on the merged tree. The re-check
covered the `Staging` seam, the `write_staged` and `replace_staged`
callers in the cell state and wipe capture, the hooks contract, and
main's changes since `66d10a13`. Its verdict was PASS, with no findings.
Its uncertain notes concern evidence it could not execute in a read-only
session, and the hosted CI results noted above.

- `AI-Reviewed-by: glm:glm-5.3` for the whole-change read of the
  candidate tree.

If the PR head or target base moves, the pins are refreshed under step 8.

INSPECTED, second merge of `main`. The branch merged `main` again at
`eeb03699`, with target base `c3299e92`. That merge brought in #371's
workflow lint change, without conflicts. It touched the CI workflows,
`crates/xtask/src/workflows/`, the `args`, `check` and `lib` wiring in
`xtask`, `CONTRIBUTING.md` and the review index. Apart from the index,
this change touches none of those files. The four reviewed files and the contracts the read
checked are unchanged, so the whole-change read still covers the
candidate. The consistency pass names the new merge commit.

INSPECTED, third merge of `main`. The branch merged `main` again at
`9bc945f1`, with target base `991ea2e8` (#123's squash merge), without
conflicts. #123 added `ironafs-sim`, `ironafs-test-support` changes,
`xtask` dependency and seam checks and its review record. Apart from the
review index, this change touches none of those files, and the contracts
the whole-change read checked are unchanged. The consistency pass names
the new merge commit.
