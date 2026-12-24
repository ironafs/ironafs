<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# A stable line for the missing dependency-info control (#408)

Class I. [Issue #408](https://github.com/ironafs/ironafs/issues/408): one control of `cargo xtask check-pure --self-test` printed another target and path from run to run. The change is in `crates/xtask/src/pure` only.

Base of every round: `074a98cde0cb05fc3428bb50e87c9ffc82712a11`. Reviewed head: `d1b35a9a883061c4e5113e19783e57897f27c31b`, tree `21e117011ad6b7e0d640657726041fc2cff12d78`. This record is the only later file.

## The cause

Two things varied, each on its own (EXECUTED on the base, four runs of one binary; only line 53 of 57 differed):

- the control took the first `ironafs-xdr` library in the order of Cargo's messages;
- Cargo hashes the compiler flags into file names, and the flags held the sysroot's path with the process id in it. Two runs that chose the same target still printed different hashes.

The issue's source references were checked again on the base and hold. ADR 0004 C4, point 1, is not touched.

## Acceptance evidence

Run on 2026-12-23 on macOS arm64 with the pinned toolchain, unless a line says otherwise.

| Criterion | Evidence |
|---|---|
| 1. Stable under reordered artifacts | EXECUTED. On the base, `check-pure --self-test` four times with one binary: exit 0, empty error output, line 53 alone differs. The order test puts other targets first in two orders and wants the same finding; with the old choice put back it fails. The output test compares the whole line, through Cargo and the judge, from two directories that differ in the process id; with the absolute sysroot put back it fails |
| 2. The missing file is really caught | EXECUTED. Before the deletion the file is there and lists the library's root; after it the real judge reports `NothingRead` for that library. With the deletion bypassed the control fails, with no finding. With a file emptied in place of deleted the order test fails |
| 3. Repeatable end to end | EXECUTED. Two runs of one binary built at `af71e215`, after which only tests and comments changed: exit 0, empty error output, identical output with only the process id replaced. Four such runs at the first commit gave the same, and against the base only line 53 differs. Ordinary `check-pure` prints the same as on the base, one run each. CI ran the self-test on Linux x86_64 at `af71e215` |
| 4. Checks | EXECUTED at the reviewed head: 1338 of 1338 `xtask` tests, `clippy` on `xtask` and `fmt` clean. `clippy` for Linux and Windows at `af71e215`. Workspace `clippy`, doc-tests and the other systems: CI on the pull request |

Not run: the self-test on Windows.

## Seats

All rounds ran on 2026-12-23. A Claude session (`claude-code:claude-opus-5-6`) wrote the change, so the first reviewer is GPT. "Sol" is `codex:gpt-6.2-sol` at high, through the codex CLI, read-only. "Neon" is `gemini:gemini-4-neon-high`, inline and without tools. Every verdict is uncalibrated on IronAFS. Quota headroom was not collected.

| Round | Head | Verdict (blocker/major/minor) |
|---|---|---|
| 1 | `1749961e` | Sol FAIL 0/2/2 |
| Fix 1 verified | `60df4b6c` | Sol FAIL 0/0/2 |
| Fix 2, then a whole read in a fresh session | `af71e215` | Sol PASS 0/0/2 |
| Fix 3, then a whole read in a fresh session | `1f86199b` | Sol PASS 0/0/3 |
| Fix 4, then a whole read in a fresh session | `d1b35a9a` | Sol PASS 0/0/1 |

No round found a defect in the fix itself. Every finding is about a test, a comment or a visibility.

### Findings

Round 1, each introduced by the first draft, all fixed in fix round 1:

1. **Major; correctness.** The order test wrote an absolute path into the synthetic file, so it failed under a directory with a space. It writes the path relative to the workspace.
2. **Major; missing mechanism.** The tests passed if the control emptied the file and did not delete it. The order test asks that the file is gone.
3. **Minor; missing mechanism.** The output test accepted a repeated line and replaced the whole directory. It wants one line and replaces the process id only.
4. **Minor; correctness.** A comment said why Cargo's order varies. It says only that the messages are not sorted.
5. **Reuse, from the consistency lines.** A test helper repeated the constructor `triple` of the matrix tests. It calls it.

On fix 1, both introduced by fix round 1 and fixed in fix round 2:

1. **Minor; correctness.** The replacement of the process id also matched a part of a longer name. It ends at the path separator.
2. **Minor; other.** Two test items were visible in the whole crate. They are visible in `pure`.

Whole read 1, fixed in fix round 3:

1. **Minor, and a reuse finding; introduced by the first draft; consistency between parts.** The order test repeated the judge's reading of the file. It calls `judge` and wants the exact finding.
2. **Minor; pre-existing; correctness.** Two comments said that every control changes the build's plan. They name the control that deletes a file afterwards.

Whole read 2, fixed in fix round 4:

1. **Minor; pre-existing; correctness.** The comment on `Control` had the same gap.
2. **Minor; introduced by the first draft; other.** The output test's name promised more than two process ids.
3. **Minor, and a reuse finding; introduced by fix round 2; consistency between parts.** The output test built one path in two places.

Whole read 3, closed without an edit:

1. **Minor; introduced by the first draft; other.** The output test's directories lie one level deeper than the command's own. The test needs two process ids in one process, so it works under its own scratch directory; the names it varies have the command's form, and criterion 3 compares the command's real output.

### Fix rounds past the second

Convergence: the counts fell from two majors to none after fix round 1, and stayed at minors about tests and comments. The program's code last changed in the first commit. One gap in a comment, fixed in round 3, was found in a second comment by the next read.

The controller recommended one more round for the two points of whole read 1, with a spare, because an open reuse finding blocks the pass. The owner answered on 2026-12-23: "408: one more fix round for the two points, plus one more if needed, tests and wording only, and launch the reads and verdict checks". Fix rounds 3 and 4 used both. This note was written down with the record, after the rounds.

Each fix's evidence: after fix round 1, each of four planted defects (message order, absolute sysroot, an emptied file, a doubled line) turned its test red. After fix round 3 the first and third, and after fix round 4 the second and fourth, were planted again with the same result. All 1338 tests passed after every round.

### Whole-change read

The last one, by Sol in a fresh session: target base `074a98cde0cb05fc3428bb50e87c9ffc82712a11`, head `d1b35a9a883061c4e5113e19783e57897f27c31b`, tree `21e117011ad6b7e0d640657726041fc2cff12d78`. PASS 0/0/1. Read in full: the whole diff, `AGENTS.md`, `docs/coding-standards.md`, `docs/reviews/README.md`, `rust-toolchain.toml`, and in `crates/xtask/src` `pure.rs`, `pure/matrix.rs`, `pure/matrix/tests.rs`, `pure/self_test.rs`, `pure/self_test/tests.rs` and `fixture.rs`. The squash tree differs from the tree read by this record alone.

## Consistency pass

Commit: d1b35a9a883061c4e5113e19783e57897f27c31b

Sol wrote the verdicts in the last whole read. Neon checked all 17 and first refused three: `library` and the output test were labelled `[reuses]` for calling an existing item, though no existing item does their job, and the reason for the closure `reported` left out a library. The lines were corrected, and its second check passed with no finding. Neon read only the inlined files, so it could not look at some of the compared items; it did not review the change itself, and takes no review credit. The report's floor is 40 and its cap 5; its cut counts are 5 for `triple`, 11 for `workspace`, 4 for `run_in`, 5 for `NAME`, 1 for the closure `named` and none for the rest. The highest score is 80. By hand the seats also compared control names and callers, constructors of `Built` and `Compiled`, the order of triples, the sysroot and the directory Cargo runs in, and the naming and clean-up of fixture directories. `matrix.rs` changed only in the visibility of its test module.

A departure outside the list: only the controls take the relative sysroot. The planted cases keep the absolute one, because some build crates from outside the workspace, where a relative path may not resolve. That was not measured.

- [extends] crates/xtask/src/pure/matrix/tests.rs:16 - triple	fn	486..680 | Widens `pure::matrix::tests::triple` to `crate::pure` for the self-test fixture. Existing matrix tests still use the same constructor.
- [extends] crates/xtask/src/pure/matrix/tests.rs:61 - workspace	fn	1816..2459 | Widens `pure::matrix::tests::workspace` to `crate::pure` so the self-test can pass a scratch-root workspace to the judge. Existing artifact tests still use the same constructor.
- [extends] crates/xtask/src/pure/self_test.rs:846 - remove_first_dep_info	fn	31617..32171 | Changes `pure::self_test::remove_first_dep_info` to select the minimum eligible `Triple`. It retains the filesystem deletion and both error paths.
- [new] crates/xtask/src/pure/self_test.rs:869 - SYSROOT	const	32379..32411 | Names the fixture sysroot directory for creation and for the relative control build path. Compared the inline ordinary-check directory in `pure::run` and the library prefixes in `pure::SYSROOT_LIBRARIES`.
- [extends] crates/xtask/src/pure/self_test.rs:871 - run_in	fn	32413..35059 | Changes `pure::self_test::run_in` to call `run_controls` with the real control table and target slice. It still creates the sysroot and passes the original build to the other cases.
- [extends] crates/xtask/src/pure/self_test.rs:962 - run_controls	fn	35545..36868 | Changes `pure::self_test::run_controls` to accept a control slice and build with a workspace-relative sysroot. It retains `Build::check_with`, the finding predicates, and `say`.
- [departure] crates/xtask/src/pure/self_test/tests.rs:20 - NAME	const	645..707 | The test keeps an independent copy of the control title from `pure::self_test::CONTROLS` so its lookup and assertions check the expected diagnostic wording.
- [new] crates/xtask/src/pure/self_test/tests.rs:23 - library	fn	772..1046 | Builds a `Built` with paths below the test directory and calls `pure::matrix::tests::triple` for its triple. Compared the inline `Built` in `pure::matrix::tests::read_gap_wants_the_library_root_among_the_files_read` and the three `library` functions of the report, which build no `Built`.
- [new] crates/xtask/src/pure/self_test/tests.rs:32 - remove_first_dep_info_is_caught_alike_in_either_report_order	fn	1048..2921 | Compared `pure::matrix::tests::read_gap_wants_the_library_root_among_the_files_read`, which checks supplied text. This test checks actual deletion and the exact judge result in two report orders.
- [new] crates/xtask/src/pure/self_test/tests.rs:36 remove_first_dep_info_is_caught_alike_in_either_report_order reported	closure	1311..1702 | Constructs forward and reversed reports with the same four `ironafs-xdr` libraries and one library of another crate whose triple sorts first. Compared `pure::matrix::tests::artifact`, which constructs one Cargo message at a time.
- [reuses] crates/xtask/src/pure/self_test/tests.rs:49 remove_first_dep_info_is_caught_alike_in_either_report_order judged	closure	1707..2070 | Passes the synthetic `Compiled` and a workspace from `pure::matrix::tests::workspace` to the existing `pure::judge`.
- [new] crates/xtask/src/pure/self_test/tests.rs:83 - remove_first_dep_info_fails_without_a_library_of_the_planted_crate	fn	2923..3461 | Checks the exact self-test error for empty and other-crate-only reports. Compared the nonmember-message case in `pure::matrix::tests::built_reads_the_triple_from_where_the_compiler_wrote_its_metadata`.
- [new] crates/xtask/src/pure/self_test/tests.rs:96 - remove_first_dep_info_fails_when_the_file_cannot_be_removed	fn	3463..4094 | Checks the failed unlink’s operation, path, and error kind. Compared `fixture::tests::fresh_fixture_removal_errors_take_precedence` and `bans::tests::assert_isolated_build_refuses`.
- [new] crates/xtask/src/pure/self_test/tests.rs:119 - missing_dep_info_control_prints_one_line_whatever_the_process_id	fn	4292..5765 | Checks the one line that `pure::self_test::run_controls` prints for the missing-file control, after the process id in the directory name is replaced. Compared the order test in the same file, which calls `judge` and runs no build.
- [departure] crates/xtask/src/pure/self_test/tests.rs:127 missing_dep_info_control_prints_one_line_whatever_the_process_id named	closure	4693..4757 | `fixture::fresh_dir` uses the current process ID under `xtask-self-test`. The closure builds names in scratch using caller-selected IDs so one test process can vary the PID component.
- [new] crates/xtask/src/pure/self_test/tests.rs:129 missing_dep_info_control_prints_one_line_whatever_the_process_id prefix	closure	4835..4906 | Formats the directory and native separator as the replacement boundary. Compared `fixture::tests::fresh_fixture_cleans_up_before_and_after_the_callback` and the diagnostic prefix in `os::self_test::clauses::role_keys`.
- [reuses] crates/xtask/src/pure/self_test/tests.rs:131 missing_dep_info_control_prints_one_line_whatever_the_process_id printed	closure	4950..5334 | Calls `pure::core_sysroot` and `pure::self_test::run_controls` for each simulated PID, then replaces the matching directory prefix with the PID-placeholder prefix.

Written by claude-code:claude-opus-5-6 for the maintainer.
