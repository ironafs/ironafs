<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The test inventory command (#72)

Class I. Part of [issue #72](https://github.com/ironafs/ironafs/issues/72): `cargo xtask inventory` runs the workspace's tests and compares them by name with the lists in `tests/inventory/`, so that a test cannot vanish or be ignored unseen. The contract is `docs/specs/testing.md`, 5.4, point 5, and 5.5, point 12. Nothing enforces the lists yet; the CI job is a later part of #72.

**Draft.** The base is `ab44cd8c56b802df59b2e5ef066583a983d2022c`. Commit `a5a772c7` joined it from `main`. The earlier base was `93150b39e2ae51599949e40b2acb39ce291c0f87`.

## Seats

The branch commits credit two author families in their `Assisted-by` lines.

| Commits | Assisted-by |
|---|---|
| `2b747702`, `3d81fa5f`, `ae8a5a8c`, `1193e865` (first draft) | Anthropic, `claude-code:claude-opus-5-6` |
| `3ab37a84`, `3928dead`, `800f9fa6`, `645067cd`, `25444147`, `582c1b42` (fixes and record) | Anthropic, `claude-code:claude-opus-5-6` |
| `a5a772c7` (join and fixes), `ea4da0cb` (specification) | OpenAI, `codex:gpt-6.3-astra` and Anthropic, `claude-code:claude-opus-5-6` |
| `51faa9de` (inventory and shared helpers) | OpenAI, `codex:gpt-6.3-astra` |

The two review seats are Gemini (Neon, `gemini:gemini-4-neon-high`, high effort) and GLM (`glm:glm-5.3`, max effort). Both read the repository without running tests. The implementers' efforts and dispatch headroom are MISSING. The reasons for skipping GPT on the first draft and using Neon High for class I are MISSING.

| Round | Date | Head | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1, whole change | 2026-12-24 | `1193e865` | Neon FAIL 3/6/3, uncalibrated on IronAFS |
| 2, fix round 1 with the whole change at hand | 2026-12-24 | `800f9fa6` | Neon FAIL 0/2/2, uncalibrated on IronAFS |
| 3, fix round 2 with this record | 2026-12-24 | `25444147` | Neon FAIL 0/1/2, uncalibrated on IronAFS |
| 4, separate reading of fix round 3 | MISSING | `582c1b42` | Neon MISSING |
| 5, second family | 2026-12-25 | `582c1b42` | GLM FAIL 0/1/1, uncalibrated on IronAFS |
| 6, fix round 4 and the join | 2026-12-25 | `a5a772c7` | GLM PASS 0/0/1, uncalibrated on IronAFS |
| Whole change after the join | 2026-12-25 | `ea4da0cb` | Neon FAIL 2/2/1, uncalibrated on IronAFS |
| 7, fixes to the whole change | 2026-12-25 | `51faa9de` | Neon FAIL 0/1/1, uncalibrated on IronAFS |

## Round 1

The first draft (`2b747702` to `1193e865`) introduced every finding. Fix round 1 is `3ab37a84`, `3928dead` and `800f9fa6`.

1. **Blocker; correctness.** An old or foreign report given with `--report` could pass a deleted, ignored or broken test. Fixed: `--report`, `--tier` and `--venue` are gone. The command reads only the report of its own run, and a result never stands in for a test that nextest does not list.
2. **Blocker; contract.** Tiers and venues were checked apart, so a tag could name a pair that does not exist. The 14 tests that CI sets a runner up for carried such a pair. Fixed with one table of pairs, in the code and in the specification, and the venue `hosted-setup`. The table still held pairs without a job: round 2, finding 1.
3. **Blocker; contract.** A base revision without an inventory turned the removal checks off with exit status 0. Fixed: the check reports that it could not run (exit status 2).
4. **Major; correctness.** The JUnit reader ended a comment such as `<!-->` too early, and accepted doctypes and text outside the root element. Fixed: comments end after their own start, the rest is refused.
5. **Major; correctness.** A repeated test case was accepted. Fixed: refused. Several reports can no longer be given.
6. **Major; consistency between parts.** The report was read without a size limit. Fixed with the existing `cell::read_capped` and a limit of 64 MiB.
7. **Major; missing mechanism.** nextest's failure status was dropped, its settings could come from the environment, and the list was made without the run's profile. Fixed: a failed run is a violation, variables starting with uppercase `NEXTEST` are removed, both commands take the profile `ci`, and a suite that was not listed is refused. Refuted in part: `cargo nextest run --help` of 0.9.143 names no environment variable for `--run-ignored` or `--config-file`. It names one for the user configuration, which is removed with the others. The tagged source of 0.9.151, which CI pins, agrees: the [filter options](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/cargo-nextest/src/dispatch/core/filter.rs) and the [configuration options](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/cargo-nextest/src/dispatch/common.rs) declare no variable for the two, the [documented list](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/site/src/docs/configuration/env-vars.md) has none, and the names in the finding, `NEXTEST_RUN_IGNORED` and `NEXTEST_CONFIG_FILE`, appear nowhere in it. That source was read, not run. The whole-change read below covers mixed case on Windows.
8. **Major; contract.** `cargo xtask check` ran the tests through the inventory, which needs `origin/main` and every branch's lists. Fixed: it runs the plain test command again, and only the inventory's `--self-test`.
9. **Major; missing mechanism.** Several tests passed without the rule they name. Fixed: each asserts its own violation or reason.
10. **Minor; correctness.** The reader accepted repeated attributes, bad names and character references that XML does not allow, and no test reached the depth limit. Fixed. Refuted in part: the proposal to refuse a report whose failure counts are not zero. The report of a failed run rightly has them, and the run is judged by its status and its cases.
11. **Minor; correctness.** A removal line could hold control characters or be used again with other spacing, and the record's order was not checked. The first two are fixed. The order was not: round 2, finding 4.
12. **Minor; consistency between parts.** Helpers were repeated, `inventory update` accepted a target without entries, and repeated flags were dropped. Fixed: the base is read by `reuse_report::snapshot`, the self-test uses `reuse_report::commit`, the target is checked and the flags are gone. Refuted in part: writing the lists through `files::replace_staged`. It replaces the old file and sets its own mode. The later fix for writes through links at `51faa9de` adopted it.

In round 2 Neon accepted the partial refutations of findings 7, 10 and 12. It also raised them. An independent check of the partial refutation of major finding 7 is MISSING.

### Evidence of the first draft and of fix round 1

- First draft: 20 wrong programs were planted on macOS. Tests caught 19. One survived, in which the last shard's result won, and the test was then made to read both orders; fix round 1 removed shards. At `1193e865` on Linux, `cargo xtask check` ended with exit status 0 (2610 tests passed, 14 skipped), without `reuse` and `cargo-deny`, which that machine lacks. Reuse reports were made on the uncommitted change, none for each commit.
- Fix round 1: no red run, reuse report or caller check was recorded for `3ab37a84`, `3928dead` or `800f9fa6`. Their tests passed in the Linux run at `25444147` (round 2).

## Round 2

Fix round 2 is `645067cd`, tree `2db788afeff0c8f980ce6e1d309b96f5ed30d055`. No finding was refuted.

1. **Major; introduced by fix round 1 (the pairs) and the first draft (the quarantine rule); contract and correctness.** The table held eight pairs that no job serves. A quarantine could also be lifted without a passing test in two changes: the first moves the entry to a place this command does not check, the second drops the mark. Fixed: the eight pairs are gone, and the specification says that a pair is added with the job that runs its tests. Lifting a mark needs a passing result whatever the entry's place.
2. **Major; introduced by fix round 1; consistency between parts.** The specification described the `hosted-setup` tests wrongly. Fixed after a count against `ci.yml` and `ci-main.yml`, which agree: 14 tests in three jobs (five in `test`, eight in `os-linux`, one in `os-linux-glibc-2-28`), ten under nextest and four as a direct run of the test binary without a JUnit report. 5.4, point 5, now tells these steps from the venues outside the pull-request tier. 10.6 says who runs the self-test: `cargo xtask check` as a command, CI through a unit test.
3. **Minor; introduced by fix round 1; consistency between parts.** The base revision was read by another file rule than the working tree: any file in the directory counted as an inventory, and lists in subdirectories were read. Fixed: one function, `stem`, decides for both.
4. **Minor; introduced by the first draft; correctness.** The removal record could be reordered, or a line inserted above old ones. Fixed: the base's lines must be the first lines, unchanged and in order. The check names the first line that is not, and only that one, because a deletion shifts all later lines.

### Acceptance evidence of fix round 2

EXECUTED on macOS arm64 with nextest 0.9.143. Each fault was planted alone and then removed; the 40 tests of the module ran each time.

| Planted fault | Tests that failed |
|---|---|
| a mark is checked only if the old or the new place is the hosted run | `inventory_check_fails_on_a_quarantine_lifted_after_a_move_to_an_unchecked_place` |
| the base's removal lines need only be present | `inventory_check_fails_on_a_removal_record_not_added_at_the_end` |
| the base reader keeps every file of the directory | `inventory_refuses_a_base_whose_directory_holds_no_list` |
| the shared file rule accepts subdirectories | `inventory_base_holds_the_files_the_working_tree_holds`, `inventory_refuses_a_base_whose_directory_holds_no_list` |
| the eight pairs are back | `inventory_check_fails_on_unknown_venue_tag` |

At `645067cd`: all 1387 `xtask` tests passed, none skipped; `clippy` on `xtask` for macOS, Linux and Windows, `fmt`, `check-length` and `reuse lint` clean. The names in `tests/inventory/xtask.txt` are those nextest lists on this machine, apart from the lines tagged for one target.

No reuse report or caller check was recorded for `645067cd` by itself; 197 added or changed definitions were counted on the whole change against the base.

On Linux x86_64 at `25444147`, all 2619 tests of `cargo xtask check` passed (14 skipped), and so did the doc-tests. It then stopped at `check-deps`: rule X3 read the words "(path, text)" in a test's doc comment as a `path` attribute. The checks after it did not run. Fix round 3 rewords the comment. An earlier run at the same commit had failed two `seed_replay` tests of `ironafs-config`. It used a stale test binary, built from a deleted temporary copy into the same target directory; the clean run passed both, so this was no defect.

## Round 3

Fix round 3 is `582c1b42`. No finding was refuted.

1. **Major; introduced with this record (`25444147`); contract.** The record left out evidence, facts about the seats and a refutation seat, and did not list them as owed. The revised draft recorded the available evidence and identified the gaps.
2. **Minor; introduced by fix round 1; correctness.** A base revision that held only `removed.txt`, or a file named `.txt`, was accepted as an empty inventory, which turned the removal and quarantine checks off. Fixed: a file named `.txt` is no list, and a base without a line in any list is refused (exit status 2). That includes a base with only empty lists, which had the same effect. The self-test's empty run used such a base; its base now has one entry, of the place this command does not check.
3. **Minor; introduced by fix round 2; consistency between parts.** The specification did not say that a quarantine mark on a `hosted-setup` entry cannot be lifted until those entries are reconciled. Fixed in 10.6.

### Acceptance evidence of fix round 3

EXECUTED on macOS arm64 with nextest 0.9.143: `inventory_refuses_a_base_whose_directory_holds_no_list`, with three new cases.

| Code | Result |
|---|---|
| before the fix | fails: a base with only `removed.txt` is accepted |
| the fix, but `.txt` counts as a list | fails at the `.txt` case |
| the fix, but only a base without any list file is refused | fails at the case of an empty list |
| the fix | passes |

With the refusal of a run that compared no test removed, the self-test still fails at its empty run, as does `inventory_verdict_refuses_a_run_that_compared_nothing`.

On the code of this fix, on macOS: all 1387 `xtask` tests passed, none skipped; `clippy` on `xtask` for macOS, Linux and Windows, `fmt`, `reuse lint` and `cargo deny check` ended with exit status 0. So did the checks that the Linux run did not reach, each with its self-test: `check-deps`, `check-fuzz-deny`, `check-fuzz-manifest`, `check-grants`, `check-length`, `check-pure`, `check-seams`, `check-os` and `check-wipe`, and the self-tests of `check-bans`, `inventory` and `fuzz`. `check-abi` has nothing to prove on macOS and is still to run on Linux.

## Round 5

GLM found two defects at `582c1b42`. Fix round 4 is `a5a772c7`.

1. **Major, correctness.** Since `3d81fa5f`, the base reader discarded parse errors. The guard in `582c1b42` checked only for empty text. A blank line could leave no keys to compare and hide a removal. `parse_base` now checks the lists and removal record once. It reports the first violation with revision, file and line. A violation or an empty set of entries gives exit status 2.
2. **Minor, consistency between parts.** The comment in `3928dead` said the JUnit reader refused declarations. The corrected comment matches `parse_reads_passed_and_failed_cases_by_suite` and `parse_refuses_text_that_is_not_well_formed_xml`. The reader skips the XML declaration and refuses a doctype. Its behaviour did not change.

### Acceptance evidence of fix round 4

EXECUTED on macOS arm64. All four `inventory_refuses_a_base_with_` tests failed on unexpected success before the fix and passed afterwards.

| Test suffix | First error |
|---|---|
| `a_blank_line` | `demo.txt:1` |
| `a_malformed_entry_among_good_ones` | `demo.txt:2` |
| `overlapping_targets` | `demo.txt:2` |
| `a_malformed_removal_record` | `removed.txt:2` |

`cargo xtask reuse-report --worktree HEAD` at `582c1b42` and the same against `93150b39` passed. The implementer checked 271 matches scoring at least 80 and 38 more against the base. The join reused `repository::with_scratch`, `finding_lines` and the argument tests' `parses`. Inventory and retries now share `Error::could_not_run`.

At `a5a772c7` on macOS, 2,806 tests passed. The inventory self-test passed all 14 cases. Formatting, Clippy and `check-length` passed. All 2,807 names matched, including the ignored Gitleaks test.

## Round 6

GLM resumed its review at `a5a772c7` and confirmed both fixes. It checked `args.rs` and `lib.rs` against both parents. The join kept both sets of commands. Rule and self-test failures still exit 1. A check that cannot run still exits 2.

**Minor, contract.** The comparison in `3d81fa5f` trusts the base lists. The wording added in `a5a772c7` covered only a missing crate list. A single missing entry also hides a removal or a lifted quarantine. Commit `ea4da0cb` corrected §5.4 of the testing specification to cover both. No code changed.

## Whole-change read after the join

Neon read the change from `ab44cd8c56b802df59b2e5ef066583a983d2022c` to `ea4da0cb88ddf5f2435b97447ed9eb6ede9dcd2f` (head tree `7b069dfc25af11445a28d1bd8e510ad5aba50b7f`). The candidate squash tree and a complete file list are MISSING. The findings cite `tests/inventory/xtask.txt`, `docs/specs/testing.md` and, under `crates/xtask/src/`, `prepush/tests.rs`, `cell/tests/smoke.rs`, `inventory/source.rs`, `inventory/self_test.rs`, `inventory/tests.rs`, `check.rs` and `retries.rs`. The verdict does not cover the changed code at `51faa9de`.

Commit `51faa9de` addressed all five findings.

1. **Blocker, correctness.** The join at `a5a772c7` listed the ignored Gitleaks test from `a01dd6f3` as an ordinary hosted test. It would count as listed but never run. Its entry now says `venue=hosted-setup`. Section 10.6 counts 15 such entries and records that no workflow yet runs this one.
2. **Blocker, correctness.** The join at `a5a772c7` omitted `p1_dispatch_smoke_on_a_marked_machine_runs_to_its_end` from `0920759e`. Its new entry names `x86_64-unknown-linux-gnu`, matching the source guard.
3. **Major, correctness.** Since `3d81fa5f`, reads and writes could follow links and reads had no size limit. Both operations now check each directory component and use `repository::working_file`. Reads use `cell::read_capped` with a 1 MiB limit per working file. Updates refuse links before calling `files::replace_staged`.
4. **Major, correctness.** Since `3d81fa5f`, the self-test failed before its planted cases on hosts outside the target list. It now checks that the fixture reported a target and uses the first supported target for the cases. Real runs still refuse unsupported targets.
5. **Minor, correctness.** The case-sensitive prefix check in `800f9fa6` let mixed-case nextest settings through on Windows. List and run now share the ASCII case-insensitive comparison with retries.

### Acceptance evidence at `51faa9de`

EXECUTED on macOS arm64. Two one-off checks and seven Rust tests failed before the fixes and passed afterwards.

| Finding | Check or test |
|---|---|
| 1 and 2 | `test_ignored_venues` and `test_linux_smoke` |
| 3 | `inventory_refuses_a_link_on_read_and_write`, `inventory_refuses_a_linked_directory`, `inventory_limits_each_working_file` |
| 4 | `inventory_self_test_reads_a_run_built_outside_its_workspace` with a simulated Arm Linux target |
| 5 | `nextest_takes_the_check_s_profile_and_nothing_from_the_environment` |
| Consistency pass | `inventory_default_base_refuses_a_criss_cross_merge` and `inventory_base_names_the_check_that_refused_a_link` |

`cargo xtask reuse-report --worktree HEAD` at `ea4da0cb` and the same against `ab44cd8c` passed. The implementer inspected candidates and callers. An ambiguous merge base now gives inventory exit 2 and suggests `--base <rev>`. Both reuse checks kept their refusals and exit codes. The retries directory tests still passed. The shared diagnostic strings kept their values.

All 2,812 macOS names and setup tags matched nextest. `cargo xtask inventory --base HEAD` compared 2,811 passes and skipped Gitleaks. The branch base has no inventory. The `xtask` run passed 1,530 tests and one doc-test. Clippy passed for macOS, Linux and Windows. Neither cross-target suite ran.

## Round 7

Neon accepted fixes 1, 2 and 5 and all five consistency fixes. It judged fixes 3 and 4 partial on Windows. Both objections concern `51faa9de`. The refutations rest on a reading of Rust 1.100.0. No Windows run was made. The second family's check of both refutations is MISSING.

1. **Major, correctness. REFUTED.** Neon said `Path::join` leaves `/` in a path joined to a verbatim root. In the standard library's `library/std/src/path.rs`, the `comps.prefix_verbatim()` branch of `PathBuf::push` rebuilds the path from its components with `\`. No `/` remains.
2. **Minor, correctness. REFUTED.** Neon said a directory junction could pass `directory` and redirect a new file. On Windows, `FileType::is_symlink` is true for every reparse tag with the name-surrogate bit `0x20000000`. `IO_REPARSE_TAG_MOUNT_POINT` (`0xA0000003`) has that bit. Thus `is_dir()` is false and `directory` refuses the junction.

## Convergence note

The counts are for each reading before its fixes. The last column counts new defects in the preceding fix. GLM's major predates the empty-text guard. Its minor in round 6 concerns the join's new wording. A dash means there was no preceding fix. The two refuted claims are outside the confirmed counts.

| Seat and round | Blocker/major/minor | Confirmed correctness or contract | Introduced by last fix |
|---|---|---|---|
| Neon 1 | 3/6/3 | 8 | — |
| Neon 2 | 0/2/2 | 2 | 3 |
| Neon 3 | 0/1/2 | 2 | 1 |
| Neon 4 | MISSING | MISSING | MISSING |
| GLM 5 | 0/1/1 | 1 | 0 |
| GLM 6 | 0/0/1 | 1 | 1 |
| Neon whole change | 2/2/1 | 5 | 0 |
| Neon 7 | 0/1/1 | 0 | 0 |

The early findings narrowed to the base check and its documentation. GLM found a remaining parse error and then only wording. The whole read widened the scope again. Two blockers came from the join, before the wording fix. The last reading raised only Windows objections. No confirmed correctness or contract finding remains open.

On 2026-12-24 the owner left fix rounds past the second to the controller, for every open change and not for #72 by name.

> if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else

The controller's request, recommendation and checks of the updated note before each further fix round are MISSING.

## Still owed

- The second family's check of the last fixes, both Windows refutations and every verdict line against the code, diff and full candidate report.
- Hosted CI, including a step for the ignored Gitleaks test.
- The join with the next `main`, then `cargo xtask inventory update` on macOS and Linux and the full check on Linux.

## Consistency pass

Commit: 51faa9dee80af229f883670ed96164034c015082

- **Writer:** `gemini:gemini-4-neon-high`, with the repository, read-only. It wrote the 218 lines in two passes, at `ea4da0cb` and, for what changed, at `51faa9de`.
- **Findings:** Five minor inconsistencies, all fixed in `51faa9de`. Repeated strings from `3d81fa5f` and `800f9fa6` now use `DIR`, `listing::COMMAND` and `HOSTED`. The separate merge-base lookup from `3d81fa5f` now shares `repository::merge_base` with both reuse checks. The snapshot reader shared in `800f9fa6` now names the calling check in errors.
- **Verifier:** MISSING.
- **Report:** `cargo xtask reuse-report ab44cd8c..` the commit above: 218 definitions, floor 40, cap 5.

