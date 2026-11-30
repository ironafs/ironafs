<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for the scope of fuzzing in the coding standards

Class P. Branch `standards-fuzz-scope`, first based on `f410fc4`. Two
merges of `main` moved the base: `c211a60` merged `e4cb3d5`, and
`8d22c8c` merged `15e3f40`, so the base is now `15e3f40`. The initial
change is `5640397`. Fix rounds 1, 2 and 3 are `029445c`, `0fa2d1d` and
`6373aec`. Fix round 4 is `4749aef`; it answers the whole-change read
made at `6109524`, and `b0cdabd` records that round's verification. Fix
round 5 is the commits after `8d22c8c`.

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
  change, the change's files are untrusted to it. One externally
  influenced field makes the reader untrusted. A package's name, version
  and checksum are committed fields when the reader takes them from the
  committed lock file itself. The reader of `cargo metadata`'s report is
  untrusted, with `--locked` or without it, because the report carries
  fields of registry packages' own manifests.
- Rule 9 covers wire formats and the shipped client's persistent state
  formats. Those formats have a specification, golden vectors and a fuzz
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
| Whole-change read (§3 step 8), independent seat by the owner's departure | `codex`, fresh session | `gpt-6.2-sol`, xhigh | base `e4cb3d5`, head `6109524`, tree `bc32ad7e` | FAIL, 1 blocker, 4 majors, 3 minors |
| Judgement seat on the read's blocker, by the owner's departure | `deepseek`, fresh session | `deepseek-flash`, max | the blocker at `6109524` | C, a narrower point, major |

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
nothing from planting input for it. Fix round 4 follows the ruling as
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

Each round closed what it was given and opened points in the text it
wrote, the case §3 step 7's stop rule names.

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
  without conflict (`main` changed only §5.1's sentence on ADR 0004 C4).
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

## Follow-ups

- #TBD. Fuzz the test cell's remote-output readers, its apt-derived pin
  reparse and its run-state reader, following up #47.
- #TBD. Fuzz the trailers reader's PR-body path.
- #TBD. Fuzz the `cargo metadata` reader, including
  `metadata::parse_workspace` and `json::parse`.
- #TBD. Fuzz the canonical cell-name validator, `CellName::new`, which
  rule 15 requires since it takes untrusted octets. The decision needed:
  a target of its own, or `ironafs-config_syntax` extended with tracked
  seeds that reach it and an assertion of its invariants; and
  `docs/specs/config-syntax.md` §9 and §10 brought to name the target.
  The issue's brief is drafted; the issue is filed, with the owner's
  approval of its text, before this change lands, and `#TBD` stays here
  until then.
- #TBD. The owner decides the one-line scope edit at `CLAUDE.md:17` for the
  `wire-format` skill.

## Credit

Whose wording remains in the change:

- **GLM and DeepSeek:** the replacement wording they gave in the first
  review, which fix round 1 (`029445c`) wrote in; that commit's trailers
  credit them. Later rounds rewrote parts of it, but not all.
- **codex:** wording its refute-first attack supplied for rules 1, 9 and
  15, which the initial change (`5640397`) took in, and fix rounds 2 and
  3 (`0fa2d1d`, `6373aec`), which codex wrote.
- **Claude Code:** the initial change, fix round 1, and fix rounds 4 and
  5, which it wrote in its own words, with no reviewer's wording.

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

No `AI-Reviewed-by` line is proposed yet. GLM's and DeepSeek's last
verdicts are at `0fa2d1d`; fix rounds 3 to 5 changed the text since,
partly in reply to the other seat's findings, so neither verdict covers
the final tree under ADR 0002. The codex session's verification of fix
round 4 failed. Credit waits on the fresh whole-change read after fix
round 5, under the owner's departure, and the line it earns, if any, is
added with that result.

Written by codex:gpt-6.2-sol for the maintainer, with edits from claude-code:claude-opus-5-5.
