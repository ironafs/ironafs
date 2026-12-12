<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: xtask's test scratch directories under the build's target directory (#177)

Issue [#177](https://github.com/ironafs/ironafs/issues/177). Class I.
xtask's unit tests made their scratch directories in the shared
temporary directory, at names another user could predict, and some
reused a directory already there. Every one now comes from one
test-only helper, `fixture::test_dir`, under the directory Cargo built
the test executable into, as the self-tests' directories already were.
The branch starts from `main` `911c21e4`.

## The change

- **Commits**, all written by `claude-code:claude-opus-5-5`:
  - `d49eb531`: `fixture::test_dir` and its tests (first version, which
    looked for Cargo's `CACHEDIR.TAG` above the test executable);
  - `e4324998`: the seam census self-test builds under the target
    directory (D1 below), and the seam tests use the helper;
  - `d516a316`: every other test site uses the helper;
  - `c45316e8`: `test_dir` uses the test executable's own directory. The
    `CACHEDIR.TAG` search was wrong: Cargo writes the tag only when it
    creates a directory, so with a `CARGO_TARGET_DIR` that already
    existed the search climbed to an outer directory's tag. The helper's
    own `CARGO_TARGET_DIR` test caught it;
  - `fefd737e`: a needless borrow in that test (Clippy);
  - `dc15f595`: fix round 1, below.
- **The helper**, in `crates/xtask/src/fixture.rs` beside `fresh_dir` and
  `remove_dir`. `test_dir(test)` takes `std::env::current_exe()`, puts
  the directory where `fresh_dir` puts a self-test's
  (`<dir>/xtask-self-test/<test>-<pid>`), which removes that exact path
  first, and creates it with a plain create, so a directory that
  reappeared is an error, never reused. `<dir>` is the directory holding
  the test executable. Cargo writes that executable inside the build
  directory it used, wherever `CARGO_TARGET_DIR`, `build.target-dir`,
  `--target-dir` or `--target` put it, so no layout below it is assumed.
  There is no fallback: an executable path that names no directory is an
  error (`find the directory of the test executable`, `NotFound`). No
  dependency was added and no Unix-only call is used.
- **Its tests**, in `crates/xtask/src/fixture/tests.rs`: the directory is
  empty and under the executable's directory, and under an absolute
  `CARGO_TARGET_DIR` when one is set and no separate build directory is
  (fix round 1); two names give two directories; a directory already at
  the path is removed, not reused; the directory is the executable's
  own; and an executable path with no directory fails, tested on the
  inner function with made-up paths, so no process-wide state (the
  environment, the current executable) changes.
- **The sites.** All 37 lines `git grep -n temp_dir -- crates/xtask`
  printed at `911c21e4` now call the helper, none merged into one call,
  except the census self-test (D1). The table is below.

## Decisions and departures

- **D1, controller decision, a named departure from Outcome 2's "the
  self-tests' own code is unchanged".** The census self-test
  (`crates/xtask/src/seams/census/self_test.rs`, run by `check-seams
  --self-test`) made its fixture with `fresh_dir` under the shared
  temporary directory. It now takes the target directory from `cargo
  metadata`, as the other self-tests do (`metadata::load(None, &[])`,
  then `workspace.target_dir`), and passes it to `fresh_dir`, so the
  zero-match criterion holds with no exclusion. It cannot use the
  test-only helper: it is not test-only code. Reason: Outcome 1's
  property, and the issue's premise that the self-tests already avoid
  the shared temporary directory; an exclusion would keep a predictable
  shared-temporary path in shipped code. The issue's comment of
  2026-11-29 raised the contradiction. Its output is unchanged (Evidence).
  `check-seams --self-test` now runs `cargo metadata` once more, before
  the census self-test.
- **Where the directories are.** Under Cargo 1.100 the test executable,
  and so each directory, is at
  `<target>/debug/build/xtask/<hash>/out/xtask-self-test/<test>-<pid>`,
  deeper than the target directory's root. A separate `build.build-dir`
  puts them in that build directory. Under nextest's archive extraction
  they are wherever the executable is extracted; CI uses no archives.
- **What the test cannot see.** The helper's `CARGO_TARGET_DIR` check
  detects a separate build directory only through `CARGO_BUILD_BUILD_DIR`
  in the environment. `build.build-dir` set in a configuration file or by
  `--config` is not seen, and such a run with an absolute
  `CARGO_TARGET_DIR` fails that test (fix round 1's residual).
- **Four tests now clean up.** Four tests named a directory without
  creating it, so they never left one behind; the helper creates it, so
  each removes it at the end: `down_with_no_run_is_noop`
  (`cell/state/tests.rs`), `remove_dir_missing_is_already_removed`
  (`files/tests.rs`), the empty-workspace case in `grants/tests.rs`, and
  the `client-broken` workspace in `deps/pure_source/tests.rs`.
- **The fuzz seed-length test moved too.** It was no `temp_dir` site: it
  used `fresh_dir` on the test executable's directory. It now calls the
  helper, so every test gets its directory from one place (Outcome 2).
- `cell/state/tests.rs`'s names became `cell-state-<name>`, so they
  cannot meet `scratch_with`'s `cell-<test>` in one `cargo test` process.
  The two cell `run_dir` copies (#220, R9) were moved separately; #226
  unifies them.

## Sites

Before at `911c21e4`, after at `dc15f595`. Each "after" calls
`crate::fixture::test_dir` with the name shown, except row 32.

| # | Before | After |
|---|---|---|
| 1 | `abi/tests.rs:665` (`row_of`) | `abi/tests.rs:665`, `abi-row-{name}` |
| 2 | `abi/tests.rs:705` (`fresh_dir(temp_dir, ...)`) | `abi/tests.rs:701`, `abi-row-domains` |
| 3 | `abi/tests.rs:973` (`row_files`, Linux only) | `abi/tests.rs:968`, `abi-{name}` |
| 4 | `bans/canary/tests.rs:323` | `bans/canary/tests.rs:323`, `canary` |
| 5 | `bans/canary/tests.rs:352` | `bans/canary/tests.rs:352`, `canary-up` |
| 6 | `bans/tests.rs:906` | `bans/tests.rs:906`, `snapshot` |
| 7 | `cell/archive/tests.rs:410` (`keyed_run_dir`) | `cell/archive/tests.rs:410`, `cell-archive-{name}` |
| 8 | `cell/archive/tests.rs:2427` (`scratch_with`, from #47) | `cell/archive/tests.rs:2423`, `cell-{test}` |
| 9 | `cell/install/tests.rs:351` (`run_dir`) | `cell/install/tests.rs:351`, `cell-install-{name}` |
| 10 | `cell/pin/tests.rs:33` (`run_dir`) | `cell/pin/tests.rs:33`, `cell-pin-{name}` |
| 11 | `cell/runtime/tests.rs:232` | `cell/runtime/tests.rs:231`, `cell-engine` |
| 12 | `cell/state/tests.rs:18` (`target`) | `cell/state/tests.rs:17`, `cell-state-{name}` |
| 13 | `deps/pure_source/tests.rs:243` (`workspace`) | `deps/pure_source/tests.rs:243`, `pure-source-{name}` |
| 14 | `deps/tests.rs:559` | `deps/tests.rs:559`, `deps-lints` |
| 15 | `deps/tests.rs:675` | `deps/tests.rs:673`, `deps-edition` |
| 16 | `deps/tests.rs:712` | `deps/tests.rs:709`, `deps-tables` |
| 17 | `files/tests.rs:14` (`fresh`) | `files/tests.rs:13`, `files-{name}` |
| 18 | `fixture/tests.rs:12` | `fixture/tests.rs:14`, `fixture` |
| 19 | `fixture/tests.rs:97` | `fixture/tests.rs:98`, `fixture-remove` |
| 20 | `fixture/tests.rs:124` | `fixture/tests.rs:120`, `fixture-tail` |
| 21 | `fixture/tests.rs:142` | `fixture/tests.rs:137`, `fixture-version` |
| 22 | `fixture/tests.rs:170` | `fixture/tests.rs:161`, `fixture-third-party-tail` |
| 23 | `fixture/tests.rs:190` | `fixture/tests.rs:177`, `fixture-shared-dependencies` |
| 24 | `grants/tests.rs:74` (`workspace`) | `grants/tests.rs:74`, `grants-{name}` |
| 25 | `hooks/tests.rs:31` | `hooks/tests.rs:30`, `hook-install` |
| 26 | `hooks/tests.rs:62` | `hooks/tests.rs:59`, `hook-foreign` |
| 27 | `hooks/tests.rs:91` | `hooks/tests.rs:86`, `hook-backup` |
| 28 | `os/pin/tests.rs:63` | `os/pin/tests.rs:63`, `os-pin` |
| 29 | `os/tests.rs:229` | `os/tests.rs:229`, `os-build-script` |
| 30 | `pure/tests.rs:389` | `pure/tests.rs:389`, `pure-package` |
| 31 | `pure/tests.rs:437` | `pure/tests.rs:436`, `pure-configs` |
| 32 | `seams/census/self_test.rs:28` (shipped self-test) | `seams/census/self_test.rs:28`, `fresh_dir(target_dir, "check-seams-census")`, with `seams.rs:1697-1698` passing `cargo metadata`'s target directory (D1) |
| 33 | `seams/tests.rs:639` | `seams/tests.rs:642`, `seam-census-scopes` |
| 34 | `seams/tests.rs:776` (`census_with_library`) | `seams/tests.rs:779`, the case's name |
| 35 | `seams/tests.rs:788` | `seams/tests.rs:791`, `seam-census-inputs` |
| 36 | `wipe/capture/tests.rs:81` | `wipe/capture/tests.rs:81`, `wipe-capture-record` |
| 37 | `wipe/shards/tests.rs:62` | `wipe/shards/tests.rs:62`, `wipe-assembly-shards` |
| + | `seams/tests.rs:533`, the census self-test called with no directory | `seams/tests.rs:532-536`, `seam-census-self-test`, passed to the self-test and removed after |
| + | `fuzz/tests.rs:312-315`, `fresh_dir` on the executable's directory | `fuzz/tests.rs:312`, `fuzz-seed-length` |

Paths are under `crates/xtask/src/`.

## Evidence

- EXECUTED, macOS 27.2.1 arm64, rustc and cargo 1.100.0, 2026-12-05, at
  `dc15f595`: `git grep -n temp_dir -- crates/xtask` printed nothing;
  `cargo xtask check` exit 0 (1,523 tests passed, doc-tests and `cargo deny` ok); `cargo nextest run
  --workspace --retries 0 --no-tests fail` exit 0 (1,523 tests across 20 binaries passed); `cargo
  clippy --all-targets --workspace` with `--target
  x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc`, each exit 0 with no warnings; `cargo fmt
  --all --check` exit 0. At the commit that adds this record: `reuse
  lint` exit 0, 707 of 707 files compliant.
- EXECUTED, same machine, at `dc15f595`: `cargo nextest run -p xtask
  --retries 0 --no-tests fail`, 764 passed; the same with
  `CARGO_TARGET_DIR` set to a fresh, pre-created absolute directory,
  764 passed, the helper's `CARGO_TARGET_DIR` test active and passing,
  and the helper's parent directory found under it
  (`<that directory>/debug/build/xtask/<hash>/out/xtask-self-test`); and
  with `CARGO_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR` both set, the
  fixture tests, 11 passed, the directory in the build directory.
- EXECUTED, same machine, at `c45316e8`: the same `CARGO_TARGET_DIR` run
  with a directory not yet existing, 764 passed; `cargo test -p xtask`,
  764 passed. `fefd737e` and `dc15f595` change one test only.
- EXECUTED, same machine, at `dc15f595` against a `git archive` of
  `911c21e4`: `cargo xtask check-seams --self-test` exit 0 on both, and
  the two outputs are byte-identical (D1).
- EXECUTED, red and green, each restored and green after: `test_dir`
  joining the path itself without `fresh_dir`'s removal fails the
  not-reused test; `build_dir_of` without its empty-directory check
  fails the no-fallback test; the first version's `CACHEDIR.TAG` search
  fails the `CARGO_TARGET_DIR` test with a pre-created directory; the
  fix round 1 run below.
- INSPECTED: no Linux or Windows test run here. The Linux and Windows
  targets were linted only; `row_files` is Linux only, so its tests
  compiled in the Linux Clippy run but did not execute. CI on the pull
  request supplies the hosted Linux test runs and the Windows and macOS
  Clippy runs.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, review mode, with the consistency pass | `glm:glm-5.4`, high | `911c21e4..fefd737e` | PASS, one minor |
| 2 | Verification of fix round 1, review mode | `glm:glm-5.4`, high | `fefd737e..dc15f595` | PASS, no findings |

GLM wrote none of the change. Both runs passed the lane's own did-it-run
gate (served model, completion, nonce echoed); round 1 took 60 turns and
ran off-peak, round 2 took 12 turns. The lane reports no quota headroom
("not reported").

**Round 1's finding.** Minor; origin: pre-existing in the change; kind:
correctness (a test assertion stricter than the helper's contract).
Location `crates/xtask/src/fixture/tests.rs:205-222`
(`test_dir_lies_empty_under_the_directory_cargo_built_the_test_into`).
Verbatim: "Whenever CARGO_TARGET_DIR is absolute the test asserts
canonicalize(dir) starts_with canonicalize(CARGO_TARGET_DIR) (comment: "A
target directory set for this run is the one in use"), but by the
change's own named departure the executable—and therefore test_dir's
directory—lives under build.build-dir when that is configured separately
from the target directory, so the assertion encodes an invariant the
helper deliberately does not provide." Consequence, verbatim: "A
developer or CI job that sets both CARGO_TARGET_DIR=/abs/path and
build.build-dir (a configuration the change explicitly supports) gets a
spurious unit-test failure ("{dir} under {target}" panic) even though
test_dir behaved correctly."

Round 1 judged D1 sound. Its uncertainties: where nextest's archive
extraction puts the executable (recorded as a departure above), and the
directory depth on Windows (no Windows run here, Clippy only).

**Fix round 1** (`dc15f595`, one test only; the helper is unchanged).
The test still always asserts the directory lies under the executable's
own directory; it compares with `CARGO_TARGET_DIR` only when
`CARGO_BUILD_BUILD_DIR` is unset in the test's environment, which Cargo
passes through to the test process. It cannot see `build.build-dir` from
a configuration file or `--config`; the test's comment says so. Evidence
at `dc15f595`, macOS: the fixture tests, 11 passed; `cargo nextest run -p
xtask`, 764 passed, plain and with a fresh `CARGO_TARGET_DIR`; with
`CARGO_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR` both set, the fixture
tests 11 passed, and with the new condition removed the same run failed
that test (10 passed, 1 failed, the directory in the build directory
"under" the target directory), then passed restored; Clippy for the host
and the three targets, no warnings; `cargo fmt --all --check` exit 0.

**Round 2's note**, recorded as a judgement call, not a finding: with
`CARGO_BUILD_BUILD_DIR` set, the test skips the cross-check with
`CARGO_TARGET_DIR`.

## The consistency pass

The round 1 reviewer compared the helper with `fresh_dir` and
`remove_dir` beside it, and each migrated site with its neighbours and
with the self-tests that already used `fresh_dir` under the target
directory. Its one finding is above; it raised no consistency finding.

Written by claude-code:claude-opus-5-5 for the maintainer.
