<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the cell-name fuzz target and the configuration file-cap seeds (#249)

Issue [#249](https://github.com/ironafs/ironafs/issues/249). Class I. It
adds `ironafs-config_cell_name` over `CellName::new`, a shared assertion
helper and four named stable seed tests in `ironafs-config`, two
cell-name seeds (254 and 255 bytes) and two `ironafs-config_syntax`
seeds (262,144 and 262,145 bytes). Its contract is `config-syntax.md`
10.4 and D9 as #245 sets them; the branch is stacked on #245's reviewed
head `d004a1fe`, on `main` `19efd035`.

## The change

- **Commit:** `3600fab0`, written by `codex:gpt-6.2-sol` (high effort,
  codex CLI).
- **Paths:** `crates/ironafs-config/tests/it/{cell_name,cell_name_invariants,invariants,main,seed_replay,syntax}.rs`,
  `fuzz/Cargo.toml`, `fuzz/fuzz_targets/ironafs-config_{cell_name,syntax}.rs`,
  `fuzz/seeds/ironafs-config_cell_name/{name-at-cap-with-final-dot,name-over-cap-with-final-dot}`,
  `fuzz/seeds/ironafs-config_syntax/{file-at-cap,file-over-cap}`. No
  production code changed. The generated file-cap integration test is
  replaced by the two seed replays, which assert the same outcomes and
  more.
- **The closed duplicate #286** asked also for an `engine_limit` entry,
  more seeds and specification edits. #249 and #245 assign
  registry-driven bounds to #45 and the specification to #245, so the
  change follows #249; the other boundaries already have unit tests.

## Evidence

- EXECUTED by the implementer, macOS arm64, 2026-12-05: each of the four
  named stable tests failed on its outcome assertion against a
  deliberately wrong helper, with every fixture present, and passes with
  the real one; in `fuzz/`, fmt, Clippy with warnings denied,
  `cargo deny check bans licenses sources` and `cargo fuzz build` pass;
  `cargo fuzz run` of the cell-name pair at `-max_len=255` and the
  syntax pair at `-max_len=262145`, exit 0.
- EXECUTED by the controller at `3600fab0`: `cargo nextest run --locked
  -p ironafs-config` 112 passed, including the four named cases;
  workspace Clippy with all targets, no warnings; `cargo xtask fuzz`
  34 seeds of 4 targets ran clean; `cargo xtask fuzz --self-test` passed;
  `cargo fmt --check` passed.
- Linux: see Landing below.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `glm:glm-5.4`, high | `d004a1fe..3600fab0`, every path but the two 256 KiB syntax seeds, which it checked by size, line count and byte alphabet | PASS, no findings |

Zhipu wrote none of the change. The lane read a frozen clone; it ran
off-peak and reports no quota headroom ("not reported"). A first launch
over the whole range was stopped by the controller before it reviewed
anything, because the two large seeds put the diff over the lane's size
limit; only the scoped relaunch counts.

## The consistency pass

The reviewer's inventory (13 paths) matches the controller's. Named
departures, judged justified: the cell-name helper returns
`Result<Result<CellName, CellNameError>, String>`, where the syntax
helper panics: the outer error describes a broken invariant, which the
property-test closures and the fuzz target report, and the inner value
is the constructor's outcome, which the seed replays assert; the four
seed replays assert exact outcomes where the neighbouring replays assert
only the invariants, as the issue's acceptance evidence asks; their
names say what they check.

## Noted

`config-syntax.md` 10.4 says an integration test builds the file-cap
files today. After this change the seeds are tracked and the generator
still builds a file at the cap in `syntax.rs`, so the sentence stays
true; the pull request that lands this states it.

## Landing

- **Merges of `main`.** #245 landed as `5916a9ab`. Merging it
  (`4951fcb4`) conflicted only in `docs/reviews/README.md`, where
  `main`'s #245 row met the branch's copy of it; the branch's file was
  kept, and the tree was unchanged. #319 (`7cd9c3e6`), #247
  (`fc71167e`) and #248 (`06cb2b80`) landed next. Merging them
  (`8d49471a`) conflicted only in `docs/reviews/README.md`, resolved by
  keeping both sides with #247's and #248's rows first; `fuzz/Cargo.toml`
  merged cleanly, and this change adds no dependency, so
  `fuzz/Cargo.lock` is unchanged. EXECUTED: every other file of the
  change is byte-identical to the reviewed `bfb2d963`, and in the two
  shared files this change adds exactly what it added before.
- **Whole-change read (step 8, `main` merged after review began).**
  `glm:glm-5.4`, high, fresh session, base `5916a9ab`, head `4951fcb4`,
  tree `7f87d563d099e37ef9ecec69a03286df4a41660b`, every path but the
  two 256 KiB syntax seeds (sizes EXECUTED: 262,144 and 262,145 bytes):
  FAIL on one minor, no code finding. This record's consistency-pass
  paragraph gave the cell-name helper's return type as
  `Result<(), String>`; it is `Result<Result<CellName, CellNameError>,
  String>` (`cell_name_invariants.rs:14`). `origin:` pre-existing;
  `kind:` editorial. **Fixed** in this record, as the paragraph above
  now reads. Only an editorial minor was found, so the stop rule applies:
  fixed, recorded, no further round.
- **Merge-resolution read.** `glm:glm-5.4`, high, fresh session,
  `06cb2b80..2388ff9f` restricted to the two shared files and this
  record, with both sides' diffs and the code the record describes:
  no defect in the merge or the corrected paragraph; one editorial
  minor, confirmed: the Evidence line pointed here for the Linux run,
  which this section did not record. `origin:` introduced by
  `2388ff9f`; `kind:` editorial. **Fixed** by the two EXECUTED lines
  below. Editorial only, so the stop rule applies: fixed, recorded, no
  further round.
- EXECUTED at `2388ff9f`, macOS 27.2.1 arm64, 2026-12-05: `cargo xtask
  check` exit 0 (1,474 tests); `cargo --locked xtask fuzz` 39 seeds of
  6 targets clean, including the syntax file-cap pair at its existing
  `-max_len=262145`; in `fuzz/` (`rustc 1.101.0-nightly (f9ceb4a4d
  2026-10-31)`, `cargo-fuzz 0.13.2`) fmt, Clippy with warnings denied,
  `cargo deny --locked check` and `cargo fuzz build` exit 0; `cargo fuzz
  run` of the cell-name pair at `-max_len=255 -runs=0` exit 0.
- EXECUTED at `2388ff9f`, Linux arm64 (a Debian container, the same
  nightly and `cargo-fuzz`), 2026-12-05: `cargo fuzz build` exit 0;
  `cargo fuzz run` of the cell-name pair at `-max_len=255 -runs=0` exit
  0. The pull request's CI supplies the hosted Linux fuzz, lint and test
  jobs.
