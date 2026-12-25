<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The root node of a binding (#67)

Class S. Part of [#67](https://github.com/ironafs/ironafs/issues/67). It changes [vfs-contract.md](../specs/vfs-contract.md) 5.4, point 6, 5.6, point 4, section 8 and Q12, and two comments of the trait `Core`.

## What was open

An open of a directory needs an earlier lookup of it by the same caller. A FUSE mount's root has no parent and no name, so nothing can look it up, and `ls` of a mount's root would always be refused. The contract left the root open, and let no core open a file or directory by node, the tests' scripted core included, so no layer could be tested with a listing.

## What is decided

- A binding holds its root from attach to teardown, for every rule of the contract, and `open_directory` on it needs no earlier lookup. Everything else is as for a directory the caller looked up, with the caller's own context. This is for a root that is one node in every context; the other case stays in Q12.
- The tests' scripted core may open by node, and a layer may be written and tested against it. Q11 says so. Such a layer does not ship before Q11 is settled. `ironafs-client` may do neither until Q11 and Q12 are settled, as before.

No Firm line of ADR 0004 changes: C18, point 1, and C19, point 1, are kept, since rights, routing, status and entries come from the caller's own context.

## Reviews

| Round | Seat | Commit | Verdict (blocker/major/minor) |
| --- | --- | --- | --- |
| 1 | `gemini:gemini-4-neon-high`, with a security review; uncalibrated on IronAFS for documents of this kind | `9c9097ff0f8e49d4bed6ffb0f01aadc23c4569da` | FAIL 1/4/2 |
| 2 | MISSING | | |

Round 1, by what was done:

1. Blocker: the text listed the checks that remain and left out the fence and a failed purge, and did not say that the binding holds the root for events. Fixed: the root is held for every rule, and every other rule applies.
2. Major: 5.8, 5.10, point 5, and Q11 still forbade what the text allowed. Fixed: Q11 has the exception, the others name it.
3. Major: the condition set for the scripted core was incomplete, and a test against it hides races. Fixed: the condition is gone, the core follows the rules of the point, and Q11 says what such a test does not show. Not taken: a clock and deadlines in the scripted core, which its own text says it does not model.
4. Major: `forget` of the root was worded in two ways, and `reclaim` was left out. Fixed. Not taken: a question about when a kernel sends `FORGET` for its root; the answer changes nothing, since the core counts it and keeps its hold.
5. Major: the table of section 8 excepted `open` by node too. Fixed.
6. Minor: teardown did not end the hold. Fixed.
7. Minor: no acceptance case. Fixed: 10.5, test 19.
