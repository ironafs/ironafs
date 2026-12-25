<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: a break that names another file of a read-only volume

Part of #66, class S. The change repairs [callbacks.md](../specs/callbacks.md) and amends ADR 0004, C31 (Working): row 2 of its table and its "Revisit if". It is text only; no crate implements the callback service yet.

`claude-code:claude-opus-5-6` wrote the change and this record. **Draft:** the text as it stands here has had no review.

## The gap

A server's promise on a read-only volume covers the whole volume (UNVERIFIED; callbacks.md, 5.1.3, point 3). When the volume gets new content, the break may name another file than the one being fetched. The specification widened such a break to the volume only while the client held a promise on it. With no promise held yet, or none any more, the old bytes passed their fence. C16, point 2 (Firm), forbids serving them. The gap was found while reviewing a proposed decision on opens without a login, but it concerns every call.

## Rounds

| Round | Subject | Seat | Result |
| --- | --- | --- | --- |
| Before the text | the written proposal for this change | `gemini:gemini-4-neon-high`, Antigravity CLI, read-only, uncalibrated on IronAFS as a security seat | PASS over all it read; two majors and one minor against the proposal |

The run also read the proposed decision named above, and its verdict is for both. The result has a terminal marker and the status COMPLETE. Quota headroom was not reported.

## Findings on the proposal

Each was checked at the lines it cites. All three hold; one part of the third is left out.

| # | Severity | Finding | Origin, kind | Disposition |
| --- | --- | --- | --- | --- |
| 1 | major | The proposed mark acted in every context and every cell, and outlived calls without a credential. One forged volume location entry could widen breaks for everybody, and two cells with the same volume number would affect each other | pre-existing in the proposal; correctness | fixed: a volume's record is of one context, one cell and one volume id (5.6, point 2); a promise or a mark widens a break only there (5.4, point 6); without a credential the mark ends with the last request that needs it (5.6, point 3). C17 has a case for each |
| 2 | major | The proposal left open whether a break from an unmatched source widens, and did not amend C31, row 2, which says "for the named files only" | pre-existing in the proposal; consistency between parts | fixed: C31, row 2, amended; callbacks.md, 5.2, 5.4, row B2, sections 8 and 9 follow; every C17 case runs with both kinds of source |
| 3 | minor | The proposal named the wrong source of a volume's kind; it misstated what protects a location reply under a login; C17 had no case for a cached entry with no promise and no fetch in flight | pre-existing in the proposal; contract | fixed: 5.6, point 3, takes the kind from the entry's volume ids (vl-fs-read.md, 5.1.3, point 5); section 8 cites C19, point 1, O23, rule 4, and A13; C17 has the case. **Left out:** the finding also cites `namespace.md`, which is not on `main`. The mark does not need it: an entry that gives one id both as read/write and as read-only is marked |

## Choices the text makes

- **The promise rule is now per context too.** The old rule widened a break in every context if any context held a promise. Each context with a credential marks its own record when it sends a call, so it does not need another's promise. What this gives up: a context that was shown a read-only volume as read/write is no longer helped by another context's promise. Section 8 states that residual.
- **Without a credential the mark lasts to the check at submission,** not only to the reply's arrival, since a break can come between the two.
- **A cost, stated in section 8 and Q10.** On a read-only volume a forged break needs only the volume's number, from any source within its rate, to make fetches in flight fail. Before, that held only while a promise was held.

## Decisions touched

- **Amended (Working):** C31, row 2, and its "Revisit if".
- **Relied on, unchanged (Firm):** C16, point 2; C18, point 2; C19, point 1; C24, points 2, 3, 6 and 7; O23, rule 4.
- **Relied on, unchanged (Working):** C20, point 1; C31, row 1 and points 1 to 4; C32, points 2 and 3; C34, point 6.

The sweep is listed in ADR 0004's Review section.

## Still owed

- The reviews of this text that class S and an amendment of an architecture ADR require.
- The tests of C17. They come with the code; the cases with no promise held must first fail under the old rule.
- Whether servers break a read-only volume this way at all: callbacks.md, Q1.

## Consistency pass

No Rust definition, workflow or tool configuration changes, so there is no verdict list.
