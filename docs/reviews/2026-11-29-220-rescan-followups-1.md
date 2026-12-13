<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Consistency rescan follow-ups, batch 1: #222, #225 and #228

Class I. Three sub-issues of [#220](https://github.com/ironafs/ironafs/issues/220),
each implemented on its own branch from `97f2ef5` and reviewed on its own
range, then merged into one branch to land as one pull request (the
two-active-pull-request limit, `docs/workflow.md` §6):

| Issue | Rescan findings | Commits | Files |
| --- | --- | --- | --- |
| [#222](https://github.com/ironafs/ironafs/issues/222) check-bans reader and brace predicate | R26, R31 | `955cc97` | `crates/xtask/src/bans.rs`, `bans/tests.rs` |
| [#228](https://github.com/ironafs/ironafs/issues/228) generator label minimums | R12–R15 | `607f3fe` | `crates/ironafs-test-support/src/{property,source}.rs`, `property/tests.rs`, `tests/it/property.rs` |
| [#231](https://github.com/ironafs/ironafs/issues/231) ironafs-xdr tests | R16, R38, R39, R44 | `36eb72b`, fix `f50dc34` | `crates/ironafs-xdr/src/encode/tests.rs` and `tests/fixtures.rs`; `tests/it/{decode_invariants,golden,roundtrip,shaded,support,unwind}.rs` |
| [#225](https://github.com/ironafs/ironafs/issues/225) check-pure's test-support rule | R4, R5 | `e3d8cb3`, fix `4214909` | `crates/xtask/src/pure.rs`, `pure/{self_test,tests}.rs`, `docs/specs/testing.md` |

The branches touch disjoint files. They were merged at `b7b292b` and the
two fix rounds at `ab9cf39`; neither merge needed a resolution.

**#231 is withdrawn from this change.** Its unit case includes the
`shaded` fixture into `ironafs-xdr`'s library source through `#[path]`
(`src/encode/tests/fixtures.rs`), which `cargo xtask check-pure` refuses in a
pure crate. That is the arrangement #231's adopted ruling prescribes, and
the ruling says a contradiction with a governing requirement is raised as a
design issue, not worked around. Neither the implementer, the review seat
nor the controller ran `cargo xtask check` before the bundle was opened; the
next implementer's run found it. A later commit on this branch restores
every `ironafs-xdr` file to `97f2ef5`. #231's commits and review stay on
its own branch and in the table above, for the design issue.

## Seats

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer, each issue | codex `gpt-6.2-sol`, high (codex CLI, workspace-write sandbox, network off) | per issue, from `97f2ef5` | Complete; changes left uncommitted and committed by the controller |
| Class I review and consistency pass, #222 | glm `glm-5.4`, high | `97f2ef5..955cc97` | PASS, zero findings |
| Class I review and consistency pass, #228 | glm `glm-5.4`, high | `97f2ef5..607f3fe` | PASS, zero findings |
| Class I review and consistency pass, #231 | glm `glm-5.4`, high | `97f2ef5..36eb72b` | PASS, one minor |
| Fix verification, #231 | glm `glm-5.4`, high, same session | `36eb72b..f50dc34` | PASS, minor FIXED |
| Class I review and consistency pass, #225 | glm `glm-5.4`, high | `97f2ef5..e3d8cb3` | PASS, one minor |
| Fix verification, #225 | glm `glm-5.4`, high, same session | `e3d8cb3..4214909` | PASS, both findings FIXED |

Each review brief carried the issue's full text as the brief the
implementer worked from, and asked for the §3a inventory of every changed
file and site. The `glm-5.4` high pin passed the IronAFS code-review
benchmark of planted defects that adopted it
([record](2026-11-24-glm54-pin.md)). Quota headroom was not reported by either lane.

## Findings and their dispositions

1. **#231, minor** (`origin: pre-existing in the implementation`, `kind:
   other`): `assert_ledger_panic` in `tests/it/roundtrip.rs` used
   `catch_unwind(check).expect_err(expected)`, so a reader that wrongly
   accepted a ledger failed with the very refusal text the test expected.
   No false pass. Fixed in `f50dc34`: the accepted case panics with "the
   reader accepted the ledger (expected …)". Evidence: with a scratch plant
   that makes the reader accept, the diagnostic changed from
   `test.ledger: requests over the memory budget: ()` to the new text (exit
   100 both times); restored, the seven `roundtrip::ledger_` cases pass.
2. **#225, minor** (`origin: pre-existing in the implementation`, `kind:
   contract`): the 10.6 status table's
   "Pull-request workflow check" row credited CI's pull-request trigger,
   and the "Seam conformance bodies" row the early census, as implemented
   parts of checks they are not part of. Fixed in `4214909`: both
   Implemented cells read "—"; the census stays under "Seam and ban
   census".
3. **#225, controller** (`origin: pre-existing in the implementation`,
   `kind: correctness`): the "Release-build check of
   the fault feature" row said no supplier had been filed, but
   [#238](https://github.com/ironafs/ironafs/issues/238) is that check.
   Fixed in `4214909`. The controller checked the issue list: no issue
   exists yet for the refusal-coverage or differential listing checks, so
   those rows stand.

The reviews' uncertain points were that the seats ran no Cargo command
(read-only); they are settled by the executed checks below.

## Executed checks

EXECUTED by each implementer on its branch (macOS arm64, offline, Rust
1.100.0), with its red runs before the fix:

- **#222:** the old reader failed three of eight cases (byte order mark in
  the root, in the crate, and twice); each one-brace stub of the shared
  predicate failed the path cases; all eight passed after. `cargo xtask
  check-bans` and `--self-test` exit 0. Clippy on the host,
  `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin` and
  `x86_64-pc-windows-msvc` with warnings denied: exit 0.
- **#228:** the duplicate-label unit case failed with the guard removed,
  and the public shortfall report case failed with enforcement bypassed
  (exit 100 each); both passed restored, the second under two seeds.
- **#231 (withdrawn, see above):** the nested `test.sizing.shades` case reported `CapExceeded` on
  `test.sizing.shades.items` under a charge-first plant and
  `DefaultArmMismatch` on `test.shaded.tone` restored; the seven ledger
  controls and the four caller-buffer sites each failed their plant and
  passed restored. `cargo --locked xtask fuzz` built the fuzz target and
  replayed its seeds. The standalone real-fixture observer evidence of
  `docs/specs/xdr.md` §10.2 stays with #59, as the issue says.
- **#225:** returning the standard-library reason, rendering §5.2, and
  emitting two violations each failed both the unit case and the
  self-test; `cargo xtask check-pure` (84 triples) and `--self-test` (42
  plants, 5 controls) exit 0 restored.

EXECUTED by the controller on 2026-11-29, macOS arm64, Rust 1.100.0: each
issue's package tests on its committed branch (all passed); at `ab9cf39`,
`cargo nextest run --workspace --retries 0 --no-tests fail --locked`, exit
0, 1,268 passed; at `368031c`, after #231's withdrawal, `cargo xtask check`,
exit 0 (1,260 workspace tests). CI runs on the pull request.

## Whole-change read

A fresh GLM `glm-5.4` (high) session read the whole substantive diff
`97f2ef5..368031c` (candidate squash tree `88692f89`), capped once at its
turn limit and resumed in the same session: PASS, no blocker or major, two
minors in this record (findings 2 and 3 lacked `origin:`; the controller's
evidence paragraph named no revision, machine or result), fixed in the
following commit and not re-read, as editorial minors (`docs/workflow.md`
§3, step 7). It confirmed every `ironafs-xdr` file equals `main`, the merges
needed no resolution, and the record's commits, files and findings match
the history.

## Credit

`Assisted-by: codex:gpt-6.2-sol` (all code and text of the four changes).
`AI-Reviewed-by: glm:glm-5.4` for every file: each landing change's last
GLM verdict is a PASS on its final text, and nothing else changed after it.
