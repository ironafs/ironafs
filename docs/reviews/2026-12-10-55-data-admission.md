<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #55 DATA validation and admission

Class S. This change applies decision (2).5 from the
[Stage A review](2026-12-08-55-rx-stage-a.md) to the Rx specification.
It covers placement, DATA validation, class open, admission, peer-heard
time and receive credit. Other #55 decisions remain open.

## Approved design

The source base is `66d10a13e7487f7559580f01ffae693a696b763b`. The
maintainer approved the design on 2026-12-10 after reviewing the draft
with SHA-256 `81d7b7513983044ea4e8813016bf500a5cc3cafc4d55e6f568c42b7296266f21`.
The design's acceptance cases are [R11, R13 and R14](../specs/rx.md#103-reject-corpus)
and [A28](../specs/rx.md#105-acceptance-cases).

| Design round | Non-author seat | Verdict | Quota headroom before and after |
|---|---|---|---|
| 1 | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | FAIL, three major and two minor | Not reported |
| 2 | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | PASS, zero findings on the repaired design | Not reported |
| 2 | GLM `glm-5.4`, High | PASS, zero findings on the same design | Not reported |

All five findings originated in the first design. The fixes separate
receive credit and peer-heard updates from cap-only overload (major,
contract), check sequence zero before class open and key diagnostics to
feedback classification (major, contract), define how stale and retiring
channels are refused (major, contract), make the proposed class update
conditional on receive acceptance (minor, contract), and add acceptance
cases for all four changes (minor, correctness). Gemini verified the
fixes on the approved design. GLM completed its native continuation on
the same pinned draft with valid readback and a terminal verdict.

The design was checked against ADR 0004 C30–C32 and N45, ADR 0006 D1.1
and D1.4, and the existing observation labels in the Rx specification.
The admission order is IronAFS's own rule. R11–R14 and A28 specify
checks for the later machine implementation.

## Applied specification review

The applied reviews covered `docs/specs/rx.md` and the design record in
`66d10a13e7487f7559580f01ffae693a696b763b` to
`78a649aa92351dd47ee3335525cc80507f77cb68`, tree
`b227aa761bb6462fa0dd7eb75ed3e869312f9a30`.

| Seat | Model and effort | Verdict | Quota headroom before and after |
|---|---|---|---|
| Primary consistency | GLM `glm-5.4`, High | Incomplete after two wall-clock limits on the same session | Not reported |
| Fallback consistency | DeepSeek `deepseek-flash`, default (uncalibrated on IronAFS) | PASS, zero findings | Not reported |
| Independent security | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | PASS, zero findings | Not reported |

DeepSeek and Gemini checked the committed ordering against the
approved design. The controller confirmed that 5.6, point 7 defines
the call lookup cited by 5.4, point 7 and checked preserved ACK length,
receive-window, pause generation and observation text against the
base. The offline repository check passed with 1,764 workspace tests
and the doc tests. Formatting and Clippy also passed. The ABI check
was inapplicable on the local macOS host. The Rx machine cases remain
specified for the later implementation.

## Second applied specification at `ec38b58e` (2026-12-11)

The three Class S designs below used `aaed85e9` as their base, with
(2).5 already applied. Codex (OpenAI, codex CLI) wrote the designs.
Its two `gpt-6.2-astra` edits record xhigh effort. The fast service
tier for those edits is UNVERIFIED.
Claude wrote the baseline contract. GLM and DeepSeek held the independent
design seats. Revisions in the design tables are SHA-256 prefixes.
For the initial findings, `origin: pre-existing` means present in that
design's v1. The kind tags classify the recorded dispositions under
workflow §3, step 7. Shared findings have both seats' identifiers.

### (2).3 Sequence comparison and ACK classification

| Round and design revision | Seat, model and effort | Verdict | Quota headroom |
|---|---|---|---|
| Initial, v1 `bc945c041e4f` | GLM `glm-5.4`, high | Three attempts void after service errors, including retries | not reported |
| Initial, same v1 | GLM `glm-5.3`, high, owner-approved switch | PASS, 3 minors (uncalibrated on IronAFS for document review) | not reported |
| Initial, same v1 | DeepSeek `deepseek-flash`, default | PASS, 10 minors (uncalibrated on IronAFS) | not reported |

Codex `gpt-6.2-sol`, xhigh, wrote v1. Its in-memory check passed 23
synthetic arithmetic and precedence assertions. Codex `gpt-6.2-astra`,
xhigh, addressed all 13 minors in v2 `9dbb4de7ca09`. Each row below has
`origin: pre-existing`.

| Finding | Kind | Disposition in v2 |
|---|---|---|
| GLM M1, reply size limit | correctness | Fixed the §5.7 point 8 reference to name `rx.call.reply_max` and its definition at point 5. |
| GLM M2, receive-window bound | correctness | Cited the §5.2 byte ceiling and showed that the last slot satisfies `E + 31 ≤ 2³¹ + 32`. |
| GLM M3 and DeepSeek 5, mismatch diagnostics | contract | Preserved the general mismatch rule. ACK and ACKALL remember a mismatch at lookup and count it on acceptance. Refuted a proposed decode-time increment on a refused ACK because §7 permits only its drop count. The PING cases distinguish refusal from an accepted mismatch and the event rule sets reporting frequency. |
| DeepSeek 1, receive cursor | contract | Defined `E` as the first missing sequence between datagrams. §5.7 point 8 checks occupied slots including `E`, drains contiguous DATA, and §5.5 point 4 builds the ACK from the resulting state. |
| DeepSeek 2, ACKALL entry point | contract | An empty-body ACKALL skips ACK body decoding and enters classification with `F = S, N = 0`. |
| DeepSeek 3, first-send reporting | missing mechanism | §5.12 point 4 makes the driver report on return from the existing send action whether it attempted the socket call. The machine consumes the result before processing another received packet. |
| DeepSeek 4, reordered ACK case | correctness | Specified both equal-`F` inputs, their counts and SACK octets, and the subsequent advancing ACK. |
| DeepSeek 6, competing ACK reasons | contract | §5.7 points 8–9 give specific DATA feedback precedence over a requested ACK and mark this as an IronAFS rule. |
| DeepSeek 7, first packet zero | contract | Added a genuine live-call ACK with first packet zero to the §11 revisit triggers and linked it to the Q13 measurement. |
| DeepSeek 8, feedback accounting | consistency between parts | §5.11 excludes duplicate and exceeds-window ACK feedback from ordinary drop counts. |
| DeepSeek 9, G4's positive entry at offset zero | consistency between parts | Identified G4 as an encoder and decoder fixture built from supplied fields. Local ACK generation follows §5.5 point 4. |
| DeepSeek 10, BUSY and PING fixtures | correctness | A7 now exercises accepted ACK, reply DATA and ACKALL separately. A23 uses `F = 1, N = 0` with `A = S = 1` and checks the body echo separately. |

Both design verdicts cover v1. The stop rule closed the minors by
disposition. The applied-text round below covered v2's wording, including
the definition of `E` and the driver's first-send report.

### (2).4 Extended-ACK trailer count

Codex `gpt-6.2-sol`, xhigh, wrote v1, fix 1 and the final two minor
edits. The design bounds the trailer count in an extended-SACK ACK at
four and requires all declared words to fit.

| Round and design revision | Seat, model and effort | Verdict | Quota headroom |
|---|---|---|---|
| Initial, v1 `001a877086b7` | GLM `glm-5.4`, high | Incomplete at the turn limit, then FAIL on resume, 4 majors and 3 minors | not reported |
| Initial, same v1 | DeepSeek `deepseek-flash`, default | FAIL, 1 major and 5 minors (uncalibrated on IronAFS) | not reported |
| Verify fix 1, v2 `8213e2640c08` | GLM `glm-5.4`, high | PASS, F1–F7 fixed, zero new findings | not reported |
| Verify fix 1, same v2 | DeepSeek `deepseek-flash`, default | PASS, 1–6 fixed, 2 new minors (uncalibrated on IronAFS) | not reported |

Each initial finding below has `origin: pre-existing`. The initial
verdicts give severity totals. The severity of each numbered finding
is UNVERIFIED. Both seats verified their own fixes in fresh runs.

| Finding | Kind | Disposition in v2 |
|---|---|---|
| GLM F1, ACK layout replacement | consistency between parts | Limited the §5.1 edit to two rows of the existing three-column table and one sentence on extra SACK tables. Preserved the observations and SACK-bit wording. |
| GLM F2 and DeepSeek 6, acceptance and side effects | contract | Gated mismatch diagnostics, peer-heard time, PING responses and reachability on live-call match, body validation and ACK acceptance. A28 uses an accepted ACK as the diagnostic control. A29 covers layout and range refusals. |
| GLM F3, P3 round trip | contract | Replaced only P3's last sentence, preserving the byte-exact property and the encoder-form definition, including the short PING. |
| GLM F4, reachability fixture | correctness | With no reply DATA sent or queued, the accepted fixture uses first packet 1. First packet 2 exercises range refusal. |
| GLM F5 and DeepSeek 2, reading the base count | correctness | §6 point 3 requires 18 body bytes before reading `N` at offset 17. |
| GLM F6, G6 and fuzz assertions | correctness | Specified G6's plain flag and exact bytes. The design requires the packet fuzz target to check fields directly for ACKs outside the encoder's form. |
| GLM F7, observation scope | correctness | Cited SA23–SA24 for layout, SA12 for the captured read ACKs, and SA25 for active-call PING exchanges. |
| DeepSeek 1, ACK with no live call | contract | Routed a connection match with no live-call match to the §5.9 point 4 unmatched path before decoding the body. |
| DeepSeek 3, base SACK handoff | contract | Moved the handoff to §5.7 point 6 after all layout checks. |
| DeepSeek 4, A29 placement | consistency between parts | Put the fixture definitions, assertions and table together under A29 before §10.6. |
| DeepSeek 5, reject corpus rows | consistency between parts | Supplied all four columns for R8 and R8a. Both identify §5.4 point 12 as the rule the input breaks. |

Fix 1's design checks covered the replacement sites, table columns,
P3 and all four G6 byte lengths. The v1 sweep covered 3,801,088 count
and length cases. The A29 machine-state assertions are specified for
the later implementation.

Final v3 `778586472ad5` addressed DeepSeek's two verification minors.
Both have `origin: introduced by fix round 1`.

- **Drop-only clause** (`kind: contract`). §5.4 point 8 scopes the new
  clause to ACKs, preserving the treatment of other packet types.
- **Peer-heard condition** (`kind: consistency between parts`). The
  design records the new ACK acceptance condition alongside the
  already approved DATA rule and its agreement with (2).3.

The stop rule closed these two minors by disposition. The next review
of their wording was the applied-text round.

### Flooding-marker reporting

| Round and design revision | Seat, model and effort | Verdict | Quota headroom |
|---|---|---|---|
| Initial, v1 `fcd52002e0d7` | GLM `glm-5.4`, high | Void on initial run and resume after service errors | not reported |
| Initial, same v1 | GLM `glm-5.3`, high, owner-approved switch | PASS, 3 minors (uncalibrated on IronAFS for document review) | not reported |
| Initial, same v1 | DeepSeek `deepseek-flash`, default | FAIL, 1 major and 5 minors (uncalibrated on IronAFS) | not reported |
| Verify fix 1, v2 `2e3196fce10f` | DeepSeek `deepseek-flash`, default | PASS, 6 of 6 fixed, zero new findings (uncalibrated on IronAFS) | not reported |

Codex `gpt-6.2-sol`, xhigh, wrote v1. Codex `gpt-6.2-astra`, xhigh,
wrote fix 1. Each finding below has `origin: pre-existing`. The
case numbers in this table are the design's, before application.

| Finding | Kind | Disposition in v2 |
|---|---|---|
| DeepSeek 1 (major), §9 invariant and untracked sources | contract | Limited the marker to drops classified `over_rate` for a tracked source. A merge that folds such a source into the aggregate marks it. An untracked address at a full table adds only `aggregate.unmatched`. A29.3 and A29.4 distinguish the two paths. |
| GLM M1 and DeepSeek 2, counter membership and size | correctness | Listed the 31 reasons on the design base, including `class_reject`, and recomputed the bound as 68 347 bytes. The proposed count of 33 included the two header mismatch diagnostics. Those have their own event and can occur on accepted packets. |
| GLM M2 and DeepSeek 5, quiet entries and deferred ticks | contract | Defined a quiet interval between consecutive report ticks. A tick frees entries quiet throughout the interval. Pending counts and their entries survive successive deferrals, as exercised by A29.5. |
| GLM M3, §9 placement | consistency between parts | Placed the IronAFS reporting invariant after the table that maps the §1 invariants. |
| DeepSeek 3, saturation case | correctness | A29.7 uses two packet bursts, two timer ticks and a dequeue through the machine interface. A separate merge unit case exercises saturation at `u64::MAX`. |
| DeepSeek 4, full-table fixtures | correctness | A29.3 and A29.4 each supply one packet from each of 256 filler addresses and specify every row's counts. A29.4 checks an empty tick while the merged report is still queued. |
| DeepSeek 6, source-address export | contract | Kept the address in process. Each exported row uses its one-based position in `sources`, including in administrator diagnostics. |

The design checks counted the 31 reasons and recomputed the size on
the common base. In-memory checks covered a full-report merge, quiet
entries over two deferred ticks and saturation of `u64::MAX − 1` plus
two. DeepSeek verified its six fixes in a fresh run. The same revision
addressed GLM's three minors, two shared with DeepSeek. GLM's minors
closed by disposition under the stop rule.

### Owner approval and application

The application brief records the owner's approval of all three revisions.

> approve #55 designs (2).3 at 9dbb4de7ca09, (2).4 at 778586472ad5 and the flooding marker at 2e3196fce10f

Codex `gpt-6.3-astra`, xhigh, checked all three SHA-256 prefixes and
applied the designs to `docs/specs/rx.md`. It reported one conflict.
The flooding design enumerated 31 drop reasons on the common base,
and (2).4 added `ack_trailer_count`. Codex left the table, dependent
byte calculation and numerical A30.3 assertion for reconciliation.
Commit `ec38b58e` contains the reconciled table, bound and assertion.
Authorship of that final edit is UNVERIFIED.

### Applied-text consistency on `aaed85e9..ec38b58e`

**INSPECTED.** Both seats compared the three approved revisions with
the full change to `docs/specs/rx.md`, the only file in the range.
Their verdicts cover the applied specification text.

| Seat, model and effort | Verdict | Quota headroom |
|---|---|---|
| GLM `glm-5.3`, high | PASS, zero findings (uncalibrated on IronAFS for document review) | not reported |
| DeepSeek `deepseek-flash`, high | PASS, zero findings (uncalibrated on IronAFS) | not reported |

- **Reason order.** Both verdicts report `ack_trailer_count` at slot 10
  of 32, immediately after `ack_short`. The order and total agree with
  the commit. §5.11 numbers slots from 1 and starts the 9–14 row
  with `unmatched`, `ack_short`, `ack_trailer_count`.
  The slot in `ec38b58e` is **11** (zero-based index 10).
  [Rx §5.11, point 1](../specs/rx.md#511-counters-and-events)
- **Field-size bound.** Both seats recomputed 274 bytes per source row
  and 257 bytes for the aggregate. Including the two-byte row count,
  `2 + 256 × 274 + 257 = 70 403` bytes. A30.3 checks that bound and the
  separate 98 304-byte charge limit.
- **Acceptance cases.** A29 covers extended-ACK lengths, A30.1–A30.7
  cover the flooding marker, and A31 contains the 22 sequence and ACK
  classification cases. Both seats checked the renumbered references,
  including the §9 invariant's reference to A30 and R12's to A31.
  [Rx acceptance cases](../specs/rx.md#105-acceptance-cases)
- **R12 and Q27.** R12 retains the unsent-sequence case. First packet
  `F = 0`, `F > S`, or a set bit for `F + i ≥ S` gives `ack_invalid`.
  An otherwise valid `F < A` gives `ack_backwards`. The flooding
  design's catalogue sink-mapping question follows Q26 as Q27.
  [Reject corpus](../specs/rx.md#103-reject-corpus) · [Open questions](../specs/rx.md#13-open-questions)
- **Overlapping wording.** Both seats checked the common acceptance
  condition for mismatch diagnostics, peer-heard time, PING and
  reachability. They also checked feedback accounting in §5.11 and
  the measurements in §11, Q13 and Q26. DeepSeek noted that §5.4
  point 8 is the combined passage.
  Point 12 supplies (2).4's body checks before (2).3's classification.

## Step 8 whole-change read

**INSPECTED.** DeepSeek read the full change in a fresh session
off-peak (56 turns). The pins were target base `6ae35006`, head
`7577b1d8` and candidate squash tree `8f52880b`. The files read were
`docs/specs/rx.md` and `docs/reviews/2026-12-10-55-data-admission.md`.

| Seat, model and effort | Verdict | Quota headroom |
|---|---|---|
| DeepSeek `deepseek-flash`, max | PASS, zero findings (uncalibrated on IronAFS) | not reported |

The controller found no defect in the five uncertain notes. The
slot-10 note agrees with this record's zero-based explanation. The
controller checked row 9–14 of the [Rx §5.11 table](../specs/rx.md#511-counters-and-events)
and confirmed that `ack_trailer_count` occupies slot 11 (zero-based
index 10). The other four notes concerned the SA12 citation, ACK-length
wording, external design facts and unread context. Each asked for
context outside the scope of the read.

**Carry-forward.** The only change after `7577b1d8` is this section
recording the read itself. `docs/specs/rx.md` is byte-identical, so
the verdict still covers the change.
