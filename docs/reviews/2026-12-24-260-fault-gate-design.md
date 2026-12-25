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
| A5 | Major | Correctness | Cargo configuration outside the repository stays an open question, and variables are missing from the list | Fixed: the list is in 5.2, point 5. The question is closed as a stated limit, with its reason (5.5, point 2). Refuted for `RUSTUP_TOOLCHAIN`: removing it would lose the pinned toolchain outside the checkout (O8) |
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
| B3 | Major | Correctness | The planted packages cannot build as described: `--locked` with no lock file, no `[workspace]` table, the third plant fails its control; build directory, workspace wrapper and typed reasons are missing | Fixed: 5.2, points 4 to 7. Each part was measured (O3, O5, O6). Not taken: a copy of `rust-toolchain.toml`, which the inherited `RUSTUP_TOOLCHAIN` makes unnecessary (O8) |
| B4 | Minor | Correctness | A developer's profile settings can fail the second plant; 5.5 says that such files can only hide a defect | Fixed: 5.2, point 7, and 5.5, point 2. The proposed repair, a Cargo home of its own, was not enough when measured: Cargo also reads `.cargo` in every directory above the one it runs in. So the planted builds also run in the root directory (O4) |
| B5 | Minor | Consistency between parts | The step's command omits `--profile ci` and names one workflow of two | Fixed: 5.2, point 3 |
| B6 | Minor | Contract | The draft text of #260 carries a line of an agent's brief, says that the driver has a dependency today, and omits one test | Fixed in the draft |

## Evidence of fix round 2

EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain,
on throwaway packages: O1 and O3 to O8 of the specification give the
commands and results. The trial `ironafs-disk` of O1 and O2 was run in fix
round 1 and not again. MISSING: a run of the rule of 5.3, which needs
code, and any run on Linux or Windows.

## What is still open

- The verification of fix round 2 by the design's reviewer.
- A focused pass by a second family that wrote none of the text.
- The approval of the new text of #260 (A2).

When that verification ends round 3, a convergence note follows. A third
fix round would need the owner's permission ([workflow](../workflow.md) §3,
step 7).
