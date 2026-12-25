<!-- SPDX-FileCopyrightText: 2026 IronAFS contributors -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0004, C4: the production clock gets a crate of its own

Class S. **Draft. The owner has accepted nothing.** A proposed amendment of
a Working decision: C4, point 7, and one row of point 3. Target base
`96f9cf8a`. Its issue is MISSING.

C4 and C37 are Working. No line of a Firm decision changes, and ADR 0005
does not change. The amendment stands alone: it needs no other open
amendment of C4.

## The decision

C4, point 7, put the production `Clock` in `ironafs-os`. The trait is in
`ironafs-time`, and ADR 0005, point 1.4, forbids `ironafs-os` any
dependency. So the text could not be built.

**Choice:** a driver crate, `ironafs-clock`, over `ironafs-time` and
`ironafs-os`. `ironafs-os` keeps its clock reads.

| Alternative | Why not |
|---|---|
| ADR 0005 lets `ironafs-os` depend on `ironafs-time` | The closest one. C4 would stay as it is. But the safe wait, slice and doubt logic would sit in the one crate with `unsafe` and its audit, and point 1.3 gives that crate mechanism and leaves policy to its callers |
| A module of `ironafsd` | The closest simpler option: drivers take an injected clock, and the daemon could run the conformance body. But a second program that needs the clock could not use it |
| `ironafs-net` | Its list already allows both crates, but `afs` would then pull in the UDP driver |
| `ironafs-sync` | It has no I/O, and `ironafs-client` would reach `ironafs-os` through it |

**Deciding argument:** where the logic of a suspended clock is audited.
The precedent is `ironafs-disk`, split from `ironafs-os` for the same
reason (seams specification, 5.2, point 4).

**Strongest objection:** a whole crate for a few hundred lines, when one
dependency edge onto a leaf crate would do. The answer is the trigger:
if ADR 0005 ever allows that edge, the home is reconsidered.

**Is the full clock needed outside `ironafsd`?** That is not shown: `afs`
needs an awake deadline, which the awake read of `ironafs-os` may give it
without the `Waker` or the doubt counts. So no consumer outside the
daemon can be named today. The crate rests on keeping the wait logic out
of the `unsafe` crate, which a module of `ironafsd` would also do. The
owner weighs that; the amendment's own trigger ("only one shipped program
turns out to need that clock") asks it again once `afs` is specified.

**The entropy source needs no amendment.** `EntropySource` is in
`ironafs-crypto`, no check restricts who implements it, and C5, point 1,
already has it supplied when the client is composed.

**Measured** for the bundle described below, on a scratch copy of
`6f362e30`, whose `deps.rs` and `seams.rs` are those of this base:

- `check-deps` refuses an unlisted `ironafs-clock` (one violation);
- `check-deps` refuses `ironafs-os` depending on `ironafs-time` (two
  violations: outside its list, and ADR 0005, point 1.4);
- `check-seams` passes `Clock` implemented in `ironafs-clock`, with the
  old row naming `ironafs-os`.

NOT RUN: the three checks with the new crate listed.

**`xtask`, with the code:**

- `deps.rs`: a driver row in `CRATES`; its list in `DRIVER_MAY_USE`,
  `ironafs-time` and `ironafs-os`; an empty row in `THIRD_PARTY`. The
  development dependency on `ironafs-test-support` needs no row: these
  rules follow normal and build dependencies only;
- a crate row in `fuzz/decoders.tsv`;
- nothing in the test strategy: its third coverage table (5.4, point 3)
  takes the drivers as a group. `cargo xtask coverage` does not exist yet;
  when it does, it needs the crate in that table.

Changed already: the `Clock` row of `IMPLEMENTERS` in `seams.rs`. The
table gives something only to pure crates, so the row is documentation:
`check-deps`, not `check-seams`, refuses the old home.

**Sweep.** Changed: C4, point 3's table and point 7; the seams
specification (1, 5.2, 5.3, 5.7, 9, 10.5, 11) and the test strategy (1);
the quotation in the HMAC specification; the crate comment of
`ironafs-time`. Agree unchanged: C5's list of clock sites and ADR 0005's
rows, which name reads only; C37; C39. Dated records are left as written.

## Where this change comes from

It was one of four amendments of C4 in one bundle, which was never pushed.
The bundle did not converge: five fix rounds, and the last read still
failed it with five majors. The controller split it (workflow, §3, step 7).
This part keeps, unchanged, the words both families accepted.
Commits named below that are not on this branch are the bundle's.

`claude-code` (`claude-opus-5-6`) wrote the texts and may not review them.

| Round of the bundle | Seat | Read | Verdict on the bundle | On this part |
|---|---|---|---|---|
| 1 | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `34b7eb62` | FAIL: 1 blocker, 7 majors, 4 minors | finding 2 (major), 9 (minor) |
| 1, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `3f45fe7c` | PASS: 0, 0, 4 | clean |
| 2 | `codex`, `gpt-6.2-sol`, xhigh, codex CLI, read-only | `9e772ada` | FAIL: 2, 6, 7 | findings 17 and 18 (majors), 19 (minor) |
| 2, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `acdb1f05` | FAIL: 0, 3, 2 | clean but for the pull request text (36) |
| 3, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `307c1ca6` | FAIL: 0, 2, 2 | clean |
| 4, the whole change | `codex`, `gpt-6.3-astra` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `58997d83` | FAIL: 1, 7, 8 | **accept**; findings 17 to 19 fixed |
| 5, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `b49752d3` | FAIL: 0, 5, 4 | **accept**: "No concrete design case produces a wrong result" |
| After the split: this whole change, and its security review | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `2308270a`, base `96f9cf8a` | (this change alone) | FAIL: 0, 3, 2: accept with named changes, all in this record and the texts for the owner, the issue and the pull request |

Counts are blockers, majors and minors. Round 2 was not on the strongest
row, which the [ADR README](../adr/README.md) asks for an amendment to an
architecture ADR; round 4 was.

**Convergence of the bundle**, blockers and majors: Gemini 1 and 7, 0 and
0, 0 and 3, 0 and 2, 0 and 5; `codex` 2 and 6, then 1 and 7. Neither seat
shows a steady fall, and most of round 4's findings came from earlier
fixes. So the state before fix round 5 did not support another round, and
it ran all the same.

**Permission.** Fix rounds 3, 4 and 5 of the bundle rest on general words
of the owner, 2026-12-24: "you can run fixes more then twice, you can do
it as many times as you think it's needed". The workflow asks for a
permission for the one change, asked for with the convergence note and a
recommendation, before the round. No such request or recommendation was
made for any of the three. The check of the note came late for round 3,
and none is recorded before round 5. The owner's ruling on this is
MISSING.

The bundle's five fix rounds are this part's count too. Its own texts
changed last in fix round 2 (`2ee26003`); rounds 3 to 5 changed none of
them. This split changes only the link to this record and joins the three
commits of the bundle (`d17e78a4`, `63482867`, `2ee26003`) in one.

The read after the split found that the amendment contradicts no Firm
decision and no specification, leaves no active text with the old home,
stands without the other three, and widens neither `unsafe`, system calls
nor who can steer the time.

**Fix round 6** answers the five findings of that read, in this record and
the three texts only. It has no permission yet and no verification: both
MISSING. On this part alone, majors ran: Gemini 1, 0, 0, 0, 0, then 3;
`codex` 2, then 0. The last three are not in the amendment: they are in
this record and in the texts for the owner and the issue.

## Findings on this part

| # | Severity | Amendment | Finding | Kind | Disposition |
|---|---|---|---|---|---|
| 2 | major | 1 | Two citations of C4, point 7, by sentence number were moved by the amendment | consistency | Fixed: cited by the sentence's words |
| 9 | minor | 1 | A crate comment and a row in `xtask` kept the old home | consistency | Fixed with amendment 1 |
| 17 | major | 1 | The clock's two-crate list left no edge to the shared conformance body | contract | Fixed: `ironafs-test-support` is a development dependency |
| 18 | major | 1 | The author of the change wrote the consistency verdict | other | Fixed: the line is removed; a non-author writes it (MISSING) |
| 19 | minor | 1 | The reason against a daemon module was wrong | other | Fixed: the decision above says that no consumer outside the daemon can be named |

The numbers and the "Amendment" column are the bundle's. Origin of all
five: the first text of the amendment or of its record. The other findings
on all amendments (31, 35 to 38, 40, 45, 48, 55 and 56, and 4, 6 and 7 of
the bundle's last read) were about the bundle's record and its texts for
the owner, which this change replaces. Of these, 38 and 4 of that read,
the missing permission, stay open above.

The read after the split, at `2308270a`; all fixed in fix round 6. Origin
of all five: the split.

| # | Severity | Finding | Kind | Disposition |
|---|---|---|---|---|
| S1 | major | This record left "uncalibrated on IronAFS" off the verdicts of `gpt-6.3-astra`, and off both seats of the consistency pass | contract | Fixed: `docs/workflow.md` §2 asks for it until a calibration passes, and none is recorded for that pin |
| S2 | major | The owner's text said that both families accept the change as it stands, and that the bundle failed only because of the other three parts | other | Fixed: they accepted the wording inside the bundle, which also failed on faults in its record |
| S3 | major | The issue left out the ADR index, the consistency pass and the strongest review row, and labelled no claim | contract | Fixed, in the design form, with the labels of `docs/workflow.md` §3c |
| S4 | minor | This record sent the later code to a table of development dependencies and a driver table, which do not exist | correctness | Fixed after reading `deps.rs` and the test strategy, 5.4, point 3 |
| S5 | minor | The pull request text claimed the acceptances for this change, and labelled no claim | other | Fixed |

The last read of the bundle also notes that `ironafs-clock` will need a named local
exception for the wall clock read, which the root `clippy.toml` forbids.

## Consistency pass

Commit: 2308270a1d0690e40a5dfbe1ea25dbbd76e48eba

- [extends] crates/xtask/src/seams.rs:95 - IMPLEMENTERS	const	4727..4894 | Extends the existing IMPLEMENTERS table in crates/xtask/src/seams.rs by updating the Clock row from "ironafs-os" to "ironafs-clock" to match docs/specs/seams-and-scheduling.md 5.2 point 3; no candidates at floor=40 cap=5 cut=0; compared neighbouring table SEAMS in the same file.

Written by `gemini`, `gemini-4-neon-high` (uncalibrated on IronAFS), from
the report `96f9cf8a..2308270a`. Its verification by a second family that
did not write the change is MISSING, so this pass is not final.

The report has one more row, manual: `crates/ironafs-time/src/lib.rs`,
where only the crate comment changes. The same seat compared it with
`crates/ironafs-os/src/clock.rs` and `crates/ironafs-crypto/src/random.rs`:
consistent, no change of logic.

For the bundle, `gemini:gemini-4-neon-high` (uncalibrated on IronAFS) wrote
its line for the same definition at `acdb1f05`, and `codex:gpt-6.3-astra`
(uncalibrated on IronAFS), xhigh, confirmed it at `58997d83` by static
inspection. Those commits are not on this branch, so that does not stand
in for the verification.

## Checks

On macOS, on the texts of this change without this record: clippy for
`ironafs-time` and `xtask` without a warning; 40 tests of `ironafs-time`
and its 4 doc-tests; the 76 tests of `xtask` whose names contain `seams`;
`check-length`, `check-deps`, `check-seams`, `check-pure`, `cargo fmt --all
--check` and `reuse lint`. All passed. NOT RUN: the other tests of `xtask`,
and the full `cargo xtask check`.

After fix round 6, which changes this record only: `check-length`,
`cargo fmt --all --check` and `reuse lint` passed, and the reuse report of
the round lists no definition.

## Still owed

- an issue, and the owner's decision;
- the owner's ruling on the bundle's fix rounds 3 to 5, and a permission
  for fix round 6;
- the verification of fix round 6, by the seat that found S1 to S5;
- the verification of the consistency pass by a second family;
- a ruling by the controller whether the acceptance by `codex` inside the
  bundle, on words that have not changed since, serves as the second
  family's review of this change;
- the full check on the final head;
- at acceptance: the ADR's status line and the ADR index, and the word
  "Proposed" taken out of the Review entry.
