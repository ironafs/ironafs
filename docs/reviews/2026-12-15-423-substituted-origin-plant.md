<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #423, restricting the substituted-origin plant to its row

Class I. Branch `issue-423`. The implementation and code review are pinned
to base `803642188937ced9ca378f992b1b27b4d22e6da0` on `main` and
implementation commit `c83ccfbeb6ba5cec048d1222dc2af9281afde2dd`
(tree `a66e11836ec3eb3ea64cdeb0e2b9d1d7bb2a1ac3`).

## What the change does

The substituted-origin plant in `crates/xtask/src/reuse_report/self_test/requirement.rs:503`
replaces `\tfn\t0..15\n` with `\tfn\t0..14\n`. The tabs and newline
anchor the edit to the function span at the end of the origin row. The
range header contains no tabs, so commit IDs can no longer collide with
the replacement.

Main-push run 49561703370 at `dcdccd43` failed on attempt 1 in
`reuse_report_plants_enforce_verdicts` with
“expected report range dade34eb…c00..15c85b11…”. The same tree passed PR
CI, and attempt 2 of the main-push run passed.

## Seats and departures

| Seat at `80364218..c83ccfbe` | Agent, served model and effort | Result |
|---|---|---|
| Implementation | `codex`, `gpt-6.2-sol`, high | Implemented `c83ccfbe` |
| First code review | `glm`, `glm-5.4`, high | PASS, zero findings and two uncertain notes |
| Consistency pass verdict writer | `glm`, `glm-5.3`, high | One verdict, `[extends]` |
| Consistency pass verifier | `deepseek`, `deepseek-flash`, default | Verified, one minor wording finding, fixed |

The implementer used the codex CLI (OpenAI family). The first code review
ran in review mode for 35 turns, confirmed the served model in the lane
transcript and echoed the sentinel. Quota headroom was unreported.

## Implementation and code review

EXECUTED by the implementer on macOS arm64 on 2026-12-15 PST at
`80364218` plus the patch. A scratch edit forced the fixture range
header to `# a0c1b173…ff0..15ae2edb…`. The focused test failed with
the range error on the old plant (exit 101) and passed with the fix
(exit 0). The implementer restored the scratch edit. A probe showed
that the new replacement alters only the changed `same` row's
`from=crates/alpha/src/lib.rs:1 - same\tfn\t0..15` field
and leaves the header byte-identical.

| Command | Result |
|---|---|
| `cargo test -p xtask --lib reuse_report::self_test::tests::reuse_report_plants_enforce_verdicts -- --exact` | Exit 101 on the old plant with the forced header, exit 0 with the fix |
| `cargo --locked xtask reuse-report --self-test` | Exit 0 |
| `cargo nextest run -p xtask` | Exit 0, 1,235 passed |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | Exit 0, 2,285 passed and one skipped |
| `cargo test --doc --workspace` | Exit 0, 80 passed |
| Clippy | Exit 0, no warnings |
| `cargo fmt --all --check` | Exit 0 |
| `cargo xtask check` | Exit 0 on a staged copy with a writable advisory cache |

The staged copy supplied the bytes needed by `check-length`. Cargo
Deny needed a writable advisory cache. The implementer inspected the
other `text.replace` plants in `self_test/` and found no other header
collision.

`glm` traced the range header to the resolved 40- or 64-hex commit IDs in
`reuse_report.rs:333` and the tab-separated rows to
`reuse_report.rs:373–384`. Candidates come from the head index, so
only the origin line in this fixture ends in `\tfn\t0..15\n`. `identity()`
accepts `0..14`, and `complete()` walks base entries in file order, so `same`
is the first missing base site. `glm` found that the other report-text
plants at `requirement.rs:95–135, :163` are tab-anchored and
that the replacement at `requirement.rs:471` deliberately relabels the range.
The remaining replacements operate on record files or source text.

The two uncertain notes cover execution and read scope. The read-only
seat did not execute the self-test. Its read excluded `items.rs`, `diff/`,
`callers.rs`, `score.rs` beyond the legend, `tree.rs` beyond
report/load/resolve, and `self_test/tests.rs`. Those portions write
neither the range header nor the row text.

## Consistency pass

Commit: c83ccfbeb6ba5cec048d1222dc2af9281afde2dd

- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:422 - run	fn	16650..20175 | Extends this self-test run's existing substituted-origin plant by anchoring the span rewrite to the tab-delimited kind-and-terminal-span fragment so only the changed row's from= origin is rewritten, the idiom of the neighbouring report plants, because every ranked candidate (cell/runtime.rs:335 run_bytes 50, seams/census/self_test.rs:27 run 49, workflows/lint.rs:23 run 49, bans/self_test.rs:309 run 47, reuse_report/self_test.rs:526 run 47) is an unrelated generic run-named helper or check entry point, or the changed function's own caller; none is an equivalent to reuse.

EXECUTED `cargo --locked xtask reuse-report 80364218..c83ccfbe` by the
controller. The report has one changed row and no added, removed or
manual rows. Its floor is 40 and its cap five; the cap cut 55 matches.
The top candidate scores 50, below the `--require` threshold of 100.

### Seats and coverage

The verdict writer, `glm` at `glm-5.3` high (research mode, 32 turns,
served model read from the lane transcript, sentinel echoed), repeated
the pass from the pinned diff and the full report. It read the changed
`run` and all five ranked candidates: `cell/runtime.rs:335 run_bytes`,
`seams/census/self_test.rs:27 run`, `workflows/lint.rs:23 run`,
`bans/self_test.rs:309 run` and `reuse_report/self_test.rs:526 run`,
the caller of the changed function. Its manual comparisons covered the
sibling plants in `doctored` and the tab-anchored replacements at
`requirement.rs:121` and `:163`, whose idiom this edit adopts; the
self-test's `tests.rs`, which has no span-substitution helper; and
`check_reports` and the shared report helper, both reused unchanged. It
found nothing that should have been reused. Its read of the worktree
included the implementer's draft of this record, which held the same
label, so its agreement is not blind.

The verifier, `deepseek` at `deepseek-flash` default (research mode, 41
turns, served model read from the lane transcript, sentinel echoed),
had the pinned diff, the full report and the verdict list, and did not
open the draft record. It CONFIRMED the identity byte for byte (the span
growth 20159 to 20175 matches the 16 characters the diff adds), the
`[extends]` tag and the item extended, that no candidate is an
equivalent, and one verdict for the one changed row. It found one minor
wording defect: the reason described `cell/runtime.rs:335 run_bytes`
as a check entry point, but it is a generic container-step helper
(called at `cell/archive.rs:856`). The reason above carries the
verifier's own rewording, and the verifier confirmed the final line in the
same session: identity and tag unchanged, only that clause revised. DeepSeek ran inside its peak window: an
eligible seat is run, not parked for a cheaper window.

No §3a departure.

Written by codex:gpt-6.2-sol and claude-code:claude-opus-5-5.
