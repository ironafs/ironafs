<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: a break that names another file of a read-only volume

Part of #66, class S. The change repairs [callbacks.md](../specs/callbacks.md) and amends ADR 0004, C31 (Working): rows 1, 2 and 4 of its table, its "Why" and its "Revisit if". It is text only; no crate implements the callback service yet.

`claude-code:claude-opus-5-6` wrote the change and this record. **Draft:** the text was reviewed five times and failed four times; the fixes of round 4 have had no review. The maintainer permitted the third fix round on 2026-12-24, in these words: "All fix rounds so far on the client branches are approved, plus one more each for ADR 0013, callbacks, outgoing Rx, operations and the fault gate." The maintainer permitted the fourth on the same day: "Callbacks, FUSE codec, fault gate and outgoing Rx: one more round each, plus one more if small".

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

## Convergence note

Two families have read the text.

| | Round 1 | Round 2 | Round 3 | Round 4 |
| --- | --- | --- | --- | --- |
| Blockers and majors | 3 | 4 | 2 | 6 |
| Confirmed correctness or contract findings, any severity | 4 | 4 | 2 | 4 |
| Introduced or left behind by the last fix | not applicable | 4 of 6 | 2 of 2 | 1 of 8 |

Round 4 is the first read by a second family. Its count is higher, but only one finding comes from the last fix. Three, the blocker among them, are older than this change and lie in the neighbouring texts that it leans on: the submission step, the rate-limit row and the overload rule of the seams specification. The rest are about evidence, tests and one accepted cost. The fix removes one competing rule and adds one: which lock joins the check and the claim.

The rounds before:

From round 1 to round 2 the counts did not fall. Four findings of round 2, the blocker among them, came from the fixes of round 1. Two of those fixes each added a limit against a Firm line, and most of the rest follows from them. The kind has not drifted: how far a break reaches and how long a mark lasts. Fix round 2 removed both limits instead of adding text around them, and in round 3 the counts fell. What was left is one row not deleted, and the end of the mark written as a list that missed cases. Fix round 3 deletes the row and puts one condition in place of the list.

## Choices the text makes

- **The promise rule is now per context too.** The old rule widened a break in every context if any context held a promise. Each context with a credential marks its own record when it sends a call, so it does not need another's promise. What this gives up: a context that was shown a read-only volume as read/write is no longer helped by another context's promise. Section 8 states that residual.
- **Without a credential the mark lasts until the reply is submitted,** not only to its arrival, since a break can come between the two. In a binding in its own process it lasts until the daemon knows how the reply ended.
- **A cost, stated in section 8 and Q10.** A forged break needs only a volume's number, from any address, to make reads of a volume of any type repeat or fail. The budget for such breaks is unchanged, but one unit of it reached one file before and reaches a whole volume now. By arithmetic, not measurement: at a round trip of 50 ms one source can hold about 50 volumes, and all sources about 200, if each call names many volumes and the client knows one cell; with one volume in each call it is half, and more cells lower it further.
- **A mark can outlast a stalled reply.** No deadline ends it (round 4, finding 2).
- **What the budget still discards.** A break from an unmatched source over its budget is discarded (row B4), a genuine one too, and a reset from one moves nothing (row R2). Both rules are older than this change, which keeps them; section 8 names both, and C31, row 4, now states the first.

## Decisions touched

- **Amended (Working):** C31, rows 1, 2 and 4, its "Why" and its "Revisit if".
- **Relied on, unchanged (Firm):** C16, points 2, 3 and 6; C18, point 2; C19, point 1; C24, points 2, 3, 6 and 7; O23, rule 4.
- **Relied on, unchanged (Working):** C20, point 1; C31, points 1 to 4; C32, points 2 and 3; C34, point 6.

The sweep is listed in ADR 0004's Review section.

## Still owed

- The design issue with which an amendment starts (docs/adr/README.md, "Amending a working decision"). #66 is the specification's task.
- A verification of the fixes of round 4, and the other reviews that class S and an amendment of an architecture ADR require.
- The tests of C17. They come with the code; *In flight* and *Cached* must first fail without the mark.
- Whether servers break a read-only volume this way at all, and whether they name vnode 0: callbacks.md, Q1.
- How the daemon learns whether a front end wrote a reply, and how a front end finds that its stream has ended: vfs-contract.md, Q9.

## Consistency pass

No Rust definition, workflow or tool configuration changes, so there is no verdict list.
