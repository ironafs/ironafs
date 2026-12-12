<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #149 stage A, `cargo xtask reuse-report`

Class I. Branch `m2a-149-reuse-report`, base `main` at `6ae35006`. The code
commits are `4b29a6c5`, `1c0fc060` and `84579bf5`. `main` was then merged
in, at `47b6f7f3`. Stages B (the CI requirement and the process text) and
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

## Step 8

Pending: the whole-change read in a fresh session, at the head this pull
request lands, after the merge of `main`.
