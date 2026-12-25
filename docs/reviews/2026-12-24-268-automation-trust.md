<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What repository automation trusts, and what its readers owe

Class P. The change settles coding standards rules 1, 9 and 15 for `xtask`, which [#268](https://github.com/ironafs/ironafs/issues/268), #270, #271 and #288 wait for. It touches [the coding standards](../coding-standards.md), the `rust-review` and `wire-format` skills, one reason in `fuzz/decoders.tsv` and comments in `xtask`. It is a shorter text for the subject of draft #267. The branch forked at `93150b39e2ae51599949e40b2acb39ce291c0f87`.

`claude-code:claude-opus-5-6` wrote the change and this record through fix round 3. `codex:gpt-6.3-astra` wrote fix round 4 and updated the record. `claude-code:claude-opus-5-6` wrote fix round 5 and its part of the record.

## Rounds

Gemini ran three rounds on 2026-12-24. GLM read the whole change on 2026-12-25 and then checked fix round 4. Gemini read the whole change after it. Neither seat ran tests or reported quota headroom.

| Round | Head | Seat | Served model | Verdict (blocker/major/minor) |
|---|---|---|---|---|
| 1, contract review | `bb5a30bd` | First review, Gemini | `gemini:gemini-4-neon-high` | FAIL 2/6/1 (uncalibrated on IronAFS) |
| 2, fix round 1 verified, and the whole change read | `e3e162f3` | The same | `gemini:gemini-4-neon-high` | FAIL 0/1/2 (uncalibrated on IronAFS) |
| 3, fix round 2 verified, and the whole change read | `e1f925ca` | The same, a new conversation | `gemini:gemini-4-neon-high` | PASS 0/0/5 (uncalibrated on IronAFS) |
| 4, whole read after the join with main | `84bbee30` | GLM, max | `glm:glm-5.3` | FAIL 0/4/4 (uncalibrated on IronAFS) |
| 5, fix round 4 verified | `b4caf0c1` | GLM, max | `glm:glm-5.3` | PASS 0/0/1 (uncalibrated on IronAFS) |
| 6, whole read in a new conversation | `b4caf0c1` | Gemini | `gemini:gemini-4-neon-high` | FAIL 0/4/4 (uncalibrated on IronAFS) |
| 7, fix round 5 verified | `911790d6` | Gemini | `gemini:gemini-4-neon-high` | PASS 0/0/2 (uncalibrated on IronAFS) |
| 7, the same | `911790d6` | GLM, max | `glm:glm-5.3` | FAIL 0/1/1 (uncalibrated on IronAFS) |
| 8, fix round 6 verified, and the whole change read | `adbfc499` | GLM, max | `glm:glm-5.3` | FAIL 0/0/1 (uncalibrated on IronAFS) |

Round 3 verified fix round 2 at `d2d78cf1c23cd286813b3d0d6fe1b0fe4ccccc77`. GLM checked the five round 3 dispositions against fix round 3 (`d293a96d76bbdce032cc78fe5b13d9853dbd1986` and `1802f8a2`). It read the diff from `ab44cd8c` to `84bbee30` covering the standards, both skills, the registry and this record. It also checked the relevant `xtask` readers and registry checks. It could not check the external issues. No candidate squash tree was reported.

## Findings of round 1

All are pre-existing: they were in the first draft.

| No. | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| 1 | Blocker | Contract | Rule 15 let one target cover several readers; the registry pairs each target with one row | Fixed: the item is gone |
| 2 | Blocker | Contract | Rule 15 required decoder rows that the registry cannot hold for `xtask` | Fixed in part in fix round 1. Fix round 4 limits the registration gap (#268) to decoder rows |
| 3 | Major | Contract | The seed rule disagreed with the test strategy's D9 | Fixed in part in round 1, then in fix round 2 |
| 4 | Major | Contract | Duties of parsers outside rule 1's list were lost | Fixed: the sentence of `main` on every parser and decoder is back |
| 5 | Major | Contract | Other commits, CI event values and publisher manifests had two readings | Fixed: rule 1 names other commits and event values, and all input it does not trust is untrusted |
| 6 | Major | Contract | `cargo metadata` had two readings, and local reports were untrusted | Fixed in part, refuted in part, below |
| 7 | Major | Contract | Rule 9's other demands were lost for automation formats | Fixed. Rule 9 drops golden vectors, keeps the spec if later versions must read the format and leaves fuzz targets to rule 15. The rest of rule 9 stays |
| 8 | Major | Consistency between parts | The `rust-review` skill did not name rule 15's duties | Fixed: item 12 |
| 9 | Minor | Consistency between parts | The `wire-format` skill disagreed with rules 9 and 15 | Fixed in part in round 1, then in fix round 2 |

**Finding 6.** What a local tool reports about itself, the machine or the source files is now trusted. The finding also asked to trust `cargo metadata`, and the pin file's reader when it reads freshly rendered rows. That part is refuted: #271 asks for a target because the report repeats fields of registry packages, and #268 lists the second reading of the pin file because archive data reaches it. Round 2 raised no finding on this, but could not read the two issues. GLM, which did not raise it, upheld the refutation in round 7.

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

## Findings of round 4

| No. | Severity | Origin | Kind | Finding | Disposition in fix round 4 |
|---|---|---|---|---|---|
| 1 | Major | Pre-existing | Consistency between parts | The publisher and index comments suggested that verification made input trusted | Fixed. `workflows.rs`, `workflows/manifest.rs` and `cell/archive.rs` say which bytes the seal or signature fixes and that the readers treat them as untrusted |
| 2 | Major | Introduced by fix round 1 | Contract | Rule 15 ruled out every target for `xtask` | Fixed. The `tooling` row allows a property row. A decoder row requires a `decoders` crate and a `pub fn` anchor (`fuzz/manifest.rs`). The readers are crate-private |
| 3 | Major | Pre-existing | Missing mechanism | `metadata.rs` captures the report through `lib.rs` without a byte cap. `json.rs` caps nesting at 64 | Accepted. Rule 15 names the missing cap beside the target (#271). The cap remains owed and needs its own issue. The controller will put it on the owner's list |
| 4 | Major | Introduced by fix round 3 | Other | The record lacked the convergence note and the basis for continuing | The note below records the general permission and the session's decisions. No separate approval for this change was supplied |
| 5 | Minor | Pre-existing | Contract | Rule 9 appeared to require a checksum even where the format has none | Fixed. Rule 9 requires checksums over the bytes received where the format carries one |
| 6 | Minor | Pre-existing | Consistency between parts | The spec exception covered formats later versions must read | Fixed. Rule 9 and item 1 of the `wire-format` checklist keep the spec for those formats |
| 7 | Minor | Introduced by fix round 1 | Other | Rule 1 gave no reference for the registry fields in `cargo metadata` | Fixed. Rule 1 cites #271 |
| 8 | Minor | Introduced by fix round 3 | Other | The rounds paragraph counted only two reviews | Fixed. It dates all three Gemini rounds and the GLM read |

## Findings of rounds 5 and 6

GLM found all eight repairs of fix round 4 right. Its one minor finding, that rule 15 made #271 owe the byte cap as well as the target, is part of finding 1 below.

| No. | Severity | Origin | Kind | Finding | Disposition in fix round 5 |
|---|---|---|---|---|---|
| 1 | Major | Introduced by fix round 4 | Contract | Rule 15 asked one reader for a byte cap, gave no general rule and did not say which cap is very large | Fixed. Every new or changed reader of untrusted input limits its bytes; an older one owes a limit when it next changes. #271 owes only the target. No threshold is named: that question is open in #288, and rule 15 now says so |
| 2 | Major | Introduced by fix round 1 | Contract | "What its callers can pass" could mean anything the signature allows, so that no reader is ever trusted | Fixed in the finding's sense: every input that can reach it outside tests and self-tests |
| 3 | Major | Pre-existing | Other | Fix rounds 3 and 4 lack the owner's permission for this change alone | Refuted. The owner's words below leave the decision past two rounds to the session, for its changes in general. The note says that no separate request was made |
| 4 | Major | Introduced by fix round 4 | Other | The deferral of the byte cap was not listed as open, nor was the check of that deferral by another family | Fixed. Both are listed below |
| 5 | Minor | Introduced by fix round 4 | Contract | "A later version must read it" did not say whose bytes | Fixed in rule 9 and the skill: what an earlier version wrote |
| 6 | Minor | Introduced by fix round 4 | Contract | Naming the `property` row invites registering a decoder as a property | Fixed. The sentence is gone |
| 7 | Minor | Introduced by fix round 4 | Other | The open consistency pass did not name the three Rust files | Fixed below |
| 8 | Minor | Introduced by fix round 4 | Other | The evidence of fix round 4 lacked commands and the skipped test | Replaced by the run of fix round 5 |

Gemini's check of fix round 5 found the eight repairs and the refusal of finding 3 right, and agreed that this change need not decide the byte cap of the `cargo metadata` reader. Both of its minor findings came from fix round 5 and are fixed after it: item 12 of the `rust-review` skill names the byte limit, and the open check of the deferral named too few exclusions.

GLM judged both refusals right that it had not raised itself: finding 6 of round 1, and finding 3 of rounds 5 and 6. Its two findings are fixed in fix round 6, by `claude-code:claude-opus-5-6`:

- Major, pre-existing, consistency. A private function in `cell/archive.rs` was still named `trusted_index`, and its comment called the package index signed. Only the release file is signed. The function is `snapshot_index` now and the word is gone. Its two callers change with it, nothing else.
- Minor, introduced by fix round 2, consistency. The reason of the `xtask` row in `fuzz/decoders.tsv` named only #268. It names #271 and #288 as well.

GLM's last read, of the whole change, found both fixes right and the rules, the skills, the test strategy and the code in agreement. Its one minor finding is fixed: the pass below counted one row for manual comparison instead of three.

## Convergence

Through round 3, Gemini's blocker/major counts fell from 2/6 to 0/1 to
0/0. The confirmed contract findings open at each verdict numbered 7
(including the upheld part of finding 6), 1 and 2. There were no
correctness findings. Fix round 1 introduced one of round 2's three
findings. Fix round 2 introduced one of round 3's five. The findings
stayed with the contract and consistency, with two record omissions in
round 3. The session chose a third fix round for the five minors.

GLM's first read found 0 blockers and 4 majors. Two of its eight
findings came from fix round 3, both in the record. Two contract
findings and no correctness findings were open at the verdict. The
scope widened to a missing byte cap. Major counts rose across the
change of seat. The session chose one batch of wording and comment
fixes and left the cap for a separate issue. GLM found all of them
right. Gemini's second whole read found four majors, two in the rules
and two in the record. Six of its eight findings came from the text of
earlier fix rounds. Fix round 5 changes a few sentences in the
rules and adds no mechanism. If its check finds another major in the
rules, the session splits the change instead of patching it again. It
found none in the rules: the one major is about a name in `xtask`.

On 2026-12-24 the owner gave general permission to the session to decide
how to proceed after two rounds.

> if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else

The session decided on fix rounds 3 to 6 under that permission. No
separate request, recommendation or prior check of the note is recorded.

## Evidence

INSPECTED: #288 covers both kinds of reader. Its first point asks for a bound where a format has no cap, and calls it open whether a reader's own size limit, such as 4 MiB or 256 MiB, counts as a cap. Its second criterion asks for the bound and the seeds of each kind.

- EXECUTED: the full `cargo xtask check` on macOS at `bb5a30bd` and at `e3e162f3`, exit 0 each.
- EXECUTED on Linux, x86_64, on the text of fix round 2: `cargo xtask check-fuzz-manifest`, its self-test, and the `xtask` tests with `fuzz` in their names: pass (43 tests run: 43 passed).
- Through fix round 3, `cargo xtask reuse-report --worktree HEAD` ranked no definition before any of the commits. The runs of fix round 2 and of this record were on Linux, the earlier ones on macOS. The one manual row was the reason field in `fuzz/decoders.tsv`. It was compared with the other `tooling` rows, whose form it follows. No non-author family has run or verified the consistency pass on it yet.
- In fix round 4 the same command against `84bbee30` listed only the three Rust files in finding 1 for manual review. Every changed Rust line was a doc comment.
- EXECUTED on macOS arm64 on 2026-12-25, on the text of fix round 5: `cargo nextest run -p xtask --retries 0 --no-tests fail`, 1,472 passed, 1 skipped (`installed_gitleaks_passes_a_clean_push_and_refuses_each_secret`, marked ignored because it needs Gitleaks); `cargo xtask check-length`, `check-fuzz-manifest` and `check-seams`, exit 0 each. `cargo xtask reuse-report --worktree HEAD` listed no definition.

## Consistency pass

Commit: 34fac79445d09a9170db911d6d62bcd5c5a11001

- **Writer:** Gemini, `gemini:gemini-4-neon-high` (uncalibrated on IronAFS for this seat). It also compared the `xtask` row of `fuzz/decoders.tsv` and the comments in `cell/archive.rs`, `workflows.rs` and `workflows/manifest.rs` with their neighbours, the code and rules 1, 3, 9 and 15, and found nothing wrong.
- **Verifier:** GLM, `glm:glm-5.3`, max (uncalibrated on IronAFS). It read `adbfc499` and found label, identity and reason of all three lines right. It compared the changed comments and the row with the code and the rules.
- **Report:** `cargo xtask reuse-report ab44cd8c56b802df59b2e5ef066583a983d2022c..34fac79445d09a9170db911d6d62bcd5c5a11001`, floor 40, cap 5, nothing cut. Three definitions, highest score 41, and three rows for manual comparison: `workflows.rs`, `workflows/manifest.rs` and `fuzz/decoders.tsv`. The removed `trusted_index` is the old name of `snapshot_index`.

- [reuses] crates/xtask/src/cell/archive.rs:966 - prepare_owned	fn	31728..32219 | Calls held_base_image, Owned::container and snapshot_index (renamed from trusted_index; body unchanged) for cell::install::install (crates/xtask/src/cell/install.rs:639). Compared report candidate crates/xtask/src/cell/archive.rs:997 - prepare (score 41, cut=0): prepare records pulled images and a named container in State for cell::pin, whereas prepare_owned tracks only the builder container in Owned and leaves the digest-pinned base image unrecorded; both share held_base_image and snapshot_index.
- [reuses] crates/xtask/src/cell/archive.rs:997 - prepare	fn	33113..33989 | Calls held_base_image, State::record, run_step and snapshot_index (renamed from trusted_index; body unchanged) for cell::pin (crates/xtask/src/cell/pin.rs:387). Compared report candidates crates/xtask/src/cell/archive.rs:966 - prepare_owned (score 41) and crates/xtask/src/cell/runtime/tests.rs:353 - prior_state (score 40, cut=0): prepare_owned is the installer's sibling that tracks only the container in Owned without recording pulled base images (both share held_base_image and snapshot_index), and prior_state is a cfg(test) fixture that writes container and pulled-image state records without starting a builder or checking the archive.
- [reuses] crates/xtask/src/cell/archive.rs:1050 - snapshot_index	fn	34881..36043 | Renamed from removed trusted_index with identical body; composes machine::check_builder, sources, run_step, require_sources, require_apt_config, ca::build, ca::apt_options, check_apt_update, verified_index and ca::check_index, and is shared by prepare_owned and prepare. Compared report candidate crates/xtask/src/cell/install.rs:631 - install (score 40, cut=0): install calls prepare_owned (which delegates to snapshot_index) and then downloads, stages, checks and installs packages, re-checking apt configuration and sources after dpkg rather than duplicating builder archive setup.

## MISSING

- The issue for the byte cap of the `cargo metadata` reader.
- The test strategy's own comparison of the fuzz registry with the rules that govern it (section 9).
- Hosted CI on the final head. At `adbfc499` all 18 checks passed.
- If main moves before the merge, the join and a fresh basis for the whole read (`docs/workflow.md` §3, step 8).

Written by claude-code:claude-opus-5-6 and codex:gpt-6.3-astra for the maintainer.
