<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #396, checking consistency verdicts and callers

Class P. Branch `396-consistency-gate`. The reviewed range is
`27b23d19..c1a38a93`. The review and checks took place on 2026-12-14 UTC.
Short source paths below start at `crates/xtask/src/`.

## What the change does

INSPECTED the [review rules](../workflow.md#3a-reuse-and-consistency),
the two report modes and their callers. The old check counted verdicts
by identity but discarded the labels and scores. A byte-equal copy
could pass as `[new]`. In a separate case, a change to a shared table
reader affected an unchanged caller in the fuzz manifest reader.

The existing same-repository PR job runs
`cargo --locked xtask reuse-report --require <base> <head>`.
The renderer and reader now independently retain the top candidate
or its absence for each full identity, including the character span.
They must agree. The reader keeps the first maximum on ties and resets
at each new row. The check joins each label to its own identity across
records and refuses `[new]` at **100 or more**. Equal names and matching
nonempty type lists reach 80. An equal name and initializer reach 100.
A higher threshold would miss the copied `GIB2` constant.

There are no exemptions for ranked definitions, including tests, doubles,
simulators, fuzz targets and sibling trait methods. Separate implementations
can warrant a reasoned `[departure]`. Scores below 100 and empty candidate
lists still need comparison. Reviewers check that a claim of reuse
corresponds to an actual use.

Before every commit, including fixes, implementers check the isolated
change against `HEAD` and the whole change against the merge base.
The worktree report adds sorted, tab-free `# strong` lines for displayed
strong matches and uncapped `# caller` lines for possible references to
edited functions, methods and named closures. This includes unchanged,
inactive and non-ignored untracked Rust sources. The warnings are
advisory. Ambiguous names, indirection, renames and generated calls
still need tracing by hand.

## Seats and departures

INSPECTED the dispatch results. Codex (`codex`, `gpt-6.3-astra`, xhigh,
Codex CLI) wrote the design, its corrections and the implementation.
The results do not establish the service tier. Neither reviewer wrote
the design or implementation. No dispatch reported quota headroom.

| Seat and revision | Agent, served model and effort | Result |
|---|---|---|
| Pre-code contract, design v1 | `gemini`, `gemini-4-neon-high`, high | PASS, four minors (uncalibrated on IronAFS) |
| First code review and consistency verdicts, `27b23d19..c1a38a93` | `gemini`, `gemini-4-neon-high`, high | PASS, no findings, 54 verdicts (uncalibrated on IronAFS) |
| Second-family check at the same pins, initial dispatch | `deepseek`, `deepseek-flash`, max | Turn cap reached without a verdict |
| Same session resumed, same scope | `deepseek`, `deepseek-flash`, max | PASS, 54 agreements and one minor about two reasons (uncalibrated on IronAFS) |
| Second-family recheck of both revised reasons at `a9d07738` | `deepseek`, `deepseek-flash`, default | PASS, no findings (uncalibrated on IronAFS) |

[Workflow §2](../workflow.md#seats-by-class) lists GLM first for
Codex-written code. Gemini took the first review here. Both Gemini
runs used high, the consistency pass pin, above the usual medium for
class P contracts and code. The code reviewer worked in a tracked-only
checkout. DeepSeek used max for the 54 verdicts, above the default in
the consistency row. Only the resumed session returned those verdicts.
The owner's rule allowed both the check and the recheck during peak
hours, a departure from §2's off-peak restriction.

## Pre-code design review

INSPECTED the source re-check at
`27b23d19b9899c58c2d1d12d2db7fafc2afbbb66` against the issue's
`dfb62f42`. The CI invocation, local checks and loss of scores and labels
still matched the issue. Two historical claims needed qualification.

- [The simulator follow-up](2026-11-21-m2a-96-simmodels-part2.md)
  records 25 strong `[new]` rows in the earlier review. These included
  distinct implementations. Commit `28305a32` moved the byte-equal
  `GIB2` (100) and `lookup` (140) pairs to fixtures and documented
  the separate test binaries.
- [The inventory review](2026-12-13-393-inventory-reader.md) records
  that verification raised the risk and the implementer confirmed it.
  Fix 1 dropped a valid appendix row and accepted a short one.
  Fix 2 restored the shared splitter.

Gemini reviewed v1, SHA-256
`721801c437be2aa86ba700893bdcddc5420c941919c71cd39bb2f3e8fba0aecb`.
The implementer worked from v2, SHA-256
`da13d0d3cedf30aac6869373aed7b0523a81da4ac14ab00393fc7b0476a7c78b`,
after one design correction. The four minors below were fixed together.
The verdict covers v1. There was no separate v2 verification round.

| Finding | Tags | Correction in v2 and acceptance evidence |
|---|---|---|
| F1. The list of instructions to align omitted the embargo, fix rounds, commit and squash checks, record contents and warning format. | `origin: pre-existing`, `kind: consistency between parts` | Expanded the list. The workflow, contributor and agent instructions, three skills, record guide and module documentation now cover the affected steps. Under embargo the extra check waits until disclosure. |
| F2. The local plant could fail the length or licence check before demonstrating a successful aggregate. | `origin: pre-existing`, `kind: missing mechanism` | Stage the tracked edit only and give the untracked duplicate an SPDX header. Both changes appeared in the worktree output and the offline aggregate passed. |
| F3. Wildcard and module aliases could produce spurious references. Import lines were ambiguous. | `origin: pre-existing`, `kind: contract` | Skip `as _`, `self as …` and import spans when counting references. Follow re-exports with a visited set. The worktree fixture checks the exact callers through a cycle of aliases. |
| F4. The second seat could be routed as an ordinary class P verification. | `origin: pre-existing`, `kind: contract` | Both seats use the consistency pass row in every class. Checked §2, §3 step 5, §3a and the review instructions against that rule. |

The design reviewer checked the score arithmetic by inspection.
Execution evidence follows. Live issue and PR metadata were outside
that review.

## Implementation and code review

EXECUTED by the implementer on macOS arm64. Before each commit,
`cargo xtask reuse-report --worktree HEAD` exited 0.
The whole-change runs used `--worktree 27b23d19`, the same base for
the first commit. The final worktree and committed inventories agree
on all identities and ordered candidates.

| Commit | Parent | Change | Added / changed | Highest score |
|---|---|---|---:|---:|
| `026f1cef` | `27b23d19` | Bind verdicts to ranked sites and check the threshold | 10 / 19 | 66 |
| `d1d8b986` | `026f1cef` | Show strong matches and possible callers locally | 12 / 16 | 80 |
| `c1a38a93` | `d1d8b986` | Align the review and contributor instructions | 0 / 0 | none |

INSPECTED the first review for the class P change to the code, CI
contract and rules. Gemini reported no findings. It reported passing
formatting, workspace Clippy, nextest, doc-tests and the reuse self-test
on macOS arm64. It could not observe the disposable CLI replays, the
planted aggregate, hosted checks or this record. The first two are
covered by the implementer's runs below.

The target base above is an ancestor of
`c1a38a93c3374b0b85521f9948acd9a54a83673f`, whose tree is
`9d976458680ca072d29002ebb20fec37cc782c3e`. There was no merge of
`main` and no code fix round. Neither trigger for a separate fresh
whole-change read in §3 step 8 applied. This record changes no
scoped path.

### Tests before and after the implementation

EXECUTED with `cargo nextest run -p xtask --retries 0 --no-tests fail`
and the named selections. Each failing run below exited 100.

| Test | Failure on the earlier code | Passing evidence |
|---|---|---|
| `reuse_report_plants_enforce_verdicts` | At the base, dropped and swapped tops and four strong `[new]` verdicts passed. The planted scores themselves matched. | At `026f1cef`, all 45 tests selected by `reuse_report` passed. The new test checks the set of 50 executed case names and the empty failure list. |
| `worktree_reports_strong_matches_and_unchanged_callers` | A direct call in the first plant also affected ranking. With a function value isolating the test, the gate alone reported neither callers nor the static match. | The caller index reported exactly seven sites and the `RATE` match. The committed report had no warning lines. |
| `worktree_tracks_edited_methods_and_closures_without_self_calls_or_bindings` | The first index included a parameter declaration in `quiet`. | Recording bound parameter positions removed that hit. Exact method, closure, self-call, ambiguity and no-hit expectations passed. The `reuse_report os::scan` selection passed 71 tests at `d1d8b986`. |

### The threshold through the CLI

EXECUTED in a disposable full workspace from `d1d8b986`. The next commit
changed instructions only. The fixture base was
`b7a9b70b927879c327c8497f8aaef0f57ea2d263` and the source head was
`b8774782885506c88c0b5d983223e26792b6556d`. The locked range report
exited 0. Equal names and type lists contributed 80. Seven shared
five-token windows out of 22, 21 and 20 added 19, 20 and 21 points.

The nine runs used `cargo --locked xtask reuse-report --require <base> <head>`
with that fixture base and the record heads below. Eight verdicts were
split in reverse order across two records. Sites in the table are in
`crates/alpha/tests/scores.rs` and the corresponding candidates in
`crates/alpha/src/lib.rs`. Numbers after the line are character spans.

| Label and site | Top candidate | Score | Record head | Exit |
|---|---|---:|---|---:|
| `[new]` below, line 2, `55..111` | below, line 1, `0..53` | 99 | `a35b03c6` | 0 |
| `[new]` equal, line 1, `0..54` | equal, line 2, `54..107` | 100 | `1f062252` | 1 |
| `[new]` above, line 4, `126..179` | above, line 3, `108..161` | 101 | `c321fdcd` | 1 |
| `[new]` GIB2, line 5, `180..219` | GIB2, line 4, `162..188` | 100 | `ec810e99` | 1 |
| `[new]` Read for C, get, line 6, `277..302` | Read for A, get, line 5, `207..232` | 140 | `54116031` | 1 |
| `[reuses]` equal, line 1, `0..54` | equal, line 2, `54..107` | 100 | `deeb9f0f` | 0 |
| `[extends]` equal, line 1, `0..54` | equal, line 2, `54..107` | 100 | `25a19531` | 0 |
| `[departure]` equal, line 1, `0..54` | equal, line 2, `54..107` | 100 | `5ca19eb2` | 0 |
| `[finding]` equal, line 1, `0..54` | equal, line 2, `54..107` | 100 | `678de1cb` | 0 |

Each refusal identified one violation in `docs/reviews/pass.md` for
`equal` or `docs/reviews/other.md` for the other three. It gave the
label, both full identities, score, threshold 100 and all four alternative
labels. Each acceptance reported eight verdicts. The synthetic `[reuses]`
case claims a call that the body never makes. It demonstrates why a
reviewer must check actual use.

The first of two tied `get` candidates won by site order. The second
`GIB2` on line 5 (`220..258`) kept its own score. In the isolated test
it scored 40 and `Fresh` had no hit. In the full workspace each scored
60 against other definitions. The initial setup stopped on that
difference. The replay kept both and added `StandaloneMarker` to exercise
a row without hits. The reader and self-test cases also checked detached,
malformed, dropped, lowered and swapped scores, stale pins, missing,
duplicate and unrelated verdicts, exclusions and an empty ranked set.

### Worktree warnings

EXECUTED at `c1a38a93` in a separate checkout. A local rename in
`heading` reached `adr_rows` at `os/inventory.rs:605` through
`atx_heading`. The import itself produced no caller line.
`cargo xtask reuse-report --worktree HEAD` exited 0. That edit was
restored before the following two plants ran together.

- The untracked, SPDX-marked `duplicate.rs:4` produced two `# strong`
  matches for `GIB2`, each 100, at
  `crates/ironafs-sim/src/model/fixtures.rs:17` and
  `crates/ironafs-sim/tests/it/support.rs:95`.
- Only the local rename inside `os/inventory.rs:866` (`split_cells`)
  was staged. The five `# caller` hits under `crates/xtask/src/` were
  the unchanged `fuzz/manifest.rs:256` (`appendix`),
  `os/inventory.rs` lines 658, 754 and 778 (`adr_rows`, `table_heading`,
  `adr_row`) and `os/inventory/tests.rs:1116`
  (`split_cells_keeps_escaped_bars`). Both plants stayed out of the branch.

### Workspace checks

EXECUTED by the implementer at `c1a38a93` on macOS arm64.

| Command | Result |
|---|---|
| `cargo fmt --all --check` and `cargo clippy --all-targets --workspace` | Both exited 0. The final lint was clean after separating the top checks and formatting the split records directly. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | Exit 0, 2,245 passed across 24 binaries. The one skipped test is the simulator supervisor's subprocess fixture. |
| `cargo nextest run --workspace --profile ci --retries 0 --no-tests fail --locked` | Exit 0, the same 2,245 passed, including `reuse_report_plants_enforce_verdicts`. |
| `cargo test --doc --workspace` | Exit 0, 80 passed. |
| `cargo --locked xtask reuse-report --self-test` | Exit 0, including the same requirement plants and historical controls. |
| `cargo --locked xtask reuse-report --require 27b23d19 c1a38a93` | Exit 1 before this record, as expected. The diagnostic was “missing Consistency pass section in changed review records”. |

Both initial `cargo xtask check` runs exited 1 at the final advisory
database lock in a read-only home. The first clean run also reported
a leaky pass for `syntax::parse_generated_document_reads_back_its_model`.
The cause was undetermined. It passed in the standalone and subsequent
runs. Both clean and planted checks exited 0 with writable copies of
the cached advisory database and a temporary launcher passing
`--offline` to `cargo deny`. Both ran the same unit and doc-tests.
REUSE covered 917 of 917 files and 918 of 918 respectively. The host
had no applicable foreign item for `check-abi`. The advisory results
cover the cache at the time of execution.

INSPECTED the unchanged [CI workflow](../../.github/workflows/ci.yml).
The workspace test job includes the named plant. The same-repository
`trailers` job passes the PR base and head to the locked check.
MISSING at this review pin are a hosted run ID and head, the hosted
test and trailers results and the squash revision on `main`.

## Consistency pass

Commit: c1a38a93c3374b0b85521f9948acd9a54a83673f

EXECUTED `cargo xtask reuse-report 27b23d19..HEAD` at the commit above.
The result matched the implementer's committed-range report byte for
byte. The 15 Rust paths yielded 22 added and 32 changed definitions,
144 displayed candidates at floor 40 and cap 5, and a maximum score
of 80. Fifteen definitions had no displayed candidate. There were no
manual, moved, removed, declaration or context rows. The single list
below contains 30 extensions, 10 reuses, 13 new items and one departure.

INSPECTED both reviews against that list. Gemini (`gemini-4-neon-high`,
high) wrote all 54 verdicts. Its reasons identify the top matches and
additional comparisons, including the three other `Report` types,
`PathUse`, `Scan`, the two closure readers and the self-test fixtures.
Two labels differ from the implementer's table. `item_names` calls the
extracted `item_name`. Conversely, `warnings` runs alongside `synthetic`
and checks comment lines that the latter's tabular reader skips.

DeepSeek (`deepseek-flash`, max) checked each label and reason, including
the 15 rows without hits. It agreed on all 54. Its comparisons included
the OS scanner and operand reader, the score index, fixture and property
helpers, the report readers and the other domain-specific matches named
below. It used the supplied top candidates, scores and cuts, compared
source beyond those matches by inspection and checked names and lines.
It did not independently recompute spans, rescore candidates or run tests.

**Minor, fixed in this record** (`origin: pre-existing`,
`kind: consistency between parts`). DeepSeek found that the two
`[new]` reasons for `Rankings` and `Callers::warn` omitted concrete
comparisons. At `a9d07738`, DeepSeek Flash checked both revised reasons
against the source. It confirmed every named comparison site and found
`[new]` correct for both. No findings.

**Process note.** The first recheck used line numbers from the diff
instead of the record. DeepSeek checked `Reference` and `File::binding`
and agreed with both labels. Its one low note concerned the wording
for `PathUse`. The run was discarded and repeated with the correct
lines. A source check confirmed that `PathUse::call` is optional.
The `Reference` reason below now says so.

**Coverage limit.** DeepSeek received the verdicts and the implementer's
table of top matches and cut counts. Its brief omitted the full range
output required by [§3 step 5](../workflow.md#3-how-a-change-runs).
The evidence does not establish a read of every displayed candidate
by either seat. The local reconciliation confirms the identities, order,
top matches and counts. The full-report check still needs confirmation
before finalisation under §3a.

### Manual comparisons and callers

INSPECTED the seven prose paths outside the inventory. `AGENTS.md`,
`CONTRIBUTING.md`, `docs/workflow.md`, `docs/reviews/README.md` and the
`land-change`, `review-lanes` and `rust-review` skills agree on the
per-commit check, review responsibilities and threshold. The workflow
keeps the authorship, controller and embargo exclusions. The local
aggregate and the CI job use the same report implementation. No
workflow, operational configuration or dependency changed.

INSPECTED the implementer's caller checks against the reported tests.
The worktree search is lexical. The implementer used visibility, receiver
types and imports to distinguish unrelated `read`, `check`, `run` and
iterator calls.

| Callers | Expected and observed behaviour |
|---|---|
| `scan` through `declared_names` and `item_names`, and `items::File::read` | Both use the same bounded declaration search. The OS scanner retained its file and nested scope behaviour and its direct-call rules. Scanner tests and the OS check passed. |
| `Inventory::read` and the destructuring test through `items::read`, `File::read`, `collect`, `closure` and `parameter` | Only the working head collects callers. The parameter and closure tests preserved normalisation while excluding declarations. The alias fixture includes methods, generics, values and an inactive closure. |
| `compare`, `tree::load`, `tree::report`, the row properties, `require::check` and `Cases::check_reports` | In-memory and Git inputs share the ranking path. Committed output stayed pinned after a working edit. Only working output acquired warnings. The historical, SHA-256 and planted cases passed. |
| `Inventory::rows`, `complete`, `Rows::check_candidates`, the reader tests and `Callers::warn` | The shared identity retained owner escaping, tabs and spans. The same-line tests distinguished the two constants. Only the warnings replace tabs with spaces. |
| `rows::read` and `record::sections` through `complete` and `require::check` | The legend round-tripped, heading boundaries and all five labels survived, and corrupt reports and stale or duplicate verdicts failed. The row and section properties and the nine CLI runs agreed. |
| `Cases::check` and `check_reports` in the score, doctored report, refusal and record cases, then `requirement::run` and `planted` in nextest and the CLI self-test | Refusals had the expected reason and exit 1. The 50 case names and the exact working warnings passed through the shared fixtures. The aggregate retained a successful exit with both warnings present. |

### Candidate cuts

The cap cut 358 entries across these 15 definitions. Every other
definition had zero cut.

| Cut per definition | Definitions |
|---:|---|
| 1 | `tree::report` |
| 2 | `tree::load` |
| 6 | `self_test::planted` |
| 7 | `Callers::index` |
| 9 | `Site::identity` |
| 10 | `Site::binding` |
| 23 | `score::legend`, `Cases::check` |
| 26 | `require::check` |
| 30 | `self_test::warnings` |
| 33 | `items::read` |
| 35 | `items::File::read` |
| 38 | `require::rows::read` |
| 55 | `requirement::run` |
| 60 | `Inventory::read` |

### Verdicts

- [reuses] crates/xtask/src/os/scan.rs:247 - item_names	fn	11628..11812 | Refactors item_names to delegate per-item token search to extracted item_name. Top candidate os/scan.rs:234 declared_names is its caller.
- [extends] crates/xtask/src/os/scan.rs:256 - item_name	fn	11880..12121 | Extracts the single-item declaration token search from item_names for shared use by os::scan::item_names and reuse_report::items::File::read. No displayed candidates.
- [extends] crates/xtask/src/reuse_report.rs:117 impl(Site) binding	fn	4893..5323 | Factors owner percent-encoding and binding formatting out of Site::identity so Site::identity and Callers::warn share it. Top candidate wipe/options.rs:75 Invocation::output_stem joins build output stems.
- [reuses] crates/xtask/src/reuse_report.rs:132 impl(Site) identity	fn	5329..5431 | Calls Site::binding and prepends path and line, preserving the existing identity format. Top candidate ironafs-sim/src/sched.rs:300 Failure::code formats simulator failure codes.
- [reuses] crates/xtask/src/reuse_report.rs:277 - compare	fn	10013..10174 | Calls Inventory::read with worktree=false and Inventory::rows, projecting Report::text. Top candidate os.rs:610 compare checks ironafs-os crate bindings.
- [new] crates/xtask/src/reuse_report.rs:283 - Rankings	type	10315..10373 | Both Report::ranked and require::rows::Rows::ranked need a score and candidate or an explicit absence for each full identity. The old Inventory::rows returned text and Rows::ranked held only identities. score::Index ranks individual sites and self_test::Entries keys by location alone.
- [new] crates/xtask/src/reuse_report.rs:285 - Report	struct	10375..10432 | Bundles rendered report text with its Rankings map. Compared ironafs-sim/src/witness.rs:147 Report, seams/census.rs:148 Report and workflows.rs:122 Report, all unrelated domain structs.
- [extends] crates/xtask/src/reuse_report.rs:291 - Inventory	struct	10502..10670 | Adds `callers: Option<Callers>` to existing reuse_report::Inventory. Top candidate os/inventory.rs:197 Inventory stores ADR rows.
- [extends] crates/xtask/src/reuse_report.rs:300 impl(Inventory) read	fn	10693..11702 | Extends Inventory::read with worktree mode to index working head callers through items::read. Top candidate bans.rs:552 read parses clippy.toml ban arrays.
- [extends] crates/xtask/src/reuse_report.rs:331 impl(Inventory) render	fn	11708..11906 | Extends Inventory::render to return Report preserving rankings from self.rows(). Top candidate ironafs-config/tests/it/syntax.rs:240 render generates synthetic config text.
- [extends] crates/xtask/src/reuse_report.rs:337 impl(Inventory) rows	fn	11912..14702 | Extends Inventory::rows to record top candidates in Rankings and append sorted tab-free # strong and # caller lines in worktree mode. Top candidate os/contract.rs:508 Contract::check_roles checks OS clauses.
- [new] crates/xtask/src/reuse_report/callers.rs:15 - Reference	struct	430..504 | Stores path, line and character offset of a lexical identifier hit. Compared ironafs-events/src/field.rs:301 Reference (32-byte opaque hash) and os::scan::PathUse (path text, line, callee token span and optional call span with argument spans).
- [new] crates/xtask/src/reuse_report/callers.rs:22 - Callers	struct	506..653 | Holds workspace-wide re-export aliases and identifier references across working Rust files. os::scan::Scan covers one file and score::Index stores ranking inputs.
- [departure] crates/xtask/src/reuse_report/callers.rs:28 impl(Callers) index	fn	674..2148 | Reuses rust_source::use_items, ident and os::grammar::plain_name while deliberately departing from os::scan::path_uses/calls_at because worktree caller warnings must include dot methods, generic calls and function values. Top candidate ironafs-events/src/catalogue.rs:153 Subsystem::index maps enum variants to indices.
- [new] crates/xtask/src/reuse_report/callers.rs:66 impl(Callers) warn	fn	2154..3371 | Follows transitive aliases with a visited set and emits uncapped # caller lines across files. os::scan::path_uses and Scan::words cover one file. In os/operand.rs:504 Reader::helper_uses rejects unexpected uses in the selected program. In seams/census.rs:654 Census::imports records scoped bindings.
- [new] crates/xtask/src/reuse_report/callers.rs:101 impl(Reference) enclosing	fn	3543..4014 | Binary-searches sorted reuse_report::Entry spans by path and character offset to find the innermost enclosing site including nested functions and closures. Compared os/operand.rs:1251 enclosing, which scans depth-0 CrateFile items by token index.
- [extends] crates/xtask/src/reuse_report/items.rs:64 - read	fn	1567..2111 | Extends items::read with optional Callers indexing over the already-lexed tokens. Top candidate pure.rs:737 read wraps fs::read.
- [extends] crates/xtask/src/reuse_report/items.rs:138 impl(File,<,'_,>) read	fn	3909..7073 | Extends File::read to collect declared token positions via os::scan::item_name and File::binding. Top candidate cell/runtime/tests.rs:594 Endless::read is an io::Read test double.
- [extends] crates/xtask/src/reuse_report/items.rs:245 impl(File,<,'_,>) collect	fn	8239..12218 | Extends File::collect to record parameter declaration positions for both defined and bodyless fn items while preserving signals.types gating. Top candidate cell/runtime.rs:224 collect reads child process pipes.
- [extends] crates/xtask/src/reuse_report/items.rs:379 impl(File,<,'_,>) parameter	fn	13236..14388 | Extends File::parameter to insert bound parameter token positions into declared. Top candidate os/operand.rs:1412 Call::parameter looks up precomputed spans.
- [extends] crates/xtask/src/reuse_report/items.rs:410 impl(File,<,'_,>) binding	fn	14394..14628 | Extracts the optional ref/mut modifier scan from File::closure for shared use by File::read and File::closure. Top candidate os/grammar.rs:1498 Walk::line reads token lines and Walk::binding checks shadowing.
- [reuses] crates/xtask/src/reuse_report/items.rs:422 impl(File,<,'_,>) closure	fn	14795..17478 | Calls File::binding and threads declared into File::parameter. Top candidate os/grammar.rs:2265 Walk::closure checks the closed OS row closure grammar.
- [extends] crates/xtask/src/reuse_report/require.rs:56 - complete	fn	1961..4060 | Extends require::complete to verify parsed Rows::ranked against renderer Report::ranked and return Rankings. Top candidate reuse_report/tree.rs:234 load loads tree snapshots.
- [extends] crates/xtask/src/reuse_report/require.rs:114 - check	fn	4062..6443 | Extends require::check to join (label, id) against Rankings and refuse [new] when top score >= STRONG. Top candidate os/contract.rs:508 Contract::check_roles checks OS clauses.
- [extends] crates/xtask/src/reuse_report/require/record.rs:12 - Section	struct	301..415 | Extends Section::verdicts to store each verdict's borrowed label beside its identity. No displayed candidates.
- [extends] crates/xtask/src/reuse_report/require/record.rs:39 - verdict	fn	1176..1989 | Extends record::verdict to return the validated label with the identity. Top candidate bans/canary.rs:261 verdict evaluates clippy canary diagnostics.
- [extends] crates/xtask/src/reuse_report/require/record/tests.rs:11 - sections_preserve_identity_and_stop_at_a_peer_or_parent	fn	240..1436 | Extends existing property test to assert label preservation across all five labels. Top candidate ironafs-events/src/limit/tests.rs:123 loss_counters_record_and_take tests event loss counters.
- [extends] crates/xtask/src/reuse_report/require/rows.rs:15 - Rows	struct	339..613 | Extends Rows::ranked from `BTreeSet<String>` to Rankings. No displayed candidates.
- [extends] crates/xtask/src/reuse_report/require/rows.rs:42 impl(Rows) row	fn	1303..3404 | Extends Rows::row to bind candidate lines to the current ranked identity, retain the first maximum score, and reset on non-candidate rows. Top candidate fuzz/registry.rs:264 row parses fuzz registry TSV rows.
- [extends] crates/xtask/src/reuse_report/require/rows.rs:113 - read	fn	3843..4558 | Extends rows::read to thread `Option<String>` ranking state through Rows::row. Top candidate abi/tests.rs:238 read parses C ABI test declarations.
- [extends] crates/xtask/src/reuse_report/require/rows/tests.rs:12 - rows_keep_each_ranked_kind_and_ignore_bodyless_declarations	fn	293..1640 | Extends existing property test to assert found.ranked matches renderer report.ranked with worktree=false. No displayed candidates.
- [reuses] crates/xtask/src/reuse_report/require/rows/tests.rs:47 - rows_keep_the_first_maximum_and_reset_at_each_site	fn	1642..2998 | Reuses Property, score::legend and rows::read to verify out-of-order scores, ties, empty-row reset and detached candidate refusal. No displayed candidates.
- [new] crates/xtask/src/reuse_report/score.rs:14 - STRONG	const	412..449 | Defines the single policy threshold STRONG = 100 shared by --require, legend and worktree warnings. Top candidate ironafs-xdr/src/decode/tests.rs:944 S_MIN is an unrelated XDR byte length.
- [extends] crates/xtask/src/reuse_report/score.rs:24 - legend	fn	670..1536 | Extends score::legend to publish the STRONG threshold line. Top candidate ironafs-os/src/dump/harness.rs:66 own_status reads process status.
- [extends] crates/xtask/src/reuse_report/self_test.rs:40 - NEW	const	1165..2052 | Extends existing NEW fixture by adding an untracked function-value reference wrap(edit). No displayed candidates.
- [new] crates/xtask/src/reuse_report/self_test.rs:302 - warnings	fn	9927..11483 | Checks sorted, tab-free # caller and # strong lines. The adjacent self_test.rs:181 synthetic uses entries to check tabular rows and skips these comments. The two checks run independently in planted.
- [extends] crates/xtask/src/reuse_report/self_test.rs:344 - planted	fn	11485..15380 | Extends planted with unchanged callers/aliases/exclusions, warnings check, and committed-mode non-leakage check. Top candidate self_test.rs:453 historical checks archived regression fixtures.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:19 - TESTS	const	734..785 | Names the score-threshold fixture path alongside LIB, RECORD and OTHER. No displayed candidates.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:20 - ORIGINALS	const	786..1094 | Supplies baseline functions, GIB2 constant and tied sibling Read impls for threshold tests. Existing PAIR has empty bodies and cannot produce these scores.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:29 - SCORES	const	1245..1574 | Supplies planted definitions at scores 99, 100, 101, 140, same-line 100/40 constants and empty-hit struct. Existing NEW fixture does not straddle the threshold.
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:37 - Cases	struct	1576..1705 | Extends Cases with `checked: BTreeSet<String>` to record executed case identities. No displayed candidates.
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:50 impl(Cases,<,'_,>) check	fn	1911..2504 | Extends Cases::check to record each case name and require exit_code() == 1 on refusals. Top candidate ironafs-xdr/tests/it/decode_invariants.rs:101 check verifies XDR decode determinism.
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:63 impl(Cases,<,'_,>) check_reports	fn	2510..3478 | Extends Cases::check_reports to keep renderer Rankings while substituting doctored report text, record case names and require exit code 1. Top candidate pure/self_test.rs:1070 Build::check tests pure-crate builds.
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:88 impl(Cases,<,'_,>) doctored	fn	3484..5629 | Extends Cases::doctored with detached, dropped, swapped and malformed-score cases via check_reports. Top candidate requirement.rs:373 Cases::records tests review record parsing.
- [reuses] crates/xtask/src/reuse_report/self_test/requirement.rs:141 impl(Cases,<,'_,>) scores	fn	5635..9671 | Reuses Cases::change, report, Cases::check and Cases::check_reports to verify threshold boundary, test constant, sibling methods, split reversed records and all four relabellings. Top candidate os.rs:1281 files_for runs cargo check.
- [new] crates/xtask/src/reuse_report/self_test/requirement.rs:236 impl(Cases,<,'_,>) tops	fn	9677..11378 | Asserts exact top candidate lines by full identity including span. Compared self_test::entries (keys by location only, cannot distinguish same-line constants) and top candidate os/binding.rs:1301 Names::constant (classifies C/Rust names).
- [extends] crates/xtask/src/reuse_report/self_test/requirement.rs:422 - run	fn	16650..20159 | Extends requirement::run to invoke Cases::scores and return executed case names. Top candidate fuzz_deny/self_test.rs:116 run is a sibling self-test runner.
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:54 - reuse_report_plants_enforce_verdicts	fn	2035..3807 | Calls requirement::run in fixture::test_dir and asserts all 50 executed case identities and zero failures, following adjacent report_reads_sha256_commits_and_blobs.
- [reuses] crates/xtask/src/reuse_report/self_test/tests.rs:117 - worktree_reports_strong_matches_and_unchanged_callers	fn	3809..4137 | Calls self_test::planted in fixture::test_dir and asserts zero failures, matching sibling wrapper seams/tests.rs:531 workspace_check_reports_exact_written_implementations.
- [extends] crates/xtask/src/reuse_report/tests.rs:430 - report_normalizes_only_bound_names_in_destructured_parameters	fn	13118..13891 | Updates existing items::read call with callers=None while preserving destructuring assertions. No displayed candidates.
- [reuses] crates/xtask/src/reuse_report/tests.rs:571 - worktree_tracks_edited_methods_and_closures_without_self_calls_or_bindings	fn	18161..19699 | Reuses Inventory::read and Inventory::rows to verify in-memory worktree caller and strong-match warnings. Top candidate self_test.rs:302 warnings checks the git fixture.
- [new] crates/xtask/src/reuse_report/tests.rs:581 worktree_tracks_edited_methods_and_closures_without_self_calls_or_bindings sources	closure	18590..18753 | Local two-file Sources helper keeping b.rs unchanged across base and head. Compared reuse_report/tests.rs:8 rows which only builds a single-file map.
- [reuses] crates/xtask/src/reuse_report/tree.rs:207 - report	fn	7056..7443 | Delegates to tree::load and Inventory::render, projecting Report::text for range and worktree CLI callers. Top candidate seams/census.rs:167 report runs seam census.
- [extends] crates/xtask/src/reuse_report/tree.rs:234 - load	fn	8004..9726 | Extends tree::load to pass head.is_none() as worktree mode into Inventory::read. Top candidate metadata.rs:136 load runs cargo metadata.
