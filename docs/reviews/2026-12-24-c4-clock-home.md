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
`ironafs-time`; the `Clock` row in `crates/xtask/src/seams.rs`. Agree
unchanged: C5's list of clock sites and ADR 0005's rows, which name reads
only; C37; C39. Dated records are left as written.

The ADR's Review entry gives the search terms, the files read in full and
the check for each actor. That sweep was done again, whole, in fix round 7:
the search at `96f9cf8a`, the reading at `aa93ede9`. The five files with
the old home were read from the first line to the last. ADR 0005, the test
strategy and the other hits were read only around the match. The sweep
changed no rule text: it found no place that the first one had missed.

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
| 6, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `aa93ede9`, base `96f9cf8a` | (this change alone) | S1, S3, S4 and S5 fixed, S2 partly. FAIL: 0, 4, 1: V1 to V5 |

Counts are blockers, majors and minors. Round 2 was not on the strongest
row, which the [ADR README](../adr/README.md) asks for an amendment to an
architecture ADR; round 4 was. No lane reported its quota headroom.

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
them. The split changed one line of them, the link to this record in the
ADR's Review entry, and joined the three commits of the bundle
(`d17e78a4`, `63482867`, `2ee26003`) in one.

The read after the split found that the amendment contradicts no Firm
decision and no specification, leaves no active text with the old home,
stands without the other three, and widens neither `unsafe`, system calls
nor who can steer the time.

**Fix round 6** is `aa93ede9`. It answers S1 to S5, in this record and the
three texts only. **Fix round 7** answers V1 to V5: `4f882536` writes the
sweep and the actors into the ADR's Review entry, and the commit after it
changes this record. For neither round was the owner asked first, with the
convergence note and a recommendation, and no check of the note before the
round is recorded. The permission for both, and the verification of round
7, are MISSING.

**Convergence of this part**, read by read (Gemini: the six of the bundle
and the split, then `aa93ede9`; `codex`: its two of the bundle):

| | Gemini | `codex` |
|---|---|---|
| Blockers and majors | 1, 0, 0, 0, 0, 3, 4 | 2, 0 |
| Correctness or contract findings, any severity | 0, 0, 0, 0, 0, 3, 3 | 1, 0 |

- **Introduced by the last fix:** four of the five findings at `aa93ede9`,
  at least in part (V2 to V5). For the bundle's fix round 5 the number was
  not recorded.
- **Drift:** yes. The first findings were about the amendment and its
  specifications. All ten since the split are about the Review entry, this
  record and the three texts; none asks for another decision.
- **What follows:** the counts did not fall, and most of the last findings
  came from fixes. The workflow (§3, step 7) then does not let the
  controller recommend another fix round. Whether the rounds past the
  second stand as an exception, or the change stops here, is the owner's to
  say.

**Whole-change reads** (workflow, §3, step 8). Both against the base
`96f9cf8aede1902f33ba05e7954d511898602ec8`, on which the head sits
directly, so the candidate squash tree is the head's own tree:

- `2308270a1d0690e40a5dfbe1ea25dbbd76e48eba`, tree
  `f1f1ea661a3fa736c1a948a9e36f968d1286dd65`. Besides the diff and the three
  texts, read whole: the two issue forms, the root `Cargo.toml` and
  `clippy.toml`; `lib.rs` and `random.rs` of `ironafs-crypto`; `clock.rs`
  and `linux_clock.rs` of `ironafs-os`; the manifests of `ironafs-sim` and
  `ironafs-test-support`; `lib.rs`, `seam.rs`, `wait.rs` and `wall.rs` of
  `ironafs-time`; the ADR index, the coding standards, the reviews README
  and `fuzz/decoders.tsv`. In part: `AI.md`; `lib.rs` of `ironafs-os`; in
  `xtask`, `bans.rs`, `deps.rs`, `deps/purpose.rs`, `metadata.rs`,
  `reuse_report.rs`, `reuse_report/require.rs`, `seams.rs`,
  `seams/census.rs` and `seams/tests.rs`; ADR 0004 and its part 1; ADR 0005;
  the DNS client, HMAC, seams and test strategy specifications; the
  workflow.
- `aa93ede9fcea146725a49e769743f4bd39fbb214`, tree
  `bdc1f8aecc820addf6bae3db051558252b8e2934`. Besides the diffs, the
  findings and the three texts, read whole: the design form, `clippy.toml`;
  `random.rs` of `ironafs-crypto`, `clock.rs` of `ironafs-os`, `lib.rs` of
  `ironafs-time`; in `xtask`, `deps.rs`, `deps/purpose.rs`,
  `reuse_report.rs`, `reuse_report/require.rs` and `trailers.rs`; ADR 0002,
  0003 and 0005 and the index; the coding standards, this record, the
  reviews README, the workflow and `fuzz/decoders.tsv`. In part: the root
  README; `bans.rs` and `seams.rs` of `xtask`; ADR 0004 and its part 1;
  three earlier records of ADR 0004; the specifications' index and the DNS
  client, HMAC, seams and test strategy specifications.

The second read covers `aa93ede9` only. It is not carried forward: fix
round 7 changes the ADR's Review entry, and the base is not `main` and will
move.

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

The read after the split, at `2308270a`. Origin of all five: the split.
Fixed in fix round 6 (`aa93ede9`), S2 only partly. The three texts are not
in the repository; where one is the evidence, the read at `aa93ede9`
confirmed it.

| # | Severity | Finding | Kind | Disposition and evidence |
|---|---|---|---|---|
| S1 | major | This record left "uncalibrated on IronAFS" off the verdicts of `gpt-6.3-astra`, and off both seats of the consistency pass | contract | Fixed: `docs/workflow.md` §2 asks for it until a calibration passes, and none is recorded for that pin. The label stands in the round table and in the consistency pass |
| S2 | major | The owner's text said that both families accept the change as it stands, and that the bundle failed only because of the other three parts | other | Partly fixed in round 6: the text says that they accepted the wording inside the bundle, which also failed on faults in its record. It still did not say that neither model is calibrated. Completed in round 7 |
| S3 | major | The issue left out the ADR index, the consistency pass and the strongest review row, and labelled no claim | contract | Fixed in the issue text: the design form (`.github/ISSUE_TEMPLATE/design.yml`), the three missing items among its acceptance evidence, and the labels of `docs/workflow.md` §3c |
| S4 | minor | This record sent the later code to a table of development dependencies and a driver table, which do not exist | correctness | Fixed: the list "`xtask`, with the code" above, after reading `deps.rs` and the test strategy, 5.4, point 3 |
| S5 | minor | The pull request text claimed the acceptances for this change, and labelled no claim | other | Fixed in the pull request text: the acceptances are given as the bundle's, and each claim has a label of `docs/workflow.md` §3c |

The read at `aa93ede9`; answered in fix round 7, not yet verified:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| V1 | major | The ADR's Review entry gave no search terms, no files read in full and no check for each actor; this record left `seams.rs` off the changed files; the issue did not ask for the sweep in the ADR | the first text | contract | Fixed: the sweep done again and written into the Review entry, as the ADR README asks; `seams.rs` added above; the issue text asks for it |
| V2 | major | The owner's text recommended confirming the fix rounds, which the workflow bars on these counts; it did not say that the models are uncalibrated, and left out the edits due at acceptance | fix round 6; the calibration: the split | other | Fixed in that text: the two choices without a recommendation, one line on calibration, the edits |
| V3 | major | This record left out pins, files read and evidence, gave an incomplete convergence note, called S2 fixed, and said that the words `codex` accepted had not changed | fix round 6; the note: the split | contract | Fixed above and under "Still owed" |
| V4 | major | The pull request text left the owner's decision, the second family's review, the edits at acceptance and the trailers off its list of what is missing, and called all five fixes made | fix round 6 | other | Fixed in that text |
| V5 | minor | The checks had no revision or date; the issue did not say why a run on `6f362e30` still counts, nor that the controller's family may not take the consistency pass, and left out the manual row | the split; fix round 6 | contract | Fixed under "Checks" and in the issue text. `deps.rs` and `seams.rs` do not differ between `6f362e30` and `96f9cf8a` (`git diff`) |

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

All on macOS, 2026-12-24.

- At `679cc5ee`, the texts of this change without this record: clippy for
  `ironafs-time` and `xtask` without a warning; the 40 tests of
  `ironafs-time` and its doc-tests; the 76 tests of `xtask` whose names
  contain `seams`; `check-length`, `check-deps`, `check-seams`,
  `check-pure`, `cargo fmt --all --check` and `reuse lint`. All passed.
- At `aa93ede9`: `check-length`, `cargo fmt --all --check` and `reuse lint`
  passed, and the reuse report of the round listed no definition.
- At `4f882536`: all of the first item again but `check-pure`, all passed.
  `ironafs-time` has 11 doc-tests; this record said 4 before. The reuse
  report of the round lists no definition.

NOT RUN: the other tests of `xtask`, and the full `cargo xtask check`.

**Wording.** In fix round 7 every added line of the ADR, the
specifications and the comments was compared with the reports of the reads
above. Leaving out words that were on the base before, no run of six or
more words is shared but the name of this file.

## Still owed

- an issue, and the owner's decision;
- the owner's ruling on fix rounds 3 to 7;
- the verification of fix round 7, by the seat that found V1 to V5;
- the verification of the consistency pass by a second family, neither the
  author nor the controller's;
- the review of this change by a second family that did not write it, on
  the strongest row. `codex` accepted this part inside the bundle, at
  `58997d83`. Since then the link to this record and the sweep and actors
  in the Review entry have changed, and this record is new. The earlier
  acceptance can stand in only if the workflow's conditions for a converged
  part (§3, step 7) and ADR 0002's rule for bookkeeping are shown to hold;
- a whole-change read of the final head, against the base it will land on;
- the full check on the final head;
- at acceptance: the ADR's status line and the ADR index, and the word
  "Proposed" taken out of the Review entry.
