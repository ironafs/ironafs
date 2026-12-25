<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The fault gate: design

Class S. The [fault gate specification](../specs/fault-gate.md) for
[#260](https://github.com/ironafs/ironafs/issues/260). Base:
`5d946ba84227f6d962fbcec62e95ddcb3fd88b75`. There is no code in this
change.

## Where the text comes from

`claude-code:claude-mythos-5-2` wrote the first design.
`claude-code:claude-opus-5-6` replaced it with a smaller one, in which some
of the first text remains, and wrote the later fixes and this record.

## Seats

| Round | Revision | Seat | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `39963dd62d269fbfb315d05829e70157a2607cd2` | Design review: `gemini:gemini-4-neon-high` | FAIL 2/6/2 |
| 2, after fix round 1 | `ee37fa59e148f959e301828c0b2a07a60da478e1` | The same, in a new session | FAIL 0/3/3, "accept with named changes" (uncalibrated on IronAFS) |
| 3, after fix round 2 | `00d654e50a10bb82fa0c334c5dbc9c3b537359c6` | The same, in a new session | FAIL 0/3/3 (uncalibrated on IronAFS) |
| 4, after fix round 3 | `f8cb9ac8c5e5ddc96d4f20545f094e864a4d063e` | The same, in a new session | FAIL 0/2/1 (uncalibrated on IronAFS) |
| 5, after fix round 4 | `34fd1e4ffec9213febea79e729470e1539890f82` | The same, in a new session | PASS 0/0/0 (uncalibrated on IronAFS) |
| 5 | the same | Second family, and refutation of A5: `codex:gpt-6.2-sol`, xhigh | FAIL 1/4/0; the refutation holds |
| 6, after fix round 5 | `72d53264352b0ef61628d2dc5d7c4de358e179f6` | The first seat, in a new session | FAIL 1/2/0 (uncalibrated on IronAFS) |
| 6 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 1/3/2 |
| 7, after fix round 6 | `a44b1e9566d4e7db0ac0e4f7c41ec399dd70e10f` | The first seat, in a new session | FAIL 0/2/1 (uncalibrated on IronAFS) |
| 7 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 0/3/0 |
| 8, after fix round 7 | `6e97901097c5abca8da0701e6d2cd87a86ad8132` | The first seat, in a new session | FAIL 0/1/0 (uncalibrated on IronAFS) |
| 8 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 0/3/0 |
| 9, after fix round 8 | `5246c1b710cf1e3b46225cc5ecb30b260602b840` | The first seat, in a new session | FAIL 0/0/2 (uncalibrated on IronAFS) |
| 9 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/1 |
| 10, after fix round 9 | `a6ab4d094fb64d0dd9900235186f027800494285` | The first seat, in a new session | PASS 0/0/0 (uncalibrated on IronAFS) |
| 10 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 1/0/1; I1 to I3 fixed |
| 11, after the wording of J2 and the join with `main` at `ab44cd8c` | `94e7647b026b1b732f0528e3e5abc8146a66c7d5` | The first seat, in a new session | FAIL 0/0/2 (uncalibrated on IronAFS) |
| 11 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 1/1/1; J2 fixed |
| 12, after fix round 10 | `80a9a8c4b06b6ead8a68e956bde0c860619a69df` | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 0/1/0; K1, K3 and K4 fixed, K2 and K5 in part |
| 13, after fix round 11 | `c3f6f68ed0d338e09ed92a1262701fedd915a04d` | The first seat, in a new session | PASS 0/0/0 (uncalibrated on IronAFS) |
| 13 | the same | The second family, `codex:gpt-6.2-sol`, xhigh | FAIL 0/0/1; K2 and L1 fixed, K5 in part |
| 13, whole change and security, in a new session | the same, base `ab44cd8c56b802df59b2e5ef066583a983d2022c` | Third family, `glm:glm-5.3`, max | PASS 0/0/3 (uncalibrated on IronAFS) |
| 14, whole change and security, in a new session | `71b964270a38ad2f9d96459ec62901674e37dbcc`, base `ab44cd8c56b802df59b2e5ef066583a983d2022c` | The first seat | FAIL 0/1/2 (uncalibrated on IronAFS) |
| 15, whole change and security, in a new session, after the join with `main` | `867850bf5544933a0f0cd93a7e3a3e54a07dde41`, base `5ee18e2f5639ee641488412b3938c17492aa3bde`, tree `5458dd73d37ddf06a46b4cd934e82aac6d244a9b` | The first seat | PASS 0/0/0 (uncalibrated on IronAFS) |

The pin is calibrated for the design review of a class S change
([workflow](../workflow.md) §2, "Model routing"), and not for the
verification of fixes, rounds 2 to 14, nor for the security reviews of rounds 14 and 15. The seat read the repository and ran
no build. Its lane reports no quota headroom.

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
| A5 | Major | Correctness | Cargo configuration outside the repository stays an open question, and variables are missing from the list | Fixed: the list is in 5.2, point 5. The question is closed as a stated limit, with its reason (5.5). Refuted for `RUSTUP_TOOLCHAIN`, which is kept: with it removed, `cargo` run in `/` was not the pinned version (O8, measured in fix round 3). The refutation seat of round 5 agrees |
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
| B3 | Major | Correctness | The planted packages cannot build as described: `--locked` with no lock file, no `[workspace]` table, the third plant fails its control; build directory, workspace wrapper and typed reasons are missing | Fixed: 5.2, points 4 to 7. Measured: the plants and their controls (O3), the lock file and the `[workspace]` table (O5), the wrappers and, since fix round 4, the build directory (O6). Not measured: the reasons as types, which need code, and the letter case on Windows. Not taken: a copy of `rust-toolchain.toml`, which the inherited `RUSTUP_TOOLCHAIN` makes unnecessary (O8) |
| B4 | Minor | Correctness | A developer's profile settings can fail the second plant; 5.5 says that such files can only hide a defect | Fixed: 5.2, point 7, and 5.5. The proposed repair, a Cargo home of its own, was not enough when measured: Cargo also reads `.cargo` in every directory above the one it runs in. So the planted builds also run in the root directory (O4) |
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

## Round 4

The seat ran no build. It gave the state of round 3's findings: C2, C3, C4
and C6 fixed, C1 and C5 in part. D2 closes the rest of C1, and D1 and D3
the rest of C5. It did not rule on the refuted part of A5, a finding of its
own family.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| D1 | Major | Fix round 2 | Correctness | O3 says that the third plant's control fails when its error has no condition. In the form of 5.1 that cannot happen: `entry.rs` is not compiled without `fault` | Fixed: confirmed by running it. In `src/gate/entry.rs` the control exits 0; at the top level of `src/gate.rs` or `src/lib.rs` it exits 101. O3 now names the files. In which file the earlier run had the error was not recorded |
| D2 | Major | Fix round 3 | Correctness | `check-seams` leaves an attribute above `#[cfg(test)]` in place, so it is read as the next item's: an unguarded module passes, and a right declaration of `entry` is refused. "Directly under" in 5.3, point 4, is unclear for a second attribute | Fixed: reproduced on that function (O10). 5.3, point 7, refuses the pair, before test code is left out, and point 4 accepts one attribute only. Not taken: the proposed change of the function. Every crate's check rests on it, and nothing in the gate needs the pair. 5.3 lists what the checker needs and the self-test's cases |
| D3 | Minor | Fix rounds 2 and 3 | Correctness | O2 ran without `--profile ci`; parts of O1, O7 and O8 were neither run again nor carried forward; `CARGO_BUILD_BUILD_DIR` is not in B3; verifications lack the calibration label | Fixed: every measurement was run again, so nothing is carried forward. O2 ran the step as written, with `--profile ci`. The build directory was measured (O6). The label is added |

## Round 5

Two seats read the same revision. The first gave D1 to D3 as fixed and had
no finding. The second family had the five below; neither ran a build. The
second is also the refutation seat for A5: it neither wrote the text nor
raised the finding. It ruled that the refutation holds, by reading, and
added that an inherited `RUSTUP_TOOLCHAIN` can itself differ from the
repository's pin, so the evidence of a run names its toolchain. The draft of
#260 now asks for that.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| E1 | Blocker | Pre-existing | Correctness | A `macro_rules! compile_error` in the library's root, for one system, takes the guard's place, and every check passes | Fixed: reproduced (O11). The guard is `::core::compile_error!` (5.1, point 3), which that macro cannot replace. `::core` itself can still be made another crate, by `extern crate` in the root or by a dependency's name: 5.3, point 5, refuses both |
| E2 | Major | Fix round 1 | Correctness | `check-seams` skips Cargo's target directory. One that lies over a module's directory hides that module from the rules | Fixed: reproduced with a rule that exists today (O12). 5.3, point 6, refuses a target directory inside the package. Not taken: the rules on the sources that the census reads by itself, a second path for the same rules |
| E3 | Major | Fix round 1 | Correctness | A request for `fault` by `xtask` compiles the fault-off test out of the workspace's run, which still passes | Fixed: reproduced (O2). The test has its own step, by package and exact name (5.2, point 3) |
| E4 | Major | Fix round 1 | Correctness | A profile override can turn debug assertions on for `ironafs-disk` alone, in a release whose binary has them off | Fixed: reproduced (O14). The condition of 5.4 names the compilation of the package, and #238 must verify it for the file shipped. 5.5 and the draft of #260 claim no more |
| E5 | Major | Fix round 1 | Correctness | A configured `build.target` sends both builds of the refusal test to another target, and the test still passes | Fixed: reproduced (O13). Both builds name the host, and the control's artifact must be in its directory (5.2, point 4) |

## Round 6

Two seats read the same revision, and neither ran a build. An earlier run
of the second family at it ended without an answer and does not count.

**The controller's ruling on the direction**, now in the specification's
section 3: the gate and its source checks guard against a mistake, an
ordinary edit or configuration that lets `fault` into a release. They do
not guard against someone who writes code or a manifest to defeat them; the
class S review of `ironafs-disk` holds that. F2 and F3 are answered by this
limit. They are not refuted: the cases work as the finding describes, as far
as reading shows. For the same reason fix round 6 takes back two refusals
that served only against evasion: `extern crate` (E1) and a macro definition
in the gate's files (B2).

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| F1 | Blocker | Both | Fix round 5 | Correctness | The rule on dependencies does not cover a package named `core`, nor clearly a library of that name | Fixed: 5.3, point 5, has one rule, by the name that Cargo exposes to Rust. Not taken: a case with the macro in the parent, since 5.3, point 3, refuses every guard but the exact one, which O11 shows holds there |
| F2 | Blocker | First | Fix round 5 | Correctness | A macro can assemble `extern crate self as core`, which the token rule does not see | Answered by the limit: nobody writes this by mistake. The token rule is dropped, since a plain `extern crate ... as core` with such a macro is no mistake either |
| F3 | Major | First | Fix round 1 | Correctness | A library root beside `benches/`, or a test module declared a second time for other builds, keeps production source from the rules | Answered by the limit: each needs several edits that serve only to hide the module |
| F4 | Major | Second | Fix round 1 | Correctness | An integration test of the same name satisfies a step of 5.2, point 3 | Fixed: both steps have `--lib`. Reproduced, and refused with it (O2) |
| F5 | Major | Both | Fix round 5 | Consistency between parts | 5.4, 5.5, 9 and the draft of #260 name different evidence for #238, and reading the binary cannot show how the package was compiled | Fixed: 5.4 alone states it, and the others point there. The second seat's doubt about compiler flags is in 5.4: the messages do not replace the check of the binary, and what they show of a flag is UNVERIFIED |
| F6 | Major | Second | Fix round 1 | Correctness | The checkout's two builds are credited with more than they show | Fixed: 4 has debug assertions in the definition, and 5.5 and 9 credit the pair with the checkout on the host, under the configuration in effect |
| F7 | Minor | Both | Fix round 5 | Consistency between parts | The page and the draft differ on where test code is left out | Fixed: points 1 to 4 leave it out, point 7 reads it, points 5 and 6 read no source. The draft says the same |
| F8 | Minor | Second | Fix round 5 | Correctness | O9 names O3's package, which by then had the new guard | Fixed in O9 and in the text before O1 |

## Round 7

Two seats read the same revision, and neither ran a build. Both accept the
limit of section 3. The second family, as the seat for F2 and F3, ruled that
the limit answers F2, and F3 in part: G2 has the rest.

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| G1 | Major | Both | Fix round 1 | Correctness | Nothing requires the library root to compile the gate. A condition for one system on the root or on `mod gate;` removes the guard elsewhere, and every check passes | Fixed: 5.1, point 1, and 5.3, point 3, refuse both conditions, and the self-test plants both |
| G2 | Major | Second | Fix round 1 | Correctness | The rules do not reach every production file: some paths are skipped, and the census reads others by itself. "Through the gate" is claimed for calls within `gate.rs` too | Fixed: 5.3, point 6, requires `src/lib.rs` and has one refusal, for a library file that the rules did not read. It replaces the two of E2 and B1. 5.1 and 9 give calls within `gate.rs` to class S review |
| G3 | Major | Both | Fix round 6 | Contract | The evidence that 5.4 names for #238 does not prove the predicates in effect | Fixed: 5.4 says what #238 must prove, and not how. The question about Cargo's messages is Q2 and blocks #238 |
| G4 | Minor | First | Fix round 6 | Contract | That the name of a package named `core` is unmeasured stands in this record only, and the self-test need not plant all three ways | Fixed: Q3, UNVERIFIED, blocks the merge of the code of #260. The self-test plants all three |

## Round 8

Two seats read the same revision, and neither ran a build. Both gave the
evidence for #238, the name `core` and the root's declaration as fixed, and
left the rules on files open. The controller ruled for a simpler rule: a
closed set of files for the gate and a reading of all of `src` by path, with
no question of what the library reaches.

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| H1 | Major | Both | Fix round 7 | Correctness | The census puts test modules and every target in one set, so 5.3 cannot take from it which files the library reaches outside test code. An ordinary `src/tests.rs` would be refused, or a skipped file pass | Fixed: that refusal is gone. The rules read every file below `src`, test files included, and the self-test accepts an ordinary test module. Not taken: a second walk that follows modules |
| H2 | Major | Second | Fix round 7 | Correctness | `mod gate;` and `mod entry;` can load `gate/mod.rs` and `gate/entry/mod.rs`, whose form no rule reads | Fixed: 5.1 names the three files, and 5.3, point 1, refuses a missing one and any other below `src/gate/` |
| H3 | Major | Second | Fix round 7 | Correctness | A child module of the gate in its own file can call an entry point past `gate::check`, and the review's part stops at `gate.rs` | Fixed: no further module is allowed (5.3, points 1 and 3). Class S review has the calls within the gate's files (5.1, 5.5, 9) |

With test code no longer left out, two attributes around `#[cfg(test)]` do
no harm. So the refusal and the table that answered D2 are gone, and O10,
which measured the reader that leaves test code out, is taken from section
12. A module for one system inside `entry`, which the first form allowed, is
now refused; a function may still have such a condition.

## Round 9

Two seats read the same revision, and neither ran a build. Both gave the
closed set of files and the reading by path as fixed (H1, H2).

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| I1 | Major | Second | Fix round 8 | Correctness | 5.3 names `include!` only. An import under another name in `src/gate/tests.rs` brings in a file that no rule reads | Fixed: 5.3, point 6, refuses the name `include` in every file, test code included, as `check-seams` does in the files it reads. The self-test plants the import |
| I2 | Major (first seat: minor) | Both | Fix round 8 | Contract | 5.1 says more than the compiler ensures, since a re-export in `gate.rs` can expose an entry point; and 5.5 still limits the review to `gate.rs` | Fixed: 5.1, point 2, says once what the compiler ensures and what class S review has. 5.5, 9 and the draft of #260 agree with it |
| I3 | Minor | Both | Fix round 8 | Consistency between parts | Section 12 gives the measured packages the form of the present 5.1, and O9's further module is now refused | Fixed: section 12 calls the layout earlier, and O9 is cited for the attributes alone |

The second family also says what the code must mind: the order of the
passes, directory entries and links, and dependency names equal to their
package's. The draft of #260 has one sentence on it.

## Round 10

Two seats read the same revision, and neither ran a build. The first passed
it. The second gave I1 to I3 as fixed and had two findings.

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| J1 | Blocker | Second | Fix round 9 | Other | Fix round 9 is past the permission that this record cited | Answered: the owner had approved round 9 before the verdict came, in words that the reviewed revision did not hold. They are below. The seat has not read them |
| J2 | Minor | Second | Pre-existing | Consistency between parts | Section 9 and the limits in the draft of #260 give class S review the gate's files only, while 5.5 also gives it fault code with no feature predicate anywhere in the package | Fixed in wording: both refer to 5.5 and the whole package. No seat has read this wording |

## Round 11

Two seats read the same revision, and neither ran a build. Both also read
the drafts of the pull request text and of #260.

| Id | Severity | Seat | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|---|
| K1 | Blocker | Second | Fix round 9 | Other | J1 again: the owner's words for fix round 9 are quoted, but the seat cannot see the original | Closed: the controller checked the original. The owner wrote "Fault gate: fix round 9 approved" in chat on 2026-12-24 |
| K2 | Major | Second | Fix round 7 | Contract | 5.4 asks for evidence about an `ironafs-disk` unit even for a binary that has none, such as today's `afs` | Fixed: 5.4 accepts either proof, that the build compiled no such unit or that every one meets the condition. The check for absent entry points stays for every binary |
| K3 | Minor | Second | Pre-existing | Other | The draft of #260 speaks of one pin of nextest, and each workflow has its own | Fixed in the draft, by the controller |
| K4 | Minor | First | Pre-existing | Consistency between parts | The pull request text names two open questions of three | Fixed in the text, by the controller |
| K5 | Minor | First | Pre-existing | Other | The pull request text gives the two checks at an earlier head, without date and system | Fixed: run again at the final head, which the text names |

## Round 12

The second family alone, with no build run. For K5 it could not see the rerun
of the two checks itself.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| L1 | Major | Fix round 10 | Contract | Cargo can reuse an `ironafs-disk` unit without compiling it, so "compiles no unit" admits a reused one with debug assertions on (the rest of K2) | Fixed: 5.4 speaks of the units in the release build graph, a reused one included. The draft of #260 says the same |

## Round 13

The first seat found nothing. The second family found L1 fixed and one minor
point: it could not see the run of `cargo xtask check-length` and
`reuse lint`. The maintainer's session had run both at this revision, and
each exited 0.

The third family read the whole change once, as the read in a fresh session
that the [workflow](../workflow.md), §3, step 8, asks for, and as the
security review. It read `seams.rs`, `rust_source.rs`, the dependency rules
and the workflows in the parts that the page relies on. It found no mistake
of those the page names that lets `fault` into a shipped build. It could not
repeat O1 to O14.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| M1 | Minor | Fix round 11 | Consistency between parts | The pull request text and this record still said that fix rounds 10 and 11 were not verified | Fixed in both |
| M2 | Minor | Pre-existing | Consistency between parts | Sections 10 and 12 of the page lack the template's subsections | Fixed: 10.1 to 10.5 and 12.1 |
| M3 | Minor | Pre-existing | Contract | O2 was seen with another nextest than the workflows pin | Fixed: S3 says so. The code of #260 runs the steps with the pinned version |

Fix round 12 changes headings and one statement of a version, and no rule.
So the whole-change read is carried forward to it.

## Round 14

The first seat read the whole change once more in a new session, with no
build run. All three findings hold.

| Id | Severity | Origin | Kind | Finding | Disposition |
|---|---|---|---|---|---|
| N1 | Major | Fix round 6 | Contract | 5.3, point 5, refuses the dependencies that Cargo names `core`, but not a plain `extern crate ... as core` in the source, which O11 shows to do the same. Behind another system's `cfg`, no build on the host shows it | Fixed: point 5 refuses `extern crate` in any file; the self-test plants it, as it plants every refusal |
| N2 | Minor | Fix round 1 | Contract | No planted case shows that a failing control is refused, so a judgement that ignores the control passes every test | Fixed: a fifth planted package, and tests on recorded messages for the other refusals |
| N3 | Minor | Fix round 8 | Correctness | The rule names a link below `src`, not `src` itself as a link | Fixed |

The text of #260 now follows this page; the owner approved it on 2026-12-25.

The first seat checked the three fixes at
`63a0a11197d54eb5c7aaa9c41608a358096bfb15`, in a new session with no build run: all
three hold. It found four minor faults in this record (FAIL 0/0/4): fix round
13 had no evidence line, three origins and the convergence note were wrong, and
the note on calibration named the wrong kind of seat. All four are corrected.

## Round 15

`main` moved to `5ee18e2f5639ee641488412b3938c17492aa3bde`, which touches none
of this change's three files. The first seat read the whole change on the
joined tree and found nothing. After it only this record changed.

## Evidence of the fix rounds

EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain,
by Cargo commands on throwaway packages; the specification's section 12
gives the commands and results.

- **Fix round 1** (`ee37fa59e148f959e301828c0b2a07a60da478e1`): O2 and the
  trial `ironafs-disk` of O1.
- **Fix round 2** (`00d654e50a10bb82fa0c334c5dbc9c3b537359c6`): the rest of
  O1, and O3 to O8 as they stood there.
- **Fix round 3** (`f8cb9ac8c5e5ddc96d4f20545f094e864a4d063e`): O3 but for
  the error under no condition, O7 but for the compiled entry point, the
  runs by `cargo test` and without the variable in O8, and O9.
- **Fix round 4** (`34fd1e4ffec9213febea79e729470e1539890f82`): all of O1
  to O9 again, on packages made anew from that text, and O10. The results that
  O1 to O9 stated before were seen again, except the sentence of D1.
- **Fix round 5** (`72d53264352b0ef61628d2dc5d7c4de358e179f6`): O2 and O3 again with the
  new guard, steps and target, and O11 to O14. O1 and O4 to O10 are carried
  forward from fix round 4, with the guard as it was written then.
- **Fix round 6** (`a44b1e9566d4e7db0ac0e4f7c41ec399dd70e10f`): O2 again, with `--lib`
  and the integration test. The rest is carried forward; O6, O10, O11, O13
  and O14 are worded more shortly.
- **Fix round 7** (`6e97901097c5abca8da0701e6d2cd87a86ad8132`): nothing was run. G1 and
  G2 were checked by reading `project_architecture` and `workspace_files` in
  `seams.rs`.
- **Fix round 8** (`5246c1b710cf1e3b46225cc5ecb30b260602b840`): nothing was run. That a
  reading by path is possible was checked by reading `files` and
  `read_with_source` in `rust_source.rs`.
- **Fix round 9** (`a6ab4d094fb64d0dd9900235186f027800494285`): nothing was run. That
  the check for `include` looks for the name was checked by reading `check`
  in `seams.rs`.
- **Fix round 10** (`80a9a8c4b06b6ead8a68e956bde0c860619a69df`): nothing was run. That
  `afs` does not depend on the package was checked in its manifest.
- **Fix round 11** (`c3f6f68ed0d338e09ed92a1262701fedd915a04d`): nothing was run.
- **Fix round 12** (`71b964270a38ad2f9d96459ec62901674e37dbcc`): nothing was run.
- **Fix round 13** (`63a0a11197d54eb5c7aaa9c41608a358096bfb15`): nothing was run, so
  not the fifth planted package either; it needs the code of #260.

EXECUTED on 2026-12-25 on Linux at `c3f6f68ed0d338e09ed92a1262701fedd915a04d`:
`cargo xtask check` passed with 2817 tests, without `reuse` and `cargo-deny`,
which are not installed there. It shows nothing about the page's own rules.

EXECUTED on 2026-12-25 on macOS Arm64 at
`867850bf5544933a0f0cd93a7e3a3e54a07dde41`: the tests of `cargo xtask check`,
2787 passed and 2 skipped. Hosted CI passed on the same commit.

MISSING: what Cargo's messages show when a compiler flag sets the predicate
(Q2); how `cargo metadata` names a dependency on a package named `core`
(Q3); a run of the rule of 5.3 in `check-seams` and of the judgement of
5.2, which need code, and any run of O1 to O14 on
Linux or Windows.

## Convergence note, after round 14

- **Trend**, blocker and major. The first seat: 8, 3, 3, 2, 0, 3, 2, 1, 0,
  0, 0, 0 in round 13 and 1 in round 14; it did not read round 12's
  revision. The second family: 5, 4, 3, 3, 2, 1, 2, 1, 0. The third family: 0. Round 14 had three
  confirmed findings of correctness or contract; fix round 13 closed them, and
  the first seat has checked that. None is open.
- **Introduced by the last fix, round 12:** none of round 14's findings.
- **Kinds:** round 14 found two gaps in the source rule (N1, N3) and one in the
  tests (N2). Fix rounds 6, 8 and 1 had made them.

## Permission for the fix rounds

Fix rounds 3 to 13 are past the second ([workflow](../workflow.md) §3, step
7). The owner, 2026-12-24, for rounds 3 to 6: "All fix rounds so far on the
client branches are approved, plus one more each for ADR 0013, callbacks,
outgoing Rx, operations and the fault gate." Then, the same day, for round 7
and, as the small one, round 8: "Callbacks, FUSE codec, fault gate and
outgoing Rx: one more round each, plus one more if small". And, the same
day, for round 9: "Fault gate: fix round 9 approved", and for round 10:
"Approved: fault gate round 10, ...". Round 11 rests on the owner's words of
2026-12-24 on rounds past the second: "if we need more then 2, you can decide
if you think a few more rounds might get us there or we need to do something
else". The controller decided for it, since it is one wording, and for rounds
12 and 13: round 13 closes three gaps with a few words each.

The wording of J2 rests on the owner's standing words of 2026-12-24: "if it's
wording and other stuff like that, you have my permission to do it".

## What is still open

- Q3, before the code of #260 merges.
- For #238: its text must take over 5.4 and Q2 (E4, F5, G3).
