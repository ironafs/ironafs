<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The test inventory command (#72)

Class I. Part of [issue #72](https://github.com/ironafs/ironafs/issues/72): `cargo xtask inventory` runs the workspace's tests and compares them by name with the lists in `tests/inventory/`, so that a test cannot vanish or be ignored unseen. The contract is `docs/specs/testing.md`, 5.4, point 5, and 5.5, point 12. Nothing enforces the lists yet; the CI job is a later part of #72.

**This record is a draft.** The section "Still owed" lists what is missing.

Base of every round: `93150b39e2ae51599949e40b2acb39ce291c0f87`.

## Seats

A Claude session (`claude-code:claude-opus-5-6`) wrote the change and every fix. "Neon" is `gemini:gemini-4-neon-high`, read-only on a clean clone; it ran no build and no test. Its verdicts are uncalibrated on IronAFS. Quota headroom was not collected. Both rounds ran on 2026-12-24.

| Round | Head | Verdict (blocker/major/minor) |
|---|---|---|
| 1, the whole change | `1193e865` | Neon FAIL 3/6/3 |
| 2, fix round 1 verified, with the whole change at hand | `800f9fa6` | Neon FAIL 0/2/2 |
| 3, fix round 2 verified | `645067cd` | owed |

## Round 1

The first draft (`2b747702` to `1193e865`) introduced every finding. Fix round 1 is `3ab37a84`, `3928dead` and `800f9fa6`.

1. **Blocker; correctness.** An old or foreign report given with `--report` could pass a deleted, ignored or broken test. Fixed: `--report`, `--tier` and `--venue` are gone. The command reads only the report of its own run, and a result never stands in for a test that nextest does not list.
2. **Blocker; contract.** Tiers and venues were checked apart, so a tag could name a pair that does not exist. The 14 tests that CI sets a runner up for carried such a pair. Fixed with one table of pairs, in the code and in the specification, and the venue `hosted-setup`. The table still held pairs without a job: round 2, finding 1.
3. **Blocker; contract.** A base revision without an inventory turned the removal checks off with exit status 0. Fixed: the check reports that it could not run (exit status 2).
4. **Major; correctness.** The JUnit reader ended a comment such as `<!-->` too early, and accepted declarations and text outside the root element. Fixed: comments end after their own start, the rest is refused.
5. **Major; correctness.** A repeated test case was accepted. Fixed: refused. Several reports can no longer be given.
6. **Major; consistency between parts.** The report was read without a size limit. Fixed with the existing `cell::read_capped` and a limit of 64 MiB.
7. **Major; missing mechanism.** nextest's failure status was dropped, its settings could come from the environment, and the list was made without the run's profile. Fixed: a failed run is a violation, every `NEXTEST` variable is removed, both commands take the profile `ci`, and a suite that was not listed is refused. Refuted in part: `cargo nextest run --help` of 0.9.143 names no environment variable for `--run-ignored` or `--config-file`. It names one for the user configuration, which is removed with the others.
8. **Major; contract.** `cargo xtask check` ran the tests through the inventory, which needs `origin/main` and every branch's lists. Fixed: it runs the plain test command again, and only the inventory's `--self-test`.
9. **Major; missing mechanism.** Several tests passed without the rule they name. Fixed: each asserts its own violation or reason.
10. **Minor; correctness.** The reader accepted repeated attributes, bad names and character references that XML does not allow, and no test reached the depth limit. Fixed. Refuted in part: the proposal to refuse a report whose failure counts are not zero. The report of a failed run rightly has them, and the run is judged by its status and its cases.
11. **Minor; correctness.** A removal line could hold control characters or be used again with other spacing, and the record's order was not checked. The first two are fixed. The order was not: round 2, finding 4.
12. **Minor; consistency between parts.** Helpers were repeated, `inventory update` accepted a target without entries, and repeated flags were dropped. Fixed: the base is read by `reuse_report::snapshot`, the self-test uses `reuse_report::commit`, the target is checked and the flags are gone. Refuted in part: writing the lists through `files::replace_staged`. It puts a new file in place of the old one and sets its own mode; these are tracked files that git can restore.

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

## Still owed

- The verification of fix round 2.
- A review by a second family, and the whole-change read with its pins.
- The consistency pass: 197 added or changed definitions against the base, no verdict written yet.
- A join with the newest `main`, whose new tests are not in the lists, and `cargo xtask inventory update` on macOS and Linux after it.
- `cargo xtask inventory` itself and the workspace's tests at the final head, on macOS and Linux. The last full Linux run was at `1193e865`: 2610 tests passed, 14 skipped.
- The pull request text.

Written by claude-code:claude-opus-5-6 for the maintainer.
