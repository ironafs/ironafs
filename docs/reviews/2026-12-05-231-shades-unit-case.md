<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review: the nested shades sizing case on the one shaded fixture (#231)

Issue [#231](https://github.com/ironafs/ironafs/issues/231), findings
R39 and R38 of the consistency rescan. Class I, tests only. Its other
two parts, R16 (one ledger byte-bound reader) and R44 (one caller-buffer
postcondition), landed earlier in `dd6f00b1` (#261). The branch starts
from `main` `911c21e4`. Before its pull request it merged `main`
`9e95be1b` (#177) as `2529e368`; the only conflict was this index's
rows, both kept. This change's own diff against `main` is line for line
the reviewed diff `911c21e4..a3c84642`, hunk positions aside.

Step 3's contract re-check on the merged tree: #177 changed xtask's test
scratch directories, including `crates/xtask/src/fuzz/tests.rs`, and no
ADR, specification, `ironafs-xdr` file or fuzz target; no contract this
change relies on changed. Because the branch merged `main` after
substantive review began, `docs/workflow.md` §3 step 8 requires a
whole-change read in a fresh session before landing; it is recorded
under "Whole-change read" below.

## The change

- **Commits**, each written by `claude-code:claude-opus-5-5`:
  - `de6a6784`: the `shaded` fixture moves from
    `crates/ironafs-xdr/tests/it/shaded.rs` to
    `crates/ironafs-xdr/src/encode/tests/shaded.rs`, byte for byte except
    its module doc, as a plain module of the encoder unit tests.
  - `404cac24`: the `test.sizing.shades` unit case, and the `Shades`
    wrapper moved from `golden.rs` into the fixture.
  - `5447230a`: the link to the old fixture path in
    `docs/reviews/2026-11-26-xdr-fixture-coverage-split.md` is pinned to
    the revision that record reviewed.
- **The fixture's includers.** The encoder unit tests
  (`src/encode/tests.rs`) bind `use crate as xdr;` and declare a plain
  `mod shaded;`. The integration suite (`tests/it/main.rs`) and the fuzz
  target (`fuzz/fuzz_targets/ironafs-xdr_decode.rs`) include the file by
  `#[path]` into `src/` and keep their `use ironafs_xdr as xdr;`. The
  fixture imports through its parent's alias, `super::xdr`, so the same
  file names the crate under test from all three. Its module doc says
  this and names the three includers. The library's source has no
  `#[path]`.
- **The unit case.** `encode::tests::default_arm_check_precedes_the_discriminant_charge`
  is the row "Default-arm check before the discriminant charge" of
  `docs/specs/xdr.md` 10.2: `test.sizing.shades` (message cap 16, `items`
  cap 3) holding one `shaded` default-arm value with PALE. Through the
  existing phase and wipe observers it asserts the exact refusal,
  `DefaultArmMismatch` on `test.shaded.tone` with no limit, offset or
  extent, built apart from the fixture, from `encoded_len`, `encode` and
  `encode_into`. The observers show sizing entry and refusal, no
  reservation or write, zero fresh capacity, zeroing through capacity, and
  populated caller buffers (32 and 4 bytes) keeping their address and
  capacity. A control with an explicit arm is refused with `CapExceeded`
  on `test.sizing.shades.items`, limit 3, so the order is what decides.
- **One `Shades`.** The wrapper is defined once, in the fixture.
  `golden.rs` keeps its nested integration assertion and the standalone
  `shaded_refuses_default_with_an_explicit_discriminant` with its four
  buffers.
- **Not changed.** No text of `docs/specs/xdr.md`. The standalone
  real-fixture observer evidence that §10.2 requires stays MISSING and
  assigned to #59.

## The design question and its ruling

This is the tracked record of the revised ruling. The ruling adopted on
#231 included the canonical `tests/it/shaded.rs` into the library's unit
tests by `#[path]`. `cargo xtask check-pure` refuses that: its
`ELSEWHERE` rule (`crates/xtask/src/pure.rs`) holds that a pure
library's source is its own `.rs` files. The first implementation was
withdrawn for this reason. Three options were weighed:

- **A.** `check-pure` admits a test-only `#[path]` into `tests/`. It
  weakens the guarantee that the pure crate's compiled source is exactly
  what `check-pure` scans, and needs an amendment to ADR 0004, C4.
- **B.** The nested case stays in the integration suite. It needs the
  `#[cfg(test)]` observers on the public `Encode` trait ungated and
  `Phase` made public: a public API change shipping test hooks on the
  secret path.
- **C.** The canonical fixture moves into `src/encode/tests/shaded.rs`,
  and the integration suite and fuzz target include it by `#[path]` into
  `src/`. An EXECUTED probe passed every check.

Ruling: C, by the controller, read adversarially by GPT `gpt-6.2-sol` at
high, read-only (codex CLI): AGREE WITH CHANGE. Its changes were
adopted: record the revised fixture location as #231's design ruling
before implementation (the controller's private decision log held it
before the implementer started; this record, committed after the code,
and a status comment on #231 drafted for the owner make it public); keep `golden.rs`'s nested integration assertion
and the standalone case; one `Shades`; and pin the historical record's
link to its reviewed revision.

Departure: the adopted ruling's wording named `tests/it/shaded.rs` as
the canonical fixture; it is now `src/encode/tests/shaded.rs`. History:
`a460cc45` had moved the fixture out of `src/` so the integration suite
and the fuzz target could share it, and for compatibility with draft
#130 (unmerged; to be rechecked when #130 is next picked up).

## Evidence

- EXECUTED, macOS 27.2.1 arm64, 2026-12-05, at `5447230a`:
  `cargo nextest run -p ironafs-xdr --retries 0 --no-tests fail` 166
  passed (165 at the base), the new case among them; selected alone by
  `-E 'test(=encode::tests::default_arm_check_precedes_the_discriminant_charge)'`
  it is exactly 1 test, passed. `cargo test --doc -p ironafs-xdr`, 7 and
  6 passed. `cargo xtask check-pure` exit 0, `ironafs-xdr` compiled dev
  and release on all six targets. `cargo --locked xtask check-fuzz-manifest`
  exit 0 (13 crates, 5 decoders, 10 sites, 9 targets with 65 seeds).
  `cargo --locked xtask fuzz` with `rustc 1.101.0-nightly (f9ceb4a4d
  2026-10-31)` and `cargo-fuzz 0.13.2`: the target rebuilt, 65 seeds of
  9 targets clean (`ironafs-xdr_decode`, 8). `cargo xtask check` exit 0
  (1,519 tests passed). `cargo clippy --all-targets --workspace`, and
  with `--target` `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc`, exit 0 with no warnings. `cargo fmt --all
  --check` and `reuse lint` exit 0.
- EXECUTED, red and green, at `5447230a`: a fixture-only plant in
  `Shaded::size` that charges the discriminant's 4 bytes before the arm
  check fails the unit case with `CapExceeded` on
  `test.sizing.shades.items`, limit 3, against the expected
  `DefaultArmMismatch` on `test.shaded.tone`; undone, it passes. The
  plant was never committed.
- INSPECTED, at `5447230a`: `src/encode.rs`, the fixture and the
  observers, for allocator calls outside reservation. The one heap
  request is `write`'s `try_reserve_exact`, which a sizing refusal never
  reaches; the wipe fills and pushes within the captured capacity; the
  observers record into `Cell` arrays.
- INSPECTED, at `5447230a`: one `shaded.rs` (none under `tests/it`), one
  `struct Shades`, no `#[path]` attribute under `crates/ironafs-xdr/src`.
- EXECUTED at the commit that adds this record: gitleaks over the
  outgoing commits, no leaks.
- CI on the pull request supplies the hosted lanes and the Linux fuzz
  job.

## Seats

| Round | Seat | Served model, effort | Range | Verdict |
|---|---|---|---|---|
| 1 | First reviewer, with the consistency pass | `glm:glm-5.4`, high | `911c21e4..5447230a` | PASS, no findings |

GLM wrote none of the change. The run was in review mode, passed the
lane's did-it-run gate, took 48 turns and ran off-peak; quota headroom was not reported.

The seat's uncertainties, checked by the controller: it did not compile
(the evidence above is the executed record); whether the fixture's
module doc mentioning `#[path]` trips the scanner (`cargo xtask
check-pure` passed at `5447230a`, EXECUTED above); and the pinned link
uses `a460cc45` while that record names code head `a04d0c74`. The
fixture is byte-identical at both (the same blob, `5dc5890f`).

## Whole-change read

`docs/workflow.md` §3 step 8, because the branch merged `main` after
substantive review began. GLM `glm-5.4` at high, review mode, in a fresh
session with the consistency pass: target base `main` `9e95be1b`, pull
request head `38b22256`, candidate squash tree that head's tree
(`9e95be1b..38b22256`, the whole substantive diff, 9 files). Verdict:
PASS, no findings. It passed the lane's did-it-run gate (51 turns,
off-peak; quota headroom not reported). Its uncertainties: it ran no
command, so the executed evidence above stands on its record; it
corroborated by reading that `cargo xtask check-pure` scans tokens, so
the fixture's doc mention of `#[path]` is no attribute, and that no
`#[path]` attribute is under `crates/ironafs-xdr/src`. The commit adding
this section is review-only bookkeeping (ADR 0002), so the read covers
the landed tree.

## The consistency pass

The seat ran the consistency pass of `docs/workflow.md` §3a over the
whole range: the new case against the encoder's other sizing cases and
their shared helpers, the moved fixture and its three includers, and the
shared `Shades` with the golden suite's use of it. It raised no finding.

Written by claude-code:claude-opus-5-5 for the maintainer.
