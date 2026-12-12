<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #149 stage A, `cargo xtask reuse-report`

Class I. Branch `m2a-149-reuse-report`, base `main` at `6ae35006`. The code
commits are `4b29a6c5`, `1c0fc060`, `84579bf5` and fix round 3 (below).
`main` was merged in at `47b6f7f3` (merge commit `55005a1c`). Stages B (the CI requirement and the process text) and
C (the backfill) are later pull requests under #149.

## What the change does

- `cargo xtask reuse-report <base>..<head>`, or `--worktree <base>`, lists
  every item the range adds, changes, moves or removes. That covers
  functions, `const` and `static` items, types and named closures,
  tests and the separate fuzz crate included. Each added or changed item
  comes with up to five candidates from the whole repository, ranked by
  name, types and normalised content. Changed paths the reader can't
  analyse are listed for manual comparison. The paths §3a excludes are
  omitted.
- The floor, the cap and the score formula are constants printed in the
  report's header. A cut is counted. The output is sorted and identical
  across runs. Git, workspace-discovery and reader failures exit
  non-zero.
- `--self-test` plants the cases in #149's body and in its amending
  comment. It also runs 17 regression pairs from 18 historical fixtures,
  which are byte-for-byte copies of the pre-fix blobs, each named with its
  finding and revision in `cases.tsv`.
- `cargo xtask check` runs the self-test, and a plain report of the
  working tree against `HEAD`.

## Seats

The change was written by codex, `gpt-6.3-astra` at xhigh, through the
codex CLI. Its first dispatch ran at the standard service tier, not the
fast mode §2 names by default: that was the owner's direction for this
work. OpenAI therefore holds no seat.

| Seat | Served model, effort | Range | Verdict |
|---|---|---|---|
| First review, including the consistency pass | GLM `glm-5.3`, high | `6ae35006..4b29a6c5` | FAIL: 1 major, 2 minor |
| Second review, including the consistency pass | DeepSeek `deepseek-flash`, max | `6ae35006..4b29a6c5` | FAIL: 1 blocker, 1 minor |
| Refutation of GLM's major | DeepSeek, resumed | same | refutation holds |
| Refutation of DeepSeek's blocker | GLM, resumed | same | refutation holds |
| Verification of fix round 1 | GLM `glm-5.3`, high | `4b29a6c5..1c0fc060` | PASS: 1 minor |
| Verification of fix round 1 | DeepSeek `deepseek-flash`, max | `4b29a6c5..1c0fc060` | PASS: 1 minor (the same) |

Quota headroom: not reported by either lane. Both pins are uncalibrated on
IronAFS for this kind of seat.

## Findings and dispositions

| Finding | Seat, severity | `kind:`, `origin:` | Disposition |
|---|---|---|---|
| A `let`-bound closure with no `;` at the end of a block makes `items::read` refuse the file | GLM, major | correctness, pre-existing | Refuted. EXECUTED (macOS arm64, rustc 1.100): `fn probe() { let f = \|\| 42 }` fails to compile, "expected `;`, found `}`". A `let` statement needs its `;`, so the input is not valid Rust, and refusing it is §3b's fail-closed behaviour. DeepSeek, as refutation seat, agreed. It named valid forms that reached the same refusal (a fragment inside a macro token tree, a let-chain operand); those became F5. |
| `closure()` drops `let map: fn(u8) -> u8 = (\|x\| x);` and the committed unit test fails; `let mask = (bit) \| other;` refuses the file | DeepSeek, blocker | correctness, pre-existing | Refuted. EXECUTED at `4b29a6c5`: the named test, `report_reads_nested_functions_inside_const_generic_arguments_and_typed_closures`, passed. A scratch module with `let mask = (bit) \| other;` compiled, and `reuse-report --worktree HEAD` exited 0. GLM, as refutation seat, agreed. DeepSeek repeated the claim from its earlier reading. |
| F1: revisions are checked with `workflows::is_oid`, which accepts only 40-hex ids; the neighbouring `fuzz::git_digest` also accepts 64-hex ids | GLM, minor | consistency, pre-existing | Fixed in `1c0fc060`. `fuzz::is_git_id` is extracted from `git_digest` and reused. A SHA-256 repository fixture covers it. Both verifiers agreed that keeping `workflows::is_oid` (40-hex, for workflow pins) beside it is right. |
| F2: a move is missed when an unchanged item crosses an edited neighbour | GLM, minor | contract, pre-existing | Fixed in `1c0fc060`, tested in both directions, with a control showing that a pure line shift reports no move. |
| F3: the "static of the same name and value" case passes on the name signal alone | DeepSeek, minor | other (test strength), pre-existing | Fixed in `1c0fc060`. The case requires a score of 100 (name 40 plus value 60). A planted name-only score is refused, and disabling value scoring makes the self-test fail. |
| F4: a parenthesized closure gets an empty body span, so no body signal | GLM, observation | correctness, pre-existing | Refuted by execution. At `4b29a6c5` the closure already scored 60 on its body against a differently named closure. A regression test was added; there was no production change. DeepSeek verified that the test proves it. |
| F5: a closure fragment inside a macro token tree, or a let-chain operand, makes the report refuse the file | DeepSeek (refutation seat), minor | correctness, pre-existing | Fixed in `1c0fc060`, with the behaviour stated in the module doc. |
| F5 residual: a fragment one group deeper inside a macro call is still refused | GLM and DeepSeek (verification), minor | correctness, introduced by fix round 1 (an incomplete fix) | Fixed in `84579bf5` by reusing the seam checker's `inside_macro`, generalised to take its start and its name predicate. The seam checker's caller passes the same start and `ident` as before, and its 74 tests pass. Minors only remained, so the round stopped here. |

## Consistency pass

Both seats did the pass on `6ae35006..4b29a6c5`, from the change's own
report (`cargo xtask reuse-report 6ae35006..4b29a6c5`, 523 lines), and
compared it with module neighbours.

- Reuses or extends existing items: `Error::rule`, `output_text`,
  `fixture::git` (it replaces two copies in the fuzz self-tests),
  `fuzz::git_in` and `git_ls_files`, `metadata::command` and
  `package_by_id`, `os::grammar::item` (a new header-end parameter; its
  one existing caller is unchanged), `type_stop` (it replaces
  `census::item_body`; both seats found the behaviour equivalent), and
  the `check-*` command and self-test layout.
- New, no equivalent found: the range parser, the tree and blob reader,
  the item collector and the score engine. Sites compared:
  `seams/census.rs`, `deps.rs`, `pure.rs`, `os/scan.rs`,
  `fuzz/manifest`, `wipe/options` and `os/resolve`.
- Named departures, judged sound by both seats: a literal-preserving
  mode in the token reader, which leaves the existing callers' output
  unchanged; scratch snapshots for pinned discovery; a repository-wide
  inventory rather than production-only filters; and `.rs.in` fixtures,
  which keep the historical files out of the live candidate pool.
- Fix rounds: `fuzz::is_git_id` and the generalised `seams::inside_macro`
  are reuse, not copies.

No finding remained. Stage B makes this section a CI requirement, with
one verdict per listed item.

## Evidence

- EXECUTED, the controller, macOS arm64, at `4b29a6c5`, `1c0fc060` and
  `84579bf5`: `cargo xtask check` exited 0 each time. That covers every
  workspace test, both reuse-report modes, REUSE, and `cargo deny check`
  with a live advisory refresh, which the implementer's sandbox could not
  run.
- EXECUTED, the controller, at the merged head `55005a1c`: `cargo xtask
  check` exited 0. Hosted CI on the pull request's head `04c30210`: all 18
  checks passed, `ci-pr-ok` and `ci-ok` included.
- EXECUTED, the controller: every historical fixture's `git hash-object`
  equals the blob at its named revision (18 of 18). `clean.rs.in` is
  synthetic by design.
- EXECUTED, the implementer: red runs before each fix (exit 100 with the
  named failing assertions), then green. The focused suite has 32 tests at
  `84579bf5`.
- EXECUTED, the implementer: reports on #129 (`fc3fd54..bd39ce3`) and #122
  (`7cdf506..fad7ace`), each byte-identical on two runs. It found no
  missed function. Candidate ranking is weaker for common names (`fmt`,
  `encode`, `decode`), where the cap cuts 23 to 36 candidates. The floor
  of 40 and cap of 5 are kept; stage B's seat reads the cut counts.

## Step 8 whole-change read

DeepSeek `deepseek-flash`, max effort, in a fresh session, off-peak (uncalibrated
on IronAFS). Pins: target base `47b6f7f3`, pull request head `04c30210`,
candidate squash tree `e1d8b8e5` (`main` is an ancestor of the head). It read
every changed file under `crates/xtask/src`, `cases.tsv`, this record and the
index, but not the historical fixtures, which were verified by hash. Verdict: FAIL,
1 major, 1 minor.

| Finding | Severity | `kind:`, `origin:` | Disposition |
|---|---|---|---|
| S1: in a statement scope, the `let`-closure check runs before attributes are consumed, so an attributed named closure is silently dropped. Example: `#[cfg(test)] let observe_wipe = \|…\| …;` in `crates/ironafs-xdr/src/encode.rs` | major | correctness, pre-existing | Confirmed. EXECUTED: in a scratch worktree, an edit inside `observe_wipe` produced only the `encode_message` row and exit 0. Fixed in fix round 3. With the fix, the same edit adds exactly one row, the closure. On a clean checkout the report is unchanged apart from the legend. Red then green: one-attribute and two-attribute tests, plus a change to the attribute alone. |
| S2: the legend says local and parameter names are normalised, but parameters took their first token (`mut`, `ref`, `(`), and `for`, `match`, `if let` and `while let` binders are not collected | minor | contract, pre-existing | Fixed in fix round 3. Parameter binders now skip `mut` and `ref` and walk simple destructuring, shared by functions and closures. The legend is narrowed to what is normalised: parameter bindings and names after `let` or `let mut`. General loop and match patterns would need broader parsing, which is out of this fix's scope. Red then green: three tests. |

DeepSeek also asked whether any run covered the merged head. One did:
`cargo xtask check` at `55005a1c`, and hosted CI at `04c30210` (see Evidence).
Its other two notes did not hold. `reuse lint` passed locally and on CI.
Its concern about symlinked fixture paths is contradicted by those same
runs.

## Fix round 3

The controller asked the owner, recommending one round; the owner answered on
2026-12-12: "permit fix round 3 for PR #368". Rounds 1 and 2 were `1c0fc060`
and `84579bf5`.

Convergence: the first review raised 1 blocker and 1 major, both refuted, and
3 real minors. Verification of round 1 raised 1 minor. The step 8 read raised 1
real major and 1 minor, both pre-existing; no fix introduced them. The defects
narrowed to Rust forms the reader did not yet handle.

Verification: DeepSeek `deepseek-flash`, max, on `04c30210..d1f90e43`: PASS,
no findings. S1 and S2 are fixed, and the narrowed legend states what the code
normalises (uncalibrated on IronAFS).

## Fresh step 8 read

DeepSeek `deepseek-flash`, max, in a fresh session (uncalibrated on IronAFS). Pins:
target base `47b6f7f3`, pull request head `b80ce029`, candidate squash tree
`2a8fa32a`. It read every changed file under `crates/xtask/src` to its last
line or through the changed hunks, plus `cases.tsv`, this record and the index.
Verdict: FAIL, 1 blocker, 2 majors, 2 minors.

| Finding | Severity | `kind:`, `origin:` | Disposition |
|---|---|---|---|
| T1: `closure()` takes a parenthesized group followed by `\|` as a parameter list. It says `let mask = (bit) \| other;` refuses the file, citing `crates/ironafs-os/src/dump/harness.rs:90`, and that `let mask = (a) \| b \| c;` is recorded as a closure | blocker | correctness, pre-existing | Refuted. EXECUTED at `b80ce029`: in a scratch worktree, with `harness.rs:90` changed and a module holding `let mask = (a) \| b \| c;`, `reuse-report --worktree HEAD` exited 0 and printed no `mask` closure row. GLM, as refutation seat, traced `closure()` at `b80ce029` and agreed for all three inputs. This is the claim refuted in the first review. |
| T2: `(\|x\| x)` yields no closure, so two named tests fail | major | correctness, pre-existing | Refuted. EXECUTED: both tests passed. GLM agreed. |
| T3: the record's executed evidence cannot be true | major | other, pre-existing | Refuted: it rests only on T1 and T2. GLM agreed. |
| T4: `let ref f = \|x\| x;` and `let ref mut f = …` are not listed | minor | correctness, pre-existing | Confirmed by execution. Fixed in fix round 4. |
| T5: `union` items are not collected | minor | contract, pre-existing | Confirmed by execution. Fixed in fix round 4. A trait declaration stays an enclosing scope; its methods, associated constants and associated types keep their own rows, as the module doc states. |

## Fix round 4

The controller asked the owner, recommending one minors-only round; the owner
answered on 2026-12-12: "permit fix round 4 for PR #368". Red then green: a
`ref`/`ref mut` closure test, union unit tests, and a planted union pair in
the self-test (`U` against `Bits`). EXECUTED by the controller: in a scratch
worktree, `let ref rf = \|x: u8\| x;` and `pub union U { … }` produce a
closure row and a union row.

Convergence: since fix round 3, the real findings have been minors only, each a
Rust form the reader did not yet cover; no fix introduced any of them. Every
blocker and major raised after round 1 that was run either reproduced and was
fixed (S1) or was refuted by execution and by another family (T1 to T3).
Under the stop rule, only minors remained. Fix round 4 changed the
substantive diff, so step 8's whole-change read is repeated in a fresh session
at the round 4 head (workflow §3, step 8).

Verification: DeepSeek `deepseek-flash`, max, on `b80ce029..20e4960a`: PASS,
no findings (uncalibrated on IronAFS). It listed two doubts. One proved real
(fix round 5). The other, a macro matcher holding `union <name>`, fails closed
the same way the existing `struct <name>` matcher does; no change.

## Second fresh step 8 read

GLM `glm-5.3`, high, in a fresh session (uncalibrated on IronAFS). Pins: target
base `47b6f7f3`, pull request head `c01552dc`, candidate squash tree
`9a3211e8`. It read every changed file under `crates/xtask/src` to its last
line, plus `cases.tsv`, this record and the index. Verdict: PASS, no findings.

## Fix round 5

The first doubt in the round 4 verification is a minor, `kind:` correctness,
`origin:` introduced by fix round 4. A module holding
`macro_rules! union { … }` and then `union! { … }` compiles, but since round 4
the report refused it ("cannot read Rust item or delimiter"). A nameless
`Kind::Union` reached the name requirement instead of being skipped.
EXECUTED by the controller at `20e4960a` in a scratch worktree: exit 1. At
`b80ce029`: exit 0.

The controller asked the owner, recommending one round; the owner answered on
2026-12-12: "permit fix round 5 for PR #368". The fix, `08f3bba0`, gives a row
only for a named union. Red then green: the new test failed at `c01552dc` with
"lib.rs:2: cannot read Rust item or delimiter" and passes at `08f3bba0`. The
named-union test still passes. EXECUTED by the controller at `08f3bba0`:
`cargo xtask check` exit 0.

Verification: DeepSeek `deepseek-flash`, max, on `c01552dc..08f3bba0`: PASS,
no findings (uncalibrated on IronAFS).

Convergence: since fix round 3, every real finding has been a minor. Only this
one was introduced by a fix, and it was a refusal, never a silent miss. The
second fresh step 8 read found nothing. Fix round 5 changed the substantive
diff, so step 8's whole-change read is repeated in a fresh session at the
round 5 head.

## Third fresh step 8 read

GLM `glm-5.3`, high, in a fresh session (uncalibrated on IronAFS). Pins: target
base `47b6f7f3`, pull request head `b480f841`, candidate squash tree
`aa4b7835`. It read every changed file under `crates/xtask/src` to its last
line, plus `cases.tsv`, this record and the index. Verdict: PASS, 1 minor: the
index row in `docs/reviews/README.md` still said the review ran through
`84579bf5` (`kind:` other, `origin:` stale since fix round 3). Fixed in the
next commit, which changes only that row and this section. The substantive
diff is unchanged, so the read stands for the landed tree.
