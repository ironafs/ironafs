<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The fault gate and its check

Status: draft (2026-12-24). Raised in issue #260.

Kind: procedure. Class: S: it sets what keeps a test-only switch out of
shipped builds, and the test strategy makes the feature's definition, and
any change to what enables it, class S (S4). Read against `main` at
`5d946ba8`. The command is `cargo xtask check-fault`.

Sections keep their numbers once the specification is reviewed. A section
that does not apply stays, with one line saying why.

## 1. What this implements

ADR 0004, C4 (**Working**), point 3, the last rule of "Who may turn
`fault` on", and the sentence after the list:

> - no shipped build compiles `fault`, however it would be selected.
>   The fault-feature pull request's checks (S4) show both an
>   allowed build that reaches an entry point through the gate and
>   the rejection of a shipping candidate that compiles `fault`, even
>   one that no forbidden request selected; how is S4's. The check
>   over the release build of every shipped binary (test strategy,
>   section 8, point 2) stays the independent release evidence; this
>   point neither replaces nor narrows it.

> A route that selects the feature other than by another crate's
> request is part of the gate's design, which S4 settles.

The [test strategy](testing.md), 5.2.3, S4:

> - **S4 The fault feature.** Fault and crash-point entry points in a
>   production driver exist only behind one Cargo feature, off by default,
>   reached through one gate function, so a new fault site cannot bypass
>   the gate. A check over the release build of every shipped binary proves
>   the entry points absent (8, point 2). The feature's definition, and any
>   change to what enables it, is class S.

The test strategy, section 7, point 1:

> 1. A check that cannot run, cannot parse its input or selects no test
>    fails, and never reports success (rule 16). Every new `xtask` check
>    exits 0 for pass, 1 for fail and 2 for "could not run, verified
>    nothing".

It also keeps the test strategy's 5.5 ("each job under 20 minutes of wall
time"), [docs/workflow.md](../workflow.md) §3b (a `--self-test` that
plants a failure) and coding standards rule 20 (automation in `xtask`,
"so that it can run on Windows too").

## 2. Scope

Covered: the package `ironafs-disk` in its gate-only phase as far as the
gate needs (5.2); the check that shows both halves of C4, point 3 (5.3 to
5.6); where the check runs and what it leaves behind (5.7).

Left out:

- who may request or forward `fault`, the feature's declaration and its
  default: `check-deps` (ADR 0004, C4, point 3; already on `main`);
- the check over the release build of every shipped binary: the test
  strategy, section 8, point 2 (#238). This specification neither
  replaces nor narrows it;
- the driver's operations, its real fault and crash-point entry points
  and fault conformance: the
  [seams specification](seams-and-scheduling.md), 5.9 (#99);
- the pin of the tools CI downloads (#232). This check runs none of them
  (5.3, point 1).

## 3. The design in short

1. The guard is in the source. The module that holds the entry points is
   compiled only with `fault`, and fails to compile without debug
   assertions. So any build that compiles `fault` under the release
   profile fails, whatever selected the feature.
2. The entry points are private to the gate's module. The only way to
   them is the one gate function.
3. `check-fault` makes four Cargo runs on the package, in the checkout:
   a test with `fault` that must reach the entry point through the gate,
   the same call without `fault` that must reach nothing, a release build
   without `fault` that must succeed, and a release build with `fault`
   that must fail with the guard's error and no other.
4. One source rule keeps a new `feature = "fault"` predicate from
   appearing outside the gate.
5. `--self-test` copies the package into throwaway workspaces, breaks one
   thing in each, and requires the exact refusal.

The designs compared, with the size of what each adds and the time of an
ordinary run and of a self-test:

| | Design | Adds (lines) | Time | Verdict |
|---|---|---|---|---|
| A | No command: the two gate tests, one `xtask` unit test that runs the two release builds, and one CI row that runs the test with `fault` | about 300 | under 10 s | The simplest that shows both halves once. Rejected: nothing plants a failure on every run (§3b), a missing input and a refusal share one exit status (test strategy, 7, point 1), and a CI row with its own selection is automation outside `xtask` (rule 20) |
| B | This specification | about 1,000, of which 170 are the package | seconds (12.1, O7) | Chosen |
| C | Receipts: the compiler's recorded arguments and dependency files for each build, a runner script around the test, the package's text held byte for byte, scratch directories checked for owner and mode, and the invoking checkout compared with the one that built `xtask` | about 8,200 (one written prototype) | minutes: one planted case waits 60 s | Rejected: every mechanism beyond B's answers an actor 5.1 puts out of scope, three of them cannot run on Windows, and it still left the run half of C4, point 3, unshown |

A stronger guard was also weighed: refuse `fault` in every build that does
not carry a marker only the check sets. It would break the all-features
lint, which C4, point 3, says "stays as it is", so it is not taken.

## 4. Terms

- **Gate:** the one function through which an entry point is reached.
- **Entry point:** a function that makes a fault or a crash point act.
- **Probe:** the entry point of the gate-only phase. It exists only in the
  package's own test build and does nothing but report that it was
  reached.
- **Guard:** the `compile_error!` of 5.2, point 3.
- **Allowed build:** a build with debug assertions in which `fault` is
  selected on the command line of this check, by `xtask`'s request
  (C4, point 3), or by a lint that turns every feature on.
- **Shipping candidate:** a build under the profile the shipped binaries
  are built with, which is `release`.
- **Plant:** a copy of the package with one defect, which the check must
  refuse.
- **MISSING:** exit status 2: the check could not run and verified
  nothing.

## 5. Specification

### 5.1 Threat model

This is the design's first decision; every later point rests on it.

The check answers one question: in this checkout, as committed, does the
gate hold? It says yes wrongly if it exits 0 while a release build could
compile an entry point, or while an entry point can be reached past the
gate.

1. **In scope: the author of a change,** a person or a model, who edits
   what the check judges: the package's source and manifest, the root
   manifest and its profiles, the committed Cargo configuration. By
   mistake, or to make a failing check pass, they weaken the gate while
   every tool still reports truthfully. The four runs and the source rule
   answer this actor `[OWN: it is the only actor a check in the
   repository can answer]`.
2. **In scope, narrowly: ambient settings of an honest caller.**
   Environment variables that change compiler flags or profiles could
   hide a committed defect on that machine. The check removes them (5.7,
   point 3). Cargo configuration files outside the commit are trusted as
   that machine's own. The result that counts for a merge is the hosted
   pull-request job's (test strategy, 5.5, point 1), whose environment
   the reviewed workflow sets `[OWN]`.
3. **Out of scope: whoever can change the check or make its tools lie.**
   That is: `xtask`'s source; the workflow that runs it; Cargo, rustc and
   the test harness; a committed compiler wrapper, test runner or `[env]`
   table that forges a tool's output. Such an actor can make any check
   and any test in the repository print anything, so no check can answer
   it. Class S review, the workflow check's approved blobs and the
   toolchain pin hold it `[OWN]`.
4. **Out of scope: another process or user that can write the checkout or
   the target directory during the run.** Whoever can write there can
   replace the source being built or the `xtask` executable, which is
   point 3. Every `xtask` check writes its fixtures under the target
   directory on this footing. A host where other users can write the
   target directory is unsupported for all of them alike, and gets no
   special refusal here `[OWN]`.
5. **Out of scope: the environment of a release build.** What a release
   pipeline compiles is shown on its artefacts by the release check (2).

What follows from it: the check needs no private scratch directory, no
check of owners or modes, no identity of the invoking checkout beyond
Cargo's own answer, no record of compiler arguments, no wrapper around the
test process, and no held copy of the package's text. It needs the tools'
exit statuses and named results, and plants that prove it can refuse.

### 5.2 The package

`ironafs-disk` in its gate-only phase `[ADR 0004 C4.3: Working]`:

1. The manifest declares `fault = []`, no `default` key, no dependency
   and no build script. `check-deps` keeps the first three; C4, point 3,
   has the fourth shown in the merge evidence (10.5, point 5).
2. The gate is `gate::check`, in the module `gate::door`. The entry
   points are in `gate::door::entry`, a module declared under
   `#[cfg(feature = "fault")]` and private to `gate::door`, so the
   compiler lets nothing outside `gate::door` name one `[OWN: privacy
   makes "through the gate" a fact the compiler checks]`.
3. `gate::door::entry` holds the guard:

   ```rust
   #[cfg(not(debug_assertions))]
   compile_error!(
       "ironafs-disk: the feature `fault` is compiled without debug assertions, as in a release \
        build; no shipped build compiles it (ADR 0004, C4, point 3)"
   );
   ```

   The module is compiled exactly when the predicate `feature = "fault"`
   holds, so the guard fires for every route that turns the predicate on
   without debug assertions: a command-line selection, Cargo's feature
   unification, an all-features build, and the predicate passed to the
   compiler directly `[O2, O3, O4: OBSERVED]`.
4. Without `fault`, `gate::check` returns `None` for every site.
5. The package's tests in `gate::tests` are these two, each compiled on
   one side of the feature only:
   - `check_with_fault_reaches_the_entry_point`, under
     `#[cfg(feature = "fault")]`: the gate, given the probe's site armed,
     returns the probe's value, which carries a count that only the
     probe's body increments;
   - `check_without_fault_fires_nothing`, under
     `#[cfg(not(feature = "fault"))]`: the same call returns `None`.
6. In the driver phase the real entry points join the probe in
   `gate::door::entry`; points 2 to 5 stay (#99).

### 5.3 The runs

1. Every run is the `cargo` the other checks run, with `--locked`, in the
   workspace root that `cargo metadata` reports. No other tool is run
   `[OWN: Cargo and its test harness come with the pinned toolchain, so
   the check adds no tool to pin]`.
2. The runs, in order:

   | Id | Command, after `cargo` | Must |
   |---|---|---|
   | W | `test -p ironafs-disk --lib --features fault -- --exact gate::tests::check_with_fault_reaches_the_entry_point` | run that one test, which passes |
   | N | `test -p ironafs-disk --lib -- --exact gate::tests::check_without_fault_fires_nothing` | run that one test, which passes |
   | R | `build -p ironafs-disk --release --message-format=json` | succeed |
   | G | `build -p ironafs-disk --release --features fault --message-format=json` | fail with the guard's error and no other |
3. W and N select by `-p`, so only the package is built and no other
   member's request is unified into it `[O5: OBSERVED]`. W is the allowed
   build of C4, point 3. N is its control: the same call, opposite result
   (test strategy, 5.4, point 7).
4. G is the shipping candidate "that no forbidden request selected": the
   feature comes from the command line. R is its control: the candidate
   builds without the feature, so G's failure is the feature's.
5. A test run passes when Cargo exits 0 and its standard output holds
   the line `running 1 test` and exactly one line of the form
   `test <path> ... <outcome>`, which names the run's test with the
   outcome `ok` `[O1: OBSERVED]`. A filter that matches nothing makes the
   harness exit 0 with `running 0 tests` `[O6: OBSERVED]`, so the exit
   status alone is never read as a pass. The test failed when that one
   line names it with the outcome `FAILED`; anything else is M1.
6. G passes when Cargo exits non-zero, its last record is
   `build-finished` with `success` false, and its `compiler-message`
   records of level `error` are exactly one, whose `message` equals the
   guard's text of 5.2, point 3, held in `xtask` as its own constant
   `[O2: OBSERVED]`.
7. Each run is printed by its id, command and result, so the job's log
   names what ran (test strategy, 5.5, point 1).

### 5.4 The source rule

1. The check reads every `.rs` file under `crates/ironafs-disk/src`, as
   `xtask`'s Rust token reader lists and reads them. A file it cannot
   read or lex is MISSING.
2. A file other than `gate.rs` and the files under `gate/` that holds
   the tokens `feature`, `=` and the string `fault` in that order is
   refused. So the driver's own modules cannot put code behind the
   feature; they call the gate `[OWN]`.
3. The rule sees a predicate as written. One built by a macro, and what
   the gate's own files do with the predicate, are review's (5.1, point 3;
   S4 makes every such change class S) `[OWN]`.

### 5.5 Results

1. Exit 0: the source rule passed and W, N, R and G passed. The last line
   is `check-fault: passed: W N R G and the source rule`.
2. Exit 1, the check ran and refused. The line is `check-fault: ` and one
   of:

   | Id | When | Text |
   |---|---|---|
   | F1 | W ran the test and it failed | ``with `fault`, the gate did not reach the entry point: gate::tests::check_with_fault_reaches_the_entry_point failed`` |
   | F2 | N ran the test and it failed | ``without `fault`, the gate reached an entry point: gate::tests::check_without_fault_fires_nothing failed`` |
   | F3 | G succeeded | ``a release build that compiles `fault` succeeded: the guard did not refuse it (ADR 0004, C4, point 3)`` |
   | F4 | G failed otherwise than 5.3, point 6 | ``a release build that compiles `fault` failed, but not with the guard's error alone: <the first other error's message, or "no error record">`` |
   | F5 | 5.4, point 2 | ``<path from the root>: names the feature `fault` outside the gate (test strategy, S4)`` |

3. Exit 2, MISSING. The line is `MISSING: check-fault: ` and one of:

   | Id | When | Text |
   |---|---|---|
   | M1 | W or N did not report its test: a build failure, no test selected, more than one | ``<W or N>: the test <path> did not run`` |
   | M2 | R failed | ``the release build without `fault` failed, so its refusal with `fault` would show nothing`` |
   | M3 | Cargo could not be started, a run's output is not the expected kind, the package is not a workspace member, or a source file cannot be read | what could not be done, and to what |

4. Every refusal found is printed. The exit status is 2 if any is
   MISSING, otherwise 1. A run whose control failed is not judged: after
   M2, G is not run.

### 5.6 The self-test

1. `check-fault --self-test` first makes a copy of the package that must
   pass, then each plant, which must give exactly the result named. A
   copy is a workspace of its own under the check's scratch directory
   (5.7): the checkout's root manifest, byte for byte, and
   `crates/ironafs-disk` with the checkout's files `[O8: OBSERVED that
   Cargo accepts the root manifest with the one member]`. It is built
   with `--offline` in place of `--locked`.
2. A plant changes the copy by replacing exact texts, each of which must
   occur exactly once in its file. A replacement that does not apply
   fails the self-test: the plant no longer matches the package.

   | Plant | The change | Must give |
   |---|---|---|
   | P0 | none | exit 0 |
   | P1 | the guard is deleted from `entry.rs` | F3 |
   | P2 | `debug-assertions = true` is added to the root manifest's `[profile.release]` | F3 |
   | P3 | the guard's message is another text | F4 |
   | P4 | with `fault`, `gate::check` returns `None` without calling the entry | F1 |
   | P5 | the entry module, the probe and the call lose their `feature` predicates, so the gate reaches the probe without `fault` | F2 and M2 (the guard now fires in R) |
   | P6 | the test of W is renamed | M1 for W |
   | P7 | the guard loses its `cfg`, so every build with `fault` fails | M1 for W |
   | P8 | `lib.rs` gains a release-only `compile_error!` outside the feature | M2 |
   | P9 | `lib.rs` gains a function under `#[cfg(feature = "fault")]` | F5 |

3. The self-test passes only when P0 passed and every plant gave its
   result and no other. It prints each case by id.
4. The self-test does not judge the checkout. The pull-request job runs
   both modes, as for every check.

### 5.7 Where it runs and what it leaves

1. Scratch is the directory `fixture::with_fresh_dir` gives under the
   target directory, as for the other checks, removed when the check
   returns. Each Cargo run builds into a directory of its own inside it,
   set by `bans::isolated_build`, so no artefact from another build is
   reused `[OWN: a reused artefact could stand in for a build that would
   now fail]`. Nothing is written outside the scratch directory, and the
   check holds no lock.
2. Two invocations at once use different directories, named by process
   id, and do not meet.
3. From each run's environment the check removes `pure`'s
   `CLEARED_ENVIRONMENT`, `CARGO_ENCODED_RUSTFLAGS`, and every variable
   whose name starts with `CARGO_PROFILE_` or `CARGO_TARGET_`
   `[O9: OBSERVED that such a variable overrides the committed
   profile]`.
4. The check has no code behind an operating-system `cfg`, runs no shell
   and reads no file-system metadata, so it is the same on Linux, macOS
   and Windows. Its run on Windows is section 13, Q1.
5. The pull-request and `main` workflows run `check-fault` and
   `check-fault --self-test` as two rows of the `lint` job, beside the
   other checks. `cargo xtask check` runs both.

### 5.8 Order of landing

1. This specification, reviewed at class S by two families that wrote
   none of it. No code.
2. One pull request, class S, with everything else: the package and its
   row in `fuzz/decoders.tsv`; `check-fault` with its self-test and unit
   tests; exit status 2 for MISSING; the rows in both workflows and the
   workflow check's approved blobs; the test strategy's S4 gaining the
   sentence "How the gate is kept and shown is the
   [fault gate](fault-gate.md)'s." and its gaps row for #156 updated.
   C4, point 3, asks that the pull request that creates the package show
   both halves, so the package and the check are not split.
3. Later and separate: the release check over shipped binaries (#238);
   the driver phase (#99).

## 6. Arithmetic

Not applicable: the check counts lines and records of its own tools'
output and does no arithmetic on them.

## 7. Errors and failure

1. The results are 5.5's. Nothing else exits 0.
2. A tool's output the check does not recognise is MISSING, never a pass
   (5.5, M3).
3. If the scratch directory cannot be made or removed, the check fails
   with that error, as `fixture::with_fresh_dir` reports it.
4. Nothing reachable from a tool's output or a file's contents panics,
   unwraps or indexes (coding standards rule 1).

## 8. Security

5.1 is the threat model. What stops each in-scope case:

1. A weakened or removed guard, or a release profile with debug
   assertions: G succeeds, F3 `[O4: OBSERVED]`. A build script cannot set
   the predicate `[O10: OBSERVED]`.
2. An entry point reachable without the feature: F2 where the gate
   returns it; the source rule and privacy where it is a new function.
3. A gate that reaches nothing, so that the feature tests nothing: F1.
4. A check that ran nothing: M1 to M3. The danger is a false pass (test
   strategy, 8, point 5): 5.3, points 5 and 6, read named results, not
   exit statuses alone.
5. What stays with review: a predicate built by a macro (5.4, point 3); a
   second feature that guards entry points of its own; the package's
   source that no run compiles (C4, point 3, names review for it).

## 9. How the invariants are kept

| Quoted | Kept by | Fails if broken |
|---|---|---|
| "an allowed build that reaches an entry point through the gate" | 5.2, points 2 and 5; 5.3, W and N | F1, F2; plants P4, P5 |
| "the rejection of a shipping candidate that compiles `fault`, even one that no forbidden request selected" | 5.2, point 3; 5.3, R and G | F3, F4; plants P1, P2, P3 |
| "A route that selects the feature other than by another crate's request" | 5.2, point 3: the guard is keyed on the predicate, not on the route | F3; section 12.1, O3 and O4 |
| "reached through one gate function, so a new fault site cannot bypass the gate" | 5.2, point 2; 5.4 | the compiler; F5; plant P9 |
| "exits 0 for pass, 1 for fail and 2 for "could not run, verified nothing"" | 5.5 | plants P5 to P8; the unit tests of 10 |

## 10. Tests

All in `crates/xtask/src/fault/tests.rs` unless a path is given.

- In `crates/ironafs-disk/src/gate/tests.rs`: the two tests of 5.2,
  point 5.
- `test_run_passes_on_one_named_ok_line`, and refusals for: no
  `running 1 test` line, `running 0 tests`, a second `test` line, the
  named test `FAILED`, another test's `ok`;
- `guard_refusal_is_exactly_one_guard_error`, and refusals for: success,
  no error record, a second error, another message, no `build-finished`
  record;
- `source_rule_refuses_the_predicate_outside_the_gate`, passing it in
  the gate's files, in a comment and inside a longer string;
- `results_exit_two_when_any_is_missing`;
- the self-test's cases P0 to P9 (`crates/xtask/src/fault/self_test.rs`).

### 10.1 Golden vectors

Not applicable: no format.

### 10.2 Round-trip properties

Not applicable: no encoder.

### 10.3 Reject corpus

The plants of 5.6, point 2.

### 10.4 Fuzz target

None: the check decodes only its own tools' output. The package gets the
`fuzz/decoders.tsv` row `crate`, `ironafs-disk`, `none`, with the reason
that it holds no decoder.

### 10.5 Acceptance cases

1. **Start:** the checkout of the pull request of 5.8, point 2. **Events:**
   `cargo xtask check-fault`. **Result:** exit 0 and the line of 5.5,
   point 1.
2. **Start:** the same. **Events:** `cargo xtask check-fault --self-test`.
   **Result:** exit 0, with P0 to P9 each printed as giving its result.
3. **Start:** the same, with `check-fault`'s judgement of G changed to
   accept any failure. **Result:** the self-test fails at P3. The same is
   shown for each judgement by one plant that stops being refused (coding
   standards rule 15, red before green).
4. **Start:** the same. **Events:** `cargo xtask check-bans`, whose lint
   builds the workspace with every feature on. **Result:** it compiles
   the package with `fault`, with debug assertions, and passes: the
   all-features lint "stays as it is".
5. **Start:** the same. **Events:** `cargo metadata` for the workspace.
   **Result:** the package has one target, of kind `lib`, and no
   `custom-build` target; recorded in the review record with the review
   of the package's source for `unsafe`, disk I/O and driver operations,
   which C4, point 3, asks of the merge evidence.
6. **Start:** the hosted pull-request run of that checkout. **Result:**
   both rows passed; the `lint` job's wall time is recorded against its
   limit (section 13, Q2).

### 10.6 Gaps

No test runs the check on Windows or macOS in CI: neither has a hosted
runner in the workflows today. Section 13, Q1.

## 11. Revisit if

- C4's own trigger for `ironafs-disk`: "a second production driver needs
  fault or crash-point entry points (then a fault-provider crate shared by
  the drivers is reconsidered), the `Disk` driver needs an edge point 3
  does not list, or #99 closes with the crate still in its gate-only
  phase."
- The shipped binaries are built under a profile other than `release`, or
  with debug assertions: the guard's predicate and the definition of a
  shipping candidate change together.
- `xtask` comes to request `fault` (C4, point 3, allows it). A release
  build of the whole workspace then compiles the feature by unification
  and is refused by the guard `[O5: OBSERVED]`, so release recipes build
  by package.
- A toolchain bump changes the harness's result lines or Cargo's records:
  the check then reports MISSING, and 5.3, points 5 and 6, are re-read.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| S1 | DECISION | ADR 0004, C4, point 3 (Working) | 1, 5.2, 5.3, 9 |
| S2 | DECISION | Test strategy, 5.2.3 (S4), 5.4 point 7, 5.5, 7, 8 | 1, 5.3, 5.5, 5.7 |
| S3 | DECISION | `docs/workflow.md` §3b; coding standards rules 1, 15 and 20 | 5.6, 5.7, 7, 10 |
| S4 | OBSERVED | Section 12.1 | 5.2, 5.3, 5.6, 5.7, 8 |
| S5 | OWN | 5.1: the threat model | 5 |

### 12.1 Observed behaviour

Venues: (m) a macOS development machine on Apple silicon; (l) a Linux
x86_64 virtual machine, kernel 6.8. Both with the pinned toolchain
1.100.0, on 2026-12-24, in a scratch workspace holding a package of the
shape of 5.2; on (m) also a second member that requests its `fault`. Each
observation names its venue. The scratch workspace is not kept; each
observation is repeated by the plant or the run named.

- **O1.** `cargo test -p <package> --lib --features fault -- --exact
  <path>` printed `running 1 test`, `test <path> ... ok` and a
  `test result: ok. 1 passed` line, and exited 0. (m, l; run W.)
- **O2.** `cargo build -p <package> --release --features fault
  --message-format=json` exited 101. Standard output held one
  `compiler-message` record of level `error` whose `message` was the
  `compile_error!` text, and ended with `build-finished`, `success`
  false. (m, l; run G.)
- **O3.** The same build without `--features`, with the predicate given
  to the compiler through `RUSTFLAGS`, failed with the same error. (m, l.)
- **O4.** With `debug-assertions = true` in `[profile.release]`, the
  build of O2 succeeded. (m, l; plant P2.)
- **O5.** With a second member requesting the feature, a release build of
  the package alone succeeded and a release build of the whole workspace
  failed with the guard's error. (m.)
- **O6.** The command of O1 with a path that names no compiled test
  printed `running 0 tests` and exited 0. (m, l; plant P6.)
- **O7.** Times: see the table below.
- **O8.** A workspace made of the repository's root manifest, unchanged,
  and the one package under `crates/` resolved and built offline. (l.)
- **O9.** With O4's manifest, `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=false`
  in the environment made the build of O2 fail with the guard's error
  again (m, l); so did the same key in a `--config` value (m).
- **O10.** With a build script that prints the `debug_assertions`
  predicate as a `rustc-cfg`, the build of O2 failed with the compiler's
  own error, "unexpected `--cfg debug_assertions` flag": a build script
  cannot turn the predicate on. (l.)

| Measured (O7) | Venue | Time |
|---|---|---|
| Each of W, N, R and G, into an empty build directory | l | 0.10 s to 0.21 s |
| Ten times the four runs, each into an empty build directory (the self-test's shape) | l | 5.3 s; 157 MiB of scratch, removed |
| Each of W, N, R and G, with the build directory kept | m | 0.2 s to 0.8 s |

These are a stand-in package without the check's own work. The time on
the hosted runner is section 13, Q2.

## 13. Open questions

- **Q1. Windows and macOS runs.** The design has nothing specific to an
  operating system (5.7, point 4), and no hosted runner of either system
  runs the checks today. Measurement: `cargo xtask check-fault` and
  `cargo xtask check-fault --self-test` on a Windows host and on a macOS
  host with the pinned toolchain, recording the exit statuses and the
  printed lines, and Clippy for the three targets. Until then the Windows
  result is UNVERIFIED. Blocks: closing the Windows item (#243). Does not
  block 5.8, point 2, whose required venue is the hosted Linux job.
- **Q2. Time on the hosted runner.** O7 is one development machine.
  Measurement: the two rows' durations in the first hosted run of 5.8,
  point 2, added to the `lint` job's time, against its 15-minute limit and
  the 20 minutes of the test strategy's 5.5. If the two rows pass two
  minutes together, the plants share one scratch build directory per
  feature and profile before the pull request merges. Tracked in #260.
- **Q3. The release recipe.** The release check (#238) must build each
  shipped binary under the profile this specification calls the shipping
  candidate, by package. Decision needed there: the recipe; if it names
  another profile, section 11's second item applies. Tracked in #238.
- **Q4. Configuration outside the commit.** A Cargo configuration file
  above the checkout or in Cargo's home can override a profile, as O9's
  `--config` value did. 5.1, point 2, trusts it on a developer's machine.
  Measurement: on the hosted runner image, list the configuration files
  Cargo reads for the checkout (`bans::cargo_env` finds them) and record
  that none sets a profile. If one does, the check refuses a profile key
  in them, as `check-bans` refuses an `[env]` key. Tracked in #260.

## 14. Review

The review record will be linked here when it exists.
