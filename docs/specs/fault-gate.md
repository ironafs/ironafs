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
is refused; a rule in `check-seams` fixes the gate's form and keeps
feature predicates inside it.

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
2. The entry points are in `src/gate/entry.rs`. `gate.rs` declares it
   once, with these lines, so the compiler lets nothing outside `gate`
   name an entry point `[OWN: privacy makes "through the gate" a fact the
   compiler checks]`:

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

   `cargo nextest run -p ironafs-disk --features fault --profile ci
   --retries 0 --no-tests fail --locked -E
   'test(=gate::tests::check_with_fault_reaches_the_entry_point)'`

   `cargo nextest run -p ironafs-disk --profile ci --retries 0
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
   - the first must succeed and report the library's artifact, in
     `<host>/release` of the target directory. It is the control: without
     it, the second build's failure shows nothing;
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
     passes it on, is kept `[O8]`. The tests are run by `cargo nextest run`
     or `cargo test`. In a test binary started by hand the variable can be
     unset, and a planted build then uses rustup's default toolchain.
6. Four planted tests give the judgement of point 4 a small package. The
   first package is in the form of 5.1, and must pass: without that, a
   fault in the package or in how it is built could pass for a refusal.
   Each of the others is the first with one change to one file. It must be
   refused, for the reason that its test asserts `[O3]`:

   | File | Change | Reason asserted |
   |---|---|---|
   | `entry.rs` | the guard is missing | the build with `fault` succeeded |
   | `Cargo.toml` | `[profile.release]` sets `debug-assertions = true` | the build with `fault` succeeded |
   | `entry.rs` | another `::core::compile_error!`, under `#[cfg(feature = "fault")]`, stands in the guard's place | it failed otherwise than with the guard's error alone |

   In each, the control must succeed.
7. A planted package has no dependency and a `[workspace]` table of its
   own; without one, Cargo takes it for a part of the checkout's
   workspace. It has no lock file, so its builds use `--offline` in place
   of `--locked` `[O5]`. They are isolated as in point 5, and also have a
   fresh Cargo home and run in the root directory, with `--manifest-path`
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
   inner attribute, or as an escape or a raw string, is refused. The two
   are enough for 5.1 and 5.2 `[O9]`. Outside test code, a second
   condition is an attribute of its own; for test code, see point 7;
3. a `gate.rs` without the declaration of 5.1, point 2, or an `entry.rs`
   without the guard of 5.1, point 3, each exactly as written there, once
   and at the file's top level. A visibility or another attribute on
   either is refused, and so is a `cfg` or `cfg_attr` over either whole
   file;
4. in the gate's files, a macro definition, and a module declared outside
   `entry` that is not test code, unless `#[cfg(feature = "fault")]` is its
   one outer attribute. So a module for one system is declared inside
   `entry`, where it may have a condition of its own;
5. in the package, a build script `[OWN: it could set a predicate that no
   rule here reads]`; and the tokens `extern crate`, or a dependency under
   a name other than its package's: either can make `::core` another crate,
   whose macro then takes the guard's place `[O11]`;
6. a workspace that has the package, if `gate.rs` or `gate/entry.rs` of
   its library directory is not among the files read, or if Cargo's target
   directory lies inside the package's directory. The walk over the sources
   (`workspace_files` in `seams.rs`) skips the target directory, so the
   rules would not read a module there `[O12]`;
7. in the gate's files, a `#[cfg(test)]` with another outer attribute
   directly before or after it, whatever the two stand on. The probe and
   its site have `#[cfg(test)]` alone. Test code that needs `fault` or
   another attribute goes in a module under `#[cfg(test)]`, as the tests of
   5.2 do: there `#[cfg(feature = "fault")]` may stand beside `#[test]`
   `[OWN: test code is left out from its `#[cfg(test)]` to the item's end.
   An attribute above that stays, and is read as the next item's. Refusing
   the pair keeps the reader that every crate's check uses unchanged;
   O10]`.

Points 1 to 4 read what remains when test code is left out. Point 7 reads
a gate file before that, and takes for `#[cfg(test)]` what the reader takes
for it, `#[r#cfg(test)]` included. A doc comment is not an attribute here,
since the reader drops it; `#[doc = "..."]` is one.

`check-seams --self-test` plants each refusal. For points 4 and 7 it has at
least these cases, each in a gate file that is right but for them:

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
did not show on macOS `[O7]`:

- a guard narrowed to macOS;
- a `mod entry;` with no condition, whose feature has moved to the guard;
- a function under `#[cfg(any(feature = "fault", target_os = "macos"))]`;
- a function called behind `cfg!(feature = "fault")`.

The rule needs three things that `check-seams` does not have today:

- the string literals, with their spelling. `rust_source` can keep them.
  `check-seams` drops them, and how it reads items, test items among them,
  rests on the string in `extern "C"` being absent. That must still work;
- for this package, what `cargo metadata` says: whether it is there, its
  directory and its library's, its build script, the target directory, and
  its renamed dependencies, which `check-seams` refuses today for pure
  crates only. The files alone cannot tell a package with no file read
  from no package;
- the tokens of the gate's files before test code is left out, for point 7.
  `check-seams` keeps only what remains.

### 5.4 The shipped profile

In the build of every shipped binary, for each target it ships on,
`ironafs-disk` itself is compiled under the `release` profile with debug
assertions off `[OWN: of the builds with the feature, the guard refuses
exactly those without debug assertions]`. The binary's own setting does not
show it: a profile override can turn them on for this package alone
`[O14]`. A shipped build under another profile changes this specification
first. #238 must verify this condition for the build that made the very
file that is shipped; nothing here does.

### 5.5 What is proved, and what is not

| | Proved here | Not proved here |
|---|---|---|
| Target | the host the tests run on | every other target: a committed `[target.<other>]` flag that turns debug assertions on |
| Profile | `release`, as the root manifest sets it | any other profile, `dev` included, and any build with debug assertions on for this package: the guard is silent there |
| Committed Cargo configuration | its effect on the host's `release` build | its effect on any other build |
| Ambient configuration | the variables of 5.2, point 5, have no effect | Cargo configuration files outside the repository are trusted |
| Source | the form of the gate and the guard; outside test code, no feature predicate outside the gate, and only the two of 5.3, point 2, in it | the next paragraph |

**What an honest mistake can still get past.** Fault code with no feature
predicate, in the driver or in `gate.rs` itself, or under
`#[cfg(not(feature = "fault"))]` in the gate; an entry point that
`gate.rs` re-exports, or calls elsewhere than in `check`; a predicate that
a macro of another file makes or drops; a `cfg` that committed compiler
flags set; and a build with debug assertions on for this package: for
another target, under another profile, or by an override given to Cargo.

1. That paragraph and the right column are held by class S review (S4),
   and by the release check on what is shipped (#238).
2. Ambient files are trusted for the builds of the checkout. One that
   turns debug assertions off for `release` can hide a commit that turns
   them on; one that turns them on fails the test on a good checkout
   `[O4]`. The test does not look for such files `[OWN: a refusal would
   fail a developer's harmless profile settings, and the release check
   still reads the binary]`.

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
| "no shipped build compiles `fault`, however it would be selected" | 5.1, point 3, with the condition of 5.4; not by this alone (5.5) | the same test; the release check (#238) |
| "a new fault site cannot bypass the gate" | 5.1, point 2; 5.3; not by these alone (5.5) | the compiler; `check-seams` |

## 10. Tests

Those of 5.2 and the plants of 5.3. Golden vectors, round trips and a fuzz
target do not apply: there is no format and no decoder.

## 11. Revisit if

- C4's trigger for `ironafs-disk`: "a second production driver needs fault
  or crash-point entry points (then a fault-provider crate shared by the
  drivers is reconsidered), the `Disk` driver needs an edge point 3 does
  not list, or #99 closes with the crate still in its gate-only phase."
- `xtask` comes to request `fault`, which C4, point 3, allows and nothing
  here needs. The release build of the whole workspace is then refused.
- The driver needs a build script, which 5.3, point 5, refuses.

## 12. Sources

| Id | Kind | Source | Used in |
|---|---|---|---|
| S1 | DECISION | ADR 0004, C4, point 3 (Working) | 1, 5, 9 |
| S2 | DECISION | Test strategy, 5.2.3 (S4) and 8, point 2 | 1, 2, 5.5 |
| S3 | OBSERVED | O1 to O14, EXECUTED on 2026-12-24 on macOS (Apple silicon) with the pinned toolchain 1.100.0 and nextest 0.9.143; outputs not kept | 5 |

The packages of O1 and O3 to O7 were a `src/lib.rs`, `src/gate.rs` and
`src/gate/entry.rs` in the form of 5.1, with the further parts that O9
names. Unless a line says otherwise, each was built twice, without and with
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
  ran its one test and exited 0. With the name of no compiled test it
  exited 4. The workspace's run, limited to the package's tests, ran only
  the one compiled with `fault` and exited 0. Without `--profile ci` and
  `--locked`, the second step gave the same result.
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
  when `RUSTC_WRAPPER` alone was set empty, and did not run when both
  variables were. A `build.build-dir` in that configuration received the
  compiled library when `CARGO_BUILD_BUILD_DIR` was not set, although
  `--target-dir` was given. With the variable set, that directory was not
  made.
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
- **O9.** The unchanged package of O3 had a further module under `fault`, a
  probe with its site, and both tests of 5.2, points 1 and 2. Its only
  feature predicates were the two attributes of 5.3, point 2, its tests
  included. With warnings as errors it built as O3 says, and `cargo nextest
  run` passed the one test compiled without `fault` and the one compiled
  with it.
- **O10.** In a copy of `xtask`, a trial test gave sources to the function
  of `check-seams` that leaves test code out. Of `#[cfg(feature = "fault")]
  #[cfg(test)] fn helper() {}` before `mod extra;`, the feature's attribute
  and `mod extra;` remained; before the declaration of `entry`, that
  attribute stood twice over `mod entry;`. A trial form of 5.3, point 7,
  refused both, the two attributes in the other order, and the spelling
  `#[r#cfg(test)]`. It accepted `#[cfg(test)]` alone, with doc comments, and
  after an inner attribute, and both gate files of O9.
- **O11.** With a `macro_rules! compile_error` that expands to nothing in
  `src/lib.rs`, before `mod gate;`, a guard written `compile_error!` let
  the build with `fault` through. The guard of 5.1 refused it, there and
  with such a macro in `src/gate.rs`, or reached through a `mod core` in
  either file, `use crate as core` in `entry.rs` or `extern crate self as
  core` in `src/gate.rs`. It let the build through when `::core` became a
  crate that exports such a macro: by `extern crate self as core` in
  `src/lib.rs`, also under `#[cfg(target_os = "macos")]`; by `extern crate
  other as core` there; by a dependency renamed `core`; and by one whose
  library is named `core`.
- **O12.** In the workspace of O2, `check-seams` refused an `include!` in
  the trial package's `src/driver/ops.rs`. With `CARGO_TARGET_DIR` set to
  its `src/driver`, it exited 0.
- **O13.** With `build.target` set to `x86_64-apple-darwin` in the
  package's `.cargo/config.toml`, Cargo run in the package and no
  `--target`, both builds gave O3's results, but the library was in
  `x86_64-apple-darwin/release`. With `--target` and the host it was in
  `aarch64-apple-darwin/release`. So it was with `CARGO_BUILD_TARGET` set
  instead of the file.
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

## 14. Review

The [review record](../reviews/2026-12-24-260-fault-gate-design.md).
