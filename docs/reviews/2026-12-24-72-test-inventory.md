<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The test inventory command (#72)

Class I. Part of [issue #72](https://github.com/ironafs/ironafs/issues/72): `cargo xtask inventory` runs the workspace's tests and compares them by name with the lists in `tests/inventory/`, so that a test cannot vanish or be ignored unseen. The contract is `docs/specs/testing.md`, 5.4, point 5, and 5.5, point 12. Nothing enforces the lists yet; the CI job is a later part of #72.

**This record is a draft.** The section "Still owed" lists what is missing.

Base of every round: `93150b39e2ae51599949e40b2acb39ce291c0f87`.

## Seats

A Claude session (`claude-code:claude-opus-5-6`) wrote the change and every fix; its effort was not recorded. "Neon" is `gemini:gemini-4-neon-high`, effort high, read-only on a clean clone; it ran no build and no test. Class I asks for `gemini-4-neon-medium`. Why High ran, and why GPT read-only, which comes first for Claude's work, did not take the seat, was not recorded. Quota headroom was not recorded either. All rounds ran on 2026-12-24.

| Round | Head | Verdict (blocker/major/minor) |
|---|---|---|
| 1, the whole change | `1193e865` | Neon FAIL 3/6/3, uncalibrated on IronAFS |
| 2, fix round 1 verified, with the whole change at hand | `800f9fa6` | Neon FAIL 0/2/2, uncalibrated on IronAFS |
| 3, fix round 2 verified, with this record | `25444147` | Neon FAIL 0/1/2, uncalibrated on IronAFS |
| 4, fix round 3 verified | the commit that adds this row | owed |

## Round 1

The first draft (`2b747702` to `1193e865`) introduced every finding. Fix round 1 is `3ab37a84`, `3928dead` and `800f9fa6`.

1. **Blocker; correctness.** An old or foreign report given with `--report` could pass a deleted, ignored or broken test. Fixed: `--report`, `--tier` and `--venue` are gone. The command reads only the report of its own run, and a result never stands in for a test that nextest does not list.
2. **Blocker; contract.** Tiers and venues were checked apart, so a tag could name a pair that does not exist. The 14 tests that CI sets a runner up for carried such a pair. Fixed with one table of pairs, in the code and in the specification, and the venue `hosted-setup`. The table still held pairs without a job: round 2, finding 1.
3. **Blocker; contract.** A base revision without an inventory turned the removal checks off with exit status 0. Fixed: the check reports that it could not run (exit status 2).
4. **Major; correctness.** The JUnit reader ended a comment such as `<!-->` too early, and accepted declarations and text outside the root element. Fixed: comments end after their own start, the rest is refused.
5. **Major; correctness.** A repeated test case was accepted. Fixed: refused. Several reports can no longer be given.
6. **Major; consistency between parts.** The report was read without a size limit. Fixed with the existing `cell::read_capped` and a limit of 64 MiB.
7. **Major; missing mechanism.** nextest's failure status was dropped, its settings could come from the environment, and the list was made without the run's profile. Fixed: a failed run is a violation, every `NEXTEST` variable is removed, both commands take the profile `ci`, and a suite that was not listed is refused. Refuted in part: `cargo nextest run --help` of 0.9.143 names no environment variable for `--run-ignored` or `--config-file`. It names one for the user configuration, which is removed with the others. The tagged source of 0.9.151, which CI pins, agrees: the [filter options](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/cargo-nextest/src/dispatch/core/filter.rs) and the [configuration options](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/cargo-nextest/src/dispatch/common.rs) declare no variable for the two, the [documented list](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.151/site/src/docs/configuration/env-vars.md) has none, and the names in the finding, `NEXTEST_RUN_IGNORED` and `NEXTEST_CONFIG_FILE`, appear nowhere in it. That source was read, not run. The fix does not rest on this, since every `NEXTEST` variable is removed.
8. **Major; contract.** `cargo xtask check` ran the tests through the inventory, which needs `origin/main` and every branch's lists. Fixed: it runs the plain test command again, and only the inventory's `--self-test`.
9. **Major; missing mechanism.** Several tests passed without the rule they name. Fixed: each asserts its own violation or reason.
10. **Minor; correctness.** The reader accepted repeated attributes, bad names and character references that XML does not allow, and no test reached the depth limit. Fixed. Refuted in part: the proposal to refuse a report whose failure counts are not zero. The report of a failed run rightly has them, and the run is judged by its status and its cases.
11. **Minor; correctness.** A removal line could hold control characters or be used again with other spacing, and the record's order was not checked. The first two are fixed. The order was not: round 2, finding 4.
12. **Minor; consistency between parts.** Helpers were repeated, `inventory update` accepted a target without entries, and repeated flags were dropped. Fixed: the base is read by `reuse_report::snapshot`, the self-test uses `reuse_report::commit`, the target is checked and the flags are gone. Refuted in part: writing the lists through `files::replace_staged`. It puts a new file in place of the old one and sets its own mode; these are tracked files that git can restore.

In round 2 Neon accepted the partial refutations of findings 7, 10 and 12. It raised those findings, so it is not the independent seat that a refuted major needs; see "Still owed".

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

Fix round 3 is the commit that adds this section. No finding was refuted.

1. **Major; introduced with this record (`25444147`); contract.** The record left out evidence, facts about the seats and a refutation seat, and did not list them as owed. Fixed: what the logs and git hold is written above, the rest is called not recorded, and what must still be done is under "Still owed".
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

### Convergence note

| | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Neon, blocker/major/minor | 3/6/3 | 0/2/2 | 0/1/2 |
| Correctness or contract findings, any severity | 8 | 2 | 2 |
| Findings that the last fix round introduced | — | 3 | 1 |

The kinds narrowed from ways to pass wrongly to one corner of the base check, one missing sentence and this record. The record's own finding came with the record, after fix round 2, and is not in the last row.

## Still owed

- The verification of fix round 3, and the convergence note brought up to date after it.
- The owner's permission for fix round 3, which is past the second ([workflow](../workflow.md) §3, step 7): the request, the recommendation, and the answer with its date.
- The refutation seat for the refuted part of round 1's finding 7: a family other than Anthropic and Google.
- The acceptance evidence, reuse reports and caller checks of fix round 1's three commits, and the reuse report and caller checks of `645067cd`.
- The Claude session's effort, and the reasons for the seat choices that "Seats" calls not recorded.
- A review by a second family, and the whole-change read with its pins.
- The consistency pass: no verdict written yet.
- A join with the newest `main`, whose new tests are not in the lists, and `cargo xtask inventory update` on macOS and Linux after it.
- `cargo xtask inventory` itself and the workspace's tests at the final head, on macOS and Linux. The last `cargo xtask check` that ran to its end on Linux was at `1193e865`.
- The pull request text.

Written by claude-code:claude-opus-5-6 for the maintainer.
