<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The calls a file service makes to a client, from the recordings (#66)

Draft record. Class S. Part of
[#66](https://github.com/ironafs/ironafs/issues/66). It uses the evidence
of [#51](https://github.com/ironafs/ironafs/issues/51) and of
[#462](https://github.com/ironafs/ironafs/issues/462), and follows the gate
by claim of `callbacks.md`, section 13, Q1, whose "place kept" in 12.1 it
fills.

`callbacks.md` holds every received call back from merged code until rows 2
and 4 to 11 of its Q1 are open, and said that whether a file service sent
213 or 214 was MISSING. The lab's recordings hold 42 calls that a file
service started: 26 to the stock client in two campaigns, 16 to the lab
prototype in five sessions. This change reads them and writes what they
show into `callbacks.md`: 12.1 (CB3 to CB7), the labels of 5.1 and 5.5, and
rows of Q1 (after fix round 1: the state of three, 2, 4 and 7). Only specification text changes. No rule, cap or decision
changes, and no code or fixture is added.

**Nothing here is reviewed.** Seats, findings, fix rounds, the security
seat and the whole-change read are open. The author is
`claude-code:claude-mythos-5-2`, so every seat must come from another
family. This change sits on the gate change for `callbacks.md` and
`wire-time.md`, whose review still runs; row ids are kept as they were.

## How the recordings were read

- A program read the raw recordings: Python's standard library, no
  protocol analyser. It printed reduced tables: for every call its time,
  who started it, the epoch and connection words, the call number, the
  first request word and the lengths; the header fields of each packet of
  the calls a file service started; the words of their requests and
  answers; and, for each such call, the client's call that came last
  before it and whether that call's reply came after the client's answer.
- The model that wrote the program read those tables and the lab's own
  logs and records. No model read a recording.
- The maintainer allowed models to read this lab's recordings on
  2026-12-08 and again on 2026-12-24. ADR 0001 and the specifications'
  README, rule 4, still state the stricter rule; the route used keeps raw
  captures out of every model prompt.
- No source, header, file name or identifier of another AFS or Rx
  implementation was used, and no web source. A word that no input varied
  is named by position and labelled MISSING.

## What was observed

| Id | Observation | Cases |
|---|---|---|
| CB3 | Every call a file service started began with 65538, 213 or 214: service word 1, class byte 0, from port 7000 to the client's port 7001, three packets each | 42: 25, 16 and 1 |
| CB4 | 65538 is the number alone. The stock client answers 440 bytes: a word 1, its UUID zero-extended, one address, a mask and 1500 each 32 words on, and two last words 1, 1 | 25 requests; 17 stock answers over 4 client lifetimes |
| CB5 | 213 carries the sending server's UUID, sign-extended, and is answered with no bytes | 16; the UUID checked against the VL service's entries in 11 |
| CB6 | 214 carried the client's own UUID, sign-extended, 1,161 s after the client's last call to that server; the stock client answered with no bytes | 1 |
| CB7 | A first call ever: 65538 then 213. A first call after a client restart: 65538 on the old connection, then 65538 and 213 on a new one. A first call on a further connection: 65538 alone. Any other call: nothing. The client's waiting call was answered after its answers | 21 client calls (12, 4, 5) that drew 41 server calls; all 21 in that order |
| 12.1, point 6 | The promise record in status replies: 1, a number of seconds that falls with time, 2 | 274 copies |

Not recorded at all: a break (204, 65543), 205, 206, 211, 212, a restart
of a file server, an ABORT, a client that refuses or stays silent.

## Rows of Q1

| Row | Before | After | Why, and what keeps it there |
|---|---|---|---|
| 2 | narrowed: the number not read | open | Its "settled by" asked for the first word of the calls made to the stock client, read from raw bytes with provenance: CB3 |
| 4 | waits | open | Its "settled by" asked for the stock client's recorded request and answer: CB4. That the call changes no callback state stays IronAFS's decision |
| 5 | waits | waits (narrowed at first; put back in fix round 1) | The recorded answer's layout is kept as evidence. Nothing varied its first word or its last two, and no answer is built or sent |
| 7 | waits | narrowed | 213 and its empty answer, with two client restarts, handled as a reset by IronAFS's own fail-closed choice. 205 and 211 never came; a server restart was not recorded (TC1) |
| 10 | waits | waits | 214 came once and the stock answer is recorded; that is half of TC4. 206 and 212 never came |
| 12 | waits | waits | The three words are recorded as values only |
| 6, 8, 9, 11, 13 | waits | waits | No evidence here |

Rows 1 and 3 are untouched. **No merged code receives a call yet:** that
still needs rows 5, 6 and 8 to 11.

## Contradictions

None with a rule of `callbacks.md` or with an ADR. Three points for the
reviewer, none a contradiction:

1. **A reset arrives inside the client's first call to each server.** In 16
   of 16 first contacts the file service sent 213 after the client's first
   request and before its reply. Under 5.6, point 9, row R1 every key of
   that server then advances. The client's request was sent before the
   advance and the server's reply comes after it, so that reply fails its
   fence. Whether the cost stays at one repeat is not known: section 13,
   Q12, added in fix round 1, names the three things that decide it.
2. **The stock client answers 214** when it names the client's own UUID.
   The specification keeps 214 pending and refused until TC4; the rule
   stands.
3. **The stock answer to 65538 names one address and ends in 1, 1.**
   IronAFS's own choice is an empty list and one word of 0 (5.5, points 3
   and 4). No recording shows a server meeting that answer (Q5, TC3).

Known before: `rx.md` 5.10, point 7 limits a reply to an unverified source
to twice the bytes received; this request is 4 bytes after its header and
the stock answer 440.

## Provenance

From the lab's own records: its root's package manifest of 2026-12-06
(Debian's OpenAFS 1.8.16.1-1 packages, Linux 7.1.8-1, tcpdump 4.99.6-2 with
libpcap 1.10.6-2), the two signed campaign records, and each run's logs.

- **Server release.** In all five prototype sessions the log of every file
  server read from prints the package line `openafs-fileserver 1.8.16.1-1`.
  12.1 said that line had not been read; it is there. The two stock
  campaigns' logs print no version line: MISSING from those runs, and
  resting on the manifest and the signed records.
- **Client system.** Every run's logs open with the kernel string of the
  manifest's package. The stock client's own version line is printed
  nowhere: it rests on the manifest.
- **Capture tool.** Its version line is printed in no log: it rests on the
  manifest. Each window's capture message file gives the link type and the
  snapshot length.

## What would open the rest

| Experiment | Opens | Lab session | Test cell (#47) |
|---|---|---|---|
| A second client changes a file the stock client holds; then several; then a release of a read-only volume it reads | rows 8, 12 and 13 in part | Possible, with a change to the lab's scripts: the database server's own client exists but is stopped, and its token destroyed, before the first window; it would have to run and write inside a sealed window | Yes: two clients are its normal state |
| The stock client idle past 1,161 s for each server, then one call | row 10, the trigger of 214 | Yes: one window of 20 minutes or more | Yes |
| A restart of a file server under a mounted stock client, then one call | row 7 (TC1) | Yes: the lab already freezes and releases that service | Yes |
| The prototype answers 65538 with no address and one word of 0 | rows 5 and 6 (Q5, TC3) | Yes | Yes |
| The prototype refuses 214, and in another run answers nothing | rows 10 and 11; what a spike may expect | Yes, after the idle wait | Yes (TC4, TC1) |
| A stock client with two addresses | row 5: the first word and the list | No: the client has one link by the lab's isolation proof | Yes |
| A crafted call of an unassigned number to a file server | row 11 | As #236 plans | — |

## Limits

- One lab, one server release, the null class, IPv4, an anonymous caller,
  a client with one address.
- The order in CB7 is an order. No recording holds a client that did not
  answer.
- 214 rests on one call.
- No reduced fixture is proposed for these calls yet; Q1's condition 2
  lets nothing merge without one.
- `rx.md`, `wire-time.md` and `vl-fs-read.md` are not changed. The promise
  record's reading is left to `wire-time.md`.

## What the author is least sure of

1. **Opening row 4.** The row's claims include a role, "asks for the
   client's identity". The answer's content and the server's later use of
   the UUID bear it; a reviewer may hold that a role is never observed.
2. **Narrowing row 5 with a refusal that sends nothing.** Settled in fix
   round 1: the row waits again, and the table stays as evidence.
3. **Counting the prototype's sessions.** They add 16 calls a server
   sent, from fresh machines, and nothing about any answer.
4. **Provenance that rests on a manifest.** The stock campaigns' release
   and every run's capture tool are stated by the lab root's manifest and
   not by the runs. Row 2 and row 4 were opened on it.

## Checks

`reuse lint` and `git diff --check` were run by the author. The full local
check is the controller's.

## Seats

None yet.

## Join with the gate change's later head

The gate change for `callbacks.md` and `wire-time.md` moved to d05380c3
while this one was written. It was merged in as a merge commit and the
rows were settled once on its text: each row keeps the gate change's
claims column, with its citations of 5.1.1, point 1, and takes this
change's evidence, state, refusal and "settled by" for rows 2, 4, 5, 7,
10 and 12. Row 9 is the gate change's: it opens only by a captured
extended break and its reply. Its paragraph on rows 9 and 11 stands.

**Completeness pass.** The gate change's own script was copied unchanged
and run on the joined specifications. It checks that every numbered
point of the sections Q1 covers is in exactly one row or split into
named clauses, and compares the points each row cites with its map,
both ways. Result at the join: PASS, exit 0.

| Specification | Units | Whole | Split | Clauses | Rows | Missing | Extra | Rows whose citations differ from the map |
|---|---|---|---|---|---|---|---|---|
| `callbacks.md` | 65 | 57 | 8 | 33 | 13 | 0 | 0 | 0 |
| `wire-time.md` | 31 | 28 | 3 | 11 | 8 | 0 | 0 | 0 |

**Would rows 7 and 10 split by procedure?** The gate change's record
notes that they could, and left it to this evidence. The counts: 213
came 16 times, 214 once, and 205, 206, 211 and 212 never, in 42 calls
of one release.

- *Row 7.* A split is supported. 213 has its number, its argument and
  its empty answer recorded at every first contact and after two client
  restarts, and would stand alone as a row that lacks only a restart of
  a file server. 205 and 211 have nothing, and a release that never
  sends them could never open their row; kept together, they hold 213's
  row at narrowed for a reason that is not 213's.
- *Row 10.* A split is supported in form and changes less. 214 has one
  call and the stock answer for the client's own UUID; alone it would
  still wait, for TC4's other half. 206 and 212 have nothing, and 212's
  answer also waits on rows 5 and 6.

Neither split is made here.

## Fix round 1

The joined branch (0de9c9db) was read by `agy`:`gemini-4-neon-high`: FAIL,
0 blockers, 4 majors, 3 minors. Each finding was checked at the text and
against the reduced tables. All seven hold; none is refuted. Counts were
taken from the tables by a script, `trigcount.py`, kept with the private
tables. This section replaces what the record says above where they
differ.

| # | Severity, kind, origin | Finding | Disposition |
|---|---|---|---|
| 1 | major, contract; introduced by this change | Rows 7 and 10 could open on a record that no supported release sends a number | Fixed. A negative record opens nothing on any row: it can only move a class S revision to take the number off the allowlist or to split the row. Rows 7 and 10 now ask for a server that sends each number, with the stock client's answer. In 42 calls, 205, 206, 211 and 212 came 0 times |
| 2 | major, contract; introduced by this change | Row 5 was narrowed although nothing may be built from it and half its table is MISSING or UNVERIFIED | Fixed. Row 5 is back at waits. CB4 and the table of 5.5, point 3 stay as evidence, and "the first of 32 places" is marked DERIVED: one address and 31 zero words are what was seen |
| 3 | major, consistency; introduced by this change | Row 7 opened 213's handling as a reset while 5.1.2 labels that role UNVERIFIED; row 4 opened a role 5.1.2 left UNVERIFIED | Fixed. 5.1.2 labels 65538's asking for identity and address as OBSERVED (CB4, CB6) and leaves capability discovery UNVERIFIED. For 213, row 7 and 5.1.2, note 3 say that handling it as rows R1 and R2 is IronAFS's own fail-closed choice, with the role UNVERIFIED until a restart of a file server is recorded. Checked against ADR 0004: C31 is a Working decision whose table gives a reset no effect but a new suspect epoch, and C6, point 4 (Firm) bars coding from an unsourced fact, which the choice does not use; no Firm point forbids it |
| 4 | major, correctness; introduced by this change | The cost of the first-contact reset was understated and the order misstated; CB7 hid two confoundings | Fixed in text; no mechanism changed. CB7 now records that all 16 first calls were 65540 and all 5 on a further connection were 132, and that a new epoch word with the same UUID was never seen. The record's contradiction 1 is corrected. The three risks to a first read are one new open question, Q12, with the measurement that settles each |
| 5 | minor, correctness | "Nothing else passed" after 214, though the client's idle packets went on | Fixed in CB6 |
| 6 | minor, correctness | 41 server calls were counted as 41 cases | Fixed. 21 client calls (13 stock, 8 in the sessions) drew 41 server calls (25 and 16); all 21 in the stated order |
| 7 | minor, consistency | Five stale passages | Fixed, each where named |

**Rows after this round.** Row 2 open; row 4 open; row 5 waits; row 7
narrowed (213 and its empty answer, handled as a reset by IronAFS's own
choice); rows 6 and 8 to 13 wait. Against the base change, the rows whose
state differs are 2, 4 and 7 only.

The reader's notes on the checking script's strength stand as limits: it
does not assert the client's port on a server's call, tests sign
extension by the presence of a high word, and keys identities by label.
The observations they bear on were also read from the word tables.

The completeness pass after the round: PASS, with the counts of the join.

## Fix round 2

`agy`:`gemini-4-neon-high` verified fix round 1 at 9f73d856: FAIL, 0
blockers, 1 major, 3 minors. It found findings 1, 3, 5 and 6 of round 1
fixed and 2, 4 and 7 partly fixed; what was left is below. It also read
the handling of 213 as IronAFS's own choice against ADR 0004 C6, point
4, C31 and N31, and found it allowed. All four findings hold; none is
refuted. Wording only; no mechanism changed.

| # | Severity, kind, origin | Finding | Disposition |
|---|---|---|---|
| 1 | major, correctness; introduced by fix round 1 | Q12 treated IronAFS's own wait for the tick as uncertain and named a measurement of it; row R1 still said a genuine reset waits for nothing | Fixed. Q12 says the wait is this specification's own rule, up to `cb.advance_interval`, and that the unknown is what the second server does meanwhile; the measurement is now that server's reply to the client's waiting call, its repeats and errors. Row R1 says a reset that comes alone waits for nothing and one within the interval waits for the next tick. The fourth recorded gap, 103 ms, is added |
| 2 | minor, consistency | Q12's first and third items left gaps against CB7 and TC1 | Fixed. "What draws 213" states both confoundings and asks for two runs, one input changed in each; TC1 names a first call that is not the stock client's and a second connection with a new epoch word and the same UUID. "The attempts" cites the three-attempt bound and `Stale`, and asks for one advance injected during the retry |
| 3 | minor, consistency; introduced by fix round 1 | Five slips in 5.1.2, 10.6 and Q1 | Fixed, each where named: the result of 214 for another UUID and WhoAreYou's UUID encoding are owed again; 10.6 says which words of the recorded answer stay MISSING; "four of its six rows"; the spike rule's opening sentence; the role column of 65538's row split as its label column is |
| 4 | minor, consistency | This record's table of rows still showed row 5 as narrowed | Fixed in place above, with the opening paragraph and the author's doubt 2 |

After the round every changed sentence was read again against its
section and against Q1. No further neighbour needed a change.

**Rows of Q1 at this head.** Open: 1, 2, 3, 4. Narrowed: 7. Waiting: 5,
6, 8 to 13. Against the gate change, rows 2, 4 and 7 differ in state.

The completeness pass after the round: PASS, with the counts of the join.
