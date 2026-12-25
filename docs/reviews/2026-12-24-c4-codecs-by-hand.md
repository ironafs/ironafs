<!-- SPDX-FileCopyrightText: 2026 IronAFS contributors -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0004, C4: the codecs of `ironafs-proto` are written by hand

Class S. **Draft. The owner has accepted nothing.** A proposed amendment of
a Working decision: C4, points 1 and 3. Target base `96f9cf8a`. Its issue
is MISSING.

C4 is Working. C6, N31 and C44, point 1, are Firm, and no line of them
changes. The amendment stands alone: it needs no other open amendment of
C4.

## The decision

C4 said "generated codecs". No generator exists, no specification of one
exists, and its notation is an open question of the XDR profile (section
13, Q4). So every protocol codec waited for a tool nobody had designed.

| | By hand | Generated |
|---|---|---|
| Volume | M2a plans nine volume location and file service reads, the keepalive, and at most nine callback procedures; later phases add writes, locks, access lists and protection | Pays off as the count grows |
| Order of arrival | Each codec waits for the captures its specification asks for. The nine reads wait for the same ones, so they cannot merge one by one before that | The same waits; also the notation and generator come first, for all |
| Review | Each codec is read beside its cap table. Mistakes repeat by hand | The definitions are short; the generator is a second thing to review, once |
| Caps and budgets | Compile-time assertions written by the author. A forgotten one is found by review only | A forgotten cap is refused, and a census finds a missing test |
| ADR 0001 | No difference: both start from our specifications. Another project's interface files are the input of neither | The same |
| Fuzzing | One target for each decoder. `check-fuzz-manifest` pairs the decoders that are declared with targets; an undeclared decoder, or a target that runs another one, is found by review | The same |
| Golden vectors | Independent of the code | The same |

**Choice:** by hand, with the generator's duties given to the author by
name. The evidence that it is workable is the test types of
`ironafs-xdr`, which are handwritten with those assertions.

**Strongest objection:** C44, point 1 (Firm), needs a generator for the
IPC codecs anyway, over the same profile. Handwriting pays for part of
the work twice, and gives up the two things review does worst: refusing
a missing cap, and counting missing tests. The answer: the choice can be
undone codec by codec, since vectors and tests stay; and the second
trigger reopens it when that generator exists and the protocol grows.

**What is lost** is stated in the XDR profile, 10.6, and the test
strategy, 5.3, point 2: the author types the constants, no census counts
the tests, and CI has nothing to regenerate. That lasts as long as these
codecs are handwritten. Two things narrow the gap and do not close it: one
shared test function for every decoded message, and expected limits that
never come from the codec.

**Duties by direction** (the XDR profile, section 2). Every type asserts
its inline size. A decoded type also states its depth and ratios, and a
decoded message its budget and proofs. A type that is only encoded has
none of these: `Encode` has no depth, there is no ledger, and neither
encode entry point checks a type's depth or inline size when it is
compiled. Its depth is counted
in review.

**Allocations.** The crate is created with the allocation bans of
`ironafs-xdr`, whose Clippy configuration covers that crate only. Review
checks what the bans miss.

**One rule is narrower than before:** the XDR profile, 5.2, point 10.2
(the 64-byte rule, which the owner had closed as Q7), now holds a long
fixed-length opaque out of line only in a type that is decoded. The rule
reserves the buffer through the decoder's ledger, which an encoder does
not have. The inline limit of point 10.1 still holds for every type, also
for the generated IPC codecs.

**`xtask`, with the code:** nothing changes. The fuzz manifest gains a
target for each decoder.

**Sweep.** Changed: C4, points 1 and 3; the XDR profile (sections 1 to 3,
4, 5.2, points 5, 9 and 10, 8 and 9, 10.6, 11, 13) and its index row; the
test strategy (sections 1, 3 and 9; 5.3, point 2; 5.4, point 1; 5.5, point
9; 10.5; 11); the row quoted in the directory format; the memory budget
sentence and the test paths of the volume location and file service
specification; the DNS client's comparison; the comments of `ironafs-xdr`.
Agree unchanged: C44, point 1; C6; N31; the XDR profile's rules for a
generator, which still bind the IPC one; the test paths of the callback
specification, which already follow coding standards rule 20.

- **Search terms:** `ironafs-proto`, "generated codec", "codec generator",
  "C4, point 1" and "C4, point 3", in the whole repository but for dated
  records and research.
- **The maintainer's session, and contributors and their agents:** both
  write or review a codec by the amended point. `AGENTS.md`,
  `CONTRIBUTING.md`, the workflow, the coding standards and the skills
  never said how a codec is made, so none changes.
- **Bots:** no CI job and no `xtask` command generates or checks a codec of
  `ironafs-proto`, so nothing changes.

## Where this change comes from

It was one of four amendments of C4 in one bundle, which was never pushed.
The bundle did not converge: five fix rounds, and the last read still
failed it with five majors. The controller split it (workflow, §3, step 7).
This part carries one more set of fixes, below.
Commits named below that are not on this branch are the bundle's.

`claude-code` (`claude-opus-5-6`) wrote the texts and may not review them.

| Round of the bundle | Seat | Read | Verdict on the bundle | On this part |
|---|---|---|---|---|
| 1 | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `34b7eb62` | FAIL: 1 blocker, 7 majors, 4 minors | findings 3 and 4 (majors), 10 (minor) |
| 1, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `3f45fe7c` | PASS: 0, 0, 4 | findings 13 and 14 (minors) |
| 2 | `codex`, `gpt-6.2-sol`, xhigh, codex CLI, read-only | `9e772ada` | FAIL: 2, 6, 7 | finding 20 (major), 21 to 23 (minors) |
| 2, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `acdb1f05` | FAIL: 0, 3, 2 | finding 32 (major) |
| 3, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `307c1ca6` | FAIL: 0, 2, 2 | clean |
| 4, the whole change | `codex`, `gpt-6.3-astra` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `58997d83` | FAIL: 1, 7, 8 | accept with named changes: 46 and 47 (majors), 49 and 50 (minors) |
| 5, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `b49752d3` | FAIL: 0, 5, 4 | accept with named changes: 57 (major), 58 (minor) |
| After the split: fix round 6, this whole change, and its security review | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `492d95a0`, base `96f9cf8a` | (this change alone) | 57 and 58 fixed. FAIL: 0, 3, 3: accept with named changes, S1 to S6 |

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

**Fix rounds of this part.** It was split off unconverged, so it keeps the
bundle's count of five. The fixes of findings 57 and 58 are **fix round
6**; the read at `492d95a0` found both fixed. The fixes of S1 to S6 are
**fix round 7**, not yet verified. A permission for either round, for this
change alone, is MISSING. The workflow sends a lone major of one seat, as
57 is, to the judgement seat before it is fixed; no such ruling is
recorded. On this part alone, blockers and majors ran: Gemini 2, 0, 1, 0,
1, then 3; `codex` 1, 2. That is not falling. Of the last three, S1 and S2
are gaps in what the text tells a reviewer, and S3 is in the texts for the
owner and the issue.

**Wording and seats.** The bundle's fix round 5 had taken over phrases of
`codex`, which made OpenAI an author. This change says those points in its
own words, and also those where a phrase of Gemini's had been taken over.
Every added line of the ADR, the specifications and the comments was
compared with six of the seven reports above (the read of `307c1ca6` has
no finding on this part). Leaving out words that were on the base before,
no run of nine or more words is shared. Three shorter ones remain: a point
reference, a list of check numbers, and "if it is secret-bearing, D8". So
both families may hold a required seat, if the controller agrees.

## Findings on this part

| # | Severity | Amendment | Finding | Kind | Disposition |
|---|---|---|---|---|---|
| 3 | major | 2 | The list of duties that fall to review was incomplete, and one item was a run-time check | contract | Fixed: the list corrected; 10.6 says what nothing checks. One part differs from the finding: the entry points do refuse a message type that is too deep or too large inline |
| 4 | major | 2 | The census is lost, caps could be tested against themselves, and three passages still covered generated tests only | missing mechanism | Fixed: one shared helper, literal caps, the passages; the lost census is stated, not replaced |
| 10 | minor | 2 | Other places still called the protocol codecs generated | consistency | Fixed, with the other comments of the same kind in `ironafs-xdr` |

| # | Amendment | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|
| 13 | 2 | The XDR profile said that the entry points refuse a type too deep or too large inline; only the decode entry points do | fix round 1 | correctness | Fixed: the claim is limited to decoding, and a message that is only encoded is on the list for review |
| 14 | 2 | The index named C4, point 3, for the XDR profile, whose sections 1 and 9 did not | fix round 1 | consistency | Fixed: quoted in section 1, a row in section 9 |

| # | Severity | Amendment | Finding | Kind | Disposition |
|---|---|---|---|---|---|
| 20 | major | 2 | The handwritten test duties did not fit a message that is only encoded or only decoded | contract | Fixed: duties by direction; a defect is planted where the codec has the check |
| 21 | minor | 2 | The test strategy's summary and the inline size rule spoke of generated types only | consistency | Fixed |
| 22 | minor | 2 | This record overstated `check-fuzz-manifest` | other | Fixed |
| 23 | minor | 2 | The texts for the owner understated what stays manual | other | Fixed in those texts and in the record |

| # | Severity | Amendment | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 32 | major | 2 | The test strategy's shared helper still ran D3 for every decoded message, though one without an encoder has no round trip | fix round 1 | contract | Fixed in `aac257a2`: D3 only for a message that also has an encoder |
| 46 | major | 2 | The source duties asked a decoding budget and proofs of a message that is only encoded | the first text | contract | Fixed in `d1ee8999`: duties by direction, in C4, the XDR profile, the read specification and the crate's comments |
| 47 | major | 2 | The test helper's home broke coding standards rule 20 (no second crate needs it), and D10 needs a thread, which a pure crate's unit tests may not use | fix round 1 | consistency | Fixed in `d1ee8999`: `crates/ironafs-proto/tests/it/support.rs` |
| 49 | minor | 2 | The workload left out the keepalive codec and overlooked the read procedures' common capture gate | the first text | other | Fixed in `d1ee8999` and in the record |
| 50 | minor | 2 | A literal for every cap cannot state a bound that depends on the request | fix round 1 | contract | Fixed in `d1ee8999` |
| 57 | major | 2 | The duties of 5.2, point 10, were asked of every codec, though a message that is only encoded has no depth constant and no ledger; two comments of `ironafs-xdr` said that encoding checks depth, or that the inline limit is for decoded types only | fix round 5; the comment on the entry points: pre-existing | contract | Fixed here: the duties by direction in C4 and the XDR profile, and the comments of `lib.rs`, `limits.rs` and `decode.rs`. Evidence: `encode` and `encode_into` check neither depth nor inline size at build time (`encode` does refuse a secret-bearing message); the `Encode` trait has no such constant |
| 58 | minor | 2 | The list of handwritten tests asked D8 only of messages that are only encoded, and the volume location and file service specification still named three test binaries | first text; pre-existing | consistency | Fixed here: D8 for every secret-bearing message; modules of the crate's one test binary (coding standards rule 20) |

The read after the split, at `492d95a0`; all fixed in fix round 7:

| # | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|
| S1 | major | The allocation bans cover `ironafs-xdr` only, so a handwritten decoder could allocate outside the ledger, and no text said so | the first text | contract | Fixed: the crate is created with the same bans (C4, point 3; the XDR profile, section 2), and what they miss is on the review list (10.6) |
| S2 | major | The XDR profile, 10.6, said that the decode entry points refuse every type past a limit of 5.2, point 10; they check only the message type's own inline size and stated depth. Its review list, and the test strategy's, left out checks that a generator would make | the claim: fix rounds 1 and 2; the lists: the first text | correctness | Fixed: the claim corrected after reading `decode.rs`, and the missing items added. No check at build time is added |
| S3 | major | The texts for the owner and the issue left out the narrowed 64-byte rule, that the bundle was not converging, that 57 was fixed without the judgement seat, and the owed consistency pass | fix round 6 | other | Fixed in those texts |
| S4 | minor | C4, point 3, asked a budget and a proof of every decoded type, not of whole messages; the term "Inline size" and Q7 of the XDR profile did not match its 5.2, point 10 | fix round 6; the term: pre-existing | consistency | Fixed |
| S5 | minor | The generator's test list asked D8 of messages that are only encoded, though the handwritten list claims to be the same; the test strategy did not quote C4, point 3 | pre-existing; the first text | consistency | Fixed: D8 for every secret-bearing message; the sentence quoted, with its row in section 9 |
| S6 | minor | This record miscounted the rows of the reuse report, said that `encode` has no check at build time, and left out a changed section and the sweep's terms and actors | fix round 6 | correctness | Fixed here and in the ADR's Review entry |

The numbers and the "Amendment" column are the bundle's, continued.
Findings 3, 4, 10 and 20 to 23 come from the first texts. The commits they
name are the bundle's; their fixes are in this change, some in other
words. The other findings on all amendments (31, 35 to 38, 40, 45, 48, 55
and 56, and 4, 6 and 7 of the bundle's last read) were about the bundle's
record and its texts for the owner, which this change replaces. Of these,
38 and 4 of that read, the missing permission, stay open above.

## Consistency of the code

`cargo xtask reuse-report` from the base: no added or changed definition,
four manual rows (`decode.rs`, `encode.rs`, `lib.rs` and `limits.rs`) and
one context row (`spec.rs:53`, `Message`, floor 40, cap 5, cut 0), all in
`crates/ironafs-xdr/src/`, where only comments change. So no verdict line
is due. The pass itself is: for class S, two families that wrote none of
the change, and not the controller's, compare the five files (workflow,
§3, step 5). MISSING.

## Checks

On macOS, on the texts of this change without this record: clippy for
`ironafs-xdr` without a warning; its 166 tests and 11 doc-tests;
`check-length`, `check-deps`, `check-seams`, `check-pure`, `cargo fmt --all
--check` and `reuse lint`. All passed. NOT RUN: the full `cargo xtask
check`.

After fix round 7, which changes no Rust file: `check-length`, `cargo fmt
--all --check` and `reuse lint` passed, the reuse report of the round
lists nothing, and both quotations of C4, point 3, match the ADR word for
word. The tests of `ironafs-xdr` were not run again.

## Still owed

- an issue, and the owner's decision;
- the owner's ruling on the bundle's fix rounds 3 to 5, and a permission
  for fix rounds 6 and 7;
- the ruling on 57 named above;
- the verification of fix round 7, by the seat that found S1 to S6. S1 and
  S2 are the findings of the security review, so it closes with them;
- the verification by `codex` of the fixes of its findings 46, 47, 49 and
  50, which only Gemini has read;
- the consistency pass on the five files, by two families;
- a new read of this whole change in a fresh session (workflow, §3, step
  8), on the strongest row, since its text changed after `492d95a0`;
- the full check on the final head;
- at acceptance: the ADR's status line and the ADR index, and the word
  "Proposed" taken out of the Review entry.
