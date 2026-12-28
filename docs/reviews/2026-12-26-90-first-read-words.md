<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# What the program of the first listing may do (#90, #568)

Class S, documents only. Part of
[#90](https://github.com/ironafs/ironafs/issues/90); closes
[#568](https://github.com/ironafs/ironafs/issues/568).

`codex:gpt-6.2-sol` wrote the first text and the first repairs.
`claude-code:claude-opus-5-6` made the rulings, judged every finding, and
wrote the later repairs, the amendment of ADR 0015 and this record. So the
seats are Gemini's and GLM's.

## What changes

A small lab program will list one directory of a real server: one thread, one
owner of the connections, nothing kept, on an isolated network with a host
UUID thrown away after the run. The pages now say what it does at each step.

- **ADR 0015, "Prerequisites"**, a Working decision: how this program, and no
  other build, meets rows 1, 1a and 2. Points 1 to 6 do not change.
- **seams-and-scheduling.md**, 5.4, points 4 and 5: which checks come before
  each send, open and result, and how a closing ends.
- **callbacks.md**, 5.1.1, point 2: what counts as a crossing, which call
  carries a ticket, and when the listing may be printed. 7, point 5 and
  section 9 point to the program's own way of meeting row 2.
- **rx.md**, Q1 and Q6, **vl-fs-read.md**, 5.1.4 and 5.7, and
  **directory-format.md**, Q1: the same scope, and the grant that the listing
  needs.

It changes no rule for the daemon or for any program that a user could run,
and it holds no code.

## Seats

| Round | Seat | What | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `gemini:gemini-4-neon-high` | the pages at `efc4c8c5` | FAIL 2/10/5 |
| 2 | the same model, a new session | the repairs and the pages at `d43ea76c` | FAIL 0/1/0 |
| 3 | the same model, a new session | the pages at `ca29cea0`, with their security | PASS 0/0/0; security PASS |
| 4 | the same model, a new session | the first form of the ADR text, with the pages, at `45f38b31` | FAIL 2/2/2; security FAIL |
| 4, extra | `claude-code:claude-mythos-5-2`; not a required seat, for Claude wrote part of the text | the same, by playing orders of events through the text | FAIL 0/1/3; security PASS |
| 5 | `gemini:gemini-4-neon-high`, a new session | the repaired ADR text and the pages at `0e60dca0` | PASS 0/0/2; security PASS. Both are repaired in the seat's own words |
| 5 | `glm:glm-5.3` at max | the whole change at `9ac1113c`, with its security | PASS 0/0/1; security PASS. The minor is refuted below |

All seats had the repository, read-only. Gemini at this pin is calibrated for
reviews of specifications; GLM at max is uncalibrated on IronAFS for this kind
of read. No run reported a quota headroom.

## Findings that changed a rule

- **Round 1, blocker.** A ruling of the maintainer's session let the program
  list without a grant, by calling a decided answer undecided. ADR 0004, C22,
  points 5 and 6 (Firm) ask for the reader's own current grant, with no
  exception. The program now makes one private grant for its one request, from
  the status that comes with the data, and refuses when the rights stay
  undecided.
- **Round 1, blocker.** A new fileserver connection could be opened during a
  closing. Every such open is refused from the closing's beginning to its end.
- **Round 1, the ten majors** were checks missing from one step or another. One
  table now lists every step with its checks.
- **Round 2, major.** A step back of the clock between the two samples of a
  closing could pass unseen. A rise of either doubt now makes the closing
  unmeasurable, which refuses for good.
- **Round 4, two blockers and two majors, one of them found by both seats.**
  The first ADR text did not name the one program, let an event be left out by
  not handling it, and dropped the record, the review and the planted faults.
  callbacks.md still gave row 2 one way to be met. The ADR text says all of it
  now, and callbacks.md points to it.
- **Round 4, three minors from the extra read.** Nobody was told to run the
  closing's last step, the call that carries the ticket was not named, and the
  inputs of the network rule were not fixed for a run. All three are written.
- **Round 5, two minors.** The list of what the program does not have left out
  the VFS bindings, and the "Revisit if" line named one supplier of row 1
  instead of all.
- **Round 5, GLM's minor, refuted.** It asked to delete the sentence that an idle
  program polls for at most 1 ms, since a ruling of the session had cut
  "readiness waits (polling of at most 1 ms ...)". That ruling cuts readiness
  waits and names the poll as what replaces them. GLM had named this reading as
  its doubt. Without the poll an idle program would spin. The sentence stays.

GLM also asked whether "Prerequisites" could be amended in place, since it had
no mark. docs/adr/README.md counts unmarked decisions as firm in ADRs 0001 to
0003 only, and ADR 0015 marks its points 1 to 6 as Firm and nothing else. Its
first run stopped at its limit of turns; the verdict is from the same session,
resumed.

The extra read also found that the program can succeed against a normal server
in one way only. The server's first callback uses up the one retry, so a
callback that the server sends twice ends a run without a listing. That is safe,
and a lab run may have to be repeated for it.

There were four rounds of repairs, the last of two phrases. The counts fell from 17
findings to 1 and 0; the ADR text, which came in after that, went from six to
two. The approval of the merge covers the third and the fourth round.

## The owner's decisions

On 2026-12-26 the owner agreed to the amendment in its first form, and, after
round 4, to the corrected text that ADR 0015 holds now.

## Evidence

EXECUTED on macOS Arm64: `cargo xtask check` ends with exit 0
on the tree of `daf1f557`, with 3,090 tests passed and 2 skipped. That commit
joins the reviewed text with `main` at `090bd84c`, and changes no line of it. The
base differs from the one the seats read only in the repair of the directory
decoder's debug output, its test, one sentence of directory-format.md, 7, point 2,
and review records; the change does not touch those lines or rest on them. So
both whole-change reads (docs/workflow.md §3, step 8) hold for this tree. For
Gemini that read is of `0e60dca0`; GLM read its two last repairs, at `9ac1113c`.

## Consistency pass

Commit: daf1f557e5652082926aaf559cb38df3fde15bce

`cargo xtask reuse-report 090bd84cbe164eeb89ebec488664a2033a442406..daf1f557e5652082926aaf559cb38df3fde15bce` lists no definition: the change
holds text only. Rounds 1 to 5 compared the changed rules with the ADRs, the
other pages and each other. No finding is open.

Written by claude-code:claude-opus-5-6 for the maintainer.
