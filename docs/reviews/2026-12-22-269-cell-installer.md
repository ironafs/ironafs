<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell, part two: the installer checks the committed image

Class S. The second of two changes that build the installer half of
[#269](https://github.com/ironafs/ironafs/issues/269) from the
[test cell specification](../specs/test-cell.md). Pull request: [#466](https://github.com/ironafs/ironafs/pull/466).
It sits on [part one](2026-12-22-269-package-list-and-owned-objects.md).

- Base of its review: `6e0ef8cc4110f60a523e1c17dca97a3e3f200835`, part one's
  last code commit.
- Head reviewed: `5b04630df4da7d31981a0f6c21f72c068d2a0cf8`.
- Squash tree: `5b897db3d68f4a37d816a9181e49458978057a52`.

Part one has landed as `e86181f71673fba231c8e0017b6908c19a56ca1b`, now the
target base. "Whole-change read" gives the refreshed pins.

`claude-code:claude-opus-5-6` wrote the code, the tests and this record.
The verdict lines of the consistency pass are `codex:gpt-6.3-astra`'s. The
specification's own authors are in
[its record](2026-12-22-269-test-cell-design.md). GLM, Gemini and GPT wrote
none of the code.

## What changes

- The installer stops the builder, requires `exited false 0`, commits it
  untagged with the run's label, and takes the image id from the commit's
  own output (§4, steps 4 and 5).
- It reads the package table in a container started from that id, with no
  network, and compares version, architecture and status with the pins, and
  the other rows with the base image's (§4, step 6; §5).
- A listing or a builder state that is not plain text, or is over its limit,
  is refused.
- The named image, its record on disk and the recovery from that record are
  gone from the installer, as §6 asks. `cell pin` keeps its own.

Nothing but tests calls the installer yet. `cell pin` accepts Docker only
since part one, which ends its documented Podman use. The owner was told.

## Cases of the specification

The ids are those of §10 of the specification. Every test named here exists
at the head, under `crates/xtask/src/cell/`. "No image" means that the
installer returns an error instead of an image; no service exists yet that
could start.

| Case | Tests in `install/tests.rs` | How far |
|---|---|---|
| R15 | `install_runs_hash_check_before_dpkg`, `compare_downloads_flipped_digit_reports_hash_mismatch` | Whole case |
| R16 | `install_builder_not_shown_as_stopped_commits_nothing`, `install_builder_state_that_is_not_one_plain_line_is_refused` | Whole case |
| R17 | `install_pin_of_another_version_returns_no_image` | No image |
| R18 | `install_pin_of_another_architecture_returns_no_image`, `compare_installed_wants_an_architecture_independent_pin_as_all` | No image |
| R19 | `install_second_row_for_a_pin_returns_no_image_whatever_it_shows` | No image |
| R20 | `install_half_installed_pin_returns_no_image` | No image |
| R21 | `install_added_package_returns_no_image`, `install_base_package_changed_in_any_field_or_removed_returns_no_image` | No image |
| R24, R25, R34 | `install_cut_short_leaves_every_object_made_so_far_to_be_removed` | The time limit ends at each of five steps of the installer; an image removal that fails is reported beside it |

R11, R23, and the rest of R24, R25 and R34 are in part one.

**Not covered:** R1 to R10, R12 to R14, R22, R26 to R33 and P1, which need
the machine check, the lock, `cell smoke` and its services. The installer
does not make §3's check 7, the builder's boot id.

## Evidence

- EXECUTED, 2026-12-22, by the controller: `cargo xtask check`, exit 0 each
  time.

  | Head | Tests passed | Skipped |
  |---|---|---|
  | `1e053179` | 2454 | 1 |
  | `859dce5f` | 2461 | 1 |
  | `c6447382` | 2463, one reported as leaky | 1 |
  | `5b04630d` | 2463 | 1 |
  | `9f43a516`, with `main` merged | 2463, one reported as leaky | 1 |

  The leaky tests are
  `os::inventory::tests::reference_title_cannot_hide_the_end_of_the_section`
  and `cell::ca::tests::scripts_never_install_the_package_or_generate_a_bundle`.
  Both passed, and this change touches neither; #459 follows such reports.
  Clippy was also clean for Linux and
  Windows on the last production change.
- CI: the hosted checks run on the pull request; its merge waits for them.
- **The installer was not run on a container engine.** Tests use a scripted
  engine. `cell pin` was run once from the first change's head, and the package
  list was checked against the signed index; that change's record has both
  results.

MISSING, each meant to fail closed:

- the engine's words about an object id already removed;
- what an engine does when its client is killed during a create or a commit;
- `--platform` together with `--pull=never`;
- the package listing's error output through `exec`. Any such output is
  refused;
- the deadlines on a real engine.

**For later:** when `cell smoke` lands, a run's limit and its clean-up's
together must stay under the 30 minutes its containers sleep.

## Reviews

B, M and m are blockers, majors and minors. Each seat read a pinned clone
and changed nothing. Quota headroom was not reported. GLM's label is off for
code reviews at this pin, and stays on for its other seats
([workflow](../workflow.md) §2).

| Round | Seat | Served model, effort, route | Read | Verdict for this change (B/M/m) |
|---|---|---|---|---|
| 1 | First review | `glm:glm-5.3`, high, GLM lane | `99705b40..1e053179` | PASS 0/0/2 |
| 1 | Security | `gemini:gemini-4-neon-high`, high, Antigravity CLI | same | One FAIL 0/2/2 for both changes; 0/2/1 here (uncalibrated on IronAFS) |
| 2 | Fix round 1 | `glm:glm-5.3`, high, GLM lane | `1e053179..859dce5f` | PASS 0/0/0 (uncalibrated on IronAFS) |
| 2 | Fix round 1 | `gemini:gemini-4-neon-high`, high, Antigravity CLI | same | PASS 0/0/0 (uncalibrated on IronAFS) |
| 2 | Fix round 1, consistency | `codex:gpt-6.3-astra`, xhigh, codex CLI | same | FAIL 0/0/2, for part one's major W1, which this head contains (uncalibrated on IronAFS) |
| 3 | Fix round 2 | `gemini:gemini-4-neon-high`, high, Antigravity CLI | `859dce5f..c6447382` | PASS 0/0/0 (uncalibrated on IronAFS) |
| 3 | Fix round 2, consistency | `codex:gpt-6.3-astra`, xhigh, codex CLI | same | PASS 0/0/0 (uncalibrated on IronAFS) |
| Whole change | Fresh session, below | `glm:glm-5.3`, high, GLM lane | `6e0ef8cc..5b04630d` | PASS 0/0/1 |

`5b04630d` only merges part one's last commit, which shares a set-up between
three of its tests. That was part one's third fix round. The owner allowed
it on 2026-12-22, after it was made: "269 PR 2: third fix round allowed".
The request and the recommendation are in part one's record.

### Findings

Origin is pre-existing unless the row says otherwise. G is the first review,
S the security seat, X the consistency seat after fix round 1. The numbers
of G and S run across both changes; those not listed are in part one's
record.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| S1 | Major | Other | Package rows from the image could hold control characters and were printed raw, up to 16 MiB of them | Fixed in round 1: a field that is not plain text is refused, the listing is limited to 256 KiB, and at most 20 differences are printed, with their total |
| S2 | Major | Other | The listing's error output was printed raw, up to 16 MiB | Fixed in round 1, by part one's `EngineText` and the same limit |
| S3 | Minor | Other | The builder's state could be printed up to 16 MiB | Fixed in round 1: 4 KiB, and one plain line |
| G4 | Minor | Contract | §4 gives steps 4 to 6 to the command; the installer does them | Departure, recorded: what happens is what §4 asks. The function's documentation now says that it covers steps 3 to 6 |
| G5 | Minor | Correctness | The base table is read in the running builder after its set-up, not from the base image | Recorded: the set-up installs no package, so the two are the same, and the seat asked for no fix. The whole-change read noted that no test holds the set-up to that |
| X1 | Minor, from fix round 1 | Consistency between parts | The check for a plain field copied an existing word check | Fixed in round 2: it calls `is_word` |
| X2 | Minor, from fix round 1 | Consistency between parts | Four refusal tests repeated one set-up | Fixed in round 2: `install_stops_at`; the seat found all 18 cases kept |

Evidence for the fixes: the security seat named the tests for S1 to S3 and
judged by reading that they fail without the fix. The author's red and green
output was not kept, so the red runs are MISSING from this record. X1 and X2
change no behaviour.

### Convergence note

| Seat | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| First review | 0/0/2 | 0/0/0 | not needed |
| Security | 0/2/1 | 0/0/0 | 0/0/0 |
| Consistency, after the reviews began | — | 0/0/2 | 0/0/0 |

After round 3 no finding is open; G4 and G5 are closed as recorded. The last
fix introduced none. The kinds narrowed from unsafe output to repeated code.

### Whole-change read

Two fix rounds were completed, so a fresh `glm:glm-5.3` session (high, 65
turns) read the whole change ([workflow](../workflow.md) §3, step 8).

- Base of the diff `6e0ef8cc4110f60a523e1c17dca97a3e3f200835`, for a target
  base of `main` once part one is on it; head
  `5b04630df4da7d31981a0f6c21f72c068d2a0cf8`; squash tree
  `5b897db3d68f4a37d816a9181e49458978057a52`.
- Read: the entire diff. In full: `cell.rs`, `cell/install.rs`,
  `cell/owned.rs`, `cell/runtime.rs`, the tests of `install.rs` and
  `owned.rs`, the specification, `AGENTS.md` and the coding standards. In
  part: the other files this change rests on, and the bring-up evidence.
- It looked for a successor to each protection in the removed code, and
  found one, or a rule in the specification that drops it, for each.
- Verdict: PASS, one minor, contract, pre-existing: no claims file ties the
  R ids to tests, as testing.md §5.2.8 asks. Recorded. The check that reads
  such files is #451, which is open; until then the table above names the
  tests.

**Refreshed pins, and why the read still covers the change.** Part one landed
as one squash commit, `e86181f71673fba231c8e0017b6908c19a56ca1b`, now the target
base. Its code is that of `6e0ef8cc`; it adds only part one's record. Merging it
gave head `9f43a516dc220578340a281da28fc9349cc8debc`, tree
`56870bb015c8fbe14e5216364a81f816560f13ec`. The diff from the new base to that
head is byte for byte the diff that was read: both have the git blob id
`457b2f49e6350f18ccaa3694a7e7f09b7353b0b5`. The specification did not change.
Later commits change only this record, which ADR 0002 allows without a new
review.

## Consistency pass

Commit: 9f43a516dc220578340a281da28fc9349cc8debc

The verdicts were written and checked at
`5b04630df4da7d31981a0f6c21f72c068d2a0cf8`. The commit above only merges
`main` into it: every Rust file is the same, and so is the diff ("Whole-change
read").

- **Writer:** `codex:gpt-6.3-astra`, xhigh, codex CLI, read-only (every
  verdict uncalibrated on IronAFS). The workflow's table names
  `gpt-6.2-sol` for this seat; the stronger pin ran.
- **Verifier:** `glm:glm-5.3`, high, GLM lane, read-only (uncalibrated on
  IronAFS). At `99705b40` and `1e053179` it judged the 205 verdicts of both
  changes: PASS, no finding. It reached its turn cap and finished in the
  same session. For this change it checked all 20 production verdicts, and
  40 of the 57 test verdicts, every `[new]` one among them. It did not check
  the other 17. For the final heads, a fresh session of
  the same pin then checked all 166 verdicts of both changes that are on
  tests or that the fix rounds changed: PASS, one minor, lines 879 and
  880 in the reasons at `install/tests.rs:951` and `:953` are 929 and 930 at
  this head. No change: they are right at `1e053179`, where the reasons were
  written, as the next point says.
- **Report:** `cargo xtask reuse-report` from `6e0ef8cc` to `5b04630d`,
  floor 40, cap 5: 84 added or changed definitions, 31 of them with
  candidates cut by the cap. A verdict was carried to this head only where
  the definition's bytes are the same. Line numbers inside a reason are
  those of the commit it was written at.

### Corrections before the reviews

These rounds are part of the pass, not fix rounds.

| Head | Verdict (B/M/m) | Findings |
|---|---|---|
| `7de89f32` | FAIL 0/1/11 | B1 to B12 |
| `f93b2153` | PASS 0/0/4 | B13 to B16 |
| `031c7853` | PASS 0/0/2 | B15 still open in part, B17 |
| `4e897ff7` | PASS 0/0/0 | — |

| Findings | Severity | Finding | Disposition |
|---|---|---|---|
| B1 | Major | Wrong version, architecture, status or base package were tested on the comparison alone, so an installer that ignored them could pass | Fixed: each case runs the whole installer |
| B2 | Minor | Two comparisons each decide between no, one and many rows | Departure, accepted by the seat: keys, errors and checks on each row differ, and sharing would remove neither comparison |
| B3 | Minor | Both ways to prepare the builder repeated the look for the base image and its pull | Fixed: `held_base_image` |
| B10 | Minor | No test had an architecture-independent package or an independent reading of a row | Fixed |
| B11 | Minor | Bytes that are not UTF-8 were replaced before the comparison, so two different rows could become equal | Fixed: such a listing is refused |
| B13, B15, B16 | Minor | Cases missing from the tests: a trailing tab, two listings that differ only in a bad byte, bad bytes and error output at each listing | Fixed; B15 needed a second correction |
| B4 to B9, B12, B14, B17 | Minor | Repeated test helpers, a loose assertion, stale descriptions, a missing `#[track_caller]` | Fixed |

The pass was refreshed for each fix round (X1 and X2 above). Its last
verdict on this change's own code, at `c6447382`, is PASS with nothing open.

### Rows without a label

The writer's words on the removed and manual rows. Square brackets are this
record's, where later work changed what a reason says.

- removed, `crates/xtask/src/cell/install/tests.rs:283 - compare_installed_extra_package_reports_unpinned`: Covered by compare_installed_added_package_reports_unpinned, including the extra fixture and an additional duplicate-base case. [Now `install_added_package_returns_no_image`.]
- removed, `crates/xtask/src/cell/install/tests.rs:299 - compare_installed_changed_base_package_reports_unpinned`: Covered by compare_installed_base_package_changed_in_any_field_or_removed_is_reported. It checks both the newly observed and missing original rows, plus architecture, status and deletion. [Now `install_base_package_changed_in_any_field_or_removed_returns_no_image`.]
- removed, `crates/xtask/src/cell/install/tests.rs:313 - compare_installed_other_version_reports_version_mismatch`: Covered by compare_installed_other_version_reports_the_row and wrong_row, which assert the complete expected and found package rows. [Now `install_pin_of_another_version_returns_no_image`.]
- removed, `crates/xtask/src/cell/install/tests.rs:328 - compare_installed_absent_pin_reports_not_installed`: The writer judged its successor, not this row: `install_absent_pin_returns_no_image` runs the installer with the row gone and requires `NotInstalled` for the named pin.
- removed, `crates/xtask/src/cell/install/tests.rs:341 - parse_dpkg_query_bad_line_reports_unexpected_output`: Covered by parse_dpkg_query_line_without_four_fields_reports_unexpected_output. The original one-field example remains and the new test establishes the failing line after a valid prefix. [Now `parse_dpkg_query_refuses_a_line_that_is_not_four_plain_fields`.]
- removed, `crates/xtask/src/cell/install/tests.rs:404 - install_clean_run_commits_the_image_after_every_check`: Covered by install_commits_the_stopped_builder_after_every_check_and_reads_the_images_own_table for execution order, base digest and success. The named image and disk-state expectations are intentionally retired. Owned creation and cleanup tests cover the replacement ownership mechanism.
- removed, `crates/xtask/src/cell/install/tests.rs:692 - install_unpinned_package_stops_before_commit`: Partially covered by install_wrong_package_table_in_the_image_returns_no_image. The specification deliberately moves package validation after commit. The extra-package refusal remains, but the unused-script assertion is lost. B1 restores that protection and extends the installer-level refusal cases. [B1 is fixed since: `install_added_package_returns_no_image` and its neighbours.]
- removed, `crates/xtask/src/cell/install/tests.rs:1267 - BASE_IMAGE`: Same bytes as the former :1267 constant and archive/tests.rs:404 BASE. B9 records the existing duplicate fixture and its consolidation. [B9 is fixed since: the archive test's constant is imported.]
- removed, `crates/xtask/src/cell/install/tests.rs:1271 - prepared_text`: The installer no longer creates these persistent records. state/tests.rs:593 and archive/tests.rs:2664 retain publication and before-operation visibility checks for the persistent path.
- removed, `crates/xtask/src/cell/install/tests.rs:1279 - install_with_unpublished_image`: The simulated third disk-record failure no longer applies to the installer. state/tests.rs:622,685 cover unpublished image-record failure and unchanged persisted and in-memory state. Owned::create and interrupted-commit tests cover the new in-memory recording mechanism.
- removed, `crates/xtask/src/cell/install/tests.rs:1310 - install_unpublished_image_record_commits_nothing_and_teardown_removes_the_builder_and_base`: The unpublished-image precondition and installer removal of the base are intentionally retired. install_cut_short_leaves_every_object_made_so_far_to_be_removed checks cleanup of created objects. archive/tests.rs:2556 retains the persistent path's precreation recording and cleanup protection.
- removed, `crates/xtask/src/cell/install/tests.rs:1328 - install_unpublished_image_record_is_recovered_by_down_without_the_image`: Section 6 explicitly retires installer disk recovery. cell/tests.rs:687 and state/tests.rs:151,622 retain recovery and unpublished-record coverage for the persistent pin path. Interrupted ownership cleanup is covered by owned/tests.rs:295–378.
- removed, `crates/xtask/src/cell/install/tests.rs:1348 - install_image_record_makes_no_cleanup_call_after_publication_and_commits`: Persistent image publication no longer occurs in the installer. state/tests.rs:703 and archive/tests.rs:2594,2631 retain the no-cleanup-after-publication guarantee. The new clean installation and interrupted cleanup tests cover the replacement execution path.
- removed, `crates/xtask/src/cell/install/tests.rs:1379 - install_image_record_is_readable_when_the_commit_is_issued`: Disk readability at commit is deliberately retired. Owned::create records the attempted unnamed image before calling the engine, and owned/tests.rs:366 checks that a cut-short commit leaves an ImageLost report. archive/tests.rs:2664 retains persistent record visibility for pull and builder start.
- manual, `crates/xtask/tests/fixtures/cell/dpkg-query-extra.txt`: Compared the previous fixture, dpkg-query-ok.txt, EXTRA and added_row. All eleven original package names and versions remain. The final row is the sole addition to the clean fixture, with the expected architecture and installed status. [The file is deleted since. The writer found the same rows in the table the test now builds.]
- manual, `crates/xtask/tests/fixtures/cell/dpkg-query-ok.txt`: Compared the previous fixture, BASE, pins-short.txt and QUERY_FORMAT. The three base and seven required amd64 entries match exactly, with four tab-separated fields and the required status. The fixture does not exercise all packages, as recorded in B10. [B10 is fixed since, by a test of its own.]

### Verdicts

- [extends] crates/xtask/src/cell.rs:97 - Failure	enum	2868..7091 | Extends cell Failure with NotStopped and clarifies Install's coverage. The scheduler's Failure has no builder or package-table contract.
- [extends] crates/xtask/src/cell.rs:218 impl(fmt,::,Display,for,Failure) fmt	fn	7694..14202 | Extends Part A's Failure formatter with EngineText for NotStopped and the base-image comparison wording. The existing install truncation and nested error rendering remain shared.
- [extends] crates/xtask/src/cell/archive.rs:894 - held_base_image	fn	29252..30118 | Extracts and extends prepare's platform lookup, base_presence check and conditional pull with a before-pull callback. The test base_image helper only computes an expected reference.
- [extends] crates/xtask/src/cell/archive.rs:922 - NONINTERACTIVE	const	30191..30253 | Extracts prepare's existing frontend setting for both builder constructors.
- [reuses] crates/xtask/src/cell/archive.rs:933 - prepare_owned	fn	30653..31119 | Uses held_base_image, Owned::container and trusted_index for the installer. Its no-op callback leaves the smoke base outside the removal list.
- [reuses] crates/xtask/src/cell/archive.rs:963 - prepare	fn	32028..32879 | Uses held_base_image with State::record before a cold pull, retains pin's named-container recording and delegates archive verification to trusted_index.
- [extends] crates/xtask/src/cell/archive.rs:1011 - trusted_index	fn	33529..34621 | Extracts prepare's common source, apt configuration, CA, update and signed-index sequence. Calls verified_index and ca::check_index once in the shared path.
- [extends] crates/xtask/src/cell/archive/tests.rs:269 - script_cold_start	fn	10170..10389 | Extends the shared cold-start script with owned/tests::created and BUILDER. Existing pin callers ignore successful start output and retain their recording assertions.
- [extends] crates/xtask/src/cell/archive/tests.rs:404 - BASE	const	14577..14715 | Widens the existing amd64 digest fixture to cell tests. Install imports it as BASE_IMAGE. Its own BASE holds package rows.
- [extends] crates/xtask/src/cell/archive/tests.rs:828 - stopped_after	fn	27968..28121 | Makes the existing track_caller last-step assertion available to installer refusal tests without changing its behavior.
- [extends] crates/xtask/src/cell/archive/tests.rs:1997 - dump_text	fn	65295..65447 | Exposes the existing newline renderer to installer properties. member_lines adds directory prefixes and release_text constructs a release document.
- [reuses] crates/xtask/src/cell/archive/tests.rs:2007 - refuses_a_spoilt_line	fn	65638..66821 | Shares Property, dump_text and the exact refusal assertion between parse_measured at archive/tests.rs:2266 and parse_dpkg_query at install/tests.rs:471. The source-listing and signer properties check different output contracts.
- [reuses] crates/xtask/src/cell/archive/tests.rs:2265 - parse_measured_refuses_a_line_that_is_not_a_measurement	fn	75507..76380 | Calls refuses_a_spoilt_line with measurements, MEASURED_REFUSALS and parse_measured. Its six format-specific corruptions remain distinct from the single-digest property.
- [extends] crates/xtask/src/cell/definition.rs:914 - is_word	fn	32168..32295 | Widens the existing predicate to pub(super) for the installer. Its configurable character check preserves all definition callers, unlike the fixed alphabets in sim::trace, RunDir::latest and os::gate.
- [extends] crates/xtask/src/cell/definition/tests.rs:92 - planted	fn	3066..3250 | Exposes the existing unique-replacement helper to refused. The OS planted helper checks a changed result, while this helper requires exactly one source match.
- [extends] crates/xtask/src/cell/install.rs:42 - InstallViolation	enum	1688..3057 | Extends the installer violation family with complete wrong rows, repeated rows, unexpected rows and missing or changed base rows.
- [extends] crates/xtask/src/cell/install.rs:98 impl(fmt,::,Display,for,InstallViolation) fmt	fn	3104..5059 | Extends the installer formatter and retains write_too_large shared with BindError. Row formatting supplies the new installed-table details.
- [extends] crates/xtask/src/cell/install.rs:284 - QUERY_FORMAT	const	9267..9353 | Extends the existing query format to four tab-separated fields for both the base and committed-image listings.
- [new] crates/xtask/src/cell/install.rs:287 - LISTING_LIMIT	const	9401..9440 | Compared runtime OUTPUT_LIMIT, archive RELEASE_LIMIT and INDEX_LIMIT, PACKAGE_LIMIT, configuration MAX_FILE_BYTES, simulator FIXTURE_CAP and wipe MAX_RECORD. None governs the two package-table queries.
- [new] crates/xtask/src/cell/install.rs:291 - STATE_LIMIT	const	9549..9584 | Compared TEXT_LIMIT, OUTPUT_LIMIT, configuration MAX_LINE_BYTES and archive RELEASE_LIMIT. This cap rejects oversized inspection streams before parsing. TEXT_LIMIT controls subsequent diagnostic display.
- [new] crates/xtask/src/cell/install.rs:294 - INSTALLED	const	9640..9687 | Compared the previous two-field query, archive checks and section 5's required status. No existing cell constant represents complete dpkg installation.
- [new] crates/xtask/src/cell/install.rs:298 - Row	struct	9733..9921 | Compared PackagePin, Measured, schema::Row and os::inventory::Row. The installed table needs observed package, version, architecture and status together.
- [reuses] crates/xtask/src/cell/install.rs:307 impl(Row) pinned	fn	9992..10228 | Uses PackagePin::deb_arch and INSTALLED to construct the expected row for compare_installed. The committed architecture-independent pin test checks the all case.
- [departure] crates/xtask/src/cell/install.rs:318 impl(fmt,::,Display,for,Row) fmt	fn	10264..10477 | Digest::Debug, TaskId, SeedText and Found format different identities. Installer diagnostics require all four observed fields in one readable representation.
- [reuses] crates/xtask/src/cell/install.rs:335 - parse_dpkg_query	fn	10748..11640 | Uses definition::is_word with cell::is_plain on every field, retaining four-field matching, carriage-return rejection and numbered UnexpectedOutput errors.
- [reuses] crates/xtask/src/cell/install.rs:368 - list_packages	fn	11967..12328 | Uses the established Step limit override, checked_output and parse_dpkg_query for both base and committed-image listings. Both runners enforce the limit through read_capped and within_limit.
- [departure] crates/xtask/src/cell/install.rs:478 - compare_installed	fn	15797..17278 | B2 accepted. compare_downloads also distinguishes zero, one and multiple matches, but uses filenames, different violations and size and digest checks. Installed rows require package identity, exact fields and reconciliation with the base table. Abstracting the slice match would leave both domain-specific comparisons in place.
- [new] crates/xtask/src/cell/install.rs:503 compare_installed unpinned	closure	16679..16755 | Compared compare_downloads' file membership and ca::compare_members. Both package tables require the same exclusion by pinned package name before matching base rows.
- [reuses] crates/xtask/src/cell/install.rs:529 - stop	fn	17578..18376 | Uses run_step for stopping, Step::limit and run_bytes for inspection, and is_plain for state validation. The single-state response requires its own exact comparison and line-one refusal. archive::platform_line accepts a different grammar and checked_output additionally requires empty stderr.
- [extends] crates/xtask/src/cell/install.rs:632 - install	fn	22343..25105 | Extends the installer with prepare_owned, stop, Owned::commit and an isolated check container. Retains staged-file checks and calls the same list_packages reader for both tables. No production caller yet.
- [extends] crates/xtask/src/cell/install/tests.rs:34 - BASE	const	1313..1482 | Extends the three base-package fixture rows to include architecture and status. The archive and state BASE constants identify images and serve a different purpose.
- [extends] crates/xtask/src/cell/install/tests.rs:91 - listing	fn	3164..3265 | Extends the existing parse_dpkg_query test adapter to return Row values. ca/tests::listing generates archive member text.
- [new] crates/xtask/src/cell/install/tests.rs:290 - line	fn	8739..8809 | Compared seams::one_line, syntax quoting and the existing listing helper. This converts only three separators to tabs and preserves spaces inside status.
- [reuses] crates/xtask/src/cell/install/tests.rs:295 - row	fn	8856..8920 | Calls line and listing to obtain a package Row. The schema, registry and report row helpers construct different record types.
- [new] crates/xtask/src/cell/install/tests.rs:299 - KDC	const	8922..8995 | Compared KDC_FILE, the short pins and the clean query fixture. This is the human-readable four-field anchor for pinned-row substitutions.
- [new] crates/xtask/src/cell/install/tests.rs:300 - LIBC	const	8996..9058 | Compared BASE and the clean query fixture. This is the four-field unpinned base-row anchor used for changes, additions and removal.
- [reuses] crates/xtask/src/cell/install/tests.rs:305 - refused	fn	9194..10004 | Uses planted, line, FakeRun::strict, both installer scripts, install and stopped_after to check the complete refusal and script consumption. The configuration refusal helpers parse other inputs.
- [reuses] crates/xtask/src/cell/install/tests.rs:326 - install_added_package_returns_no_image	fn	10006..10377 | Uses refused and row for the former extra-package fixture and an extra occurrence of LIBC. Both require the exact Unpinned value.
- [reuses] crates/xtask/src/cell/install/tests.rs:338 - install_base_package_changed_in_any_field_or_removed_returns_no_image	fn	10379..10979 | Uses refused and row for base version, architecture, status and removal. Checks both additions and unmatched original rows where applicable.
- [reuses] crates/xtask/src/cell/install/tests.rs:359 - wrong_row	fn	11036..11179 | Builds the expected WrongRow using row for KDC and the supplied observation. The version, architecture, status and duplicate cases share it.
- [reuses] crates/xtask/src/cell/install/tests.rs:367 - install_pin_of_another_version_returns_no_image	fn	11181..11373 | Uses refused and wrong_row with a changed version. Its neighboring cases vary other fields independently.
- [reuses] crates/xtask/src/cell/install/tests.rs:373 - install_pin_of_another_architecture_returns_no_image	fn	11375..11580 | Uses the same refused and wrong_row helpers with an arm64 observation for the amd64 pin.
- [reuses] crates/xtask/src/cell/install/tests.rs:379 - install_half_installed_pin_returns_no_image	fn	11582..11783 | Uses refused and wrong_row with the half-installed status, preserving the correct version and architecture.
- [reuses] crates/xtask/src/cell/install/tests.rs:385 - install_second_row_for_a_pin_returns_no_image_whatever_it_shows	fn	11785..12207 | Uses refused, repeated and wrong_row to distinguish an identical duplicate from a duplicate with a foreign architecture.
- [new] crates/xtask/src/cell/install/tests.rs:386 install_second_row_for_a_pin_returns_no_image_whatever_it_shows repeated	closure	11868..11964 | Compared wrong_row and the repeated-download assertion. Both duplicate-table expectations need a fresh RepeatedRow containing the exact package name.
- [reuses] crates/xtask/src/cell/install/tests.rs:398 - install_absent_pin_returns_no_image	fn	12209..12411 | Uses refused with an empty replacement and requires NotInstalled for the named pin.
- [reuses] crates/xtask/src/cell/install/tests.rs:408 - compare_installed_wants_an_architecture_independent_pin_as_all	fn	12413..13060 | Uses committed_definition, amd64, row and compare_installed. The committed krb5-config pin exercises both acceptance of all and rejection of amd64.
- [new] crates/xtask/src/cell/install/tests.rs:428 - table_rows	fn	13124..13966 | Compared archive measurements, index records_and_text and pin printed_row. This generator independently constructs four-field package rows and their query text, including status.
- [reuses] crates/xtask/src/cell/install/tests.rs:451 - parse_dpkg_query_reads_back_every_row	fn	13968..14284 | Uses Property, table_rows and archive's dump_text to compare the parser against independently constructed rows, following the measurement property.
- [extends] crates/xtask/src/cell/install/tests.rs:461 - ROW_REFUSALS	const	14423..14671 | Extends the existing five refusal labels with terminal control, bidirectional control and trailing carriage return cases. All eight feed the shared property helper.
- [reuses] crates/xtask/src/cell/install/tests.rs:473 - parse_dpkg_query_refuses_a_line_that_is_not_four_plain_fields	fn	14673..15747 | Uses archive/tests refuses_a_spoilt_line, table_rows and ROW_REFUSALS. Keeps the five structural mutations and adds the three character mutations without duplicating the property runner or line assertion.
- [extends] crates/xtask/src/cell/install/tests.rs:506 - script_until_download_with	fn	15930..16218 | Extends the existing installer script with a supplied base result while retaining script_cold_start and script_trust. script_pin prepares two architectures for URI resolution.
- [reuses] crates/xtask/src/cell/install/tests.rs:519 - script_until_download	fn	16296..16487 | Delegates to script_until_download_with with the clean BASE answer and successful download, then scripts successful staging. The linked-download case supplies its own staging answer.
- [new] crates/xtask/src/cell/install/tests.rs:525 - AFTER_STAGING	const	16558..16917 | Compared archive's TRUST_STEPS and the install sequence. These thirteen subsequent operations have one ordered list shared by script_clean_after_staging and the successful install assertion.
- [reuses] crates/xtask/src/cell/install/tests.rs:545 - script_clean_after_staging	fn	17089..17950 | Iterates AFTER_STAGING directly and uses existing measurement, created, config_json and ok fixtures. The separate ordered response list is gone.
- [extends] crates/xtask/src/cell/install/tests.rs:575 - install_commits_the_stopped_builder_after_every_check_and_reads_the_images_own_table	fn	18252..20026 | Extends the former clean-run test with stop and inspection arguments, committed image ID, no-network check container and the actual query target. Uses TRUST_STEPS and AFTER_STAGING.
- [reuses] crates/xtask/src/cell/install/tests.rs:634 - install_stops_at	fn	20207..20809 | Consolidates four callers through FakeRun::strict, script_until_download_with, script_until_download, script_clean_after_staging and stopped_after. The compared hash and trust tests have additional assertions.
- [reuses] crates/xtask/src/cell/install/tests.rs:652 - install_builder_not_shown_as_stopped_commits_nothing	fn	20811..21165 | Uses install_stops_at and created for all five non-stopped states, preserving the exact NotStopped value and stopping point.
- [reuses] crates/xtask/src/cell/install/tests.rs:666 - install_builder_state_that_is_not_one_plain_line_is_refused	fn	21167..21610 | Uses install_stops_at for all six malformed state outputs, retaining UnexpectedOutput at line one.
- [reuses] crates/xtask/src/cell/install/tests.rs:681 - install_listing_or_state_over_its_limit_stops_there	fn	21612..21973 | Uses install_stops_at for both listings and the builder state, checking one byte over each independent expected limit through the existing capped fake runner.
- [reuses] crates/xtask/src/cell/install/tests.rs:693 - install_cut_short_leaves_every_object_made_so_far_to_be_removed	fn	21975..23675 | Uses clean_engine, stall, absent, Owned::remove and finish to test cleanup across creation boundaries and preservation of the original and cleanup failures.
- [extends] crates/xtask/src/cell/install/tests.rs:736 - install_passes_values_as_arguments_not_script_text	fn	23677..24519 | Updates the installer call to owned while retaining the independent argument, CA option and source-input assertions.
- [reuses] crates/xtask/src/cell/install/tests.rs:764 - install_pin_not_in_the_signed_index_stops_before_download	fn	24521..25354 | Uses script_cold_start, script_trust and stopped_after. The separate sizes test covers lookup, while this case checks the installer stops before downloading.
- [reuses] crates/xtask/src/cell/install/tests.rs:790 - install_runs_hash_check_before_dpkg	fn	25356..26411 | Uses script_until_download, measure_output, flip_first_digit and stopped_after. The adjacent size case changes a different measurement component.
- [extends] crates/xtask/src/cell/install/tests.rs:819 - install_right_hash_wrong_size_stops_before_dpkg	fn	26413..27399 | Uses the owned fixture and retains the signed-size mutation, exact SizeMismatch and refusal before dpkg.
- [extends] crates/xtask/src/cell/install/tests.rs:850 - install_removes_the_trust_data_with_the_sources	fn	27401..29453 | Uses BUILDER and owned while retaining the exact removal, hidden-list, staged-file and source-check arguments.
- [reuses] crates/xtask/src/cell/install/tests.rs:908 - install_trust_data_left_behind_stops_before_dpkg	fn	29455..30193 | Uses the staging script and stopped_after to check the first removal. The later trust-data case checks restoration after installation.
- [reuses] crates/xtask/src/cell/install/tests.rs:929 - install_listing_not_utf8_or_with_error_output_is_refused	fn	30195..30947 | Uses install_stops_at for both listing steps and both failure kinds, preserving the invalid UTF-8 line number and first stderr line.
- [reuses] crates/xtask/src/cell/install/tests.rs:951 - install_listings_that_differ_only_in_a_bad_byte_return_no_image	fn	30949..31805 | Reuses the shared install scripts and stopped_after. Unlike the individual listing refusals at line 879, it supplies both malformed listings through the complete success path to expose lossy equality.
- [new] crates/xtask/src/cell/install/tests.rs:953 install_listings_that_differ_only_in_a_bad_byte_return_no_image spoilt	closure	31100..31189 | Compared the fixed invalid-byte fixture at line 880 and runtime/tests.rs:206 ok. This local generator uses ok and varies only the offending byte to construct the paired regression inputs.
- [extends] crates/xtask/src/cell/install/tests.rs:972 - install_unreadable_installed_listing_reports_its_step_and_line	fn	31807..32514 | Moves the malformed installed-table answer to the postcommit check and preserves the exact step, line and unused-script assertions.
- [extends] crates/xtask/src/cell/install/tests.rs:995 - install_without_platform_pin_reports_missing_arch	fn	32516..33053 | Adapts the missing-platform test to owned and retains the exact MissingArch result before any engine step.
- [reuses] crates/xtask/src/cell/install/tests.rs:1077 - install_download_diagnostics_on_either_stream_are_refused_whatever_the_exit	fn	34669..35830 | Uses script_until_download_with with the original clean base and the supplied diagnostic, then stopped_after. The archive property separately checks diagnostic recognition.
- [extends] crates/xtask/src/cell/install/tests.rs:1113 - install_download_is_capped_at_the_largest_signed_size	fn	35832..36775 | Uses the shared BUILDER ID and owned setup, retaining the independently computed largest signed size and download-script checks.
- [extends] crates/xtask/src/cell/install/tests.rs:1143 - install_stages_the_downloads_and_installs_exactly_the_measured_files	fn	36777..38093 | Adapts all expected execution targets to BUILDER and retains the exact stage, measurement and dpkg file-list assertions.
- [reuses] crates/xtask/src/cell/install/tests.rs:1190 - install_download_holding_a_link_is_refused_before_measuring	fn	38095..38792 | Uses script_until_download_with with clean base and download answers, then supplies the linked staging result and retains the exact NotRegular, stopping-point and script-consumption checks.
- [extends] crates/xtask/src/cell/install/tests.rs:1212 - install_trust_data_back_before_the_commit_stops_it	fn	38794..39489 | Uses the owned installer and existing staging script to retain the post-install LeftBehind refusal and no-commit assertion.
- [extends] crates/xtask/src/cell/install/tests.rs:1232 - install_hidden_staged_file_is_measured_and_refused	fn	39491..40230 | Adapts the owned setup while retaining the unexpected hidden measurement and no-dpkg assertion.
- [extends] crates/xtask/src/cell/install/tests.rs:1288 - install_source_present_after_removal_stops_before_dpkg	fn	41370..42012 | Uses owned and the shared staging script while preserving the exact OtherSources result and refusal before installation.
- [extends] crates/xtask/src/cell/install/tests.rs:1306 - install_source_restored_by_a_package_stops_the_commit	fn	42014..42764 | Retains both restored source names, the no-commit assertion and strict script consumption through the new ownership path.
- [reuses] crates/xtask/src/cell/install/tests.rs:1338 - install_package_configuration_that_moves_or_weakens_apt_stops_the_commit	fn	43159..44207 | Uses script_until_config_after_install, key_of and stopped_after for each prohibited setting, retaining the no-commit and exhausted-script assertions.
- [extends] crates/xtask/src/cell/install/tests.rs:1362 - install_checks_the_configuration_again_before_the_last_source_check	fn	44209..44838 | Changes the expected execution target to BUILDER and retains the check between dpkg and the final source listing.
- [extends] crates/xtask/src/cell/install/tests.rs:1379 - install_unreadable_configuration_after_the_install_names_that_step	fn	44840..45466 | Uses owned and script_until_config_after_install, retaining the post-install step and line refusal independently of archive preparation's earlier dump.
- [extends] crates/xtask/src/cell/tests.rs:104 - failures_with	fn	3050..4185 | Extends Part A's shared hostile-text fixture with NotStopped. Both existing display tests consequently cover the builder-state diagnostic.
