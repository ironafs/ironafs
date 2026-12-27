<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The lab exception for a mount against real servers (#590)

Class S, documents only. Closes the decision of [#590](https://github.com/ironafs/ironafs/issues/590); the first part of [#591](https://github.com/ironafs/ironafs/issues/591).

- Base: `main` at `becc0430ca4bfcffbe46fed256d01bb24f9af5a5`
- `claude-code:claude-opus-5-6` proposed the wording of [ADR 0015](../adr/0015-callback-admission.md), and the owner approved it word for word on 2026-12-27, in #590. `codex:gpt-6.2-sol` wrote the text around it and the limits on the pages; `claude-code:claude-opus-5-6` wrote the brief, decided the shape of the time limit, changed parts of it and wrote this record. So the seats are Gemini's and GLM's.

## What it decides

ADR 0015 holds back every build that answers a fileserver's calls until a list of evidence exists. The one-shot reader has an exception for the lab. This gives the lab's read-only mount one of its own, with limits. It approves no run: each run still needs evidence for its exact revision and the owner's own yes.

The limits are in [first-read-only-mount.md](../specs/first-read-only-mount.md), 5.11:

- Two fixed servers, checked twice before each send, by the client's owner and by the socket layer.
- An end at most 120 seconds after the start, and a mark at least 30 seconds before it. At the mark the serving process ends itself, whatever it is doing.
- If the parent dies, the child ends too.
- A run that was cut off has failed. A recording made outside the test machine says what was sent, and when. The network is cut from outside on its own clock.

## What it does not do

It holds no code. The code, with the tests of rows F56 to F61, follows under #591. What the page names as limits stays open: a machine can be held between a check and the system call, and the system can hold a packet after it was handed over. The external cut is there for this.

## Seats

| Round | Seat | What | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high`, with the repository, read-only | the whole change at `72e17c02`, with its security | FAIL 4/3/3 |
| 2 | `gemini:gemini-4-neon-high`, a new session | the new design at `ce620ba1` | FAIL 1/2/1; no security verdict given |
| 3 | `gemini:gemini-4-neon-high`, a new session | the repairs at `4f0a6b7c`, with the security of the whole | FAIL 0/1/2; security PASS |
| 4 | `gemini:gemini-4-neon-high`, a new session | the repairs at `1ab12143`, with the security of the whole | PASS 0/0/0; security PASS |
| 5 | `glm:glm-5.3` at high effort, with the repository, read-only | the whole change at `5b14be97`, main joined, with its security | PASS 0/0/5; security PASS |
| 6 | `gemini:gemini-4-neon-high`, a new session | the answers to round 5 at `ecd84e9c`, with the security of the whole | FAIL 0/1/0; security FAIL |
| 7 | `gemini:gemini-4-neon-high`, a new session | the repair, and the join with the present main, at `bf330069`, with the security of the whole | PASS 0/0/0; security PASS |

These verdicts are uncalibrated on IronAFS, except that `gemini-4-neon-high` and `glm-5.3` at high effort have passed a calibration for ordinary code reviews (docs/workflow.md §2).

**Round 1.** The time limit could not hold as written. The mark was 10 seconds before the end, while the mount alone may take 20 seconds to go; no rule ended a process that waits in the kernel; and a refusal in the socket layer had no outcome of its own. Other pages did not name the new build. The limit was designed anew: the end of the process is now the cutoff.

**Round 2.** The end by `abort` does not say why, so the parent could not tell the mark from a fault. Now each such end is a failed run. The bounds are stated exactly, the device keeps its place in the child, and the tests cover the core dump and both kinds of suspend.

**Round 3.** One of three bounds followed from the other two, so no test could break it alone. A detach that passes the end could not have gone on. And a sentence still let the child report something at the cutoff. All are corrected.

**Round 4.** No finding. Main was joined after it; the change is the same, byte for byte.

**Round 5.** Five minors. One was refuted by a run: it said that Rust's standard library has no pipe. With rustc 1.100 and unsafe code forbidden, `std::io::pipe` gave a child its standard output as the read end, and the child ended when the writer closed. The run also showed that `print` hides a failed write there, and the page now says so rightly. The other four are answered: when a run is good, what the page claims for a process that a kernel will not end, how the outside cut is timed and how long it stays, and what may still go on after the end.

**Round 6.** The new sentence on the outside cut treated the difference between two clocks as a margin, though they count from different points. The page now asks to relate the clocks, and to leave more time than all errors together.

**Round 7.** No finding. The seat tried eight orders of events to get a packet out after the end, and named the rule that stops or names each. An earlier run on the same text gave a bare PASS without reasons or a security verdict; it is not counted. The seat left one note for the fixture: the margin must also hold the time that the cut needs to act.

EXECUTED on macOS Arm64 at `bf330069a4fe536db0f7d4e66483f9384c3527db`: `cargo xtask check` ends with exit 0, with 3,530 tests passed and 2 skipped. No code changes.

**A join after round 7.** Main received the change for files over 4 MiB ([2026-12-27-592-large-files.md](2026-12-27-592-large-files.md)). One conflict, in section 10 of the mount page, was resolved by keeping both paragraphs: the lab mode's cases, and the offsets not yet observed. Every other line of this change is the same as in round 7. EXECUTED on the joined tree, `9ab6eee35c3d39cc3bf27c5f70e7ebd171a9c705`: `cargo xtask check` ends with exit 0, with 3,531 tests passed and 2 skipped.

## Consistency pass

Documents only: `cargo xtask reuse-report` lists no definition. The implementer searched all tracked pages for the rows, the gate, the evidence program, the last ACK, the mark and the end, and changed every page that named only the one-shot reader where the mount belongs too. The seats read those pages.
