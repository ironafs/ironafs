<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: #149 stage B, `cargo xtask reuse-report --require`

Class I. Branch `m2a-149-require`, base `main` at `d85ac2ab`
([stage A](2026-12-12-149-reuse-report-a.md)), reviewed head `bd123ae1`.
Stage C, the backfill, remains under #149.

## What the change does

INSPECTED at `bd123ae1` against #149 and its amendment.

- CI passes the pull request base and head to `cargo xtask reuse-report
  --require`. The command reads the committed trees from their single
  merge base to the head and reads added or modified review records at
  the head. It never uses the synthetic merge commit as the report head.
- The check derives the expected paths from Git's name-status output and
  the expected Rust sites from zero-context hunks intersecting item spans
  on both sides. It checks the range, paths and identities independently
  of how the report pairs, classifies and ranks items. Paired edits now
  carry the old identity in `from=`. Unranked `context` rows account for
  unchanged items a hunk touches, such as a second binding on the same line.
- The trigger and both staleness checks use the report's full §3a scope
  (D3), including `fuzz/`, workflows and configuration. A pass may name
  the head or an ancestor. All paths in scope must agree between that
  commit and the head, and between their respective merge bases with the
  pull request base. Record edits alone leave the pass current.
- Each added or changed definition needs one labelled verdict across
  the changed records, keyed by path, line, owner, name, kind and span.
  With no such definitions, CI still checks completeness and requires
  no record. The seat judges the reasoning.
- Workflow §3 steps 4 and 5, `rust-review`, the `review-lanes` brief and
  the [record format](README.md#recording-the-consistency-pass) describe
  the author's worktree check and the pass on the committed diff.

## Seats

Codex (`gpt-6.3-astra`, codex CLI) wrote the change. OpenAI held no seat.
Both reviews included the consistency pass. Both ran off-peak and
returned `GATE OK` (INSPECTED in the lane logs for 2026-12-12).
Neither lane reported quota headroom for any dispatch.

| Seat | Served model, effort | Range | Verdict |
|---|---|---|---|
| First review, `glm` | `glm-5.3`, high | `d85ac2ab..bd123ae1` | PASS, 0 findings, 5 uncertainties (uncalibrated on IronAFS for the consistency pass and process text) |
| Second review, `deepseek` | `deepseek-flash`, max | `d85ac2ab..bd123ae1` | PASS, 0 findings, 9 uncertainties (uncalibrated on IronAFS) |

Workflow §2 records GLM high's calibration for code review. DeepSeek
supplied the 81 per-item verdicts in a consultation that resumed the
same session at the same model and effort. The lane labelled it
CONSULTATION. It issued no second review verdict.

## Findings and dispositions

Neither seat raised a finding. The tables cover every item the seats
marked `uncertain`. Dispositions are INSPECTED at `bd123ae1` unless they
refer to the runs below. The self-test gaps are minors (`kind:` other,
test coverage, `origin:` pre-existing). They were left unfixed because
the checks share paths with tested cases. No fix round ran.

| GLM | Uncertainty | Disposition |
|---|---|---|
| G1 | Could an old workflow still pass through `Role::Prior`? | `manifest.rs` binds the prior snapshot separately. Only prior, base and default snapshots may use the old pins. The candidate and prospective merge each need a new pin. |
| G2 | Is the second PR pin the normalized trigger? | The blob check below identifies it as the workflow without the compatibility job. A separate self-test covers equivalent trigger syntax. |
| G3 | A criss-cross history can have two merge bases. | Intentional refusal. The check requires a single range and cannot choose between competing bases. |
| G4 | Editing an older record can make a pull request fail. | When verdicts are due, every pass in a changed record must meet the current rules. The stage A record lacks a `Commit:` line. The separate `Consistency pass backfill` heading is ignored. |
| G5 | Pasting a whole report and pasting a raw row fail differently. | Both diagnostics are intended. The report's level 1 heading closes the section, leaving missing verdicts. A raw row inside the section fails for lack of a label. |

| DeepSeek | Uncertainty | Disposition |
|---|---|---|
| DS1 | The seat ran no checks. | Its review was by inspection. The implementer's and controller's runs are recorded separately below. |
| DS2 | The seat could not reproduce the second workflow pin. | The blob check below matches both pins. The workflow self-test also accepts the variant without the compatibility job. |
| DS3 | No fixture takes the `commit == head` return in `current`. | Minor, left unfixed. Equal endpoints need no ancestor comparison. The complete-section fixture exercises the same record and verdict checks with an ancestor. |
| DS4 | A shallow checkout can give a local run the wrong merge base. | Use full history for local checks. CI sets `fetch-depth: 0` and the workflow policy pins that checkout. |
| DS5 | “Read the full diff with” could suggest that the report supplies the diff. | The brief requires checking the inventory against the diff. `rust-review` also requires comparing each manual row by hand. |
| DS6 | The index guide drops “One file per reviewed change”. | The issue requires a two-record split to pass. The new wording keeps the filename rule and allows that split. |
| DS7 | There is no fixture for editing a landed pass. | The same parser and staleness check apply to every changed record. The stale second-record fixture and the stage A run below cover the consequences. |
| DS8 | No fixture merges `main` into a branch that already carries its record. | Minor, left unfixed. The pass must name a post-merge commit. The stale-code and changed-merge-base fixtures exercise the two comparisons separately. |
| DS9 | No direct cases for `unexpected {side} site` or `inconsistent diff input`. | Minor gaps, left unfixed. Both are defensive checks in the same site and path comparisons exercised by the omitted-site, substitution and missing-path cases. |

## Evidence

EXECUTED by the implementer on macOS arm64, 2026-12-12, in the worktree
based on `d85ac2ab`. The final worktree report and the controller's
committed report at `bd123ae1` agree apart from the range line.

- Before implementation, `cargo xtask reuse-report --self-test` exited 1
  with 36 failed assertions against a compiling stub. Returning an empty
  inventory failed 32. Both omission and same-count substitution had to
  identify the second `same` function on line 1, span `13..25`.
  The two `parse_reuse_report` argument tests failed on `--require`
  (nextest exit 100). Both workflow checks exited 1 before the policy update.
- With the change, `cargo xtask reuse-report --self-test` exited 0. It
  refused the wrong range, missing path, omitted or substituted site and
  substituted old identity. It caught missing, stale, abbreviated and
  unrelated commits, raw reports, and missing, duplicate or unrelated
  verdicts. Complete and split records, record-only descendants, an
  advanced base and a separate backfill section passed. Removals alone,
  manual rows alone and excluded paths alone needed no verdicts.
- `cargo xtask reuse-report --worktree d85ac2ab`, `cargo fmt --all --check`,
  `cargo clippy --all-targets --workspace` (no warnings), `cargo build`,
  `cargo xtask check-workflows` and its `--self-test` all exited 0.
  The workflow cases accepted an approved base and refused a candidate
  missing the new step. `cargo nextest run --workspace --retries 0
  --no-tests fail` passed all 1,971 tests.
- `cargo xtask reuse-report --require 47b6f7f3 d85ac2ab` exited 1 on
  #368, “missing Commit: line in Consistency pass”. The prose-only range
  `6ae35006 917cda14` exited 0, “no verdicts required”. A separate fixture
  with 81 synthetic verdicts passed with a dirty checkout and failed on
  a duplicate identity.
- `cargo xtask check` passed the tests and REUSE (839 files), then exited
  1 at the advisory database lock. A writable copy could not refresh.
  The aggregate exited 0 with `cargo deny --offline` using cached data.
  All four deny checks passed. The ABI check did not apply on this target.
  Nextest flagged one ABI parser test as leaky on the offline run. It
  passed cleanly alone and in the separate workspace run.

EXECUTED by the controller in the branch worktree at `bd123ae1` on
2026-12-12, before this record existed.
`cargo xtask reuse-report --require d85ac2ab bd123ae1` exited 1 with
“missing Consistency pass section in changed review records”.

EXECUTED locally while preparing this record on 2026-12-12. Recomputing
Git blob IDs from `bd123ae1` gave `731cc03d` for `.github/workflows/ci.yml`
and `07b3693c` after removing only the compatibility job as
`workflows/self_test.rs` does. Both match `PR_BLOBS`. The file already
uses the canonical trigger.

A live advisory refresh and hosted CI results for stage B were MISSING
at review time.

## Consistency pass

Commit: bd123ae164eb2585f79c0747a289df90a33eb887

- [extends] crates/xtask/src/args.rs:95 impl(fmt,::,Display,for,UsageError) fmt	fn	1924..4183 | extends the existing usage line with the --require form, same Display shape as its siblings
- [extends] crates/xtask/src/args.rs:189 - parse_report	fn	6707..7945 | extends the parser beside range/worktree/self-test, reusing the existing rev grammar and trailing-argument rejection
- [reuses] crates/xtask/src/args.rs:196 parse_report revision	closure	7045..7235 | reuses the existing rev predicate shared with the worktree and range modes
- [extends] crates/xtask/src/args/tests.rs:362 - parse_reuse_report_pins_both_ends_or_selects_the_worktree	fn	10797..11620 | extends the existing success table with the --require case
- [extends] crates/xtask/src/args/tests.rs:389 - parse_reuse_report_rejects_ambiguous_ranges_and_extra_options	fn	11622..12924 | extends the refusal table in the sibling MissingRange/UnexpectedArgument style
- [extends] crates/xtask/src/reuse_report.rs:71 - Mode	enum	3155..3303 | extends the mode enum beside Range/Worktree/SelfTest
- [extends] crates/xtask/src/reuse_report.rs:87 - run	fn	3549..4261 | extends the dispatch through the same repository wrapper as the other modes
- [reuses] crates/xtask/src/reuse_report.rs:105 - in_repository	fn	4339..4952 | reuses the scratch-dir setup extracted from the old run body, not a second pattern
- [departure] crates/xtask/src/reuse_report.rs:179 - changes	fn	6931..10010 | departure: adds context rows and old from= identities on paired edits, named in the module doc, needed for the gate's base side and touched unchanged items
- [reuses] crates/xtask/src/reuse_report.rs:277 - compare	fn	10012..10156 | reuses the one Inventory reader/renderer, no duplicate report path
- [extends] crates/xtask/src/reuse_report.rs:282 - Inventory	struct	10226..10364 | extends the existing before/after vectors with the diff paths and hunks
- [extends] crates/xtask/src/reuse_report.rs:290 impl(Inventory) read	fn	10387..11237 | extends the stage A compare reader, moved here unchanged
- [extends] crates/xtask/src/reuse_report.rs:314 impl(Inventory) render	fn	11243..11431 | extends the header-plus-rows assembly previously in report
- [extends] crates/xtask/src/reuse_report.rs:320 impl(Inventory) rows	fn	11437..13144 | extends the stage A compare body, same ordering, with from= and context rows
- [new] crates/xtask/src/reuse_report/diff.rs:17 - Paths	struct	395..524 | no existing status-level path inventory; compared with tree::paths, tree::scoped and tree::checked
- [reuses] crates/xtask/src/reuse_report/diff.rs:22 - paths	fn	526..1780 | reuses tree::records, tree::scoped and tree::checked with the no-renames discipline
- [new] crates/xtask/src/reuse_report/diff.rs:66 - Hunks	struct	1782..1887 | no existing hunk model; compared with the Site span conventions
- [new] crates/xtask/src/reuse_report/diff.rs:73 - Spans	struct	1946..2008 | ordered disjoint ranges; compared with the Site ordering
- [new] crates/xtask/src/reuse_report/diff.rs:76 impl(Spans) touches	fn	2027..2227 | no neighbour intersects intervals; compared with os/grammar and cell span lookups
- [reuses] crates/xtask/src/reuse_report/diff.rs:84 - hunks	fn	2379..3136 | reuses git_text and tree's invocation style, one literal path at a time
- [new] crates/xtask/src/reuse_report/diff.rs:119 - range	fn	3254..3593 | Git coordinate conversion with checked arithmetic; compared with the token reader's line counting
- [new] crates/xtask/src/reuse_report/diff.rs:132 - Side	struct	3595..3685 | per-side hunk cursor; compared with tree's Snapshot cursor, different job
- [new] crates/xtask/src/reuse_report/diff.rs:139 impl(Side) advance	fn	3703..4324 | char-offset accumulation with checked_add; compared with Lexer::advance and syntax/parser advance
- [reuses] crates/xtask/src/reuse_report/diff.rs:142 impl(Side)::advance chars	closure	3894..3984 | reuses the local slice-to-length helper style of the surrounding line code
- [new] crates/xtask/src/reuse_report/diff.rs:156 - parse	fn	4475..6022 | no neighbour parses patches; compared with the token reader's gap checks
- [new] crates/xtask/src/reuse_report/diff/tests.rs:13 - hunks_count_characters_and_check_both_payloads	fn	247..1273 | compared with the property test layout in os/contract and seals tests
- [new] crates/xtask/src/reuse_report/diff/tests.rs:35 - hunks_check_empty_sides_and_unterminated_last_line	fn	1275..1956 | compared with the sibling property/edge-case pair above
- [reuses] crates/xtask/src/reuse_report/require.rs:14 - merge_base	fn	318..675 | reuses tree::resolve's git_text and is_git_id discipline
- [new] crates/xtask/src/reuse_report/require.rs:28 - current	fn	895..1690 | no existing staleness check; compared with tree::ancestor and tree::load
- [new] crates/xtask/src/reuse_report/require.rs:55 - complete	fn	1903..3783 | no existing inventory comparison; compared with tree::paths and items read
- [new] crates/xtask/src/reuse_report/require.rs:108 - check	fn	3785..5696 | no existing command takes a range; compared with workflows::run and fuzz_deny::check
- [new] crates/xtask/src/reuse_report/require/record.rs:12 - Section	struct	301..404 | no existing record-section reader; compared with trailers' review parsing
- [new] crates/xtask/src/reuse_report/require/record.rs:19 - heading	fn	546..1152 | compared with trailers::in_fenced_code and os/contract heading handling
- [new] crates/xtask/src/reuse_report/require/record.rs:39 - verdict	fn	1154..1950 | compared with rows::identity, which it reuses for the identity fields
- [new] crates/xtask/src/reuse_report/require/record.rs:59 - sections	fn	1952..4000 | compared with trailers' fence/comment scanning, kept local to the record format
- [reuses] crates/xtask/src/reuse_report/require/record.rs:72 sections error	closure	2464..2536 | reuses the module's refusal-with-path style
- [new] crates/xtask/src/reuse_report/require/record/tests.rs:11 - sections_preserve_identity_and_stop_at_a_peer_or_parent	fn	240..1428 | compared with the property-test layout of the sibling modules
- [new] crates/xtask/src/reuse_report/require/rows.rs:15 - Rows	struct	329..611 | no existing report reader; compared with tree::Snapshot and workflow Inventory
- [extends] crates/xtask/src/reuse_report/require/rows.rs:25 - identity	fn	693..1283 | extends the three identity fields of Site::identity; compared with abi/os identity helpers
- [new] crates/xtask/src/reuse_report/require/rows.rs:42 impl(Rows) row	fn	1301..3238 | compared with tree::records and fuzz registry row parsing
- [new] crates/xtask/src/reuse_report/require/rows.rs:98 impl(Rows) check_candidates	fn	3244..3673 | compared with require::check, which calls it
- [reuses] crates/xtask/src/reuse_report/require/rows.rs:112 - read	fn	3677..4393 | reuses score::legend and tree::checked, no second exclusion list
- [new] crates/xtask/src/reuse_report/require/rows/tests.rs:12 - rows_keep_each_ranked_kind_and_ignore_bodyless_declarations	fn	293..1386 | compared with the inventory round-trip and the sibling test layout
- [reuses] crates/xtask/src/reuse_report/self_test.rs:278 - commit	fn	9154..9265 | reuses commit_with_parents, one commit helper
- [extends] crates/xtask/src/reuse_report/self_test.rs:282 - commit_with_parents	fn	9267..9921 | extends the existing commit body with a parent list for the merge-base case
- [extends] crates/xtask/src/reuse_report/self_test.rs:459 - run	fn	16140..16920 | extends the fixture run with requirement::run beside planted
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:11 - RECORD	const	353..397 | compared with the bans/canary and events test constants
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:12 - OTHER	const	398..442 | compared with the same test-constant pairs
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:13 - FIRST	const	443..509 | compared with the same test-constant pairs
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:14 - SECOND	const	510..578 | compared with the events/limit test SECOND constant
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:15 - STRANGER	const	579..650 | compared with the same fixture-constant style
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:16 - PAIR	const	651..700 | compared with the xdr test PAIR constant
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:18 - Cases	struct	702..800 | compared with the sibling self-test fixture structs
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:25 impl(Cases,<,'_,>) change	fn	823..1000 | compared with self_test::commit and the planted fixture writes
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:30 impl(Cases,<,'_,>) check	fn	1006..1553 | compared with self_test::planted's expected-result checks
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:42 impl(Cases,<,'_,>) check_reports	fn	1559..2374 | compared with the same expectation style; this is the complete() seam
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:64 impl(Cases,<,'_,>) doctored	fn	2380..3644 | compared with the planted case tables; one fault per case
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:95 impl(Cases,<,'_,>) refusals	fn	3650..6501 | compared with the sibling refusal tables in check-* self-tests
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:184 impl(Cases,<,'_,>) records	fn	6507..8912 | compared with the acceptance list's pass cases
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:233 - run	fn	8916..12327 | reuses the planted-fixture pattern and commit helpers from self_test.rs
- [reuses] crates/xtask/src/reuse_report/tree.rs:22 - resolve	fn	627..1051 | reuses the existing resolver, visibility only
- [reuses] crates/xtask/src/reuse_report/tree.rs:39 - scoped	fn	1053..1508 | reuses the one stage A scope filter required by D3
- [reuses] crates/xtask/src/reuse_report/tree.rs:52 - rust	fn	1510..1615 | reuses the existing Rust-path test, visibility only
- [reuses] crates/xtask/src/reuse_report/tree.rs:77 - records	fn	2349..2586 | reuses the existing git path-list parser, visibility only
- [extends] crates/xtask/src/reuse_report/tree.rs:97 - committed	fn	2920..3062 | extends the snapshot reader with the generalized snapshot helper
- [reuses] crates/xtask/src/reuse_report/tree.rs:103 - reviews	fn	3188..3564 | reuses snapshot and tree::checked, one record reader
- [extends] crates/xtask/src/reuse_report/tree.rs:116 - snapshot	fn	3566..4755 | extends committed's body with keep/read closures
- [extends] crates/xtask/src/reuse_report/tree.rs:290 - report	fn	10127..10486 | extends the report path through the shared Inventory load and render
- [extends] crates/xtask/src/reuse_report/tree.rs:303 - ancestor	fn	10561..10972 | extends report's merge-base status handling, extracted
- [extends] crates/xtask/src/reuse_report/tree.rs:315 - load	fn	11047..12753 | extends report's snapshot reading with the diff hunks
- [reuses] crates/xtask/src/trailers.rs:310 - Fence	struct	10777..10857 | reuses the existing fence type, visibility only
- [reuses] crates/xtask/src/trailers.rs:316 - in_fenced_code	fn	10937..11766 | reuses the existing fence scanner, not copied into the record reader
- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | extends the approved candidate pins with the exact new ci.yml blob
- [new] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	914..1046 | compared with PR_BLOBS and MAIN_BLOB; base-only, candidate and merge excluded
- [extends] crates/xtask/src/workflows/policy.rs:136 - classify	fn	4641..6590 | extends reviewed_blob's call with the inventory role
- [extends] crates/xtask/src/workflows/policy.rs:184 - reviewed_blob	fn	6592..6968 | extends the pin check so base snapshots cannot authorize a candidate or merge
- [extends] crates/xtask/src/workflows/policy.rs:536 - check_content	fn	19013..20874 | extends check_action's call with the PR trailers job flag
- [extends] crates/xtask/src/workflows/policy.rs:657 - check_action	fn	23453..24686 | extends the checkout input pin with the one bounded fetch-depth 0
- [extends] crates/xtask/src/workflows/policy.rs:745 - REVIEWED_GITHUB_PROPERTIES	const	26427..26825 | extends the reviewed property list with the two sha properties the step needs
- [extends] crates/xtask/src/workflows/self_test.rs:26 - CASES	const	1003..9604 | extends the planted case table with three cases
- [extends] crates/xtask/src/workflows/self_test.rs:498 - check_admission	fn	16875..19392 | extends the admission checks with the approved-base and refused-candidate pair


EXECUTED by the controller for §3 step 5 in the branch worktree on
2026-12-12. `cargo xtask reuse-report d85ac2ab..bd123ae1` listed 81 added
or changed rows (55 added, 26 changed) and 1 manual row. The controller
checked DeepSeek's verdicts by full identity against that report. All
81/81 matched, with no missing, unknown or duplicate identities. There
were 36 `new`, 26 `extends`, 18 `reuses`, 1 `departure` and 0 `finding`.

The report used a floor of 40 and a cap of 5 candidates per item. These
16 items had candidates cut. The other 65 each had a cut count of 0.

| Site under `crates/xtask/src/` | Item | Cut |
|---|---|---:|
| `args.rs:95` | `UsageError::fmt` | 88 |
| `reuse_report.rs:87` | `run` | 46 |
| `reuse_report.rs:290` | `Inventory::read` | 50 |
| `reuse_report/diff.rs:156` | `parse` | 8 |
| `reuse_report/require.rs:108` | `check` | 23 |
| `reuse_report/require/rows.rs:112` | `read` | 34 |
| `reuse_report/self_test.rs:459` | `run` | 53 |
| `reuse_report/self_test/requirement.rs:30` | `Cases::check` | 21 |
| `reuse_report/self_test/requirement.rs:233` | `run` | 48 |
| `reuse_report/tree.rs:22` | `resolve` | 3 |
| `reuse_report/tree.rs:39` | `scoped` | 32 |
| `reuse_report/tree.rs:52` | `rust` | 33 |
| `reuse_report/tree.rs:315` | `load` | 2 |
| `workflows/policy.rs:136` | `classify` | 1 |
| `workflows/self_test.rs:26` | `CASES` | 6 |
| `workflows/self_test.rs:498` | `check_admission` | 2 |

INSPECTED by DeepSeek at `bd123ae1`. The seat read the top candidates
for each row and the module neighbours named in its reasons. These
included `parse_cell` and the usage error's `Display`, `workflows::run`,
`fuzz_deny::check`, `wipe::capture::resolve`, `check_roles` and `heading`
in `os/contract.rs`, `bans::read`, `read` in `seams/self_test.rs`,
`Lexer::advance` and the syntax parser's `advance`. It compared
`Site::identity` with `identity` in `os/binding.rs`, the `Inventory` types
in `os/inventory.rs` and `workflows.rs`, `tree::Snapshot` and `tree::load`,
`parse` in `workflows/manifest.rs`, `check` in `pure/self_test.rs`, the
two `verdict` functions in `bans/canary.rs` and `fuzz.rs`, and
`check_admission` in `workflows/self_test.rs`.

DeepSeek compared the manual row, `.github/workflows/ci.yml`, with its
sibling steps. The new step follows `trailers pr` in the same `trailers`
job. Both use `cargo --locked xtask` and take inputs through `env`.
The shell quotes both pull request SHAs and runs the command directly,
so a refusal fails the step. It adds no `uses:`, `if:` or permissions.
The same-repository guard, the aggregate's `needs` and every sibling's
inputs stay unchanged. The only checkout change is `fetch-depth: 0`.
The policy allows it only in this job of the PR workflow and pins the
reviewed workflow bytes. The comparison raised no finding.
