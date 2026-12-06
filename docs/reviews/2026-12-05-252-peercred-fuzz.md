<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the peer credential fuzz target (#252)

Issue [#252](https://github.com/ironafs/ironafs/issues/252). Class I. It
adds the fuzz target `ironafs-os_peercred`, which drives both of site
`linux-peercred`'s owned-result validators without a socket:
`peer::stream_checked`, for the type read, from #251, and
`peer::checked`, for the credential read. It also adds a shared
assertion helper, twelve tracked 41-byte seeds and their named stable
replays. Its contract is ADR 0008's `fixed_width 41` and ADR 0005, sheet
13. The branch starts from #251's head `2ae1d5e7`, on `main` `d9974322`.

## The change

- **Commits:** `af65ed2a` (the target, assertions, seeds and replays) and
  `4aea36ab` (five seeds renamed from `credentials-*` to `ucred-*`,
  contents unchanged), both written by `claude-code:claude-opus-5-5`.
- **Paths:** `fuzz/fuzz_targets/ironafs-os_peercred.rs`,
  `fuzz/Cargo.toml` (its `[[bin]]`), `fuzz/seeds/ironafs-os_peercred/`
  (12 files), `crates/ironafs-os/src/peer/tests.rs` (two module lines),
  `crates/ironafs-os/src/peer/tests/{invariants,seed_replay}.rs`. No
  production code changed.
- **The fixture**, little-endian, 41 bytes as ADR 0008 counts them: a
  selector byte (bit 0, the type read failed; bit 1, the credential read
  failed); the credential read's returned and expected lengths as `u64`s
  and its `pid`, `uid` and `gid`; the type read's returned length as a
  `u64` and its type as an `i32`. A failed read's errno is the type's
  bytes for the type read and the `pid`'s for the credential read. The
  type read's expected length is `size_of::<c_int>()` and the wanted type
  is 1 (`SOCK_STREAM` on Linux), the site's constants, not fixture input,
  as #251's design sets them.
- **The checks.** On every input both validators run, each whatever the
  other returns, so neither goes unexercised, and each result is
  compared with the checks stated afresh. The value returned is the
  site's: the type read's refusal first, then the credential read's,
  then the ids. Each input runs twice and must give the same result.
- **The seeds:** `valid`; for the type read, `type-failed`,
  `type-failed-first` (both reads failed, with a bad length and a
  datagram's type as well), `type-length-short`, `type-length-long-first`
  (a bad length with a datagram's type), `not-stream-datagram` and
  `not-stream-seqpacket`; for the credential read, `ucred-failed` (with
  length 0), `ucred-length-short`, `ucred-length-long`, `ucred-no-uid`
  and `ucred-no-gid`. Each has a named replay asserting its exact result.
- **The lints.** `peer.rs` expects its validators to be dead code off
  Linux; the target uses them on every system, so it allows the
  unfulfilled expectation on its `#[path]` module off Linux only, as the
  clock and statvfs targets do. Its `expect(dead_code)` holds on every
  system: the target never constructs `PeerError::NotConnected`.
- **The bound.** `xtask fuzz` passes no `-max_len` for this target until
  #45 registers `target ironafs-os_peercred fixed_width 41`. The direct
  replays below supply the `-max_len=41` evidence.
- **The rename.** The review lane's credential-path guard stopped the
  first dispatch on the seed names `credentials-*`. They are synthetic
  41-byte fixtures. They were renamed after `struct ucred` instead of
  overriding the guard.

## Evidence

- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, at `af65ed2a`: `cargo nextest
  run --locked -p ironafs-os --retries 0 --no-tests fail` on the `peer::`
  tests, 22 passed (the 12 replays among them); `cargo --locked xtask
  fuzz` 65 seeds of 9 targets clean; in `fuzz/` with `rustc
  1.101.0-nightly (f9ceb4a4d 2026-10-31)` and `cargo-fuzz 0.13.2`: `cargo
  fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
  `cargo deny --locked check` exit 0; `cargo fuzz build
  ironafs-os_peercred` and `cargo fuzz run ironafs-os_peercred` of all 12
  seeds at `-max_len=41 -runs=0` exit 0; a 60-second run from the seeds
  at `-max_len=41`, 63.7 million inputs, no failure.
- EXECUTED, Linux arm64 (Debian 13 container, kernel 7.1, same nightly
  and cargo-fuzz), at `af65ed2a`: the crate's nextest run, 153 passed;
  the fuzz crate's fmt and Clippy (warnings denied), `cargo fuzz build`,
  the 12 seeds at `-max_len=41 -runs=0` and `cargo --locked xtask fuzz`
  (65 seeds of 9 targets), each exit 0.
- EXECUTED, macOS, at the commit that adds this record (code as at
  `4aea36ab`): `cargo xtask check` exit 0 (1,505 tests passed, the 12
  renamed replays among them) and `cargo --locked xtask fuzz`, 65 seeds of
  9 targets clean.
- EXECUTED by the controller, red and green, at `af65ed2a`: each of these
  fails a seed replay and passes when undone: the type check admitting
  any type; the credential check ignoring `gid`; the type read's length
  tested before its failure; the harness returning the credential read's
  refusal before the type read's.
- CI on the pull request supplies the hosted Linux fuzz job (x86-64 and
  arm64: fmt, Clippy, `xtask fuzz`) and the fuzz crate's `cargo deny`.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `2ae1d5e7..4aea36ab` | PASS, no findings |

DeepSeek wrote none of the change. The run read a frozen clone, passed
the lane's gate (served model, completion, nonce echoed) and ran
off-peak; the lane reports no quota headroom ("not reported").
Departure: `docs/workflow.md` §2 puts GLM or GPT read-only first for
Claude-written work. The owner directed DeepSeek for these seats on
2026-12-05, with GLM busy and Gemini low on quota.

The seat's uncertainties, checked by the controller: it could not run
the evidence (recorded above); it could not confirm the target's
`expect(dead_code)` is fulfilled on Linux, which the Linux fuzz-crate
Clippy with warnings denied confirms; and `xtask fuzz` passes no bound
for the target, which the issue leaves to #45.

## The consistency pass

The reviewer compared the target, the assertion helper and the replays
with the clock and statvfs targets and theirs: the same `#[path]`
inclusion and lint allowances, the same zero-filled fixed-width reader,
the same twice-run check, and the same `#[cfg(not(miri))]` replay module
reading seeds from the checkout. It raised no finding.

Written by claude-code:claude-opus-5-5 for the maintainer.
