<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell, part one: package list, owned objects and deadlines

Class S. The first of two changes that build the installer half of
[#269](https://github.com/ironafs/ironafs/issues/269) from the
[test cell specification](../specs/test-cell.md). Pull request: [#465](https://github.com/ironafs/ironafs/pull/465).
The second is the installer, with a record of its own.

- Base: `fa028778290f6237bcf5ec1dbc40f60248727ab6`.
- Head reviewed: `6e0ef8cc4110f60a523e1c17dca97a3e3f200835`.
- Squash tree: `98c3d02e5782c0c02ef20ae74382d230cc8d3006`.

`claude-code:claude-opus-5-6` wrote the code, the tests and this record.
The verdict lines of the consistency pass are `codex:gpt-6.3-astra`'s. The
specification's own authors are in
[its record](2026-12-22-269-test-cell-design.md). GLM, Gemini and GPT wrote
none of the code.

## What changes

- `pins.txt` holds the full package list: 96 lines, 49 packages for each
  architecture, two of them shared.
- `owned.rs`: a run's random id, the names and labels made from it, and
  clean-up by engine id (§6). Only tests call it until the installer and
  `cell smoke` do.
- Every engine call has a deadline kept on the host, and clean-up has its
  own limit (§4, "Time limits").
- Engine and package text in a failure is escaped and bounded.
- **`cell pin` accepts Docker only.** It refuses the six variables of §3,
  check 4. This ends its documented Podman use. The owner was told.

## Cases of the specification

The ids are those of §10 of the specification. Every test named here exists
at the head, under `crates/xtask/src/cell/`.

| Case | Tests | How far |
|---|---|---|
| R11 | `runtime/tests.rs`: `check_engine_names_every_variable_set`; `tests.rs`: `dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine` | `cell pin`; `cell smoke` does not exist yet |
| R23 | `owned/tests.rs`: `remove_keeps_and_reports_our_name_under_another_label`, `commit_refuses_an_image_without_this_runs_label_or_under_another_id` | Whole case |
| R24 | `runtime/tests.rs`: `collect_hanging_engine_is_ended_at_the_deadline`, `collect_stops_waiting_for_a_process_that_keeps_the_output_open`, `collect_waits_no_further_for_an_open_pipe_once_its_time_is_over`, `engine_run_starts_no_step_once_its_time_is_over`; `state/tests.rs`: `teardown_gives_each_removal_its_own_share_of_the_clean_up_limit`; `owned/tests.rs`: `remove_reports_every_failure_and_still_tries_the_rest` | Real processes, no real engine |
| R25 | `owned/tests.rs`: `commit_whose_image_inspection_fails_keeps_the_id_for_the_removal`, `remove_finds_an_object_without_an_id_by_its_name_and_label`, `remove_reports_an_image_whose_commit_was_cut_short`; `tests.rs`: `finish_reports_both_failures` | The pieces only; the installer joins them |
| R34 | `owned/tests.rs`: `remove_reports_every_failure_and_still_tries_the_rest`, `remove_takes_the_engines_words_for_a_missing_image_for_an_image_only`, `remove_is_not_confirmed_by_words_about_another_image_or_before_another_error` | Clean-up fails and lists each failure; making that the run's result is `cell smoke`'s part |

**Not covered here:** R15 to R21, whose data this change carries and whose
checks are the installer's; R1 to R10, R12 to R14, R22, R26 to R33 and P1,
which need the machine check, the lock, `cell smoke` and its services.

## Evidence

- EXECUTED, 2026-12-22, by the controller: `cargo xtask check`, exit 0 each
  time, on the installer's heads, which contain this change.

  | Installer head | Contains | Tests passed | Skipped |
  |---|---|---|---|
  | `1e053179` | `99705b40` | 2454 | 1 |
  | `859dce5f` | `cb697015` | 2461 | 1 |
  | `c6447382` | `fef42f57` | 2463, one reported as leaky | 1 |
  | `5b04630d` | `6e0ef8cc` | 2463 | 1 |

  The leaky test is
  `os::inventory::tests::reference_title_cannot_hide_the_end_of_the_section`,
  which this change does not touch. The full check was not run on
  `6e0ef8cc` alone. Clippy was also clean for Linux and Windows on the last
  production change.
- EXECUTED, 2026-12-22: `pins.txt` has SHA-256
  `67efd2912e70f97aff94cf491e421f96d66e62aa6af549253950f06cda2a392b`.
- CI: the hosted checks run on the pull request; its merge waits for them.
- EXECUTED, 2026-12-22: `cargo xtask cell pin`, built from `6e0ef8cc`, ran
  once with Docker 29.1.3 on a temporary Ubuntu 24.04 machine (amd64, with
  arm64 emulated) that was deleted afterwards. It exited 0 and left no
  container behind. Its output equals the committed `pins.txt` byte for byte. It
  makes every `package` line anew from the signed snapshot index; the base
  image, snapshot and certificate lines are its input.
- EXECUTED, 2026-12-22: the check §8 asks of a non-author family when pins
  change, "Signed index check" below. All 96 package lines match.
- **No other command was run on a container engine.** Tests use a scripted
  engine, and for the deadlines ordinary child processes.

MISSING, each meant to fail closed:

- the engine's words about an object id already removed. The code accepts
  only an answer that ends by naming that id;
- what an engine does when its client is killed during a create or a commit;
- `--platform` together with `--pull=never`;
- the package listing's error output through `exec`;
- the deadlines on a real engine.

**For later:** when `cell smoke` lands, a run's limit and its clean-up's
together must stay under the 30 minutes its containers sleep. `cell pin`'s
one-hour limit is not affected: its builders do not end by themselves.

## Reviews

B, M and m are blockers, majors and minors. Each seat read a pinned clone
and changed nothing. Quota headroom was not reported. GLM's label is off for
code reviews at this pin, and stays on for its other seats
([workflow](../workflow.md) §2).

| Round | Seat | Served model, effort, route | Read | Verdict for this change (B/M/m) |
|---|---|---|---|---|
| 1 | First review | `glm:glm-5.3`, high, GLM lane | `fa028778..99705b40` | PASS 0/0/3 |
| 1 | Security | `gemini:gemini-4-neon-high`, high, Antigravity CLI | `fa028778..99705b40` | One FAIL 0/2/2 for both changes; 0/0/1 here (uncalibrated on IronAFS) |
| 2 | Fix round 1 | `glm:glm-5.3`, high, GLM lane | `99705b40..cb697015` | PASS 0/0/0 (uncalibrated on IronAFS) |
| 2 | Fix round 1 | `gemini:gemini-4-neon-high`, high, Antigravity CLI | same | PASS 0/0/1 (uncalibrated on IronAFS) |
| 2 | Fix round 1, consistency | `codex:gpt-6.3-astra`, xhigh, codex CLI | same | FAIL 0/1/2 (uncalibrated on IronAFS) |
| 3 | Fix round 2 | `gemini:gemini-4-neon-high`, high, Antigravity CLI | `cb697015..fef42f57` | PASS 0/0/0 (uncalibrated on IronAFS) |
| 3 | Fix round 2, consistency | `codex:gpt-6.3-astra`, xhigh, codex CLI | same | PASS 0/0/1 (uncalibrated on IronAFS) |
| 4 | Fix round 3, W4 only | `codex:gpt-6.3-astra`, xhigh, codex CLI | `fef42f57..6e0ef8cc` | PASS 0/0/0 (uncalibrated on IronAFS) |
| Signed index | Package list and its comment only, below | `codex:gpt-6.3-astra`, xhigh, codex CLI | `pins.txt` at `8d2ce6cf`, the same bytes as at `6e0ef8cc` | PASS 0/0/0 (uncalibrated on IronAFS) |
| Whole change | Fresh session, below | `glm:glm-5.3`, high, GLM lane | `fa028778..6e0ef8cc` | PASS 0/0/2 |

### Findings

Origin is pre-existing unless the row says otherwise. G is the first review,
S the security seat, W the consistency seat after fix round 1. The numbers
of G and S run across both changes; those not listed are in the installer's
record.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| S4 | Minor | Other | A failed step printed the engine's text unescaped, and bounded in lines, not bytes | Fixed in round 1: `EngineText` escapes every character that is not plain and cuts each line at 4096 bytes, saying so. The stored text is not bounded, only its display |
| G1 | Minor | Contract | After an image was removed, only the words measured for a container counted as "gone", so a clean run could fail | Fixed in round 1, then narrowed by W1 |
| G2 | Minor | Consistency between parts | An object already gone fails `Owned`'s clean-up, while `cell pin`'s counts it as removed | Recorded. It fails closed, and cannot happen on a single-use machine |
| G3 | Minor | Contract | No limit ties a run to the 30 minutes its containers sleep | Recorded for `cell smoke` (#269), see "For later" |
| W1, also found by the security seat | Major; minor for the security seat. From fix round 1 | Correctness | "No such image" anywhere in the error output confirmed a removal, even when it named another image | Fixed in round 2: the output must end by naming the image asked for |
| W2 | Minor, from fix round 1 | Other | The test of a step's last 20 lines lost its case with a final newline | Fixed in round 2: both forms |
| W3 | Minor, from fix round 1 | Consistency between parts | A test repeats the 12 bidirectional controls that a test of `ironafs-config` lists | Accepted as a departure by the seat. Sharing them would tie three fuzz roots to more test-support source, or need a new Cargo dependency, for 12 fixed characters |
| W4 | Minor, from fix round 2 | Consistency between parts | Three removal tests repeated one set-up | Fixed at `6e0ef8cc` in round 3; tests only |

Evidence for the fixes: the security seat named the tests for S4 and judged
by reading that they fail without the fix; the first review did so for G1. For W1 the author
reported four refusal cases red on the old code. The author's red and green
output was not kept, so the red runs are MISSING from this record.

### Convergence note

| Seat | Round 1 | Round 2 | Round 3 | Round 4 |
|---|---|---|---|---|
| First review | 0/0/3 | 0/0/0 | not needed | not needed |
| Security | 0/0/1 | 0/0/1 | 0/0/0 | not needed |
| Consistency, after the reviews began | — | 0/1/2 | 0/0/1 | 0/0/0 |

Fix round 3 changed one test file, 13 lines added and 9 removed, to fix W4.
It was made before the owner was asked, which
[workflow](../workflow.md) §3, step 7, does not allow; its verification
counts it as a round. The controller then asked for permission and
recommended it, since the change only shares a test set-up and its
verification passed. The owner answered on 2026-12-22: "269 PR 2: third fix
round allowed".

After review round 3 no confirmed correctness finding is open. G3 is the one
contract finding carried forward, to `cell smoke`. Review round 3's one finding came
from fix round 2; round 4 found nothing. The kinds narrowed to a repeated test set-up.

### Signed index check

A fresh `gpt-6.3-astra` session wrote its own checker and ran it without
network access. The controller had downloaded `InRelease` and both
`Packages.xz` files of snapshot `20261120T023438Z`, and Debian's archive keys
from `ftp-master.debian.org`, over HTTPS.

- Signatures: three, all good, by the bookworm and trixie archive signing keys
  and the trixie stable release key. The primary fingerprints end
  `B7C5D7D6350947F8`, `225629DF75B188BD` and `762F67A0B2C39DE4`.
- The verified release text has the pinned `snapshot-release` digest once one
  final newline, which `gpgv` writes and the pinned form does not have, is
  removed.
- Both index files have the size and SHA-256 that text gives.
- 96 of 96 package lines match on version, architecture, SHA-256 and file
  name, the two shared ones in both indexes. The `ca-package` line matches
  too.
- Against the base, 82 package lines are added, none is removed or changed, and
  no other line but the comment differs.
- The comment: the counts, the exact versions and the pinning are true. The
  index cannot show that the list is the full closure. That rests on the
  `cell pin` run above.
- The checker reported a changed hash, a changed version and a changed file
  name, each planted in a copy.

Limits: no independent source for the keys was used, and no package file was
downloaded.

### Whole-change read

Two fix rounds were completed, so a fresh `glm:glm-5.3` session (high, 114
turns) read the whole change ([workflow](../workflow.md) §3, step 8).

- Target base `fa028778290f6237bcf5ec1dbc40f60248727ab6`, head
  `6e0ef8cc4110f60a523e1c17dca97a3e3f200835`, squash tree
  `98c3d02e5782c0c02ef20ae74382d230cc8d3006`.
- Read: the entire diff. In full: `cell.rs`, `cell/owned.rs`,
  `cell/runtime.rs`, `cell/state.rs`, the tests of the first three,
  `pins-short.txt` and the specification. In part: the other changed files,
  the bring-up evidence, `testing.md`, `workflow.md` and the coding
  standards.
- Verdict: PASS, two minors, both pre-existing:
  1. Contract: no claims file ties the R ids to tests, as testing.md §5.2.8
     asks. Recorded. The check that reads such files is #451, which is open;
     until then the table above names the tests.
  2. Other: if one pipe thread panics while another still waits, the step
     ends as a missed deadline, not as a panic. Recorded: it fails closed,
     and the seat asked for no fix.

**Why the read still covers the final head.** Every commit after `6e0ef8cc`
changes only this record, which ADR 0002 allows without a new review. The code,
the tests, the package list and the target base are the bytes that were read.
The final squash tree differs from the one above by this file alone.

## Consistency pass

Commit: 6e0ef8cc4110f60a523e1c17dca97a3e3f200835

- **Writer:** `codex:gpt-6.3-astra`, xhigh, codex CLI, read-only (every
  verdict uncalibrated on IronAFS). The workflow's table names
  `gpt-6.2-sol` for this seat; the stronger pin ran.
- **Verifier:** `glm:glm-5.3`, high, GLM lane, read-only (uncalibrated on
  IronAFS). At `99705b40` and `1e053179` it judged the 205 verdicts of both
  changes: PASS, no finding. It reached its turn cap and finished in the
  same session. For this change it checked all 56 production verdicts and
  every `[new]` test verdict. It read five tests of `state/tests.rs` only as
  far as the helper they share, and found many of the compared sites by
  search without reading them in full. For the final heads, a fresh session of
  the same pin then checked all 166 verdicts of both changes that are on
  tests or that the fix rounds changed: PASS, one minor, two line numbers in
  the installer's list, see there.
- **Report:** `cargo xtask reuse-report` from `fa028778` to `6e0ef8cc`,
  floor 40, cap 5: 150 added or changed definitions, 34 of them with
  candidates cut by the cap. A verdict was carried to this head only where
  the definition's bytes are the same. Line numbers inside a reason are
  those of the commit it was written at.

### Corrections before the reviews

These rounds are part of the pass, not fix rounds. The first three heads
failed.

| Head | Verdict (B/M/m) | Findings |
|---|---|---|
| `d84299cc` | FAIL 0/8/9 | F1 to F17 |
| `e7c274d3` | FAIL 0/2/0 | F14 and F15 still held, in a narrower form |
| `a76a3783` | FAIL 0/2/1 | F14 and F15 fixed; their tests did not show it (A1, A2); one wording minor |
| `63d60c15` | PASS 0/0/1 | A3 |
| `99197369` | PASS 0/0/0 | — |

| Findings | Severity | Finding | Disposition |
|---|---|---|---|
| F3, F5, F6 | Major, major, minor | Removal, the clean-up loop and the "is it gone" question existed twice | Fixed: `Kind::removal`, `remove_each` and `look` are shared |
| F4 | Major | An image refused for its label or id could still be removed by that id | Fixed: the id is forgotten and the image is reported |
| F13 | Major | A limit of zero did not start as expired | Fixed |
| F14 | Major | A failed attempt to end the engine client was dropped | Contested by the controller: ending one's own child fails only if it has already ended. The seat withdrew its demand to wait for a client that was ended, and kept the rest: a refused signal can leave a live client that makes an object after clean-up looked. Fixed: a client not shown to have ended is reported beside the first failure |
| F15 | Major | An answer could be accepted after the deadline | Contested: a complete answer may be up to one short wait late. The seat accepted that for a complete answer, and showed that an incomplete one could start further waits. Fixed: once the time is over, no wait starts |
| F16, F17 | Major | Two tests could pass without what they protect: one took the variables from the code's own list, one let its child end by itself | Fixed |
| A1, A2 | Major | The tests of F14's and F15's fixes would pass on the old code | Fixed: `after_kill` and `next_wait` are tested directly. The second proves the wait's length, not that the loop calls it; the seat accepted that |
| A3 | Minor | Two places joined a failure with the clean-up's | Fixed: `Failure::and_teardown` |
| F1, F2, F7 to F12, and the wording about a client that has not ended | Minor | Repeated helpers, missing `#[track_caller]`, a loose assertion, unclear messages | Fixed |

The pass was refreshed for each fix round (W1 to W4 above), and its last
verdict, at `6e0ef8cc`, is PASS with nothing open.

### Rows without a label

The writer's words on the removed, manual, declaration and context rows.
Square brackets are this record's, where later work changed what a reason
says.

- manual, `crates/xtask/cell/pins.txt`: Compared the base pins, definition parser, Arch::ALL, REQUIRED and short fixture. All 158 non-package entries agree. The 96 distinct package rows comprise 47 architecture-specific rows each and two shared rows, giving 49 per architecture. The previous 14 package rows remain represented. I did not independently regenerate the signed archive closure.
- removed, `crates/xtask/src/cell/runtime.rs:19 - ENGINE_VARIABLE`: Compared ENGINE_VARIABLES and check_engine. The previous override name remains covered as a refused variable. Selection through it is deliberately retired.
- removed, `crates/xtask/src/cell/runtime.rs:36 - Engine`: Compared ENGINE, check_engine and EngineRun::command. Docker execution remains covered. Podman selection is deliberately removed under section 3 check 4.
- context, `crates/xtask/src/cell/runtime.rs:64 - Step`: Compared the former Step and current EngineRun, FakeRun and collector. The fields and stream-cap contract remain. F14 concerns termination failure in the implementation. [F14 is fixed since: `after_kill`.]
- removed, `crates/xtask/src/cell/runtime.rs:93 impl(Engine) choose`: Compared check_engine, host_engine and the new selection tests. Engine availability and refusal remain covered. Preference, fallback and override selection are intentionally replaced by Docker-only admission.
- declaration, `crates/xtask/src/cell/runtime.rs:102 Run allow`: Compared EngineRun::allow, FakeRun::allow, SharedRun::allow and remove_each. All implementations support the replacement allowance contract, with deterministic recording in the fake.
- removed, `crates/xtask/src/cell/runtime.rs:120 impl(Engine) program`: Compared ENGINE and EngineRun::command. Docker program spelling and invocation remain covered by engine_command_sets_empty_docker_config. The alternative program is retired.
- removed, `crates/xtask/src/cell/runtime.rs:233 collect end`: Compared the previous overflow termination closure with read_capped, within_limit, finished and collect. Overflow refusal and attempted termination remain covered. F14 leaves unsuccessful termination of a live child unresolved. [F14 is fixed since: `after_kill`.]
- removed, `crates/xtask/src/cell/runtime.rs:250 collect read`: Compared finished::read, both output workers, channel disconnection handling and within_limit. Both stream caps, read failures and worker failure reporting remain covered without joining a blocked pipe worker.
- removed, `crates/xtask/src/cell/runtime/tests.rs:275 - engine_absent_reports_not_found`: Covered by check_engine_docker_absent_reports_not_found, including an available alternative that cannot satisfy Docker availability.
- removed, `crates/xtask/src/cell/runtime/tests.rs:283 - engine_default_prefers_docker_then_podman`: Docker availability is covered by check_engine_docker_absent_reports_not_found and the command test. The former fallback is intentionally retired and explicitly rejected.
- removed, `crates/xtask/src/cell/runtime/tests.rs:292 - engine_override_podman_is_chosen_even_if_docker_on_path`: Override selection is intentionally retired. check_engine_names_every_variable_set and dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine cover refusal before lookup.
- removed, `crates/xtask/src/cell/runtime/tests.rs:300 - engine_override_absent_from_path_reports_not_found`: The old override-specific lookup is intentionally retired. Override refusal and missing Docker are independently covered by the new admission tests.
- removed, `crates/xtask/src/cell/runtime/tests.rs:310 - engine_override_unknown_value_reports_not_found`: Unknown values remain refused through presence-based admission. The independent variable-list test and dispatch refusal test cover the replacement contract without reading or reporting a value.
- removed, `crates/xtask/src/cell/runtime/tests.rs:374 - require_success_public_step_keeps_last_20_lines`: Replaced by `require_success_public_step_keeps_last_20_lines_and_says_so`. The writer found one case lost (W2), and after fix round 2 the 20 and 25 line cases with and without a final newline.
- removed, `crates/xtask/src/cell/state/tests.rs:34 - args`: Fully covered by runtime/tests::args. All six former state callers now pass run.steps and the ownership test passes its cleanup slice.
- manual, `crates/xtask/tests/fixtures/cell/pins-short.txt`: Compared the base pin file, current full pins, fixture package indexes, print-URIs inputs and installed-package fixture. The 172 non-comment entries preserve the previous short data, including seven required packages per architecture. The new definition test protects the subset relationship.

### Verdicts

- [new] crates/xtask/src/cell.rs:60 - TEXT_LIMIT	const	1559..1590 | Compared configuration MAX_LINE_BYTES and MAX_DEFINITIONS, session MAX_PENDING, INPUT_CAP, FRAGMENT, SERVER_TEXT_MAX and runtime OUTPUT_LIMIT. None specifies the diagnostic input prefix retained for display.
- [new] crates/xtask/src/cell.rs:63 - LISTED	const	1645..1670 | Compared runtime DETAIL_LINES, configuration UNKNOWN_REPORTED_MAX and workflow MAX_DEPTH. The first violations listed and the last stderr lines retained are independent policies.
- [new] crates/xtask/src/cell.rs:67 - is_plain	fn	1808..1909 | Compared configuration is_token, is_bare, is_bidi_control and check_lines, rust_source whitespace predicates, inventory printable_ascii and event escape. None implements this Unicode display predicate with literal quotes and backslashes.
- [new] crates/xtask/src/cell.rs:74 - EngineText	struct	2112..2143 | Compared events ServerText, configuration EscapedPath and VFS Name. Cell diagnostics need a borrowed readable prefix with a cut notice. ServerText discards the supplied text and the other wrappers quote bytes or path segments.
- [departure] crates/xtask/src/cell.rs:77 impl(fmt,::,Display,for,EngineText,<,'_,>) fmt	fn	2188..2753 | Digest and Name format hexadecimal or escaped bytes. Configuration write_quoted, event push_escaped and bans path escaping also change punctuation or non-ASCII text. This formatter uses is_plain and escape_debug after floor_char_boundary to preserve readable diagnostics and report the retained byte count.
- [extends] crates/xtask/src/cell.rs:97 - Failure	enum	2902..6943 | Extends the existing cell failure vocabulary for engine selection, deadlines and ownership. The scheduler's Failure describes simulation failures.
- [extends] crates/xtask/src/cell.rs:200 impl(Failure) and_teardown	fn	7336..7506 | Extracts finish's existing ordered AndTeardown construction into Failure for both callers. Unreachable::and combines omission policies and the ranked boxed helpers only allocate values.
- [extends] crates/xtask/src/cell.rs:214 impl(fmt,::,Display,for,Failure) fmt	fn	7546..13823 | Extends the existing Failure formatter with EngineText at the display boundary, retaining the nested error formatters, step line boundaries and write_each. Limits displayed install violations while reporting the total and remainder.
- [extends] crates/xtask/src/cell.rs:355 - write_each	fn	13884..14071 | Extracts the existing indented failure-list rendering for both Teardown and CleanUp.
- [reuses] crates/xtask/src/cell.rs:363 - finish	fn	14169..14495 | Calls Failure::and_teardown for the double failure and preserves the other three outcomes. The ranked document, digest and test finish methods finalize unrelated values.
- [extends] crates/xtask/src/cell.rs:377 - run	fn	14675..14952 | Extends the cell entry point with injected engine admission while retaining metadata::load and dispatch. The ranked xtask entry points serve other commands.
- [reuses] crates/xtask/src/cell.rs:379 run engine	closure	14815..14900 | Supplies host_engine with variable-presence checks and check::in_path for deferred admission.
- [new] crates/xtask/src/cell.rs:409 - PIN_LIMIT	const	15862..15914 | Compared CLEAN_UP_LIMIT and the smoke timing requirements. Emulated pin resolution has a distinct execution allowance.
- [extends] crates/xtask/src/cell.rs:418 - host_engine	fn	16181..16439 | Extends the existing host factory with check_engine before constructing EngineRun with PIN_LIMIT.
- [extends] crates/xtask/src/cell/archive/tests.rs:189 - fixture_definition	fn	7148..7358 | Extends the existing fixture constructor to parse short_pins and replace the snapshot release. committed_definition continues to load the full production pins.
- [reuses] crates/xtask/src/cell/definition/tests.rs:217 - committed_pins_hold_the_closure_of_each_architecture	fn	6197..6641 | Uses committed_definition, Arch::ALL and lines_of to check expanded package counts and the shared raw package rows.
- [new] crates/xtask/src/cell/definition/tests.rs:230 - short_pins_are_the_committed_pins_with_fewer_packages	fn	6643..7372 | Compared the committed closure test, fixture_definition and the XDR rejection parser. This checks equality of non-package entries and inclusion of the short package set.
- [new] crates/xtask/src/cell/definition/tests.rs:231 short_pins_are_the_committed_pins_with_fewer_packages entries	closure	6716..6998 | Compared lines_of, fuzz::seed_list::entries and bans::root_with::entries. The comparison needs complete non-comment entries partitioned by package status.
- [extends] crates/xtask/src/cell/definition/tests.rs:250 - parse_missing_arm64_pin_reports_missing_arch	fn	7374..7792 | Retains the missing-architecture assertion and uses short_pins with without_lines to remove exactly one platform and seven packages.
- [new] crates/xtask/src/cell/owned.rs:28 - LABEL	const	919..962 | Compared both XDR LABEL constants and the existing cell naming code. This is the engine ownership label key.
- [new] crates/xtask/src/cell/owned.rs:32 - RunId	struct	997..1076 | Compared RunDir's process-derived ID and definition::Digest. Ownership needs a distinct 128-bit random identity.
- [departure] crates/xtask/src/cell/owned.rs:40 impl(RunId) random	fn	1243..1479 | Unlike the platform-restricted OS random interface and seeded test sources, this xtask operation reads the host random device through std and maps failure with Failure::io. No production caller yet.
- [new] crates/xtask/src/cell/owned.rs:48 impl(RunId) draw	fn	1531..1688 | Compared test-support Source::draw and Digest parsing. This accepts a Read source and requires exactly sixteen bytes for a run ID.
- [departure] crates/xtask/src/cell/owned.rs:57 impl(fmt,::,Display,for,RunId) fmt	fn	1763..1901 | Digest::Debug adds a wrapper and Digest::Display formats a 32-byte digest. Run names and labels require exactly 32 lowercase digits from sixteen bytes, including leading zeroes.
- [departure] crates/xtask/src/cell/owned.rs:64 - Object	struct	1945..2197 | state::Object persists named records. Interrupted creation requires optional name and ID fields in memory, including an unnamed image. The manifest Object represents JSON members.
- [departure] crates/xtask/src/cell/owned.rs:75 - Owned	struct	2261..2350 | State stores recoverable disk records. The smoke ownership contract needs an in-memory run ID and attempted creations, sharing state::Kind and remove_each.
- [new] crates/xtask/src/cell/owned.rs:81 impl(Owned) new	fn	2369..2501 | Compared State construction and the ranked Builder, Split, Script, Property and Obstructing constructors. None initializes an ownership record for a supplied RunId. No production caller yet.
- [departure] crates/xtask/src/cell/owned.rs:96 impl(Owned) container	fn	2848..3580 | archive::prepare starts a platform-specific pin builder. This constructor needs labelled, non-pulling, lifetime-limited role containers and calls create for recording. PinRun::container is a test accessor. No production caller yet.
- [reuses] crates/xtask/src/cell/owned.rs:128 impl(Owned) network	fn	3752..4110 | Uses name, label, Step::new and create for the internal network, sharing attempted-creation recording with container and commit. No production caller yet.
- [departure] crates/xtask/src/cell/owned.rs:145 impl(Owned) commit	fn	4506..5336 | install::install commits a named builder image. This operation requires an untagged labelled image, the commit's own ID and inspection before use. Rejected evidence clears the ID. No production caller yet.
- [reuses] crates/xtask/src/cell/owned.rs:173 impl(Owned) remove	fn	5505..5978 | Calls state::remove_each with remove_one and collects its ordered failures into CleanUp. Persistent retry-state handling remains in teardown. No production caller yet.
- [reuses] crates/xtask/src/cell/owned.rs:192 impl(Owned) remove_one	fn	6117..6820 | Uses Kind::removal, run_step and the shared look for confirmation, passing the recorded kind and resolved ID. The confirmation defect is in look, A1.
- [reuses] crates/xtask/src/cell/owned.rs:211 impl(Owned) find	fn	6963..7439 | Uses look for the name probe and labelled for ownership validation. Catalogue, scenario and fixture find methods perform unrelated in-memory lookups.
- [reuses] crates/xtask/src/cell/owned.rs:229 impl(Owned) labelled	fn	7717..8612 | Uses crate::json::parse, Value accessors and engine_id to validate inspect output. Network and configuration label locations are handled together.
- [new] crates/xtask/src/cell/owned.rs:230 impl(Owned)::labelled unexpected	closure	7819..7927 | Compared metadata's parse_source_roots and parse_workspace closures and repository::read_blobs. This maps malformed inspection data to the cell step and line one.
- [departure] crates/xtask/src/cell/owned.rs:255 impl(Owned) create	fn	8783..9442 | RunDir::create and wipe::Session::create handle filesystem creation. Object creation must record intent before running the engine and save only a validated returned ID.
- [new] crates/xtask/src/cell/owned.rs:280 impl(Owned) name	fn	9448..9547 | Compared pin::pin, install image naming, DiskOp::name and StorePath::name. Role names require the random run ID and cell prefix.
- [new] crates/xtask/src/cell/owned.rs:284 impl(Owned) label	fn	9553..9629 | Compared Scope::label, simulator decision rendering and the configuration label helper. This builds the ownership key and run ID for engine creation steps.
- [reuses] crates/xtask/src/cell/owned.rs:291 - engine_id	fn	9745..10000 | Reuses Digest::parse_hex for the exact lowercase 64-digit check after applying the appropriate image-prefix rule.
- [departure] crates/xtask/src/cell/owned.rs:309 - look	fn	10482..11106 | state::image_absent accepts markers anywhere. Post-removal confirmation requires the requested ID at the appropriate message ending. Both lookup callers retain require_success for other failures.
- [extends] crates/xtask/src/cell/owned.rs:312 look says	closure	10686..10749 | Extracts look’s existing trimmed no-such-object suffix check and applies it to both image wordings as well.
- [new] crates/xtask/src/cell/owned/tests.rs:13 - RUN	const	438..511 | Compared reuse_report::score::RUN and the process-derived run-directory fixtures. This is the independently expected 32-digit test run ID.
- [new] crates/xtask/src/cell/owned/tests.rs:16 - BUILDER	const	556..669 | Compared archive/tests::BUILDER. The ownership fixture needs a full engine container ID where the archive fixture uses a builder name.
- [new] crates/xtask/src/cell/owned/tests.rs:18 - NETWORK	const	670..759 | Compared archive/tests::UNKNOWN and sim/model/cell::NETWORK. The identical sentinel digits have unrelated meanings. This fixture needs a distinct valid network ID.
- [new] crates/xtask/src/cell/owned/tests.rs:19 - CHECK	const	760..871 | Compared archive builder fixtures and the abi, bans, deps and fuzz CHECK constants. This identifies the second container independently of its builder.
- [new] crates/xtask/src/cell/owned/tests.rs:21 - IMAGE	const	872..990 | Compared state test BASE and the container ID fixtures. The committed image answer requires an untagged sha256-prefixed ID.
- [reuses] crates/xtask/src/cell/owned/tests.rs:25 - owned	fn	1047..1124 | Calls Owned::new with a deterministic RunId for the ownership tests. The ranked schema and XDR owned helpers perform unrelated conversions.
- [reuses] crates/xtask/src/cell/owned/tests.rs:30 - created	fn	1184..1272 | Uses runtime/tests::ok to return an engine-style ID line for scripted creation and inspection answers.
- [new] crates/xtask/src/cell/owned/tests.rs:35 - name	fn	1329..1403 | Compared Owned::name, the cell-name test helper and regression_test_name. An independent expected-name builder checks the external spelling across the ownership tests.
- [reuses] crates/xtask/src/cell/owned/tests.rs:40 - config_json	fn	1480..1680 | Uses ok to build the shared Config.Labels representation consumed by image and container inspection scenarios.
- [reuses] crates/xtask/src/cell/owned/tests.rs:48 - no_such_object	fn	1737..1848 | Uses runtime/tests::failed to construct one absence diagnostic for absent and interrupted-creation tests.
- [reuses] crates/xtask/src/cell/owned/tests.rs:53 - absent	fn	1927..2044 | Takes the requested target from the inspection step and delegates the answer to no_such_object.
- [reuses] crates/xtask/src/cell/owned/tests.rs:61 - four_made	fn	2205..3064 | Uses FakeRun::strict, created, config_json, absent and the actual Owned creation methods to arrange the shared four-object scenario.
- [reuses] crates/xtask/src/cell/owned/tests.rs:86 - four_made_and_removable	fn	3168..3394 | Calls four_made and FakeRun::script_ok to centralise successful removal scripting for all three callers. The failure script at :347 remains separate.
- [reuses] crates/xtask/src/cell/owned/tests.rs:94 - run_id_is_128_bits_of_its_source	fn	3396..3724 | Exercises RunId::draw and Display against a fixed byte sequence and checks the exact UnexpectedEof failure for a short source.
- [new] crates/xtask/src/cell/owned/tests.rs:108 - random_run_ids_differ_and_need_the_system_source	fn	3726..3971 | Compared the deterministic draw test and OS random-source tests. This checks the host-backed constructor and its unavailable-source failure.
- [reuses] crates/xtask/src/cell/owned/tests.rs:117 - created_objects_carry_the_run_id_and_are_never_pulled	fn	3973..4963 | Uses four_made, name, FakeRun::step and os to assert labels, names, pull policy and creation arguments independently.
- [reuses] crates/xtask/src/cell/owned/tests.rs:160 - creation_answers_other_than_one_id_are_refused	fn	4965..5885 | Uses FakeRun::strict, created and owned to exercise malformed creation output and the distinct container and image ID rules.
- [reuses] crates/xtask/src/cell/owned/tests.rs:195 - commit_refuses_an_image_without_this_runs_label_or_under_another_id	fn	5887..6837 | Uses config_json, owned and FakeRun::removals to check refusal and subsequent ImageLost cleanup without removing an unproven image.
- [reuses] crates/xtask/src/cell/owned/tests.rs:222 - commit_whose_image_inspection_fails_keeps_the_id_for_the_removal	fn	6839..7804 | Uses created, FakeRun::stall, failed, absent and the same Owned instance through cleanup to distinguish inspection failure from rejected ownership.
- [reuses] crates/xtask/src/cell/owned/tests.rs:251 - remove_takes_each_object_by_its_id_and_asks_for_it_again	fn	7806..8438 | Uses four_made_and_removable while retaining exact removal and inspection order, arguments and unused-script assertions.
- [reuses] crates/xtask/src/cell/owned/tests.rs:256 remove_takes_each_object_by_its_id_and_asks_for_it_again look	closure	7986..8040 | Uses runtime/tests::os to construct the expected inspection arguments for each removed ID.
- [reuses] crates/xtask/src/cell/owned/tests.rs:274 - remove_takes_the_engines_words_for_a_missing_image_for_an_image_only	fn	8440..9177 | Uses four_made_and_removable and overrides the inspection responder, retaining all three expected non-image failures.
- [new] crates/xtask/src/cell/owned/tests.rs:275 remove_takes_the_engines_words_for_a_missing_image_for_an_image_only words	closure	8528..8700 | Compared owned/tests absent and no_such_object with runtime/tests no_such_image. The former supply object wording and the latter has no requested ID. This responder uses failed to supply image wording with the actual argument.
- [new] crates/xtask/src/cell/owned/tests.rs:282 remove_takes_the_engines_words_for_a_missing_image_for_an_image_only still_asked	closure	8807..8973 | Compared cell/tests step_failure and owned/tests remove_reports_every_failure_and_still_tries_the_rest. Neither constructs the expected inspection failure with each object's ID in its detail.
- [reuses] crates/xtask/src/cell/owned/tests.rs:301 - remove_when_the_look_for_the_image_says	fn	9353..9861 | Uses four_made_and_removable and no_such_object, preserving the final image ID and unused-script assertions for both acceptance and all four refusal cases.
- [reuses] crates/xtask/src/cell/owned/tests.rs:316 - remove_takes_either_engines_words_about_the_removed_image	fn	9863..10153 | Uses remove_when_the_look_for_the_image_says for both accepted image replies, complementing the kind restriction at :266.
- [reuses] crates/xtask/src/cell/owned/tests.rs:326 - remove_is_not_confirmed_by_words_about_another_image_or_before_another_error	fn	10155..10894 | Uses the same removal helper as :312 and checks the complete CleanUp and Step failure for each wrong ID or trailing error.
- [reuses] crates/xtask/src/cell/owned/tests.rs:347 - remove_reports_every_failure_and_still_tries_the_rest	fn	10896..11900 | Uses four_made, stall and scripted answers to check continued attempts, aggregate failure ordering and distinct allowances.
- [reuses] crates/xtask/src/cell/owned/tests.rs:376 - cut_short	fn	12026..12892 | Uses FakeRun::stall, owned, absent and name to arrange interrupted creation for the three recovery scenarios.
- [reuses] crates/xtask/src/cell/owned/tests.rs:403 - labelled	fn	12969..13237 | Delegates container representation to config_json and supplies the network's top-level Labels through ok.
- [reuses] crates/xtask/src/cell/owned/tests.rs:413 - remove_finds_an_object_without_an_id_by_its_name_and_label	fn	13239..13569 | Uses cut_short and labelled to establish matching-label recovery and removal by the recovered IDs.
- [reuses] crates/xtask/src/cell/owned/tests.rs:427 - remove_keeps_and_reports_our_name_under_another_label	fn	13571..13967 | Uses cut_short, labelled and the expected-name helper to verify both refusals and no removals.
- [reuses] crates/xtask/src/cell/owned/tests.rs:430 remove_keeps_and_reports_our_name_under_another_label kept	closure	13740..13788 | Constructs Failure::NotOwned from name(role) for both expectations. The seams kept closure serves unrelated token filtering.
- [reuses] crates/xtask/src/cell/owned/tests.rs:439 - remove_passes_a_creation_that_left_nothing	fn	13969..14205 | Uses cut_short, no_such_object and name to check benign absence without removal.
- [reuses] crates/xtask/src/cell/owned/tests.rs:447 - remove_reports_an_image_whose_commit_was_cut_short	fn	14207..14594 | Uses FakeRun::stall and owned to check ImageLost when the commit returned no usable ID and the image has no name.
- [extends] crates/xtask/src/cell/pin/tests.rs:100 - without_packages	fn	3455..3535 | Retains without_lines and changes its input to short_pins so fixture rendering uses the fixture package set.
- [extends] crates/xtask/src/cell/pin/tests.rs:732 - pin_output_is_sorted_and_stable	fn	23905..24264 | Keeps the two pin_once runs and reversed input. The byte-for-byte reference is now short_pins.
- [extends] crates/xtask/src/cell/pin/tests.rs:743 - pin_md5_rows_resolve_to_the_same_pins	fn	24266..24622 | Preserves the MD5 and mixed-row resolution checks against the package set represented by short_pins.
- [extends] crates/xtask/src/cell/pin/tests.rs:822 - render_keeps_every_other_line_and_places_packages_once	fn	27020..27352 | Retains the comment-preservation assertion with short_pins and fixture_definition as matching inputs.
- [extends] crates/xtask/src/cell/pin/tests.rs:835 - render_with_no_package_lines_appends_them	fn	27354..27559 | Keeps the package-append check using without_packages and the matching short_pins expectation.
- [extends] crates/xtask/src/cell/pin/tests.rs:883 - render_writes_every_line_it_keeps_with_a_newline_ending	fn	28709..29203 | Keeps CRLF normalization and unterminated-line equivalence while changing the expected fixture to short_pins.
- [extends] crates/xtask/src/cell/runtime.rs:22 - ENGINE	const	661..691 | Replaces Engine::program's selectable executable with the Docker program shared by admission and command construction.
- [extends] crates/xtask/src/cell/runtime.rs:27 - ENGINE_VARIABLES	const	908..1097 | Expands ENGINE_VARIABLE into the six presence-based refusals from specification section 3.
- [new] crates/xtask/src/cell/runtime.rs:38 - CLEAN_UP_LIMIT	const	1200..1267 | Compared PIN_LIMIT and specification section 4. Post-run removal needs an independent allowance.
- [new] crates/xtask/src/cell/runtime.rs:42 - clean_up_share	fn	1388..1583 | Compared the former teardown loop and PIN_LIMIT. Equal checked division reserves a share for each removal.
- [extends] crates/xtask/src/cell/runtime.rs:113 - check_engine	fn	3868..4311 | Replaces Engine::choose with variable refusal followed by Docker availability. archive::check_sources and Error::check_status have different inputs.
- [extends] crates/xtask/src/cell/runtime.rs:153 - EngineRun	struct	5076..5190 | Extends the engine runner with a replaceable Countdown while preserving its isolated configuration paths.
- [extends] crates/xtask/src/cell/runtime.rs:167 impl(EngineRun) new	fn	5473..6053 | Extends the existing directory and empty-file initialization with Countdown::new. The ranked constructors provide no engine setup.
- [extends] crates/xtask/src/cell/runtime.rs:184 impl(EngineRun) command	fn	6133..6449 | Retains command isolation and adopts ENGINE. metadata::command and pure::Cargo::command construct different process environments.
- [extends] crates/xtask/src/cell/runtime.rs:196 impl(Run,for,EngineRun) run	fn	6482..7278 | Extends the real Run implementation with pre-launch expiry and timed collection. FakeRun scripts results and SharedRun delegates through the same contract.
- [reuses] crates/xtask/src/cell/runtime.rs:220 impl(Run,for,EngineRun) allow	fn	7284..7376 | Replaces the prior allowance through Countdown::new, also used by EngineRun::new.
- [new] crates/xtask/src/cell/runtime.rs:228 - Countdown	struct	7496..7663 | Compared the simulator supervisor and test-support clock. Multiple real engine calls need one replaceable expiry flag.
- [new] crates/xtask/src/cell/runtime.rs:235 impl(Countdown) new	fn	7686..8146 | Compared the supervisor timeout, rate limiter and Exhaustive constructor. This initializes a cancellable timer with synchronous zero expiry.
- [new] crates/xtask/src/cell/runtime.rs:250 impl(Countdown) over	fn	8152..8224 | Compared test-support Flag::is_set and the event flag accessors. This reads the particular runner's atomic expiry state.
- [new] crates/xtask/src/cell/runtime.rs:256 - TICK	const	8285..8334 | Compared the supervisor's single timeout and Countdown's whole-run allowance. Collection needs a bounded polling interval while time remains.
- [reuses] crates/xtask/src/cell/runtime.rs:260 - next_wait	fn	8482..8614 | Extracts the existing receive-loop decision using Countdown::over, Duration::ZERO and TICK. finished calls it before every receive.
- [new] crates/xtask/src/cell/runtime.rs:269 - Part	enum	8662..8780 | Compared Ran and the supervisor's trace channel. The three independently completing streams require distinct result payloads.
- [extends] crates/xtask/src/cell/runtime.rs:288 - collect	fn	9487..9806 | Extends the original child collector by delegating pipe handling to finished and failed termination to after_kill. The report and assembly collectors operate on unrelated inputs.
- [reuses] crates/xtask/src/cell/runtime.rs:300 - after_kill	fn	10044..10470 | Uses Failure::io and Failure::and_teardown when termination failed and the client was not observed to have ended. Confirmed termination preserves the original failure.
- [reuses] crates/xtask/src/cell/runtime.rs:315 - finished	fn	10530..13240 | Reuses read_capped, within_limit, with_input, Failure::io and next_wait for the child supplied by EngineRun::run.
- [reuses] crates/xtask/src/cell/runtime.rs:316 finished failed	closure	10627..10694 | Uses Failure::io with ENGINE for pipe and child-status errors. The ABI and XDR failed closures construct unrelated failures.
- [reuses] crates/xtask/src/cell/runtime.rs:334 finished read	closure	11496..11650 | Applies the common failed adapter and within_limit to each output stream, preserving shared output-cap behavior.
- [extends] crates/xtask/src/cell/runtime.rs:400 - require_success	fn	13947..14686 | Extends the existing failed-step reader with an omitted-line notice. Retains DETAIL_LINES, WITHHELD, the exit code and the last lines. The ranked trace and test line collectors do not implement this policy.
- [extends] crates/xtask/src/cell/runtime/tests.rs:34 - FakeRun	struct	1285..1874 | Extends the existing scripted runner with one-shot stalls and recorded allowance boundaries for cleanup tests.
- [extends] crates/xtask/src/cell/runtime/tests.rs:80 impl(FakeRun) stall	fn	3051..3153 | Extends FakeRun's named-step scripting with a one-shot deadline response. The ranked checkpoint and source-label operations serve unrelated tests.
- [extends] crates/xtask/src/cell/runtime/tests.rs:135 impl(Run,for,FakeRun) run	fn	4860..5718 | Extends the existing fake with stall consumption before normal scripted responses. EngineRun performs real process work and both runners retain shared output-limit semantics.
- [extends] crates/xtask/src/cell/runtime/tests.rs:158 impl(Run,for,FakeRun) allow	fn	5724..5821 | Implements the new Run allowance contract by recording the current step count and duration for deterministic assertions.
- [extends] crates/xtask/src/cell/runtime/tests.rs:168 - args	fn	6045..6171 | Generalizes state/tests::args from a FakeRun to a step slice. State and ownership tests now share the ordered argument extraction.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:187 impl(Run,for,SharedRun) allow	fn	6660..6746 | Delegates allowance changes to the contained FakeRun through the same shared access used by SharedRun::run.
- [extends] crates/xtask/src/cell/runtime/tests.rs:239 - short_pins	fn	8385..8509 | Extends the committed fixture-reader pattern for the separate short fixture. synthetic_pins calls this helper before applying its test-specific substitutions.
- [extends] crates/xtask/src/cell/runtime/tests.rs:312 - check_engine_docker_absent_reports_not_found	fn	10712..10983 | Replaces the prior absence test with explicit Docker availability and Podman-only rejection checks.
- [extends] crates/xtask/src/cell/runtime/tests.rs:321 - check_engine_names_every_variable_set	fn	10985..11441 | Extends the engine-selection refusal tests with an independently specified six-name expectation and a forbidden lookup callback.
- [extends] crates/xtask/src/cell/runtime/tests.rs:337 - engine_command_sets_empty_docker_config	fn	11443..12505 | Updates the constructor to accept LONG while preserving program, arguments, isolated configuration and empty-file assertions.
- [extends] crates/xtask/src/cell/runtime/tests.rs:391 - require_success_public_step_keeps_last_20_lines_and_says_so	fn	13063..13936 | Extends the existing 20 and 25 line test across both final-newline cases, retaining the exact diagnostic assertions beyond archive/tests.rs:377.
- [new] crates/xtask/src/cell/runtime/tests.rs:392 require_success_public_step_keeps_last_20_lines_and_says_so lines	closure	13142..13303 | Compared the preceding test's numbered-line construction and archive/tests dump_text. This local range generator produces independently selected numbered ranges without an automatic final newline.
- [new] crates/xtask/src/cell/runtime/tests.rs:566 - LONG	const	17630..17678 | Compared PIN_LIMIT, CLEAN_UP_LIMIT and the ranked XDR and operand LONG constants. Ordinary collector tests need a generous independent test allowance.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:571 - collect_sh	fn	17813..17946 | Delegates the existing default shell fixture to collect_sh_within with LONG and null input.
- [extends] crates/xtask/src/cell/runtime/tests.rs:577 - collect_sh_within	fn	18019..18513 | Generalizes the original collect_sh setup to accept an allowance and supplied input while keeping one shell-spawn and collection path.
- [new] crates/xtask/src/cell/runtime/tests.rs:628 - SHORT	const	19318..19382 | Compared LONG, TICK and the XDR SHORT fixture. Hanging-process tests require a short real deadline distinct from the polling interval.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:632 - collect_hanging_engine_is_ended_at_the_deadline	fn	19384..19990 | Uses collect_sh_within with an indefinitely held socket peer and requires EOF after Deadline to establish child termination.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:647 - collect_stops_waiting_for_a_process_that_keeps_the_output_open	fn	19992..20405 | Uses collect_sh_within with a separately held pipe to exercise inherited output after the direct child exits.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:659 - collect_waits_no_further_for_an_open_pipe_once_its_time_is_over	fn	20407..20759 | Uses collect_sh_within with an already expired countdown and one open output stream. The neighboring tests cover a hanging child and inherited pipes. The next_wait test supplies the deterministic zero-wait assertion.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:671 - next_wait_is_nothing_once_the_time_is_over	fn	20761..20952 | Uses the existing Countdown constructor, LONG and TICK to check the live and expired wait decisions directly.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:677 - after_kill_reports_a_client_that_is_not_shown_to_have_ended	fn	20954..21878 | Exercises after_kill and the existing AndTeardown formatter with controlled termination outcomes. cell/tests.rs tests finish's separate result combinations.
- [new] crates/xtask/src/cell/runtime/tests.rs:678 after_kill_reports_a_client_that_is_not_shown_to_have_ended error	closure	21033..21080 | Compared the record reader's error closure and runtime's failed helper. This fixture must supply a fresh owned io::Error for each kill attempt.
- [new] crates/xtask/src/cell/runtime/tests.rs:679 after_kill_reports_a_client_that_is_not_shown_to_have_ended ended	closure	21085..21146 | Compared runtime's ok and failed fixtures. This supplies a successful try_wait observation containing ExitStatus, which neither Ran fixture supplies.
- [new] crates/xtask/src/cell/runtime/tests.rs:680 after_kill_reports_a_client_that_is_not_shown_to_have_ended original	closure	21151..21204 | Compared cell/tests.rs step_failure and owned/tests.rs cut_short. The decision test needs repeated owned Deadline values without running a step.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:697 - engine_run_starts_no_step_once_its_time_is_over	fn	21880..22569 | Uses EngineRun::new, allow and Run::run to establish immediate zero expiry and refusal after allowance replacement.
- [extends] crates/xtask/src/cell/state.rs:53 kinds! Kind	enum	1800..1920 | Extends visibility of the existing macro-generated engine kinds for ownership reuse. State words and kinds remain unchanged. The ranked protocol, dependency and binding kinds have separate domains.
- [extends] crates/xtask/src/cell/state.rs:99 impl(Kind) removal	fn	3241..3700 | Extracts Object::removal's common engine commands and adds the anonymous-volume choice required by Owned::remove_one.
- [extends] crates/xtask/src/cell/state.rs:114 - remove_each	fn	4054..4676 | Generalizes teardown's reverse stable traversal and allowance assignment over both object representations, returning failed objects and failures in attempt order.
- [reuses] crates/xtask/src/cell/state.rs:314 impl(Object) removal	fn	11437..11576 | Delegates to Kind::removal with the recorded name and volumes disabled, retaining the OwnerUnknown guard.
- [reuses] crates/xtask/src/cell/state.rs:462 - teardown	fn	17069..17987 | Uses remove_each and Object::remove, retaining failed-record reversal, state publication, directory cleanup and aggregated Teardown errors.
- [extends] crates/xtask/src/cell/state/tests.rs:44 - teardown_removes_in_reverse_order	fn	1400..1892 | Changes argument extraction to runtime/tests::args and preserves the exact four-object reverse-order assertion.
- [reuses] crates/xtask/src/cell/state/tests.rs:120 - teardown_gives_each_removal_its_own_share_of_the_clean_up_limit	fn	3606..4200 | Uses recorded, four_objects, FakeRun::stall and the recorded allowance boundaries to check continued cleanup after a timeout.
- [extends] crates/xtask/src/cell/state/tests.rs:337 - teardown_keeps_and_reports_an_image_whose_owner_is_unknown	fn	10312..11471 | Uses shared args while preserving owner refusal, retained state and the exact commands for removable objects.
- [extends] crates/xtask/src/cell/state/tests.rs:373 - teardown_removes_a_derived_image_before_the_base_it_was_made_from	fn	11473..12141 | Uses shared args and retains the derived-image-before-pulled-base ordering assertion.
- [extends] crates/xtask/src/cell/state/tests.rs:422 - down_forgets_an_image_of_unknown_owner_only_when_told	fn	12818..14147 | Uses shared args and retains explicit forgetting, absence of unknown-image removal and repeat-down behavior.
- [extends] crates/xtask/src/cell/state/tests.rs:522 - teardown_removes_containers_then_networks_then_images_each_in_reverse	fn	16054..17034 | Uses shared args while checking mixed insertion order, reversed groups and the common Image and Pulled pass.
- [extends] crates/xtask/src/cell/state/tests.rs:829 - record_write_failure_after_a_prefix_leaves_bytes_reload_memory_and_teardown_as_before	fn	25892..27383 | Uses shared args for the teardown assertion and retains the existing partial-write, persisted-byte, reload and memory checks.
- [new] crates/xtask/src/cell/tests.rs:87 - deadline_failure_does_not_say_the_step_had_started	fn	2539..2734 | Compared teardown_failure_names_no_command_that_does_not_exist and EngineRun's pre-launch refusal. This protects accurate deadline wording for both possible launch states.
- [new] crates/xtask/src/cell/tests.rs:104 - failures_with	fn	3050..4142 | Compared step_failure, the existing individual failure tests and runtime/tests failed. None supplies the same hostile text across the engine-derived Failure variants and nested error types.
- [departure] crates/xtask/src/cell/tests.rs:141 - failures_show_no_control_character_a_step_printed	fn	4144..4827 | Deliberately enumerates the same twelve Unicode controls as ironafs-config/tests/it/invariants.rs:22 alongside terminal controls. Sharing would couple three fuzz roots to additional test-support source or require a new Cargo dependency for fixed test data.
- [reuses] crates/xtask/src/cell/tests.rs:157 - failures_cut_long_text_a_step_printed_and_say_so	fn	4829..5275 | Uses failures_with and Failure::to_string to exercise long multibyte text across the same variants. Event ServerText tests concern length-only redaction.
- [new] crates/xtask/src/cell/tests.rs:170 - failed_step_keeps_the_lines_and_quotes_of_its_error_output	fn	5277..5673 | Compared teardown_failure_names_no_command_that_does_not_exist, require_success tests and event escape tests. None checks preservation of multiline text, quotes, backslashes and printable Unicode together.
- [new] crates/xtask/src/cell/tests.rs:184 - install_failure_lists_20_violations_and_says_how_many_there_were	fn	5675..6302 | Compared require_success's stderr-tail test and existing install violation tests. This checks the distinct first-20 display policy and the omitted violation count.
- [new] crates/xtask/src/cell/tests.rs:185 install_failure_lists_20_violations_and_says_how_many_there_were shown	closure	5759..5988 | Compared seams::check_sampling_body's shown and the local failures_with fixture. Neither generates an ordered variable-length NotInstalled list for the display boundary.
- [extends] crates/xtask/src/cell/tests.rs:434 - synthetic_pins	fn	12480..13003 | Uses short_pins as the source and retains the existing release substitution and synthetic-cell marker checks.
- [reuses] crates/xtask/src/cell/tests.rs:530 - dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine	fn	15554..16553 | Uses workspace, committed, dispatch and host_engine to assert each refusal, its exact message, forbidden lookup and an untouched target directory.
