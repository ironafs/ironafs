<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for the scope of fuzzing in the coding standards

Class P. Branch `standards-fuzz-scope`, first based on `f410fc4`. Two
merges of `main` moved the base: `c211a60` merged `e4cb3d5`, and
`8d22c8c` merged `15e3f40`, so the base is now `15e3f40`. The initial
change is `5640397`. Fix rounds 1, 2 and 3 are `029445c`, `0fa2d1d` and
`6373aec`. Fix round 4 is `4749aef`; it answers the whole-change read
made at `6109524`, and `b0cdabd` records that round's verification. Fix
round 5 is `b2d602b`, `081caf5` and `804bc35`, after `8d22c8c`. Fix
round 6, a redesign of the restatements (below), is `0f7614b` and
`5e08f8f`. Fix round 7, the narrow round, is `e47b908` and `fca5442`.
Fix round 8 is `6dc3c8c`, and fix round 9 is `a20a9ac`. Fix round 10,
the last, answers the whole-change read made at `aeaf1c5` and is the
commits after it.

## What the change does

- Rule 1 applies the no-panic rule to every input path by checking each
  field's source, including through pinned or signed inputs and intermediate
  files. Repository automation's trust unit is the checkout its own code is
  built from: it can trust fields committed to that checkout, typed by the
  operator at their own terminal, or computed from those fields alone.
  Another checkout's files, a pull request's head read by a checker built
  elsewhere among them, are untrusted, and a check that gates a change
  trusts that change's files only when it is built from the same checkout.
  If any of a gating check's code or configuration comes from outside the
  change, the change's files are untrusted to it. A committed copy of
  data from an untrusted source keeps that source's trust; a lock file's
  names, versions and checksums of registry packages are such a copy, of
  registry data. One externally influenced field makes the reader
  untrusted. The reader of `cargo metadata`'s report is untrusted, with
  `--locked` or without it, because the report carries fields of
  registry packages' own manifests.
- Rule 9 covers wire formats and the shipped client's configuration and
  persistent state formats. Those formats have a specification, golden vectors and a fuzz
  target, plus round-trip tests where there is an encoder or independent
  fixtures and invariant checks for read-only formats. Rule 15 covers
  repository automation's source, build and state formats.
- Rule 15 requires property tests and a fuzz target for untrusted parsers,
  decoders and validators and wherever rule 9, an ADR or a specification
  requires a target. Other readers get property tests or independent
  fixtures. A repository automation reader without a target documents the
  fields it reads and which of rule 1's trusted sources each comes from,
  and a gating check also documents that its code and configuration come
  from the checkout it reads. A shared target documents each
  parser, decoder or validator it covers, with a tracked seed that reaches
  each one and an assertion of its invariants. Automation targets take
  their seeds from the accepted and rejected fixtures of the parser,
  decoder or validator they cover. `engine_limit` supplies
  the input bound, using the cap plus one byte for a capped format, and the
  target documents the reason.
- The agent instructions and the review and format skills point to
  rules 1, 9 and 15 by number and state only their own duty; none
  restates the trust rule. The specification and testing guides are
  left as `main` has them: which of their duties apply to repository
  automation's readers is #288's (Follow-ups).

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
| Whole-change read (§3 step 8), independent seat by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `e4cb3d5`, head `6109524`, tree `bc32ad7e` | FAIL, 1 blocker, 4 majors, 3 minors |
| Judgement seat on the read's blocker, by the owner's departure | `deepseek`, fresh session | `deepseek-flash`, max | the blocker at `6109524` | C, a narrower point, major |
| Verification of fix round 4, by the owner's departure | `codex`, the read's session resumed | `gpt-6.2-sol`, xhigh | `6109524..4749aef` | FAIL, 5 majors, 3 minors |
| Whole-change read (§3 step 8), by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `15e3f40`, head `804bc35`, tree `9adb6522` | FAIL, 1 blocker, 4 majors, 2 minors |
| Whole-change read (§3 step 8) and scoped verification of fix rounds 5 and 6, by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `15e3f40`, head `5e08f8f`, tree `b7a7c073`; fix rounds `8d22c8c..804bc35` and `804bc35..5e08f8f` | FAIL, 1 blocker, 3 majors, 3 minors |
| Verification of fix round 7, by the owner's departure | `codex`, the same session resumed | `gpt-6.2-sol`, xhigh | `5e08f8f..fca5442` | FAIL, 1 major, 4 minors |
| Verification of fix round 8, by the owner's departure | `codex`, the same session resumed | `gpt-6.2-sol`, xhigh | `fca5442..6dc3c8c` | FAIL, 2 majors and 1 major partly fixed, 1 minor |
| Verification of fix round 9, by the owner's departure | `codex`, the same session resumed | `gpt-6.2-sol`, xhigh | `6dc3c8c..a20a9ac` | FAIL, 1 major partly fixed |
| Refutation seat on deferring that major to #288, by the owner's departure | `deepseek`, fresh session | `deepseek-flash`, max | the ruling, at `e36b6e4` | The deferral stands, with conditions |
| Whole-change read (§3 step 8), by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `15e3f40`, head `aeaf1c5`, tree `1b30c79e` | FAIL, 1 blocker, 3 majors, 2 minors |
| Whole-change read (§3 step 8) after fix round 10, by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `15e3f40`, head `0f738db`, tree `ef478f2e` | FAIL, 2 majors, 2 minors |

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
| DeepSeek | Major | “‘records image references the engine reported’” | Fix round 1, correctness | `0fa2d1d` says the engine's presence answer controls which image lines the uncommitted run-state file contains. `base_presence` in `crates/xtask/src/cell/archive.rs` decides whether to record `Object::Pulled`. Tail disposition below. |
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
  workflow §3 step 8 followed at `6109524` (below).

### The run-state major as a single seat's tail

After verification 1, DeepSeek's run-state finding was one seat's only
major, with no blocker. §3 step 7 sends such a tail to the judgement
seat, or through the refutation seat into specification items. Neither
ran. The controller confirmed the finding at source (`base_presence`,
above) and had it fixed in fix round 2 (`0fa2d1d`) with that round's
minors; verification 2 checked `029445c..0fa2d1d` at DeepSeek's pin and
at GLM's, and neither seat found anything on run state.

**This is recorded as a departure from §3 step 7, the single-seat-tail
route.** Step 7 has no route that closes a tail on the controller's own
confirmation without a ruling, and this record claims none. The finding
is fixed and verified at its seat's pin, but the ruling that step 7
requires before such a fix was never made. The departure is the
controller's; the owner has not ruled on it, and it is put to the owner
with the merge.

### Whole-change read at `6109524`

The read ran in a fresh codex session, not the one that wrote fix rounds 2
and 3, on the pins in the table above. It read the full diff from
`e4cb3d5` to `6109524`: `.claude/skills/rust-review/SKILL.md`,
`.claude/skills/wire-format/SKILL.md`, `AGENTS.md`,
`docs/coding-standards.md`, `docs/reviews/2026-11-26-59-d9-boundary-seeds.md`,
this record, `docs/reviews/README.md`, `docs/specs/README.md` and
`docs/specs/testing.md`, citing sources outside it where its findings
needed them. Origins are relative to `5640397` and the fix rounds.

| Severity | Short quote | Origin and kind | Disposition and acceptance evidence |
|---|---|---|---|
| Blocker, ruled a major | “a committed file as authoritative regardless of who supplied it” | Initial change (“checkout files”), retained by fix rounds 1 to 3, contract | Judged (below), then fixed in fix round 4. Rule 1 names the trust unit, the checkout the automation's code is built from; says another checkout's files are untrusted, a pull request's head included, for automation built elsewhere; and states the gate condition, that a check gating a change trusts its files only when built from the same checkout. The untrusted paths of the “Never trusted” list are unchanged, and the example says why today's CI keeps `xtask check-seams` within its trust unit. Rule 15's trusted-reader item asks the doc comment for the checkout and, for a gate, the gate condition. `AGENTS.md`, the `rust-review` skill, testing §5.2.1 and the specification guide state the same test. |
| Major | “any automation reader outside its untrusted-input case” | Fix round 1, consistency between parts | Fixed in fix round 4. Testing §5.2.1 gives property tests and a fixture-seeded target to a trusted reader with an explicit fuzz requirement from rule 9, an ADR or a specification, and leaves property tests or fixtures alone only to a reader that is neither. Rule 15's item for other readers now says they are those of trusted input with no target required. |
| Major | “leaves an existing coverage gap outside the review record's follow-ups” | Pre-existing gap, made a rule 15 requirement by fix round 1's validators, other (conformance of code this change does not edit) | Confirmed at source: `CellName::new` takes octets “from any source”, discovery and mount points among them (`crates/ironafs-config/src/cell_name.rs`, its doc comment), so it validates untrusted input, and `ironafs-config_syntax` reaches only the syntax parser (`crates/ironafs-config/tests/it/invariants.rs`). No production caller yet feeds it outside data. Added to the follow-ups with the decision it needs. No fuzz code in this change. |
| Major | “neither a judgement nor a refutation for that finding” | Fix round 3's record, other (review record) | Fixed in fix round 4 by the tail disposition above. |
| Major | “Both proposed `AI-Reviewed-by` trailers rely on verdicts at `0fa2d1d`” | Fix round 3's record, other (credit) | Fixed in fix round 4. `6373aec` changed text after both seats' last verdicts in reply to findings of each seat that the other did not verify, and fix round 4 changes more, so neither GLM's nor DeepSeek's verdict covers the final tree. The Credit section drops both lines. |
| Minor | “blurs a value set by the lock file with an observation in a tool report” | Fix round 2's lock-file exception, wording of fix round 3, contract | Fixed in fix round 4. Rule 1's example counts a name, version or checksum in a tool's report as set by the lock file only when the tool is held to the file (cargo's `--locked`) or the reader checks the value against the file's entry. |
| Minor | “omits explicit fuzz obligations for trusted readers” | Fix round 1 (`rust-review`), fix round 2 (`wire-format`), consistency between parts | Fixed in fix round 4. The `rust-review` tests item covers readers with an explicit fuzz requirement, a shared target's doc comment, and the fields, checkout and reason a reader without a target names. The `wire-format` skill gives automation readers in its fuzz case property tests as well as the target. `CLAUDE.md:17` is the owner's file and is not edited: it stays in the follow-ups as the owner's one-line edit. |
| Minor | “does not name them as amended rule 15 requires” | Pre-existing doc comment, made a requirement by fix round 2, consistency between parts | Fixed in fix round 4. The doc comment of `fuzz/fuzz_targets/ironafs-xdr_decode.rs` names the 17 `Decode` implementations its helper calls, in `check_input`'s order. |

### Judgement on the read's blocker

A fresh DeepSeek session at `deepseek-flash` max, seated by the owner's
departure (below), ruled C: the point holds in a narrower form, at major.
The trust unit must be the checkout the automation is built from and the
operator controls. A file committed to a pull request's head is untrusted
to a checker built from other code and merely run against that head, and
a gate cannot be passed by its author's committed input while the checker
is not equally the author's. A fix had to state the trust unit and the gate
condition so that an author can apply them to a new checker; keep the
existing untrusted paths and the safe case of automation built from the
pull request itself; and say the same in rule 1, rule 15, `AGENTS.md`, the
`rust-review` skill and the testing guide. It also found that CI today
builds the checker from the pull request's own checkout and runs it with a
read-only token (`.github/workflows/ci.yml`), so a contributor gains
nothing from planting input for it. That account of the checkout is not
exact, and fix round 7 corrects it here: the workflow runs on
`pull_request` (`.github/workflows/ci.yml:6-8`) and its jobs use
`actions/checkout` with no `ref` (for example `:35-37`, the lint job,
which runs `xtask check-seams` at `:92-93`), so CI checks out the merge
commit GitHub makes of the pull request's head and its base, not the
head alone, and builds the checker from that merged tree. That is where
the checker comes from; it does not show that every file it reads is a
committed file of that tree, since its source walk checks containment and
symbolic links but not that a file is committed, and it loads `cargo
metadata`'s report separately (fix round 10). No rule text rests on the account: fix round 6 removed the one
example that used it (`check-seams`). Fix round 4 follows the ruling as
recorded in the blocker's row.

### Fix round 4

- **The controller's request and recommendation:** not kept. Neither this
  record, the branch's commits nor the controller's notes of the owner's
  answers hold their text; the notes hold only the owner's answer below.
  This is a gap in the record. What the answer shows is that the request
  asked for the read's blocker to go to a DeepSeek judgement seat under
  the owner's departure (below), and for a fix round 4 after the ruling.
- **The owner's answer, verbatim, 2026-11-29:** "standards: judgement seat
  now by DeepSeek under the exception, then fix round 4".
- The round fixes the read's findings as ruled and listed above, in
  Claude Code's own words, with no reviewer's wording. Acceptance evidence
  is the corrected text in each row and the sources it cites; no runtime
  behaviour changes. Its verification is the codex session's read of fix
  round 4's diff under the owner's departure.
- **Convergence, updated.** The whole-change read found 1 blocker (ruled a
  major), 4 majors and 3 minors. Three majors and one minor concern this
  record (the run-state route and the credit lines), the cell-name
  coverage and the XDR comment, not what the rules decide. The ruled
  blocker, the testing-guide major and two minors (the lock-file example
  and the skills) are contract and consistency defects in the rules'
  text, residues of the initial change and of fix rounds 1 to 3, not of
  the last fix round.

### Verification of fix round 4, and the stop

The whole-change read's session (codex `gpt-6.2-sol`, xhigh, resumed)
verified fix round 4 (`6109524..4749aef`): FAIL. Four findings FIXED
(the testing guide, the earlier credit lines, the skills, the XDR target
comment); four PARTLY (the gate condition for a checker built from the
pull request's checkout with configuration from elsewhere; the
cell-name follow-up still without an issue; the run-state major closed
without a step 7 route; the lock-file example still trusting a field
compared after parsing); two new majors (rule 15 asks a trusted reader
to name its checkout, which a reader of operator-typed or computed
fields cannot do; the trust contract changed, so §3 step 8 needs a fresh
whole-change read); two new minors (round 4's request and
recommendation missing, and its convergence count; the Credit section's
account of whose wording remains).

Fix round 4 fully closed four of the eight findings it was given and
left four partly fixed, and it opened new points in the text it wrote,
the case §3 step 7's stop rule names.

- **The controller's request and recommendation:** stop patch rounds;
  leave the pull request a draft until Gemini, which wrote none of the
  change, is available again (about 2026-12-03), then have Gemini read
  the whole change fresh as the independent seat and fix its findings,
  with this verification's open points, in one batch.
- **The owner's answer, verbatim, 2026-11-29:** "standards: stop rounds,
  Gemini reads it when back".

### Fix round 5

The controller first recommended waiting for Gemini (about 2026-12-03),
the only family with no text in the change. The owner answered that
Gemini will be out for some time and that the change should not wait,
"maybe we make an exception too, just because multiple ones worked on it
does not mean it cannot find or review it", and unparked it under the
same departure from §2 (Credit, below).

- **The controller's request:** fix the eight open points of fix round
  4's verification in one batch, in Claude Code's own words, with no
  reviewer's wording; then a fresh codex `gpt-6.2-sol` session at xhigh
  reads the whole change under the departure; a major disputed after
  that read goes to a DeepSeek judgement seat under the same departure;
  stop rule: minors only are fixed, recorded, and the rounds stop, and a
  new blocker or major goes back to the owner.
- **The recommendation:** one more round, then a fresh independent
  read; codex holds the independent seat, as the owner chose for the
  departure on 2026-11-29 and as the family that found these points; if
  the read passes, `AI-Reviewed-by: codex:gpt-6.2-sol`, with the
  departure in this record. The convergence before asking: the read at
  round 4's verification found four points partly fixed, two new majors
  and two new minors, all in text fix round 4 wrote (the stop rule's
  case), so a further round is permitted only as the owner's exception.
- **The owner's answer, verbatim, 2026-11-30:** "permit fix round 5 on
  #267 under the exception: codex fresh whole-change read".
- **Merge of `main`.** `8d22c8c` merged `15e3f40` before the round. Its
  one conflict was this directory's index (`docs/reviews/README.md`): both
  sides added rows, and every row is kept. `docs/specs/testing.md` merged
  without conflict: `main` changed only the sentence on ADR 0004 C4 in
  §1's list of the owner's decisions (point 1, which refers to §5.1,
  point 1), not §5.1 itself.
  The step 3 re-check on the merged tree: `main` changed `docs/workflow.md`
  §2 (a family that wrote any retained text, contract or design is an
  author; GLM's role as implementer), ADR 0002, `AI.md` and the
  `review-lanes` skill, none of which this change edits. The new authorship
  wording agrees with the Credit section's reading that retained
  reviewers' wording makes a family an author. `cargo xtask check` passed
  on `8d22c8c` (exit 0; 1,457 tests).

| Point from the verification of fix round 4 | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| 1, partly: a gate built from the change's checkout with configuration from elsewhere | Fix round 4, consistency between parts | Fixed. Rule 15's item for readers without a target says such a check reads the change's files as untrusted input and gets property tests and a fuzz target. `AGENTS.md`, the `rust-review` skill and testing §5.2.1 say a gate trusts the change's files only when its code and its configuration both come from the change's checkout. Rule 1's gate condition already said so. |
| 3, partly: the cell-name follow-up still `#TBD` | Pre-existing gap, other (conformance of code this change does not edit) | The issue's brief is drafted. It is filed, with the owner's approval of its text, before this change lands, and its number then replaces `#TBD` in Follow-ups. |
| 4, partly: the run-state major closed without a step 7 route | Fix round 3's record, other (review record) | Recorded as a named departure from §3 step 7 (the run-state section above); the record no longer claims an exception the rule lacks. |
| 6, partly: lock-file provenance | Fix round 2's lock-file exception, wording of fix rounds 3 and 4, contract | Fixed. Rule 1's example makes the reader of `cargo metadata`'s report untrusted with `--locked` or without it, and a name, version or checksum committed only when read from the lock file itself; a comparison after parsing earns no trust. Rule 1's "Never trusted" list, `AGENTS.md` and the `rust-review` skill say the same. Sources: cargo's documentation of `--locked` (`cargo help metadata`, cargo 1.100.0: cargo stops when the lock file is missing or resolution would change it); `crates/xtask/src/metadata.rs`, whose `command` passes `--locked` for this repository and whose `parse_workspace` reads, for every resolved package, registry packages included, the dependencies its manifest declares (`declared`: names, renames, features), its `links` and its feature map. |
| New major: trusted fields without a checkout | Fix round 4, contract | Fixed. Rule 15's item asks the doc comment for the source of each field among rule 1's three trusted sources (the automation's own checkout, the operator's terminal, a computation from those), so a reader of typed or computed fields can meet it; only a gate also names its checkout. The `rust-review` skill states the same. |
| New major: the whole-change read is owed | Fix round 4, other (merge gate) | No rule text changes. A fresh codex `gpt-6.2-sol` session at xhigh reads the whole change (§3 step 8) after this round, under the owner's departure, with these eight points as a named item of its brief. Until it passes, the merge gate stays open. |
| New minor: round 4's request, recommendation and count | Fix round 4's record, other (review record) | Fixed. Fix round 4's section names the missing request and recommendation as a gap, and its count reads three majors and one minor for the record, cell-name and XDR points. |
| New minor: the account of whose wording remains | Fix round 4's record, other (credit) | Fixed in the Credit section. |

- **Convergence.** GLM's last verdict, at `0fa2d1d`, was PASS with 3
  minors (majors 6, 0, 0); DeepSeek's, at `0fa2d1d`, PASS with 2 minors
  (blockers 1, 0, 0; majors 5, 1, 0); neither has read since. The codex
  seat found, at its whole-change read, 1 blocker (ruled a major), 4
  majors and 3 minors; at its verification of fix round 4, 0 blockers, 5
  majors (3 partly fixed and 2 new) and 3 minors (1 partly fixed and 2
  new). All four new findings were introduced by fix round 4; the four
  partly fixed points were residues it did not finish. The kinds have
  narrowed from what the trust rule decides to the conditions of its
  restatements and to the record. Fix round 5 introduces no new rule and
  no new mechanism.

### Whole-change read at `804bc35`

A fresh codex session (`gpt-6.2-sol`, xhigh), holding the independent
seat under the owner's departure (Credit, below), read the full diff
from `15e3f40` to `804bc35` (tree `9adb6522`): the ten files of the
change, with the `xtask` readers and tests it cites. FAIL: 1 blocker, 4
majors, 2 minors, and of fix round 4's eight open points, 2 fixed and 6
partly fixed.

### Fix round 6

- **The controller's request:** permit a sixth fix round as a redesign
  of the restatements, not another patch. The read's findings, the six
  points still partly fixed and the convergence below were put with it.
- **The recommendation:** one rewrite. The other documents stop
  restating rule 1's trust rule and point to rules 1 and 15, stating
  only their own duty; rule 1's two worked examples (`check-seams` and
  the lock file) stay only if each statement is checked against the
  code; rule 1 settles a committed copy of external data by its origin;
  coverage gaps go to their issues; the record names the next fresh read
  as the scoped verification of fix rounds 5 and 6. After this round,
  the next fresh codex read runs under the owner's departure; minors are
  fixed, recorded, and the rounds stop; a blocker or major goes back to
  the owner, with the recommendation to land rules 1 and 15 alone and
  move the restatements to a change of their own.
- **The convergence before asking:** none. Each round fixed what it was
  given and opened points in the text it wrote, in the restatements, the
  worked examples and this record.
- **The owner's answer, verbatim, 2026-11-30:** "permit fix round 6 on
  #267 as a redesign: point, don't restate".
- **Count.** The owner names it fix round 6. §3 step 7 starts a new count
  for a redesign; this record keeps the owner's numbering, and the
  round's permission is the owner's answer above either way.
- **What the round changes** (`0f7614b`): rule 1 gains its copy rule and
  loses the `check-seams` example (`docs/coding-standards.md:30-37`,
  `:43-49`); rule 15's item for readers without a target points to rule
  1's gate condition instead of restating it (`:282-289`); `AGENTS.md:65-68`,
  the `rust-review` skill (items 1, 10 and 12, `SKILL.md:14-18`, `:42-43`,
  `:49-56`), the `wire-format` skill (`SKILL.md:3`, `:9-11`, and its fuzz
  item without the automation case), testing §5.1 point 6 and §5.2.1
  (`docs/specs/testing.md:270-274`, `:296-298`) and the specification
  guide (`docs/specs/README.md:566-568`) each name the rule and state
  only their own duty. No runtime behaviour changes. Acceptance evidence
  is the corrected text and the sources below. Dispositions recorded
  under earlier rounds describe the text those rounds left; where they
  cite a restatement this round removed, this round's text replaces it.
  On the round's tree, `cargo xtask check` exited 0 with 1,457 tests
  passed, and `reuse lint` and `cargo fmt --all --check` exited 0
  (2026-11-30, the maintainer's macOS machine).
- **Its scoped verification.** §3 step 7 requires each fix round's own
  scoped verification, with its acceptance evidence, before the change
  merges; the owner's permission for fix round 5 named only the fresh
  read, and no scoped verification of fix round 5 ran. The next fresh
  codex read, under the owner's departure, is also the scoped
  verification of fix rounds 5 and 6: its brief pins fix round 5
  (`8d22c8c..804bc35`) and fix round 6 (`804bc35` to the head), and
  gives each fix's acceptance evidence from this record's two tables.

**Source checks of rule 1's worked examples.** Each statement kept was
checked at `804bc35`:

| Example | Statement | Source |
|---|---|---|
| `check-seams` | its source reader is within its trust unit because CI builds `xtask` from the pull request's checkout | Removed. `seams::run` loads the workspace from `cargo metadata` (`crates/xtask/src/seams.rs:1699`), and `workspace_files` walks the root and member directories that report names (`:1544-1600`). Rule 1 classes that report as untrusted, so the example contradicted the rule it illustrated. Whether that reader needs a target is #271's question (the metadata reader) and the re-check of each checker under the rules once they land. |
| Pin file | `cell pin` passes rows rendered from apt output to the pin reader before they are committed | `crates/xtask/src/cell.rs:298-299`: `pin::render` then `definition::parse` on the rendered text. |
| Trailers | CI gives the reader the pull-request description | `.github/workflows/ci.yml:667-672` sets `PR_BODY` from the event's body; `crates/xtask/src/trailers.rs:64` reads it. |
| Run state | whether the file records a pulled image depends on the engine's answer | `crates/xtask/src/cell/archive.rs:811-812`: `state.record(..., Object::Pulled(..))` only when `base_presence` answers `Absent` (`:264-293`). |
| `cargo metadata` | the default command passes `--locked` | `crates/xtask/src/metadata.rs:143-156` (`--locked` when no manifest is given). |
| `cargo metadata` | the reader takes registry manifests' dependencies, features, targets and `links` | `parse_workspace` reads, for every resolved node, registry packages included, `target_kinds`, `links`, `feature_map` and `declared` (`crates/xtask/src/metadata.rs:326-351`). |
| `cargo metadata` | `--locked` stops cargo only when the lock file is missing or resolution would change it | `cargo help metadata`, cargo 1.100.0, the `--locked` option. |
| Lock file | (the exception: names, versions and checksums read from the committed lock file) | No reader in this repository parses `Cargo.lock` at `804bc35` (no match under `crates/` or `fuzz/`), so the exception governs no code today. It is kept as the rule stated it since fix round 2. |

| Finding or point | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Read: blocker, fix round 5 has no recorded scoped verification | Fix round 5's record, other (merge gate) | Fixed in the record: the next fresh read is also the scoped verification of fix rounds 5 and 6, with pins and acceptance evidence (above). The merge gate stays open until it passes. |
| Read: major, a committed copy of external data fits both rule 1's committed-file clause and its never-trusted list | Fix round 4 (`4749aef`, the trust unit's last sentence), contract | Fixed. Rule 1's committed-copy item (`docs/coding-standards.md:30-37`): a committed field is trusted when its committer wrote it or computed it from trusted fields; a field copied from an untrusted source keeps that source's trust; the lock file is the one named exception. The never-trusted list adds a committed copy of any of its items (`:50-56`). The trust unit's clause "whatever produced them first" is gone. |
| Read: major, the `check-seams` example infers trust from where CI builds the checker | Fix round 4 (`4749aef`), contract | Fixed by removal; source checks above. |
| Read: major, three summaries trust only committed files | Fix round 4 (`4749aef`), left by fix round 5, consistency between parts | Fixed by removal: the `rust-review` skill's Panics item, testing §5.2.1 and the specification guide no longer state the trusted sources; each points to rule 1 (`SKILL.md:14-18`, `docs/specs/testing.md:296-298`, `docs/specs/README.md:566-568`). |
| Read: major, the coverage follow-ups are incomplete | Pre-existing gaps, made rule 15 requirements by this change, other (conformance of code this change does not edit) | Fixed in Follow-ups: each reader maps to its filed issue (#268, #270, #271, #286, #247), and each issue asks for property tests as well as a target, or the reader has them already (`CellName::new`, the FUSE codec). The FUSE codec spec's stale line is #245's rewrite of fuse-codec §10.4, which #247 relies on. No comment amending an issue is needed. |
| Read: minor, the agent checklists leave coverage requirements implicit | Fix rounds 1 to 5, consistency between parts | Fixed by pointing: `AGENTS.md:65-68` and the `rust-review` skill's tests item (`SKILL.md:49-56`) send the reader to rule 15 for every coverage duty, the rule 9, ADR and specification case and a shared target's seeds and assertions included, instead of listing some of them. `CLAUDE.md:17` stays the owner's edit (Follow-ups). |
| Read: minor, the record overstates closure and mislocates the base change | Fix round 5's record, other (review record) | Fixed: "Fix round 4 fully closed four of the eight findings it was given and left four partly fixed" (verification of fix round 4); the merge entry puts `main`'s change in §1's list of the owner's decisions, point 1, at `docs/specs/testing.md:121`, which refers to §5.1, point 1. |
| Point 3, partly: the cell-name issue still `#TBD` | Pre-existing gap, other | Fixed: #286, filed 2026-11-30, was found to duplicate #249 (filed 2026-11-29, the same target) and was closed with the owner's approval; the follow-up is #249, and #249's Re-check now reads #286's reviewed brief (Follow-ups). |
| Point 4, partly: the run-state major's step 7 route | Fix round 3's record, other (review record) | No text can close it: the route was not taken, and the record says so as a departure. It is the owner's to rule on, and goes in the merge packet. |
| Point, partly: trusted fields without a checkout | Fix round 4, consistency between parts | Fixed by removing the three restrictive summaries (the read's third major, above); rule 1's trust unit and rule 15 are the only statements of the trusted sources. |
| Point, partly: the fresh whole-change read | Fix round 4, other (merge gate) | The read at `804bc35` ran and failed. The next fresh read follows this round (above). |
| Point, partly: round 4's request, recommendation and count | Fix round 4's record, other (review record) | The count is fixed (Fix round 4). The request and recommendation were never kept and cannot be recovered; the record names this as a gap in step 7's record. |
| Point, partly: retained wording and credit | Fix round 5's record, other (credit) | Fixed in Credit: fix round 1 is listed as the round that wrote in GLM's and DeepSeek's wording, apart from the rounds Claude Code wrote in its own words. |

- **Convergence.** Codex is the only seat reading since `0fa2d1d`. Its
  counts: at the whole-change read of `6109524`, 1 blocker (ruled a
  major), 4 majors, 3 minors; at the verification of fix round 4, 0
  blockers, 5 majors, 3 minors; at the whole-change read of `804bc35`,
  1 blocker, 4 majors, 2 minors, with 6 points still partly fixed. The
  blocker was in fix round 5's record, and three of the majors in text
  fix round 4 wrote (the trust unit's last sentence, the `check-seams`
  example, the three summaries); the fourth major, the coverage
  follow-ups, was a pre-existing gap. The counts are not falling, and the kinds have moved
  from the rules to their restatements and the record. Fix round 6
  therefore removes text rather than adding it: the restatements are
  replaced by pointers, one example is removed and the rest are checked
  at source, and the one rule-text addition, the committed-copy item,
  answers the read's major directly. It adds no mechanism.
- **Next.** The next fresh codex read, under the owner's departure,
  covers the whole change and verifies fix rounds 5 and 6. Minors are
  fixed and recorded, and the rounds stop. A blocker or major goes back
  to the owner, with the recommendation to land rules 1 and 15 alone and
  move the restatements' pointers to a change of their own.

### Whole-change read at `5e08f8f`

A fresh codex session (`gpt-6.2-sol`, xhigh), holding the independent
seat under the owner's departure (Credit, below), read the full diff
from `15e3f40` to `5e08f8f` (tree `b7a7c073`) and, as the scoped
verification of fix rounds 5 and 6, their own ranges
(`8d22c8c..804bc35` and `804bc35..5e08f8f`) with the acceptance evidence
in this record's tables. FAIL: 1 blocker, 3 majors, 3 minors. Of the
points still open from the read at `804bc35`, it found seven fixed,
five partly fixed and one, the run-state route, not fixed. Its findings
and their dispositions are in the next section.

### Fix round 7

- **The controller's request:** permit a seventh fix round, kept
  narrow: remove the lock-file exception rather than defend it; take
  the testing and specification guides back to `main`'s text and move
  their open questions to an issue of their own; account for the VFS
  name validator's fuzz coverage; fix the three minors; and record the
  order in which fix rounds 5 and 6 were verified as a named departure.
- **The recommendation:** this round, then the same codex session's
  scoped verification of this round's diff only. Minors after it are
  fixed and recorded, and the rounds stop. The convergence below was
  put with it.
- **The owner's answer, verbatim, 2026-11-30:** "permit fix round 7 on
  #267: narrow as recommended, and accept the sequencing departure".
- **The sequencing departure.** §3 step 7 has a fix round's
  verification finish before the next fix round starts. Fix round 6
  started before fix round 5 had a scoped verification of its own; the
  read at `5e08f8f` verified both together. This is a departure from
  §3 step 7's order, named here, and the owner accepted it on
  2026-11-30 in the answer above ("and accept the sequencing
  departure").
- **What the round changes.** Rule 1 loses the lock-file exception and
  says a lock file's registry fields are a committed copy of registry
  data (`docs/coding-standards.md:30-37`); the "Never trusted" list
  names registry data without exception (`:50-55`); the pin example
  states only what `cell pin` does (`:56-60`); the `cargo metadata`
  example no longer leans on the lock file (`:64-69`). The testing and
  specification guides and the D9 review record's link are restored to
  `main`'s text (`git checkout 15e3f40` of `docs/specs/testing.md`,
  `docs/specs/README.md` and `docs/reviews/2026-11-26-59-d9-boundary-seeds.md`).
  This record's summary, judgement section, Follow-ups and Credit are
  brought into line. No runtime behaviour changes; the acceptance
  evidence is the corrected text and the sources in the table below.
  The round adds no mechanism.

**Source checks.**

- *No reader parses a lock file.* At `5e08f8f`, a search of `crates/`,
  `fuzz/fuzz_targets/` and `.github/` for `Cargo.lock`, `lockfile` and
  `lock_file` finds no IronAFS code that parses a lock file. Elsewhere the
  name appears in rule 20, earlier review records and the
  `add-dependency` skill, and Cargo itself reads the lock file when
  `xtask` runs it with `--locked`; none of those is a reader this rule
  classifies. The exception governed no code, so removing it changes the
  classification of no reader.
- *The pin rows.* `pin_command` renders the rows with `pin::render` and
  parses the rendered text with `definition::parse` before returning it
  (`crates/xtask/src/cell.rs:297-299`). The rows come from `pin::pin`:
  apt's `--print-uris` output, read by `parse_print_uris`, bound by
  `pin::resolve` to the signed index, whose record supplies the size and
  SHA-256 (`crates/xtask/src/cell/pin.rs:247-280`). That parse alone
  makes the reader untrusted. Nothing in the code says where the rows
  now committed in `crates/xtask/cell/pins.txt` came from, so rule 1 no
  longer says.
- *CI's checkout.* See the corrected paragraph under "Judgement on the
  read's blocker": `pull_request` (`.github/workflows/ci.yml:6-8`),
  `actions/checkout` with no `ref` (`:35-37`), so the merge commit, not
  the head alone.
- *The VFS name validator.* FUSE LOOKUP's body reaches `decode_name`,
  which hands the bytes before the NUL to `linux::decode`
  (`crates/ironafs-fuse/src/request.rs:734-740`), which is `Name::new`
  (`crates/ironafs-vfs/src/name/linux.rs:22-24`). The property tests in
  `crates/ironafs-vfs/tests/it/name.rs` check it against an independent
  predicate. `docs/specs/vfs-contract.md` §10.2, point 1 and §10.4
  require a target of its own on `linux::decode`, asserting no panic and
  that an accepted name's bytes are the input and pass every rule of
  §5.2, point 2. #248, filed 2026-11-29 and found by
  `gh issue list --search vfs_name_linux`, is that target,
  `ironafs-vfs_name_linux`, with boundary seeds at 255 and 256 bytes and
  assertions shared with its stable replay. #247's FUSE codec target
  asserts only that a decoded LOOKUP name is the input's bytes before
  the NUL, not the validator's refusals, so sharing it would not meet
  §10.4; the specification settles the choice for a target of its own.
  No new issue is drafted; the follow-up maps to #248.

| Finding or still-partly point at `5e08f8f` | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| Blocker: fix round 6 began before fix round 5's scoped verification | Fix round 6's sequencing, other (merge gate) | Settled by the owner's acceptance of the departure (above). No text change can make the order other than it was. |
| Major: the lock-file exception admits registry-influenced fields as trusted | Fix round 2 (`0fa2d1d`), restated in fix round 6 (`0f7614b`), contract | Fixed by removal. `docs/coding-standards.md:35-37` (a lock file's registry fields are registry data), `:50-55` (registry data never trusted, no exception), `:64-69` (the `cargo metadata` example drops its lock-file comparison). Source check above: no reader parses a lock file. |
| Major: the VFS name validator's reaching seed and invariant assertion are not accounted for | Pre-existing gap, made a rule 15 requirement by this change, other (conformance of code this change does not edit) | Mapped to #248 (source check above); Follow-ups names it. |
| Major: testing §5.4 imposes a seed at the cap and D9 on automation targets | Fix round 1's §5.2.1 scope paragraph, rewritten in fix round 6, contract | Restoring `docs/specs/testing.md` to `main`'s text removed this change's paragraph, so the change no longer sends automation formats anywhere from the guide. It did not remove D9's cap-plus-one bound, which the verification of fix round 9 found again. Deferred to #288 (the deferral, below). |
| Minor: the specification guide's pointer drops item 6's traceability duty | Fix round 6 (`0f7614b`), contract | Fixed by restoring `docs/specs/README.md` to `main`'s text; the pointer is gone. The traceability question is criterion 4 of #288, which confirms the specification guide's citation rules keep it. |
| Minor: the pin example says the committed rows came from apt output | Fix round 6 (`0f7614b`), contract | Fixed: `docs/coding-standards.md:56-60` states only that `cell pin` renders rows from apt's package list with SHA-256 from the signed index and parses them with the reader before anything is committed (source check above). |
| Minor: the record says CI builds the checker from the pull request's own checkout | Fix round 4's record, other (review record) | Fixed in the judgement section's corrected paragraph (source check above). |
| Still partly: the run-state major's step 7 route | Fix round 3's record, other (review record) | Unchanged: a departure the owner has not ruled on; it goes in the merge packet. |
| Still partly: the fresh whole-change read | Fix round 4, other (merge gate) | The read at `5e08f8f` ran and failed; this round's scoped verification follows (Next). |
| Still partly: round 4's request, recommendation and count | Fix round 4's record, other (review record) | Unchanged: the count is right, and the request and recommendation cannot be recovered; recorded as a gap. |

The other points the read listed as fixed stay as their earlier rows
record them. The disposition at fix round 6 that kept the lock-file
exception ("as the rule stated it since fix round 2") is superseded by
this round.

- **Convergence.** Codex's counts, the only seat reading since
  `0fa2d1d`: whole-change read at `6109524`, 1 blocker (ruled a major),
  4 majors, 3 minors; verification of fix round 4, 0, 5, 3; read at
  `804bc35`, 1, 4, 2; read at `5e08f8f`, 1, 3, 3. Majors are falling,
  from 5 to 4 to 3. Of the read at `5e08f8f`'s seven findings, two
  minors were introduced by fix round 6's rewording (the specification
  guide's pointer and the pin example); the blocker is the round order;
  the majors are an exception kept since fix round 2, a pre-existing
  coverage gap and a guide paragraph from fix round 1. The kinds have
  narrowed from what the trust rule decides to one exception and the
  guides' scope. This round removes text and moves the guides' question
  out, and adds no rule.
- **Next.** The same codex session verifies this round's diff only
  (`5e08f8f` to the head), with this table as its acceptance evidence.
  Minors after it are fixed and recorded, and the rounds stop. A blocker
  or major goes back to the owner. The testing-automation issue's text goes
  to the owner for approval before this change lands (Follow-ups); #248
  is already filed.

### Fix round 8

The scoped verification of fix round 7 (the same codex session, xhigh,
read-only, `5e08f8f..fca5442`): FAIL. The blocker is fixed by the owner's
accepted departure; the lock-file, VFS-validator and three minor findings
are fixed. One major remains: with the testing guide restored to `main`,
§5.4's red evidence for a fuzz target (a planted panic on the tracked
seed at the format's cap) cannot be met by a target rule 15 now requires
whose input has no format cap. Four new minors concern this record: the
earlier read's disposition count (five partly fixed, not four), the
lock-file search claim, the pin citation's end line, and "two follow-up
issues" where only one is still to be filed.

- **The controller's request and recommendation:** the controller first
  recommended deferring the major through the testing-automation issue,
  since no repository-automation fuzz target exists yet; the owner asked
  whether two more rounds should be given, and the controller recommended
  them, scoped: round 8 adds one sentence to rule 15 saying how a target
  with no format cap meets §5.4, and fixes the four minors and the
  cell-name follow-up's issue number; the same session verifies the
  round's diff only; round 9 only if that verification finds something;
  after round 9 minors are fixed and the rounds stop, and a major left
  is deferred through the testing-automation issue.
- **The owner's answer, verbatim, 2026-11-30:** "permit fix rounds 8 and
  9 on #267, scoped as planned and once they are done, we should
  probably try and wrap this session up and continue in a new one?"
- **What changed.** Rule 15 gains the sentence (a target with no format
  cap plants its panic on any of its tracked seeds, and its input bound
  is the one `engine_limit` returns); it narrows no existing duty of the
  testing guide. The four minors are fixed above in this record. The
  cell-name follow-up is #249, not #286 (Follow-ups).
- **Convergence.** Codex's majors on this change: 5, 4, 3, then 1 at the
  verification of round 7; the one left is the testing guide's cap seed,
  a consequence of restoring that guide in round 7.

### Fix round 9

The verification of fix round 8 (the same codex session, `fca5442..6dc3c8c`):
FAIL. The four minors are fixed. The major on §5.4's cap seed is partly
fixed, and the round's own sentence drew two majors: it read as if one
planted panic met §5.4, which also asks for a planted non-determinism;
and it applied to every target with no format cap, client targets such
as `ironafs-os_fdpass` (which has no `engine_limit` entry) included. One
minor: this record's opening still called round 7 the last.

Round 9, within the owner's permission for rounds 8 and 9, narrows the
sentence: it now sits in rule 15's item for repository-automation
targets, applies only to such a target whose format has no cap, keeps
both of §5.4's planted failures (shown on any tracked seed, since there
is no seed at a cap), and leaves the rest of §5.4 and §5.3 point 6
unchanged. The opening names each round's commits. The same session
verifies this round's diff only; after it, minors are fixed and recorded
and the rounds stop, and a major left is deferred through the
testing-automation issue (Follow-ups).

### Verification of fix round 9, and the stop

The same session verified round 9 (`6dc3c8c..a20a9ac`): FAIL. The
widening to client targets and the round-history minor are fixed, and
no new defect was found. One major is partly fixed: rule 15 now keeps
both of §5.4's planted failures for a repository-automation target whose
format has no cap, but testing D9 still sets a target's engine bound as
the message cap plus one, and covers every on-disk codec, the pin-file
parser among them, whose format has no whole-format cap. Rule 15 asks
such a target for an `engine_limit` bound, and nothing says how D9's
bound is computed without a cap.

The owner's permitted rounds are spent. As recommended and planned, the
major is deferred through the testing-automation issue, which settles
the testing guide's duties for repository automation, D9's bound for a
format with no cap among them; a refutation seat attacks the deferral
before it stands. No repository-automation fuzz target exists yet, so
no work in the tree is wrong under either answer; the issues that would
add one (#268, #270, #271) are to be blocked by it.

### The deferral to #288

The verification of fix round 9 left one major, D9's engine bound for a
format with no cap. The same gap holds D9's tracked seeds at the cap and
the cap plus one, which such a format cannot have; the whole-change read
at `aeaf1c5` found the record named only the bound (below). The deferral
covers both: #288's criterion 2 asks the new D9 text to state, for each
kind of format, the bound and the tracked seeds it requires. Tags: pre-existing in D9 (`main`'s "the message cap
plus one"), which fix round 7 kept by restoring the testing guide to
`main`'s text, and which round 1's "Fixed" disposition above had
overstated; kind, missing mechanism. The controller deferred it to #288
(above).

**The refutation seat.** A fresh DeepSeek session (`deepseek-flash`, max,
at `e36b6e4`) attacked the ruling, under the owner's departure, since
every available family has text in the change. The owner gave permission
for it to run at peak hours ("Run now", 2026-11-30). It ruled that the
deferral stands, with conditions: rule 15 states no bound for an uncapped
format, so it neither says anything wrong nor contradicts D9; the gap is
D9's and predates this change; no fuzz target in the tree, all three of
them client targets, is wrong under any plausible answer, and this
change's wording would not have to change. Its conditions, and how each
is met:

1. File the issue, put its number in this record and link it as blocking
   #268, #270 and #271 before this change lands: done (#288).
2. Make D9's decision general to any format with no cap, and link a
   future issue for the client's pin decoder (ADR 0004 O47.3) when one is
   filed: #288's Outcome covers any target whose format has no
   whole-format cap, and its header says the future link.
3. Tag the finding and correct the earlier "Fixed": done above.
4. Name the validator example for §5.4: #288 names #248's
   `ironafs-vfs_name_linux`.

**#288's brief review** (`docs/workflow.md` §3 step 3; two non-author
families on each revision, pinned by sha256 prefix):

| Revision | Seat | Result |
|---|---|---|
| 1 (`issue-testing-automation-v1`) | `glm-5.4`, high | FAIL, 5 majors, 9 minors (three of its premises false at source) |
| 1 | `deepseek-flash`, max | FAIL, 3 majors and 1 conditional major, 7 minors |
| 2 (`a39cacd0bcfc`), fix round 1, rescoped | `glm-5.4`, high | PASS, 4 minors and a note |
| 2 | `deepseek-flash`, max, by the owner's permission at peak hours | FAIL, 2 majors, 6 minors |
| 3 (`49be4082aaa8`), fix round 2 | `glm-5.4`, high, the same session | PASS, no findings |
| 3 | `deepseek-flash`, max, the same session, by the owner's permission at peak hours | PASS, 3 minors |

The three minors were fixed in revision 4 (`39110567302f`) and the rounds
stopped. The controller rejected one premise of a revision 1 finding on
evidence (ADR 0004 O47.3's "pin" decoder is the client's, not the test
cell's pin file); both seats agreed in their verifications.

### The whole-change read at `aeaf1c5`, and fix round 10

Fix rounds 7, 8 and 9 changed rule text after the last fresh read, at
`5e08f8f`, so §3 step 8 owed another. A fresh codex session
(`gpt-6.2-sol`, xhigh, read-only), under the owner's departure, read
`15e3f40..aeaf1c5` (candidate tree `1b30c79e`): FAIL. It found no input a
remote party can influence that the wording classes as trusted, confirmed
rule 1's worked examples against the code, and gave every finding of the
verifications of rounds 7 and 8 as fixed and round 9's as deferred to
#288.

| Finding | Origin and kind | Disposition |
| --- | --- | --- |
| Blocker: fix round 9 ran without renewed permission, although the verification of round 8 no longer showed convergence (§3 step 7: the controller asks again) | Fix round 9's process, other (merge gate) | No text can change it. The owner ruled it a recorded departure (below). |
| Major: the deferral names D9's engine bound but not its seed pair at the cap | The deferral's record, other (review record) | Fixed in "The deferral to #288": the deferral covers both, as #288's criterion 2 asks. The refutation seat's DeepSeek session, resumed, confirmed the deferral so widened: the seed pair is part of the same gap in D9 that predates the change, no work in the tree is wrong under any answer, and no condition changes. |
| Major: rule 15 tells an automation target to take seeds from its parser's fixtures, leaving a validator with no parser of its own (for example `compare_members`, `crates/xtask/src/cell/ca.rs`) without a stated source | Fix round 1's rule 15 item, contract | Fixed: the seeds come from the fixtures of the parser, decoder or validator the target covers. |
| Major: rule 9 names the client's persistent state, so the client's configuration files (`ironafs.toml`) are no longer plainly inside it, as `main`'s "on-disk formats" put them | Fix round 1's rule 9, contract | Fixed: rule 9 names the client's configuration and persistent state formats and says its formats include its configuration files. |
| Minor: the record's account of CI says the files `check-seams` reads come from the merged tree, which its source walk does not establish | Fix round 7's record, other (review record) | Fixed in the decision's account above. |
| Minor: the Credit section's account of retained wording stops at round 7 | Fix rounds 8 and 9's record, other (credit) | Fixed in Credit. |

- **Convergence note.** Codex's majors, read by read: 5, 4 and 3 over
  rounds 4 to 6; 1 after round 7; 2 and one partly fixed after round 8;
  one partly fixed after round 9; 3 and a process blocker at this read.
  The counts stopped falling after round 7; the kinds narrowed to one
  clause each in rules 9 and 15 and one point of this record.
- **The controller's request and recommendation:** rule round 9 a recorded
  departure, and permit one narrow fix round 10 (the rule 9 configuration
  clause, the rule 15 validator clause, the four record fixes, the
  refutation seat confirming the deferral's wider scope), then one fresh
  whole-change read; if that read finds any new blocker or major, stop and
  offer a split or parking rather than an eleventh round. Alternatives
  offered: park the change, or split rule 9's scope out of it.
- **The owner's answer, verbatim, 2026-11-30:** "rule #267's round 9 as a
  recorded departure, and permit fix round 10 on #267, scoped as
  recommended".

### The whole-change read at `0f738db`, and the parking

A fresh codex session (`gpt-6.2-sol`, xhigh, read-only), under the owner's
departure, read `15e3f40..0f738db` (candidate tree `ef478f2e`): FAIL. It
gave every finding of the read at `aeaf1c5` as fixed, and the blocker as
settled by the owner's ruling. New findings, all open:

| Finding | Origin and kind |
| --- | --- |
| Major: the deferral says no existing target is wrong under any answer, but `ironafs-os_fdpass` has no cap and no `engine_limit` entry, and the deferral's scope covers any format with no cap | The deferral's record (`aeaf1c5`), other (review record) |
| Major: the Follow-ups omit `check-seams`' Rust source reader (`crates/xtask/src/rust_source.rs`), whose source walk does not check that a file is committed | Pre-existing coverage, missing mechanism (a follow-up) |
| Minor: rule 1 says pinning or signing fixes which party supplied a field, which a digest pin or an index signature does not establish for each field | Fix round 4's rule 1, contract |
| Minor: the XDR target's doc comment says it checks every request against the memory budget; it sees the reservations the ledger let through | Fix round 2's doc comment, correctness |

The controller's reading, not yet put to a seat: the first is one missing
sentence (`ironafs-os_fdpass` takes its bound from #245's fixture cap,
which #288 keeps; the refutation seat said so); the second may not hold
under rule 1's gate condition, and would need a refutation seat.

- **Convergence.** Codex's majors after round 7: 1, 2 and one partly
  fixed, one partly fixed, 3, 2. They stopped falling, and each fresh read
  finds new points in text the previous round touched.
- **The controller's request and recommendation:** park the change until
  Gemini, the one family with no text in it, is available for the
  independent seat (about 2026-12-03); then one whole-change read by
  Gemini, and one fix batch for its findings and these four. Alternative
  offered: a record-and-minors fix round 11 and another fresh read.
- **The owner's answer, verbatim, 2026-11-30:** "park #267 until Gemini is
  back, and open #283's PR".

## Follow-ups

Coverage that rule 15 asks for and the code does not yet have is each
issue's to deliver, not this change's. Each issue below asks for property
tests as well as a fuzz target, or the reader already has property tests.

- #268. The test cell's readers of externally influenced input: its
  remote-output readers, the apt-derived pin reparse and the run-state
  reader, following up #47. Its outcome asks for deterministic
  properties and a fuzz path for each reader in scope.
- #270. The trailers reader's pull-request description path. Its outcome
  asks for deterministic properties and tracked seed replay.
- #271. The `cargo metadata` and JSON readers,
  `metadata::parse_workspace` and `json::parse`. Its outcome asks for
  deterministic properties and tracked seed replay.
- #249. The canonical cell-name validator, `CellName::new`, which reads
  untrusted octets. It has property tests (`tests/it/cell_name.rs`); the
  issue adds a target of its own, `ironafs-config_cell_name`, with the
  254- and 255-byte seed pair. #286, filed 2026-11-30 for the same
  target, duplicated it and is closed; #249's Re-check reads #286's
  reviewed brief for further acceptance detail.
- #247. The FUSE codec target, `ironafs-fuse_codec`, which ADR 0004
  O47.3 and `docs/specs/fuse-codec.md` §10.4 require. The codec has
  property tests (`tests/it/decode.rs`, fuse-codec §10.2). §10.4 still
  says the target is added when the fuzz crate lands (issue #45), which
  has landed. That line belongs to the target #247 adds, and #247 relies
  on #245 for the text: #245's reviewed diff rewrites fuse-codec §10.4
  and §13 Q5 to name `ironafs-fuse_codec` and its bound. This change
  does not edit it.
- #248. The Linux VFS name validator, `Name::new` through
  `linux::decode`, which FUSE LOOKUP reaches. It has property tests
  (`crates/ironafs-vfs/tests/it/name.rs`); #248 adds the target of its
  own that `docs/specs/vfs-contract.md` §10.4 requires,
  `ironafs-vfs_name_linux`, with boundary seeds and shared assertions.
  Filed 2026-11-29. Fix round 7 asked for a new issue here, to be
  listed as "[vfs name fuzz issue]"; the search before drafting found
  #248, so none is drafted.
- #288. The testing guide's D9 engine bound for any target whose format
  has no whole-format cap, and whether a reader's size gate counts as a
  cap; the reading of §5.1 point 6 and every item of §5.2.1 for a
  repository-automation codec; and §5.4's fuzz row, so that it agrees
  with rule 15 and every target has both planted failures in a form it
  can show. It also confirms the specification guide's citation rules
  keep the ADR-invariant traceability duty. Blocked by this change and
  #245; it blocks #268, #270 and #271. Filed 2026-11-30 with the owner's
  approval of its text.
- Owner. The one-line scope edit at `CLAUDE.md:17` for the `wire-format`
  skill is the owner's to make.

## Credit

Whose wording remains in the change:

- **GLM and DeepSeek:** the replacement wording they gave in the first
  review, which fix round 1 (`029445c`) wrote in; that commit's trailers
  credit them. Later rounds rewrote parts of it, but not all.
- **codex:** wording its refute-first attack supplied for rules 1, 9 and
  15, which the initial change (`5640397`) took in, and fix rounds 2 and
  3 (`0fa2d1d`, `6373aec`), which codex wrote.
- **Claude Code:** the initial change, and fix rounds 4 to 10,
  which it wrote in its own words, with no reviewer's wording; and fix
  round 1, which wrote in GLM's and DeepSeek's replacement wording
  (above) beside its own.

Under `docs/workflow.md` §2, a family with retained text cannot hold a
required seat. No family that wrote none of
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
  departure. No family that wrote none of the change has reviewed it.
  The whole-change read of §3 step 8, owed because the change went
  through three fix rounds, is the same review.
- **The judgement seat.** The owner's answer recorded under fix round 4
  seats a fresh DeepSeek session as the judgement seat under the same
  departure, though DeepSeek has retained text in the change.

```text
Class: P
Assisted-by: claude-code:claude-opus-5-5
Assisted-by: codex:gpt-6.2-sol
Assisted-by: glm:glm-5.4
Assisted-by: deepseek:deepseek-flash
```

No `AI-Reviewed-by` line is in the block yet. GLM's and DeepSeek's last
verdicts are at `0fa2d1d`; fix rounds 3 to 5 changed the text since,
partly in reply to the other seat's findings, so neither verdict covers
the final tree under ADR 0002.

The line proposed is `AI-Reviewed-by: codex:gpt-6.2-sol`, for the
owner's ruling, if the fresh whole-change read after fix round 10 passes
on the final text; fix round 10 changes rule text, so no earlier codex
verdict covers the landed tree. Whether a verdict from a family with text
in the change, seated by the owner's departure, earns the line is the
owner's to rule. Without any line, the trailer check on `main` fails for
a class P change.

Written by codex:gpt-6.2-sol for the maintainer, with edits from claude-code:claude-opus-5-5.
