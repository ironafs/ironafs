<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the FUSE codec fuzz target (#247)

Issue [#247](https://github.com/ironafs/ironafs/issues/247). Class I. It
adds `ironafs-fuse_codec`, its shared assertion helper, stable seed
tests in `ironafs-fuse`, three tracked seeds, and the fuzz crate's
entries. Its contract is `fuse-codec.md` 10.4 and D9 (`cap 4096`,
the harness budget) as #245 sets them; the branch is stacked on #245's
reviewed head `d004a1fe`, on `main` `19efd035`.

## The change

- **Commits:** `52945ddd` (the target), `d9f46605` (fix round 1),
  `11217f87` (fix round 2), all written by `codex:gpt-6.2-sol` (high
  effort, codex CLI).
- **Paths:** `crates/ironafs-fuse/tests/it/{decode,decode_invariants,main,seed_replay}.rs`,
  `fuzz/Cargo.toml`, `fuzz/Cargo.lock`,
  `fuzz/fuzz_targets/ironafs-fuse_codec.rs`,
  `fuzz/seeds/ironafs-fuse_codec/{lookup-non-utf8,batch-forget-at-cap,batch-forget-over-cap}`.
  No production code changed.

## Evidence

- EXECUTED by the implementer, macOS arm64, 2026-12-05: the three seed
  tests failed (exit 100) against a deliberately wrong helper and pass
  with the real one; in `fuzz/`, fmt, Clippy with warnings denied,
  `cargo deny check bans licenses sources` and `cargo fuzz build`
  pass; `cargo fuzz run` of the 4,096- and 4,097-byte seeds at
  `-max_len=4097 -runs=0` exit 0.
- EXECUTED by the controller at `11217f87`: `cargo nextest run --locked
  -p ironafs-fuse` 91 passed; `cargo xtask fuzz` 33 seeds of 4 targets
  ran clean; Clippy and fmt pass.
- Linux: see Landing below.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `glm:glm-5.4`, high | `d004a1fe..52945ddd` | FAIL, one major and one minor. The run hit its 50-turn cap without a verdict and was resumed in the same session; only the resumed verdict counts |
| 2 (fix round 1) | Verification | `glm:glm-5.4`, high | `52945ddd..d9f46605` | PASS, one new minor |
| 3 (fix round 2) | Verification | `glm:glm-5.4`, high | `d9f46605..11217f87` | PASS, no findings |
| Whole-change read (step 8, two fix rounds) | Fresh session | `glm:glm-5.4`, high | base `d004a1fe`, head `11217f87`, tree `1552666a90bebfccde796594a7a2f9abe40ec5ab` | PASS, no findings |

Zhipu wrote none of the change. Each lane read a frozen clone; all ran
off-peak; none reports quota headroom ("not reported"). A first launch
of the whole-change read was stopped by the controller before it
reviewed anything, because its brief lacked the issue's contract; only
the relaunch counts.

## Findings

1. **The same-result assertion was missing.** D9 asks every target to
   assert the same result for the same input; the harness decoded each
   phase once. `origin:` pre-existing in round 1; `kind:` contract.
   **Fixed** in `d9f46605`: each phase is decoded twice in fresh
   sessions and compared. Acceptance evidence: a deliberately wrong
   check (the second negotiated decode run before INIT) failed with "the
   same input gave another result", exit 100; the real one passes.
2. **No `xtask fuzz` engine limit for the target.** `origin:`
   pre-existing; `kind:` missing mechanism. **Refuted:** #247's own
   acceptance evidence says "`xtask fuzz` applies this bound once #45
   lands it", and `testing.md` 10.6 records registry-driven bounds as
   pending #45. The stable test proves the 4,097-byte seed is skipped by
   the harness.
3. **The comparison covered only LOOKUP's payload.** `origin:`
   introduced by fix round 1; `kind:` correctness. **Fixed** in
   `11217f87`: an exhaustive match compares every non-reply field of
   every request, every BATCH_FORGET record and INIT's offer. READ's
   private reply limit has no accessor; it equals `Read.size`, which is
   compared. Acceptance evidence: the new test
   `assert_same_decode_rejects_different_forget_nlookup` failed with the
   old comparator (it returned normally) and passes with the new one.

## Convergence note (round 3)

One seat. Blockers and majors: 1, 0, 0. Open confirmed correctness or
contract findings: 1 (round 1), 1 (round 2, introduced by fix round 1),
0 (round 3). The last fix introduced none. The kind narrowed from a
missing assertion to its coverage. Two fix rounds; no further round was
needed, so none was asked for. The whole-change read passed.

## The consistency pass

The reviewer's round 1 inventory matches the controller's path list.
Named departures, judged justified: the helper returns both phase
outcomes (the stable tests assert them); the stable tests are named for
what they check; `settle` carries the lint expectation the fuzz crate's
lints need.

## Landing

- **Merges of `main`.** #245 landed as `5916a9ab`. Merging it
  (`a524d388`) conflicted only in
  `docs/reviews/README.md`, where `main`'s #245 row
  met the branch's copy of it; the branch's file was kept. #319 landed
  as `7cd9c3e6` and touches only `docs/adr/`; its merge (`cc4b17b1`)
  was clean. EXECUTED: after each merge, the diff against `main` is
  byte-identical to the reviewed `d004a1fe..be270d39`.
- **Whole-change read (step 8, `main` merged after review began).**
  `glm:glm-5.4`, high, fresh session, base `5916a9ab`, head `a524d388`,
  tree `e656fcd64f9866eefaa5a73da19aa3b4c8f2b243`: PASS, no findings. It
  read the whole diff, the codec, the neighbouring targets and their
  replays, `xtask fuzz` and the governing sections. Carried forward to
  the landing head: the merge of `7cd9c3e6` changes no file of this
  change, and this section is bookkeeping.
- EXECUTED at `a524d388`, macOS 27.2.1 arm64, 2026-12-05: `cargo xtask
  check` exit 0 (1,469 tests); `cargo --locked xtask fuzz` 33 seeds of
  4 targets clean; in `fuzz/` (`rustc 1.101.0-nightly (f9ceb4a4d
  2026-10-31)`, `cargo-fuzz 0.13.2`) fmt, Clippy with warnings denied,
  `cargo deny --locked check` and `cargo fuzz build` exit 0; `cargo fuzz
  run` of the three seeds at `-max_len=4097 -runs=0` exit 0.
- EXECUTED at `a524d388`, Linux arm64 (a Debian container, the same
  nightly and `cargo-fuzz`), 2026-12-05: `cargo fuzz build` exit 0;
  `cargo fuzz run` of the three seeds at `-max_len=4097 -runs=0` exit 0.
  The pull request's CI supplies the hosted Linux fuzz, lint and test
  jobs.
