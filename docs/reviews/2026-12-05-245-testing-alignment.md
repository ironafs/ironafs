<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: testing spec alignment for the decoder census and fuzz replay (#245)

Issue [#245](https://github.com/ironafs/ironafs/issues/245). Class P: a
test-strategy contract in six specifications, reviewed before any of the
work it governs (#45, #75, #247 to #250) is implemented.

## The change

- **Pinned base:** `main` at `19efd035ff17ba190ecfd460e530e26be00a749f`.
- **Commits:** `a4a82c28` (the contract, authored by `codex:gpt-6.2-sol`,
  high effort, through the codex CLI) and `28a5ebd7` (fix round 1, one
  table cell, written by the controller, `claude-code:claude-opus-5-5`).
- **Files:** `docs/specs/testing.md` (D9, 5.3 point 6, 5.5 point 5 and
  its tier table, the section 9 rows for constraint 4, O45 point 6 and
  O47 point 3, and 10.6), the 10.4 sections of `xdr.md`,
  `fuse-codec.md` (with its section 13, Q5), `vfs-contract.md` and
  `config-syntax.md`, and the delegation in `config-schema.md`.

**Re-check at the pin.** The issue's cited ranges were re-read. The
`testing.md` and specification ranges matched. The `ci.yml` line numbers
had drifted (the stable nextest step is near line 170 and the `fuzz` job
starts near line 723); their content agrees with the issue. INSPECTED:
`crates/xtask/src/fuzz.rs` sets `-max_len` for `ironafs-xdr_decode`
(257) and `ironafs-config_syntax` (262,145) only; `fuzz/decoders.tsv`
does not exist; the tracked `ironafs-config_syntax` seeds stop at 4,105
bytes, so the 262,144- and 262,145-byte fixtures are not tracked yet.
No contradiction was found.

The replacement blocks the issue gives (5.3 point 6, 5.5 point 5, and the
"What fails if it is broken" cells of the two section 9 rows) are taken
word for word. EXECUTED by the author at `a4a82c28`: a byte comparison of
each block against the file found each exactly once.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | Contract review, first reviewer | `glm:glm-5.4`, high | `19efd035..a4a82c28` | PASS, no findings, four uncertainties |
| 1 | Contract review, second family | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `19efd035..a4a82c28` | PASS, no findings, seven uncertainties. The first run hit its 40-turn cap with no verdict and was resumed in the same session; only the resumed verdict counts |
| 2 (fix round 1) | Fix verification, at the seat that raised the point | `deepseek:deepseek-flash`, high (uncalibrated on IronAFS) | `a4a82c28..28a5ebd7` | PASS, no findings, three uncertainties |

Both families wrote none of the change. Each lane read a frozen clone of
the branch at the reviewed head. Both rounds ran off-peak. Neither lane
reports quota headroom ("not reported").

## Findings and uncertainties

No seat raised a finding. The controller checked each uncertainty at its
source:

1. **The pull-request tier row** (`testing.md`, 5.5 table) listed the
   nextest seed replay but not the pass through each sanitizer-enabled
   fuzz binary that 5.3 point 6 and 5.5 point 5 now require. Confirmed
   by the controller. `origin:` pre-existing wording made stale by the
   change; `kind:` consistency between parts. **Fixed** in `28a5ebd7`.
   Acceptance evidence: the corrected cell names "one pass of each fuzz
   target's tracked seeds through its sanitizer-enabled fuzz binary (5.5,
   point 5)", which agrees with the `fuzz` job in `ci.yml` running
   `cargo xtask fuzz` on every pull request. DeepSeek verified it.
2. **The FUSE harness budget and `cap N`.** A `cap 4096` sets
   `-max_len=4097` and asks for a 4,097-byte seed. Not a defect: the
   harness refuses inputs past its 4,096-byte budget, and the N+1 seed
   exercises that refusal. The budget stays a fuzz-input limit, as
   `fuse-codec.md` 10.4 says.
3. **The section 10.5 test names** `fuzz_manifest_fails_on_missing_run_line`
   and `_on_budget_over_timeout` keep the `fuzz_manifest_` prefix. Not a
   defect: they are names of tests still to be written, and 10.6 assigns
   both to #75's scheduled-run manifest check.
4. **Other specifications' fuzz targets** (`directory-format.md` and
   `dns-client.md`, 10.4) name targets without a `fuzz/decoders.tsv`
   bound. Outside this issue's Contracts. Those targets are not
   registered yet; each gets its bound when it is, and #45's census
   fails on a registered target without one.
5. **Pre-existing and unchanged:** the pull-request row's 20-minute job
   budget against the 30-minute `timeout-minutes` of some jobs; and the
   sanitizer the replay uses, which is cargo-fuzz's default. Neither is
   touched by this change.
6. **Staged gap, as recorded:** 5.5 point 5 says replay checks every
   seed's length against its target's declared limit, while `xtask fuzz`
   enforces two targets today. 10.6 records this as pending #45.

A historical record, `2026-11-28-consistency-rescan.md`, says the fuzz
crate and "its manifest check exist". It predates the split between seed
replay and the pending census, and records are not rewritten.

## Fix rounds

One fix round (round 2). No convergence note is due: the change did not
reach a third round.

## Checks

Recorded with the pull request: `cargo xtask check` and the outgoing
secret scan on the final head.
