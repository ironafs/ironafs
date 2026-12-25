<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The planted-defect probe, `cargo xtask plant` (#73)

Class I: test tooling, a harness that no user, admin or peer sees; the issue has the same class. Part of [#73](https://github.com/ironafs/ironafs/issues/73): the record of planted defects and the probe that applies them. The earlier draft is [#124](https://github.com/ironafs/ironafs/pull/124), which also holds the mutation testing.

- Base: `93150b39e2ae51599949e40b2acb39ce291c0f87` in rounds 1 to 14, `5d946ba84227f6d962fbcec62e95ddcb3fd88b75` in round 15, `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4` in rounds 16 and 17, and now `a01dd6f392b1269168c7cdaf2a52fde4c07a40d6`.
- Last head that a seat read: `d3569f80406dc0d446d3f844764b671f8827d583`, the join with that base, in round 18. Fix round 16 follows, to `d5b36fa1`; no seat has read it yet. After it only this record changed.

`claude-code:claude-opus-5-6` wrote the code, the tests, the changes to the documents and this record. Text by `claude-code:claude-opus-5-5` from the earlier draft remains: the seven plants of `ironafs-time`, without their `count` line, and a few field comments of `crates/xtask/src/plant/record.rs`. The idea of a record and a probe is the draft's too. The rest of the code is new. Every commit of the draft branch names only that model. `claude-code:claude-opus-5-5` also wrote the rule that the change implements, N2 of the [test strategy](../specs/testing.md). Codex and Gemini wrote no code, test or document of the change. In this record they wrote only verdict lines of the consistency pass: Codex wrote them, and Gemini checked them and corrected some. The author wrote the lines that fix rounds 12 and 13 made necessary. The lines are to be written again by reviewers. So both families may hold a required seat.

## What changes

- **`tests/planted-defects.txt`** records 19 plants, for some guards of five crates: `ironafs-time` (7), and `ironafs-xdr`, `ironafs-crypto`, `ironafs-config` and `ironafs-vfs` (3 each). An entry names the guard, the file, a text that occurs once in it, its replacement, the package and the test.
- **`cargo xtask plant`** copies the working files to a private directory below the build directory. It runs the named tests unplanted. Then it applies each plant whose test was green, alone, and runs that test. At the end it runs those green tests unplanted again. The contributor's own files are never written.
- **The verdicts.** "Caught": the test was green before and after, and with the plant nextest and the test harness both report that it failed. "Survived": it still passed. Everything else is "no result". Anything but "caught" fails the command. Nothing is printed as caught until the last unplanted run is green.
- **The exit status.** 0 if every plant was caught; 1 if one was not, or if the record is malformed or out of date; 2 if no plant got a verdict. It is also 1 if every plant was caught, but the report could not be written or the directory not removed. `Error::Unverified`, which `main` has now, carries the reasons for 2.
- **A time limit.** The probe writes nextest settings of its own over the workspace's `.config/nextest.toml` in the private copy: `retries = 0` and the limit. It stops a test after 60 seconds, so a plant that makes a test endless still ends. The tests run one at a time, since the workspace's test groups do not apply.
- **`plant --self-test`** probes a small workspace with 12 plants that end in different ways. It then checks that a stale anchor is refused, that the whole command ends with the right status in seven situations, and that the guarded file is not written. `cargo xtask check` runs it.
- **Shared helpers.** Steps that the probe needs and that other code of `xtask` had too are now one item each:
  - `fixture::replace_one`, with `replace_once` for tests. Five callers, in self-tests and tests, now also refuse a text whose occurrences overlap; no case has one.
  - `fixture::repository_file`, `repository::rust` and `refusals`.
  - `repository::with_scratch_settled` and `Error::could_not_run`: which error a run in a scratch directory returns, and what counts as "verified nothing". `check-retries` had both.
  - `fixture::xtask_command` and `fixture::expect_exit`: a self-test's run of this executable and the check of how it ended. `check-retries --self-test` had them.
  - Others that earlier rounds name, `cell::write_each`, `fuzz::git_ls_files_text`, `repository::working_paths` and `Error::Unverified` among them, came to `main` with `check-retries` and are no longer part of this change.
- **One new test in `ironafs-config`** for an untrusted main file beside a healthy directory. A plant uses it.
- **`CONTRIBUTING.md`** and 10.6 of the test strategy describe the command and what remains.

## What is left out

- **Mutation testing**, the other half of #73, and any nightly job.
- **Plants for the other guards.** The issue asks for one for every class S guard landed so far. The five crates have plants for some guards only.
- **A CI step for the self-test.** A workflow change goes separately.

10.6 of the test strategy names these as remaining under #73, which stays open.

## Limits

The module comments and the record's header state these. Codex accepted the first four as limits in review round 3.

- An entry that changes test code inside a source file is not detected. Only the path is checked. The record is reviewed text.
- A test that reads the source when it runs can fail although the file is not built.
- An ignored test of the same name in another binary of the package is not noticed.
- A test that prints the harness's failure line itself, then exits, is taken for a failed one.
- Why a test failed is not shown. A reviewer reads which assertion it is.
- A line that a test prints in the exact form of nextest's own line on a test is taken for one.

The comments also state these:

- If a file cannot be restored after a run that gave a report, only that is reported, even if the report was of a failed build.
- If the probe itself failed, a directory that could not be removed is not mentioned.

Limits stated here only:

- A guarded file that is read-only stops the command with an error that names the file.
- nextest still reads the user's own configuration file, which its help describes as preferences such as display settings. nextest 0.9.143 has an option that turns it off, but that could not be shown for the version CI pins. Codex looked for a setting that turns a verdict wrong and found none.
- The copy is not a sandbox. A build or a test in it runs with the contributor's rights.

## Left open for the maintainer

1. N2 asks for "the named assertion going red". The tool shows that the named test fails. Should N2 say "the named test fails"?
2. Should a scheduled job run all plants? They are run by hand today, and each plant adds a build.
3. Must each new guard on class S or R code bring a plant, enforced by a check? Today only N2 and `CONTRIBUTING.md` ask for it.
4. The shared helper that makes scratch directories follows a symbolic link at its parent directory. It is older than this change, and other checks use it. A later change of its own.

## Evidence

EXECUTED at `d5b36fa1`, on macOS with nextest 0.9.143: all 1498 tests of `xtask` that are not ignored passed, 1 skipped; `clippy` for `xtask` for macOS, Linux and Windows gave no warning; `cargo fmt --all --check`, `check-length`, `check-retries` and `check-deps` passed, the last two with their self-tests, and so did `reuse lint` and `cargo xtask plant --self-test`; `cargo xtask plant` caught 19 of 19.

MISSING: the full `cargo xtask check` on Linux, and `cargo xtask plant` with the nextest version CI pins, at the final head.

The runs below are of earlier heads.

EXECUTED at `b694815b`, on Linux with nextest 0.9.151, the version CI pins: the 31 tests of `plant` passed, and `clippy` for `xtask` for macOS, Linux and Windows gave no warning; `cargo xtask plant` caught 19 of 19. On macOS with nextest 0.9.143 `cargo xtask plant --self-test` passed on the same code.

EXECUTED at `829b265f`, which adds only this record, on Linux with nextest 0.9.151: the full `cargo xtask check`, exit 0, 2774 tests passed and 18 skipped. It skipped `reuse` and `cargo-deny`, which that system does not have.

EXECUTED at `537a9b6b`, on macOS with nextest 0.9.143: the 482 tests of `plant` and `cell` in `xtask` passed, `clippy` for `xtask` for macOS, Linux and Windows gave no warning, and `cargo fmt --all --check`, `check-length`, `reuse lint` and `cargo xtask plant --self-test` passed. The full check and the 19 plants were not run again at this commit.

EXECUTED before the joins with `main`, on 2026-12-24, on macOS with nextest 0.9.143, on the text of `566c035a`:

- 1372 tests of `xtask` passed; `clippy` for macOS, Linux and Windows gave no warning.
- `cargo xtask plant` caught 19 of 19; its self-test passed.
- `check-length` and `check-deps` passed, each with its self-test.
- The full `cargo xtask check`: exit 0, 2537 tests passed and 1 skipped. The same at `74077a59` and `fe97ad62`.
- `gitleaks` found nothing in the commits.

Shared helpers: the output of `check-length`, `check-fuzz-manifest`, `check-os` and `check-deps`, plain and with `--self-test`, and of the self-tests of `reuse-report` and `check-workflows`, was compared between `baf893a1` and the text of `eef063ba`. It was the same but for directory names and process ids. For the plain `check-length`, the new text was run once it was staged.

With the tests one at a time, three full runs of the 19 plants in a row took 81, 53 and 32 seconds, on a machine that others used too. With nextest's own number of threads, the next three took 31, 31 and 33. So no cost is seen beside the machine's own variation.

At `df548962`, a full run of the 19 plants took 29 seconds. On a busier machine runs took 83 and 154 seconds, the wait for the build lock included.

NOT EXECUTED: anything on Windows; a file system that keeps times to one or two seconds. nextest calls the report format experimental. The code pins format version 0.1, and a report it cannot read gives "no result".

## Seats

"Codex" is `codex:gpt-6.2-sol`, xhigh effort, through the codex CLI, read-only. Rounds 1 to 5 were one session. Round 6, the whole-change read, was a fresh one, on `codex:gpt-6.3-astra` at xhigh. That session held the later rounds too, on Astra in round 7 and on Sol from round 8 to round 10. Round 11, the second whole-change read, was a new session of each seat, Codex on Astra at xhigh. That Codex session held rounds 12 and 13 too; Neon had a new session for each. Rounds 14 to 18 were Neon alone, a new session each. "Neon" is `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository. A Claude model wrote the change, so class I needs one seat of another family. Neon holds it: it wrote none of the code, tests or documents, and its round 16 was the first read that covers the first two joins with `main` and fix rounds 12 and 13. Codex held it up to round 13. Its last verdict is for `566c035a`, before those joins and fix rounds, so it is not credited as a reviewer of the final change. Both ran above the class I pins. No seat ran cargo or nextest.

Every verdict here is uncalibrated on IronAFS: no calibration covers the Codex pins on this route, and Neon's at this effort covers code reviews of class S and R, not of class I and not fix verifications. The briefs and answers of the runs give no quota headroom.

| Round | Date | Seat | Commit | Verdict (blocker/major/minor) |
|---|---|---|---|---|
| 1, code review | 2026-12-24 | Codex | `225bd2ae` | FAIL 3/4/3; uncalibrated on IronAFS |
| 1, code review | 2026-12-24 | Neon | `225bd2ae` | FAIL 0/6/3; uncalibrated on IronAFS |
| 2, fix round 1 verified | 2026-12-24 | Codex | `dc4bd2b3` | FAIL 3/3/2; uncalibrated on IronAFS |
| 2, fix round 1 verified | 2026-12-24 | Neon | `dc4bd2b3` | FAIL 1/4/2; uncalibrated on IronAFS |
| 3, fix round 2 verified | 2026-12-24 | Codex | `df548962` | FAIL 1/1/3; uncalibrated on IronAFS |
| 3, fix round 2 verified | 2026-12-24 | Neon | `df548962` | PASS 0/0/1; uncalibrated on IronAFS |
| 4, fix round 3 verified | 2026-12-24 | Codex | `c2b69776` | FAIL 1/0/0; uncalibrated on IronAFS |
| 4, fix round 3 verified | 2026-12-24 | Neon | `c2b69776` | PASS 0/0/0; uncalibrated on IronAFS |
| 5, fix round 4 verified | 2026-12-24 | Codex | `0866a971` | PASS 0/0/1; uncalibrated on IronAFS |
| 5, fix round 4 verified | 2026-12-24 | Neon | `0866a971` | PASS 0/0/0; uncalibrated on IronAFS |
| 6, whole-change read | 2026-12-24 | Codex, on Astra | `4ea1a293` | FAIL 0/3/2; uncalibrated on IronAFS |
| 7, fix round 6 verified | 2026-12-24 | Codex, on Astra | `0fcc9a86` | FAIL 0/1/3; uncalibrated on IronAFS |
| 7, fix round 6 verified | 2026-12-24 | Neon | `0fcc9a86` | PASS 0/0/1; uncalibrated on IronAFS |
| 8, fix round 7 verified | 2026-12-24 | Codex | `45e0404e` | FAIL 0/2/1; uncalibrated on IronAFS |
| 8, fix round 7 verified | 2026-12-24 | Neon | `45e0404e` | PASS 0/0/1; uncalibrated on IronAFS |
| 9, fix round 8 verified | 2026-12-24 | Codex | `baf893a1` | FAIL 0/2/1; uncalibrated on IronAFS |
| 9, fix round 8 verified | 2026-12-24 | Neon | `baf893a1` | PASS 0/0/0; uncalibrated on IronAFS |
| 10, fix round 9 verified | 2026-12-24 | Codex | `eef063ba` | FAIL 0/2/3; uncalibrated on IronAFS |
| 10, fix round 9 verified | 2026-12-24 | Neon | `eef063ba` | PASS 0/0/1; uncalibrated on IronAFS |
| 11, whole-change read | 2026-12-24 | Codex, on Astra | `74077a59` | FAIL 0/2/1; uncalibrated on IronAFS |
| 11, whole-change read | 2026-12-24 | Neon | `74077a59` | PASS 0/0/0; uncalibrated on IronAFS |
| 12, fix round 11 and the whole change | 2026-12-24 | Codex, on Astra | `fe97ad62` | PASS 0/0/0; uncalibrated on IronAFS |
| 12, fix round 11 and the whole change | 2026-12-24 | Neon | `fe97ad62` | PASS 0/0/0; uncalibrated on IronAFS |
| 13, a fixture line moved | 2026-12-24 | Codex, on Astra | `566c035a` | PASS 0/0/0; uncalibrated on IronAFS |
| 13, a fixture line moved | 2026-12-24 | Neon | `566c035a` | PASS 0/0/0; uncalibrated on IronAFS |
| 14, whole-change read | 2026-12-24 | Neon | `427e77a9` | FAIL 0/2/5; uncalibrated on IronAFS |
| 15, fix round 12 and the whole change | 2026-12-24 | Neon | `eb37d975` | FAIL 0/1/4; uncalibrated on IronAFS |
| 16, fix round 13 and the whole change | 2026-12-24 | Neon | `0409b128` | PASS 0/0/2; uncalibrated on IronAFS |
| 17, fix round 14 verified | 2026-12-24 | Neon | `8ed60de0` | PASS 0/0/5; uncalibrated on IronAFS |
| 18, whole change after the join | 2026-12-24 | Neon | `d3569f80` | FAIL 2/2/0; uncalibrated on IronAFS |

The seats of the consistency pass are in its section.

### Findings of round 1

All were in the first commit, `225bd2ae`: `origin: pre-existing`. Where both seats raised a point it is listed once. All were fixed in fix round 1 except where the line says otherwise.

| # | Seat, severity | Finding | Kind | Result |
|---|---|---|---|---|
| 1 | Codex blocker | The runs built different packages, so features could differ. A plant in a file that was not built could count as caught | correctness | Every run builds the same packages; only the test filter narrows |
| 2 | Codex blocker, Neon major | A panic that the test caught, followed by an ordinary exit, counted as the failure | correctness | Fixed in part; closed in fix round 2 (below) |
| 3 | Codex blocker, Neon major | An entry could change a manifest, a configuration file or its own test. The package name was not checked enough | correctness | The file must be Rust source below a crate's `src` and outside test paths. Package and test names are checked apart. No sandbox: the record is reviewed text |
| 4 | Codex major | "Caught" was printed before the last unplanted run was green | contract | Verdicts are held until that run passes |
| 5 | Codex major, Neon major | Inherited settings could change the verdict or put build output in the contributor's build directory | correctness | The command uses the shared helpers for the build directory, wrappers and terminal, and clears or sets the variables known to matter |
| 6 | Codex major, Neon major | The record was read through a symbolic link | correctness | It must be a regular file of the repository. The scratch directory's half is open question 4 |
| 7 | Codex major | A test name can exist in two binaries of a package | correctness | Refused with a message. A plant needs a name that is unique in its package; no binary field was added |
| 8 | Neon major | "Was rebuilt" was read from a line of cargo's output, which does not show that the planted file was built | correctness | That check is gone. With the same build in every run, an unbuilt file leaves the test green and is reported as "survived" |
| 9 | Neon major | The self-test expected forward slashes and would fail on Windows | correctness | Fixed; the place of a panic is no longer read at all since fix round 2 |
| 10 | Codex minor, Neon minor | The self-test's files were not staged, so a user's ignore rule could hide one. The compiler flags and the report version were not pinned | correctness | Staged and pinned |
| 11 | Codex minor | Overlapping occurrences of an anchor were counted once | correctness | Counted at every position |
| 12 | Codex minor | The test for the untrusted main file also supplied a directory failure | missing mechanism (a test) | A new test with a healthy directory; the plant names it |
| 13 | Neon minor | The self-test is not a CI step | missing mechanism | Deferred; 10.6 of the test strategy names it under #73 |
| 14 | Neon minor | The last run's exit status and extra report lines were not checked; a comment on test names was called wrong | correctness | The first two fixed; the third refuted (below) |

Codex traced all 19 plants to the assertions they turn red, and found the listing of working files unchanged for `reuse-report`, both by reading.

### Findings of round 2

- **Blocker, both seats; pre-existing; correctness. A stale build.** Cargo rebuilds a file only if it is newer than the last build. Where file times are kept to the second, a plant could inherit the build of the plant before it. Fixed in three steps: fix round 2 dated each written text two seconds ahead, fix round 3 a day ahead, fix round 4 on 1 January 2100.
- **Blocker of Codex, two majors of Neon, and a major of Codex; introduced by fix round 1; correctness. How the test failed.** The tool read the harness's text to tell a panic from another failure. Some returned failures still counted as panics, and a real panic whose message begins with `Error: ` was refused. Fix round 2 removed that judgement: the tool no longer says how a test failed.
- **Blocker of Codex; pre-existing; correctness.** A test that reads the source when it runs fails although the file is not built. Closed as a stated limit.
- **Two majors of Codex; pre-existing; correctness.** Test code inside a source file can be an anchor, and an ignored twin of the test is not seen. Closed as stated limits.
- **Major of Neon, minor of Codex; introduced by fix round 1; correctness.** nextest's variables were matched in upper case only; Windows reads them in any case. Fixed in fix round 2.
- **Major of Neon; pre-existing; correctness.** Paths on Windows. Refuted (below).
- **Minor, both seats; introduced by fix round 1; missing mechanism (tests).** Some fixes had no test that fails without them. Fixed in fix round 2.
- **Minor of Neon, also in Codex's table; contract.** Comments and the record's header claimed more than the code does. Fixed in fix round 2.

The controller ruled on the three limits, with the reason that the record is reviewed text and that a fix adds no mechanism. Codex, whose findings they were, accepted all three in round 3.

### Findings of rounds 3 and 4

1. **Blocker of Codex, round 3; correctness.** A clock set back between two runs defeats the two seconds of fix round 2. Fix round 3 dated the texts a day ahead. **Round 4:** a clock set back by more than a day defeats that too, so the finding stayed open, as its one blocker. Fix round 4 uses a fixed date, 1 January 2100, that does not depend on the clock. Codex called it settled in round 5.
2. **Major of Codex, round 3; introduced by fix round 1; correctness.** A profile's `run-extra-args` can split the harness's line, and the message then named an early exit as the cause. The verdict stays "no result", which claims nothing. The message no longer names one cause, and the module comment named the case. Codex called it settled. Since fix round 11 no profile of the workspace applies.
3. **Minor of Codex, round 3; pre-existing; correctness.** A read-only guarded file cannot be planted. Not changed: the command stops with an error that names the file. Codex accepted the limit.
4. **Minor of both seats, round 3; introduced by fix round 2; missing mechanism (a test).** The test of the dates could pass with an offset of one second. Fixed in fix round 3: the scripted build is dated ahead, as after a clock set back. Codex called it settled.
5. **Minor of Codex, round 3; pre-existing; contract.** `CONTRIBUTING.md` promised one build per defect. Reworded in fix round 3. Codex called it settled.

### Findings of rounds 5 to 11

One line each: round, seat and severity; origin; kind; what was done. All are fixed unless the line says otherwise.

1. **5, Codex minor; introduced by fix round 4; correctness.** The test of the dates would fail on a machine set to 2095. The scripted build has a fixed date (fix round 5).
2. **6, Codex major; pre-existing; contract.** A probe that verified nothing ended with status 1, not 2 as section 7 of the test strategy asks. `Error::Unverified` (fix round 6).
3. **6, Codex major; pre-existing; correctness.** Only the workspace's nextest file ended an endless test. The probe's own profile (fix round 6).
4. **6, Codex major; pre-existing; missing mechanism (a test).** No test needed the check that the last run reports every named test. A test with two plants (fix round 6).
5. **6, Codex minor; pre-existing; missing mechanism (a test).** `--retries 0` was not asserted. Asserted (fix round 6).
6. **6, Codex minor; pre-existing; contract.** The module text named only a part of what a killed run leaves behind. Reworded (fix round 6).
7. **7, Codex major; introduced by fix round 6; correctness.** A report not written, or a directory not removed, after a finished probe counted as "verified nothing". Status 1 (fix round 7).
8. **7, Codex minor; introduced by fix round 6; correctness.** A record that is not UTF-8 gave 2. It is a malformed record, status 1 (fix round 7).
9. **7, Codex minor; introduced by fix round 6; correctness.** A test depended on the user's git excludes. Fixed in part in fix round 7, closed in fix round 8.
10. **7, Codex minor; introduced by fix round 6; contract.** The module text said that no later run clears a directory left behind. Reworded (fix round 7).
11. **7, Neon minor; pre-existing; missing mechanism (a test).** `--no-fail-fast` and `--locked` were not asserted. Asserted (fix round 7).
12. **8, Codex major, Neon minor; introduced by fix round 6, left in part by fix round 7; correctness.** A failed removal hid the probe's own error and its status 2. The run's own error comes first (fix round 8).
13. **8, Codex major; introduced by fix round 7; contract.** `--self-test` outside a checkout gave git's own status. It gives 2 (fix round 8).
14. **8, Codex minor; the rest of point 9; correctness.** Excludes set for one command still reached the test (fix round 8).
15. **9, Codex major; pre-existing; missing mechanism (a test).** No test reached the stop after a file that cannot be restored. A test (fix round 9).
16. **9, Codex major; introduced by fix round 8; correctness.** In the self-test, a guarded file that was gone at the end gave 2. It is a failed case, status 1 (fix round 9).
17. **9, Codex minor; pre-existing; contract.** A failed build is not named if the file cannot be restored either. Not changed: a stated limit.
18. **10, Codex major; introduced by fix round 9; correctness.** Every read error at that last look counted as a failed case. Only a file that is gone or changed does; any other error gives 2 (fix round 10).
19. **10, Codex major; introduced by fix round 9; missing mechanism (a test).** Point 16 had no tracked test. A test of the function that looks (fix round 10).
20. **10, minor of both seats; introduced by fix round 9; correctness.** `replace_one` could take an empty text for one that occurs once. It refuses it; no caller passes one (fix round 10).
21. **10, Codex minor; introduced by fix round 9; contract.** The comment on point 17 also covered a runner that gave no report. Reworded (fix round 10).
22. **10, Codex minor; pre-existing; contract.** `CONTRIBUTING.md` and the header of the plants' record still read as if every defect were applied. Reworded (fix round 10).
23. **11, Codex major; pre-existing; correctness.** An override in the workspace's nextest file could have the harness leave out a planted test, which nextest then reports as passed, so the plant would be called survived. The probe's settings file takes the place of the workspace's (fix round 11).
24. **11, Codex major; pre-existing, and a stated limit since fix round 6; correctness.** An override there could lift the time limit, so an endless test would not end. The same change (fix round 11).
25. **11, Codex minor; introduced by fix round 8; missing mechanism (a test).** The test of a failed runner would pass if the file were not restored after it. It now has a case that looks at the file (fix round 11).

The maintainer's session checked points 23 to 25 against the code. All three were true. Points 23 and 24 could not make a plant count as caught, and the repository has no such override.

While fixing point 12 the author found two more errors that hid another one, and fixed both in fix round 8: a report that cannot be written hid the plants not caught, and a file that cannot be restored hid the failed runner before it.

### Refuted

- **The comment on test names** (Neon, round 1). Neon said that nextest names a library's test without the binary. The comment is right: nextest 0.9.143 prints `a::a$tests::x` for such a test.
- **Verbatim Windows paths** (Neon, round 2). Neon said that joining a path with `/` onto a path that starts with `\\?\` gives one that Windows refuses. The standard library of the pinned Rust 1.100 takes the joined path apart and writes it again with `\`. Codex confirmed it from the library's source. Not run on Windows.

### Fix rounds

- **Fix round 1**, `dc4bd2b3`: the findings of round 1. EXECUTED: 1503 tests of `xtask` and `ironafs-config`, the self-test, `clippy` on three systems; 19 of 19 plants caught. Twenty-one faults put into the new code through the tool and one by hand were each caught; most of them put the old behaviour back.
- **Fix round 2**, `df548962`: the findings of round 2. EXECUTED: 1358 tests of `xtask`, the self-test, `clippy` on three systems; 19 of 19 plants caught. Eight runs, each with one fault put in by hand, each turned the expected test or self-test case red. Among them: no date set ahead, the record read through a link, the variables matched by case, the harness's line not required, and packages taken from each run's own tests. Two trial runs of the self-test showed what cargo compares: a source dated as the crate's oldest build was not built again, and one dated a nanosecond after the newest was.
- **Fix round 3**, `c2b69776`: the findings of round 3. EXECUTED: 1358 tests of `xtask`, `clippy` on three systems. With an offset of two seconds put back, `probe_dates_each_written_text_past_every_earlier_build` failed, and passed with the fix.
- **Fix round 4**, `0866a971`: every written text is dated 1 January 2100, and the same test dates the scripted build ten years ahead. EXECUTED: 1358 tests of `xtask`, `clippy` on three systems, the self-test; 19 of 19 plants caught. No run of the test against the date of fix round 3 is on file.
- **Fix round 5**, `078fe2f6` and `4ea1a293`: a comment wrapped, and point 1 above. EXECUTED: all tests of `xtask`, `clippy` on three systems, the self-test; 19 of 19 plants caught.
- **Fix round 6**, `0fcc9a86`: points 2 to 6; also, a test report that is not UTF-8 now gives no result. EXECUTED: 1363 tests of `xtask`. Of twelve faults put in by hand, eleven turned a test or a self-test case red. The twelfth, a plain name for the profile, changes nothing that a test could see; a comment that claimed otherwise was corrected.
- **Fix round 7**, `45e0404e`: points 7 to 11. EXECUTED: 1365 tests of `xtask`. The removal that fails was shown by hand only.
- **Fix round 8**, `baf893a1`: points 12 to 14 and the two that the author found. EXECUTED: 1368 tests of `xtask`.
- **Fix round 9**, `eef063ba`: points 15 and 16, the limit of point 17, and the findings of the consistency pass. EXECUTED: 1370 tests of `xtask`. The first version of the test for point 15 passed on wrong code; it was changed until it failed. Point 16 was shown by a fault put in by hand.
- **Fix round 10**, `2a1b2b30` and `74077a59`: points 18 to 22. EXECUTED: 1372 tests of `xtask`. The new tests failed when a missing file was taken for a read error, when every read error was taken for a missing file, when any text was taken as equal, when an empty text was allowed and when overlaps were not counted.
- **Fix round 11**, `fe97ad62`: points 23 to 25. EXECUTED: 1372 tests of `xtask`. First, by hand, on a scratch crate whose nextest file has both overrides: with the option used before, the left-out test passed and the slow one only brought warnings; with `--config-file` the first ran and failed and the second was stopped, and a workspace file that is not TOML was not noticed. The self-test's workspace now has such a file. With the old option put back it failed at the left-out test, and, with that override taken out, at the endless one.
- **One commit more**, `566c035a`, answers a finding of the consistency pass: the self-test's nextest file is written by the fixture's own `root_file`. Tests only. EXECUTED: 1372 tests of `xtask`; with the option used before `fe97ad62` put back, the self-test failed at the left-out test.
- **Fix round 12**, `a4638dd8`, after the join `dc3f2496` with `main` at `5d946ba8`: the seven findings of round 14. Each was checked at the source first.
  1. **Major; pre-existing; correctness.** An entry could name `Tests.rs`, which a file system that ignores case takes for `tests.rs`. The two names are now compared without regard to case. A guarded file named in another case, such as `Instant.rs`, is not refused where the file system ignores case. There the probe plants the right file, and `every_recorded_plant_applies_to_the_repository` fails for the entry on Linux, where CI runs the tests.
  2. **Major; pre-existing; other (a conflict with `main`).** The usage line. Resolved in the join: `plant` stands before the cell commands, so `usage_names_the_cell_command` holds.
  3. **Minor; pre-existing; consistency between parts.** `probe` had its own copy of `files::read_if_exists`, which came with `main`. It calls it now.
  4. **Minor; pre-existing; consistency between parts.** `cell::Failure` wrote the list of its `Definition` arm by hand. It calls `write_each` now. Refuted for the `Install` arm, which shows at most 20 entries, escapes each and counts the rest.
  5. **Minor; pre-existing; consistency between parts.** Two tests of the arguments had the loop of `parses`, which came with `main`. They call it now.
  6. **Minor; pre-existing; other (this record).** A verdict line named a test by its former name. Corrected.
  7. **Minor; pre-existing; correctness.** A test that exited was called red before the plant if a test of the same name in another package had failed in the same run. The harness's line now counts only below nextest's own line for the test and its package. The report's `stdout` field, which the finding proposed, does not serve: nextest 0.9.143 leaves the harness's usual line out of it.

  EXECUTED on macOS with nextest 0.9.143: the 499 tests of `plant`, `args` and `cell` in `xtask`; `clippy` for `xtask` on three systems; the self-test; 19 of 19 plants caught. With the names compared exactly, `guarded_source_is_a_crate_s_rust_source_without_its_tests` failed. With the harness's line taken from anywhere in the output, `outcome_of_a_failure_the_harness_did_not_report_is_unproven` failed with `Failed` in place of no result. The shape of nextest's lines was read from a run of a scratch workspace with a test of the same name in two packages, one exiting and one failing. Points 3 to 5 change no behaviour and rest on the existing tests; the `Definition` text itself has none and was compared by reading.
- **Fix round 13**, `7289c8f9`: the five findings of round 15. Each was checked at the source first.
  1. **Major; refuted.** Neon said that colour forced by the caller, such as `FORCE_COLOR=1`, puts escape sequences into nextest's lines, so that every failure gives no result, and asked for `--color never`. nextest takes that option from `CARGO_TERM_COLOR` too, as its help says. `command` sets that variable to `never` through `plain_terminal`, and `command_fixes_everything_but_the_filter` checks it. EXECUTED on macOS with nextest 0.9.143, on a scratch workspace: with `FORCE_COLOR=1` and the variable unset, the lines were coloured. With the variable at `never` no escape sequence was printed, with `CLICOLOR_FORCE=1` added too, and the option made no difference. On Linux with nextest 0.9.151 the self-test passed with both set. Nothing was changed.
  2. **Minor; introduced by fix round 12; correctness.** A line that a test printed, such as `INFO [12] bar baz`, could pass for nextest's own and turn a caught plant into no result. `ended_test` now wants a status in nextest's letters, a time in seconds, and only the binary and the test after the count. Only a line on a failure starts the part that counts.
  3. **Minor; introduced by fix round 12; missing mechanism (a test).** No test failed if the harness's line counted without a line of nextest's above it, or if the status could hold small letters. Both have a case now, as has each condition of point 2.
  4. **Minor; introduced by fix round 12; other (this record).** The convergence note did not count round 14 and fix round 12, and two of its statements were no longer true. Corrected.
  5. **Minor; introduced by fix round 12; other (this record).** Base, head, seats and whole-change reads stood as before the join. Corrected. The reuse report of fix round 12 had been run but not recorded; the consistency pass has it now.

  EXECUTED on Linux with nextest 0.9.151: the 31 tests of `plant` passed. Each condition was then taken out alone. `outcome_of_a_failure_the_harness_did_not_report_is_unproven` failed when the harness's line counted from the start, and when a line on any status started the part that counts. `outcome_is_what_the_report_and_the_harness_agree_on` failed when the status could be in any letters, when the time needed no `s`, when it did not have to be a number, and when more words could follow.
- **Fix round 14**, `537a9b6b` and this record: the two findings of round 16, and one that Neon made while writing verdict lines at `0409b128`. Each was checked at the source first.
  1. **Minor; introduced by the joins and fix rounds 12 and 13; other (this record and the pull request text).** Codex was to be credited as a reviewer, and named here as the holder of the class I seat, although its last verdict is for `566c035a`. The credit is taken out and "Seats" corrected.
  2. **Minor; introduced by the join `dc3f2496`; consistency between parts.** `planted` in the tests of the cell definition had its own copy of the replacement of a text that occurs once. It calls `fixture::replace_one` now, and so also refuses occurrences that overlap.
  3. **Minor, from the writer of verdict lines; pre-existing; correctness (a test helper).** `Run::ended` put the package `a` into every event of the scripted report, whatever the plant's package was. It names the plant's package now, and `probe_plants_each_defect_alone_between_two_green_runs` has a plant of a package `b`.

  EXECUTED: the checks at `537a9b6b` under "Evidence". With the fixed name put back, that test failed with "no result: the tests were not green after the plants were taken out". Point 2 rests on the existing tests of `replace_one` and of the cell definition. `cargo xtask reuse-report --worktree HEAD` before the commit: four changed definitions, none added. The highest score is 83, for `planted` in `os/tests.rs`, which stays apart: it replaces the first of several occurrences.

  A later commit, `8ed60de0`, makes `recorded_code` in `os/binding/tests.rs` and `classify` in `wipe/options.rs` call the shared helpers. Round 17 verified both commits.
- **Fix round 15**, `9a1d7f1d` and `4027014b`: the five minors of round 17.
  1. **Minor; introduced by fix round 14; consistency between parts.** `replace_once` of the inventory tests did not call `fixture::replace_one`. The reason given for leaving it did not hold. It and `planted` of the cell tests are now one helper, `fixture::replace_once`, which also refuses a plant that changes nothing.
  2. **Minor; other (visibility).** `repository::root` could be called from other files with no caller there. Nothing was changed: with the join, `check-retries` and the pre-push hook call it.
  3. **Three minors; other (texts).** The pull request text and this record named the wrong last code commit, and the text left out two causes of a failing status. Corrected, here in fix round 16.
- **The join `d3569f80`** with `main` at `a01dd6f3`, which brought `check-retries` and the pre-push secret scan.
- **Fix round 16**, `bb6ce7fe`, `c2d2ac6d` and `d5b36fa1`, with this record: the four findings of round 18, and those of the writers of verdict lines at the same head. Each was checked at the source first.
  1. **Blocker, also from a writer of verdict lines; introduced by the join; other (a conflict with `main`).** `check-retries` refuses the option that names another nextest configuration anywhere in the xtask package, and `plant` used it. That check is unchanged. The probe now writes its settings over `.config/nextest.toml` in its private copy, after the working files are copied, so nextest finds them without an option.
  2. **Major, also from a writer; pre-existing; correctness.** The probe's settings had no `retries = 0` and relied on the command line. They have it now, beside `--retries 0`.
  3. **Blocker; introduced by the join; other (this record).** Base, head, scope and the consistency pass stood as before the join. The head part is corrected. The verdict lines are not: reviewers write them again.
  4. **Major, also from two writers; introduced by the join; consistency between parts.** `settle` and `could_not_run`, the wrapper around them and their tests existed in `plant` and in `check-retries`. Now there is one `repository::with_scratch_settled` and one `Error::could_not_run`, each with one test. `found` in the tests of `check-retries` calls `refusals`.
  5. **Minor, from a writer; introduced by the join; consistency between parts.** The self-tests of `plant` and `check-retries` ran this executable and judged its end by the same steps. Both use `fixture::xtask_command` and `fixture::expect_exit` now. One part is refuted: the record that `plant`'s two cases outside a repository write is not needless. With it there, a missing record cannot be what fails.
  6. **Major; other (the pull request text).** Sentences that were no longer true. Rewritten.
  7. **Found by the author; introduced by the join; consistency between parts.** `refusal` in the tests of the pre-push hook read the violations by hand. It calls `refusals` now, and still fails if there are none.

  EXECUTED: the checks at `d5b36fa1` under "Evidence". Each fault put in by hand turned its test red: the removal's error put first, `settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory`; a check's violations taken for a failure to run, `could_not_run_keeps_what_a_check_found_and_wraps_the_rest`; no `retries = 0`, `write_config_replaces_the_settings_of_the_workspace`; the settings written beside the copy and not into it, the self-test's first case, which then survived.

  The reuse report `a01dd6f3..d5b36fa1` was read for each pair at 80 or more. Pairs that stay repeat a name or a signature, not the steps, or are a test of each command's own self-test. `exit_status` of the two self-tests differ in what they prepare: one writes a record and may close the reader or replace nextest, the other changes one file.

  MISSING: a verification of this round.

In fix rounds 6 to 11 the new tests were run on code with their guard broken. Each of these rounds also ran `clippy` on three systems, the self-test and all 19 plants; 19 were caught each time.

The owner allowed fix rounds past the second on 2026-12-24: "you can run fixes more then twice, you can do it as many times as you think it's needed, or if you think there is a better way, you can also do that". The maintainer's session read these words as covering this change. Fix rounds 3 to 11, and `566c035a`, rest on them. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 124 is the pull request of the earlier draft of this change.

Fix round 12 rests on the owner's standing permission for small fix rounds, of 2026-12-24: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones...". Fix rounds 13 and 14 rest on the same words. MISSING: the permission that fix rounds 15 and 16 rest on.

**Convergence note.** There were eighteen review rounds and sixteen fix rounds, and one commit from the consistency pass. The workflow expects two fix rounds. These things made them so many:

- Rounds 1 to 4 dealt with what counts as caught. The first design was wrong there, and the last blocker, about file times, took three attempts.
- The first whole-change read, round 6, found three majors that the earlier rounds had not, the exit status among them.
- The fix rounds after it made new points themselves. Of the seven majors of rounds 7 to 10, six came from an earlier fix round, and one was an old gap in the tests.
- The second whole-change read, round 11, found two majors with one cause that was there from the start: the probe took over the workspace's nextest settings. Earlier rounds had met parts of it and answered with a message, a profile and a stated limit. Fix round 11 removes the cause.
- The fresh read of round 14 found an old gap that no earlier round had seen, a test file named in another letter case, and copies and a conflict that came with `main`. The rule on nextest's own line, new in fix round 12, made two of the five points of round 15. Two more were about this record, and one was refuted.
- Round 16 passed with two minors: a copy that came with `main`, and the credit of a seat. The code of fix round 13 brought no finding.
- Round 17 passed with five minors. Round 18 followed the join with `check-retries`, which had been written beside this change: its rule refused an option that the probe used, and the two had the same helpers. One major point, the missing `retries = 0`, was older.

Codex's blockers went 3, 3, 1, 1, and none from round 5 on. Its majors went 4, 3, 1, 0, 0, then 3 in the first whole-change read, then 1, 2, 2, 2, 2 in the second, and none in rounds 12 and 13. Their number did not fall before the cause was removed, but their weight did. Codex's majors after round 6 are about which failing status is shown, which error is named first, missing tests, and settings that the repository does not have. None of those shows a plant wrongly called caught, or a run that passes without verifying.

Neon had no blocker or major in rounds 3 to 13. In round 14 it had two majors. One does show a plant wrongly called caught: where the file system ignores case, an entry could name `Tests.rs` and so change the test itself. No recorded plant did. The other was the conflict with `main`. In round 15 it had one major, which was refuted, and in rounds 16 and 17 none. In round 18 it had two blockers and two majors, all from the join; none shows a plant wrongly called caught. The fixes of round 18 wait for their verification.

### Whole-change read

Round 6 was the first, in a fresh session by Codex on Astra: target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `4ea1a2934a754f698694dce90141416a80e6eb15`, squash tree `04f15d74fe562aa5409524e2903efaf98320cb5d`. FAIL 0/3/2, points 2 to 6 above. It lists as read in full the whole diff, `AGENTS.md`, `CONTRIBUTING.md`, `docs/coding-standards.md`, `tests/planted-defects.txt`, `.gitignore`, `.config/nextest.toml`, `Cargo.toml`, `rust-toolchain.toml`, every changed Rust file of `xtask` with `fixture.rs`, `json.rs`, `tests.rs` and `bin/xtask/main.rs`, the guarded files of `ironafs-time` and `ironafs-vfs` with their tests, and `random/tests.rs` of `ironafs-crypto`. It read the workflow, the test strategy and the guards of the other three crates in part. It found that all 19 plants pair a meaningful guard with a defect that works and an assertion that fits.

In round 9 the same session read the whole diff to `baf893a1` again. That was not a fresh session.

Round 11 was the second, in a new session of each seat, over the whole diff: target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `74077a596e19050bcbea0e338bd124e012804b60`, squash tree `5bf1e4dac946205aa6a621b8a88b1dbfc8876ce6`.

- **Codex, on Astra:** FAIL 0/2/1, points 23 to 25 above. It lists as read in full the diff, the files named for round 6 but for `random/tests.rs`, and `.gitattributes`, `.cargo/config.toml`, and `args.rs`, `check.rs`, `lib.rs` and `repository.rs` of `xtask`; in part, every other file of the diff, the workflow, the test strategy, the CI workflows and the tests of the other guards. It traced all 19 plants to their guard and assertion again.
- **Neon:** PASS 0/0/0.

Round 12 covers fix round 11: target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `fe97ad62a507ed3665477206b18056c863e581be`, squash tree `007d4cba13ddb799725f87275dceeb3b124df8f6`.

- **Neon, in a new session, read the whole diff:** PASS 0/0/0. It read all nine guarded source files. It names what it did not read: the bodies of the 18 older tests that the plants name, and the unchanged parts of the `xtask` files that the change touches.
- **Codex, the session of round 11,** read the fix, the runner, the self-test, all 19 plants and the workspace's nextest file, and relied on its own complete read of the round before for the rest. Its verdict on the whole change went from FAIL to PASS 0/0/0.

**Carried to the next head**, `566c035aae28f83e76d638d5b54878184f49ccca`, tree `0bcddddaf8e2b569d756854a5c15e7ea762c5036`, same base. One commit follows: two lines of the self-test's fixture. Both seats read it in full and were asked whether the whole change still passes there; both said yes.

That was the state before the joins with `main`. Three reads by Neon followed, each in a new session:

- **Round 14:** target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `427e77a9fb1d7c094af36ab728f381a786156cc5`, squash tree `9a5c412f18dd35b1f0275b00fa69ff81627e0aed`, with the difference from that base to `main` at `5d946ba8` beside it. FAIL 0/2/5, the points of fix round 12. By the log of its reads it had the whole diff, the nine guarded source files, tests of all five crates in part, and the parts of `xtask` that the change uses.
- **Round 15:** target base `5d946ba84227f6d962fbcec62e95ddcb3fd88b75`, head `eb37d975262f360c089cee488cb41be9018bc445`, squash tree `ceb3946d0d6699ecf95f83a9bde99c46228a4429`. FAIL 0/1/4, the points of fix round 13. By the log of its reads it had the whole diff, the diff of fix round 12, the coding standards, the workflow in part, and several of the changed files of `xtask`.

- **Round 16:** target base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`, head `0409b128e3db1f2647b355e1b828153e00a08fd8`, squash tree `6164bc9520129651859f912401d3d55ebbe78744`. PASS 0/0/2, points 1 and 2 of fix round 14. It also verified fix round 13: it raised nothing against the fixes of points 2 to 5. Asked to break the refutation of point 1, it confirmed from the help of nextest 0.9.143 that `--color` reads `CARGO_TERM_COLOR`, and did not raise the point again. By the log of its reads it opened the whole diff, the diff of fix round 13, the coding standards, the workflow, ADR 0002 and ADR 0003, and twelve of the changed files of `xtask`. It could not look at the git history, and ran nothing on Linux or Windows.

- **Round 17:** target base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`, head `8ed60de0`. PASS 0/0/5. It verified the change since round 16 and was no read of the whole.
- **Round 18:** target base `a01dd6f392b1269168c7cdaf2a52fde4c07a40d6`, head `d3569f80406dc0d446d3f844764b671f8827d583`, squash tree `524e4262dcd4f21b242b496f87ee1a771c5caaef`. FAIL 2/2/0, in fix round 16. It ran nothing and could not look at the git history.

## Consistency pass

Commit: b694815bfe267f157b7a0e18e218028cdc178b00

MISSING: the list is being written anew. The commit above, the lines below and what this section says of them are from before the last join with `main`. They do not fit the head. Reviewers write the lines again for the report `cargo xtask reuse-report a01dd6f3..d5b36fa1`: 135 added and 25 changed definitions. Its highest score is 120, for functions named `run`.

Four sessions of Neon wrote lines at `d3569f80`, and each gave FAIL: 0/2/1, 1/0/0, 0/0/1 and 0/1/0. Their findings are in fix round 16. Their lines are not used here, since that round changed the code.

- **Writer:** `codex:gpt-6.2-sol` at high effort. The workflow's pin for this seat is xhigh, so this is a departure. It wrote the lines at `4ea1a293`, again at `baf893a1` for what was new or changed, and at `eef063ba` for the 32 definitions that the shared helpers touched. It wrote the lines that fix rounds 10 and 11 and `566c035a` added or changed at xhigh. After that, 144 definitions kept their text, and their lines have new positions only. The other 18 lines, 6 of them for definitions new to the list, were written by the author, `claude-code:claude-opus-5-6`. The workflow wants a writer who is not the author, so this is a departure.
- **Verifier:** `gemini:gemini-4-neon-high`, new sessions. All 156 lines at `74077a59`: lines 1 to 78 FAIL 0/4/2, lines 79 to 156 FAIL 0/3/5. All 14 points were about a label or a reason, and it gave a corrected line for each. The writer checked them at the code, took six, and wrote seven anew; the last, `nextest::run`, was rewritten with fix round 11. In a last session it checked the 16 lines written after that, at `566c035a`: PASS 0/0/0. The other lines stood only where the definition's text was the same there. MISSING: a check by another family of the 18 lines that the author wrote.
- **Report:** `cargo xtask reuse-report 6f362e30..b694815b`, floor 40, cap 5: 137 added and 25 changed definitions. 57 have no candidate. The highest score is 102, for the two test helpers named `plant`, in `plant/nextest/tests.rs` and `plant/record/tests.rs`.
- **Cut by the cap:** 128 for `impl(fmt,::,Display,for,UsageError) fmt`, `impl(fmt,::,Display,for,Failure) fmt`, `impl(fmt,::,Display,for,Error) fmt`, `impl(fmt,::,Display,for,Plant) fmt`; 86 for `run`; 82 for `run`; 69 for `run`; 66 for `run`; 61 for `run`, `run`; 60 for `parse`; 52 for `rust`; 51 for `guarded_source`; 42 for `probed`; 39 for `repository_file`; 37 for `probe`; 29 for `after_printed`; 27 for `NO_TESTS_RUN`; 21 for `parse`; 19 for `the_real_adr_s_pending_group_set_refuses_the_same_source`; 17 for `copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out read`; 11 for `CHECK`, `report`; 9 for `Case`; 8 for `names`, `CASES`; 7 for `plant`; 6 for `untrusted_main_file_is_refused_beside_a_healthy_directory`, `plant`; 5 for `entry`; 4 for `edit`, `plant`, `plant`, `FILE`, `impl(Case) plant`, `FILE`; 3 for `scan`, `probe_dates_each_written_text_past_every_earlier_build`; 2 for `impl(Ended) failure`, `planted_repository`; 1 for `command`, `exit_status`; none for the rest.
- **Manual comparison:** `tests/planted-defects.txt`, which the report cannot read. No other file of the repository records planted defects; the texts planted by the self-tests of `check-os` and `check-fuzz-manifest` are parts of those tests.
- **Findings.** The pass at `baf893a1` had twelve. Seven were closed in fix round 9 by sharing the item: the list in an error's text, the replacement of a text that occurs once, the test for a Rust file, the reader of a repository file, git's file list as text, and the violations in a check's result (two findings). Five copies stay, each with a departure: the callers treat errors differently, or the shared function would be no shorter than the lines it replaces. The pass at `fe97ad62` had one more, a file that the self-test wrote beside its fixture; `566c035a` closed it. No finding of these passes is open.
- **The author's own report** at each fix round from the sixth on, against the commit before: no added definition scored 100 or more. The highest score of an added one was 42 in fix round 12 and 48 in fix round 13.
- The pass is made after the review seats started and not before them, a departure from the workflow's step 5.

- [departure] crates/ironafs-config/tests/it/schema.rs:336 - untrusted_main_file_is_refused_beside_a_healthy_directory	fn	11389..11950 | `local_outcomes_are_bounded_and_atomic` pairs an untrusted main file with a directory failure. This test uses the existing `read` fixture for a healthy drop-in and independently checks that the refusal names `main`.
- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1363 | `args::Task` gains `Plant { self_test }`, using the same flag shape as `Task::Fuzz`.
- [extends] crates/xtask/src/args.rs:108 impl(fmt,::,Display,for,UsageError) fmt	fn	2164..4640 | `UsageError::fmt` adds `plant [--self-test]` to the existing command synopsis, before the cell commands.
- [extends] crates/xtask/src/args.rs:147 - parse	fn	4796..7606 | `args::parse` routes `plant` to `Task::Plant` and calls `parse_self_test`, which also reads the flag for `fuzz` and the rule checks.
- [extends] crates/xtask/src/args/tests.rs:105 - parse_routes_rule_checks_with_and_without_self_test	fn	2885..5220 | `parse_routes_rule_checks_with_and_without_self_test` adds both plant invocations to its existing table of expected tasks, and calls `parses` for the comparison.
- [extends] crates/xtask/src/args/tests.rs:176 - parse_rejects_extra_rule_check_arguments	fn	5222..6655 | `parse_rejects_extra_rule_check_arguments` adds a plant invocation with an unexpected package argument to its existing refusal table, and calls `parses` for the comparison.
- [reuses] crates/xtask/src/cell.rs:232 impl(fmt,::,Display,for,Failure) fmt	fn	8761..15831 | `Failure::fmt` calls `cell::write_each` in its `Definition` arm, as its `Teardown` and `CleanUp` arms do. Its `Install` arm keeps its own loop, which limits the list and escapes each entry.
- [extends] crates/xtask/src/cell.rs:396 - write_each	fn	15892..16112 | `cell::write_each` now accepts any `Display` slice and is available across xtask. Cell teardown and cleanup still use it, and `Error::fmt` uses it for diagnostics.
- [extends] crates/xtask/src/check.rs:20 - run	fn	500..3395 | `check::run` invokes `plant::run` in self-test mode alongside the existing self-test calls.
- [reuses] crates/xtask/src/deps/purpose/walk.rs:419 - package_rules	fn	12910..17436 | `package_rules` calls `fuzz::git_ls_files_text` for the cached listing it checks for manifests outside the package list.
- [extends] crates/xtask/src/fixture.rs:394 - replace_one	fn	14390..14777 | `fixture::replace_one` generalizes the single-anchor edits in `os::self_test::plant` and `fuzz::manifest::self_test::edit`. It counts overlapping matches and treats an empty anchor as zero matches.
- [extends] crates/xtask/src/fixture.rs:410 - repository_file	fn	14832..15017 | `fixture::repository_file` moves `os::inventory::tests::repository_file` into shared test support and retains its manifest-relative text read.
- [departure] crates/xtask/src/fixture/tests.rs:398 - replace_one_replaces_only_a_text_that_occurs_once	fn	14337..14668 | The test supplies literal replacement text and match counts for unique, missing, overlapping, and empty anchors. `apply_refuses_an_anchor_that_is_gone_or_repeated` checks the diagnostic produced by `Plant::apply`.
- [reuses] crates/xtask/src/fuzz.rs:440 - git_ls_files_text	fn	16615..16860 | `git_ls_files_text` calls `git_ls_files` and strictly decodes its output as UTF-8 for callers that require text.
- [reuses] crates/xtask/src/fuzz/manifest/self_test.rs:104 - edit	fn	5983..6486 | `edit` calls `fixture::replace_one` for the anchor check and replacement, then writes the result with `write_file`. An invalid anchor still produces the fixture’s existing diagnostic.
- [reuses] crates/xtask/src/length.rs:67 - scan	fn	2150..3369 | `scan` calls `fuzz::git_ls_files_text` for the staged Rust listing and passes the decoded text to `staged`.
- [reuses] crates/xtask/src/length/self_test.rs:92 - run	fn	2834..5934 | The length self-test’s `run` uses `crate::refusals` through its `probe` closure to collect the scan violations for its staged fixture cases.
- [reuses] crates/xtask/src/length/self_test.rs:99 run probe	closure	3176..4024 | The `probe` closure passes the result of `scan` to `crate::refusals` before comparing the violations and file counts with the supplied expectations.
- [extends] crates/xtask/src/lib.rs:54 - Error	enum	1218..2144 | `Error` gains `Unverified`, which carries the check name and reasons when the check could establish no verdict.
- [extends] crates/xtask/src/lib.rs:109 - refusals	fn	2828..3131 | `refusals` generalizes the result handling in the length self-test’s `probe` closure to accept a check name. It returns that check’s violations, an empty list on success, or the original error.
- [reuses] crates/xtask/src/lib.rs:135 impl(Error) unverified	fn	3511..3694 | `Error::unverified` calls `finding_lines` to convert reasons to strings in order, just as `Error::rules` does for violations.
- [extends] crates/xtask/src/lib.rs:174 impl(Error) exit_code	fn	4619..5121 | `Error::exit_code` assigns `Unverified` the same status 2 as `Usage`.
- [reuses] crates/xtask/src/lib.rs:194 impl(fmt,::,Display,for,Error) fmt	fn	5159..7055 | `Error::fmt` calls `cell::write_each` to render the indented entries for `Rules`, `SelfTest`, and the new `Unverified` arm.
- [extends] crates/xtask/src/lib.rs:242 - run_task	fn	7059..8997 | `run_task` dispatches `Task::Plant` to `plant::run`, forwarding `self_test` and the output writer.
- [reuses] crates/xtask/src/os/self_test.rs:1488 - plant	fn	54886..55201 | `os::self_test::plant` calls `fixture::replace_one` and maps a nonunique or missing anchor to its case-specific self-test error.
- [reuses] crates/xtask/src/os/self_test.rs:1554 - apply	fn	57263..57995 | `os::self_test::apply` calls `fixture::replace_one` for existing-file edits. Its separate branch still handles adding files.
- [reuses] crates/xtask/src/os/tests/rtnetlink.rs:32 - the_real_adr_s_pending_group_set_refuses_the_same_source	fn	1100..2126 | Replaces the removed local `repository` helper with `fixture::repository_file` to read the live ADR and `crates/ironafs-os/sites.json`.
- [departure] crates/xtask/src/plant.rs:61 - CHECK	const	2774..2802 | Like `fuzz::CHECK` and `length::CHECK`, `plant::CHECK` identifies its own command in scratch paths and diagnostics.
- [departure] crates/xtask/src/plant.rs:64 - RECORD	const	2853..2902 | `reuse_report::self_test::requirement::RECORD` names a synthetic review record. `plant::RECORD` names the working repository's planted-defect input.
- [departure] crates/xtask/src/plant.rs:68 - TIME_LIMIT	const	2997..3050 | `TIME_LIMIT` matches the default nextest profile’s 60-second termination budget. The probe needs an explicit limit because it also runs in workspaces with no nextest configuration.
- [reuses] crates/xtask/src/plant.rs:79 - run	fn	3503..3998 | `plant::run` calls `repository::with_scratch` for both modes, as `length::run` does. It captures the probe result for `settle` to handle separately from setup and cleanup.
- [departure] crates/xtask/src/plant.rs:102 - settle	fn	4315..4644 | `settle` gives a completed probe’s error priority over cleanup and classifies a run that never started as `Unverified`. `fixture::with_fresh_dir` gives cleanup errors priority.
- [new] crates/xtask/src/plant.rs:112 - could_not_run	fn	4760..4970 | Compared with `Error::unverified` and `Error::self_test_findings`, `could_not_run` classifies an existing error, preserving check outcomes and wrapping other errors as unverified.
- [reuses] crates/xtask/src/plant.rs:125 - recorded	fn	5164..5575 | `recorded` calls `repository::working_file` before reading the record, as `reuse_report::tree::worktree` does for source files. It distinguishes malformed UTF-8 from a file read failure.
- [reuses] crates/xtask/src/plant.rs:141 - probe_copy	fn	5849..6708 | `probe_copy` passes the copied-tree probe’s verdicts to `report` and uses `could_not_run` to classify errors from preparing or running the probe.
- [reuses] crates/xtask/src/plant.rs:150 probe_copy probed	closure	6078..6653 | The `probed` closure calls `copy_working_files` and `nextest::write_config`, then supplies `probe` with a `nextest::run` callback that uses the same configuration, package set, and build directory for every run.
- [reuses] crates/xtask/src/plant.rs:167 - copy_working_files	fn	6826..7346 | `copy_working_files` uses `repository::working_paths` for the inventory shared with `reuse_report::tree::worktree` and `repository::working_file` to check each source before copying its bytes.
- [new] crates/xtask/src/plant.rs:181 - YEAR_2100	const	7416..7488 | `YEAR_2100` supplies a fixed future timestamp for Cargo rebuilds. `fixture::write_file` leaves timestamps to the filesystem, and `os::inventory::fixtures::snapshot::pin` checks blob identity.
- [departure] crates/xtask/src/plant.rs:188 - write_for_rebuild	fn	7817..8232 | `fixture::write_file` creates fixture parents and writes text. `write_for_rebuild` edits a copied source file and sets its modification time after closing the write so Cargo rebuilds it.
- [departure] crates/xtask/src/plant.rs:189 write_for_rebuild dated	closure	7890..8167 | The `dated` closure in `write_for_rebuild` groups the write and timestamp update under one I/O diagnostic. The `dated` closure in `probe_dates_each_written_text_past_every_earlier_build` reads a timestamp for comparison.
- [reuses] crates/xtask/src/plant.rs:209 - probe	fn	8751..11316 | `probe` reads each guarded file with `files::read_if_exists`, preflights edits with `Plant::apply`, judges runs with `Ended::outcome`, and uses `write_for_rebuild` for both the edit and its restoration. It attempts restoration before propagating the runner error.
- [reuses] crates/xtask/src/plant.rs:285 - report	fn	11593..12273 | `report` uses `Error::unverified` when every verdict is inconclusive and `Error::rules` when a plant remains uncaught despite a conclusive verdict.
- [new] crates/xtask/src/plant/nextest.rs:36 - NO_TESTS_RUN	const	1323..1351 | `NO_TESTS_RUN` names nextest exit code 4. `check::run` passes `--no-tests fail` through `run_command`, which checks success without interpreting that code.
- [new] crates/xtask/src/plant/nextest.rs:39 - TESTS_FAILED	const	1397..1427 | `TESTS_FAILED` names nextest exit code 100. `failed_step_keeps_the_lines_and_quotes_of_its_error_output` uses 100 as an apt exit code in a display fixture.
- [departure] crates/xtask/src/plant/nextest.rs:42 - BUILD_FAILED	const	1483..1513 | `BUILD_FAILED` identifies nextest's build-failure exit. `wipe::capture::require_binary_stop` checks Cargo's own 101 together with an expected compiler diagnostic.
- [new] crates/xtask/src/plant/nextest.rs:46 - Outcome	enum	1545..1693 | `Outcome` represents pass, failure, or insufficient evidence for one named test. `os::gate::Run` reports subprocess success and stdout, while `workflows::self_test::outcome` returns a classification match.
- [departure] crates/xtask/src/plant/nextest.rs:55 - Ended	struct	1725..1866 | `Ended` retains an optional exit code, raw stdout for strict JSON decoding, and lossy stderr for harness and build diagnostics. `cell::runtime::Ran` retains both streams as bytes and carries a separate success flag for cell steps.
- [reuses] crates/xtask/src/plant/nextest.rs:70 - write_config	fn	2270..2597 | `write_config` calls `fixture::write_file` to write the replacement nextest configuration with a timeout that terminates the test.
- [reuses] crates/xtask/src/plant/nextest.rs:90 - run	fn	3005..3528 | `nextest::run` executes the invocation built by `nextest::command` and captures its exit code, raw stdout, and lossily decoded stderr for `Ended::judge`.
- [reuses] crates/xtask/src/plant/nextest.rs:111 - command	fn	3726..5721 | `nextest::command` calls `os::pin::without_wrappers`, `bans::plain_terminal`, and `bans::isolated_build`. It selects the probe configuration with `--config-file` and runs one test at a time with `--test-threads 1`.
- [reuses] crates/xtask/src/plant/nextest.rs:168 impl(Ended) outcome	fn	5791..5913 | `Ended::outcome` calls `Ended::judge` for the per-test verdict and converts its error into `Outcome::Unproven` for callers such as `probe`.
- [departure] crates/xtask/src/plant/nextest.rs:173 impl(Ended) judge	fn	5967..7985 | `Ended::judge` preserves distinct UTF-8 and JSON error details, and calls `names` to match an event with the plant. `wipe::capture::cargo_messages` maps both errors to one fixed diagnostic, so sharing the decoding loop would require extra error handling to preserve both behaviors.
- [reuses] crates/xtask/src/plant/nextest.rs:191 impl(Ended)::judge text	closure	6795..6857 | The `text` closure combines `json::Value::get` and `json::Value::as_str` for the optional nextest event fields. `os::gate::script_executed` uses the same lookup for Cargo message fields.
- [departure] crates/xtask/src/plant/nextest.rs:223 impl(Ended) failure	fn	8159..9053 | `wipe::capture::require_binary_stop` checks compiler diagnostics and a final process line. `Ended::failure` needs a test-specific harness suffix below nextest's own line for that test, which it finds with `ended_test` and `names`, and treats a nextest stop reason as unproven.
- [new] crates/xtask/src/plant/nextest.rs:247 - names	fn	9200..9345 | `names` compares a binary and a test with those of a plant, for `Ended::judge` and `Ended::failure`. The other functions of this name, such as `StoreDir::names` and `FakeRun::names`, list names and compare none.
- [new] crates/xtask/src/plant/nextest.rs:255 - ended_test	fn	9602..10325 | `ended_test` takes nextest's status line apart. The report shows no candidate. `Ended::judge` reads the JSON report, which has no status line, and `pure::first_error` looks for an error line.
- [departure] crates/xtask/src/plant/nextest.rs:257 ended_test word	closure	9726..9799 | The `word` of `ended_test` accepts the capital letters and digits of a status. The `word` of `record::entry` accepts every ASCII letter, digit and underscore of a package or test name, so the two cannot share one set.
- [new] crates/xtask/src/plant/nextest/tests.rs:12 - ENDED	const	307..391 | `ENDED` supplies nextest's line on the failed test and the heading of its output, without a line of the harness. `FAILED` supplies the same with that line.
- [new] crates/xtask/src/plant/nextest/tests.rs:13 - FAILED	const	392..535 | `FAILED` supplies literal nextest and libtest stderr for the named test. `plant::tests::Run::ended` generates such lines for the test names in a scripted probe.
- [new] crates/xtask/src/plant/nextest/tests.rs:15 - STARTED	const	536..622 | `STARTED` supplies a nextest start event so the test can exercise a nonterminal event. `os::gate::tests::script_executed_reads_cargo_s_report_of_the_crate_s_script` supplies Cargo build-script events.
- [new] crates/xtask/src/plant/nextest/tests.rs:16 - OK	const	623..716 | `OK` supplies a literal nextest success event with an execution time. `plant::tests::Run::ended` generates success events from the probe's scripted test list.
- [new] crates/xtask/src/plant/nextest/tests.rs:17 - RED	const	717..835 | `RED` supplies a literal nextest failure event with captured stdout. `plant::tests::Run::ended` generates failure events without that field for probe sequencing.
- [departure] crates/xtask/src/plant/nextest/tests.rs:20 - plant	fn	837..1114 | `plant::record::tests::plant` independently specifies the fields expected from parsing a record. `plant::nextest::tests::plant` supplies the package and test identity used by the nextest event fixtures.
- [reuses] crates/xtask/src/plant/nextest/tests.rs:32 - judged	fn	1116..1308 | `judged` calls `Ended::outcome` with the local `plant` fixture and the exit code and streams supplied by each test.
- [reuses] crates/xtask/src/plant/nextest/tests.rs:41 - unproven	fn	1310..1391 | `unproven` constructs the existing `Outcome::Unproven` variant from the independent diagnostic text supplied by each test.
- [new] crates/xtask/src/plant/nextest/tests.rs:46 - after_printed	fn	1471..1580 | `after_printed` puts one printed line between `ENDED` and the harness's line. `plant::tests::Run::ended` generates output without printed text.
- [departure] crates/xtask/src/plant/nextest/tests.rs:51 - outcome_is_what_the_report_and_the_harness_agree_on	fn	1582..2653 | Uses `judged` with literal status codes and output to check pass and failure, also after printed lines that resemble nextest's own. `outcome_of_a_failure_the_harness_did_not_report_is_unproven` covers stopped tests and missing harness confirmation.
- [departure] crates/xtask/src/plant/nextest/tests.rs:79 - outcome_of_a_run_that_tested_nothing_is_unproven	fn	2655..3255 | Uses `judged` and `unproven` with independent diagnostics for no tests, a build failure, and unexpected or absent status. `outcome_of_a_failure_the_harness_did_not_report_is_unproven` checks stopped tests and missing harness confirmation.
- [departure] crates/xtask/src/plant/nextest/tests.rs:96 - outcome_of_a_failure_the_harness_did_not_report_is_unproven	fn	3257..4308 | Uses `judged`, `RED`, and `unproven` with independent expected messages for a stopped test, absent matching harness output, and a harness line that stands below no failure line of the test's own package. `outcome_is_what_the_report_and_the_harness_agree_on` covers matching failure output.
- [departure] crates/xtask/src/plant/nextest/tests.rs:126 - outcome_ignores_every_other_test	fn	4310..4916 | Uses `judged` with fixture events and independently expects a missing named test or a pass when its own event appears. `outcome_of_a_run_that_tested_nothing_is_unproven` checks exit statuses that make the events irrelevant.
- [departure] crates/xtask/src/plant/nextest/tests.rs:147 - outcome_of_a_report_that_contradicts_itself_is_unproven	fn	4918..5435 | Uses `judged` and `unproven` with literal diagnostics for duplicate results, exit-code disagreement, and malformed JSON. `outcome_of_a_report_that_is_not_utf_8_is_unproven` checks a decoding error before JSON parsing.
- [departure] crates/xtask/src/plant/nextest/tests.rs:163 - outcome_of_a_report_that_is_not_utf_8_is_unproven	fn	5437..6056 | The test supplies an invalid byte inside an otherwise valid JSON string and checks a literal UTF-8 diagnostic prefix. `outcome_of_a_report_that_contradicts_itself_is_unproven` covers valid UTF-8 with malformed JSON or inconsistent events.
- [departure] crates/xtask/src/plant/nextest/tests.rs:182 - command_fixes_everything_but_the_filter	fn	6058..8877 | Using the local `plant` fixture, the test keeps literal expectations for filters, arguments, and environment edits, including the configuration path and single test thread. `plain_terminal_sets_every_terminal_setting_over_the_caller` checks terminal settings in isolation.
- [reuses] crates/xtask/src/plant/nextest/tests.rs:188 command_fixes_everything_but_the_filter built	closure	6237..6956 | The `built` closure calls `nextest::command` with local plant fixtures and collects the resulting arguments and environment edits.
- [new] crates/xtask/src/plant/nextest/tests.rs:199 command_fixes_everything_but_the_filter::built text	closure	6614..6686 | The nested `text` closure converts both argument and environment strings. The metadata command test converts arguments inline, and the bans terminal test's `set` closure looks up a single environment value.
- [new] crates/xtask/src/plant/nextest/tests.rs:210 command_fixes_everything_but_the_filter filter	closure	7099..7257 | The `filter` closure removes the argument after `-E` so the remaining arguments can be compared. The metadata command test checks flags in place.
- [new] crates/xtask/src/plant/record.rs:22 - KEYS	const	671..752 | `KEYS` lists the six ordered plant fields. `cell::definition::KEYS` lists allowed pin directives, and `cell::state::KEYS` names the key directory.
- [departure] crates/xtask/src/plant/record.rs:26 - Plant	struct	786..1414 | `record::Plant` owns a parsed guard edit and its named Cargo test. `os::self_test::clauses::Plant` describes a static OS check case with multiple edits and an expected diagnostic.
- [departure] crates/xtask/src/plant/record.rs:44 impl(fmt,::,Display,for,Plant) fmt	fn	1450..1665 | `Plant::fmt` identifies a record entry by its line, guard, package, and test. `cell::install::Row::fmt` identifies an installed package by its version, architecture, and status.
- [reuses] crates/xtask/src/plant/record.rs:59 impl(Plant) apply	fn	1831..2133 | `Plant::apply` calls `fixture::replace_one` and uses its count to report how many times the anchor occurred in the guarded file.
- [departure] crates/xtask/src/plant/record.rs:74 - parse	fn	2246..3175 | `fuzz::registry::parse` reads independent tab-separated rows. The plant parser keeps blank and comment lines as entry boundaries so it can validate each ordered block and report refusals in input order.
- [reuses] crates/xtask/src/plant/record.rs:103 - entry	fn	3222..5174 | `entry` calls `repository::checked` for path validation before `guarded_source` checks source eligibility. It reads ordered fields, while `cell::index::parse_packages` accepts fields by name in any order.
- [departure] crates/xtask/src/plant/record.rs:136 entry word	closure	4655..4722 | The `word` closure takes a byte by value for package and test name checks. `deps::purpose::source_mentions`’s `ident_byte` takes a reference for boundary checks, and sharing the one-line predicate would add an adapter.
- [reuses] crates/xtask/src/plant/record.rs:159 - guarded_source	fn	5545..5892 | `guarded_source` calls `repository::rust` for the extension check and applies the plant record's crate layout and test path restrictions, the latter without regard to case.
- [new] crates/xtask/src/plant/record/tests.rs:10 - ENTRY	const	294..477 | `ENTRY` supplies one six-field plant record. The `ENTRY` constants in the OS kernel tests name child tests, and `fuzz::registry::tests::VALID` supplies tab-separated registry rows.
- [departure] crates/xtask/src/plant/record/tests.rs:19 - plant	fn	479..827 | `record::tests::plant` constructs the expected parsed fields independently of `parse`. `nextest::tests::plant` supplies an input with a different test name and replacement for judging nextest output.
- [departure] crates/xtask/src/plant/record/tests.rs:32 - parse_reads_each_entry_with_its_line	fn	829..1189 | Builds input from `ENTRY` and uses `plant` to specify the two expected entries and their starting lines independently of `parse`. `parse_refuses_what_it_cannot_read_exactly` checks rejected inputs.
- [departure] crates/xtask/src/plant/record/tests.rs:46 - parse_refuses_what_it_cannot_read_exactly	fn	1191..3172 | The test corrupts `ENTRY` and supplies the exact expected refusals and line numbers independently of `parse`.
- [departure] crates/xtask/src/plant/record/tests.rs:104 - guarded_source_is_a_crate_s_rust_source_without_its_tests	fn	3174..3841 | Supplies literal accepted and rejected paths to `guarded_source`, two of them test paths in another letter case. `parse_refuses_what_it_cannot_read_exactly` checks both an invalid repository path and a test-source path through the full record parser.
- [departure] crates/xtask/src/plant/record/tests.rs:127 - apply_replaces_an_anchor_that_occurs_once	fn	3843..4038 | Uses the local `plant` fixture and keeps the expected replacement text independent of `Plant::apply`. `apply_refuses_an_anchor_that_is_gone_or_repeated` checks missing and repeated anchors.
- [departure] crates/xtask/src/plant/record/tests.rs:135 - apply_refuses_an_anchor_that_is_gone_or_repeated	fn	4040..4681 | The test supplies the expected refusal text and occurrence counts independently of `Plant::apply`, including the count for overlapping anchors.
- [departure] crates/xtask/src/plant/record/tests.rs:156 - every_recorded_plant_applies_to_the_repository	fn	4797..5115 | The test uses `fixture::repository_file` to read the live record and guarded files and expects an empty refusal list. `apply_refuses_an_anchor_that_is_gone_or_repeated` checks individual edits on synthetic text.
- [new] crates/xtask/src/plant/self_test.rs:19 - CRATE	const	582..612 | `CRATE` names the generated `guarded` fixture package. `os::CRATE` names the existing `ironafs-os` package.
- [new] crates/xtask/src/plant/self_test.rs:21 - USER	const	664..690 | `USER` names the generated dependent package that enables `guarded`’s feature. `fuzz::manifest::self_test::MEMBERS` lists packages for the fuzz census fixture.
- [new] crates/xtask/src/plant/self_test.rs:22 - FILE	const	691..738 | `FILE` names the guarded fixture library from the workspace root. `plant::tests::FILE` names a file relative to a scripted probe tree, and `fuzz::registry::FILE` names the decoder registry.
- [new] crates/xtask/src/plant/self_test.rs:23 - UNBUILT	const	739..793 | `UNBUILT` names a fixture file deliberately left outside compilation. `os::self_test::unscanned_case` uses its `FILE` for the converse case, a file explicitly compiled but missed by a scan.
- [new] crates/xtask/src/plant/self_test.rs:24 - SOURCE	const	794..1614 | `SOURCE` supplies a compilable fixture with guards and tests for real nextest runs. `plant::tests::SOURCE` is two words for scripted edits, and `fuzz::manifest::self_test::SOURCE` is a path.
- [new] crates/xtask/src/plant/self_test.rs:77 - USER_SOURCE	const	1616..1762 | `USER_SOURCE` supplies the dependent crate’s test of `guarded::below`. The adjacent `SOURCE` contains the guarded implementation and that crate’s own tests.
- [departure] crates/xtask/src/plant/self_test.rs:90 - LIMIT	const	1929..1976 | The self-test’s `LIMIT` is one second so the finite sleep fixture exercises nextest’s timeout. `plant::TIME_LIMIT` gives recorded plants the repository’s normal 60-second budget.
- [departure] crates/xtask/src/plant/self_test.rs:95 - NEXTEST	const	2172..2413 | The repository’s `.config/nextest.toml` sets the ordinary test budget and grouping. The fixture’s `NEXTEST` sets a test skip and a warning-only timeout to check that workspace overrides cannot affect the probe.
- [new] crates/xtask/src/plant/self_test.rs:106 - Case	struct	2444..2697 | `Case` holds a plant’s literal edit, target test and expected verdict. The `Case` types in bans and fuzz manifest self-tests hold mutation functions and violation predicates.
- [departure] crates/xtask/src/plant/self_test.rs:118 - CASES	const	2699..6161 | `CASES` keeps literal verdicts and diagnostic endings for real nextest runs. `fuzz::manifest::self_test::CASES` uses predicates over typed violations.
- [new] crates/xtask/src/plant/self_test.rs:242 - Exit	struct	6202..6645 | Compared with `Case` and `os::gate::Expected`, `Exit` groups command setup, whether stdout has a reader, and the expected process status and diagnostic.
- [departure] crates/xtask/src/plant/self_test.rs:257 - EXITS	const	6647..7912 | `EXITS` keeps literal process statuses and output fragments for the command cases. `CASES` checks individual verdict lines from a single probe.
- [departure] crates/xtask/src/plant/self_test.rs:306 - OUTSIDE	const	7990..8568 | `OUTSIDE` keeps literal status and diagnostic expectations for both modes when Git cannot locate a repository. `EXITS` exercises the command from a fixture repository.
- [departure] crates/xtask/src/plant/self_test.rs:334 - exit_status	fn	8831..10465 | `exit_status` starts the current xtask with piped output and can close the stdout reader before waiting to exercise report failure. `cell::archive::tests::run_script` captures both streams from a fixture shell script.
- [new] crates/xtask/src/plant/self_test.rs:378 impl(Case) plant	fn	10483..10827 | `Case::plant` converts a self-test row and its assigned line into a `Plant`. The constructors in `record::tests` and `nextest::tests` supply fixed values for their respective fixtures.
- [reuses] crates/xtask/src/plant/self_test.rs:392 - planted_repository	fn	10907..11924 | `planted_repository` registers the workspace’s nextest settings with `Fixture::root_file`, writes and loads the two-crate fixture with `Fixture::load`, and initializes Git and force-stages the fixture through `fixture::git`.
- [departure] crates/xtask/src/plant/self_test.rs:430 - run	fn	12319..15736 | The self-test checks real nextest runs against literal verdicts and exit statuses and checks the original fixture with `holds` and its modification time. `length::self_test::run` exercises staged file counts and refusals.
- [new] crates/xtask/src/plant/self_test.rs:433 run last_written	closure	12505..12713 | `last_written` reads the original fixture’s modification time and maps metadata errors to an unverified run. `write_for_rebuild` sets the copied file’s timestamp, and `fixture::write_file` writes fixture contents.
- [departure] crates/xtask/src/plant/self_test.rs:440 run pass	closure	12753..12892 | Like `abi::self_test::report`, `pass` writes one line and maps its I/O error. Its plant-specific prefix and operation would still need to be supplied to a shared helper, so the local write is shorter.
- [departure] crates/xtask/src/plant/self_test.rs:522 - holds	fn	15930..16272 | `plant::probe` reads UTF-8 to prepare an edit and records a missing file as a refusal. `holds` checks exact fixture bytes, returns false for absence or different contents, and maps other read errors through `could_not_run`.
- [new] crates/xtask/src/plant/tests.rs:25 - FILE	const	781..813 | `FILE` names the library relative to the scripted probe tree. `plant::self_test::FILE` includes the guarded crate’s workspace-relative directory.
- [new] crates/xtask/src/plant/tests.rs:26 - SOURCE	const	814..847 | `SOURCE` supplies two words for scripted edits and restoration checks. `plant::self_test::SOURCE` supplies compilable Rust and tests for real nextest runs.
- [departure] crates/xtask/src/plant/tests.rs:27 - NOT_RESTORED	const	848..945 | `NOT_RESTORED` keeps a literal expected restoration diagnostic for two tests independently of the string returned by `probe`.
- [new] crates/xtask/src/plant/tests.rs:31 - Run	enum	994..1243 | `Run` scripts whole-command evidence, including a green named test in a failed command and a green command missing a test. `nextest::Outcome` describes one judged test, and `os::gate::Run` stores build-gate evidence.
- [departure] crates/xtask/src/plant/tests.rs:42 impl(Run) ended	fn	1260..2496 | `Run::ended` supplies literal nextest status codes and emits events, nextest's failure lines and harness lines for scripted plant names. `nextest::tests::judged` receives caller-supplied streams and immediately judges one fixed plant.
- [new] crates/xtask/src/plant/tests.rs:53 impl(Run)::ended line	closure	1708..1882 | `line` writes a test event per scripted plant. The `OK` and `RED` fixtures in `nextest::tests` use one fixed test name, and `json::parse` reads JSON.
- [departure] crates/xtask/src/plant/tests.rs:80 - plant	fn	2500..2802 | This `plant` constructor supplies numbered guards and configurable anchors and edits for the run script. `record::tests::plant` supplies one fixed expected parsed entry.
- [reuses] crates/xtask/src/plant/tests.rs:95 - probed	fn	2973..3765 | `probed` uses `test_dir`, `write_file`, and `remove_dir` to manage its fixture and `Run::ended` to drive `probe` while recording each run’s test names and source text.
- [reuses] crates/xtask/src/plant/tests.rs:118 - assert_refused	fn	3767..3910 | `assert_refused` calls `crate::refusals` with the plant check name and compares the returned violations with the caller’s expected slice.
- [departure] crates/xtask/src/plant/tests.rs:123 - assert_unverified	fn	3912..4227 | `assert_unverified` checks the `Unverified` variant and its reasons. `assert_refused` checks `Rules` and its violations so the tests distinguish the two outcomes.
- [new] crates/xtask/src/plant/tests.rs:133 - run	fn	4229..4324 | `run` makes an expected test-name and source-text pair from borrowed strings. `probed` records the corresponding pair from the actual invocation and file read.
- [departure] crates/xtask/src/plant/tests.rs:138 - probe_plants_each_defect_alone_between_two_green_runs	fn	4326..5032 | The test supplies the exact run sequence, file contents and report independently of `probe`. The timestamp test covers the same edit sequence and checks modification times.
- [departure] crates/xtask/src/plant/tests.rs:164 - probe_fails_on_a_plant_that_survives_or_does_not_build	fn	5034..5943 | The test supplies literal diagnostics for survival and a build failure. `probe_without_any_verdict_verified_nothing` covers a build failure with no conclusive verdict from another plant.
- [departure] crates/xtask/src/plant/tests.rs:188 - probe_without_any_verdict_verified_nothing	fn	5945..6373 | The test keeps its own expected unverified reason and report for a probe with only a build failure. `probe_fails_on_a_plant_that_survives_or_does_not_build` includes a conclusive verdict from another plant.
- [departure] crates/xtask/src/plant/tests.rs:201 - report_that_cannot_be_written_hides_no_plant_that_was_not_caught	fn	6375..7139 | The test keeps its own expected diagnostics and exit status for a failed report write. `report_fails_when_only_the_newline_does_not_fit` checks the write error itself.
- [reuses] crates/xtask/src/plant/tests.rs:204 report_that_cannot_be_written_hides_no_plant_that_was_not_caught reported	closure	6604..6741 | The `reported` closure calls `finding_lines` to prepare fixture verdicts and passes them to `report` with an empty writable slice.
- [departure] crates/xtask/src/plant/tests.rs:225 - settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory	fn	7141..8165 | The test supplies expected errors for run failure, cleanup failure, and a run that never started. The failed-runner restoration test covers competing errors inside the probe.
- [reuses] crates/xtask/src/plant/tests.rs:226 settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory scratch	closure	7230..7290 | The `scratch` closure calls `Error::rule` to construct a fixture cleanup failure.
- [reuses] crates/xtask/src/plant/tests.rs:227 settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory nothing	closure	7295..7353 | The `nothing` closure calls `Error::unverified` to construct a fixture run that reached no verdict.
- [reuses] crates/xtask/src/plant/tests.rs:228 settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory survived	closure	7358..7407 | The `survived` closure calls `Error::rule` to construct a fixture plant refusal.
- [departure] crates/xtask/src/plant/tests.rs:256 - probe_names_the_failed_runner_and_restores_the_file_if_it_can	fn	8167..9074 | The test expects the same runner error whether restoration is possible or blocked and checks the restored contents when writable. `probe_ends_without_a_verdict_at_a_file_it_cannot_restore` covers restoration failure after the runner returns a report.
- [departure] crates/xtask/src/plant/tests.rs:285 - probe_ends_without_a_verdict_at_a_file_it_cannot_restore	fn	9076..10218 | The test expects a restore-write error and a literal run sequence that stops before the second plant. `probe_names_the_failed_runner_and_restores_the_file_if_it_can` checks a runner error taking precedence over restoration failure.
- [departure] crates/xtask/src/plant/tests.rs:320 - self_test_verifies_nothing_if_it_cannot_write_its_fixture	fn	10220..10912 | The test supplies a literal setup-error prefix and exit statuses for fixture creation failure and an actual self-test failure. The `OUTSIDE` cases fail earlier, during repository discovery.
- [departure] crates/xtask/src/plant/tests.rs:338 - self_test_tells_a_file_that_is_gone_from_one_it_cannot_read	fn	10914..11679 | The test checks missing, matching, and changed files and keeps a literal read-error prefix and exit status for an unreadable file. `self_test_verifies_nothing_if_it_cannot_write_its_fixture` covers failure to create the fixture.
- [departure] crates/xtask/src/plant/tests.rs:357 - probe_plants_nothing_on_a_red_baseline	fn	11681..11984 | The test supplies the expected unverified baseline reason and sole run on original text. `probe_gives_no_verdict_when_the_last_unplanted_run_is_not_green` covers failure after a plant has run.
- [departure] crates/xtask/src/plant/tests.rs:367 - probe_gives_no_verdict_when_the_last_unplanted_run_is_not_green	fn	11986..12478 | The test checks `assert_unverified` with `NOT_RESTORED` and an empty report for a failing final command. `probe_gives_no_verdict_when_the_last_run_leaves_a_test_out` covers a final command that succeeds but omits a test.
- [departure] crates/xtask/src/plant/tests.rs:382 - probe_gives_no_verdict_when_the_last_run_leaves_a_test_out	fn	12480..12823 | The test checks `assert_unverified` with `NOT_RESTORED` and an empty report when the final command succeeds but omits a test. `probe_gives_no_verdict_when_the_last_unplanted_run_is_not_green` covers a failed final command.
- [departure] crates/xtask/src/plant/tests.rs:393 - mutation_probe_not_applied_reports_no_result	fn	12825..13620 | The test keeps literal refusals for absent and repeated anchors and a missing source file, with zero runs expected. `apply_refuses_an_anchor_that_is_gone_or_repeated` covers anchor edits in isolation.
- [departure] crates/xtask/src/plant/tests.rs:421 - probe_dates_each_written_text_past_every_earlier_build	fn	13854..14902 | The test expects three timestamp comparisons to succeed against a simulated earlier build. `probe_plants_each_defect_alone_between_two_green_runs` checks edit order and contents.
- [departure] crates/xtask/src/plant/tests.rs:425 probe_dates_each_written_text_past_every_earlier_build dated	closure	14084..14158 | The one-line `dated` closure unwraps errors when reading either test file’s modification time. `self_test::run`’s `last_written` returns a path-specific unverified error, so sharing the lookup would still require separate error handling.
- [departure] crates/xtask/src/plant/tests.rs:449 - a_working_file_that_cannot_be_copied_is_no_fault_of_the_record	fn	14904..15579 | The test supplies a literal unverified reason for a tracked link that prevents copying. `recorded_refuses_a_record_behind_a_link` covers a link at the record path and expects a rules refusal.
- [departure] crates/xtask/src/plant/tests.rs:465 - recorded_refuses_text_that_is_not_utf_8_but_not_a_missing_record	fn	15581..16324 | The test keeps its own expected UTF-8 diagnostic and statuses for malformed text and a missing record. `recorded_refuses_a_record_behind_a_link` checks file kind.
- [departure] crates/xtask/src/plant/tests.rs:485 - recorded_refuses_a_record_behind_a_link	fn	16326..17020 | The test supplies the exact refusal for a linked plant record. `files_does_not_follow_a_link_and_tampered_refuses_it` covers a linked canary source and its inventory findings.
- [departure] crates/xtask/src/plant/tests.rs:506 - copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out	fn	17022..18336 | The test supplies literal copied contents, directory entries, and untracked paths. `fixture_writes_manifests_dependencies_and_files` checks generated fixture files rather than a copy of the working tree.
- [new] crates/xtask/src/plant/tests.rs:507 copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out IGNORED	const	17110..17147 | `IGNORED` supplies the copy fixture’s Git ignore rules, admitting other paths and excluding `target`. `fixture::OUTSIDE` names an out-of-workspace fixture directory.
- [reuses] crates/xtask/src/plant/tests.rs:510 copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out put	closure	17284..17363 | `put` calls `fixture::write_file` to create and update files under the temporary Git root.
- [departure] crates/xtask/src/plant/tests.rs:524 copy_holds_the_working_text_and_leaves_ignored_and_deleted_files_out read	closure	17827..17896 | The `read` closure reads relative to the copied tree. The corresponding closure in `fixture_writes_manifests_dependencies_and_files` reads relative to the fixture output directory, and a shared function would replace one-line closures with calls that pass the directory.
- [reuses] crates/xtask/src/repository.rs:23 - root	fn	716..989 | `repository::root` extracts the root lookup from `with_scratch` and calls `git_text` to read the top-level path before canonicalizing it.
- [extends] crates/xtask/src/repository.rs:33 - with_scratch	fn	1120..1482 | `repository::with_scratch` delegates root lookup to the extracted `repository::root`. The length and reuse-report callers still use the same root and scratch setup.
- [extends] crates/xtask/src/repository.rs:72 - paths	fn	2479..2748 | Generalizes the base `reuse_report::tree::paths` with a caller-supplied selector and check name. It keeps selection before validation and collects paths into a sorted set.
- [extends] crates/xtask/src/repository.rs:84 - rust	fn	2790..2895 | `repository::rust` moves and widens `reuse_report::tree::rust` so the plant record and reuse report share the same Rust extension predicate.
- [extends] crates/xtask/src/repository.rs:91 - working_paths	fn	3086..3665 | `working_paths` extracts the listing logic from `reuse_report::tree::worktree`. It accepts a caller’s filter and returns both the present paths and the untracked subset.
- [reuses] crates/xtask/src/repository.rs:96 working_paths list	closure	3253..3396 | The `list` closure calls `fuzz::git_ls_files_text` to decode each listing and `repository::paths` to filter and validate its paths.
- [reuses] crates/xtask/src/reuse_report/require.rs:56 - complete	fn	1961..4073 | `complete` now calls `repository::rust` in place of `tree::rust` when deciding which scoped paths require diff hunks.
- [reuses] crates/xtask/src/reuse_report/tree.rs:56 - paths	fn	1592..1694 | `tree::paths` now calls `repository::paths` with `CHECK` and `scoped` when `tree::load` reads the name-only diff.
- [reuses] crates/xtask/src/reuse_report/tree.rs:123 - worktree	fn	3766..4307 | `tree::worktree` now calls `repository::working_paths` with `scoped` and adds the returned untracked paths to the changed-path set.
- [departure] crates/xtask/src/tests.rs:87 - unverified_keeps_its_reasons_and_exits_with_status_2	fn	2922..3433 | The test keeps literal reasons, rendered output, and exit status 2 for `Unverified`. `rules_preserve_display_order` checks the distinct violation format and exit status 1.
- [departure] crates/xtask/src/tests.rs:102 - refusals_are_the_violations_of_the_named_check_alone	fn	3435..3990 | The test supplies literal expected violations for a matching check, success, and propagation of a different check’s refusal. `rules_preserve_display_order` checks rendering and exit status rather than refusal extraction.
- [reuses] crates/xtask/src/tests.rs:103 refusals_are_the_violations_of_the_named_check_alone found	closure	3507..3570 | The `found` closure calls `Error::rules` to construct the fixture refusal for the matching and mismatching check-name cases.
- [reuses] crates/xtask/src/workflows/manifest/tests.rs:41 - assert_refused	fn	1897..2095 | The manifest test’s `assert_refused` calls `crate::refusals` with the workflow check name and compares its output with the caller’s expected diagnostic.
