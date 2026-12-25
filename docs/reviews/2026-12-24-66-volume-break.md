<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: a break that names another file of a read-only volume

Part of #66, class S. The change repairs [callbacks.md](../specs/callbacks.md) and proposes an amendment of ADR 0004, C31 (Working): rows 1, 2 and 4 of its table, its "Why" and its "Revisit if". It is text only; no crate implements the callback service yet.

`claude-code:claude-opus-5-6` wrote the change and this record. **Draft:** the first design was read seven times and failed six times. It was then cut down ("Redesign" below), and a new count of rounds starts. The redesigned text was read twice, by one family each time, and failed twice; the last fixes have had no review. The tables of rounds 1 to 4 are history: many of the fixes they name are gone. The maintainer permitted the third fix round on 2026-12-24, in these words: "All fix rounds so far on the client branches are approved, plus one more each for ADR 0013, callbacks, outgoing Rx, operations and the fault gate." The maintainer permitted the fourth on the same day: "Callbacks, FUSE codec, fault gate and outgoing Rx: one more round each, plus one more if small".

## The gap

A server's promise on a read-only volume covers the whole volume (UNVERIFIED; callbacks.md, 5.1.3, point 3). When the volume gets new content, the break may name another file than the one being fetched. The specification widened such a break to the volume only while the client held a promise on it. With no promise held yet, or none any more, the old bytes passed the fence that C16, point 2 (Firm), sets. That the break names another file is an assumption: how servers name a volume in a break is not captured (callbacks.md, Q1). The gap was found while reviewing a proposed decision on opens without a login, but it concerns every call.

## Rounds

| Round | Subject | Seat | Result |
| --- | --- | --- | --- |
| Before the text | the written proposal for this change | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | PASS over all it read; two majors and one minor against the proposal |
| 1 | the text at `79fa96e7` | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | FAIL: three majors and three minors |
| 2 | the text at `f6a0fa61` | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | FAIL: one blocker, three majors and two minors |
| 3 | the text at `6de97dfa` | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | FAIL: two majors |
| 4 | the text at `df93fce1` | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | PASS, no finding |
| 4 | the text at `df93fce1` | `codex:gpt-6.2-sol`, xhigh, read-only, the second family | FAIL: one blocker, five majors and two minors |
| 5 | the text at `5c493558` | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | FAIL: one major and four minors |
| 5 | the text at `5c493558` | `codex:gpt-6.2-sol`, xhigh, read-only | FAIL: two blockers, six majors and one minor |

The first run also read the proposed decision named above, and its verdict is for both. The result has a terminal marker and the status COMPLETE. Quota headroom was not reported.

## Findings on the proposal

Each was checked at the lines it cites. All three hold; one part of the third is left out.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | major | The proposed mark acted in every context and every cell, and outlived calls without a credential. One forged volume location entry could widen breaks for everybody, and two cells with the same volume number would affect each other | pre-existing in the proposal; correctness | fixed: a volume's record is of one context, one cell and one volume id (5.6, point 2); a promise or a mark widens a break only there (5.4, point 6); without a credential the mark ends with the last request that needs it (5.6, point 3). C17 has a case for each |
| 2 | major | The proposal left open whether a break from an unmatched source widens, and did not amend C31, row 2, which says "for the named files only" | pre-existing in the proposal; consistency between parts | fixed: C31, row 2, amended; callbacks.md, 5.2, 5.4, row B2, sections 8 and 9 follow; every C17 case runs with both kinds of source |
| 3 | minor | The proposal named the wrong source of a volume's kind; it misstated what protects a location reply under a login; C17 had no case for a cached entry with no promise and no fetch in flight | pre-existing in the proposal; contract | fixed: 5.6, point 3, takes the kind from the entry's volume ids (vl-fs-read.md, 5.1.3, point 5); section 8 cites C19, point 1, O23, rule 4, and A13; C17 has the case. **Left out:** the finding also cites `namespace.md`, which is not on `main`. The mark does not need it: an entry that gives one id both as read/write and as read-only is marked |

## Findings of round 1

Each was checked at the lines it cites. All six hold. They are fixed in one batch.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | major | A break naming vnode 0 from an unmatched source covered a whole read/write volume in 5.4, point 6, row B2 and C17, while 5.2, section 8 and volume-incarnation.md said that only read-only and backup volumes are covered. Any host could fail every read of any volume by its number | introduced by the change, which opened row B2 to 5.4, point 6; security, consistency between parts | fixed: for a read/write volume vnode 0 counts only from a known server (5.4, point 6; C31, row 2). This can lose a genuine break in a case the page treats as possible: a server behind a NAT64 translator that names a whole read/write volume so. Section 8 states that limit and its bound, and Q1 the measurement. C17 has the case for both sources. **Replaced in round 2, finding 2** |
| 2 | major | The summary for the maintainer, not part of the change, understated the cost and left out two changes | introduced with the change; contract | fixed: rewritten; it names both changes, and that a host which knows only the volume's number can make reads repeat or fail |
| 3 | major | Without a credential the mark lasted to the check at submission, which a binding in its own process makes outside the daemon, with no message that says when | introduced by the change; contract | fixed: for such a binding the count is lowered at the daemon's own check, before the reply is handed over (5.6, point 3). No message is added. What remains is stated in section 8 and is part of vfs-contract.md, Q9, which blocks every such binding. **Replaced in round 2, finding 1** |
| 4 | minor | C31, row 1, did not say that a file id can name its volume; ADR 0004's status line left out the "Revisit if"; the amendment names no design issue | introduced by the change; consistency between parts, process | fixed: row 1 (Working) and its quotation, and the status line. **Open:** the design issue is owed |
| 5 | minor | The count behind the mark had no type and no rule for overflow | introduced by the change; contract | fixed: section 6, point 7: `u32`, checked; a rise past the maximum refuses the call as busy, a fall below 0 stays 0 and is counted; C17 has both |
| 6 | minor | N29's registry still said "in every context" for a volume break; C17 did not test a held promise across contexts; the source row D4 lacked two places | the first two introduced by the change, the third too; consistency between parts | fixed: all three |

## Findings of round 2

Each was checked at the lines it cites. All six hold. Findings 1 and 2 are right that a Working amendment cannot state a limit against a Firm line, so both limits are gone, not reworded.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | blocker | For a binding in its own process the mark ended at the daemon's own check, so a volume break that came while the reply was on its way did not stop it. That is against C16, points 2, 3 and 6 (Firm) and vfs-contract.md, 5.9, point 7 | introduced by fix round 1; contract | fixed: the mark lasts until the front end reports the reply written or discarded, or the binding is torn down (callbacks.md, 5.6, point 3). C16, point 6, already needs that report; 5.9, point 7, now says so, and Q9 asks only for its form. C17 has the case. This row also said that the limit row of section 8 was removed; it was not (round 3, finding 1) |
| 2 | major | A break naming vnode 0 of a read/write volume from an unmatched source was ignored, against C16, point 2 (Firm) | introduced by fix round 1; contract | fixed by a new ruling, which also replaces the fix of finding 1 of round 1: vnode 0 covers a volume of any type from any source (5.4, point 6; C31, row 2). The limit is gone. The price is stated in sections 3 and 8, Q10 and volume-incarnation.md. The proposed extra trigger in "Revisit if" is not needed: nothing depends on that capture any more |
| 3 | major | The summary for the maintainer, not part of the change, said no firm rule was touched, and did not say what the two limits cost | introduced by fix round 1; contract | fixed: rewritten for the new rules |
| 4 | major | The mark's count was lowered when the request ended, not the call, so a fenced and retried call raised it for good | introduced by fix round 1; correctness | fixed: each call, a retry included, lowers it once (5.6, point 3); C17 has a case for each way a call ends |
| 5 | minor | Row B1 and section 3 said "in every context" for a volume's break; section 8 and Q10 said a read/write volume needs a file id | introduced by the change; consistency between parts | fixed: all four, and the row in volume-incarnation.md |
| 6 | minor | The amendment names no design issue | introduced by the change; process | **Open:** the text of the issue is drafted; filing it needs the maintainer's approval |

## Findings of round 3

Both were checked at the lines they cite, and both hold.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | major | Section 8 of callbacks.md still had the limit row of round 1, which says that a volume break is missed once the daemon has handed the reply over. It contradicts 5.6, point 3, and C16, points 2, 3 and 6 (Firm), and this record said it was gone | left behind by fix round 2; consistency between parts | fixed: the row is deleted |
| 2 | major | vfs-contract.md, 5.9, point 7, kept the mark until a reply was reported written, and 5.6, point 3, too for a binding in its own process. A reply the front end discarded or failed to write then kept the mark until the binding was torn down. The text also called a report for every reply Firm, which C16, point 6, does not say, and it read as a mechanism | introduced by fix round 2; contract | fixed by one condition for every binding: the count is lowered when the daemon knows that nothing more of the reply will be written (5.6, point 3). 5.9, point 7, states the duty to learn that, cites C16, point 6, only for the two parts it needs, and marks the rest `[OWN]`. Q9 leaves the means to S1. C17 has a discard and a failed write at the front end |

## Findings of round 4

All eight are the second family's. Each was checked at the lines it cites. All hold; of finding 2 the harm is smaller than stated.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | blocker | In the daemon's own process, submission released the fence table's lock after its check and claimed the request later. A break that names another file of the volume takes no object lock of the read, so it could be recorded between the two, and the old bytes were still written. C16, point 3 (Firm), forbids it | pre-existing in vfs-contract.md; correctness | fixed: the lock is held until after the claim, which is one compare-and-set and takes no lock (5.9, point 2). Every write that can make the check fail is made under that lock (point 3). The pause generation is the one exception, with the reason why it needs none. callbacks.md, 5.6, point 2, agrees. Test 7 stops a read between check and claim |
| 2 | major | Nothing bounds the time in which the daemon learns how a front end's reply ended, so a stalled front end keeps the mark for ever | introduced by fix round 3; contract | accepted as a cost, with its reason (callbacks.md, 5.6, point 3): the mark can only make a later break refetch more, serves nothing old, and nothing waits for it. Teardown is bounded: it does not wait for a front end's report, and a front end whose stream has ended starts no further write (vfs-contract.md, 5.8, point 9; 5.9, point 7). Test 15 has a stalled front end |
| 3 | major | C17 did not say when the front end applies the advance, so it could refuse what C16, point 6 (Firm), allows, and it had no reply of several units | introduced by fix round 2; contract | fixed: C17 has both orders and a break between units. seams-and-scheduling.md, 5.8, point 2, had the same slip for such a binding and is fixed |
| 4 | major | C31's rate-limit row had no exception for an address that matches no server, though rows B4 and O2 drop such work with no advance, and its "Why" said that no real break is lost to a rate limit | pre-existing; consistency between parts | fixed by the amendment: row 4 tells three sources apart, and the "Why", section 8, the design issue and the maintainer's summary name the loss. No firm line changes |
| 5 | major | seams-and-scheduling.md had its own overload rule: drop at once, and a separate counter in every ticket | pre-existing; consistency between parts | fixed: that rule is gone. The page points to rx.md and callbacks.md, and its tests follow them |
| 6 | major | The texts told the release scenario as a fact, though how a server names a volume in a break is MISSING, and gave two hours without its conditions | introduced by the change; evidence | fixed: an assumption in callbacks.md, 5.1.3, point 3, the ADR's entry, this record and the texts for the maintainer; the time is given with its conditions |
| 7 | minor | C17 claimed that every case with no promise fails without the mark, and the cached case did not look at the bytes | introduced by the change; contract | fixed: it names the cases that must fail, and the cached case observes the refetch and the new bytes under the same data version |
| 8 | minor | The design issue named the wrong points of C16 for submission; the rate estimate left out the unit for each call and the lookup in each cell | introduced by the change; evidence | fixed in the issue, the summary, section 8 and this record |

## Findings of round 5, and the redesign

Rounds 1 to 5 did not converge. The volume rule needed the client to know that a volume is read-only for as long as a reply can still be delivered. Each fix tied that to one more part of submission: when a mark ends, how a front end reports, how teardown waits, which lock joins the check and the claim. Each part had faults of its own, most of them older than this change. In round 5 most findings were about those parts, not about what a break covers.

So the change is cut, not fixed again. It keeps one decision: what a break that is applied suspends, for which sources, contexts and replicas, and what an unmatched or overloaded source costs. The rest goes to one separate design of the fence step (check, claim, install, publish, teardown), which is open as vfs-contract.md, Q10. No mechanism is added.

| # | Seat | Severity | Finding | Disposition |
| --- | --- | --- | --- | --- |
| 1 | codex | blocker | A claim can pass across a suspend, a network change, a key's retirement or a failed epoch advance | moved to Q10 |
| 2 | codex | blocker | A refetch with the same data version can wait for its own lock, or install bytes from before a break as newer | moved to Q10 |
| 3 | codex | major | The exception for the pause generation holds only while nothing is lost yet | moved to Q10; the exception is removed |
| 4 | codex | major | Teardown can end a mark before the last write, or wait for ever | moved to Q10; the text is removed |
| 5 | codex | major | An old reply can get a new fence epoch after waiting for the stream | moved to Q10 |
| 6 | codex | major | When a known server's break is not applied, only that server's keys advance, so a fetch from another replica survives | fixed here, and replaced in round 2 of the redesign: the keys of every known server in the source's cells advance (C31, row 4; callbacks.md, section 4, 5.6, points 7 and 8, rows B3, X1, M1 and O1). X1 and M1 are included because such a call may name files that the client does not apply. A reset and an empty break name none and keep the source's own keys. C5, C6, C15 and C19 test two replicas |
| 7 | codex | major | Rx can drop a datagram that arrived after the advance that covers its event | moved to Q10 |
| 8 | codex | major | The amendment is recorded as accepted before its design issue exists | fixed: it is marked as proposed in C31, the status line, the index and the Review entry |
| 9 | codex | minor | The design issue and the maintainer's summary overstate the rule and the estimate | fixed: both rewritten, shorter |
| 10 | gemini | major | Replies whose end a front end never reports have no bounded record; a repeated report can count for another reply | moved to Q10; the text is removed |
| 11 | gemini | minor | A server key can retire between check and claim | moved to Q10 |
| 12 | gemini | minor | rx.md states the rate-limit row twice without the exception for unmatched addresses | fixed: rx.md, 5.10, point 5, and section 9 |
| 13 | gemini | minor | Test 9 of the seams specification can cause a pause in its run for unmatched addresses | the test is back to the text of `main` |
| 14 | gemini | minor | The issue and the summary understate what a mark costs and leave out loss by overload | fixed with 9; the mark is gone |

**Back to the text of `main`:** all of vfs-contract.md but one paragraph of 5.9 and Q10; all of seams-and-scheduling.md but the quoted trigger of C31; in callbacks.md, the lock text of 5.6, point 2, the mark and its count (5.6, point 3; section 6), and their tests.

**This opens older faults again.** Q10 covers each: between the check and the claim, a break of another file, an epoch's advance, a change of credential or rights, the end of a handle, an eviction or a retirement can come; the seams specification has a second overload rule, and a second description of submission with other ticket values, another lock order and the wrong instant for a binding in its own process.

**What the volume rule needs** is stated as one property without a mechanism (callbacks.md, 5.6, point 3): from the time a call records its tuple until its reply can no longer be delivered, and while an entry it installed is cached, the context's volume record shows what that context itself observed of the volume's kind. Without it the rule would again depend on a held promise.

Until Q10 is settled the pages do not claim that no old data is delivered after a break. It blocks everything that depends on the step.

## Round 1 of the redesign

`gemini:gemini-4-neon-high`, Antigravity CLI, read-only, read `b4156b0b`: FAIL, one blocker, four majors, one minor. Each was checked at the lines it cites; all hold.

| # | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | blocker | Pending advances were flags on the keys of the moment, so a key made before the tick was skipped and its break dropped | fixed: a pending scope, resolved at the tick (callbacks.md, 5.6, point 7). An event's source is matched again there: a server can become known while its event waits. C6 has the cases |
| 2 | major | A volume's kind came from the entry that routed the call, which may be another context's | fixed: only the context's own observation counts. A kind it has not observed is treated as read-only for breaks; without that, a break would be missed. How long a forged kind lasts is a line of Q10 |
| 3 | major | C8 contradicted the scope of cells, and the texts spoke of a flood where one packet a second is enough | fixed, in the texts for the maintainer too |
| 4 | major | Q10 left out reopened faults, and blocked too little | fixed: one line for every value and writer; wider Blocks; pointers from the other pages |
| 5 | major | Several sentences still claimed that nothing old is served | fixed by reference to Q10 |
| 6 | minor | The quoted trigger was not marked as proposed | fixed in all three pages |

## Round 2 of the redesign

`codex:gpt-6.2-sol`, xhigh, read-only, read `7a914fb4`: FAIL, two blockers, five majors. Each was checked at the lines it cites; all hold. The answer is a simpler rule: the text no longer tries to say which break was lost. One flag and one advance of every key replace the scope of cells and servers, and some fixes of round 5 and of round 1 above with it.

| # | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| 1 | blocker | A pause of one socket can hide a break of data validated through the other | fixed: a tuple holds both sockets' pause generations, so a pause fences every key at its start and end, and nothing recorded in between is current (callbacks.md, section 4, row P1; C7) |
| 2 | blocker | The source of a held overload can be forgotten before the service takes the event | fixed: the source is not used; any overload advances every key (row O1; C6) |
| 3 | major | An old read/write observation can narrow a break for a volume made again | fixed: it narrows only for its own context and the incarnation its present route belongs to; otherwise the kind counts as not observed, for promises too (5.6, point 3; C17) |
| 4 | major | The pending scope had no real bound | removed with the scope: two flags; a tick advances each key once, and runs when due |
| 5 | major | Tests expected what Rx does not promise | fixed: C5 to C9 rewritten; no test expects a named event to be joined or a source to be isolated |
| 6 | major | X1 suspects a whole cell, against N22, point 7 (Firm) | partly: the cell-wide step is removed, and note 2, row X1 and C19 are back to the text of `main`, which suspects the sender's keys until the layout is captured, and so misses data read from another replica. Dropping such a call unread was considered: a genuine break would then change nothing, and cached data would be served until its promise ends. Whether the text of `main` fits N22, point 7, is **open** |
| 7 | major | Cost and remaining loss misstated | fixed in callbacks.md, section 8, the ADR's entry and the design issue |

## Choices the text makes

- **The promise rule is per context.** The old rule widened a break in every context if any context held a promise. What this gives up: a context that was shown a read-only volume as read/write is no longer helped by another context's promise (callbacks.md, section 8).
- **A forged break costs reads.** It needs only a volume's number, from any address, to make reads of a volume repeat or fail. The budget for unmatched addresses is unchanged, but one unit reached one file before and reaches a whole volume now. By arithmetic, not measurement: at a round trip of 50 ms one source can hold about 50 volumes, and all sources about 200, if each call names many volumes and the client knows one cell.
- **A lost break suspects everything.** One source, at any address, that goes over a limit makes the client check all its cached data again, at most once per `cb.advance_interval`, and at each pause and resume. Before, an address that matched no known server could not do this. In return no break is lost to a limit.
- **Resets keep their named form.** C31, row 3, suspects only the servers the source could be; that rule is older and stays.

## Decisions touched

- **Amendment proposed (Working):** C31, rows 1, 2 and 4, its "Why" and its "Revisit if".
- **Relied on, unchanged (Firm):** C16, points 2 and 3; C18, point 2; C19, point 1; C24, points 2, 3, 6 and 7; O23, rule 4.
- **Relied on, unchanged (Working):** C20, point 1; C31, points 1 to 4; C32, points 2 and 3; C34, point 6.

The sweep is listed in ADR 0004's Review section.

## Still owed

- A decision on row X1 while the layout of an extended callback is not captured (round 2 of the redesign, finding 6).
- The design issue with which an amendment starts (docs/adr/README.md, "Amending a working decision"): a draft, not filed. The amendment stays proposed until then and until the maintainer accepts it.
- The first review of the redesigned text, and the other reviews that class S and an amendment of an architecture ADR require.
- The design of the fence step: vfs-contract.md, Q10.
- The tests of C5 to C9, C15 and C17. They come with the code; *In flight* and *Cached* must first fail when only a held promise widens a break.
- Whether servers break a read-only volume this way at all, and whether they name vnode 0: callbacks.md, Q1.

## Consistency pass

No Rust definition, workflow or tool configuration changes, so there is no verdict list.
