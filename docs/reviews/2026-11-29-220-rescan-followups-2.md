<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Consistency rescan follow-ups, batch 2: #223, #224, #231 (part), #218 and #160

Class I. Each change was implemented on its own branch and reviewed on its
own range, then merged onto `main` `f410fc4` (after batch 1, #259) to land
as one pull request (the two-active-pull-request limit,
`docs/workflow.md` §6):

| Issue | Source | Commits | Base of its review range | Files |
| --- | --- | --- | --- | --- |
| [#223](https://github.com/ironafs/ironafs/issues/223) check-abi and check-os share their target pairs, compiler setup, messages and row-file rules | #220 R21–R25, R29 | `8284be9` | `97f2ef5` | `crates/xtask/src/abi.rs`, `abi/tests.rs`, `os.rs`, `os/{allowlist,inventory,scan}.rs` and their tests, `os/self_test.rs` |
| [#160](https://github.com/ironafs/ironafs/issues/160) check-os's not-scanned self-test plants in a file Cargo compiled | #118's review | `91dee18` | `8284be9` | `crates/xtask/src/os/self_test.rs`, `crates/xtask/tests/fixtures/os/` |
| [#224](https://github.com/ironafs/ironafs/issues/224) one self-test failure constructor; check-seams' tests share its fixture builders | #220 R27, R35 | `1e2dd4f`, fix `df4e360` | `b7b292b` (batch 1's changes, now on `main`) | `crates/xtask/src/lib.rs`, `tests.rs`, `fixture.rs`, each `*/self_test.rs`, `seams/{fixtures,tests}.rs`, `seams.rs` |
| [#231](https://github.com/ironafs/ironafs/issues/231), parts R16 and R44 | #220 R16, R44 | `f0430a2` | `97f2ef5` | `crates/ironafs-xdr/tests/it/{decode_invariants,golden,roundtrip,support,unwind}.rs` |
| [#218](https://github.com/ironafs/ironafs/issues/218) CI steps that check a log print it before failing; both Linux jobs' `NATIVE_TESTS` lists name the same 17 tests; the statvfs and udp6 steps assert each test by name instead of a pass count | #220 (c83a5bc's major) | `b67785f` | `97f2ef5` | `.github/workflows/ci.yml` |

#231's other parts (R39 and R38: the nested `test.sizing.shades` encoder
unit case and the fixture's doc) are not here: the arrangement its ruling
prescribes includes the fixture into a pure crate's source through
`#[path]`, which `cargo xtask check-pure` refuses, so they wait for the
design question on #231. This change adds no `#[path]` or `include!` to
`ironafs-xdr`.

The merges are `9375d75`, `4aa027e`, `192a94c` (taking `main`'s copy of
batch 1's review record, which #224's branch carried in an older form),
`d7ba576` and `a4b8d99`; no other resolution was needed.

## Seats

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer, each issue | codex `gpt-6.2-sol`, high (codex CLI, workspace-write sandbox, network off) | per issue | Complete; changes left uncommitted and committed by the controller |
| Class I review and consistency pass, #223 | glm `glm-5.4`, high | `97f2ef5..8284be9` | PASS, zero findings |
| Class I review and consistency pass, #160 | glm `glm-5.4`, high | `8284be9..91dee18` | PASS, zero findings |
| Class I review and consistency pass, #224 | glm `glm-5.4`, high | `b7b292b..1e2dd4f` | PASS, two minors |
| Fix verification, #224 | glm `glm-5.4`, high, same session | `9d8ae52..df4e360` | PASS, both FIXED |
| Class I review and consistency pass, #231 R16/R44 | glm `glm-5.4`, high | `97f2ef5..f0430a2` | PASS, zero findings |
| Class I review and consistency pass, #218 | glm `glm-5.4`, high | `97f2ef5..b67785f` | PASS, zero findings |

Each review brief carried the issue's full text and asked for the §3a
inventory of every changed file and site. The `glm-5.4` high pin passed
the IronAFS code-review benchmark of planted defects that adopted it
([record](2026-11-24-glm54-pin.md)). Quota headroom was not reported by
either lane.

## Findings and their dispositions

1. **#224, minor** (`origin: pre-existing in the implementation`, `kind:
   contract`): the issue's Outcome asks that any difference kept between
   the unit tests' and the self-test's fixture builders be named with its
   reason; the core crate's two names (`core-crate`, `planted-core`) were
   kept without one. Fixed in `df4e360` with a doc comment saying each name
   matches its own sampling entry, because `check` accepts only a file
   whose crate equals the sampling entry's.
2. **#224, minor** (`origin: pre-existing in the implementation`, `kind:
   consistency between parts`): a closure in `seams/tests.rs` hand-built the
   same `ironafs-time/src/wait.rs` fixture `pure_file` now supplies. Fixed in
   `df4e360` by calling `pure_file`.
3. **#224, minor** (PR #261 whole-change read, finding 1, `origin:
   pre-existing in the batch integration`, `kind: consistency between
   parts`). The earlier #223 and #160 branches brought three literal
   self-test errors into the merged tree. Fix round 1 routes
   `check_guard_span`, `unscanned_case` and `package_inputs` through
   `Error::self_test`.
4. **#223, minor** (PR #261 whole-change read, finding 4, `origin:
   pre-existing in the implementation`, `kind: consistency between
   parts`). The live guard's token span was pinned in both the allowlist
   unit test and the OS self-test. Fix round 1 shares the base span and
   adjusts it for the tokens each self-test plant changes.

The reviews' uncertain points were that the seats ran no Cargo command
(read-only); they are settled by the executed checks below. Two further
issues of the rescan stopped at their re-checks and are not here: #177
(its brief contradicts itself on the census self-test's scratch directory)
and #164 (it needs a class S design for the shared reader's build
evidence); each has the decision it needs posted on the issue.

## Executed checks

EXECUTED by each implementer on its branch (macOS arm64, offline, Rust
1.100.0), with red runs before each fix:

- **#223:** the check-abi and check-os unit tests for each shared rule
  failed under a plant and passed restored; `cargo xtask check-os` and
  `--self-test` gave identical verdicts on base and candidate (48 planted
  cases); Clippy on the host and the Linux GNU and musl, macOS and Windows
  targets with warnings denied, exit 0. The native Linux ABI runs could not
  run in the implementer's sandbox; CI's `os-linux` jobs run them.
- **#160:** removing `NotScanned` from the comparison made the self-test
  report only the other violation (exit 1); restored, both violations and
  exit 0; the clean control's plant inverted, exit 1.
- **#224:** eleven self-test plants each failed on base and candidate with
  byte-identical diagnostics.
- **#231 R16/R44:** each of the seven ledger controls and the four
  caller-buffer sites failed its plant and passed restored; `cargo xtask
  check-pure` (84 combinations) and `cargo --locked xtask fuzz` (30 seeds)
  exit 0.
- **#218:** the workflow's own step bodies run against fixture logs: 68 of
  333 checks failed on the pinned workflow and none on the edited one.

EXECUTED by the controller on 2026-11-29, macOS arm64, Rust 1.100.0:
`cargo xtask check`, exit 0, on each issue's committed branch; and at
`a4b8d99`, the merged branch, `cargo xtask check`, exit 0 (1,275 workspace
tests). CI runs on the pull request, including the `os-linux` lanes for
#223 and #160 and the log-capture steps #218 changes.

EXECUTED for PR #261 fix round 1 on 2026-11-29, macOS arm64, Rust 1.100.0,
offline, on `bca242f` and with the working-tree fixes.

- **Finding 1.** One-off assertions for the three constructor calls
  failed on the base (exit 1) and passed with the fix (exit 0).
  A span mismatch, a dep-info membership mismatch and a refused build
  each exited 1 with the same diagnostic on the base and fix.
  `cargo --locked xtask check-os --self-test` exited 0 on both trees with
  byte-identical diagnostics and 48 planted cases caught each time.
- **Finding 4.** Adding a redundant `all(),` to the live guard made
  `os::allowlist::tests::guard_range_covers_the_crate_root_attribute`
  report `Some(0..117)` versus `Some(0..113)` (nextest exit 100).
  `check-os --self-test` reported `guard spans Some(0..117), expected 0..113`
  (exit 1). With the same plant and the shared span updated, both exited
  0. The live guard and the shared span were then restored.
- **Full check.** `cargo xtask check` reached cargo-deny on the base,
  where the sandbox refused the advisory cache lock (exit 1). With an
  offline advisory cache staged in the worktree, the full check on the
  fix exited 0. The portable `check-abi --self-test` also exited 0 on
  both trees.

## Whole-change read

Required by `docs/workflow.md` §3 step 8, since the branches were merged
onto a newer `main`. Pins: target base `f410fc4`, pull request head
`bca242f`, candidate squash tree `2a4c99e7`. A fresh GLM `glm-5.4` (high)
session read the whole substantive diff `f410fc4..bca242f` (35 files),
capped once at its turn limit and resumed in the same session. Verdict:
PASS, no blocker or major, four minors: findings 3 and 4 above (fixed in
fix round 1 above), this record's #218 row omitting the two list and
assertion changes (fixed in the table), and this section's absence (this
section). The same session then verified fix round 1 (`bca242f..36710db`,
4 files): PASS, all four minors fixed, one new minor (this section said fix
round 1 was below it; fixed here). After the fix the pins are pull request
head `36710db`, candidate squash tree `edb9a1af`; the commit that records
this verification changes only this file.

Fix round 1's three `Error::self_test` calls are the replacement code the
whole-change read proposed, so GLM's text is in them. DeepSeek
`deepseek-flash`, which wrote none of the change, then reviewed
`bca242f..36710db` on its own: PASS, no findings (same diagnostics and
spans, no literal left outside the constructor). It also checked this
section and the squash message: PASS.

## Credit

`Assisted-by: codex:gpt-6.2-sol` (all code of the five changes and of fix
round 1's code fixes). `Assisted-by: claude-code:claude-opus-5-5` (this
record, and fix round 1's record fixes).
`AI-Reviewed-by: glm:glm-5.4` for every file: each change's last GLM verdict
is a PASS on its final text, the whole-change read and its verification of
fix round 1 passed, and after that only this record changed, to record the
verification and fix its one minor.
