<!-- SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# One-packet read request resend (#90)

Class S, documents only (part c of #90). This change specifies how the
direct owner of the two first-read builds resends a lost single-packet
read request (request DATA 1), updating
[`docs/specs/rx.md`](../specs/rx.md) (§5.6 point 7, §5.7 points 2–4, 6
and 11–13, §5.10 point 11, §5.11, §5.12 point 4, §6 points 2 and 11, §8,
§10.5 A32 and A34, §13 Q1 rows 3, 5 and 9 and Q26),
[`docs/specs/seams-and-scheduling.md`](../specs/seams-and-scheduling.md)
(Glossary, §5.4 points 3–5),
[`docs/specs/first-read-only-mount.md`](../specs/first-read-only-mount.md)
(§5.10 points 2 and 6, §5.11 point 5, §6, §7 F57),
[`docs/specs/process-byte-account.md`](../specs/process-byte-account.md)
(§5), [`docs/specs/testing.md`](../specs/testing.md) (§5.6 BC8) and
[`docs/specs/vl-fs-read.md`](../specs/vl-fs-read.md) (§13 Q1 row 7):
6 files changed, 291 insertions, 120 deletions at `346fe1b7`. No Rust
definition changes, so the consistency pass needs no code verdict.

No code implements this yet. When implemented, it will save read calls
from failing or waiting out their 20-second deadline when one UDP request
packet is lost on the wire. It will also protect state-changing calls,
route and ticket fences, callback eligibility and packet budgets by
resending only five named read procedures on the direct owner, one
attempt at a time, under every guard of a first send.

## Seats

- **Authors.** `gemini:gemini-4-neon-high` wrote most of the text: the
  first draft (`0436b1bc`), fix round 1 (`ca3ee496`), most of fix
  round 2 (`c2afdc03`), this review record and the pull request text.
  `claude-code:claude-opus-5-6` settled open points, co-authored fix
  round 2 (`c2afdc03`), and wrote fix rounds 3–7 (`e324edbb`,
  `12949249`, `58517a7a`, `134f4138`, `346fe1b7`).
- **First seat (independent), design, security and fresh whole-change
  read.** `glm:glm-5.3` (`max` effort). Uncalibrated on IronAFS for
  max-effort, document and security reviews (`docs/workflow.md` §2;
  `glm-5.3` is calibrated only at `high` for code reviews). In older
  commits, GLM wrote `docs/specs/seams-and-scheduling.md` §5.4 point 9
  with Q19 and parts of §5.2; this change touches none of those
  passages, so GLM is independent of this change and the contracts it
  extends. Fresh whole-change read at `58517a7a`: PASS 0/0/1, SECURITY
  PASS*, WHOLE CHANGE PASS. Verification of `134f4138`: PASS 0/0/1;
  of `346fe1b7`: PASS 0/0/0, both SECURITY PASS* and WHOLE CHANGE PASS.
  Quota headroom was not reported.
- **Second seat, fallback (`docs/workflow.md` §2, "The second seat").**
  `codex:gpt-6.2-sol` (`xhigh` effort, `codex` CLI route; quota headroom was not
  reported). Its family wrote most of `docs/specs/rx.md`, the contract this
  change extends, so it is not independent and is omitted from
  `AI-Reviewed-by:` (ADR 0003, point 7). No second independent family
  was available: Gemini and Anthropic authored this change, GLM held the
  first seat, and DeepSeek is not used without the owner's word and is
  ineligible for security seats. It attacked the change six times
  (`0436b1bc` through `58517a7a`), ending PASS 0/0/0, SECURITY PASS,
  WHOLE CHANGE PASS at `58517a7a`.
- Counts below are blockers/majors/minors. `*` marks verdicts
  uncalibrated on IronAFS (`glm-5.3` at `max`, document and security
  reviews). `glm:glm-5.3` holds the independent security seat.

| Round | Revision | Seat | Verdict |
|---|---|---|---|
| 1, initial draft | `0436b1bc` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | FAIL 3/14/4, SECURITY FAIL, WHOLE CHANGE FAIL |
| 2, fix round 1 | `ca3ee496` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | FAIL 3/13/2, SECURITY FAIL, WHOLE CHANGE FAIL |
| 3, fix round 2 | `c2afdc03` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | FAIL 1/7/2, SECURITY FAIL, WHOLE CHANGE FAIL |
| 4, fix round 3 | `e324edbb` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | FAIL 0/4/1, SECURITY PASS, WHOLE CHANGE FAIL |
| 5, fix round 4 | `12949249` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | FAIL 0/2/0, SECURITY PASS, WHOLE CHANGE FAIL |
| 6, fix round 5 | `58517a7a` | Codex (`gpt-6.2-sol`, xhigh, codex CLI, fallback) | PASS 0/0/0, SECURITY PASS, WHOLE CHANGE PASS |
| 6, fresh whole-change read | `58517a7a` | GLM (`glm-5.3`, max, independent)* | PASS 0/0/1, SECURITY PASS*, WHOLE CHANGE PASS |
| 7, fix round 6 | `134f4138` | GLM (`glm-5.3`, max, independent)* | PASS 0/0/1, SECURITY PASS*, WHOLE CHANGE PASS |
| 8, fix round 7 | `346fe1b7` | GLM (`glm-5.3`, max, independent)* | PASS 0/0/0, SECURITY PASS*, WHOLE CHANGE PASS |

## Departures and convergence

- **More than two fix rounds (`docs/workflow.md` §3, step 7).** Seven fix
  rounds ran (`ca3ee496`, `c2afdc03`, `e324edbb`, `12949249`,
  `58517a7a`, `134f4138`, `346fe1b7`): five past the two-fix-round limit,
  the last two of one table row each. Fix rounds 3–7 rest on the owner's standing permission of 2026-12-24 (which names
  no specific change, rather than a per-change request and answer).
  The owner accepts this departure with the merge.
- **Fallback second seat on a specification review (`docs/workflow.md`
  §2, "The second seat").** Section 2 lists code reviews, ADRs and
  consistency verification for the fallback; using `codex:gpt-6.2-sol`
  as the fallback second seat on a specification change is a departure
  accepted with the merge. `glm:glm-5.3` holds the independent design,
  security and fresh whole-change seat, and Codex gets no
  `AI-Reviewed-by:` trailer.
- **Two scope cuts.** The mechanism was cut down twice: fix round 1
  (`ca3ee496`) narrowed resends to opt-in named reads on the direct
  owner with one attempt each (introducing a guard table), and fix
  round 2 (`c2afdc03`) deleted the guard table so a resend reuses the
  checks of a first hand-off and a timer that cannot be armed changes no
  verdict.
- **Convergence note (`docs/workflow.md` §3, step 7).** On Codex,
  blockers/majors/minors fell monotonically across every round:
  `3/14/4 → 3/13/2 → 1/7/2 → 0/4/1 → 0/2/0 → 0/0/0`. Blockers reached 0
  at round 4 (`e324edbb`) and security passed from round 4 on. Fix
  round 1's guard table introduced new guard-order conflicts in round 2;
  removing the table in fix round 2 left 1 blocker, 7 majors and 2
  minors in round 3; fix round 3 introduced 1 mount-refusal conflict
  alongside 3 carried majors and 1 carried minor in round 4; fix round 4
  exposed 2 wording and receive-batch majors in round 5; fix round 5
  passed Codex `0/0/0` and drew 1 minor A34 wording finding from GLM's
  fresh whole-change read (`58517a7a`), fixed in fix rounds 6
  and 7 (`134f4138`, `346fe1b7`). Defect kinds narrowed from scope and safety blockers to
  guard/settlement consistency to single-sentence wording ambiguities.

## Findings and what became of them

No finding was refuted. Out-of-scope mechanisms (state-changing calls,
the wider RPC owner, transmit windows, congestion control, RTT sampling,
multi-packet requests and reply resends) remain kept out in Q19 and Q26.

| Round and revision | Findings (origin and kind) | What became of them |
|---|---|---|
| 1 · `0436b1bc` (Codex, FAIL 3/14/4) | All 21 pre-existing. **3 blockers** (correctness/contract): resend eligibility too broad (included state-changing calls); same-hold repeat lacked fresh call guard; active link could outlive a borrowed route dependency. **14 majors** (correctness, contract, consistency): wider RPC owner abandon race; two definitions of "sent" on uncertain first send; callback eligibility after uncertainty; conflicting send-time expiry and verdict order; receipt had to clear ready work as well as timer (including gapped reply before gap allocation); call end vs guard refusal handling; socket-attempt bounds omitted blocked first sends; byte-account unchanged-peak claim lacked storage rule; `Machine::due()` covered only one consumer; SC18 overstated server nonreceipt; four A34 groups (shared faults/dispatch count, impossible backwards-ACK case, competing boundary causes, budget/accounting plants). **4 minors** (consistency/contract): co-due PING order; counter increment point; missing `[OWN]` labels; lingering one-send wording (Q26, threat table, VL/FS Q1 row 7, BC8). | Fix round 1 (`ca3ee496`) cut scope to opt-in named reads on the direct owner with one owner attempt per resend, added a guard order table, excluded the wider RPC owner, removed co-due PING order, anchored `first_sent`/callback eligibility, cleared ready work on receipt, put RTO in `Machine::due()`, defined `request_retransmits`, added `[OWN]` labels, and rewrote bounds, storage and A34. Attack 2 judged 7 settled (wider owner, callback eligibility in resend rule, receipt rule, co-due PING, `Machine::due()`, counter, `[OWN]` labels), 12 partly settled, and 2 open (guard order table and A34 boundaries). |
| 2 · `ca3ee496` (Codex, FAIL 3/13/2) | 18 findings (guard-table conflicts introduced by fix round 1; remaining allowlist, interruption, uncertain-send, byte-account, wording and A34 gaps pre-existing or carried). **3 blockers** (correctness/contract): socket hook's second sample missed T, deadline and dependency expiry; guard table omitted crossed planning/earlier/retained-proof tickets; ordinary UDP `Interrupted` retry below owner defeated physical-attempt bound. **13 majors** (correctness, contract, consistency): open allowlist ("the other listed reads"); active-link fences placed after cancel/time; stop vs failed-sample order; route-capped deadline `Deadline` vs `Stale`; non-existent `NoReply(Admission)`; post-sample failure/expiry/overflow mixed into pre-attempt table; byte-account peak claim omitted added fixed state; uncertain first send could still be dropped as `early_reply`; A32 and mount blanket error-repeat conflicted with one-attempt resend; four A34 groups (shared plants, ready boundary/ACK splits, competing causes/destination guards, post-sample anchor/10 ms wait margin/memory/counter). **2 minors** (consistency): SC18/Q26 summary/"change no send" wording; BC8 `rx.rto_initial` boundary. | Fix round 2 (`c2afdc03`) cut the mechanism down a second time: deleted the guard table and delegated resends to the existing first-DATA checks (leaving timer overflow to turn RTO off without changing verdicts), named the five read procedures exhaustively (VL 527/533; FS 132/65536/65537), left `Interrupted` to the socket layer's rule and scoped bounds to owner attempts, unified "possible hand-off" vs "on-time possible hand-off" (including `seams` Glossary), dropped the unchanged-peak claim in `process-byte-account.md`, scoped A32 and mount repeats away from Q1 DATA 1 resends, fixed SC18/Q26/BC8 wording, and simplified A34 to single-fault rows. |
| 3 · `c2afdc03` (Codex, FAIL 1/7/2) | 10 findings (exposed or introduced by fix round 2's delegation to first-DATA checks, plus carried consistency gaps). **1 blocker** (correctness): T could expire between readiness and the resend's pre-sample (first DATA had no running T). **7 majors** (correctness/consistency): earlier tickets and retained proof skipped behind `!call.handed`; route-capped deadline could settle `Deadline` instead of `Stale`; `Stale` refusal on a handed resend could trigger retry or skip retirement; post-sample fault/cutoff/expiry conflict and A34 awake-doubt survival case; uncertain first send plus accepted resend still matched callback eligibility wording; queued receipt vs due resend order in sponsored `receive(None)` loop; A34 after-ready stop cases needed machine level and lab mark needed crossing after readiness. **2 minors** (consistency/contract): first-hand-off wording could re-arm on an accepted copy and cancellation test split; awake cadence wording needed "when it may retransmit". | Fix round 3 (`e324edbb`) added explicit pre-sample checks for T, cancel, stop, fence, deferred retirement, planning/earlier tickets, borrowed route, retained proof, destination and mark; made a refused resend suppress the send, turn RTO off and settle nothing by itself; restricted both callback paths to an accepted on-time first hand-off; fixed A34 machine-level stop cases, lab mark timing, awake-doubt removal and cancellation test; and qualified awake cadence. Attack 4 judged 6 settled and 4 not yet settled (route-capped deadline, post-sample faults, queued receipt vs due resend, first-hand-off wording). |
| 4 · `e324edbb` (Codex, FAIL 0/4/1) | 5 findings (1 major introduced by fix round 3; 3 majors and 1 minor carried from round 3; consistency/contract). **4 majors**: mount destination refusal still required `NoReply` while `seams` dropped a refused resend and turned RTO off (including F57); resend post-sample fixed `NoReply(Deadline)` over route-capped `Stale`; resend post-sample failure conflicted between `NoReply(Deadline)` and `NoReply(ClockFailed)`; turn table drained due resend before reading while `rx.md` allowed reading a queued ACK first. **1 minor**: `rx.md:1325, 2399` could read as an accepted copy rearming initial RTO or T. | Fix round 4 (`12949249`) scoped mount destination-refusal verdicts and F57 so a refused resend is only dropped; scoped the fixed late-hand-off verdict to first hand-off so a resend's post-sample follows ordinary owner rules and preserves route-capped `Stale`; aligned the turn table to drain due resends before reading; and wrote "first on-time possible hand-off" in both `rx.md` places. Attack 5 confirmed all 5 settled. |
| 5 · `12949249` (Codex, FAIL 0/2/0) | 2 majors introduced/exposed by fix round 4 (consistency between parts): `rx.md:2405` pre/post clock-regression comparison could still read as applying to a resend post-sample rather than ordinary owner rules; `rx.md:1329` named only the "idle" receive batch while `seams` §5.4 point 4 ended both sponsored and idle batches on pending RTO. | Fix round 5 (`58517a7a`) scoped the pre/post regression comparison to the first hand-off and removed "idle" so pending RTO ends every receive batch. Attack 6 confirmed both settled with no new findings. |
| 6 · `58517a7a` (Codex, PASS 0/0/0; GLM, PASS 0/0/1) | Codex raised 0 findings (SECURITY PASS, WHOLE CHANGE PASS). GLM's fresh whole-change read raised **1 minor** (pre-existing in A34, consistency/contract): `docs/specs/rx.md:3470` (A34 row "Negative report keeps resending") said "Negative/`N = 0` refreshes T and keeps resending; invalid/backwards does neither", literally implying invalid or backwards ACKs stop resending and contradicting §5.7 points 6 and 11. | Fix round 6 (`134f4138`, `claude-code:claude-opus-5-6`) rewrote `docs/specs/rx.md:3470` so that the two kinds of report differ only in refreshing T and resending goes on after each, and extended the planted fault to a refused report. GLM found one more minor there: in the backwards case `A = 2` has already stopped the resending. Fix round 7 (`346fe1b7`, same author) put the four cases into separate runs and said so. GLM: PASS 0/0/0. |

## Open limits (from GLM's review)

Non-blocking items from `glm:glm-5.3`'s `uncertain` list that remain
open as limits for implementation or future wording:

- **First hand-off callback wording (`rx.md:2034–2038`, `2126–2129`):**
  "first request DATA hand-off" intends the initial request DATA packet
  (including a `WouldBlock`-then-accepted retry), not only the first
  socket call; implementers must keep `WouldBlock` retries eligible and
  resends ineligible.
- **Socket-layer refusal of a resend (`seams` §5.4 pt 4 vs `rx.md`
  §5.12 pt 4 and `first-read-only-mount.md` §§5.10–5.11):** if owner
  checks pass and the socket layer refuses a resend's destination, the
  text leaves open whether RTO turns off or rearms within the deadline;
  bounded either way, untested in A34.
- **Opt-in flag vs procedure word (`rx.md` §5.7 pt 11):** eligibility is
  an opt-in flag at call start enforced by the two read-only builds, not
  by checking `w0` inside `ironafs-rx` (which stays AFS-free), so a
  future caller could mis-mark a state-changing call.
- **Server-side promise on resent `FetchStatus` 132:** if a server loses
  call state and re-runs procedure 132, it could lengthen its own
  server-side promise expiry; the client records only its one accepted
  reply, and a longer server-side promise is the safe direction.
- **Listing program counter end line (`rx.md:4438`, Q1 row 9):** the
  "lab listing program's end line" printing `request_retransmits` is not
  specified elsewhere in `docs/`.
- **Attempt-count phrasing and 7-call 1 MiB read (`rx.md` §6 pt 11,
  `first-read-only-mount.md` §6):** `"≤ 6 / ≤ 10 / ≤ 16 attempts"`
  counts logical sends plus one same-hold error repeat on the first
  send, and the "7-call 1 MiB read" figure is not derived in the
  paragraph that names 5 fileserver calls (the remaining 2 are the VL
  location calls).
- **Zero resends on kind calls (`first-read-only-mount.md` §6):** holds
  by derivation (1 s boot kind interval vs ≥ 1 s awake RTO with
  awake ≤ boot), not as a stated rule or an A34 case.
- **Duplicate or exceeds-window reply DATA (`rx.md` §5.7 pts 8, 11–12):**
  counts as hearing and restarts T without meeting the kept-reply stop
  rule, so resending can continue while out-of-window reply DATA
  arrives; benign and bounded by the deadline, unspecified and untested.
- **Fixed layout byte charge (`process-byte-account.md` §5):** the
  2,244,953 B known safety total is unchanged and does not yet itemise
  the per-call timer/retention flag or the `u64` counter; code sizing
  must account for them.

## Whole-change read, pins and checks

- **Pins.** Target base `6678722e9a17898a75480451e917a4af1d4bf6f8`; join `a9fe55ff9bbcf59eaaba2ae482424837263568a0`; last substantive commit
  `346fe1b7b1be8c18e345d0785cda5b773d692972`. Branch `m2a-90-request-resend` commits:
  - `0436b1bc733c499af8915558c7678b17395e7c9b` (2026-12-31, initial draft)
  - `ca3ee4960017371bb7b565056bf80a6af05698be` (2026-12-31, fix round 1)
  - `c2afdc03d65c111f7da44152698a1c009e6c33ea` (2026-12-31, fix round 2)
  - `e324edbbfbddffd7bd872304985a7bb82ff7749f` (2026-12-31, fix round 3)
  - `12949249a98a47485938b168c209daeed9e93eb6` (2026-12-31, fix round 4)
  - `58517a7aef0492865eef25a755bb039d231bb936` (2026-12-31, fix round 5)
  - `134f41384009dd9375b3f3ecb3ab29b841c3dc3a` (2027-01-01, fix round 6)
  - `346fe1b7b1be8c18e345d0785cda5b773d692972` (2027-01-01, fix round 7)
- **Fresh whole-change read.** `glm:glm-5.3` (`max`, uncalibrated on
  IronAFS) read every hunk of all six touched files against their
  surroundings at `58517a7aef0492865eef25a755bb039d231bb936`, checking
  scope, security, call-end purge, per-attempt guards, callback
  eligibility, route/T anchoring and all byte and call arithmetic: PASS
  0/0/1, SECURITY PASS*, WHOLE CHANGE PASS. Later changes are
  two edits of one row of case A34, each verified by the same seat.
- **Fix-round acceptance evidence.** Documents only (no runtime code);
  each fix round's evidence is the corrected specification text,
  verified arithmetic (`1,444 B` packet; `4/8/14` resends; `19/89`
  shared bounds; `26/188/234` logical calls; `2,768` walk calls) and the
  subsequent verification verdict.
- **Local checks.** all 17 repository checks and 4,736 tests pass; `reuse lint`, `cargo deny check` and gitleaks pass.
- **What stays for code.** Implementation in `ironafs-rx`,
  `ironafs-client` and `ironafs-rx-lab`, A34's 17 cases, F57, BC8,
  sizing of the added fixed state in `process-byte-account.md`, and ADR
  0015 rows 1, 1a and 2 evidence renewal before any lab run.

Written by gemini:gemini-4-neon-high for the maintainer.
