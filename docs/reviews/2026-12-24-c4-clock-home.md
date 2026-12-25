<!-- SPDX-FileCopyrightText: 2026 IronAFS contributors -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0004, C4: the production clock gets a crate of its own

Class S. **Draft. The owner has accepted nothing.** A proposed amendment of
a Working decision: C4, point 7, one row and one paragraph of point 3, and
one rule of point 4. Target base `5ee18e2f`. Its issue is MISSING.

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

**Measured** for the bundle on a scratch copy of `6f362e30`. On
2026-12-25, `git diff 6f362e30 5ee18e2f -- crates/xtask/src/deps.rs crates/xtask/src/seams.rs`
was empty. The original results still apply.

- `check-deps` refuses an unlisted `ironafs-clock` (one violation);
- `check-deps` refuses `ironafs-os` depending on `ironafs-time` (two
  violations: outside its list, and ADR 0005, point 1.4);
- `check-seams` passes `Clock` implemented in `ironafs-clock`, with the
  old row naming `ironafs-os`.

NOT RUN: the three checks with the new crate listed.

**`xtask`, with the code:**

- `deps.rs`: a driver row in `CRATES`; its list in `DRIVER_MAY_USE`,
  `ironafs-time` and `ironafs-os`; an empty row in `THIRD_PARTY`. Review
  must check that `ironafs-test-support` is the only development
  dependency (point 7). The two lists in `check-deps` cover normal and
  build dependencies only. Its declaration rules can forbid a named
  pair, as for the simulator below, but have no list of allowed
  development dependencies for a driver.
- also in `deps.rs`, point 4's rule on `ironafs-clock`: refuse it as a
  dependency of any kind of `ironafs-sim` or `ironafs-test-support`, and as
  one they reach through normal or build dependencies; refuse `ironafs-sim`
  as a dependency of any kind of `ironafs-clock`. Each has a planted case
  in the self-test. For the last one the planted case is a development
  dependency: once the crate has its driver row, the rule that no shipped
  crate reaches a test-only one (`ShippedOnTestOnly`) already stops it from
  reaching `ironafs-sim` by a normal or build path, so such a case would pass
  without the new code. Nothing refuses the other edges until then;
- what shows that a simulated run gets only simulated time. MISSING, and
  not designed: Q20 of the seams specification, to be settled before the
  change that creates the crate. Point 4's rule refuses its named edges and
  no others, so it is no proof of this. Three examples of what it does not
  refuse: a development dependency on a crate that itself depends on
  `ironafs-clock`; a test of another crate that uses both `ironafs-clock`
  and `ironafs-sim`; a clock read through `ironafs-os`;
- also in `deps.rs`, point 3's paragraph on crates known by their names:
  `RESERVED` holds three of the four and needs `ironafs-clock`, as do the
  two messages that list the names, with planted cases for a namesake and
  for a declaration without a member. `real_and_simulated` reads the same
  list for point 4's rule on `ironafs-net`, `ironafs-disk` and
  `ironafs-sim`, which does not name the clock, so that rule needs a list
  of its own;
- a crate row in `fuzz/decoders.tsv`;
- nothing in the test strategy: its third coverage table (5.4, point 3)
  takes the drivers as a group. `cargo xtask coverage` does not exist yet;
  when it does, it needs the crate in that table.

Changed already: the `Clock` row of `IMPLEMENTERS` in `seams.rs`. The
table gives something only to pure crates, so the row is documentation:
`check-deps`, not `check-seams`, refuses the old home.

**Sweep.** Changed: C4, point 3's table and its paragraph on names, and
points 4 and 7; the seams
specification (1, 5.2, 5.3, 5.7, 8, 9, 10.5, 10.6, 11, 13) and the test strategy (1);
the quotation in the HMAC specification; the crate comment of
`ironafs-time`; the `Clock` row in `crates/xtask/src/seams.rs`. Agree
unchanged: C5's list of clock sites and ADR 0005's rows, which name reads
only; C37; C39. Dated records are left as written. The search terms, the
files read in full and the check for each actor are in the ADR's Review
entry; they date from fix round 7.

## Where this change comes from

It was one of four amendments of C4 in one bundle, which was never pushed.
The bundle did not converge: five fix rounds, and the last read still
failed it with five majors. The controller split it (workflow, §3, step 7).
The split changed none of this part's rule text, only the link to this
record in the ADR's Review entry.
Commits named below that are not on this branch are the bundle's.

`claude-code:claude-opus-5-6` wrote the original text and
`codex:gpt-6.3-astra` edited the ADR in fix round 13. Both families
are authors and ineligible for required seats (workflow §2).

| Round of the bundle | Seat | Read | Verdict on the bundle | On this part |
|---|---|---|---|---|
| 1 | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `34b7eb62` | FAIL: 1 blocker, 7 majors, 4 minors | finding 2 (major), 9 (minor) |
| 1, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `3f45fe7c` | PASS: 0, 0, 4 | clean |
| 2 | `codex`, `gpt-6.2-sol` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `9e772ada` | FAIL: 2, 6, 7 | findings 17 and 18 (majors), 19 (minor) |
| 2, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `acdb1f05` | FAIL: 0, 3, 2 | clean but for the pull request text (36) |
| 3, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `307c1ca6` | FAIL: 0, 2, 2 | clean |
| 4, the whole change | `codex`, `gpt-6.3-astra` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `58997d83` | FAIL: 1, 7, 8 | **accept**; findings 17 to 19 fixed |
| 5, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `b49752d3` | FAIL: 0, 5, 4 | **accept**: "No concrete design case produces a wrong result" |
| After the split: this whole change, and its security review | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `2308270a`, base `96f9cf8a` | (this change alone) | FAIL: 0, 3, 2: accept with named changes, all in this record and the texts for the owner, the issue and the pull request |
| 6, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `aa93ede9`, base `96f9cf8a` | (this change alone) | S1, S3, S4 and S5 fixed, S2 partly. FAIL: 0, 4, 1: V1 to V5 |
| 7, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `fafca720`, base `96f9cf8a` | (this change alone) | V1, V2, V4 and V5 fixed, V3 partly. FAIL: 0, 1, 2: W1 to W3 |
| 8, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `e8b92f4e`, base `96f9cf8a` | (this change alone) | W1 to W3 fixed. PASS: 0, 0, 2: X1 and X2 |
| 9, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `0b00d7c0`, base `96f9cf8a` | (this change alone) | X1 and X2 fixed. PASS: 0, 0, 0 |
| 9, this whole change, joined with the amendment on handwritten codecs | `codex`, `gpt-6.2-sol` (uncalibrated on IronAFS), xhigh, codex CLI, read-only, a new conversation | `0b00d7c0`, base `96f9cf8a` | (this change alone) | FAIL: 0, 1, 1: Y1 and Y2 |
| 10, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `8dbd10ed`, base `96f9cf8a` | (this change alone) | FAIL: 0, 2, 1: Z1 to Z3 |

Counts are blockers, majors and minors. Round 2 was not on the strongest
row, which the [ADR README](../adr/README.md) asks for an amendment to an
architecture ADR; round 4 was, and the last read by `codex` was not. No
lane reported its quota headroom.

**Convergence of the bundle**, blockers and majors: Gemini 1 and 7, 0 and
0, 0 and 3, 0 and 2, 0 and 5; `codex` 2 and 6, then 1 and 7. No steady
fall, and most of round 4's findings came from earlier fixes.

**Fix rounds.** The bundle's five are this part's count too. Its rule text
last changed there in round 2 (`2ee26003`).

| Fix round | Commit | Answers |
|---|---|---|
| 6 | `aa93ede9` | S1 to S5 |
| 7 | `4f882536`, `fafca720` | V1 to V5 |
| 8 | `37776365` (rule text) and the commit after it (this record) | W1 to W3 |
| 9 | `2d5704c7` (rule text) and the commit after it (this record) | X1 and X2 |
| 10 | `bfe88eba` (rule text) and the commit after it (this record) | Y1 and Y2 |
| 11 | `19dfc3a3` (rule text) and the commit after it (this record) | Z1 to Z3; not yet verified |

**Permission.** The owner approved fix rounds 3 to 9 on 2026-12-24, after
they had run: "All fix rounds so far on the client branches". No later
round has a permission that names this change. The controller decided
rounds 10 to 14, which include the rule edits of rounds 10 to 12, under
the owner's general words of 2026-12-24, given in a list of approvals for
other changes: "I mentioned before that some of this decisions you can
make on your own, if we need more then 2, you can decide if you think a
few more rounds might get us there or we need to do something else".
Before that, none of rounds 3 to 8 had been put to the owner first, with
the convergence note and a recommendation, and no request is on record for
9. The controller's check of the note came late for round 3; none is
recorded before rounds 5 to 14.

**Convergence of this part**, read by read (Gemini: the bundle's five, then
`2308270a`, `aa93ede9`, `fafca720`, `e8b92f4e`, `0b00d7c0` and `8dbd10ed`;
`codex`: its two of the bundle, then `0b00d7c0`):

| | Gemini | `codex` |
|---|---|---|
| Blockers and majors | 1, 0, 0, 0, 0, 3, 4, 1, 0, 0, 2 | 2, 0, 1 |
| Correctness or contract findings, any severity | 0, 0, 0, 0, 0, 3, 3, 1, 1, 0, 3 | 1, 0, 2 |

- **Introduced by the last fix:** two of three (Z1 and Z2) at `8dbd10ed`;
  none at `0b00d7c0`, where both findings
  come from fix round 8; X2 at `e8b92f4e`; one of three (W2) at
  `fafca720`; and four of five at `aa93ede9`. Not recorded for the bundle's fix round 5.
- **Drift:** the ten findings at `2308270a` and `aa93ede9` were about this
  record, the Review entry and the three texts. W1 is about the rule
  itself, and comes from the first text. X2, Y1, Y2 and Z1 to Z3 are
  about the rule that answered W1. Gemini's count rose again at the last
  read, so there is no steady fall.

**Whole-change reads** (workflow, §3, step 8), against the base
`96f9cf8aede1902f33ba05e7954d511898602ec8`. Each head sits directly on it,
so the candidate squash tree is the head's own tree. Each seat was also
given the diffs, the earlier findings and the three texts.

- `2308270a1d0690e40a5dfbe1ea25dbbd76e48eba`, tree
  `f1f1ea661a3fa736c1a948a9e36f968d1286dd65`. Read whole: the two issue
  forms, the root `Cargo.toml` and `clippy.toml`; `lib.rs` and `random.rs`
  of `ironafs-crypto`; `clock.rs` and `linux_clock.rs` of `ironafs-os`; the
  manifests of `ironafs-sim` and `ironafs-test-support`; `lib.rs`,
  `seam.rs`, `wait.rs` and `wall.rs` of `ironafs-time`; the ADR index, the
  coding standards, the reviews README and `fuzz/decoders.tsv`. In part:
  `AI.md`; `lib.rs` of `ironafs-os`; in `xtask`, `bans.rs`, `deps.rs`,
  `deps/purpose.rs`, `metadata.rs`, `reuse_report.rs`,
  `reuse_report/require.rs`, `seams.rs`, `seams/census.rs` and
  `seams/tests.rs`; ADR 0004 and its part 1; ADR 0005; the DNS client, HMAC,
  seams and test strategy specifications; the workflow.
- `aa93ede9fcea146725a49e769743f4bd39fbb214`, tree
  `bdc1f8aecc820addf6bae3db051558252b8e2934`. Read whole: the design form,
  `clippy.toml`; `random.rs` of `ironafs-crypto`, `clock.rs` of
  `ironafs-os`, `lib.rs` of `ironafs-time`; in `xtask`, `deps.rs`,
  `deps/purpose.rs`, `reuse_report.rs`, `reuse_report/require.rs` and
  `trailers.rs`; ADR 0002, 0003 and 0005 and the index; the coding
  standards, this record, the reviews README, the workflow and
  `fuzz/decoders.tsv`. In part: the root README; `bans.rs` and `seams.rs` of
  `xtask`; ADR 0004 and its part 1; three earlier records of ADR 0004; the
  specifications' index and the DNS client, HMAC, seams and test strategy
  specifications.
- `fafca720ad5d693999f92de7af19eb31d4a6def8`, tree
  `90351bd77bf748406e3453786618e72d978ec883`, read in a clone joined with
  the amendment on handwritten codecs. The log shows the files opened, not
  whether each was read whole: `lib.rs` of `ironafs-crypto` and of
  `ironafs-time`, `clock.rs` of `ironafs-os`, the manifests of
  `ironafs-sim` and `ironafs-test-support`; in `xtask`, `bans.rs`,
  `deps.rs`, `seams.rs`, `seams/census.rs` and the files of `reuse_report`;
  ADR 0004, its part 1 and the index; the coding standards, this record,
  the `rust-review` skill, `fuzz/decoders.tsv`, and the seams and test
  strategy specifications.

- `e8b92f4ef8ca5f1983cda4b708aa17b74ba6e94f`, tree
  `9556dacd812349995d36c3e1768b10bdc7741575`, read as diffs beside a clone of
  the amendment on handwritten codecs, so the changed files were not read
  whole at this head. By the seat's own report, read whole in that clone:
  `clippy.toml`; `lib.rs`, `clock.rs` and the manifest of `ironafs-os`;
  `lib.rs`, `scenario.rs` and the manifest of `ironafs-sim`; the manifest
  of `ironafs-test-support`; `lib.rs` of `ironafs-time`; `deps.rs` of
  `xtask`; part 1 of ADR 0004; the coding standards, the workflow, and the
  seams and test strategy specifications.
- `0b00d7c09153c2a0167926ddf5db28131cb20082`, tree
  `4182c4d4d089b2bd9f8810e82bb4f6f2ee500dfd`, read by `codex` in a clone
  joined with the amendment on handwritten codecs, with the texts for the
  owner and the issues. The log shows the files its commands named, not
  whether each was read whole: `lib.rs` and `clock.rs` of `ironafs-os`;
  `lib.rs` and `clippy.toml` of `ironafs-time`; the manifest of
  `ironafs-sim`; the manifest and `lib.rs` of `ironafs-test-support`; in
  `xtask`, `bans.rs`, `check.rs`, `deps.rs`, `deps/purpose.rs`,
  `metadata.rs`, `seams.rs` and `main.rs`; ADR 0004 with its parts 1 and 4,
  ADR 0005 and the index; the coding standards, the workflow and the CI
  workflow; both records; the seams and test strategy specifications; and
  files that only the codecs amendment concerns. Its brief did not ask for
  a security review. The Gemini read of the same head was of the fixes.

None of these reads covers fix round 11 or the join with `ab44cd8c`.

## Findings on this part

| # | Severity | Amendment | Finding | Kind | Disposition |
|---|---|---|---|---|---|
| 2 | major | 1 | Two citations of C4, point 7, by sentence number were moved by the amendment | consistency | Fixed: cited by the sentence's words |
| 9 | minor | 1 | A crate comment and a row in `xtask` kept the old home | consistency | Fixed with amendment 1 |
| 17 | major | 1 | The clock's two-crate list left no edge to the shared conformance body | contract | Fixed: `ironafs-test-support` is a development dependency |
| 18 | major | 1 | The author of the change wrote the consistency verdict | other | Fixed. See the non-author's line under "Consistency pass" |
| 19 | minor | 1 | The reason against a daemon module was wrong | other | Fixed: the decision above says that no consumer outside the daemon can be named |

The numbers and the "Amendment" column are the bundle's. Origin of all
five: the first text of the amendment or of its record. The other findings
on all amendments (31, 35 to 38, 40, 45, 48, 55 and 56, and 4, 6 and 7 of
the bundle's last read) were about the bundle's record and its texts for
the owner, which this change replaces. Of these, 38 and 4 of that read,
the missing permission, are settled above.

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

The read at `aa93ede9`; answered in fix round 7. The read at `fafca720`
found V3 fixed in part and the others fixed:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| V1 | major | The ADR's Review entry gave no search terms, no files read in full and no check for each actor; this record left `seams.rs` off the changed files; the issue did not ask for the sweep in the ADR | the first text | contract | Fixed: the sweep done again and written into the Review entry, as the ADR README asks; `seams.rs` added above; the issue text asks for it |
| V2 | major | The owner's text recommended confirming the fix rounds, which the workflow bars on these counts; it did not say that the models are uncalibrated, and left out the edits due at acceptance | fix round 6; the calibration: the split | other | Fixed in that text: the two choices without a recommendation, one line on calibration, the edits |
| V3 | major | This record left out pins, files read and evidence, gave an incomplete convergence note, called S2 fixed, and said that the words `codex` accepted had not changed | fix round 6; the note: the split | contract | Fixed above and under "Still owed" |
| V4 | major | The pull request text left the owner's decision, the second family's review, the edits at acceptance and the trailers off its list of what is missing, and called all five fixes made | fix round 6 | other | Fixed in that text |
| V5 | minor | The checks had no revision or date; the issue did not say why a run on `6f362e30` still counts, nor that the controller's family may not take the consistency pass, and left out the manual row | the split; fix round 6 | contract | Fixed under "Checks" and in the issue text. `deps.rs` and `seams.rs` do not differ between `6f362e30` and `96f9cf8a` (`git diff`) |

The read at `fafca720`; answered in fix round 8, and found fixed by the
read at `e8b92f4e`:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| W1 | major | No rule kept `ironafs-clock` out of the simulator or `ironafs-test-support`, nor the simulator out of `ironafs-clock`, so a simulated run could have used the real clock | the first text | contract | Fixed: one rule in C4, point 4, and in the seams specification, 5.2, point 5. `deps.rs` has no such rule today (read at `fafca720`); it is owed with the crate, above |
| W2 | minor | The owner's text left the ADR's Review entry out of what the second read failed, and the missing or late checks before fix rounds 3 and 5 | fix round 7 | other | Fixed in that text, which is now shorter |
| W3 | minor | This record still said that the split kept the words unchanged, and did not say that the controller's family may not verify the consistency pass | the split; fix round 6 | consistency | Fixed above and under "Consistency pass" |

The read at `e8b92f4e`; answered in fix round 9, and found fixed by the
read of Gemini at `0b00d7c0`:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| X1 | minor | The owner's text called the change text only, though it also changes a crate comment and a table row in `xtask` | the split | other | Fixed in that text |
| X2 | minor | The new rule in C4, point 4, was not carried through: its fifth item still pointed to one later rule, the seams specification cited the rule without quoting it, and point 3's paragraph on crates known by their names left out `ironafs-clock` | fix round 8 | contract | Fixed: the pointer, in C4 and its two quotations; the quotation; and the paragraph. The paragraph has to name the crate: the rule forbids a declaration of any kind, and only that paragraph has an unresolved one counted, and a package of the same name refused. C4 is Working, and no Firm line changes. `RESERVED` in `deps.rs` is owed with the crate, above |

The read of `codex` at `0b00d7c0`; answered in fix round 10. The read of
Gemini at `8dbd10ed` found that answer to Y1 not enough (Z1 and Z2) and
raised nothing on Y2; `codex` has not verified either:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| Y1 | major | The rule in C4, point 4, and the owner's text read as if a rule on dependency edges were enough to make a simulated run free of real time. A development dependency through another crate, or a clock read through `ironafs-os`, gets past it | fix round 8 | contract | Narrowed, not closed: the rule, its quotation, the seams specification, 5.2, point 5, the Review entry and the three texts say what the rule refuses and what it does not see. The missing check is under "`xtask`, with the code". Evidence: `walk` in `deps.rs` follows normal and build edges; `broken_rule` lets a test-only crate depend on a driver; `read_clock` is public in `lib.rs` of `ironafs-os`. C4 is Working, and no Firm line changes |
| Y2 | minor | This record said that nothing refuses the edges of the new rule until its code comes, though an existing rule already covers what the clock's crate reaches in `ironafs-sim` by a normal or build edge | fix round 8 | correctness | Fixed under "`xtask`, with the code": that rule is named, and the planted case is a development dependency. Evidence: `broken_rule` in `deps.rs` |

The read at `8dbd10ed`; answered in fix round 11, not yet verified:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| Z1 | major | That nothing shows a simulated run to get only simulated time stood in this record alone. The seams specification, 10.6, still named no gap, and neither it nor C4 asked for an answer before the clock's crate is made | fix round 10 | contract | Fixed: the gap is in 10.6, with Q20 in section 13, to be settled before the change that creates the crate; C4, point 4, refers to it. The specification's section 8, point 6, which said that such gaps are closed, names it too. No check is designed here |
| Z2 | major | C4, point 4, the seams specification, the pull request text and this record gave two routes past the rule as if there were no more. There are others, such as a test in another crate that uses the real clock and the simulator together | fix round 10 | correctness | Fixed: each says which edges the rule refuses, that this is no proof, and gives three routes as examples. Evidence: `declared_edge_violations` in `deps.rs` reads only named pairs, and `walk` no development edge |
| Z3 | minor | The seams specification read as if `check-deps` had the rule on `ironafs-clock` and its planted self-test already | fix round 8 | correctness | Fixed: 5.2, point 5, and section 9 say that both come with the change that creates the crate, and 10.6 lists the crate's tests among those still to be written |

The last read of the bundle also notes that `ironafs-clock` will need a named local
exception for the wall clock read, which the root `clippy.toml` forbids.

## Consistency pass

Commit: 647115559dc8e0f6b55d9ffdd1925cf1e0085c16

- [extends] crates/xtask/src/seams.rs:95 - IMPLEMENTERS	const	4727..4894 | Extends the existing IMPLEMENTERS table in crates/xtask/src/seams.rs by updating the Clock row from "ironafs-os" to "ironafs-clock" to match docs/specs/seams-and-scheduling.md 5.2 point 3; no candidates at floor=40 cap=5 cut=0; compared neighbouring table SEAMS in the same file.

`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) wrote the verdict
at `2308270a`. **GLM verified the pass at `8d4614bd`**, at max effort by
the lane's run log; the provider's answer does not repeat the effort. Both
Gemini and `glm:glm-5.3` (uncalibrated on IronAFS) compared both rows of the full
`ab44cd8c..8d4614bd` report with the diff, code, neighbours and rules.
The rerun of `cargo xtask reuse-report` for `5ee18e2f..64711555` differs
only in the range header. Both files match across the bases and across
the heads.

| Row | Gemini | GLM |
|---|---|---|
| `crates/ironafs-time/src/lib.rs` (manual) | The comment agrees with `ironafs-os/src/clock.rs`, `ironafs-crypto/src/random.rs`, the test support, Rx and cache crate docs, C4 point 7 and rule 14. | The exports are interfaces and values only, consistent with C4 points 3 and 7, the same OS reads and crypto `Rng`, and the seeded clock in `ironafs-test-support/src/clock.rs`. |
| `IMPLEMENTERS` above (no candidates) | The row agrees with `SEAMS` and seams 5.2 point 3, and its only reader, `pure_crate_calls_no_seam`, sees only pure crates. | The spans match the three-byte growth, the neighbouring rows still agree with 5.2, and the new driver cannot match the pure-crate check. |

For the bundle, `gemini:gemini-4-neon-high` (uncalibrated on IronAFS) wrote
its line for the same definition at `acdb1f05`, and `codex:gpt-6.3-astra`
(uncalibrated on IronAFS), xhigh, confirmed it at `58997d83` by static
inspection. Those commits are not on this branch, so that does not stand
in for the verification.

## Checks

Round 14 on macOS, 2026-12-25, worktree at `64711555`. Formatting,
workspace Clippy, nextest for `ironafs-xdr` and `xtask` (1,672 passed,
one skipped), `check-length`, `check-deps`, `check-seams`, `reuse lint`
and `git diff --check` exited 0. The seam census reported 231 unresolved
entries. `cargo xtask reuse-report --worktree HEAD` found no rows.
Against `5ee18e2f` it found the two above. Both exited 0.

On 2026-12-25, round 13 passed `cargo fmt --all --check`, `check-length`,
`check-deps`, `check-seams`, `reuse lint` and `git diff --check`. In a
disposable clone, `cargo xtask reuse-report --require` against `ab44cd8c`
accepted one verdict on a scratch commit with the amended record.
This checks the pin and verdict coverage. It cannot verify the manual row.

Earlier checks on macOS, 2026-12-24.

- At `679cc5ee` and again at `4f882536`: clippy for `ironafs-time` and
  `xtask` without a warning; the 40 tests and 11 doc-tests of
  `ironafs-time`; the 76 tests of `xtask` whose names contain `seams`;
  `check-length`, `check-deps`, `check-seams`, `cargo fmt --all --check` and
  `reuse lint`. All passed. `check-pure` passed at `679cc5ee`.
- At `37776365`, which changes no Rust file: `check-length`, `check-deps`,
  `check-seams`, `cargo fmt --all --check` and `reuse lint` passed; the
  reuse report of the round lists no definition.
- At `2d5704c7`, which changes no Rust file: the same five checks passed, and
  the reuse report of the round lists no definition.
- At `bfe88eba` and at `19dfc3a3`, which change no Rust file: the same five
  checks passed, and the reuse report of each round lists no definition.

NOT RUN: the full `cargo xtask check`.

**Wording.** In fix round 7 the added lines of the ADR, the specifications
and the comments were compared with the reports of the reads before it: no
run of six or more words is shared but the name of this file. The same
holds for the rule text of fix round 9 against the read at `e8b92f4e`, and
for that of fix round 10 against the report of `codex` on `0b00d7c0`.
The rule text of fix round 11, against the read at `8dbd10ed`, shares only
runs that stood in this change or on the base before that read. NOT
RUN for fix round 8.

## The read after the join with main

`glm:glm-5.3`, max (uncalibrated on IronAFS), read the whole change at
`e1deb720`, base `ab44cd8c`, on 2026-12-25: PASS, 0 blockers, 0 majors, 4
minors. It ran no check. It found the one verdict line of the consistency
pass right in its label, reason and position. The four were answered in fix round
12, by `claude-code:claude-opus-5-6`:

- the Review entry said that no edge may join the new crate and
  `ironafs-test-support`, against C4, point 7. The replacement went too
  far (finding 2 below).
- the entry said that `check-deps` refuses the crate until its rules come:
  the checker refuses only a crate it does not know, and the entry says so;
- the row in C4, point 3, cited point 7 for a read of the standard library,
  which that point does not name: the words are gone;
- point 7 left other development dependencies open:
  `ironafs-test-support` is now the only one.

## Review at `361952a0` and fix round 13

Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), **FAIL**, 1
blocker, 2 majors, 1 minor. Base `ab44cd8c`, tree
`8667207aff6835d9d6475f6b3a8751703fd9e7c4`. The seat read the supplied
diff and the files at the head, including the diff from `e1deb720`. It
could not compare the earlier trees directly. It ran no build or checks
and did not see the three external texts. No quota headroom was reported.

The report cites point 4's counterexample and point 7's sole development
dependency. It also confirms the exact verdict line. It gives no
individual clearance of Z1 to Z3 or GLM's four answers. In particular
it could not check Z2's pull request wording, and it challenges the
answer to GLM's first minor.

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| 1 | blocker | The base and consistency pin predate changes within the report's scope | join with main, before round 12 | contract | Fixed above. The old pin fails `--require` on `.config/nextest.toml`. The new pin shares the base and both report rows with the head |
| 2 | major | The Review entry barred even indirect development paths | round 12 | consistency | Fixed. The entry refers to point 4, which gives an indirect development path as a counterexample |
| 3 | major | The outstanding list dropped verification while the pass still called all verification missing | round 12 | contract | Round 13 overstated the earlier inspection. GLM verified both rows at `8d4614bd` (below) |
| 4 | minor | The implementation list left the sole development dependency unexplained | round 12 | contract | Fixed under “`xtask`, with the code”. Review checks point 7. In `deps.rs`, `direct_violations` uses `effective_dependencies` and `declared_edge_violations` checks specific pairs |

**Convergence.** Gemini's blocker and major count went from two to
three. Three findings concern contracts, one consistency. Round 12
introduced three of the four. GLM's read had no blocker or major.
The problems now concern the record and the summary of the rule.

The maintainer requested this wording round on 2026-12-25. No prior
controller check of the updated note or recommendation is recorded.
`codex:gpt-6.3-astra` wrote the fixes, including the ADR edit. Its
family now counts as an author under workflow §2. Earlier reads by that
family cannot fill required seats on this text.

## Review at `8d4614bd` and fix round 14

Base `ab44cd8c`, tree `10fadead6fb1908c0db7d84722b81eb5f3832d26`.
`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) **FAIL**, no
blocker, one major, three minors. `glm:glm-5.3` (uncalibrated on
IronAFS) **PASS**, no defects. GLM confirmed its four earlier fixes.
Gemini 5–6 and GLM's two notes are the comparisons above. Neither
reported quota headroom or ran checks. GLM ran at max effort, by the
lane's run log.

The maintainer requested this round on 2026-12-25. No prior recommendation
is recorded. After the merge at `64711555`, rechecked C4 points 3, 4
and 7 against ADR 0005 points 1.3 and 1.4, seams 5.2 and Q20, and the two
checkers. Since `96f9cf8a`, the test strategy changed only the status
of retries and the planted defect probe. The OS crate still has no
dependencies and keeps the reads. The proposed driver would implement `Clock`.

| Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|
| Gemini 1, major. Verification credited too early | Round 13 | Contract | Corrected the attribution. The inspection at `e1deb720` covered the verdict text. GLM checked the full pass at `8d4614bd` |
| Gemini 2, minor. Old measurements carried forward without a base comparison | Round 13 | Contract | Recorded the empty diff above and rechecked the merged contracts |
| Gemini 3, minor. Rule changes described as wording alone, with no permission named for the change and no check of the note before | Round 10, repeated in 11 | Contract | Corrected under Permission, which says what the permission rests on. The missing prior note checks remain recorded |
| Gemini 4, minor. Second author omitted | Round 13 | Consistency | Named both authors and their exclusion above, following the ADR edit in `8d4614bd` |

**Convergence.** Gemini fell from one blocker and two majors to one major. All four findings concern the record, three are contractual and three came from round 13. GLM stayed at zero blockers and majors and cleared its four minors.

## Check of round 14 and fix round 15

`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) **FAIL**, one blocker,
one major, one minor, on round 14's text before its commit. All three are
on this record and all came from round 14; none is on the amendment.

| Finding | Kind | Disposition and evidence |
|---|---|---|
| 1, blocker. "Still owed" had dropped the checks of Y1, Y2 and Z1 to Z3 and the reads after round 13 | Contract | Listed again below |
| 2, major. GLM's effort was given as unreported while its verification was counted | Contract | The run log gives the model and max effort; stated where it is counted |
| 3, minor. General words of the owner were given as a permission for this change | Contract | Corrected under Permission and below |

**Convergence.** Two rounds of findings on this record alone. The rest is one
read of the whole change, not another round on the record.

## Whole read after round 15

`gemini:gemini-4-neon-high` (uncalibrated on IronAFS), in a fresh session,
read the whole change with its security at
`26b6910cf5f5ac7e2dc1ec2bc245adf8b28677c5` against `5ee18e2f`: PASS, two
minors, both consistency. Q16 of the seams specification still tracked the
condition variable under #57, and the sweep left out the testing
specification. Both are fixed. A further session at
`c3c14c45bef44e900ad5483fc78c254f8ba32a64` found both fixes right, judged
that the answers to Y1, Y2, Z1, Z2 and Z3 hold, each at its place in the tree,
and passed the change with no finding.

## Still owed

- File the issue and obtain the owner's decision. On acceptance, update
  the ADR status and index and remove “Proposed” from the Review entry.
- A read of the whole change at the final head against its landing base, in
  a fresh session, by GLM at the strongest row, which states for Y1, Y2 and
  Z1 to Z3 whether the answer holds. Gemini has done its part (above).
- The owner sees with the request for the decision that rounds 10 to 14 rest
  on general words (Permission).
- `cargo xtask check` and hosted CI on the final head.
- Settle Q20 before creating `ironafs-clock`. The crate brings the
  checks and tests listed above.
