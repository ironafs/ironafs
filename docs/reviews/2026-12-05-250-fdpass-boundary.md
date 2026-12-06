<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the fdpass 63/64-byte fixture boundary (#250)

Issue [#250](https://github.com/ironafs/ironafs/issues/250). Class I. It
adds the tracked 64-byte seed `picked-rules-sentinel` (the 63-byte
`picked-rules` seed with one non-zero sentinel byte after it) and makes
the two seed replays check the pair: both exact lengths, the 63-byte
seed's exact outcome, and the same outcome for the 64-byte seed, so the
receive model never consumes a byte past `cap 63`. Its contract is ADR
0008's `cap 63` bound and D9 as #245 sets them. The branch starts from
`main` `a4aeb8ee`.

## The change

- **Commits:** `4fefa7b0` and fix round 1 `f75614c7`, both written by
  `claude-code:claude-opus-5-5`.
- **Paths:** `crates/ironafs-os/src/fdpass/tests/{invariants,seed_replay}.rs`,
  `fuzz/seeds/ironafs-os_fdpass/picked-rules-sentinel`. No production
  code and no fuzz target changed. `invariants.rs` only widens `check`
  and `Outcome` to `pub(super)` so the replay can compare outcomes.
- **The bound.** `xtask fuzz` passes no `-max_len` for this target until
  #45 registers `target ironafs-os_fdpass cap 63`, as #250 and ADR 0008
  assign. The direct replays below supply the `-max_len=64` evidence.

## Evidence

- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, at `f75614c7`: `cargo xtask
  check` exit 0 (1,475 tests passed, both boundary cases among them);
  `cargo --locked xtask fuzz` 40 seeds of 6 targets clean; in `fuzz/`
  with `rustc 1.101.0-nightly (f9ceb4a4d 2026-10-31)` and `cargo-fuzz
  0.13.2`: `cargo fmt --check`, `cargo clippy --all-targets --locked --
  -D warnings`, `cargo deny --locked check` and `cargo fuzz build
  ironafs-os_fdpass` exit 0; `cargo fuzz run ironafs-os_fdpass` of both
  seeds at `-max_len=64 -runs=0` exit 0.
- EXECUTED, macOS arm64 and Linux arm64 (Debian container, same nightly
  and cargo-fuzz), at `4fefa7b0`, whose fuzz-crate inputs `f75614c7`
  leaves unchanged: a temporary probe printing `input.len()` in the
  target, never committed, showed the wrapper receiving 64 and 63 bytes
  at `-max_len=64`, and 63 bytes for both seeds at `-max_len=63`: the
  engine clips a seed longer than its bound, the failure case #250
  names. Linux `cargo fuzz build` and the unprobed run of both seeds at
  `-max_len=64 -runs=0` exit 0.
- EXECUTED by the controller, red and green: at `f75614c7`, a model
  that reads one byte more before the data byte fails both boundary
  cases, and one that folds a 64th byte into the data byte fails the
  sentinel case; unmutated, both pass.
- EXECUTED: gitleaks over every outgoing commit, no leaks (at landing).

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `a4aeb8ee..4fefa7b0` | FAIL, one major, one minor |
| 2 (fix round 1) | Verification at the finding seat, same session | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `4fefa7b0..f75614c7` | PASS, both findings fixed, none introduced |

DeepSeek wrote none of the change. Both runs read a frozen clone,
passed the lane's gate (served model, completion, nonce echoed) and ran
off-peak; the lane reports no quota headroom ("not reported").
Departure: `docs/workflow.md` §2 puts GLM or GPT read-only first for
Claude-written work. The owner directed DeepSeek for this session's
seats on 2026-12-05, because GLM was busy and Gemini was low on quota.

## Findings

| # | Severity | Finding | Origin, kind | Disposition |
|---|---|---|---|---|
| 1 | major | The sentinel case compared only two runs of the current model and never asserted the 63-byte seed's own outcome. A reader that consumed the 64th byte before the data byte would make both seeds give the same error, and both cases would pass. | the first commit; correctness | Confirmed by execution: that mutation passed both cases at `4fefa7b0`. Fixed in `f75614c7`: both cases assert the outcome is descriptor 5; the mutation now fails both. |
| 2 | minor | The 64-byte seed's trailing byte was not pinned: a zero byte would equal the reader's zero-fill and make the comparison vacuous. | the first commit; correctness | Fixed in `f75614c7`: the case asserts the trailing byte is the sentinel `0xA5`. |

The stop rule applied after the verification: no finding open.

## The consistency pass

The reviewer inventoried the three paths and compared them with the
neighbouring seed replays of `ironafs-fuse`, `ironafs-config` and
`ironafs-vfs`. Finding 1 was that comparison: those replays assert exact
outcomes. It confirmed `CAP` = 63 against the reader (18 bytes of rules,
45 of `Received`). It raised nothing else.

Written by claude-code:claude-opus-5-5 for the maintainer.
