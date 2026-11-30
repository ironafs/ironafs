<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for the scope of fuzzing in the coding standards

Class P. Branch `standards-fuzz-scope`, base `f410fc4`. The initial change
is `5640397`. Fix rounds 1 and 2 are `029445c` and `0fa2d1d`.

## What the change does

- Rule 1 applies the no-panic rule to every input path by checking each
  field's source, including through pinned or signed inputs and intermediate
  files. Repository automation can trust fields set by its committed
  checkout, typed by the operator at their own terminal, or computed from
  those fields alone. One externally influenced field makes the reader
  untrusted. A committed lock file sets its package names, versions and
  checksums. Other registry fields reported by `cargo metadata` remain
  untrusted.
- Rule 9 covers wire formats and the shipped client's persistent state
  formats. Those formats have a specification, golden vectors and a fuzz
  target, plus round-trip tests where there is an encoder or independent
  fixtures and invariant checks for read-only formats. Rule 15 covers
  repository automation's source, build and state formats.
- Rule 15 requires property tests and a fuzz target for untrusted parsers,
  decoders and validators and wherever rule 9, an ADR or a specification
  requires a target. Other readers get property tests or independent
  fixtures. A repository automation reader without a target documents the
  fields it reads and why it can trust them. A shared target documents each
  parser, decoder or validator it covers, with a tracked seed that reaches
  each one and an assertion of its invariants. Automation targets take
  their seeds from accepted and rejected fixtures. `engine_limit` supplies
  the input bound, using the cap plus one byte for a capped format, and the
  target documents the reason.
- The agent instructions, review and format skills, and specification and
  testing guides carry the scope into their checks. The testing guide's D9
  checklist covers client codecs. The specification guide states the test
  and seed requirements for untrusted readers and readers with an explicit
  fuzz obligation.

## Decision on 2026-11-29

The controller adopted the untrusted-input scope as a class P change to
rules 1, 9 and 15. The same-checkout scope of the #217 checker calls for
properties or fixtures. The readers identified below cross that boundary.

| Seat | Model and effort | Result |
|---|---|---|
| Research (`glm`) | `glm-5.4`, high | The old rule literally reached every parser. ADR 0004 O47.3, testing §5.2.1 and ADR 0005 supported focusing the requirement on untrusted input. Recommended narrowing rule 15. |
| Attack (`codex`, refute-first) | `gpt-6.2-sol`, high. Route unrecorded. | AGREE WITH CHANGE. Classify by who can influence a field in supported use. The apt-derived pin reparse, CI's PR-body path and the cell's teardown state each cross the boundary. Supplied wording for rules 1, 9 and 15. |

## Review seats

Quota headroom was unreported in the six runs. Verification 1 covers fix
round 1, and verification 2 covers fix round 2.

| Review round | Seat | Served model and effort | Reviewed range or head | Verdict |
|---|---|---|---|---|
| 1, initial review | `glm` | `glm-5.4`, high | `f410fc4..5640397` | FAIL, 6 majors |
| 1, initial review | `deepseek` | `deepseek-flash`, max (uncalibrated on IronAFS) | `5640397` | FAIL, 1 blocker, 5 majors, 2 minors |
| 2, verification 1 | `glm` | `glm-5.4`, high | `5640397..029445c` | PASS, 2 minors |
| 2, verification 1 | `deepseek` | `deepseek-flash`, max (uncalibrated on IronAFS) | `5640397..029445c` | FAIL, 1 major, 3 minors |
| 3, verification 2 | `glm` | `glm-5.4`, high | `029445c..0fa2d1d` | PASS, 3 minors |
| 3, verification 2 | `deepseek` | `deepseek-flash`, max (uncalibrated on IronAFS) | `029445c..0fa2d1d` | PASS, 2 minors |

## Findings and dispositions

Origins are relative to the fix rounds. Pre-existing defects were present
at `5640397`.

### Round 1, initial review

| Seat | Severity | Short quote | Origin and kind | Disposition and acceptance evidence |
|---|---|---|---|---|
| GLM | Major | “restated for ‘decoders’ only” | Pre-existing, contract | `029445c` includes parsers, decoders and validators in rule 15 and names data a foreign call wrote in rule 1, preserving ADR 0005's validator obligation. |
| GLM | Major | “‘operator input’ is undefined” | Pre-existing, contract | `029445c` defines operator input as what the operator types at their own terminal and calls out PR descriptions, including the CI trailers path. |
| GLM | Major | “‘Relevant fields’ is not a test a reader can apply” | Pre-existing, contract | `029445c` gives a field-source test and examples for run state and metadata. `0fa2d1d` corrects the run-state reason and sets out the lock-file exception. This record's commit aligns the metadata example with that exception. |
| GLM | Major | “pre-change definition and scope” | Pre-existing, consistency between parts | `029445c` updates `AGENTS.md` to cover `xtask`, the field-source test and the fuzz obligation. |
| GLM | Major | “restates both rules as they were” | Pre-existing, consistency between parts | `029445c` updates the panics, formats and tests items in the `rust-review` skill for rules 1, 9 and 15. |
| GLM | Major | “the two texts now give opposite answers” | Pre-existing, consistency between parts | `029445c` scopes testing §5.2.1 to client codecs and sends automation to rule 15. `0fa2d1d` aligns the heading and its link. |
| DeepSeek | Major | “never says which side of the boundary” | Pre-existing, contract | `029445c` defines committed, operator-supplied and derived fields, and explicitly classifies the cell, trailers and metadata paths. `0fa2d1d` corrects the run-state example and this record's commit corrects the metadata example. |
| DeepSeek | Blocker | “the carve-out is nullified” | Pre-existing, consistency between parts | `029445c` gives automation formats their own test instructions in the specification and testing guides. `0fa2d1d` aligns the testing heading, and this record's commit completes the rule 15 cases in the specification guide. |
| DeepSeek | Major | “where a repository-automation target's seeds come from” | Pre-existing, contract | `029445c` specifies accepted and rejected fixtures in rule 15 and testing §5.1 point 6. |
| DeepSeek | Minor | “‘operational state’” includes `xtask` run state | Pre-existing, contract | `029445c` limits persistent state under rule 9 to the client and explicitly puts automation run state under rule 15. |
| DeepSeek | Major | “states no evidence that each decoder is exercised” | Pre-existing, contract | `029445c` requires a reaching tracked seed and an invariant assertion for each covered reader. `0fa2d1d` makes the target doc comment the place to list them. |
| DeepSeek | Major | “‘any wire message or on-disk format’” | Pre-existing, consistency between parts | `029445c` scopes the `wire-format` skill to rule 9 formats and points automation formats to rule 15. `0fa2d1d` adds the skill's explicit fuzz-obligation case. |
| DeepSeek | Major | “‘The client parses fileserver data and serves callbacks to fileservers’” | Pre-existing, consistency between parts | `029445c` replaces `AGENTS.md`'s client-only summary with the source-of-field test and its application to `xtask`. |
| DeepSeek | Minor | “does not check the new trust test” | Pre-existing, consistency between parts | `029445c` restates the trust test and scope of formats and testing in the `rust-review` skill. |

### Round 2, verification of fix round 1

| Seat | Severity | Short quote | Origin and kind | Disposition and acceptance evidence |
|---|---|---|---|---|
| GLM | Minor | “‘the target names every one it covers’” | Fix round 1, consistency between parts | `0fa2d1d` puts the list in the target's doc comment, compatible with rule 20's target names. |
| GLM | Minor | “‘Every … on-disk codec’ and ‘these are the client's codecs’ contradict each other” | Pre-existing heading, exposed by fix round 1, consistency between parts | `0fa2d1d` specifies client codecs in the testing §5.2.1 heading and updates the D9 review link. |
| DeepSeek | Major | “‘records image references the engine reported’” | Fix round 1, correctness | `0fa2d1d` says the engine's presence answer controls which image lines the uncommitted run-state file contains. `base_presence` in `crates/xtask/src/cell/archive.rs` decides whether to record `Object::Pulled`. |
| DeepSeek | Minor | “a fuzz target alone” | Fix round 1, consistency between parts | `0fa2d1d` adds property tests for untrusted readers to the specification guide and the explicit fuzz-obligation case to the `wire-format` skill. This record's commit adds that case to the guide too. |
| DeepSeek | Minor | “‘registry data’ is never trusted this way” | Fix round 1, consistency between parts | `0fa2d1d` treats names, versions and checksums set by the committed lock file as committed fields. This record's commit aligns the example and summaries. |
| DeepSeek | Minor | “‘its run line states the input-length bound’” | Fix round 1, missing mechanism | `0fa2d1d` points to the existing `engine_limit` and puts the reason in the target doc comment. This record's commit clarifies how capped targets use it. |

### Round 3, verification of fix round 2

| Seat | Severity | Short quote | Origin and kind | Disposition and acceptance evidence |
|---|---|---|---|---|
| GLM | Minor | “conditions the bound on the absence of a cap” | Fix round 1, retained in fix round 2, contract | Fixed in this record's commit. Rule 15 points all automation targets to `engine_limit`. The existing config-syntax and XDR entries store a cap and return cap plus one byte. `replay_command` passes that bound as `-max_len`, and `replay` checks the original seed lengths against it. |
| GLM | Minor | “‘a reader of them is untrusted’” | Fix round 2, consistency between parts | Fixed in this record's commit. The `cargo metadata` example carries the exception for the three committed lock-file fields. |
| GLM | Minor | “‘otherwise’ branch promises fixtures alone” | Residual from fix rounds 1 and 2, consistency between parts | Fixed in this record's commit. The specification guide requires a fixture-seeded target where rule 9, an ADR or a specification requires one. |
| DeepSeek | Minor | “‘registry data are never trusted’” and “‘get a fuzz target (rule 15)’” | Fix round 2 for the lock-file exception, fix round 1 for property tests, consistency between parts | Fixed in this record's commit. `AGENTS.md` and the `rust-review` skill state the committed-lock-file exception, and `AGENTS.md` names both property tests and a fuzz target for untrusted readers. |
| DeepSeek | Minor | “‘otherwise’ branch omits that” | Residual from fix rounds 1 and 2, consistency between parts | Fixed in this record's commit with the same specification-guide edit. It names property tests and a fixture-seeded fuzz target for untrusted readers, the fixture-seeded target and property tests for readers with an explicit obligation, and property tests or independent fixtures for other readers. |

## Convergence and stop rule

From initial review through verifications 1 and 2, GLM reported 0, 0, 0
blockers and 6, 0, 0 majors. DeepSeek reported 1, 0, 0 blockers and 5, 1, 0
majors. Open correctness or contract findings by seat after each round
were 3, 0, 1 for GLM and 4, 1, 0 for DeepSeek, using the kinds in the
tables. This record's commit closes the last contract finding. Fix round 2
introduced the lock-file inconsistency in two findings, one of which also
carried forward the property-test omission. The capped-format wording and
the two specification-guide findings carried forward earlier gaps. The
findings narrowed from trust, scope and coverage obligations to their
wording and restatements.

Both seats passed at `0fa2d1d` with minors only. Fix round 3 applies and
records those fixes, and the stop rule ends scoped verification there.
Fix round 3 is past the second, so it needs the owner's permission
(`docs/workflow.md` §3, step 7). It was made before that permission was
asked, which the controller disclosed; the owner then gave it.

- **The controller's request and recommendation:** permit fix round 3
  after the fact, limited to the minor findings of verification 2, as
  made in `6373aec`.
- **The owner's answer, verbatim, 2026-11-29:** "permit fix round 3 on
  the fuzz-scope standards chang". The separate whole-change read under
workflow §3 step 8 is pending for a pinned squash candidate.

## Follow-ups

- #TBD. Fuzz the test cell's remote-output readers, its apt-derived pin
  reparse and its run-state reader, following up #47.
- #TBD. Fuzz the trailers reader's PR-body path.
- #TBD. Fuzz the `cargo metadata` reader, including
  `metadata::parse_workspace` and `json::parse`.
- #TBD. The owner decides the one-line scope edit at `CLAUDE.md:17` for the
  `wire-format` skill.

## Credit

Every fix round wrote in replacement text the reviewers gave, so GLM and
DeepSeek both have retained text in the change (the `029445c` trailers
credit them for it), as do Claude Code (the change and fix round 1) and
codex (fix rounds 2 and 3). Under `docs/workflow.md` §2, a family with
retained text cannot hold a required seat. No family that wrote none of
the change has reviewed it yet, and none is available until Gemini is
back (about 2026-12-03).

**The owner's departure.** The controller offered two courses: wait for
Gemini, or record a departure from §2 and seat a fresh session of the
family with the least retained text. Among the families the owner named
(codex, DeepSeek, Claude Code), that is DeepSeek, whose text is only
reviewers' replacement wording applied verbatim; codex wrote fix rounds 2
and 3, and Claude Code wrote the change.

- **The owner's answer, verbatim, 2026-11-29:** "Well, so many hands had
  a hand in it, we should make an exception..."
- **The owner's choice of seat, verbatim, 2026-11-29:** "We can use
  codex, is it an S class, can we use sol 6.2?" The change is class P,
  whose GPT pin is `gpt-6.2-sol` at high (§2); the read runs at xhigh,
  above the pin, because the change decides what counts as untrusted
  input.
- **Applied as:** a fresh codex `gpt-6.2-sol` session at xhigh, not the
  session that wrote fix rounds 2 and 3, reads the whole change as §3
  step 8's whole-change read and holds the independent seat by this
  departure. No family that wrote none of the change has reviewed it. The whole-change read of §3
step 8, owed because the change went through three fix rounds, is the
same review.

```text
Class: P
Assisted-by: claude-code:claude-opus-5-5
Assisted-by: codex:gpt-6.2-sol
Assisted-by: glm:glm-5.4
Assisted-by: deepseek:deepseek-flash
AI-Reviewed-by: glm:glm-5.4
AI-Reviewed-by: deepseek:deepseek-flash
```

The two `AI-Reviewed-by` lines record that both seats passed at
`0fa2d1d` with minors, fixed in this commit as recorded; they are not
the required independent seat.

Written by codex:gpt-6.2-sol for the maintainer, with edits from claude-code:claude-opus-5-5.
