<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The fault gate

Status: draft (2026-12-24). Raised in issue #260.

Kind: procedure. Class: S: the test strategy makes the fault feature's
definition, and any change to what enables it, class S (S4).

## 1. What this implements

ADR 0004, C4 (**Working**), point 3:

> - no shipped build compiles `fault`, however it would be selected.
>   The fault-feature pull request's checks (S4) show both an
>   allowed build that reaches an entry point through the gate and
>   the rejection of a shipping candidate that compiles `fault`, even
>   one that no forbidden request selected; how is S4's.

> A route that selects the feature other than by another crate's
> request is part of the gate's design, which S4 settles.

The [test strategy](testing.md), 5.2.3, S4:

> Fault and crash-point entry points in a production driver exist only
> behind one Cargo feature, off by default, reached through one gate
> function, so a new fault site cannot bypass the gate.

## 2. Scope

Covered: the gate in `ironafs-disk`, and what shows that it holds. Left
out: who may request `fault`, and its declaration and default
(`check-deps`; C4, point 3); the driver and its real entry points (the
[seams specification](seams-and-scheduling.md), 5.9, #99); and the check
over the release build of every shipped binary (test strategy, section 8,
point 2, #238), which stays the independent evidence for what is shipped.

## 3. The design in short

The module that holds the entry points is compiled only with `fault`, and
is a compile error without debug assertions. One test reaches an entry
point through the gate; another shows that the release build with `fault`
is refused; a rule in `check-seams` keeps feature predicates inside the
gate. There is no command of its own: C4, point 3, asks for none.

## 4. Terms

- **Entry point:** a function that makes a fault or a crash point act.
- **Probe:** an entry point of the package's own test build, which only
  reports that it was reached.
- **Guard:** the `compile_error!` of 5.1, point 3.
- **Shipping candidate:** a build under the `release` profile (5.4).

## 5. Specification

### 5.1 The gate

1. The gate is the function `gate::check`, in `src/gate.rs`. It takes a
   `Site` and is the only way to an entry point.
2. The entry points are in `src/gate/entry.rs`, declared in `gate.rs` as
   a private module under `#[cfg(feature = "fault")]`, so the compiler
   lets nothing outside `gate` name one `[OWN: privacy makes "through the
   gate" a fact the compiler checks]`.
3. `entry.rs` holds the guard, a `compile_error!` under
   `#[cfg(not(debug_assertions))]` with no other condition. It depends on
   the predicate, not on what selected it, so it answers a command-line
   selection, feature unification and a flag given to the compiler alike
   `[O1]`.
4. Without `fault`, `gate::check` returns `None` for every `Site`.
5. The package may have dependencies (C4, point 3, the driver phase):
   nothing here copies it or needs it to stand alone.

### 5.2 The tests

1. `gate::tests::check_with_fault_reaches_the_entry_point`, compiled only
   with `fault`: the gate, given the probe's site, returns a value that
   only the probe makes.
2. `gate::tests::check_without_fault_fires_nothing`, compiled only without
   it: the gate returns `None` for every `Site`. The list of sites is made
   by a `match` with no wildcard, so a new site left out does not compile.
   It runs with the workspace's tests.
3. The test of point 1 has a named step of its own, in `cargo xtask check`
   and in the CI job that runs the workspace's tests:

   `cargo nextest run -p ironafs-disk --features fault --retries 0
   --no-tests fail --locked -E
   'test(=gate::tests::check_with_fault_reaches_the_entry_point)'`

   If the test is renamed or not compiled, the step fails `[O2]`.
4. `release_build_with_fault_is_refused`, a unit test of `xtask`, runs
   two builds of the checkout with Cargo's JSON messages, `cargo build -p
   ironafs-disk --release --locked`, without and then with
   `--features fault`:
   - the first must succeed and report the library's artifact. It is the
     control: without it, the second build's failure shows nothing;
   - the second must fail, with exactly one error message. That message
     is the guard's text, from the library of `ironafs-disk`.

   A line that is not JSON, or a last record that is not a
   `build-finished` agreeing with the exit status, fails the test.
5. The builds of point 4 use a fresh directory under the target directory,
   no compiler wrapper, and an environment without
   `pure::CLEARED_ENVIRONMENT`, `CARGO_ENCODED_RUSTFLAGS`,
   `CARGO_BUILD_TARGET`, `CARGO_BUILD_WARNINGS` and every variable that
   starts with `CARGO_PROFILE_` or `CARGO_TARGET_`. They keep the
   toolchain that runs the test.
6. Three planted tests give the judgement of point 4 a package of a few
   lines, with no dependency, which it must refuse `[O3]`: the guard is
   missing; `[profile.release]` sets `debug-assertions = true`; the build
   fails with another error than the guard's.

### 5.3 The source rule

`check-seams` reads every crate's source, refuses links, `#[path]` and
`include!`, and leaves test code out. In `ironafs-disk` it also refuses:

1. the tokens `feature` and `=` in a file other than the library
   directory's `gate.rs` and the files under its `gate/`. So the driver
   cannot put code behind this feature or another one;
2. in the gate's files, those tokens followed by anything but the string
   `fault` as written, with no escape;
3. a workspace that has the package but no `feature = "fault"` in the
   gate's files: then the rule read nothing.

`check-seams --self-test` plants each of the three.

### 5.4 The shipped profile

Every shipped binary is built under the `release` profile with debug
assertions off, for each target it ships on `[OWN: the guard refuses
exactly the builds without debug assertions]`. A shipped build under
another profile changes this specification first. That a shipped file was
built so is the release check's to show (#238).

### 5.5 What is proved, and what is not

| | Proved here | Not proved here |
|---|---|---|
| Target | the host the tests run on | every other target: a guard narrowed to one system, or a committed `[target.<other>]` flag that turns debug assertions on |
| Profile | `release`, as the root manifest sets it | any other profile, `dev` included, and any with debug assertions on: the guard is silent there |
| Committed Cargo configuration | its effect on the host's `release` build | its effect on any other build |
| Ambient configuration | the variables of 5.2, point 5, have no effect | Cargo configuration files outside the repository are trusted |
| Source | no feature predicate outside the gate | an entry point in the gate's files with no predicate; a predicate made by a macro; a `cfg` that a build script sets |

1. What the right column names is held by class S review (S4), and by the
   release check on what is shipped (#238).
2. Ambient files are trusted because they can hide only one defect here:
   a commit that turns debug assertions on for `release`, on a machine
   whose own configuration turns them off again `[O4]`. The test does not
   look for such files `[OWN: a refusal would fail a developer's harmless
   profile settings, and the release check still reads the binary]`.

## 6. Arithmetic

Not applicable: nothing is computed.

## 7. Errors and failure

Each failure is a failed test or a refusal by `check-seams`; a build that
cannot start fails its test. No exit status is added.

## 8. Security

The danger is a false pass: the author of a change weakens the gate while
the tools report truthfully. 5.2 and 5.3 answer it, within 5.5. Whoever
can change the tests, the workflow or the toolchain, or write the checkout
while they run, can make any test pass: no check here answers them.

## 9. How the invariants are kept

| Quoted | Kept by | Fails if broken |
|---|---|---|
| "an allowed build that reaches an entry point through the gate" | 5.1, points 1 and 2 | the step of 5.2, point 3 |
| "the rejection of a shipping candidate that compiles `fault`, even one that no forbidden request selected" | 5.1, point 3 | `release_build_with_fault_is_refused`, which selects it on the command line |
| "no shipped build compiles `fault`, however it would be selected" | 5.1, point 3, with 5.4; not by this alone (5.5) | the same test; the release check (#238) |
| "a new fault site cannot bypass the gate" | 5.1, point 2; 5.3 | the compiler; `check-seams` |

## 10. Tests

Those of 5.2 and the plants of 5.3. Golden vectors, round trips and a fuzz
target do not apply: there is no format and no decoder.

## 11. Revisit if

- C4's trigger for `ironafs-disk`: "a second production driver needs fault
  or crash-point entry points (then a fault-provider crate shared by the
  drivers is reconsidered), the `Disk` driver needs an edge point 3 does
  not list, or #99 closes with the crate still in its gate-only phase."
- `xtask` comes to request `fault`, which C4, point 3, allows and nothing
  here needs. A build of the whole workspace then turns the feature on:
  its release build is refused, and the test of 5.2, point 2, needs a step
  of its own.

## 12. Sources

| Id | Kind | Source | Used in |
|---|---|---|---|
| S1 | DECISION | ADR 0004, C4, point 3 (Working) | 1, 5, 9 |
| S2 | DECISION | Test strategy, 5.2.3 (S4) and 8, point 2 | 1, 2, 5.5 |
| S3 | OBSERVED | O1 to O4, EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain 1.100.0 and nextest 0.9.143; outputs not kept | 5 |

- **O1.** A small package with the guard failed its `release` build with
  that one error, with `--features fault` and with the predicate passed in
  `RUSTFLAGS`. A trial `ironafs-disk` with driver code and a dependency on
  `ironafs-cache` failed the same way with `--features fault`, and in a
  build of a workspace where another member asked for the feature; it
  built without it.
- **O2.** On that trial package the step of 5.2, point 3, ran one test and
  exited 0; with the name of no compiled test it exited 4.
- **O3.** The first two plants built with exit 0; the third failed with
  the other text. Each took under 0.4 s.
- **O4.** With the second plant, an environment variable that turned debug
  assertions off brought the guard's error back. A `[target.<host>]` flag
  or a custom profile that turned them on let the build through; a flag
  for another target went unseen.

## 13. Open questions

- **Q1. Other systems.** CI runs the tests on Linux only. On macOS and
  Windows the tests of 5.2 are UNVERIFIED until they run there (coding
  standards rule 15). Tracked in #243.

## 14. Review

The review record will be linked here when it exists.
