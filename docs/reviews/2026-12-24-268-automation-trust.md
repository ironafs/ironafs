<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What repository automation trusts, and what its readers owe

Class P. The change settles coding standards rules 1, 9 and 15 for `xtask`, which [#268](https://github.com/ironafs/ironafs/issues/268), #270, #271 and #288 wait for. It touches [the coding standards](../coding-standards.md), the `rust-review` and `wire-format` skills, and one reason in `fuzz/decoders.tsv`. It is a shorter text for the subject of draft #267. Its base is `93150b39e2ae51599949e40b2acb39ce291c0f87`.

`claude-code:claude-opus-5-6` wrote the change and this record.

## Rounds

Both rounds ran on 2026-12-24. Gemini read a clone of the repository and ran nothing. The lane did not report its quota headroom.

| Round | Head | Seat | Served model | Verdict (blocker/major/minor) |
|---|---|---|---|---|
| 1, contract review | `bb5a30bd` | First review, Gemini | `gemini:gemini-4-neon-high` | FAIL 2/6/1 (uncalibrated on IronAFS) |
| 2, fix round 1 verified, and the whole change read | `e3e162f3` | The same | `gemini:gemini-4-neon-high` | FAIL 0/1/2 (uncalibrated on IronAFS) |
| 3, fix round 2 verified, and the whole change read | `e1f925ca` | The same, a new conversation | `gemini:gemini-4-neon-high` | PASS 0/0/5 (uncalibrated on IronAFS) |

Fix round 2 is `d2d78cf1c23cd286813b3d0d6fe1b0fe4ccccc77`; round 3 verified it. Fix round 3 is `d293a96d76bbdce032cc78fe5b13d9853dbd1986` and this record, for the five minors of round 3. No seat has read it yet.

## Findings of round 1

All are pre-existing: they were in the first draft.

| No. | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| 1 | Blocker | Contract | Rule 15 let one target cover several readers; the registry pairs each target with one row | Fixed: the item is gone |
| 2 | Blocker | Contract | Rule 15 asked for `xtask` targets that the registry cannot hold | Fixed: the duty stays, and rule 15 says that it waits for #268 |
| 3 | Major | Contract | The seed rule disagreed with the test strategy's D9 | Fixed in part in round 1, then in fix round 2 |
| 4 | Major | Contract | Duties of parsers outside rule 1's list were lost | Fixed: the sentence of `main` on every parser and decoder is back |
| 5 | Major | Contract | Other commits, CI event values and publisher manifests had two readings | Fixed: rule 1 names other commits and event values, and all input it does not trust is untrusted |
| 6 | Major | Contract | `cargo metadata` had two readings, and local reports were untrusted | Fixed in part, refuted in part, below |
| 7 | Major | Contract | Rule 9's other demands were lost for automation formats | Fixed: rule 9 drops the spec and the golden vectors and leaves the fuzz target to rule 15, which drops it where all input is trusted; the rest of rule 9 stays |
| 8 | Major | Consistency between parts | The `rust-review` skill did not name rule 15's duties | Fixed: item 12 |
| 9 | Minor | Consistency between parts | The `wire-format` skill disagreed with rules 9 and 15 | Fixed in part in round 1, then in fix round 2 |

**Finding 6.** What a local tool reports about itself, the machine or the source files is now trusted. The finding also asked to trust `cargo metadata`, and the pin file's reader when it reads freshly rendered rows. That part is refuted: #271 asks for a target because the report repeats fields of registry packages, and #268 lists the second reading of the pin file because archive data reaches it. Round 2 raised no finding on this, but could not read the two issues. No other family has reviewed this refutation yet.

## Findings of round 2

| No. | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| 1 | Major | Pre-existing | Contract | D9 has no bound for an automation reader with no cap or a very large one, and rule 15 did not say so | Fixed in fix round 2: rule 15 names #288 beside #268. D9 is not changed here |
| 2 | Minor | Introduced by fix round 1 | Consistency between parts | The `wire-format` skill lacked rule 9's qualifier | Fixed in fix round 2, in rule 9's words |
| 3 | Minor | Pre-existing | Consistency between parts | The reason of the `xtask` row in `fuzz/decoders.tsv` said that it reads only the repository and tool output | Fixed in fix round 2. No check or format changed |

## Findings of round 3

All five are minor. All are fixed in fix round 3.

| No. | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|
| 1 | Pre-existing | Contract | A fixture can be longer than the seeds D9 allows | Rule 15: the seeds are built from the fixtures, within D9's length |
| 2 | Introduced by fix round 2 | Contract | "Such a reader" could be read as a reader without a cap alone | Rule 15: while a target waits for either issue |
| 3 | Pre-existing | Consistency between parts | For an automation format with trusted input, rules 9 and 15 asked for different tests | Rule 15: for an on-disk format, rule 9 says which tests it needs |
| 4 | Pre-existing | Other | The disposition of finding 7 of round 1 left out the fuzz target | Corrected in the table |
| 5 | Pre-existing | Other | The list of what is open left out the consistency pass and the check of the fuzz registry | Added below |

Fix round 3 is past the second. It is wording in three sentences of rule 15 and this record. The owner allowed such rounds in general on 2026-12-24: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones..." The approval of the merge confirms it.

INSPECTED: #288 covers both kinds of reader. Its first point asks for a bound where a format has no cap, and calls it open whether a reader's own size limit, such as 4 MiB or 256 MiB, counts as a cap. Its second criterion asks for the bound and the seeds of each kind.

## Evidence

- EXECUTED: the full `cargo xtask check` on macOS at `bb5a30bd` and at `e3e162f3`, exit 0 each. The run on the last head is in the pull request, with its system.
- EXECUTED on Linux, x86_64, on the text of fix round 2: `cargo xtask check-fuzz-manifest`, its self-test, and the `xtask` tests with `fuzz` in their names: pass (43 tests run: 43 passed).
- `cargo xtask reuse-report --worktree HEAD` ranked no definition before any of the commits. The runs of fix round 2 and of this record were on Linux, the earlier ones on macOS. The one manual row is the reason field in `fuzz/decoders.tsv`. It was compared with the other `tooling` rows, whose form it follows. No non-author family has run or verified the consistency pass on it yet.

## Still open before the merge

- The verification of fix round 3.
- The consistency pass on `fuzz/decoders.tsv` by two families that did not write the change, and the test strategy's own comparison of the registry with the rules that govern it (section 9).
- The join with the newest `main`, and the full check there.
- A review of the refutation in finding 6 by a family that neither wrote the change nor raised the finding.
- A whole-change read in a fresh session (`docs/workflow.md` §3, step 8), after that join.

Written by claude-code:claude-opus-5-6 for the maintainer.
