<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Three specification gates, narrowed claim by claim (#55, #56, #65)

Draft record. Class S. Part of
[#55](https://github.com/ironafs/ironafs/issues/55),
[#56](https://github.com/ironafs/ironafs/issues/56) and
[#65](https://github.com/ironafs/ironafs/issues/65). It bears on
[#90](https://github.com/ironafs/ironafs/issues/90), and uses the evidence of
[#51](https://github.com/ironafs/ironafs/issues/51) and
[#462](https://github.com/ironafs/ironafs/issues/462).

Three specifications each held back all protocol code with one question:
`rx.md` Q1 (all work on `ironafs-rx`), `vl-fs-read.md` Q1 (no codec merges)
and `directory-format.md` Q1 (nothing coded from 5.1). Since they were
written, stage A was recorded in `rx.md` 12.1, and an unshipped prototype
read a file by identifier and by name from released servers
([first record](2026-12-22-462-first-file-read.md),
[second record](2026-12-23-462-second-read.md)). This change replaces each
blanket question by a table: for each group of claims, the observations that
cover it, its state, the refusal that holds meanwhile, and the one experiment
that settles it. Only specification text changes. No code is written.

**The second design seat, the security seat, the verification of fix
round 2 and the whole-change read are open.** The author is
`claude-code:claude-mythos-5-2`, so every seat must come from another
family.

## Review

B, M and m are blockers, majors and minors. "Gemini" is
`gemini:gemini-4-neon-high`, reading a clean clone. Its verdict is
uncalibrated on IronAFS for specification text. Quota headroom was not
reported.

| Round | Range | Verdicts (B/M/m) |
|---|---|---|
| 1 | `5d946ba8..e571cc0b` | Gemini FAIL 6/9/4 |
| Fix 1 verified | `e571cc0b..c930be92` | Gemini FAIL 0/3/2: sixteen of the nineteen fixed, 13, 14 and 19 in part |
| Fix 2 | `c930be92..` the commit before this record's last | not yet verified |

### Findings of round 1

Each was checked at the source. All nineteen hold and none was refuted.
Every one was introduced by the first draft of this change. Row ids did
not change.

| No. | Severity; kind | Finding | Disposition |
|---|---|---|---|
| 1 | B; contract | `vl-fs-read.md` row 8 narrowed the UUID codec on a layout that is a lead alone, and its refusal only restated the normal rule | Fixed: row 8 waits. No UUID is encoded or decoded, `vl.get_addrs` is not sent |
| 2 | B; contract | `rx.md` row 12a opened ACK sending with trailer values no server was sent, a previous-packet word and gap entries not observed, and a delay timer | Fixed: row 12a waits. IronAFS sends no ACK until a run sends exactly its own |
| 3 | B; correctness | `rx.md` row 9's refusal read an extended ACK as a plain one, and accepted short plain ACKs that SA23 leaves open | Fixed: an ACK with bit 3 set is dropped (`ack_trailer_count`), a body under 21 + N + 16 is dropped (`ack_short`), and 5.1, point 6 waits in row 11 |
| 4 | B; contract | `directory-format.md` row 3 opened the vnode's place and `next` unseen, overstated the record, and row 4 read octets 16 to 19 | Fixed: row 3 narrowed (words carried unnamed; a `next` other than 0 is `IndexOutOfRange`); row 4 stops after 16 octets; 5.1, point 15 and 5.2, point 5 follow |
| 5 | B; consistency | `rx.md` row 3 put all of 5.9, point 4 in a waiting row | Fixed: point 4 but for its last paragraph is in row 15 |
| 6 | B; contract | Both `ironafs-proto` gates omitted ADR 0004 C6, point 3 | Fixed: a numbered condition in each, and in both closing paragraphs |
| 7 | M; contract | `vl-fs-read.md` row 5 opened the encoding of a file id whose word order is a lead | Fixed: no file id is encoded or decoded; the settling capture is named |
| 8 | M; contract | Dropped ABORTs and a later keepalive could raise trust unheard | Fixed: rows 3 and 7 tie the keepalive refusal to row 3 being open for ABORT |
| 9 | M; consistency | `rx.md` row 12c held all of 5.10, point 7 | Fixed: its first three items are in row 14 |
| 10 | M; contract | The new 12.1 entries lacked the client system and the capture tool, and condition 3 left B1 out | Fixed: both marked MISSING in each 12.1 and added to condition 3; B1 added to condition 3 where a row rests on it |
| 11 | M; correctness | `directory-format.md` row 1 opened 5.1, point 5, which the page does not show | Fixed: row 1 narrowed; the slots refusal is fail closed |
| 12 | M; missing mechanism | `vl-fs-read.md` row 10 had no refusal of its own once Rx reports `Aborted` | Fixed: every `Aborted` is row R23 while row 10 waits |
| 13 | M; consistency | `rx.md` points in two rows or in none | Fixed in part in round 1; the rest in round 2 (below) |
| 14 | M; consistency | `vl-fs-read.md` row 1 swept in waiting points; row 6 and the closing paragraph disagreed | Fixed in part in round 1; the rest in round 2 (below) |
| 15 | M; consistency | `directory-format.md` row 8 swept in waiting points; 5.4, point 8 was in no row | Fixed: row 8 names exact points; section 6, points 4 and 5 and 5.4, point 8 are placed |
| 16 | m; correctness | SB3 and SB7 said more than the records | Fixed |
| 17 | m; consistency | This record and `rx.md` row 5 differed on a clear bit toward the VL service | Fixed: row 5 gives its reason, and the table below says "open, as a trigger" |
| 18 | m; consistency | Cross-references in `rx.md` Q1 | Fixed |
| 19 | m; other | This record's site-selection row and placeholders; `directory-format.md` 10.6 | The row and 10.6 fixed in round 1. The results of the checks are under "Checks" |

The reviewer also left three questions for the owner: whether a run by
our own sender, with a checker that had not passed review, may be
OBSERVED at all; whether README, "Status" blocks every merge; and
whether private material holds the missing provenance. The first two are
in "Contradictions and limits found" and "least sure of" below.

### Findings of the verification of fix round 1

All five hold. The first two were left by fix round 1, which named
points by hand; the completeness pass below replaces that.

| No. | Severity; kind; origin | Finding | Disposition |
|---|---|---|---|
| 1 | M; consistency; fix round 1 | `rx.md`: section 6, point 3's short forms open in row 15 against row 9; 5.7, point 6's range rules in no row; section 6, point 7's RTT sentence open; 5.7, point 8 in two rows | Fixed: row 9 holds 5.4, point 12, 5.7, point 6's range rules and section 6, points 2 and 3; row 11 the RTT sentence; rows 10 and 12b split point 8 by name; row 15 names its points of section 6 |
| 2 | M; consistency; fix round 1 | `vl-fs-read.md`: the arguments of 5.1.4, point 4, 5.8's V1 and A1, A8 and A10 in no row; A9 open; 12.2 called XDR results OBSERVED | Fixed: row 5 holds those arguments, row 10 V1 and A9, row 6 A1 and A8, row 4 A10; 12.2 splits the framing row and keeps results UNVERIFIED |
| 3 | M; other; fix round 1 | This record called finding 19 fixed with a placeholder left | Fixed: the disposition says what was done, and the results are under "Checks" |
| 4 | m; consistency; fix round 1 | Stale rows in this record's tables after round 1 | Fixed: the directory table, the provenance point and the owner's rows 0 and 4 |
| 5 | m; consistency; fix round 1 | `rx.md` row 12a named no experiment for a missing-packet entry; `directory-format.md` row 1 left 5.1, point 5 out of its claims and called a narrowed row waiting | Fixed |

### Completeness pass

Done by a small script after fix round 2, at the commit before this
record's last. For each specification it takes every numbered point of
the sections its Q1 covers from the specification's own numbering (a
section without numbered points counts as one unit; `vl-fs-read.md`
5.8's four entries and section 6's eleven rows count singly), and
checks a hand-written map of the rows against it: each unit is in
exactly one row, or is split into named clauses that are each in
exactly one row; every row named exists; and each row's text cites the
section of every unit mapped to it.

| Specification | Units | Whole, in one row | Split | Clauses of the split units | Rows | In no row | In two rows |
|---|---|---|---|---|---|---|---|
| `rx.md` (5.1 to 5.12, sections 6 and 7) | 102 | 87 | 15 | 33 | 17 | 0 | 0 |
| `vl-fs-read.md` (5.1.1 to 5.9, sections 6 and 7) | 71 | 63 | 8 | 16 | 10 | 0 | 0 |
| `directory-format.md` (5.1 to 5.6, sections 6 and 7) | 54 | 52 | 2 | 4 | 8 | 0 | 0 |

Its limit: the map is the author's reading of each row's words. The
script proves that the map is complete and without overlap, and only
coarsely that the rows say what the map says. It found one more
overlap before it passed, 5.4, point 11 of `rx.md` in rows 1 and 4,
now in row 4 alone.

### After the fix rounds: what the gate frees

Less than the first draft said. Rx may hold its header and plain-ACK
decoder, connections, one call at a time, receiving, and sending one
packet, but sends no ACK, so it is not shown to work against a server.
`ironafs-proto` may hold only its own rules (row 1 of `vl-fs-read.md`
and row 8 of `directory-format.md`) until condition 3's MISSING
provenance is recorded for B2 and B3 (or an owner ruling on ADR 0004,
N31, point 1); request framing, the four procedure numbers and
`vl.get_entry_by_name` arguments wait on condition 3, and it encodes no
file id and no UUID. The directory decoder does not merge.

### Rows that later evidence must revisit

Two branches sit on this one and bring recordings of their own. This
table is right on this branch's evidence only. They must revisit:

- **The Rx campaign's branch:** `rx.md` rows 6 (channels), 9 (ACK
  forms), 11 (retransmission and the window), 12a (the ACKs to send,
  their timing and trailer values), 12b (feedback ACKs), 12c (pings),
  and row 3 if any control packet was captured; and conditions 2 and 3
  for fixtures and provenance.
- **The layouts' branch:** `vl-fs-read.md` rows 4, 5 (the file id's
  order, padding), 6 (every reply layout), 7 (site flags), 8 (the UUID)
  and 2 (reply framing); `directory-format.md` rows 1 (point 5), 2, 3
  (`next`, the identifier words), 4, 5 (the bucket rule's branches) and
  6; and each condition 3.

## What changed

- **Each Q1** is now "The gate, claim by claim", with three states. *Open:*
  every wire fact the code reads or writes is OBSERVED in the
  specification's 12.1 under the gate's conditions, or the row needs no
  fact about a peer; its code may be written, and merges only as README,
  "Status", allows. *Narrowed:* part is OBSERVED under those conditions,
  and a stated refusal keeps the rest out. *Waits:* nothing is coded,
  and a stated refusal holds. Under ADR 0004, N31, point 1 (Firm), each
  condition 3 blocks a row-state change on B1/B2/B3/SB evidence until
  the MISSING provenance (or an owner ruling) is recorded. A row changes
  state only by a class S revision that records the new observation.
- **Each 12.1** gains the prototype's runs as observations, with the two
  records' own limits: `rx.md` SB1 to SB7, `vl-fs-read.md` B2 and B3,
  `directory-format.md` B2. Only what a server accepted or sent is recorded
  as observed. The program's own bytes state no layout.
- **Labels.** `vl-fs-read.md` labels the two services, four procedure
  numbers, the file id's three words, one address word and one name form as
  OBSERVED. `directory-format.md` 5.1 gains point 15, what one fetched page
  bears out. `rx.md` notes the served clear-bit connections in 5.6, point 1
  and Q4.
- **Refusals that use existing rules.** No counter, error kind or outcome is
  added. `rx.md` section 7 widens the "When" of `StartRefused`.
  `directory-format.md` 5.2 gains point 5: a constant that rests on a
  waiting row takes the value the row states.
- The three status dates and index rows move to 2026-12-24. All three stay
  drafts.

## What the change does not do

- It weakens no rule. ADR 0001, ADR 0004 C6 ("No specification, no code";
  a fact without a public source is never coded from), ADR 0006 and the
  source rules of the specifications' README stand as they are. A claim that
  is UNVERIFIED or MISSING stays so, and nothing is coded from it.
- It does not settle `rx.md`'s test 14, #236 or #81's receipt. They stay
  due, for the rows that name them. #55, #56 and #65 stay open.
- It lifts no part of README, "Status" (see "Contradictions" below).
- It adds no observation of its own. No recording was opened for it.

## Re-check first

Read at source for this change: the three specifications in full where
they carry labels, the README's "Status", "Sources and provenance" and
"Labelling claims", ADR 0004 C6 and N31, ADR 0006 decision 2 and its tests,
both #462 records and the findings list, the record of the three
corrections, the stage A record, and the issue texts of #90, #65, #56, #51,
#81 and #236.

| Part | On main | Remains | Blocked by |
|---|---|---|---|
| Stage A in `rx.md` | Done: SA1 to SA28, with venue and run | Fixtures under the crate | A person's inspection of each reduced fixture |
| Test 14, #236, #81's receipt | Not run | All of it | The test cell (#47), a qualified sender (#235) |
| `vl-fs-read.md` layouts | Not stated. Two readings of the stock client's recordings agree (#51's last comment) but are in no record | Writing them into 12.1 and 5.1 | The written rule on raw captures (below) |
| `directory-format.md` layout | One page borne out by the second #462 session | Several pages, long names, the bucket rule's cases, `.` and `..` below a root | Stage B, not run |
| The later campaign | Run, not analysed (#51's last comment) | Its analysis | — |

## Claim by claim

"Proven" means OBSERVED by a recording or a run that a record on main
describes. "Corroborated" means two published sources that the register of
editions accepts as independent. "Open" is everything else. Evidence is
named by record and section only.

**No claim in the three specifications is corroborated by two published
sources.** Where two leads exist, the register itself says they do not
corroborate each other: the capabilities draft and the registry for the
64-bit fetch (row E9), and the reference page and the directory draft (row
E4). The claim-record rows that `rx.md` cites were re-read against the same
draft. Even two independent leads would not open a row: README rule 14
needs an allowlisted passage or a black-box fixture.

### rx.md

| Claims | State | Evidence |
|---|---|---|
| 28-byte header, field offsets, network byte order | Proven | 12.1 SA1; first #462 record, the row for 5.1 |
| DATA and ACK type values; the type-`0x0d` form | Proven | SA8, SA27 |
| Direction, request-ack and last-packet flags on DATA and ACK | Proven | SA9 to SA11 |
| Epoch word and connection word as identity; call numbers from 1; serials per sender | Proven for the cases seen | SA2 to SA4, SA7 |
| A drawn identity is accepted; bit 31 clear is accepted by a file service | Proven for one release, by a sender of our own | SB1, SB2 |
| Plain ACK layout: count, table, three octets, four words; codes 1, 6, 7, 8, 9 in the exchanges seen | Proven | SA19 to SA26, SA28 |
| Null class: index 0; bytes 24 and 25 not zero on some ACKs | Proven | SA16, SA17 |
| BUSY, ABORT, ACKALL, CHALLENGE, RESPONSE: values, payloads, contexts | Open | SA8: none captured |
| The 30-bit id and 2-bit channel; four channels | Open | SA3: only low bits 00 |
| Extended ACK form; negative entries; codes 2 to 5 | Open | SA12, SA20, SA22 |
| Retransmission, window growth, the meaning of the four trailer words | Open | none; Q12, Q19, Q26 |
| A first call number above 1; a keepalive's identity | Open | test 14 not run |
| Bit 31's meaning; a clear bit toward the volume location service | Open as an observation. Row 5 keeps the clear bit open as code: it is ADR 0006 D1.1's decision and fails closed on a changed word; the VL read is a trigger | SB2's limit |
| A client's own ping; the 46-byte PING | Open | SA25: pings came from file servers only |

### vl-fs-read.md

| Claims | State | Evidence |
|---|---|---|
| File service 1 at port 7000; VL service 52 at port 7003 | Proven for one release | 12.1 B2, B3 |
| Numbers 132, 65537, 527, 533 | Proven for one release | B2, B3 |
| A file id is three 32-bit words, the volume id first | Proven | B2, B3 |
| An address is one word, most significant octet first | Proven for one address | B3 |
| A fetch reply: zero word, count, data, 120 further bytes | Proven for two objects | B2, B3 |
| Unnamed site flag bits; the UUID's two directions | Proven (presence, directions) | B1 |
| Numbers 526, 155, 65536, 130, 149 | Open | the registry alone |
| Every position in the status record, callback promise, volume sync record and VL entry | Open in the specification | B2 and B3 show a layout was decoded; no record states it |
| Site flag meanings; access-mask bits; abort codes; data version width; padding | Open | Q3, Q4, Q7, Q8, Q10 |

### directory-format.md

| Claims | State | Evidence |
|---|---|---|
| Page 2048, record 32; page count and tag; bucket heads; an entry's two identifier words in their order and its name's start; byte order | Proven for one page and one entry | 12.1 B2; 5.1, point 15 |
| `..` names the directory itself at a volume root | Proven for three roots | B1 |
| The bucket rule | Open as to its branches | B2: right for one page's names (program); branch and high octets not recorded |
| More than one page; the slots of page 0 below the bucket heads; a `next` other than 0; which identifier word is the vnode; a name of 16 octets or more; the legacy format; `.` and `..` below a root | Open | none |

## What may start and what may merge

"Merge now" means: once this change has passed its class S review and
landed, with a reduced fixture for each wire fact (each Q1's condition 2),
and subject to the owner's ruling on README, "Status" below.

| Piece of client code | May start now | May merge now | Waits for |
|---|---|---|---|
| `ironafs-rx`: header codec, DATA, plain ACK decoding in its full length, type drops, its fuzz target (#90 part a) | Yes | Yes | — |
| `ironafs-rx`: ABORT, BUSY, ACKALL, CHALLENGE, RESPONSE; the extended and short ACK forms | No | No | Refused reads captured from a stock client (ABORT); #236 (BUSY, call-0 ABORT); Q14 |
| `ironafs-rx`: connections and calls, one call at a time per connection, identity draw and reservation, receive and completion (#90 part b) | Yes | Yes | Channels 1 to 3: overlapping stock calls (Q17) |
| `ironafs-rx`: sending one DATA packet per direction, never resent | Yes | Yes | — |
| `ironafs-rx`: every ACK it sends | No | No | A run that sends exactly the ACKs of 5.5, point 4 and 5.7, point 9 |
| `ironafs-rx`: transmit window, retransmission, congestion, trailers applied (#90 part c) | No | No | Loss at the hop, a stock client's multi-packet store, Q26 |
| `ironafs-rx`: feedback ACKs, own ping, reachability PING | No | No | The hop campaign; Q16; Q7 |
| `ironafs-rx`: acceptor role, caps, overload, pause, the unverified budget (#90 part d) | Yes | Yes, with no BUSY, no ACK and no reachability PING | #236; row 12a; Q7 |
| `ironafs-rx`: class interface and null class (#90 part e) | Yes | Yes | Challenge paths: a class other than null |
| `ironafs-rx`: keepalive start with a drawn call number | No | No | Test 14's keepalive case (#81), and row 3 open for ABORT |
| `ironafs-proto`: grant evaluator with an empty table, rights report, error set, request refusals, checks over decoded values | Yes | Not before the wire time table is reviewed (C6, point 3) | Known bits: Q7 |
| `ironafs-proto`: request framing, the four numbers, the arguments of `vl.get_entry_by_name` | No | No | Condition 3: B2 and B3's MISSING provenance (or an owner ruling on ADR 0004, N31, point 1); then C6, point 3 and README, "Status", to merge |
| `ironafs-proto`: any request that carries a file id; the UUID; `vl.get_addrs` | No | No | A capture with a known, distinct vnode and uniquifier; a UUID fixture |
| `ironafs-proto`: every reply decoder (status, fetch, VL entry, addresses) | No | No | The layouts written into 5.1 from the stock client's recordings, no new run; then stage C |
| `ironafs-proto`: the five procedures not yet observed | No | No | A stock capture of each |
| `ironafs-proto`: site selection | Yes (it refuses every site) | Not before the wire time table is reviewed (C6, point 3) | Q8's campaign, before any lookup can succeed |
| `ironafs-proto`: abort classification, variant memo, fallback on abort | No | No | `rx.md` row 3, then Q10 |
| `ironafs-proto`: directory decoder | Row 8's own checks only (rows 1, 3, 5 and 6 wait on condition 3) | No | Condition 3 (B2's MISSING provenance, or an owner ruling on N31, point 1) and the bucket rule's branch from the second session's material; then only one-page directories whose names are at most 15 octets, lie one to a chain, hold no octet of 128 or more, and take an observed branch without yielding bucket 128 (every other name refused with `WrongBucket`), plus C6, point 3 and README, "Status". Stage B (Q5) for the rest |

## Contradictions and limits found

1. **README, "Status", against practice.** It says that code implementing a
   `draft` specification does not merge. Every specification but one is a
   draft, and crates that implement drafts are on main. The three
   specifications have review records and index rows, the README's own
   condition for leaving `draft`. This change touches neither the rule nor
   the status lines. Until the owner rules, "may merge" above is conditional.
2. **Raw captures and models.** README rule 4 keeps raw captures out of
   model prompts. The maintainer lifted that for this lab's recordings
   (#51), and both 12.1 sections say that the written rule is still the
   stricter one. The first step for `vl-fs-read.md`, writing the agreed
   readings into the specification, rests on readings made under that
   permission. The written rule should be amended or the readings redone
   under it; that is a policy decision, not this change's.
3. **Provenance of the prototype's runs and of B1.** Both records mark
   the server release MISSING, and neither gives the client's operating
   system and version or the capture tool and its version. B1 lacks all
   three and was read under the permission of point 2. Under ADR 0004,
   N31, point 1 (Firm), each gate's condition 3 blocks any row-state
   change (and writing or merging code) on B1/B2/B3/SB evidence until
   that provenance (or an owner ruling on N31, point 1) is recorded.
4. **Other gates stand.** `wire-time.md`, `callbacks.md` and
   `keepalive-and-server-time.md` each still hold their code back. ADR
   0004 C6, point 3 puts the wire time table before `ironafs-proto`.
5. **`vl-fs-read.md` 5.4's order of checks** is still open in #65 and is
   not part of this change.

## For the owner

**Experiments, smallest set first, by what each frees.**

| Order | Experiment | New lab run | Frees |
|---|---|---|---|
| 0 | Write the two agreeing readings of the stock client's recorded lookup, status and fetch calls into `vl-fs-read.md`, with fixtures. Read the server release, the client's system and the capture tool's version from the #462 sessions' material, and settle B1's provenance | No | Every reply decoder of the read path; the fixtures' provenance |
| 1 | Stage B: the stock client lists crafted directories (several pages, long names, high octets, `baacy`, one chain, empty, below a root) | One | The whole directory decoder |
| 2 | Stage C, part one: one site's version or release state changed at a time; one ACL right and one mode bit at a time; files of sizes around a multiple of four | One campaign | Site selection, so that a lookup can succeed; the grant table, so that reads can be cached; padding |
| 3 | A stock client's refused reads: a missing volume, a removed file, a refused permission | One | Receiving ABORT, the `Aborted` outcome, the error mapping for those codes |
| 4 | The prototype's reads, of one packet and of the lab's 64 KiB and 1 MiB files, sending exactly IronAFS's own ACKs and trailers | One | `rx.md` row 12a: every ACK IronAFS sends, without which the open Rx subset is not shown to work |
| 5 | One request and one reply dropped at the hop, stock client and server | One | Retransmission of the single packet, feedback ACKs |
| 6 | Overlapping calls from a stock client | One | Channels 1 to 3 |
| 7 | Test 14 at the test cell, #236, #81's receipt | Several | BUSY, the keepalive start, the closing of #55 |

**Existing recordings that may answer a question without a new run.** #51's
last comment says the later campaign has not been analysed. Nothing on main
says what it holds. #51's plan for a second campaign named reads with known
packet counts, an MTU change at the hop, client restarts and parallel calls,
and a call kept open while no data flows. If it ran that plan, its analysis
could answer `rx.md` Q15 (ACK timing by reply size), Q12 and Q20 in part,
Q17 (identity allocation and channels) and Q16 (a silent call).

The first campaign's recordings were analysed for Rx. Its procedure bodies
are in no record. They may answer: the status record for three file sizes;
the VL entry; whether a volume name of another length is padded; the first
file id a stock client asks for at a volume root, which bears on
`directory-format.md` Q6; and three root directories.

The second #462 session's material may answer, without a run: which branch
of the bucket rule that page's names took; whether a UUID octet was 128 or
more; whether the first directory packet asked for an ACK; and whether
calls 213 and 214 came.

## What the author is least sure of

1. **That a run by our own sender makes a claim OBSERVED.** README rule 4
   speaks of released software run as a black box. Here the server was, the
   client was not. The specifications already carry B1 as OBSERVED from a
   record alone. The change records only what a server accepted or sent,
   and adds the missing release as a merge condition. A reviewer may hold
   that these rows must stay UNVERIFIED until a stock capture.
2. **That reduced stage A tables count as fixtures with provenance.** They
   are kept privately. The gates ask for a checked-in fixture per fact.
3. **Dropping types 3 to 7 as `unused_type`.** It is stricter than ADR 0006
   decision 1 in every case, but it also means no ABORT event reaches the
   user, so the trust lowering of D1.5 and D1.6 never fires while the row
   waits. Whether that is within ADR 0006 needs the security seat.
4. **Whole-word matching of the connection word.** It is argued right under
   both readings. On the incoming side it counts one peer connection as up
   to four records against `rx.in.conns_per_peer_max`.
5. **Sending no ACK at all** (row 12a after fix round 1). It is what the
   evidence on this branch supports, and it leaves the open Rx subset
   unproven against any server. The stock client's own trailer values
   were seen and accepted; IronAFS's were not.
6. **No retransmission at all** makes the open subset useless on a lossy
   path. It is the honest state of the evidence, not a design.
7. **Refusing volume names and fetch counts that are not a multiple of
   four.** Strict, and it makes most real reads fail until padding is
   observed. The alternative, taking padding from XDR's rule, assumes these
   fields are XDR strings and opaques, which is not observed.
8. **The directory decoder not merging over the bucket rule.** The other
   reading is to merge it without 5.4, point 11's check. That would drop a
   check on hostile input, so it was not taken.
9. **Row boundaries.** Each row cites points by number. A point that mixes
   an observed and an unverified sentence, as many in `rx.md` do, is easy
   to cite too widely.

## Checks

No definition in code was added or changed, so there is no consistency
pass.

All EXECUTED on 2026-12-24 at `4d6b30226d9892729912ce756707c82f16843ae5`,
the commit before this record's last. That last commit changes only
this record.

- `cargo xtask reuse-report --worktree HEAD` and
  `cargo xtask reuse-report 5d946ba8..HEAD`, on macOS arm64: both exit
  0. The range report lists no added or changed definition.
- `reuse lint`, on macOS arm64: exit 0, 1067 of 1067 files with licence
  information.
- `cargo xtask check`, on a Linux x86-64 build machine: exit 0, 2664
  tests run, 2664 passed, 18 skipped. There it skipped its `reuse` and
  `cargo-deny` steps, which are not installed on that machine. `reuse
  lint` ran on macOS as above. `cargo deny check` was not run for this
  head: MISSING. The change touches no manifest and no lock file.
- The full check was not run on macOS for this head. Two earlier runs
  there were stopped while they waited for a build slot.

Written by claude-code:claude-mythos-5-2 for the maintainer.
