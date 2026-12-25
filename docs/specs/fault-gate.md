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
[seams specification](seams-and-scheduling.md), 5.9, #99); and the
evidence for what is shipped (5.4, #238).

## 3. The design in short

The module that holds the entry points is compiled only with `fault`, and
is a compile error without debug assertions. One test reaches an entry
point through the gate; another shows that the release build with `fault`
is refused; a rule in `check-seams` fixes the gate's form and keeps
feature predicates inside it.

**The limit.** The gate and its source checks guard against a mistake: an
ordinary edit or configuration that lets `fault` into a release. They do
not guard against someone who writes code or a manifest in order to defeat
them, such as a macro that assembles `extern crate` or a module
declaration. The class S review of `ironafs-disk` holds that (S4).

## 4. Terms

- **Entry point:** a function that makes a fault or a crash point act.
- **Probe:** an entry point of the package's own test build, which only
  reports that it was reached.
- **Guard:** the `compile_error!` of 5.1, point 3.
- **Shipping candidate:** a build under the `release` profile with debug
  assertions off for `ironafs-disk`.

## 5. Specification

### 5.1 The gate

1. The gate is the function `gate::check`, in `src/gate.rs`, which
   `src/lib.rs` declares without a condition. It takes a `Site`. Every call
   of an entry point goes through it: point 2 keeps other files out, and
   within `gate.rs` class S review holds it.
2. The entry points are in `src/gate/entry.rs`. `gate.rs` declares it
   once, with these lines, so the compiler lets nothing outside `gate`
   name an entry point:

   ```rust
   #[cfg(feature = "fault")]
   mod entry;
   ```

3. `entry.rs` holds the guard once, at its top level:

   ```rust
   #[cfg(not(debug_assertions))]
   ::core::compile_error!("ironafs-disk: `fault` is compiled without debug assertions");
   ```

   Its path keeps out a macro of the same name `[O11]`. It depends on the
   predicate, so it answers a command-line selection, feature unification
   and a flag given to the compiler alike `[O1]`.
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
3. Each of the two has a named step of its own, since a request for `fault`
   by `xtask` compiles the second out of the workspace's run. The two
   workflows that run the workspace's tests, `ci.yml` and `ci-main.yml`,
   run beside them:

   `cargo nextest run -p ironafs-disk --lib --features fault --profile ci
   --retries 0 --no-tests fail --locked -E
   'test(=gate::tests::check_with_fault_reaches_the_entry_point)'`

   `cargo nextest run -p ironafs-disk --lib --profile ci --retries 0
   --no-tests fail --locked -E
   'test(=gate::tests::check_without_fault_fires_nothing)'`

   `cargo xtask check` runs both without `--profile ci` and `--locked`, as
   it runs the workspace's tests. If a test is renamed or not compiled, its
   step fails `[O2]`.
4. `release_build_with_fault_is_refused`, a unit test of `xtask`, runs
   two builds of the checkout with Cargo's JSON messages, `cargo build -p
   ironafs-disk --release --locked --target <host>`, without and then with
   `--features fault`. `<host>` is the host that `rustc -vV` names; the
   option wins over a configured target `[O13]`:
   - the first, the control, must succeed and report the library's
     artifact, in `<host>/release` of the target directory;
   - the second must fail, with exactly one error message. That message
     is the guard's text, from the library of `ironafs-disk`.

   A line that is not JSON, or a last record that is not a
   `build-finished` agreeing with the exit status, fails the test. A
   refusal says which it was: the control failed, or was for another
   target; the build with `fault` succeeded; or it failed otherwise than
   with the guard's error alone.
5. The builds of point 4 use:
   - a fresh directory under the target directory, as Cargo's target
     directory and as its build directory `[O6]`;
   - no compiler wrapper: `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER`
     are set empty, since one left unset can still come from a Cargo
     configuration file `[O6]`;
   - an environment without the other names of
     `pure::CLEARED_ENVIRONMENT`, `CARGO_ENCODED_RUSTFLAGS`,
     `CARGO_BUILD_WARNINGS` and every variable that starts with
     `CARGO_PROFILE_` or `CARGO_TARGET_` (on Windows, in any letter case);
   - the toolchain that runs the test: `RUSTUP_TOOLCHAIN`, in which rustup
     passes it on to `cargo nextest run` and `cargo test`, is kept `[O8]`.
6. Four planted tests give the judgement of point 4 a small package. The
   first package is in the form of 5.1, and must pass: without that, a
   fault in the package or in how it is built could pass for a refusal.
   Each of the others is the first with one change to one file. Its control
   must succeed, and it must be refused for the reason asserted `[O3]`:

   | File | Change | Reason asserted |
   |---|---|---|
   | `entry.rs` | the guard is missing | the build with `fault` succeeded |
   | `Cargo.toml` | `[profile.release]` sets `debug-assertions = true` | the build with `fault` succeeded |
   | `entry.rs` | another `::core::compile_error!`, under `#[cfg(feature = "fault")]`, stands in the guard's place | it failed otherwise than with the guard's error alone |

7. A planted package has no dependency and a `[workspace]` table of its own.
   It has no lock file, so its builds use `--offline` in place of `--locked`
   `[O5]`. They are isolated as in point 5, and also have a fresh Cargo home
   and run in the root directory, with `--manifest-path`
   `[OWN: Cargo reads configuration from its home, from the directory it
   runs in and from every one above, so a home of its own alone does not
   keep out a developer's profile settings; O4]`. The root directory is
   `/`, or on Windows the root of the drive that holds the package; a
   `.cargo` in it is still read. The paths of the manifest, the target and
   build directories and the Cargo home are absolute.

### 5.3 The source rule

`check-seams` reads every crate's source, refuses links, `#[path]` and
`include!`, and leaves test code out. The gate's files are the library
directory's `gate.rs` and the files under its `gate/`. For `ironafs-disk`
it also refuses:

1. the tokens `feature` and `=` in any other file. So the driver cannot
   put code behind this feature or another one;
2. in the gate's files, those tokens anywhere but in these two attributes,
   each exactly as written here:

   ```rust
   #[cfg(feature = "fault")]
   #[cfg(not(feature = "fault"))]
   ```

   So the feature in `any(...)`, `all(...)`, `cfg!`, `cfg_attr` or an
   inner attribute is refused. The two are enough for 5.1 and 5.2 `[O9]`.
   Outside test code, a second condition is an attribute of its own;
3. a `gate.rs` without the declaration of 5.1, point 2, or an `entry.rs`
   without the guard of 5.1, point 3, each exactly as written there, once
   and at the file's top level, with no visibility or other attribute; a
   library root that does not declare `mod gate;` once at its top level, or
   has a `cfg` or `cfg_attr` on that declaration; and a `cfg` or `cfg_attr`
   over any of the three whole files `[OWN: without the gate module the
   guard is not compiled, and a test on another system does not show it]`;
4. in the gate's files, a module declared outside `entry` that is not test
   code, unless `#[cfg(feature = "fault")]` is its one outer attribute. So
   a module for one system is declared inside `entry`, where it may have a
   condition of its own;
5. in the package, a build script `[OWN: it could set a predicate that no
   rule here reads]`, and a dependency of any kind that Cargo exposes to
   Rust as `core`, by its package's name, a rename or its library's name:
   its macro could take the guard's place `[O11; Q3]`;
6. a library root other than the package's `src/lib.rs`, and a file that the
   library reaches outside test code, the root included, but that points 1
   to 4 did not read, since the walk over the sources skips some paths,
   such as Cargo's target directory `[O12]`. So those points read the whole
   library, as its `mod` declarations give it;
7. in the gate's files, a `#[cfg(test)]` with another outer attribute
   directly before or after it, whatever the two stand on. The probe and
   its site have `#[cfg(test)]` alone. Test code that needs `fault` or
   another attribute goes in a module under `#[cfg(test)]`, as the tests of
   5.2 do: there `#[cfg(feature = "fault")]` may stand beside `#[test]`
   `[OWN: test code is left out from its `#[cfg(test)]` on, so an attribute
   above it stays and is read as the next item's; O10]`.

Points 1 to 4 read what remains when test code is left out, point 7 reads a
gate file before that, and point 5 reads no source. A doc comment is not an
attribute here, since the reader drops it.

`check-seams --self-test` plants each refusal: in the library root, both a
condition on `mod gate;` and one over the whole file; for point 5, all three
ways to the name `core`; for point 6, a root in `benches/` and a module in
the target directory. For points 4 and 7 it has at least these cases, each
in a gate file that is right but for them:

| Text | Result |
|---|---|
| `#[cfg(feature = "fault")]`, `#[cfg(test)]`, `fn helper() {}`, then `mod extra;` | refused by point 7 |
| the same with the two attributes in the other order | refused by points 4 and 7 |
| `#[cfg(feature = "fault")]`, `#[cfg(test)]`, `fn helper() {}`, then the declaration of `entry` | refused by points 3 and 7 |
| `#[cfg(test)]`, `fn helper() {}`, then the declaration of `entry` | accepted |
| `#[cfg(test)]`, `fn helper() {}`, then `mod extra;` | refused by point 4 |
| `#[cfg(feature = "fault")]`, then `mod extra;` | accepted |
| `#[cfg(feature = "fault")]` and `#[cfg(target_os = "linux")]`, in either order, then `mod extra;` in `gate.rs` | refused by point 4 |
| `#[cfg(target_os = "linux")]`, then `mod extra;` in `entry.rs` | accepted |
| a test module that holds `#[cfg(feature = "fault")]`, `#[test]` and a function | accepted |

Four more of its cases are mistakes that the two builds of 5.2, point 4,
did not show on macOS `[O7]`: a guard narrowed to macOS; a `mod entry;` with
no condition, whose feature has moved to the guard; a function under
`#[cfg(any(feature = "fault", target_os = "macos"))]`; and one called behind
`cfg!(feature = "fault")`.

The rule needs three things that `check-seams` does not have today:

- the string literals, with their spelling. `rust_source` can keep them.
  `check-seams` drops them, and how it reads items, test items among them,
  rests on the string in `extern "C"` being absent. That must still work;
- for this package, its library root, its build script and the names of its
  resolved dependencies in Rust, from `cargo metadata`, and the files that
  the library reaches, which the census of `check-seams` follows;
- for point 7, the tokens of the gate's files before test code is left out.

### 5.4 What is shipped

In the build of every shipped binary, for each target it ships on,
`ironafs-disk` itself is compiled under `release`, without `fault` and with
debug assertions off `[OWN: of the builds with the feature, the guard
refuses exactly those without debug assertions]`. The binary's own setting
does not show it: an override can turn them on for this package alone
`[O14]`. Another shipped profile changes this specification first.

Nothing here shows that condition. #238 must prove, for each shipped target,
in a way that it settles (Q2):

- how the release was built: its invocation, and that `fault` and
  `debug_assertions` were both off in effect, compiler flags and environment
  included, in the `ironafs-disk` unit linked into the binary;
- that this is evidence about the shipped bytes, bound to them by digest;
- apart from that, that the entry points are absent from the binary (test
  strategy, section 8, point 2).

### 5.5 What is proved, and what is not

The two builds of 5.2, point 4, show one thing: on the host that runs them,
under the configuration in effect there, the checkout's release build of
`ironafs-disk` succeeds, and with `fault` is refused. The variables of 5.2,
point 5, have no part in it. The source rule shows that every build of the
library compiles the gate, the form of the gate and the guard, and that
outside test code no other feature predicate stands in the library.

**What a mistake can still get past them:**

- a build with debug assertions on for this package: for another target,
  under another profile, or by an override given to Cargo. The guard is
  silent there, and 5.4 answers it;
- a Cargo configuration file outside the repository, which is trusted. One
  that turns debug assertions off for `release` can hide a commit that turns
  them on; one that turns them on fails the test on a good checkout `[O4]`;
- fault code with no feature predicate, or under
  `#[cfg(not(feature = "fault"))]` in the gate; an entry point that
  `gate.rs` re-exports, or calls elsewhere than in `check`; a predicate that
  a macro makes or drops; and a `cfg` that committed compiler flags set.
  Class S review holds these (S4), and the check of the shipped binary.

## 6. Arithmetic

Not applicable: nothing is computed.

## 7. Errors and failure

Each failure is a failed test or a refusal by `check-seams`; a build that
cannot start fails its test. No exit status is added.

## 8. Security

The danger is a false pass by mistake: a change weakens the gate while the
tools report truthfully. 5.2 and 5.3 answer it, within 5.5 and the limit of
section 3.

## 9. How the invariants are kept

| Quoted | Kept by | Fails if broken |
|---|---|---|
| "an allowed build that reaches an entry point through the gate" | 5.1, points 1 and 2 | the step of 5.2, point 3 |
| "the rejection of a shipping candidate that compiles `fault`, even one that no forbidden request selected" | 5.1, point 3 | `release_build_with_fault_is_refused`, for the checkout on the host (5.5) |
| "no shipped build compiles `fault`, however it would be selected" | 5.4, with 5.1, point 3 | the evidence of 5.4 (#238); no test here |
| "a new fault site cannot bypass the gate" | 5.1, point 2; 5.3; within `gate.rs`, class S review | the compiler; `check-seams`; for calls within `gate.rs`, no check |

## 10. Tests

Those of 5.2 and the plants of 5.3. Golden vectors, round trips and a fuzz
target do not apply: there is no format and no decoder.

## 11. Revisit if

- One of ADR 0004's triggers for `ironafs-disk` fires (C4, the revisit line
  for point 3).
- `xtask` comes to request `fault`, which C4, point 3, allows and nothing
  here needs. The release build of the whole workspace is then refused.
- The driver needs a build script, which 5.3, point 5, refuses.

## 12. Sources

| Id | Kind | Source | Used in |
|---|---|---|---|
| S1 | DECISION | ADR 0004, C4, point 3 (Working) | 1, 5, 9 |
| S2 | DECISION | Test strategy, 5.2.3 (S4) and 8, point 2 | 1, 3, 5.4, 5.5 |
| S3 | OBSERVED | O1 to O14, EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain 1.100.0 and nextest 0.9.143; outputs not kept | 5 |

The packages of O1 and O3 to O7 were a `src/lib.rs`, `src/gate.rs` and
`src/gate/entry.rs` in the form of 5.1; all but O3's had the further parts
that O9 names. Unless a line says otherwise, each was built twice, without and with
`--features fault`, as in 5.2, points 5 and 7: run in `/`, with a fresh
Cargo home, and with `CARGO_BUILD_BUILD_DIR` set to the fresh `<dir>`:
`cargo build --release --message-format=json --offline --target-dir <dir>
--manifest-path <package>/Cargo.toml`. O2, O3 and O11 to O14 had the guard
as 5.1 has it; in the others it was written `compile_error!`, without the
path. O3 and O13 add `--target aarch64-apple-darwin`, the host, except
where O13 says otherwise.

- **O1.** With the guard, the build with `fault` exited 101. Its JSON
  messages held one of level `error`, the guard's text, from the package's
  `lib` target, and ended in `build-finished` with `success` false. The
  build without exited 0. The predicate passed in `RUSTFLAGS` gave the same
  error. In a copy of this workspace, built there with `--locked`, a trial
  `ironafs-disk` with driver code and a dependency on `ironafs-cache`
  failed the same way with `--features fault`, and in a build where
  another member asked for the feature; it built without it.
- **O2.** In a copy of this workspace with a trial `ironafs-disk`, whose
  `fault` `xtask` requested, each step of 5.2, point 3, as written there,
  ran its one test, in the library's test binary, and exited 0, also without
  `--profile ci` and `--locked`. With the name of no compiled test it exited
  4. So it did with the unit test renamed and an integration test that had
  its name; without `--lib`, that test ran and the step exited 0. The
  workspace's run, limited to the package's tests, ran only the one compiled
  with `fault` and exited 0.
- **O3.** The unchanged package exited 0 without `fault`, and 101 with it,
  with the guard's text as its one error. The control of each of the three
  plants, each made from it by the one change of 5.2, point 6, exited 0.
  With `fault`, the first and the second exited 0; the third exited 101
  with the other text as its one error. With that error under no condition
  the results were the same: `src/gate/entry.rs` is not compiled without
  `fault`. At the top level of `src/gate.rs` or `src/lib.rs` instead, that
  error made the control exit 101.
- **O4.** The second plant, whose manifest turns debug assertions on,
  gave the guard's error again when an environment variable turned them
  off, when the `config.toml` of its Cargo home did, and when a
  `.cargo/config.toml` in a directory above the package did, with a fresh
  Cargo home and Cargo run in the package. Run in `/`, that last case
  built with exit 0. A Cargo home that turned them on let the good package
  build with `fault`. So did a custom profile, and a `[target.<host>]` flag
  in the package's own `.cargo/config.toml`, with Cargo run in the package;
  there a flag for another target went unseen.
- **O5.** With `--locked` added, a package with no lock file exited 101 in
  both builds: Cargo "cannot create the lock file". Below another
  workspace's root, a package without its own `[workspace]` table exited
  101 in both; with the table it built.
- **O6.** A `build.rustc-workspace-wrapper` in Cargo's configuration ran
  when `RUSTC_WRAPPER` alone was set empty, and not when both variables
  were. A `build.build-dir` there received the compiled library in spite of
  `--target-dir`, but not with `CARGO_BUILD_BUILD_DIR` set.
- **O7.** With each of the four mistakes of 5.3, the build without `fault`
  exited 0 and the build with it failed with the guard's error alone. The
  build without it compiled the entry point in the second (Cargo's
  dependency file named `entry.rs`), and its library held the function's
  symbol, marked `#[inline(never)]`, in the third and the fourth. A guard
  narrowed to Linux (`target_os = "linux"`) let the build with `fault`
  through.
- **O8.** In a test run by `cargo nextest run`, and in one run by `cargo
  test`, in a package that pins the toolchain, `RUSTUP_TOOLCHAIN` was set
  and `cargo` run in `/` was the pinned version. With the variable removed,
  `cargo` run in `/` was another version, rustup's default.
- **O9.** A package like the unchanged one of O3, but with the older guard,
  had a further module under `fault`, a probe with its site, and both tests
  of 5.2, points 1 and 2. Its only feature predicates were the two
  attributes of 5.3, point 2. With warnings as errors the build without
  `fault` exited 0 and the one with it gave the guard's error alone, and
  `cargo nextest run` passed the one test that each compiles.
- **O10.** In a copy of `xtask`, a trial test gave sources to the function
  of `check-seams` that leaves test code out. Of `#[cfg(feature = "fault")]
  #[cfg(test)] fn helper() {}` before `mod extra;`, the feature's attribute
  and `mod extra;` remained; before the declaration of `entry`, that
  attribute stood twice over `mod entry;`. A trial form of 5.3, point 7,
  refused both, and the two attributes in the other order. It accepted
  `#[cfg(test)]` alone or with doc comments, and both gate files of O9.
- **O11.** With a `macro_rules! compile_error` that expands to nothing in
  `src/lib.rs`, before `mod gate;`, a guard written `compile_error!` let
  the build with `fault` through. The guard of 5.1 refused it, there and
  with such a macro in `src/gate.rs` or behind a `mod core`. It let the
  build through when `::core` became a crate that exports such a macro: a
  dependency renamed `core`, one whose library is named `core`, or an
  `extern crate ... as core` in `src/lib.rs`.
- **O12.** In the workspace of O2, `check-seams` refused an `include!` in
  the trial package's `src/driver/ops.rs`. With `CARGO_TARGET_DIR` set to
  its `src/driver`, it exited 0.
- **O13.** With `build.target` set to `x86_64-apple-darwin` in the
  package's `.cargo/config.toml`, and Cargo run in the package without
  `--target`, both builds gave O3's results, but the library was in
  `x86_64-apple-darwin/release`. With `--target` and the host it was in
  `aarch64-apple-darwin/release`, also with `CARGO_BUILD_TARGET` set.
- **O14.** A binary package that requests `fault` of `ironafs-disk` was
  refused under `release`. With `--config
  profile.release.package.ironafs-disk.debug-assertions=true` it built, had
  debug assertions off itself, and reached the entry point; Cargo's JSON
  message for the library gave `debug_assertions` true and the feature
  `fault`. Without that option, the two builds of `ironafs-disk` alone gave
  O3's results.

## 13. Open questions

- **Q1. Other systems.** CI runs the tests on Linux only. On macOS and
  Windows the tests of 5.2 are UNVERIFIED until they run there (coding
  standards rule 15), the letter case of 5.2, point 5, and the root
  directory of point 7 among them. Tracked in #243.
- **Q2. Cargo's messages.** Whether Cargo's JSON messages show a predicate
  that a compiler flag sets is UNVERIFIED. It blocks #238, not this page.
- **Q3. A package named `core`.** Which name `cargo metadata` gives a
  dependency on one is UNVERIFIED. O11 built the other two ways only. It is
  measured with the pinned toolchain before the code of #260 merges.

## 14. Review

The [review record](../reviews/2026-12-24-260-fault-gate-design.md).
