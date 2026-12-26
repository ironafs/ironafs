<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The root node of a binding (#67)

Class S. Part of [#67](https://github.com/ironafs/ironafs/issues/67). It changes [vfs-contract.md](../specs/vfs-contract.md) 5.2, 5.4, point 6, 5.6, point 4, 5.8 with its point 9, 5.10, point 5, section 8, 10.5, test 19, Q11 and Q12, two comments of the trait `Core`, and an open question of [fuse-codec.md](../specs/fuse-codec.md).

## What was open

An open of a directory needs an earlier lookup of it by the same caller. A FUSE mount's root has no parent and no name, so nothing can look it up, and `ls` of a mount's root would always be refused. The contract left the root open, and let no core open a file or directory by node, the tests' scripted core included, so no layer could be tested with a listing.

## What is decided

- A binding holds its root from attach to teardown, for every rule of the contract, and `open_directory` on it needs no earlier lookup. Everything else is as for a directory the caller looked up, with the caller's own context. This is for a root that is one node in every context; the other case stays in Q12.
- The tests' scripted core may open by node, and the code of a read-only layer may be written and tested against it. Q11 says so. That code is compiled for tests alone until Q11 is settled, so no shipped build can hold it. `ironafs-client` may do neither until Q11 and Q12 are settled, as before.

No Firm line of ADR 0004 changes: C18, point 1, and C19, point 1, are kept, since rights, routing, status and entries come from the caller's own context.

## Reviews

| Round | Seat | Commit | Verdict (blocker/major/minor) |
| --- | --- | --- | --- |
| 1 | `gemini:gemini-4-neon-high`, with a security review; uncalibrated on IronAFS for documents of this kind | `9c9097ff0f8e49d4bed6ffb0f01aadc23c4569da` | FAIL 1/4/2 |
| 2 | the same seat | `1ea2b64e8f9619dda5f588ef2f98d788befc481a` | FAIL 0/2/1 |
| 3 | the first seat | `081d7862db97111b90206c59bf1c01c767ad6a54` | FAIL 0/0/1 |
| 3 | `glm:glm-5.3` at max, uncalibrated likewise, the whole change with its security | the same | PASS 0/0/4 |
| 4 | the first seat, on what changed since round 3, with its security | `8a2e4991e663cc9c5f9e72570f1c2e78199c7a42` | PASS 0/0/0 |
| 4 | `glm:glm-5.3` at max, the same | the same | PASS 0/0/2 |
| 5 | the first seat, on what changed since round 4 and the text joined with the operations, with its security | `09380e4691c7324ee93bc3d2d8d07361e497e705` | PASS 0/0/0 |
| 5 | `glm:glm-5.3` at max, the same | the same | PASS 0/0/0 |

Round 1, by what was done:

1. Blocker: the text listed the checks that remain and left out the fence and a failed purge, and did not say that the binding holds the root for events. Fixed: the root is held for every rule, and every other rule applies.
2. Major: 5.8, 5.10, point 5, and Q11 still forbade what the text allowed. Fixed: Q11 has the exception, the others name it.
3. Major: the condition set for the scripted core was incomplete, and a test against it hides races. Fixed: the condition is gone, the core follows the rules of the point, and Q11 says what such a test does not show. Not taken: a clock and deadlines in the scripted core, which its own text says it does not model.
4. Major: `forget` of the root was worded in two ways, and `reclaim` was left out. Fixed. Not taken: a question about when a kernel sends `FORGET` for its root; the answer changes nothing, since the core counts it and keeps its hold.
5. Major: the table of section 8 excepted `open` by node too. Fixed.
6. Minor: teardown did not end the hold. Fixed.
7. Minor: no acceptance case. Fixed: 10.5, test 19.

Round 2, `gemini:gemini-4-neon-high`:

1. Major: "a layer that only tests use" had nothing that keeps it out of a shipped crate. Fixed: the exception is for code that is compiled for tests alone, which the compiler enforces. Q11 also says that such tests show no deadline.
2. Major: item 4 above was refused with a wrong reason: if a kernel forgets its root, a layer that passes this on makes the core count faults on a healthy mount. Fixed: a layer keeps the root's id whatever its system forgets, and fuse-codec.md, section 13, asks what kernels do. Test 19 counts a fault only for a count above zero.
3. Minor: this record's list of changed sections, and two gaps in test 19. Fixed.

Round 3, `gemini:gemini-4-neon-high`: minor: Q11 and this record disagreed on whether tests on the scripted core show completions out of order. Fixed: they do only if a test holds completions back, and Q11 asks a layer's tests to do so.

Round 3, `glm:glm-5.3`:

1. Minor: the same disagreement as the first seat's finding, and fixed with it.
2. Minor: 5.4, point 6, said that the scripted core opens by node, which it does not do yet. Fixed: it may.
3. Minor: the text did not say whether a caller without a login may list the root, which is the common case of a public cell. Fixed: it may, by the rights that its context obtains; test 19 has the case.
4. Minor: Q11 could also say that tests on the scripted core never show `Busy`, `Interrupted` or a failed reply write. Not taken: the operations of that core ([#98](https://github.com/ironafs/ironafs/issues/98)) answer the first two, and a failed write is the layer's own device, which its tests can make fail.

Round 4, `glm:glm-5.3`, two minors, both fixed: this record still said that the scripted core can hold completions back, which it cannot do before it has operations; and the contract's gaps did not say that its opening by node waits for them.

The same seat's read of the scripted core's operations ([#98](https://github.com/ironafs/ironafs/issues/98)) against this text found one more: test 19 asked for `Stale` after teardown, when nothing is admitted and no reply is sent (5.8, point 9; Q11). Fixed: it opens nothing.
