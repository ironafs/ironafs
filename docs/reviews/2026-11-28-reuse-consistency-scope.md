<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the consistency pass's scope and the whole-change read

Class P. Branch `reuse-consistency-scope`, pull request #216, base
`6bb9afdab0af55e234cb41bf5a85b93984aed224`.

## What the change does

- The consistency pass (`docs/workflow.md` §3a, steps 4 and 5, the
  `rust-review` and `review-lanes` skills, `CLAUDE.md`) covers every file
  with logic, workflows and operational configuration included, inventoried
  by path and changed site.
- Entry points implementing the same input contract share a reader, or a
  CI-run test checks each against the expected outcome; workflow steps doing
  the same job are each checked against their expected success and failure
  behaviour.
- Step 7 defines one fix round per set of fixes and the acceptance evidence
  each fix gives its verifying seats.
- Step 8 adds a whole-change read: after a merge of `main` once substantive
  review began, or after two completed fix rounds, a required seat reads the
  change from the target base to the candidate squash tree in a fresh
  session. It is a merge gate beside ADR 0002's credit rule, which is
  unchanged.

## Why: the evidence

All EXECUTED by the controller on 2026-11-28 at `6bb9afd`, macOS.

- **Scope.** The pass's commands and the lane brief read `crates/` only.
  `.github/workflows/ci.yml` has 720 lines and 63 `run:` steps outside it.
  Of its fifteen steps that capture a log for later checks, eight can exit
  before printing the log (followed up as a separate issue).
- **Recording.** Of the 25 merges touching `.rs` files from `98d0f24` to
  `6bb9afd`, nine have review records that mention no consistency pass
  (`21f46b1`, `5148f75`, `86c78e4`, `98d0f24`, `b260ec7`, `bd39ce3`,
  `c83a5bc`, `da138be`, `fad7ace`), and two describe one without naming its
  seat (`a460cc4`, `c6c0bf9`). A rescan of them is separate work.
- **Known misses.** Copies reviewers caught after the author's check, from
  `docs/reviews/`: `b43457a`, `16f526e`, `4d9bfe5`, `0f3623d`, `492f218`
  (functions); `4c8a947`, `a2b77fb`, `20770d7` and `6fc4ccf`, `7adedc0` and
  the fdpass fuzz types (an inline predicate, closures, a `const` list,
  constants and types). Five of the ten are not functions, and the
  inventory lists functions only.
- **Tools.** On the pre-fix trees of the six function cases, a report-only
  token-similarity comparison of functions within one crate listed the
  original beside the copy for four, a fifth only at its lowest threshold,
  and none of the non-function cases. `jscpd` 5.4.3 (token mode, and
  `--similarity` at 0.85 and 0.5) listed none of the six: its default
  50-token minimum hides short copies, and `--similarity` skips test files,
  where four of the six live. Neither tool decides anything; §3a keeps "No
  tool replaces the pass". The report the project will use is #149's.
- **Delta reviews.** #136's row 23 passed four review rounds; a later merge
  of `main` brought an amended row the code did not follow, and only a read
  of the whole diff found it (`docs/reviews/2026-11-21-m2a-57-os-part-e.md`).
  ADR 0002 already ends a seat's credit at a non-fix change, but nothing
  required that the final verification read the whole change, and it had
  been run as a delta.

## The draft text's review, before the commit

The text was drafted by the controller (Claude) and reviewed as a draft
before it was committed. Every verdict below is a document review: recorded
"uncalibrated on IronAFS", since no document-review calibration has passed
here (#48's document exercise was inconclusive). Quota headroom: not
reported by either lane.

| Round | Seat | Served model, effort, route | Input | Verdict |
|---|---|---|---|---|
| 1a | refute-first research seat | `glm-5.4` high; capped at 90 turns, resumed in the same session for its verdict | draft v1 | 12 findings: 5 major, 7 minor |
| 1b | focused pass | `gpt-6.2-sol` high, codex CLI, read-only, on a snapshot of tracked files | draft v2 | FAIL: 1 blocker, 7 majors |
| 2 (fix round 1) | the same GPT session, resumed | as 1b | v2 to v3 diff | FAIL: 2 fixed, 6 partly; 4 new majors, 1 minor |
| 3 (fix round 2) | the same GPT session, resumed | as 1b | v3 to v4 diff | FAIL: 10 of 12 fixed; 2 majors |
| 4 (fix round 3) | the same GPT session, resumed | as 1b | v4 to v5 diff | PASS, no findings |

An attempt of round 1b on the OpenAI API route did not run: the account had
no credit (HTTP 429), and no request was served. The codex CLI route was
used throughout.

**Findings and dispositions.** Every finding was checked at its source and
fixed; none was refuted.

- Round 1a (GLM), origin: draft v1. Majors: the recount of unrecorded merges
  (kind: other, the evidence); a whole-change read that would push most
  changes past the stop rule, and rested on a merge case (contract); edits
  that left the skills and ADR 0002 inconsistent (consistency between
  parts); private tooling named in a public rule (contract); and the sibling
  evidence (other). Minors: scope by kind of file, bounded reading, labels,
  the rescan's record and comparison, a declared ignored-test check, and the
  home of the tool's scope. All applied in v2; GLM's proposals were
  rewritten by the controller, so none of GLM's text is in the change.
- Round 1b (GPT), origin: draft v2. Blocker: the whole-change read sat
  inside step 8's "if none does", so a seat that kept credit through two
  verified fix rounds never triggered it (correctness). Majors: the
  post-merge re-check could patch a contradiction instead of stopping under
  step 3; fix-round counting and the minor-fix exemption used different
  rules; the red-run gate ignored rule 15's other kinds of evidence; the
  lane and landing skills kept the old gates; the scope put
  `.claude/settings.json` and fuzz targets on the wrong side; an in-scope
  diff could give an empty inventory; two equally wrong readers could agree
  (contract). Fixed with the seat's replacement text.
- Round 2, origin: introduced by fix round 1 or partly fixed. The read
  covered the head, not the candidate that lands; the lane's stop rule
  conflicted with the read; one fix batch verified by two seats could count
  twice; the checklist dropped "reuse or extract"; sibling workflow steps
  could agree while both wrong (contract); rule 15's new-API baseline was
  missing (minor). Fixed with the seat's replacement text.
- Round 3, origin: introduced by fix round 2. The rewritten stop rule
  dropped its blocker and major condition; the landing checklist demanded
  exact pins where step 8 allows carrying the read forward (contract). Fixed
  with the seat's replacement text in fix round 3.

**Convergence note.** GPT seat: blockers 1, 0, 0, 0; majors 7, 5, 2, 0. The
last two majors were introduced by fix round 2, and the kinds narrowed from
missing rules to consistency between parts of the text. Fix round 3 was
past the second: the controller asked, with this note, recommending one
scoped round that applied the seat's two replacement texts verbatim and was
verified on that diff only. The owner's answer, 2026-11-28: "permit fix
round 3 on the reuse-system proposal". The controller checked the note
before that round.

## The committed change's review

The committed text applies the reviewed draft (v5) with four wording
departures, named here: step 8's squash-merge clause is its own sentence so
the new paragraphs sit before it; step 7 gains a pointer to step 8 (asked
for in round 1a, dropped in round 1b's rewrite); `review-lanes` item 1
folds the two new range cases into its sentence; the `rust-review`
description places "Rust-specific checks apply where relevant" before its
triggers.

| Seat | Served model, effort | Range | Verdict |
|---|---|---|---|
| first reviewer (§2: Claude and GPT wrote the change, GLM wrote none of it) | `glm-5.4` high, uncalibrated on IronAFS for document review | `6bb9afd..cb2f7e3` | PASS, 6 minors |

GLM reviewed draft v1 (round 1a); none of its text is in the change.

Its six minor findings, each origin: this change, all fixed in `406fcd8`
(the seat's own minors, recorded fixes under ADR 0002):

1. The first-pass commands still read `crates/` only, missing the fuzz
   targets §3a names (consistency between parts): they read `crates/ fuzz/`.
2. The lane skill's record checklist named neither each fix's acceptance
   evidence nor the read's pins, and said "pinned range" where step 8 pins a
   base, a head and a tree (consistency between parts): both added, and
   "pins".
3. `docs/reviews/README.md`'s format was stale in the same way (a change
   fixes what it makes stale): both added.
4. "The whole-change read follows the latest merge of `main`" contradicted
   the carry-forward that follows it for a clean merge (contract): the
   sentence is removed, and the carry-forward rule decides.
5. Step 7's pointer did not say whether the whole-change read may stand in
   for a fix round's scoped verification (contract): it says it never does.
6. The lane brief carried only the inventory half of §3a's rule for prose
   that changes a contract (consistency between parts): it names what the
   prose governs and asks for the check against each.

Its uncertain items, with the controller's disposition:

- Which pin runs the whole-change read: none is named; it is a required
  review, so the class's row of §2's routing table applies. No change.
- How the candidate squash tree is derived: `land-change` already checks
  the base, head and message before a squash merge. No change in this
  change.
- A class E part split from a class I parent: §3 step 7's split rule gives
  each part its own class, so a class E part has no read. No change.
- If `main`'s ruleset requires an up-to-date branch, the post-merge trigger
  fires for most pull requests: true, and intended; after the first such
  read, a clean merge is carried forward with its recorded basis.
- §3a's claim that a partial copy scores low: the measurement above
  supports it for IronAFS's cases.

## Evidence at the head

- EXECUTED (2026-11-28, `406fcd8`, macOS): `cargo fmt --all --check` and
  `reuse lint` pass; at `cb2f7e3`, `cargo clippy --all-targets --workspace
  --locked` passes. No Rust changes.
- EXECUTED: a search of the tree for each replaced claim finds no stale copy;
  the remaining `if none does` (the credit gate) and §3a's "No reliable
  automatic duplicate detection" are kept on purpose.
- PROPOSED: CI at the final head.
