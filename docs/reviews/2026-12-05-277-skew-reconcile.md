<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the keepalive and wire-time drafts reconciled with the landed skew rule (#277)

Issue [#277](https://github.com/ironafs/ironafs/issues/277). Class S: the
keepalive specification decides when cached data is served without
revalidation and what a server's untrusted time may change, and the wire
time table converts every time a fileserver states. The two drafts quoted
ADR 0004's O12, point 2, and O40, point 2, as they stood before the
amendment of 2026-11-21 and treated that amendment as pending. The change
applies the landed O12 (points 1, 2, 4 and 5), O40, point 2, and O50,
points 1 and 3, to `docs/specs/keepalive-and-server-time.md`,
`docs/specs/wire-time.md` and their two rows in `docs/specs/README.md`.
The branch starts from `main` `911c21e4`; the issue cites `eaab3eb`.
Before its pull request it merged `main` `5223376e` (#177, #231, #226 and
#227 had landed) as `268ebb43`, with no conflict. `main` changed no ADR,
no specification and no file of this change but the review index, so no
contract it relies on changed, and its own diff against `main` is line
for line the reviewed diff `911c21e4..2c883806`. Under `docs/workflow.md`
§3 step 8 the whole-change read below still covers the candidate and is
not repeated. It later merged `main` `44e3d530` (#230: `ironafs-xdr`'s
`decode.rs` and its review record) as `3cf4b758`, with no conflict and
again no ADR, specification or file of this change but the review index;
the same holds.

## The change

- **Commits:** `660dfad1` (the keepalive specification and its index
  row), `ffab2236` (the wire time table and its index row), `c2038b59`
  (fix round 1), `588d4f1c` (fix round 2), `7ce49352` (this record and
  the two specifications' links to it), and the commit that fixes the
  whole-change read's four minor findings and adds that read here. All written by
  `claude-code:claude-opus-5-5`.
- **What it decides, at the head:**
  - `afs status` shows no skew. Per server key it shows the revalidation
    mode, defined here as the count of entries in each serve branch of
    `callbacks.md`, 5.6, point 5, and suspect; in the administrator's
    projection also the keepalive's trust, its remaining time and the
    last raising reply. In the user projection, per-server state only as
    the caller's own credential context observed it (O12, point 1).
  - `afs diagnose` in the administrator's projection: per key, whether
    keepalives earn trust, the failures and the last failed outcome (an
    `Aborted` with its code's value class, no cause named), and the skew:
    "not measured", its reason and no value while the evidence gate is
    closed; once open, the measured sample, warned on strictly above
    `ka.skew.warn` (60 s; exactly 60 s is no warning). In the user
    projection: only the caller's own cells, servers and keys (O12,
    point 5), none of the keepalive's machine-wide state, and no skew
    result for any key.
  - The evidence gate keeps three independent qualifications under
    N31: the procedure number (UNVERIFIED), the reply's time field
    (MISSING) and unauthenticated availability (MISSING). A keepalive
    that raises trust, a qualified number, or the amendment itself
    qualifies none of the others. The landing of the amendment is
    evidence for no wire fact.
  - The KDC check is `afs diagnose tokens`'s (O12, points 2 and 3; O50,
    point 3). Q7 no longer moves the fileserver check to M2b.
  - KA15, KA16 and the new KA23 test the status, "not measured" and
    projection contracts; KA18 and KA19 state their inputs (the
    server's offset, read instant and round trip) apart from the
    expected measured sample, and KA19 covers exactly 60 s, 60 s and
    1 ns, both signs, the round-trip limit and the event rate.
  - The keepalive specification's section 11 copies the landed O12, O40
    and O50 triggers, and wire-time's copies O40's (the only one of the
    three it rests on); both drop the trigger on #53's acceptance, which
    fired; the source rows and
    index rows cite the amendment by its date in ADR 0004's "Review".
- **Unchanged:** O40, point 2's conversion at receipt (wire-time 5.3,
  point 9); the clock, trust and promise-lifetime bounds of the
  keepalive specification's 5.7, points 5 and 6, and WT5's bound
  cells; every UNVERIFIED and MISSING label; the test-cell cases TK1 to
  TK4; the converter-entry rule; both status lines (`draft
  (2026-11-21)`).

## Seats

The plan and the edits are Anthropic's (`claude-code:claude-opus-5-5`).
The issue's body, which lays out the reconciliation's outcome and
contracts, was written by OpenAI (`codex:gpt-6.2-sol`), so GPT held no
required seat on this change (controller decision D6). The reviewing
families wrote none of the plan, the edits or the issue.

| Round | Seat | Served model, effort | Range or artefact | Verdict |
|---|---|---|---|---|
| Criterion 1 | Plan review before any edit, research mode with read access | `glm:glm-5.4`, high | plan revision 1, sha256 `b40821c7…`, at `911c21e4` | PASS, ten minor findings (F1 to F10) |
| Review 1 | First reviewer | `glm:glm-5.4`, high | `911c21e4..ffab2236` | PASS, five minor findings |
| Review 1 | Second family | `deepseek:deepseek-flash`, high | `911c21e4..ffab2236` | PASS, one minor finding and three uncertain items |
| Review 1 | Security review | `gemini:gemini-4-carbon-medium` | `911c21e4..ffab2236` | FAIL, one major finding |
| Review 2 (fix round 1) | Verification at each finding seat | the three seats above | `ffab2236..c2038b59` | DeepSeek PASS, no findings; GLM PASS, its five fixed, one new minor; Gemini, its major closed, one new minor |
| Fix round 2 | none | | `c2038b59..588d4f1c` | not verified: only minor findings remained, so under the stop rule they were fixed, recorded here, and review stopped |
| Whole-change read (`docs/workflow.md` §3, step 8) | Required seat, fresh session, with the consistency pass as a named item | `glm:glm-5.4`, high | `911c21e4..7ce49352`, the whole substantive diff | PASS, four minor findings |
| Fixes of the whole-change read | none | | the commit after `7ce49352` | not verified: minor findings only; under the stop rule they were fixed, recorded here, and review stopped |
| Final verification | Second family, review mode, at the controller's request | `deepseek:deepseek-flash`, high | `c2038b59..2a559dc0`: fix round 2, this record and the whole-change read's fixes | PASS, no findings |
| Final security verification | Security, inlined, no tools, at the controller's request | `gemini:gemini-4-carbon-medium` | `c2038b59..4180fd62`: its own minor's fix and everything after it | PASS, no findings; 3,604 thinking tokens, low beside its earlier reviews, so the second family's PASS over the same changes is the corroboration |
| Pre-landing public text 1 | Public text, inlined, no tools (the owner's Neon High direction) | `gemini:gemini-4-neon-high` | the pull request body and handoffs at `ce439c1b`, with this record and the specification diff | FAIL, one major and six minor |
| Pre-landing public text 2 | Public text, research mode | `deepseek:deepseek-flash`, high | the same | FAIL, three major and two minor |
| Pre-landing fix verification | Each seat's own findings, same session (DeepSeek) and inlined (Neon) | `deepseek:deepseek-flash`, high; `gemini:gemini-4-neon-high` | `ce439c1b..33cf76c9` and the new body | DeepSeek: its five fixed, KA23 unchanged in meaning, three new (record bookkeeping); Neon: two minor left |
| Pre-landing final verification | DeepSeek, same session | `deepseek:deepseek-flash`, high | `33cf76c9..0bed37d4` and the new body | FAIL, one new minor: this row said "see below" instead of a verdict (fixed here: the verdict is this cell). It also said 148 hits is an off-by-one for 147; refuted by execution: the search gives 147 at `2c883806` and `ce439c1b`, 148 at `c41cdd5f`, after KA23's new clause, which contains "skew". The rest fixed. Under the stop rule, review of this batch stopped. |

No lane reports quota headroom ("not reported").

## Findings

### Criterion 1: the plan

All ten were minor and all were applied in plan revision 2 (sha256
`2d1146bd…`), whose section 8 maps each to its change.

| # | Finding | Origin, kind | Disposition |
|---|---|---|---|
| F1 | The O50 cite started a line late, and "the second" bullet was ambiguous against the ADR | plan r1; other | Cite and wording fixed. |
| F2 | O12, point 3, elided without a marker | plan r1; consistency between parts | `[…]` and a note added. |
| F3 | Search hits missing from the plan's list of unchanged sites | plan r1; other | Listed; none needed a change. |
| F4 | KA19's timing between steps and its clock kind unstated | plan r1; contract | Stated. |
| F5 | Q7 named only O40's "rules out" branch | plan r1; consistency between parts | "Establishes" added. |
| F6 | The section 9 O12 row claimed more than 5.9 keeps | plan r1; consistency between parts | Narrowed to the keepalive's part. |
| F7 | A placeholder link in section 14 | plan r1; other | Links added with this record. |
| F8 | Departure 1's reason skipped O12, point 1's "and counters" | plan r1; other | Reason extended. |
| F9 | KA18 conflated the server's offset with the measured D | pre-existing; contract | Restated as KA19 does. |
| F10 | Task ids in specification bodies (README) | plan r1; other | Dated ADR pointers used; no "#53" remains in either specification. |

### The change

| # | Seat | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|---|
| 1 | Gemini | major | `afs diagnose` exposed machine-wide per-key keepalive state (trust earned, failures, last failed outcome, sample age, keys the caller never used) in the user projection, against O12, point 1; the section 9 row's O12, point 5, claim was untested. | introduced by the change; contract | Fix round 1: the keepalive's state is administrator-only in both commands; the user projection of `afs diagnose` is scoped to the caller's own cells, servers and keys (O12, point 5); KA23 added and cited. Verified closed by Gemini. |
| 2 | DeepSeek | minor | The O12 points 1, 4 and 5 row cited KA15 and KA16, neither of which tests `afs diagnose` in the user projection. | introduced by the change; consistency between parts | Fix round 1, with 1: KA23. Verified by DeepSeek. |
| 3 | GLM | minor | The user projection of `afs status` was narrowed below O12, point 1; KA15's "after a sample" half could not run in this version. | introduced by the change; contract | Fix round 1: the user sees callbacks held, the revalidation mode over its own entries and the last contact and round trip of its own calls; KA15 rewritten. Verified by GLM. |
| 4 | GLM | minor | A mixed revalidation mode (after a lowering and a later raise) had no output; `callbacks.md` 5.9 defines no "revalidation mode". | pre-existing; contract | Fix round 1: the mode is defined as the count of entries per serve branch of `callbacks.md`, 5.6, point 5, and suspect, each count shown. Verified by GLM. |
| 5 | GLM | minor | 5.6, point 8, and section 7, point 5, said `afs diagnose` names the cause of an "unknown procedure" server, which point 8 forbids. | introduced by the change; consistency between parts | Fix round 1: the three sites show `Aborted` with the code's value class and name no cause. Verified by GLM. |
| 6 | GLM | minor | KA19 step 9's S column read "none", though the server states a time. | introduced by the change; correctness | Fix round 1: S = w1 + 62 s; no sample is taken. Verified by GLM. |
| 7 | DeepSeek (uncertain item) | minor | KA19's step 5 had to be more than `ka.skew.event_min` after step 3 while each step was "the next keepalive". | introduced by the change; consistency between parts | Fix round 1: the schedule is stated (the keepalives between steps 4 and 5 repeat step 4); every row recomputed. Verified by GLM and DeepSeek. |
| 8 | GLM; DeepSeek (two uncertain items) | minor | Traceability lists incomplete: both D3 "used in" cells; wire-time's D1 and index row omitted O12; the keepalive index row omitted O50, point 3; wire-time's section 9 skew row cited KA16 only. | introduced by the change; consistency between parts | Fix round 1: all lists completed. Verified by GLM and DeepSeek. |
| 9 | Gemini | minor | Whether a key has a skew sample, and its warning bucket and sign, are machine-wide (samples come only from keepalives), yet the user projection showed them; KA23 had no gate-open case. | introduced by fix round 1; contract | Fix round 2: the user projection shows no skew result for any key ("not measured" with its reason while the gate is closed; once open, the same line for every key: the check is in the administrator's projection); KA23 gains the gate-open case; the section 9 row says so. Not verified (stop rule). |
| 10 | GLM | minor | The user projection's result strings hard-coded "60 seconds" instead of keying on `ka.skew.warn`. | introduced by fix round 1; contract | Fix round 2: every threshold wording names `ka.skew.warn`, except the quoted ADR text and KA19, which states the value it assumes. Not verified (stop rule). |

### The whole-change read

| # | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|
| W1 | minor | KA23's gate-open case attributed X's IPv4 sample to "B's keepalives", though keepalives belong to no context and B never called X over IPv4. | introduced by fix round 2; consistency between parts | Fixed, first in the reviewer's words; since those words would have made GLM a writer of the change (ADR 0002), the controller rewrote the clause in its own words in the pre-landing fix batch below: "after X's IPv4 key holds a skew sample in warning, taken by the keepalives that A's call made due there". Verified there. |
| W2 | minor | Wire-time 5.5 said both extra qualifications are "needed before any reply is read", but the gate bars only reading the reply's time; the reply is decoded and raises trust regardless. | introduced by the change; contract | Fixed: "before any reply's time is read". Not verified (stop rule). |
| W3 | minor | This record said both section 11s copy the O12, O40 and O50 triggers; wire-time's copies O40's only. | introduced by this record; other | Fixed: the record says what each copies. Not verified (stop rule). |
| W4 | minor | `callbacks.md` 5.9's `afs status` bullet shows `trust`, `hold` and the last advance and lowering with no projection, while the keepalive specification now puts that state in the administrator's projection under O12, point 1; its D4 row still cited `callbacks.md` 5.9 without saying so, and the consistency pass named no such departure. | introduced by the change (fix round 1); consistency between parts | `callbacks.md` is outside this change's contract files and is not edited. The departure is named below; the keepalive specification's 5.9 carries a "Queued for callbacks.md" note, as wire-time 5.5 records its open items, and its D4 row annotates the reference. Not verified (stop rule). |

Two fix rounds. The trend at the seats: blockers and majors 0, 0, 1 at
review 1, then 0 at review 2; minors 5 (GLM) and 1 (DeepSeek) at review
1, then one each from GLM and Gemini, both introduced by fix round 1 and
both about the user projection of `afs diagnose`. Only minor findings
remained after fix round 1, so fix round 2 fixed them and review stopped.
Because the change completed two fix rounds, `docs/workflow.md` §3, step
8's whole-change read in a fresh session followed: PASS with four minor
findings, fixed as above and, under the stop rule, not verified again.
Review rounds stopped there under the stop rule. The whole-change read
covered fix round 2's diff in full; DeepSeek's final verification of
`c2038b59..2a559dc0` covered fix round 2 and these fixes, PASS, no
findings; and Gemini's final security verification later covered its own
minor's fix (seats table).

## Evidence

- **Re-check (step 1).** Between `eaab3eb` and `911c21e4` the cited
  ADR text and both specifications changed only by ADR 0007's notes,
  and `docs/specs/README.md` gained rows for other specifications
  (both #277 rows unchanged); every line the issue cites
  moved by a fixed shift with its text unchanged, and the issue's
  search gives the same hits at both revisions apart from line
  numbers. No contradiction between the landed ADR text and the issue.
- **The issue's search** (`git grep -nE
  'O12|O40|O50|#53|WT5|KA15|KA16|KA19|KDC|skew'` over the two
  specifications and the README): 107 lines at `eaab3eb`, 107 at
  `911c21e4`, 144 at `588d4f1c`. Each hit at `588d4f1c` is a site of
  the trace below or one checked and left unchanged; no `#53` remains
  in either specification.
- **Site trace.** Every expected site, by file and section or row,
  with its result at the candidate: both section 1 premises; the
  keepalive scope and KDC bullets; 5.2's `ka.skew.warn` row; 5.6,
  point 8; 5.7, points 1, 3 to 7; 5.8; 5.9's revalidation mode,
  machine-wide state, `afs status` and `afs diagnose`; section 6,
  point 7; section 7, point 5; the section 8 and section 9 rows of both
  specifications; KA15, KA16, KA18, KA19, KA23, TK1 and 10.6; both
  section 11s (the #53 trigger retired in both); both D1 and D3 rows;
  the keepalive Q7 and wire-time Q3 and Q4; wire-time section 3,
  points 1 and 2, WT5 in 5.1.1 and 5.1.2, 5.3, points 5 and 9, 5.4,
  point 4, and 5.5; both section 14s and status lines; both index
  rows. Each ADR passage quoted in either specification matches
  `docs/adr/0004-architecture-3-operations.md` at `911c21e4` word for
  word.
- **KA19's arithmetic**, under 5.7, point 3, with g = 1 s, recomputed
  at each fix round: the measured samples are 59, 60, 60 s and 1 ns,
  61 (repeated to step 5), 60, −60, −61, 60, none, 0 seconds, with
  events at steps 3 and 5 only. KA18: −600 s and D = 600 s.
- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, at `588d4f1c`: `git diff
  --check 911c21e4..HEAD` clean; `reuse lint` compliant (706 of 706
  files); `cargo xtask check` exit 0, 1,518 tests passed. At `ffab2236`
  and `c2038b59` the same checks passed, with 1,518 tests at each.
- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, on the final tree (this
  record with the whole-change read's fixes): `git diff --check` clean;
  `reuse lint` compliant; `cargo xtask check` exit 0, 1,518 tests
  passed.
- CI on the pull request supplies the hosted checks.

## The consistency pass

The consistency pass (`docs/workflow.md` §3a) was a named item in GLM's
review brief and in the whole-change read's brief. The author's
inventory is the site trace above: every changed site in the two
specifications and the README, compared with its neighbours.
The citation form reuses the dated ADR pointer; the revisit triggers
are copied word for word as the other specifications copy theirs; the
new test KA23 follows KA15's and KA16's shape. Departures, each named
in the plan and accepted at criterion 1: consecutive failures leave
`afs status` for `afs diagnose`; the keepalive's state is
administrator-only; Q7 no longer names a later phase; the keepalive
index row lists O12, point 3, and O50, point 3, as cited for the KDC
check rather than implemented. One more, reported by the whole-change
read (W4): `callbacks.md` 5.9's `afs status` bullet lacks the projection
qualifier the keepalive specification now applies under O12, point 1.
It is outside this change's files, queued for `callbacks.md` in the
keepalive specification's 5.9 and annotated in its D4 row.

## Pre-landing fix batch

Before the pull request, the branch merged `main` (above), and the pull
request body and the handoffs below had two public-text passes over
`ce439c1b`: Gemini `gemini-4-neon-high` (inlined, no tools; the owner's
Neon High direction of 2026-12-05) FAIL, one major and six minor;
DeepSeek `deepseek-flash` high (research mode) FAIL, three major and two
minor. Confirmed at source and fixed in one batch:

- The body's evidence said the checks ran "at the head", though the head
  had since merged `main`: it now names `588d4f1c` and the final pre-merge
  tree, and the post-merge run below. Its hit count is given at the head
  (148, after this batch's KA23 wording, which contains "skew"); 146 at
  `7ce49352` is correct but stale.
- The body said the fix round 2 fixes were "not verified again", while
  the final DeepSeek and Gemini verifications below covered them: it now
  says review stopped under the stop rule and the later verifications
  covered those fixes. The Gemini verification's low thinking count and
  DeepSeek's corroboration are stated.
- The body's file list omitted `docs/reviews/README.md`; it said the
  change's own diff was unchanged by the merge, though this record gained
  a paragraph on the merge: it now says the specification diff was
  unchanged by the merge, and that this batch's KA23 rewording is the one
  specification edit since, verified below.
- The #81 handoff said O50, point 3 was applied and that every listed
  point was amended on 2026-11-21: it now gives which points were amended
  and that O12, point 3 and O50, point 3 are cited for the KDC check,
  which is not this specification's; and it adds the gate-open halves of
  KA15 and KA23 to what is still due.
- KA23's gate-open clause (W1) was the reviewer's own words, which would
  have made GLM a writer of the change; it is now the controller's own
  wording, with the same meaning.

Verification of this batch, over `ce439c1b..33cf76c9` and the new pull
request body, each seat in its own session: DeepSeek found its five
findings fixed and KA23's new clause the same in meaning (same key,
sample and cause) and no longer the reviewer's text, and raised three
more on this record's bookkeeping; Gemini Neon High found its findings
fixed but two (the hit count after the rewording, and the claim that the
specification diff was unchanged), both minor. All five were fixed in
`0bed37d4`; DeepSeek's verification of that fix is in the seats table.

- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, after the merge of `main`
  (`ce439c1b`): `cargo xtask check` exit 0, 1,568 tests passed; `reuse
  lint` compliant.

## Handoff (not posted)

Drafted for the pull request's landing; each is posted only with the
owner's approval of the merge.

For #81:

> #277's reconciliation landed in [merge commit]. This draft
> specification now applies ADR 0004's O12 (points 1, 2, 4 and 5), O40,
> point 2, and O50, point 1 (O12, points 1 and 2, O40, point 2, and O50,
> point 1, as amended on 2026-11-21), and cites O12, point 3, and O50,
> point 3, for the KDC check, which is not this specification's: `afs
> status` shows no skew; `afs diagnose` says "not measured" with its
> reason and no value while 5.7, point 1's gate is closed, and warns
> only above `ka.skew.warn` of measured absolute skew; the keepalive's
> state is in the administrator's projection only. Still due here: the
> capture-backed version, which decides whether M2a measures skew, from
> qualified evidence for the procedure number (UNVERIFIED), the reply's
> time field (MISSING) and unauthenticated availability (MISSING),
> through TK1 to TK4 (blocked by #51 and #47); KA18 and KA19, and the
> gate-open halves of KA15 and KA23, under that version; and the simulator's fileserver model for the acceptance
> cases (#96).

For #82:

> #277's reconciliation landed in [merge commit]. The table quotes ADR
> 0004's O40, point 2, as amended on 2026-11-21, and WT5 is read only
> once the keepalive specification's gate passes; until then server
> time is "not measured". Still due here: WT5's width, signedness,
> epoch, unit and granularity, and its converter entry, from the lab's
> raw bytes (blocked by #51); whether the qualified WT5 row is added
> stays this issue's decision.

Written by claude-code:claude-opus-5-5 for the maintainer.
