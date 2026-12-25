<!-- SPDX-FileCopyrightText: 2026 IronAFS contributors -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ADR 0004, C4: the codecs of `ironafs-proto` are written by hand

Class S. **Draft. The owner has accepted nothing.** A proposed amendment of
a Working decision: C4, points 1 and 3. Target base `5ee18e2f`. Its issue
is MISSING.

C4 is Working. C6, N31 and C44, point 1, are Firm, and no line of them
changes. The amendment stands alone: it needs no other open amendment of
C4.

## The decision

C4 said "generated codecs". For the codecs of `ironafs-proto` nobody has
specified a generator, or the definitions it would read, so those codecs
waited for a tool that was not designed. The local IPC specification
describes the generator for the IPC definitions, which does not exist yet
either; their notation is open (the XDR profile, section 13, Q4).

| | By hand | Generated |
|---|---|---|
| Volume | M2a plans nine volume location and file service reads, the keepalive, and at most nine callback procedures; later phases add writes, locks, access lists and protection | Pays off as the count grows |
| Order of arrival | Each codec waits for the captures its specification asks for. The nine reads wait for the same ones, so they cannot merge one by one before that | The same waits; also the notation and generator come first, for all |
| Review | Each codec is read beside its cap table. Mistakes repeat by hand | The definitions are short; the generator is a second thing to review, once |
| Caps and budgets | Compile-time assertions written by the author. A forgotten assertion or test is found by review only | Once the generator and its census exist: a forgotten cap is refused, and a missing test is found |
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

**What is lost** is in the XDR profile, 10.6, and the test strategy, 5.3,
point 2.

**Duties by direction** and the allocation bans are in the XDR profile,
section 2; what only review checks is in its 10.6.

**The owner's limits stay as they were** (Q7 of the XDR profile): 256 bytes
inline for every type, 64 bytes for a fixed-length opaque, 16 levels of
nesting, in both directions. Fix round 6 had limited the 64-byte rule to
decoded types; the judgement on finding 57, below, says why that was wrong.

**`xtask`, with the code** (the change that creates `ironafs-proto`):

- `check-bans` verifies the configuration in effect for the crate, the one
  file Clippy picks, against every allocation ban of
  `crates/ironafs-xdr/clippy.toml`. Its planted cases: no file of the
  crate's own; a method ban left out; a macro ban left out (`vec!`,
  `format!`); and a `.clippy.toml` without the bans beside a complete
  `clippy.toml`, since Clippy takes the first. The XDR profile, section 2,
  asks for the four. Today it reads the lists of
  methods and types only, not that of macros, and asks a crate's file for
  the bans of rule 7 and of the deadline constructors only (`bans.rs`);
- the fuzz manifest gains a target for each decoder.

**Sweep.** Changed: C4, points 1 and 3; the XDR profile (sections 1 to 3,
4, 5.1, points 4, 5 and 8, 5.2, points 1, 5, 9 and 10, 6 to 9, 10.2, 10.6, 11, 13)
and its index row; the
test strategy (sections 1, 3 and 9; 5.3, point 2; 5.4, point 1; 5.5, point
9; 10.5; 11); the row quoted in the directory format; the memory budget
sentence and the test paths of the volume location and file service
specification; the keepalive request's budget; the DNS client's comparison;
the comments of `ironafs-xdr`.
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
- **The narrowed 64-byte rule** (fix round 6): searched for in fix round 8;
  only this record still names it.
- **Bots:** no CI job and no `xtask` command generates or checks a codec of
  `ironafs-proto`; `check-bans` is extended with the crate, as above.
- **Paraphrases:** in fix round 9, searched "generat", "emits", "emitted",
  "by hand", "handwritten" and "interface definition" in ADR 0004 with its
  parts, the coding standards, the workflow, the `wire-format` skill, the
  sources of `ironafs-xdr`, and nine specifications: XDR, test strategy,
  volume location and file service, directory format, DNS client, callback,
  wire time, keepalive and Rx. It missed what the next read found (U2).
- **Generator only, and the depth check:** in fix round 10, searched
  "generator", "generated", "emit", "does not build", "build time",
  "compile time", "nest", "deeper" and "levels" in `docs/`, but for dated
  records and research, and in `ironafs-xdr`. The search caught claims
  about generation and compile-time checks of actual nesting. It missed
  test comments covered below. Round 14 revisited the duties in 5.1 and
  5.2 that round 10 left to section 2. The IPC and event codecs, the
  generator's own tests and the panic text "nested deeper than
  xdr.depth_max" are unchanged.
- **IPC stays generated:** in fix round 11, read each added line of this
  change that names IPC, a handwritten codec or its author. C4, point 3,
  and the XDR profile, section 2, give handwriting to `ironafs-proto`
  alone, so none lets an IPC codec be written by hand (C44, point 1).
- **Read in full,** as the ADR README asks for each file that stated the
  old rule. By the seat of the read at `c6d6241a`, by its own report: part
  1 of ADR 0004; the XDR and test strategy specifications; and `lib.rs`,
  `decode.rs`, `encode.rs` and `spec.rs` of `ironafs-xdr`. It found T1's
  claim again in `decode.rs`, and five paraphrases in the XDR profile (U1
  and U2). It only searched the volume location and file service,
  directory format and DNS client specifications; the author of this
  change read these three in full in fix round 10, and found no
  paraphrase. In fix round 13, `codex:gpt-6.3-astra` read all of
  `src/limits.rs`, `tests/it/types.rs` and `src/encode/tests.rs` of
  `ironafs-xdr`. The limits already cover both directions. The test
  types' introduction now describes the handwritten fixtures, and the
  comment on `Holder` describes how its field determines secrecy. The
  comments on the size assertions and proofs allow either a generator
  or an author.

## Where this change comes from

It was one of four amendments of C4 in one bundle, which was never pushed.
The bundle did not converge: five fix rounds, and the last read still
failed it with five majors. The controller split it (workflow, §3, step 7).
Commits named below that are not on this branch are the bundle's.

`claude-code` (`claude-opus-5-6`) wrote the texts and may not review them.

| Round of the bundle | Seat | Read | Verdict on the bundle | On this part |
|---|---|---|---|---|
| 1 | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `34b7eb62` | FAIL: 1 blocker, 7 majors, 4 minors | findings 3 and 4 (majors), 10 (minor) |
| 1, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `3f45fe7c` | PASS: 0, 0, 4 | findings 13 and 14 (minors) |
| 2 | `codex`, `gpt-6.2-sol` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `9e772ada` | FAIL: 2, 6, 7 | finding 20 (major), 21 to 23 (minors) |
| 2, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `acdb1f05` | FAIL: 0, 3, 2 | finding 32 (major) |
| 3, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `307c1ca6` | FAIL: 0, 2, 2 | clean |
| 4, the whole change | `codex`, `gpt-6.3-astra` (uncalibrated on IronAFS), xhigh, codex CLI, read-only | `58997d83` | FAIL: 1, 7, 8 | accept with named changes: 46 and 47 (majors), 49 and 50 (minors) |
| 5, fixes, and the whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS) | `b49752d3` | FAIL: 0, 5, 4 | accept with named changes: 57 (major), 58 (minor) |
| After the split: fix round 6, this whole change, and its security review | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `492d95a0`, base `96f9cf8a` | (this change alone) | 57 and 58 fixed. FAIL: 0, 3, 3: accept with named changes, S1 to S6 |
| 7, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `4cb2616e`, base `96f9cf8a` | (this change alone) | S1 to S6 fixed. FAIL: 0, 2, 1: V1 to V3 |
| 8, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `af53a34f`, base `96f9cf8a` | (this change alone) | V1 to V3 fixed. FAIL: 0, 3, 2: T1 to T5 |
| 9, fixes, and this whole change | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `c6d6241a`, base `96f9cf8a` | (this change alone) | T2 to T4 fixed, T1 and T5 partly. FAIL: 0, 1, 1: U1 and U2 |
| 10, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `ebc130c3`, base `96f9cf8a` | (this change alone) | U1 and U2 fixed. PASS: 0, 0, 3, all on the pull request text, fixed there |
| 10, this whole change, joined with the amendment on the production clock | `codex`, `gpt-6.2-sol` (uncalibrated on IronAFS), xhigh, codex CLI, read-only, a new conversation | `ebc130c3`, base `96f9cf8a` | (this change alone) | FAIL: 0, 2, 3: Y1 to Y5 |
| 11, fixes | Gemini, `gemini-4-neon-high` (uncalibrated on IronAFS), a new conversation | `82f479e0`, base `96f9cf8a` | (this change alone) | PASS: 0, 0, 1: Z1 |

Counts are blockers, majors and minors. Round 2 was not on the strongest
row, which the [ADR README](../adr/README.md) asks for an amendment to an
architecture ADR; round 4 was, and the last read by `codex` was not. No
lane reported its quota headroom.

**Convergence of the bundle**, blockers and majors: Gemini 1 and 7, 0 and
0, 0 and 3, 0 and 2, 0 and 5; `codex` 2 and 6, then 1 and 7. No steady
fall, and most of round 4's findings came from earlier fixes.

**Fix rounds.** It was split off unconverged, so it keeps the bundle's
count of five.

| Fix round | Commit | Answers |
|---|---|---|
| 6 | in `fdb541e6` and `492d95a0` | 57 and 58 |
| 7 | `4cb2616e` | S1 to S6 |
| 8 | `40e42569`, `af53a34f` | the judgement on 57; V1 to V3 |
| 9 | `77a42802`, `e406776c` (rule text and comments) and the later commits (this record) | T1 to T5 |
| 10 | `8e6113f1` (specification text and comments) and the commit after it (this record) | U1 and U2 |
| 11 | `e9eaa919` (rule text, specification text and a comment) and the commit after it (this record) | Y1 to Y5 |
| 12 | `f5be65f7` (specification text) and the commit after it (this record) | Z1; not yet verified |

**Permission.** The owner approved fix rounds 3 to 10 on 2026-12-24, after
they had run: "All fix rounds so far on the client branches". No later
round has a permission that names this change. The controller decided
rounds 11 to 15 under the owner's general words of the same day, given in a
list of approvals for other changes: "if we need more then 2, you can decide
if you think a few more rounds might get us there or we need to do something
else", and, on wording: "if it's
wording and other stuff like that, you have my permission to do it".
Before that, none of rounds 3 to 9 had been put to the owner first, with
the convergence note and a recommendation, and no request is on record for
10. The controller's check of the note came late for round 3; none is
recorded before rounds 5 to 12.

**Convergence of this part**, read by read (Gemini: the bundle's five, then
`492d95a0`, `4cb2616e`, `af53a34f`, `c6d6241a`, `ebc130c3` and
`82f479e0`; `codex`: its two of the bundle, then `ebc130c3`):

| | Gemini | `codex` |
|---|---|---|
| Blockers and majors | 2, 0, 1, 0, 1, 3, 2, 3, 1, 0, 0 | 1, 2, 2 |
| Correctness or contract findings, any severity | 1, 1, 1, 0, 1, 3, 2, 4, 1, 0, 1 | 1, 2, 5 |

- **Introduced by the last fix:** the one finding at `82f479e0`; none at
  `ebc130c3`, where the five
  findings are older (their origins are below); none at `c6d6241a`, where
  both findings are what fix round 9 left of T1 and T5; parts of two of
  five at `af53a34f` (T4 and T5); one of three, and parts of the two others, at `4cb2616e`; three
  of six at `492d95a0`, one of them in part, and the narrowed 64-byte rule.
  Not recorded for the bundle's fix round 5, but 57 came from it.
- **Drift:** the three findings at `4cb2616e` were about this record and the
  three texts. Four of the five at `af53a34f` are about the rules and the
  comments again, most of them from the first text.
- **What follows:** Gemini's count has fallen to none, but that of `codex`
  has not fallen, so there is no steady fall. The workflow (§3, step 7)
  then does not let the controller recommend another fix round.

**Whole-change reads** (workflow, §3, step 8). After the split, against the
base `96f9cf8aede1902f33ba05e7954d511898602ec8`. Each head sits directly on
it, so the candidate squash tree is the head's own tree. Each seat was also
given the diffs, the earlier findings and the three texts.

- `492d95a08d160d4310211b067f4daa6856551bc1`, tree
  `73fd763165830bb1ec521930441bf89c9953eb97`. Read whole: the root
  `clippy.toml`; in `ironafs-xdr`, `clippy.toml`, `borrowed.rs`,
  `decode/ledger.rs`, `encode.rs`, `error.rs`, `lib.rs`, `limits.rs` and
  `spec.rs`; the ADR index, the reviews README and the specifications'
  index. In part: `decode.rs`; ADR 0004 and its parts 1 and 4; the coding
  standards; the callback, keepalive, local IPC, test strategy, volume
  location and file service, and XDR specifications; the workflow.
- `4cb2616e24f2ae392d0dcf570f48f4dc694a4f16`, tree
  `3d38699cc40a153cba43e6dc2e2e14b30bc4cc43`. Read whole: the design form
  and the root `clippy.toml`; in `ironafs-xdr`, `clippy.toml`,
  `decode/ledger.rs`, `lib.rs`, `limits.rs` and `spec.rs`; the ADR index,
  this record, the reviews README and the workflow. In part: `decode.rs`,
  `encode.rs`; `bans.rs` of `xtask`; ADR 0002; ADR 0004 and its part 1; two
  earlier review records; the specifications' index and the callback,
  directory format, DNS client, local IPC, test strategy, volume location
  and file service, and XDR specifications.
- `af53a34f8210fbc9ba73ea7ad2905c16602f9ce8`, tree
  `2d7cc20d649948f50b46ab091d96a9c0ea75d2c2`, read in a clone joined with
  the amendment on the production clock. The log shows the files opened,
  not whether each was read whole: in `ironafs-xdr`, `clippy.toml`,
  `borrowed.rs`, `decode.rs`, `encode.rs`, `lib.rs`, `limits.rs` and
  `spec.rs`; in `xtask`, `bans.rs`, `deps.rs`, `fuzz/manifest.rs` and the
  files of `reuse_report`; ADR 0004, its part 1 and the index; the coding
  standards, the `rust-review` skill, `fuzz/decoders.tsv`, and the seams,
  test strategy and XDR specifications.
- `c6d6241a2f70cb6c60dbfe2abe8a43c265d4a827`, tree
  `0283cd8f5e619ea7c62f97f4e33f9c7430cc778e`, read with the diffs of the
  amendment on the production clock. Read whole, by the seat's own report:
  `clippy.toml`; in `ironafs-xdr`, `clippy.toml`, `decode.rs`, `encode.rs`,
  `lib.rs`, `limits.rs` and `spec.rs`; `deps.rs` of `xtask`; part 1 of ADR
  0004, the ADR index and the docs README; the coding standards, the
  workflow, the `wire-format` skill, and the seams, test strategy and XDR
  specifications; this record, as a diff; and files that only the clock
  amendment concerns. Searched: the rest of `docs/`, the skills, `crates/`
  and `fuzz/`.
- `ebc130c300c2ac34c2d3bcc11c9a11b78789b99e`, tree
  `5e863fe64c3c0dea2a9b9e83d1d7ad62739fc60c`, read by `codex` in a clone
  joined with the amendment on the production clock, with the texts for the
  owner and the issues. The log shows the files its commands named, not
  whether each was read whole: in `ironafs-xdr`, `clippy.toml`,
  `decode.rs`, `encode.rs`, `limits.rs` and `spec.rs`; in `xtask`,
  `bans.rs`, `check.rs`, `deps.rs`, `deps/purpose.rs`, `metadata.rs`,
  `seams.rs` and `main.rs`; `lib.rs` and `clock.rs` of `ironafs-os`;
  `ironafs-time`, `ironafs-sim` and `ironafs-test-support` in part; ADR
  0004 with its parts 1 and 4, ADR 0005 and the index; the coding
  standards, the workflow, the `wire-format` skill and the CI workflow;
  both records; and the local IPC, seams, test strategy, volume location
  and file service, and XDR specifications. Its brief did not ask for a
  security review. The Gemini read of the same head was of the fixes.

The bundle, against `6f362e30` (tree `01975870`):

- `307c1ca6dbf744207e50d697e3069713d78b56d0`, tree
  `5c297ba4d6af9bb74f6e9c00d487be7f06f270a7`. Read whole: the root
  `Cargo.toml` and `clippy.toml`, `lib.rs` and `rpc.rs` of `ironafs-rx`,
  `seams/census.rs` of `xtask`, the ADR index, the bundle's record, the
  workflow, `fuzz/decoders.tsv`. In part: `ironafs-time` and `ironafs-xdr`,
  `deps.rs`, `deps/purpose.rs` and `seams.rs` of `xtask`, ADR 0004 and its
  parts 1, 3 and 4, ADR 0005, the reviews README and nine specifications.
- `58997d8390f9813b4eb1565e6a03b91507012adb`, tree
  `c40ae7f03306765fdf857fb0da32c3e597f99d9e`. The log shows the commands, not
  whether a file was read whole: files of `ironafs-os`, `ironafs-rx`,
  `ironafs-test-support`, `ironafs-time`, `ironafs-xdr` and `xtask`; ADR
  0004 with all its parts, 0005 and 0006; the coding standards, the
  workflow, the bundle's record, the reviews README and fifteen
  specifications.
- `b49752d3b62522384331f28af2b5b01984f4dbca`, tree
  `5b93c16c80a622bc1b061362edd66ef36367ba76`. Read whole: the diff and the
  texts given with it. In part: `clippy.toml`, `ironafs-rx`, `ironafs-xdr`,
  `deps.rs` and `seams.rs` of `xtask`, ADR 0004's parts 1, 3 and 4, the ADR
  index, the coding standards, the bundle's record, nine specifications and
  the workflow.

None of these reads covers both fix round 12 and the join with `ab44cd8c`.

**The judgement on 57.** The workflow sends a lone major of one seat to the
judgement seat before it is fixed. Fix round 6 fixed 57 first; the seat
ran after fix round 7.

- **Positions.** A: the finding, that the duties of 5.2, point 10, were
  asked of codecs that cannot meet them. B: the change's own text at
  `b49752d3`.
- **Seat.** `codex`, `gpt-6.3-astra` (uncalibrated on IronAFS), xhigh, codex
  CLI, read-only, 2026-12-24, on quoted passages.
- **Ruling.** A named alternative. The defect holds, as a major. The repair
  that A asked for, which fix round 6 made, went too far: a 65-byte array
  held inline meets the 256-byte limit and still breaks the 64-byte one.
  Size, opaque and depth limits hold in both directions; only the way they
  are met and enforced differs.
- **The author's check of what the seat left UNVERIFIED,** in the source of
  `ironafs-xdr`: `Encode` has no depth constant; `encode` refuses a
  secret-bearing message when it is compiled and checks nothing else there;
  `encode_into` and the writer below it check neither depth nor inline
  size; `MESSAGE` is a descriptor and holds no check; the sizing pass stops
  arrays nested past the limit, at run time only; `put_fixed_opaque` takes
  a reference to an array of the declared length, so the compiler keeps the
  length exact. The controller confirmed each of these in the source of
  `encode.rs` and `limits.rs` on 2026-12-25 (INSPECTED).
- **Applied** in fix round 8: C4, point 3; the XDR profile, section 2, 5.2,
  points 10.2 and 10.3, 10.6 and Q7; the test strategy, 5.3, point 2; the
  comments of `lib.rs` and `limits.rs`.
- **The seat was not eligible.** The seat must have written neither
  position and taken no side. `codex` had raised the related finding 46,
  and B's text at `b49752d3` held phrases of `codex`, as "Wording and
  seats" says. The controller ruled so on 2026-12-25. `glm:glm-5.3`, the
  one family that wrote neither position, took no side and is not the
  controller's, judged the point again on 2026-12-25.
- **Second judgement.** `glm:glm-5.3` (uncalibrated on IronAFS), max, read
  the two positions and the text that now stands, without names, in a clone of
  `5ee18e2f`, and checked the facts in the source of `ironafs-xdr`. **Ruling:**
  the same named alternative. The fault is a major contract fault, A's facts
  hold, and the duties split by direction: caps, the inline limit, the
  64-byte rule and the depth bound hold both ways; the ledger, the budget, the
  static proof and the depth constant only on decode. The text that stands
  follows it in every duty it assigns. Two minors rested on sections the
  seat was not shown: section 2 does give the duties by direction, and 10.6
  does assign the review of a stated `s_min`; both checked in this tree. The
  controller confirmed the deciding facts in the source, as above. The
  judgement is closed.

**Wording and seats.** The bundle's fix round 5 had taken over phrases of
`codex`, which made OpenAI an author. This change says those points in its
own words, and also those where a phrase of Gemini's had been taken over.
Compared with the reports, the lines added up to fix round 8 share no run
of ten or more words, but for words that were on the base before. The rule
text of fix round 9 was compared with the read at `af53a34f` only; three
phrases taken over in `77a42802` were reworded in `e406776c`. The text of
fix round 10 shares one such run with the read at `c6d6241a`, on the
inline size of a held type; its words stood in the XDR profile, 10.6,
before that read. The text of fix round 11 shares no run of six or more
words with the report of `codex` on `ebc130c3`. The sentence of fix round
12 shares one with the read at `82f479e0`, on the shadowing file; its words
stood in this record before that read. The authorship change in fix
round 13 is recorded below.

## Findings on this part

| # | Severity | Amendment | Finding | Kind | Disposition |
|---|---|---|---|---|---|
| 3 | major | 2 | The list of duties that fall to review was incomplete, and one item was a run-time check | contract | Fixed: the list corrected; 10.6 says what nothing checks. One part differs from the finding: the entry points do refuse a message type that is too deep or too large inline |
| 4 | major | 2 | The census is lost, caps could be tested against themselves, and three passages still covered generated tests only | missing mechanism | Fixed: one shared helper, literal caps, the passages; the lost census is stated, not replaced |
| 10 | minor | 2 | Other places still called the protocol codecs generated | consistency | The remaining test comments are covered by round 13 below |

| # | Severity | Amendment | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|---|
| 13 | minor | 2 | The XDR profile said that the entry points refuse a type too deep or too large inline; only the decode entry points do | fix round 1 | correctness | Fixed: the claim is limited to decoding, and a message that is only encoded is on the list for review |
| 14 | minor | 2 | The index named C4, point 3, for the XDR profile, whose sections 1 and 9 did not | fix round 1 | consistency | Fixed: quoted in section 1, a row in section 9 |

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
| 57 | major | 2 | The duties of 5.2, point 10, were asked of every codec, though a message that is only encoded has no depth constant and no ledger; two comments of `ironafs-xdr` said that encoding checks depth, or that the inline limit is for decoded types only | fix round 5; the comment on the entry points: pre-existing | contract | Fixed here: the duties by direction in C4 and the XDR profile, and the comments of `lib.rs`, `limits.rs` and `decode.rs`. Evidence: `encode` and `encode_into` check neither depth nor inline size at build time (`encode` does refuse a secret-bearing message); the `Encode` trait has no such constant. The part that took the 64-byte rule from encoded types is undone in fix round 8, as the judgement says |
| 58 | minor | 2 | The list of handwritten tests asked D8 only of messages that are only encoded, and the volume location and file service specification still named three test binaries | first text; pre-existing | consistency | Fixed here: D8 for every secret-bearing message; modules of the crate's one test binary (coding standards rule 20) |

The read after the split, at `492d95a0`. All fixed in fix round 7
(`4cb2616e`), and found fixed by the read there:

| # | Severity | Finding | Origin | Kind | Disposition |
|---|---|---|---|---|---|
| S1 | major | The allocation bans cover `ironafs-xdr` only, so a handwritten decoder could allocate outside the ledger, and no text said so | the first text | contract | Fixed: the crate is created with the same bans (C4, point 3; the XDR profile, section 2), and what they miss is on the review list (10.6) |
| S2 | major | The XDR profile, 10.6, said that the decode entry points refuse every type past a limit of 5.2, point 10; they check only the message type's own inline size and stated depth. Its review list, and the test strategy's, left out checks that a generator would make | the claim: fix rounds 1 and 2; the lists: the first text | correctness | Fixed: the claim corrected after reading `decode.rs`, and the missing items added. No check at build time is added |
| S3 | major | The texts for the owner and the issue left out the narrowed 64-byte rule, that the bundle was not converging, that 57 was fixed without the judgement seat, and the owed consistency pass | fix round 6 | other | Fixed in those texts: all four items named in the owner's text, the rule and the pass in the issue's. The narrowed rule itself is withdrawn in fix round 8 |
| S4 | minor | C4, point 3, asked a budget and a proof of every decoded type, not of whole messages; the term "Inline size" and Q7 of the XDR profile did not match its 5.2, point 10 | fix round 6; the term: pre-existing | consistency | Fixed: C4, point 3, asks them of "a whole message it decodes"; the XDR profile, section 1 (the quotation), its term "Inline size" and Q7 follow |
| S5 | minor | The generator's test list asked D8 of messages that are only encoded, though the handwritten list claims to be the same; the test strategy did not quote C4, point 3 | pre-existing; the first text | consistency | Fixed: D8 for every secret-bearing message; the sentence quoted, with its row in section 9 |
| S6 | minor | This record miscounted the rows of the reuse report, said that `encode` has no check at build time, and left out a changed section and the sweep's terms and actors | fix round 6 | correctness | Fixed: the duties by direction (now a pointer to the XDR profile), "Sweep" and "Consistency pass" in this record, and the sweep in the ADR's Review entry |

The read at `4cb2616e`. All fixed in fix round 8, and found fixed by the
read at `af53a34f`:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| V1 | major | The owner's text recommended confirming the fix rounds, which the workflow bars on these counts, and did not say what fix round 6 had brought in or that rounds 6 and 7 had no request and no check before them | fix round 7 | other | Fixed in that text: the facts, and the two choices without a recommendation |
| V2 | major | This record counted the compared reports wrongly, gave an incomplete convergence note, left out the pins and files of the whole-change reads, and one label "uncalibrated" | fix round 7; the older parts: the split | contract | Fixed above |
| V3 | minor | The pull request text left out the owner's decision and the edits at acceptance; the issue left out that the controller's family may not take the consistency pass; this record miscounted the sets of fixes and lacked two severities, the evidence for S3, S4 and S6, and a word on quota | fix round 7; the older parts: the split | contract | Fixed in those texts and above |

The read at `af53a34f`; answered in fix round 9. The read at `c6d6241a`
found T1 and T5 fixed in part, the others fixed:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| T1 | major | The crate comment of `ironafs-xdr` said that a decoder nested too deep does not build. The entry points check only the depth a type states, and its own inline size | pre-existing; kept by fix rounds 1 to 8 | correctness | Fixed: `lib.rs`, and the same claim in two comments of `decode.rs`, say what `profile_fit` checks |
| T2 | major | No test and no review item held a handwritten encoder to its decoder's caps where a message has both | the first text; the review item: fix round 7 | contract | Fixed: D4 on the encoder too (test strategy, 5.3, point 2), and the item in the XDR profile, 10.6 |
| T3 | major | Nothing checks that `ironafs-proto` gets the allocation bans, and this record said that nothing changes in `xtask` | fix round 7; the record: the split | contract | Fixed: `check-bans` is extended by the change that creates the crate (the XDR profile, section 2), a review item until then (10.6), and "`xtask`, with the code" above |
| T4 | minor | The XDR profile, 10.6, overstated what the sizing pass refuses and had no review item for array elements of zero width; `limits.rs` did not say heap storage | fix rounds 1 to 6; `limits.rs`: fix round 8 | correctness | Fixed in both. One part differs from the finding: an empty array counts as a level too (`Sizer::array` in `encode.rs`), so the text says "in the value it visits" |
| T5 | minor | The owner's text left out that 57 was fixed before its judgement, the controller's missing confirmation, the checks before fix rounds 3 and 5, and what fix round 7 brought in; the sweep did not say which files were read in full | fix rounds 7 and 8 | other | Fixed in that text. The sweep now says that the full read is MISSING |

The read at `c6d6241a`; answered in fix round 10, and found fixed by the
read of Gemini at `ebc130c3`:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| U1 | major | The comment of `decode`, which `decode_traced` refers to, still said that a type nested too deep does not build, as did those of `profile_fit` and `proven` | pre-existing; missed in fix round 9 | correctness | Fixed in `decode.rs`: these comments, and those of `Decode::DEPTH`, `decode_traced` and `ProfileFit`, speak of the depth a type states and of its own inline size, which is all that `profile_fit` compares |
| U2 | minor | Five sentences of the XDR profile (5.1, points 4 and 8, twice; 6, A8; 7, point 2) still took a generator for granted, and the full read of the sweep was MISSING here and in the ADR's Review entry | the first text; the sweep: fix round 9 | consistency | Fixed, with six more places in the profile (5.1, point 8, the descriptor; 5.2, points 1, 5, 9.3 and 9.5; 6, A12) and two comments of the test types. The read is under "Sweep" and in the Review entry |

The read of `codex` at `ebc130c3`; answered in fix round 11. The read of
Gemini at `82f479e0` found the answer to Y2 incomplete (Z1) and raised
nothing on the others; `codex` has not verified them:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| Y1 | major | The owner's text named only some of the duties that rest on review alone, and called a forgotten limit one of them though a D4 test can find it; the comment of `Decoder` stated as a fact that a secret-bearing message's codec copies nothing | the comment: pre-existing; the text: the split | contract | Fixed: the owner's text lists those duties, allocation and secrecy included, and the comment gives the codec's duty and says that the decoder does not check it. Evidence: `opaque_owned` and `fixed_opaque_inline` in `decode.rs` copy, and do not look at the secrecy flag |
| Y2 | major | The planned step of `check-bans` asked for a file named `clippy.toml`. Clippy takes a `.clippy.toml` first, and the check does not read macro bans | fix round 9 | contract | Fixed in the XDR profile, section 2 and 10.6, and under "`xtask`, with the code": the configuration in effect, macros included, with a planted case for each. Evidence: `key` and `CONFIG_NAMES` in `bans.rs`; `disallowed-macros` in the `clippy.toml` of `ironafs-xdr` |
| Y3 | minor | The test strategy, 10.5, step 2, promised that the failing test names the byte's offset, though a handwritten test may lack the case, and errors of a secret-bearing message carry no position | pre-existing; widened to handwritten tests by the first text | correctness | Fixed there |
| Y4 | minor | The test strategy, 5.3, point 2, and the comparison above read as if CI ran the regeneration and the census already | pre-existing; the comparison: the first text | correctness | Fixed in both. Evidence: neither `ci.yml` nor `check.rs` of `xtask` has such a step |
| Y5 | minor | The owner's text said that all AFS messages wait for a generator, and the Review entry gave Q4, which is about the IPC definitions, as evidence on the generator for `ironafs-proto` | the first text | correctness | Fixed in the owner's, issue and pull request texts, in the Review entry and in "The decision" above |

The read at `82f479e0`; answered in fix round 12, not yet verified:

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| Z1 | minor | The four planted cases for `check-bans` stood in this record only, which binds nobody who writes the crate from the XDR profile | fix round 11 | contract | Fixed: one sentence in the profile, section 2. In the same round its section 9 and the Review entry no longer read as if the bans held for `ironafs-proto` already |

The numbers and the "Amendment" column are the bundle's, continued.
Findings 3, 4, 10 and 20 to 23 come from the first texts. The commits they
name are the bundle's; their fixes are in this change, some in other
words. The other findings on all amendments (31, 35 to 38, 40, 45, 48, 55
and 56, and 4, 6 and 7 of the bundle's last read) were about the bundle's
record and its texts for the owner, which this change replaces. Of these,
38 and 4 of that read, the missing permission, are settled above.

## Review at `2471cbb9` and fix round 13

`glm:glm-5.3` (uncalibrated on IronAFS), **PASS**, 0 blockers, 0
majors, 2 minors. Base `ab44cd8c`, tree
`3ec5e6baf3734f1c9054dfd39e988c2e6388162f`. The report gives neither
effort nor quota headroom. GLM read the full diff and record, checked
the directional duties, limits, tests and allocation rules against the
specifications and code, and found no new security effect. It saw the
two context rows. It did not run the checks or reuse report, inspect
the earlier commits or the external texts, or settle the judgement on
57. Its partial reads of the event and IPC specifications leave their
notation outside this verdict. It did not verify the implementation
of the fuzz manifest check or the earlier wording comparisons.

| # | Severity | Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|---|---|
| 1 | minor | The comment on `Holder` still assumed generated code | pre-existing, missed in round 10 | consistency | Fixed in `src/encode/tests.rs`. The comment follows `SECRET = C::SECRET` |
| 2 | minor | Both full-read lists omitted three files | round 10 | contract | Fixed under "Sweep" and in the ADR Review entry after reading all three. Also removed the assumption in the introduction to `tests/it/types.rs`. No further change needed in `src/limits.rs` |

**Convergence.** This first GLM read has no blocker or major and one
contract finding. Neither minor came from round 12. Both concern the
sweep. The read notes the four planted cases in section 2 but does
not replace the outstanding verification of Z1.

The maintainer requested these fixes on 2026-12-25. No prior controller
check of the updated note or recommendation is recorded for round 13.
`codex:gpt-6.3-astra` wrote the ADR and comment edits. Its family is
now an author under workflow §2 and cannot hold a required seat.

## Review at `1a604dae` and fix round 14

Base `ab44cd8c`, tree `0b02514d1eb0be989599824452f72725db05fb44`.
`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) **FAIL**, no
blocker, two majors and one minor. `glm:glm-5.3` (uncalibrated on
IronAFS) **PASS**, one minor. GLM confirmed both fixes from round 13.
Gemini 4–10 and GLM 2–8 are comparisons below. Neither seat ran checks
or reported quota headroom. GLM ran at max effort, by the lane's run log.

The maintainer requested this round on 2026-12-25. No prior check of
the note or recommendation is recorded. Rechecked C4 point 3 against
XDR section 2 and testing 5.3 after the merge at `32c1cf05`. Since
`ab44cd8c` only the planted defect probe's status changed in the test strategy.
The codec duties by direction still agree.

| Finding | Origin | Kind | Disposition and evidence |
|---|---|---|---|
| Gemini 1, major. Decode budget for an outgoing keepalive | Pre-existing row, conflict introduced in round 5 (46) | Contract | Removed the budget from `ka.request`, retaining the four-byte cap. Keepalive 10.2 says the client only encodes it. XDR 5.2 point 5 gives it no budget and section 2 sets the descriptor's budget to zero |
| Gemini 2, major. Gaps in review of handwritten tests | Pre-existing in the first checklist, retained in round 9 | Contract | Testing 5.3 point 2 now checks D3 both ways for bidirectional messages, D10 on a largest valid input and D4 for message and field caps in each direction, as 5.2.1 requires |
| Gemini 3, minor. Eleven XDR passages assumed generation | Pre-existing, missed in round 10 | Consistency | Revised 5.1 points 5 and 8, 5.2 points 1, 5, 9 and 10, and P8 against section 2, 10.6 and the code below |
| GLM 1, minor. Incomplete proof citation | Pre-existing | Consistency | Added 5.2 point 9.5 in `tests/it/types.rs`. `proven` calls `worst_case_fits`, which requires that the reservation count times the cap can be computed without overflow |

In `decode.rs`, both array methods and `out_of_line` check the declared
minimum at compile time. In `encode.rs`, sizing checks each visited
element's charge. Review checks the declarations. `Decode` states the
heap ratio and reservation bound. The secrecy and cap rules follow
`Classified` and `Cap` in `spec.rs`. P8 checks borrowed fields of the handwritten
`Sealed` in `sealed_borrows_everything_and_shows_nothing`.

**Convergence.** Gemini went from no majors to two contract majors. Neither seat found a blocker. GLM stayed at zero majors. Both minors concern consistency. Round 13 introduced none.

## Consistency pass

Commit: MISSING, pinned after round 15 is committed, with the report run again.

`gemini:gemini-4-neon-high` and `glm:glm-5.3` (max effort, by the lane's run
log) each compared all seven
rows of `ab44cd8c..1a604dae`. The rerun of `cargo xtask reuse-report`
for `5ee18e2f..32c1cf05` differs only in the range header. All seven
files under `crates/ironafs-xdr/` match across the bases and across the
heads. Five rows are manual. Both context rows have floor 40, cap 5,
cut 0 and no candidates. Only comments changed. No definition needs a
verdict. The pin precedes the citation fix in round 14.

| Row | Gemini | GLM |
|---|---|---|
| `src/decode.rs:335`, `ProfileFit` (context) | `within_limits`, `proven`, `opaque_owned` and `fixed_opaque_inline` support the limits and borrowing caveats in XDR 10.6 and the crate docs. | `profile_fit` checks stated depth and then the type's own inline size, as the variants say. |
| `src/encode.rs` | The trait and both encode entry points support the new wording under XDR section 2. | `Encode` and `Decode` now describe protocol codecs alike. |
| `src/encode/tests.rs` | Like the neighbouring `Key` comment, `Holder` describes its actual flag, `C::SECRET`. | Inheriting the field's flag agrees with `Key` and the wrapper rule in `Encoder::put`. |
| `src/lib.rs` | The entry points and doc-tests support the directional duties and limits in XDR sections 2 and 10.6. | `decode` and `decode_traced` call `within_limits`, while `encode` and `encode_into` have no such check. |
| `src/limits.rs` | Both inline limits agree with the fixed opaque methods, neighbouring limits and Q7. | The decoder's ledger and `put_fixed_opaque` taking a reference fit the storage choices in 5.2 point 10.2. |
| `src/spec.rs:53`, `Message` (context) | The fields, `Cap` and budget uses agree with a zero budget for encode-only messages. | The encode examples use zero as XDR sections 2 and 10.6 require. |
| `tests/it/types.rs` | The handwritten fixtures, `inline_fits!` and `proven` assertions match the comments. | The macro and 17 proof assertions agree with the text except for the missing 9.5 citation (GLM 1). |

## Checks

Round 14 on macOS, 2026-12-25, worktree at `32c1cf05`. Formatting,
workspace Clippy, nextest for `ironafs-xdr` and `xtask` (1,672 passed,
one skipped), `check-length` with the comment temporarily staged,
`check-deps`, `check-seams`, `reuse lint` and `git diff --check` exited 0.
The seam census reported 231 unresolved entries. `cargo xtask
reuse-report --worktree HEAD` found only `tests/it/types.rs` (manual).
Against `5ee18e2f` all seven paths were manual. Both exited 0.

On 2026-12-25, round 13 passed `cargo fmt --all --check`, `check-length`
with the Rust edits temporarily staged, `check-deps`, `check-seams`,
all 166 tests of `ironafs-xdr` under nextest, `reuse lint` and
`git diff --check`. On the scratch commit, `cargo xtask reuse-report
--require` against `ab44cd8c` required no verdicts.

Earlier checks on macOS, 2026-12-24.

- At `fdb541e6` and again at `40e42569`: clippy for `ironafs-xdr` without a
  warning; its 166 tests and 23 doc-tests; `check-length`, `check-deps`,
  `check-seams`, `cargo fmt --all --check` and `reuse lint`. All passed.
  `check-pure` passed at `fdb541e6`.
- At `8e6113f1`: clippy, the 166 tests and 23 doc-tests, `check-length`,
  `check-deps`, `check-seams`, `cargo fmt --all --check` and `reuse lint`
  again, all passed. In Rust only comments change. The reuse report of the
  round lists two manual rows, `decode.rs` and `tests/it/types.rs`, and no
  definition.
- At `e9eaa919`: the same as at `8e6113f1`, all passed. In Rust one comment
  changes. The reuse report of the round lists one manual row, `decode.rs`,
  and no definition.
- At `f5be65f7`, which changes no Rust file: `check-length`, `check-deps`,
  `check-seams`, `cargo fmt --all --check` and `reuse lint` passed, and the
  reuse report of the round lists no row.
- At `e406776c`: all of the first item again, all passed. In Rust only
  comments change. The reuse reports of the round list three manual rows,
  `decode.rs`, `lib.rs` and `limits.rs`, and no definition.

NOT RUN: the full `cargo xtask check`.

## Check of round 14 and fix round 15

`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) **FAIL**, no blocker,
two majors, on round 14's text before its commit. Both are on this record and
came from round 14; none is on the amendment. `glm:glm-5.3` at max
(uncalibrated on IronAFS) **FAIL** on the same text, no blocker, one major,
one minor: the fixes of round 14 hold against the code and the
specifications, and both findings are on this record.

| Finding | Kind | Disposition and evidence |
|---|---|---|
| 1, major. "Still owed" had dropped the judgement on 57, the checks of Z1, Y1 to Y5, 46, 47, 49 and 50, and the reads on the strongest row | Contract | Listed again below; the seat of the judgement is ruled on above |
| GLM 1, major. The same as Gemini's first | Contract | As above |
| GLM 2, minor. The evidence for its earlier finding said that the reservation product "fits", though the code only requires that it can be computed | Correctness | Corrected in round 14's table |
| 2, major. The consistency pass was pinned before round 14's edit to `tests/it/types.rs`, and GLM's effort was given as unreported | Contract | The pin is taken out until the commit; the effort is in the run log and stated |

**Convergence.** What remains is on this record, not on the rule. One read of
the whole change closes it.

## Whole read after round 15

`gemini:gemini-4-neon-high` (uncalibrated on IronAFS) read the whole change
with its security, in a fresh session, at
`3696bd612b574cc74dfbe2d27338a22310576312` against `5ee18e2f`: PASS, no
finding. A second session at the same commit judged that the answers to Z1,
Y1 to Y5, 46, 47, 49 and 50 hold, each at its place in the tree, and had no
finding either.

## Still owed

- File the issue and obtain the owner's decision. On acceptance, update
  the ADR status and index and remove “Proposed” from the Review entry.
- The consistency pass pinned to the commit of round 15: the report run
  again, Gemini as the writer of the comparisons, GLM as the second family that
  checks each against the pinned diff, code and full report.
- A read of the whole change at the final head against its landing base, in
  a fresh session, by GLM at the strongest row, which states for Z1, Y1 to
  Y5, 46, 47, 49 and 50, whose first reader `codex` is now an author, whether
  the answer holds. Gemini has done its part (above).
- The owner sees with the request for the decision that rounds 11 to 15 rest
  on general words (Permission).
- `cargo xtask check` and hosted CI on the final head.
- With `ironafs-proto`, extend `check-bans` and its self-test and add
  the fuzz targets as specified above. Each codec waits for its captures.
