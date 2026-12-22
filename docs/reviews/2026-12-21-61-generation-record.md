<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Configuration generations in the state directory

Class S draft specification for [#61](https://github.com/ironafs/ironafs/issues/61)
(M2a-57), on base `05b46b5415a3a195630829db13dfda3968367bd1`.
The generation contribution comes from design v5, SHA-256
`1ccfe2b8a6bc20d95dd6fbe17be3d1552a2cf75f6cf7f153ccde5679fc7fefb7`.
The whole-format class R review and freeze are separate gates.
[State directory](../specs/state-directory.md)

## Source check before design

**INSPECTED.** `codex:gpt-6.2-sol` (high, read-only Codex CLI) initially
stopped #61 over who creates the root. It read the seams gloss as
requiring the directory to exist at startup. `glm:glm-5.3` (high,
read-only GLM lane) returned RECONCILES (uncalibrated on IronAFS).
O41.1 requires the volume to be available before startup. N11.6
requires audited initialisation and includes a test in which a
replacement daemon serves after directory removal. O50.1 creates an
absent root and treats a markerless root as missing for reinitialisation.
The seams paragraph already requires parent sync whether or not the
root was present. Sol returned WITHDRAWN (uncalibrated on IronAFS)
and lifted the stop.
[ADR 0004 O41.1](../adr/0004-architecture-3-operations.md#o41-where-the-cache-and-the-journal-may-live)
[ADR 0004 O50.1](../adr/0004-architecture-3-operations.md#o50-the-order-of-work)
[ADR 0004 N11.6](../adr/0004-architecture-4-negotiation.md#n11-the-pin-store)
[Seams §5.5.6](../specs/seams-and-scheduling.md#55-the-disk-interface)

The seams gloss and the ordering of initialisation and parent sync
remain with #71 and M2a-36. The generation design requires completed
initialisation, a valid supported marker, and successful `Disk`
construction with the lock and parent sync. A separate blocker remains
under Q1. Q18 puts the records in the root, and the public path contract
cannot address that root. P1 records the work #71 must supply.

## Design review

**INSPECTED.** `codex:gpt-6.3-astra` wrote the design and its revisions
at xhigh effort through the Codex CLI. `claude-code:claude-opus-5-5`
applied the two reviewer wordings in v3. GLM was the first design seat
(`glm:glm-5.4`, high, Claude Code on the GLM lane, read-only source
access). Neon was the security seat (`gemini:gemini-4-neon-high`,
high, Antigravity CLI with repository access). Quota headroom was
unreported for these dispatches and the source check.

B, M and m mean blockers, majors and minors. The table counts GLM's
two round 3 nits as minors and gives its unranked notes separately.
The GLM High document calibration used inlined packets with tools
disabled. It does not cover the source-reading design or verification
form used here. Neon's calibration for ordinary repository reviews
does not cover security reviews or fix verification.
[Workflow §2](../workflow.md#model-routing)
[GLM document calibration](2026-11-27-48-glm54-document-calibration.md)
[Neon calibration](2026-12-20-48-neon-real-history-calibration.md)

| Round and design | Seat | Verdict (B/M/m) | Findings introduced by the preceding change |
|---|---|---|---|
| R1, v1 (`19286580`) | GLM, first design review | FAIL 0/1/5 (uncalibrated on IronAFS) | — |
| R1, v1 | Neon, security | FAIL 0/5/4 (uncalibrated on IronAFS) | — |
| R2, v2 (`bf0565b8`) | GLM, fix verification | PASS 0/0/0 (uncalibrated on IronAFS) | 0, with two non-blocking notes |
| R2, v2 | Neon, fix verification | PASS 0/0/2 (uncalibrated on IronAFS) | 2 minors |
| R3, v4 (`190106b5`) | GLM, focused review of the second evidence copy | PASS 0/0/4 (uncalibrated on IronAFS) | 4 minors, including two nits |
| R3, v4 | Neon, focused security review | FAIL 0/2/1 (uncalibrated on IronAFS) | 2 majors and 1 minor |
| R4, v5 (`1ccfe2b8`) | GLM, fix verification | PASS 0/0/0 (uncalibrated on IronAFS) | 0, with one non-blocking note |
| R4, v5 | Neon, fix verification | PASS 0/0/0 (uncalibrated on IronAFS) | 0 |

Neon's R1 result echoed the runner marker and omitted the brief's
extra check code. R2, R3 and R4 echoed both. R2 GLM upheld the
rejections of F-3 and F-6. R4 GLM checked all seven R3 dispositions.

## Findings and acceptance evidence

**INSPECTED.** The dispositions cite the corrected rules and the
design cases that will check them. The reviewers' traces and the
author's abstract checks are design evidence.

| ID | Seat | Severity | Origin | Kind | Disposition |
|---|---|---|---|---|---|
| SEC-01 | Neon | Major | Pre-existing | Correctness | Held in part. The fixed temporary name can collide in replay after failed sync. G03 and G16 spend a fresh name on each attempt and sweep by page. T03 and T18 cover retry and replay. A name dependency alone does not propagate sync failure. |
| SEC-02 | Neon | Major | Pre-existing | Correctness | Held in part. G08 already gave unknown versions priority, but G09 gave a competing order. H1–H6 give one order and require a fresh prefix probe after a whole read returns `TooLarge`. Inconclusive probes block mutation. J01–J03 and T14 cover the order. |
| SEC-03 | Neon | Major | Pre-existing | Correctness | Held in part. G02 left existing generation files on markerless retry underspecified. G02 now preflights, handles the prior intent and boot fence, obtains a fresh durable intent, sweeps and replaces the files before publishing the marker. T17 covers interrupted starts. |
| SEC-04 | Neon | Major | Pre-existing | Contract | Held and fixed. P2 and T07 now keep the remembered fence after failed persistence and restored reads, and account for loss still observable after restart. |
| SEC-05 | Neon | Major | Pre-existing | Contract | Held and fixed. A1–A10 name prerequisites and suppliers, including root paths, reset authorisation and entropy, caller identity and status. G30 distinguishes the initial recording-store checks from marker and pin reruns. A11 calls for N26.3's T19 cost check and FZ3 evidence. |
| SEC-06 | Neon | Minor | Pre-existing | Consistency between parts | Held and fixed. FZ5 gives IGEN v1 and IEVD v1 separate layout anchors and registry rows, and scopes the future freeze status and index update to those formats. |
| SEC-07 | Neon | Minor | Pre-existing | Contract | Held and fixed. DG1 and P1 bar root creation and removal through both `Disk` and `PlanStep`. |
| SEC-08 | Neon | Minor | Pre-existing | Correctness | Held and fixed. G05 tags each non-empty charge with its binding kind within the existing cap. GQ, J08 and T10 cover charged and foreign bindings. |
| SEC-09 | Neon | Minor | Pre-existing | Consistency between parts | Held and fixed. J03 separates header error precedence from checksum failures and checks checksum coverage of the header directly. |
| F-1 | GLM | Major | Pre-existing | Missing mechanism | Held. At v2, ERR2, T09, Q4 and P3 made the host-wide failure and lack of in-place recovery explicit and raised redundancy for the owner. P3 then supplied the second copy in v4. |
| F-2 | GLM | Minor | Pre-existing | Correctness | Held and fixed. G07a counts charged rows and applies per-account limits to non-empty charges. T10 checks the administrator reserve. |
| F-3 | GLM | Minor | Pre-existing | Correctness | Rejected, and R2 GLM upheld the rejection. v1 G20 already preserved the winner at `h` byte for byte and sent a projected base through W4 to both copies at `t=h+1`. The v2 diff left that rule intact. |
| F-4 | GLM | Minor | Pre-existing | Contract | Held in part and fixed. G16, P1 and DG1 now require shared operation-code ordering and T03 exercises two root stores. The seams rule about plans permits this ordering above `Disk`. |
| F-5 | GLM | Minor | Pre-existing | Consistency between parts | Held and fixed. The N11.4 and N11.6 quotations now mark both omissions. |
| F-6 | GLM | Minor | Pre-existing | Contract | Rejected, and R2 GLM upheld the rejection. FZ4 restates the existing F5 requirement to qualify storage before shipping writes under O41.4. |
| SEC-R2-01 | Neon | Minor | Introduced by fix round 1 | Consistency between parts | Applied in v3. G18 runs the normal-open temporary sweep after version preflight, evidence and binding validation, the counter check and checkpoint availability. ERR1 or ERR2 leaves files untouched. |
| SEC-R2-02 | Neon | Minor | Introduced by fix round 1 | Contract | Applied in v3. Q1 and P1 name paged root listing alongside file access and root sync, as G16 and DG1 require. |
| SEC-R3-01 | Neon | Major | Introduced by fix round 2 (second evidence copy) | Correctness | Held and fixed. G20b.1 and G21 retain the unfinished loss and its first slot under the same writer. ER1 finishes both loss writes even when that slot is unreadable or damaged. T07 checks that a live replacement cannot erase it. |
| SEC-R3-02 | Neon | Major | Introduced by fix round 2 (second evidence copy) | Correctness | Held and fixed. G18 and ERR2 restore the per-slot check against the writer's possible outcomes, including unexpected advance and regression of both slots during unfinished repair. T22 also tests the permitted uncertain rename and newly readable peer. |
| SEC-R3-03 | Neon | Minor | Introduced by fix round 2 (second evidence copy) | Correctness | Held and fixed. Once the peer barrier succeeds, G20b.1 retains the advanced reservation and its slot. T23 removes or damages that slot before retry and checks that the reservation stays spent. |
| M-1 | GLM | Minor | Introduced by fix round 2 (second evidence copy) | Contract | Held. G21 and Q2 state the restart limit and T20 checks the hidden and visible cases. |
| M-2 | GLM | Minor | Introduced by fix round 2 (second evidence copy) | Consistency between parts | Held in part. A12 already named #71. It now also gives #71's M2a-70 plan ID and names the #63 M2a-76 crash-replay strategy as A5 does. |
| N-1 | GLM | Nit | Introduced by fix round 2 (second evidence copy) | Consistency between parts | Held and fixed. G05a and T06 show that an all-lost reset lowers `z` while advancing rank through `c`. T24 checks the four-file input budget separately from retained images. |
| N-2 | GLM | Nit | Introduced by fix round 2 (second evidence copy) | Other | Held. G20b states that a hidden peer cannot be compared for equal-rank conflict outside the exclusive-writer assumption. |

F-6 source evidence is in the existing storage qualification rule.
[Testing F5](../specs/testing.md#527-durable-formats-the-state-directory-its-records-the-journal-the-recovery-store-the-audit-checkpoint)
[ADR 0004 O41.4](../adr/0004-architecture-3-operations.md#o41-where-the-cache-and-the-journal-may-live)

## Owner decisions

**INSPECTED.** The 2026-12-21 decisions and issue edit are recorded in
the design and the v4 handoff.

| Item | Decision on #61 |
|---|---|
| P1 | Approved as written in v3 and added to #61's Order. Before acceptance, #71 must supply root file access, paged listing and sync, with the parent outside `Disk` and root creation and removal outside both `Disk` and `PlanStep`. Root mutations share one operation-code serialisation point, with no core lock held across I/O. Simulated and production conformance are required. Root creation stays with its owning work. |
| P2 | Approved as written in v3 and added to #61's Acceptance evidence. Count one logical loss admission per cell and last activation. Fence immediately on double read failure, retain it in the same incarnation through failed persistence and later readable payloads, and recover only by audited reset once loss is persisted. Across restart preserve durable or observable loss, including a visible sync-failed loss record. Test the crash with no durable trace separately. |
| P3 | Require a second evidence copy. Both slots use IEVD v1. With one usable copy, repair before proceeding. With neither usable, all cells stay closed even if the payloads survive. Cell reset, payload reconstruction, a blank index and deliberate directory removal are barred as recovery. |

The archived issue snapshot predates those body edits. The design and
handoff record P1 and P2 as incorporated, and the design records P3
as decided. [Issue #61](https://github.com/ironafs/ironafs/issues/61)

## Convergence

**INSPECTED.** From R1 to R4, blocker plus major counts were GLM
1, 0, 0, 0 and Neon 5, 0, 2, 0. Before each round's dispositions,
open confirmed correctness or contract counts of any severity under
the kinds above were GLM 2, 0, 1, 0 and Neon 7, 1, 3, 0.
These counts exclude rejected findings and GLM's unranked notes.

- **First corrective round (v2, then v3).** v2 fixed or clarified the
  held R1 findings. Fresh naming introduced the two R2 documentation
  gaps around cleanup order and root listing, with zero new majors.
  The controller applied the two exact Neon wordings in v3
  (`1e4109f2`). The narrowed first pass then had no open findings.
- **Second evidence copy (v4).** The owner-directed P3 scope change
  is called fix round 2 in the design history. It added the second
  slot with the same IEVD format, paired reservation and decision
  barriers, selection and repair, additional crash cuts, T20 and T21,
  and A12. Focused review found seven issues in the new or reworked
  rules. The new majors concern retry after interrupted loss and
  unexpected changes while the writer is still running.
- **Second corrective round (v5).** The design history calls this
  fix round 3. The controller's brief treated it as the last
  corrective round available under the stop rule. It scoped the
  changes to the R3 findings: retain an unfinished loss, restore
  the per-slot guard, retain the peer's advanced reservation after
  its barrier, and correct the limits, tests and supplier list.
  Both seats verified v5 with zero ranked findings. Under step 7
  two corrective rounds ran, v2 and v5. v4 was the owner's P3 scope
  change, not a corrective round, so no round past the second ran and
  no owner permission for one was needed.

**EXECUTED (author-reported, 2026-12-21).** The bounded two-cell
abstract check through counter four covered 30,126 states and 391,304
transitions in v4, and the v5 rerun passed 2,636 added assertions
across 373 readable evidence pairs. The author reports reproducing
the v4 live overwrite and checking 120 v5 same-writer retries and
their subsequent crashes, 648 unexpected forward changes and 268
regressions, and 104 reservation cases. The v5 verifier traced the
corresponding cuts from the text. These figures are from the design
author's local run and were not independently rerun for this record.

## Recorded limits

- **INSPECTED, M-1.** If the first loss write alone synced and that
  slot stays unreadable at restart, a live peer and readable payloads
  can let ER2 overwrite the hidden trace and return live with zero
  receipts. This is an unfinished two-file loss. A visible loss, a
  same-writer fence and a loss committed to both copies still fence.
  Q2 and T20 record this case separately from P2's crash before any
  durable trace.
- **INSPECTED, GLM R2.** G02 replaces populated v1 files in a
  markerless directory under O50.1. GLM asked that this be visible to
  the owner. It also noted that the same-run temporary guard can
  leave markerless bootstrap unable to retry in the same incarnation
  after a failed directory sync. The specified cut recovery stays
  fail-closed. Both notes were non-blocking.
- **INSPECTED, GLM R4.** G21's instruction about repeating a completed
  loss write sits beside ER1's instruction to write the retained
  selection in its original slot first. GLM read ER1 as the
  completion, with no second loss sequence afterward. A repeated
  write would use identical bytes and a fresh temporary name. GLM
  recorded the wording as non-blocking.
- **PROPOSED.** DG1's root seam and conformance, the implementation
  cases in specification §10, the public cell-list comparison, the
  measured cost and native crash and power-loss qualification remain
  work for the owning changes. **NOT INSPECTED** for this record:
  implementation behaviour and native storage.

## Transcription check

**EXECUTED (2026-12-21, local worktree at `05b46b54`).** A byte
comparison against v5's Proposed specification text, with the two
header comments copied as directed, found that the draft equals the
proposed text byte for byte except for §14's review link. The sole
added index row also matches the proposed row byte for byte.

## Consistency pass

Commit: 12175e0968c5eabb738f10eaecba4f63b81b8e12

**EXECUTED (2026-12-21).** `cargo xtask reuse-report
05b46b54..12175e09` listed no definitions. The change is prose only:
all three paths are Markdown, outside the report's scope. Every
later commit on the branch changes only Markdown: the specification and
this record.

## Whole-change read (step 8)

**EXECUTED (2026-12-21).** Step 8 applies because the change completed
two corrective rounds. A fresh `glm:glm-5.4` session (high, read-only
GLM lane, uncalibrated on IronAFS) read the whole change. Its gate line
confirmed the served model; it ran 46 turns and echoed its check code.
A first launch of this read started without its brief and was stopped
before any verdict. It does not count.

- Pins: target base `05b46b5415a3a195630829db13dfda3968367bd1`, pull
  request head `ec5d1825b5a0b1aadcff330db4274c1a46c36ad1`, candidate
  squash tree `500b6e5cf68e75f637f732547d6f6bee39172967`.
- Files read: the specification and this record in full; the README
  diff; the ADR 0004 rules the specification quotes (S4, C27, C29, C40,
  O9, O10, O32, O50, N2, N8, N11, N14, N26, N27) in part; seams §5.5 and
  Q18, config-syntax §5.7, testing §5.2.7–5.2.8 and workflow §3 step 8
  in part.
- Verdict: PASS with one minor. G17 ordered the audit intent before
  any durable effect and the draw before any table write, but did not
  order the draw after the admitted intent, which T06 requires. Fixed
  with the reviewer's wording: G17 now obtains the draw only after the
  intent is admitted. Origin: pre-existing; kind: consistency between
  parts.
- The reader also noted, as already recorded above, that G02's
  markerless bootstrap and M-1 are stated correctly.

The fix changed one rule, so the whole-change read was repeated.

**Second read, EXECUTED (2026-12-21).** A fresh `glm:glm-5.4` session
(high, read-only GLM lane, uncalibrated on IronAFS) read the whole
change on the new head. Its gate line confirmed the served model; it
ran 79 turns and echoed its check code. Three earlier launches were
refused by the provider's rate limit before anything was read. They do
not count.

- Pins: target base `82b566a0711c40b75b33c5f398e125aacce4d6d6`, pull
  request head `f542b55ef0113476c84dbdd91c64a5ca796d6502`, candidate
  squash tree `b4b4a6606ba163d6c5ae993da11c277f9d981db9` (the head merged
  onto that base).
- Files read: the specification and this record in full; the README diff
  and parts of its rules; the quoted ADR 0004 rules; seams §5.5 and Q18,
  config-syntax §5.7, config-schema §5.2.2, testing §5.2.7–5.2.8 and
  `main`'s local-ipc §4 and §5.1.3 in part; the random source in
  `ironafs-crypto` in part.
- Not read or not checked: the events, opaque-reference and
  volume-incarnation specifications; workflow beyond §3 step 8; the seven
  golden CRC trailers, which it could not recompute; the plan ids; and
  the design digests, which are outside the repository.
- Verdict: PASS with two minors, both pre-existing, both consistency
  between parts. Both hold.
  - T19 left out the run-time reads that G18 says to account for there.
    T19 now counts them.
  - This section said the change does not rely on the local IPC
    specifications. It relies on `local-ipc.md` §4 (Instance id) and
    §5.1.3 point 4. `main` moved from `05b46b54` to `82b566a0` by a change
    to those specifications. Both sections are byte-identical at the two
    commits, so the contract this change relies on did not change.

Both fixes are recorded fixes of this seat's own minor findings (ADR
0002). The T19 edit changes the specification's text, so the
whole-change read was repeated (workflow §3, step 8).

**Third read, EXECUTED (2026-12-21).** A fresh
`gemini:gemini-4-neon-high` session (high, agy CLI, repository access,
uncalibrated on IronAFS) read the whole change. The run ended
`COMPLETE` on that pin and echoed its check code.

- Pins: target base `82b566a0711c40b75b33c5f398e125aacce4d6d6`, pull
  request head `97f82ef0f35614e1deed721b348e4be5d624313b`, candidate
  squash tree `bf78471ec961ed0d4f26bbdc673b6808eba0aa1f`. The seat could
  not recompute the squash tree. It checked that `main`'s change and
  this one share no file.
- Files read: the specification and this record in full; the README's
  index and rules; every quoted or cited ADR 0004 item; local-ipc §4 and
  §5.1.3 at both commits; the cited parts of the configuration, seams,
  events, opaque-reference, volume-incarnation and testing
  specifications; workflow §§3 and 3a–3c in part; the random source and
  the fuzz decoder table.
- Not checked: the design files and checks outside the repository, and
  issue #61's text.
- It recomputed the seven golden sizes and CRC trailers, which the
  second read could not, and they match.
- As the security seat, it also judged the two rule edits made since its
  review of the design: G17's order of the draw, and T19's count.
  Neither weakens a security property.
- Verdict: PASS with two minors, both consistency between parts and both
  in this record: the consistency pass's note on later commits was
  stale, and this section carried the second read forward past a
  substantive edit without the new pins. Both are fixed here.

Only this record changed after that head, so the third read covers the
candidate.
