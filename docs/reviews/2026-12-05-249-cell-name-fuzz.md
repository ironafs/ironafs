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
- MISSING: the Linux run, which CI gives once the pull request is open.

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
`Result<(), String>` like the property-test closures it serves, where the
syntax helper panics; the four seed replays assert exact outcomes where
the neighbouring replays assert only the invariants, as the issue's
acceptance evidence asks; their names say what they check.

## Noted

`config-syntax.md` 10.4 says an integration test builds the file-cap
files today. After this change the seeds are tracked and the generator
still builds a file at the cap in `syntax.rs`, so the sentence stays
true; the pull request that lands this states it.
