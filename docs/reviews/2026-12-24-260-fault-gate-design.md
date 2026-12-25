<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The fault gate: design

Class S. The [fault gate specification](../specs/fault-gate.md) for
[#260](https://github.com/ironafs/ironafs/issues/260). Base:
`5d946ba84227f6d962fbcec62e95ddcb3fd88b75`. There is no code in this
change. The review is not finished: see "What is still open".

## Where the text comes from

`claude-code:claude-mythos-5-2` wrote the first design.
`claude-code:claude-opus-5-6` replaced it with a smaller one, in which some
of the first text remains, and wrote the later fixes and this record.

## Seats

| Round | Revision | Seat | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `39963dd62d269fbfb315d05829e70157a2607cd2` | Design review: `gemini:gemini-4-neon-high` | FAIL 2/6/2 |
| 2, after fix round 1 | `ee37fa59e148f959e301828c0b2a07a60da478e1` | The same, in a new session | FAIL 0/3/3, "accept with named changes" |
| 3, after fix round 2 | `00d654e50a10bb82fa0c334c5dbc9c3b537359c6` | The same, in a new session | FAIL 0/3/3 |

The pin is calibrated for the design review of a class S change
([workflow](../workflow.md) §2, "Model routing"). The seat read the
repository and ran no build. Its lane reports no quota headroom.

## Round 1

The first design had a command, `check-fault`, with four Cargo runs, an
exit status 2 and a self-test of ten planted workspaces. The reviewer
recommended the option that the design had rejected: no command, a few
tests and one source rule. Fix round 1 (`54a8ac19`, `ee37fa59`) took that
option and rewrote the specification. Round 2 was asked for the state of
each finding below and gave none by number; the last column is the
author's, against the present text. Every origin is pre-existing.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| A1 | Blocker | Correctness | Honest changes pass the check and ship a fault: a guard narrowed to one system, a flag for another target, another profile, a site in the gate with no predicate, a second feature, a build script. The text claimed more than it proved | Fixed in part, stated for the rest. Refused by 5.3: the narrowed guard, the second feature, the build script. Named as not proved in 5.5: other targets, other profiles, a site with no predicate. 9 no longer claims them |
| A2 | Blocker | Contract | The design contradicts the text of #260 | The design stands. A new text for #260 is drafted and not posted |
| A3 | Major | Other | The reasons against the smaller option do not hold | Fixed: the smaller option is the design |
| A4 | Major | Correctness | The source rule can pass with no file read, and the token reader it names drops strings | Fixed in fix round 2: 5.3, point 6, and the two needs at its end (B1) |
| A5 | Major | Correctness | Cargo configuration outside the repository stays an open question, and variables are missing from the list | Fixed: the list is in 5.2, point 5. The question is closed as a stated limit, with its reason (5.5, point 2). Refuted for `RUSTUP_TOOLCHAIN`, which is kept: with it removed, `cargo` run in `/` was not the pinned version (O8, measured in fix round 3). No refutation seat has read this yet |
| A6 | Major | Consistency between parts | Exit status 2 does not fit the helpers it reuses | Moot: there is no command and no new exit status |
| A7 | Major | Correctness | One plant fails for two reasons, and a fallback shares build directories | Moot: that plant and the fallback are gone. Each build has a fresh directory |
| A8 | Major | Correctness | The JSON output is not read in full, and `cargo test` has no time limit | Fixed: 5.2, points 3 and 4 |
| A9 | Minor | Correctness | Copies of the workspace break once the driver has dependencies; Windows is claimed | Fixed: nothing copies the package (5.1, point 5), and Q1 says UNVERIFIED |
| A10 | Minor | Other | Plans, history and repetition in the text | Fixed: removed |

## Round 2

Origin is fix round 1, except B2, whose first part is A1's.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| B1 | Major | Correctness | `check-seams` drops strings, cannot tell a raw string from a plain one, and gets files but not the workspace's members, so a package with no scanned file passes | Fixed: 5.3, points 2 and 6, and the two needs at its end. Confirmed in `workspace_tokens`, `source_file`, `starts_item` and `check` of `seams.rs` |
| B2 | Major | Correctness | Two honest mistakes pass every check: a guard narrowed to one system, and an unconditional `mod entry;` with the feature moved to the guard. Macros, further submodules and build scripts are unchecked | Fixed: 5.1, points 2 and 3, fix both texts; 5.3, points 3 to 5, refuse the rest; 5.5 lists what remains. Both mistakes were reproduced (O7). The build script is refused by `check-seams`, not `check-deps`, so that one check holds the rule |
| B3 | Major | Correctness | The planted packages cannot build as described: `--locked` with no lock file, no `[workspace]` table, the third plant fails its control; build directory, workspace wrapper and typed reasons are missing | Fixed: 5.2, points 4 to 7. Measured: the plants and their controls (O3), the lock file and the `[workspace]` table (O5), the wrappers (O6). Not measured: the reasons as types, which need code, and the letter case on Windows. Not taken: a copy of `rust-toolchain.toml`, which the inherited `RUSTUP_TOOLCHAIN` makes unnecessary (O8) |
| B4 | Minor | Correctness | A developer's profile settings can fail the second plant; 5.5 says that such files can only hide a defect | Fixed: 5.2, point 7, and 5.5, point 2. The proposed repair, a Cargo home of its own, was not enough when measured: Cargo also reads `.cargo` in every directory above the one it runs in. So the planted builds also run in the root directory (O4) |
| B5 | Minor | Consistency between parts | The step's command omits `--profile ci` and names one workflow of two | Fixed: 5.2, point 3 |
| B6 | Minor | Contract | The draft text of #260 carries a line of an agent's brief, says that the driver has a dependency today, and omits one test | Fixed in the draft |

## Round 3

The seat ran no build.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| C1 | Major | Fix round 1 | Correctness | In the gate's files, `any(feature = "fault", ...)` and `cfg!(feature = "fault")` pass every check and can put fault code into a shipped build; 5.5 does not say so | Fixed: 5.3, point 2, accepts two exact attributes and refuses every other form. Both mistakes were reproduced (O7), and a package with only the two attributes built and passed its tests (O9). `all(...)`, which the finding would allow, is refused too: nothing needs it. 5.5 now names fault code under the `not` form |
| C2 | Major | Fix round 1 | Correctness | No planted test shows that the unchanged package passes, so a broken package or runner can pass for a refusal | Fixed: 5.2, point 6, has that test, and each plant changes one named file. Measured again in that form (O3) |
| C3 | Major | Fix round 2 | Correctness | 5.3 says the opposite of what a guard narrowed to one system does, and more than O7 measured | Fixed: 5.3 and O7 say only what was run. A guard narrowed to macOS was added to the measurement |
| C4 | Minor | Fix round 2 | Correctness | The inherited toolchain and the root directory are claimed beyond what was measured, and paths need not be absolute | Fixed: 5.2, points 5 and 7. `cargo test`, and a run with the variable removed, were measured (O8). Not taken: the `CARGO` variable, since `xtask` runs `cargo` by name everywhere and the kept variable selects the toolchain |
| C5 | Minor | Fix round 2 | Correctness | This record claims more than was measured in A5 and B3, and gives no revision for fix round 2 | Fixed in A5, B3 and the evidence below |
| C6 | Minor | Fix round 2 | Contract | The draft text of #260 forbids more modules than 5.3, point 4 | Fixed in the draft, with the changes of C1 and C2 |

## Evidence of the fix rounds

EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain,
by Cargo commands on throwaway packages; the specification's section 12
gives the commands and results.

- **Fix round 1** (`ee37fa59e148f959e301828c0b2a07a60da478e1`): O2 and the
  trial `ironafs-disk` of O1. Not run again.
- **Fix round 2** (`00d654e50a10bb82fa0c334c5dbc9c3b537359c6`): the rest of
  O1, and O3 to O8 as they stood there. O4, O5, O6 and, in O3, the error
  under no condition are carried forward: the later changes do not touch
  what they show.
- **Fix round 3** (the commit that adds this line): the rest of O3, O7 but
  for the compiled entry point, the runs by `cargo test` and without the
  variable in O8, and O9.

MISSING: a run of the rule of 5.3 and of the judgement of 5.2, which need
code, and any run on Linux or Windows.

## Convergence note, after round 3

- **Trend** of the one seat, blocker and major: 8, 3, 3. Open confirmed
  findings of correctness or contract at the end of round 3: six, all
  fixed in fix round 3 and not yet verified.
- **Introduced by the last fix:** four of the six of round 3 (C3 to C6),
  one of them major.
- **Kinds:** no drift: correctness and contract. The subjects narrow from
  the design to the exact form of a rule and to what a measurement shows.

## What is still open

- The verification of fix round 3 by the design's reviewer.
- The permission for fix round 3, the first past the second
  ([workflow](../workflow.md) §3, step 7), which the controller records
  here.
- The refutation seat for the refuted part of A5.
- A focused pass by a second family that wrote none of the text.
- The approval of the new text of #260 (A2).
