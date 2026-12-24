<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #402, checking the Linux ABI header mirror

Class S. Branch `402-mirror-check`. Base
`bfacd5577d961a26e9c60ec7a5e5ca4dcb3d8451`. The implementation is
`e4d8c6b00cce63d86ee15f1f0c64ca34bc6b24f0` (tree `61bc695f`). The
consistency fix is `fc4df348cab9a0a306f7e1de78c4907823f595c8`.

## What the change does

The checker accepts the staged `approved_headers` mirror for a wholly
approved row and checks implemented headers through `code.headers`.
Both mirrors use the existing header validation. The inventory readers
refuse duplicate row identities, and the ABI check shares the inventory
read before selecting rows for proof. The live OS check still matches
24 rows and 62 sites.

## Seats and departures

The author family is OpenAI. `codex:gpt-6.2-sol` wrote the design at
high effort and wrote all code. OpenAI is excluded from the required
review seats. Quota headroom was not reported.

- The pre-code design and its scoped verification used the Class S
  design route. The implementation used the Class S code-review route,
  with a separate security review as in [#393](2026-12-13-393-inventory-reader.md).
  Gemini served `gemini-4-neon-high` for security in both phases
  (uncalibrated on IronAFS).
- DeepSeek served `deepseek-flash` at max. Its peak-window departure
  followed the owner's rule to proceed without parking a seat for the
  window.
- The design security seat used a tracked-only clone with repository
  access, a named departure from workflow §2 until #397.
- The consistency pass used GLM as verdict writer and DeepSeek as the
  second non-author family. [Workflow routing](../workflow.md#model-routing)

## Pre-code design and fix round 1

EXECUTED on macOS arm64 at `bfacd557`. The baseline passed 1,212 xtask
tests. `check-os`, `check-os --self-test` and `check-abi --self-test`
exited 0. Planting `linux/rtnetlink.h` in row 23's ADR header cell
produced the single `code.headers` mismatch, `expected
["linux/rtnetlink.h"], found []`, with and without staged
`approved_headers`. A code shell produced `code is recorded, but it is
implemented nowhere`.

Design v1 has SHA-256 prefix `8c86783a8ca2a302`. The initial seats ran
at 02:03 UTC on 2026-12-15. Design v2 has prefix `175a1693d083009e`.

| Scope | Seat | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| v1 | `glm`, design | `glm-5.3` | high | PASS, one minor (F2) | not reported |
| v1 | `deepseek`, design | `deepseek-flash` | max | FAIL, one major (F1) | not reported |
| v1 | `gemini`, security | `gemini-4-neon-high` | high | PASS, zero findings (uncalibrated on IronAFS) | not reported |
| v2 | `deepseek`, scoped design verification | `deepseek-flash` | max | PASS, F1 fixed, one new minor (V1) | not reported |
| v2 | `glm`, scoped design verification | `glm-5.3` | high | PASS, F2 fixed | not reported |

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| F1, DeepSeek major. The design rewrote accepted ADR 0005 and ADR 0011 text. | `origin: pre-existing`, `kind: contract` | Fixed and verified in v2. The ADR text stays as reviewed by #411, per `docs/adr/README.md:64–66`. The stale-wording sweep covers the four `TODO(#402)` comments and checker code and tests. |
| F2, GLM minor. The ABI-gate fixture mechanism was unspecified. | `origin: pre-existing`, `kind: missing mechanism` | Fixed and verified in v2. Load the fixture workspace via `metadata::load(Some(fixture_manifest), &[])`, then run `check_target` and assert an empty proof directory and an absent build directory. |
| V1, DeepSeek verification minor. Line 129 was reportedly dropped from the TODO list. | `origin: introduced by fix round 1` (alleged), `kind: other` | Refuted by the controller. V1, v2 and the inlined diff all give `os/inventory.rs:19,129,949`. |

V2 changed two paragraphs. DeepSeek went from one major to zero. GLM
and Gemini reported zero majors. Both confirmed findings closed and
the sole new report was refuted. The stop rule was met after one
design fix round.

## Implementation and review rounds

EXECUTED the rule 15 red and green for
`os::inventory::tests::approved_linux_row_accepts_its_staged_headers`.
On unchanged production code the test failed with exit 100 and this
exact violation. After the change it passed with exit 0.

```text
sites.json row 23 (linux-rtnetlink) code.headers differs from the ADR's Linux ABI headers: expected ["linux/rtnetlink.h"], found []
```

The first code review covered `bfacd557..e4d8c6b0`.

| Seat | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|
| `glm`, code | `glm-5.4` | high | PASS, zero findings | not reported |
| `deepseek`, code | `deepseek-flash` | max | PASS, zero findings | not reported |
| `gemini`, security | `gemini-4-neon-high` | high | PASS, zero findings (uncalibrated on IronAFS) | not reported |

GLM's first launch ended at the key pre-check with HTTP 429, a shared
request-rate limit. The controller relaunched at 03:22 UTC under the
shared GLM lock. The run reached its 80-turn cap and resumed in the same
session to pass. DeepSeek reached its 100-turn cap and resumed in the
same session to pass. The pre-check and capped attempts were void.
The code seats reported no findings. The subsequent fix came from the
consistency review below.

## Command evidence

EXECUTED by the controller at `e4d8c6b0` on macOS arm64. All commands
below exited 0.

| Command | Result |
|---|---|
| `cargo fmt --all --check` | Passed. |
| `cargo clippy --all-targets --workspace --locked` | Passed on the host and with `--target x86_64-unknown-linux-gnu` and `--target x86_64-pc-windows-msvc`. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | 2,270 passed, one leaky and one skipped. |
| `cargo test --doc --workspace` | Passed. |
| `cargo --locked xtask check-os` | Matched 24 rows and 62 sites. |
| `cargo --locked xtask check-os --self-test` | Accepted 29 forms and caught 314 plants. |
| `cargo --locked xtask check-abi --self-test` | Passed. |
| `cargo xtask check` | Passed. |

The implementer's pre-edit `reuse-report --worktree` was empty. The
post-edit reports against HEAD and the merge base agreed. The first
implementer workspace nextest run timed out in the existing reuse-report
verdict test under parallel load. The isolated rerun and the controller's
workspace run passed.

EXECUTED in CI run 49464589935 at `3c20e311`; all 18 checks passed.
The `test` job (ubuntu-24.04, x86_64 GNU) ran 2,336 tests, including
`checked_row_headers_reach_the_macro_scan_and_c_assertions_in_order`
(PASS). `check-abi --target` accepted every selected row on the GNU
lanes and reported `withheld linux-fdpass: MISSING SCM_PIDFD` on the
musl lanes. Both glibc 2.28 lanes reported exactly
`partial linux-fdpass: MISSING SCM_PIDFD`.

EXECUTED natively on aarch64-unknown-linux-musl (Alpine 3.25, GCC
15.2.0, Rust 1.100.0) at `3c20e311`, because no CI lane builds xtask
for musl: `cargo nextest run -p xtask --retries 0 --no-tests fail`
passed all 1,225 tests, including
`checked_row_headers_reach_the_native_musl_absence_probe_in_order` and
`checked_row_headers_reach_the_macro_scan_and_c_assertions_in_order`.
A first run with the build directory on a host-shared mount failed one
unrelated test, `files::tests::replace_staged_does_not_reopen_the_staged_name`,
because that mount refuses `mkfifo`. The rerun with the build directory
inside the container passed.

## Consistency findings and fix

INSPECTED `cargo xtask reuse-report bfacd557..e4d8c6b0`. It gave
135 added or changed rows, five with a top score of at least 100,
five manual fixture paths and four removed rows. Both seats covered
all 135 identities. The verdict reasons below record the candidate
and neighbour comparisons. The report used floor 40 and cap 5. On 44
rows the cap cut 651 further candidates in all. After `fc4df348` the
report `bfacd557..fc4df348` has the same 135 rows, with only the
seven `snapshot.rs` rows moved.

| Seat | Served model | Effort | Pin and verdict | Quota headroom |
|---|---|---|---|---|
| `glm`, verdict writer | `glm-5.3` | high | `bfacd557..e4d8c6b0`, 135 verdicts, zero findings | not reported |
| `deepseek`, second-family verifier | `deepseek-flash` | max | `bfacd557..e4d8c6b0`, checked 135 rows, PASS with 11 minors | not reported |
| `deepseek`, fix verification | `deepseek-flash` | max | `e4d8c6b0..fc4df348` and the 17 changed verdict lines at `d970ff07`, PASS, the finding fixed and every changed line correct; the run reached its turn cap and finished on a resume of the same session | not reported |

| Finding | Origin and kind | Disposition |
|---|---|---|
| `fuzz/manifest/self_test.rs` `PLANTED_SITES` label | `origin: pre-existing`, `kind: other` | Changed to `[extends]` for the expanded planted copy and staged mirror. |
| `abi/tests.rs` `row_files` reason | `origin: pre-existing`, `kind: other` | Explained why the Darwin fixture needs the builder on other hosts and why `row_of` supplies a different result. |
| `inventory/tests.rs` `both_readers_refuse_mirrored_duplicate_identities` label | `origin: pre-existing`, `kind: other` | Changed to `[reuses]` for the shared duplicate-identity fixture. |
| `fixtures.rs` `member_cases` reason | `origin: pre-existing`, `kind: other` | Distinguished duplicate JSON members from header names, statuses and malformed ADR rows. |
| `fixtures.rs` `duplicate_identity` reason | `origin: pre-existing`, `kind: other` | Named the duplicated row in both inputs and the absence of a match at the floor. |
| `fixtures.rs` `HEADERS` reason | `origin: pre-existing`, `kind: other` | Distinguished the two fixture headers from the five-header ABI list. |
| `fixtures.rs` `live_row` reason | `origin: pre-existing`, `kind: other` | Compared the candidates with the raw ADR row and copy returned as a `Pair`. |
| `os/self_test.rs` `plant` label | `origin: pre-existing`, `kind: other` | Changed to `[reuses]` for the existing helper made visible to inventory fixtures. |
| `inventory.rs` `parse_row_fields` label and reason | `origin: pre-existing`, `kind: other` | Changed to `[reuses]` and named the existing `text` helper and the `header_array` read. |
| `inventory.rs` `adr_rows` label and reason | `origin: pre-existing`, `kind: other` | Changed to `[reuses]` and named the shared `Identities` check. |
| `snapshot.rs` `compare` duplicated the five headings from `contract::Column::heading`. | `origin: pre-existing`, `kind: consistency between parts` | `[finding]` fixed at `fc4df348`. The comparison iterates `COLUMNS.map(Column::heading)`, sharing the mapping with the inventory table heading. The targeted test, format, Clippy and `cargo xtask reuse-report --worktree HEAD` exited 0. |

All ten verdict corrections were applied. The report for
`bfacd557..fc4df348` still has 135 rows. Only the seven `snapshot.rs`
rows moved. The final list has 58 `reuses`, 51 `new`, 24 `departure`
and two `extends` verdicts. The five top scores of at least 100 are
`run_cases` in `fuzz/manifest/self_test.rs`, and `header_cases`,
`representation_cases`, `cases` and `live_cases` in `fixtures.rs`.
The first three are departures and the last two reuse fixture logic.

## Consistency pass

Commit: fc4df348cab9a0a306f7e1de78c4907823f595c8

- [new] crates/xtask/src/abi.rs:1802 - rows_to_prove	fn	68176..68639 | Compared front.rs:102 is_empty, fuzz/manifest.rs:553 check_sites and os.rs:1636 run: name-only matches, and the edit makes this a pure filter over a parsed Inventory (reading moved to the new read_inventory), which none of them supplies.
- [reuses] crates/xtask/src/abi.rs:1818 - read_inventory	fn	68641..68843 | Body calls the existing os::read_inventory (os.rs:1354) and only maps its problems into Error::rules.
- [reuses] crates/xtask/src/abi.rs:1828 - applies_here	fn	69013..69317 | Now reads through the shared local read_inventory (abi.rs:1818) and rows_to_prove instead of its own copy; the run/lint_workspace candidates are other entry points.
- [reuses] crates/xtask/src/abi.rs:1870 - check_target	fn	70445..73449 | Reads the copy once via read_inventory (1818) and selects rows via rows_to_prove (1802); grants.rs:154 check, bans.rs:922 check_tree and wipe.rs:413 check_targets share only the fail-scaffold shape.
- [departure] crates/xtask/src/abi/self_test/qualified.rs:30 - run	fn	1466..2850 | Adds only `approved_headers: None` to the Row literal, required by Row's new field; the 80-83 sibling self-test drivers (length/abi/deps/fuzz/grants run) each plant their own domain.
- [departure] crates/xtask/src/abi/tests.rs:1102 - row_files	fn	37260..37705 | Drops the old #[cfg(target_os = "linux")] so the host-agnostic darwin_nodump test can build its crate dir; row_of (48) builds src/row declaration fixtures and returns Declarations, so it is not a reusable crate-dir builder.
- [reuses] crates/xtask/src/abi/tests.rs:1397 - invalid_inventory_writes_no_abi_or_build_input	fn	48249..50087 | Iterates the shared os::inventory::fixtures::cases list and asserts super::check_target's refusal for each expected case; rtnetlink's root is only the repo-path idiom.
- [reuses] crates/xtask/src/abi/tests.rs:1450 - wholly_approved_fdpass_supplies_no_selection_or_qualified_probe	fn	50089..52386 | Builds its row from fixtures::staged_fdpass and drives the existing read_inventory/rows_to_prove/check_target/prove_withheld.
- [new] crates/xtask/src/abi/tests.rs:1507 - linux_random_and_fdpass_preambles_keep_their_checked_c_inputs	fn	52388..54008 | The compared sibling tests (1669, os/inventory 1466/1212, 1571, 1614) pin other rows or targets; this one pins the random and fdpass preambles via checked_inventory and the production preamble/baseline.
- [new] crates/xtask/src/abi/tests.rs:1552 - RANDOM_DIRECTIVES	const	54010..54286 | The pinned directive list of the linux-random preamble; nothing above the floor matched.
- [new] crates/xtask/src/abi/tests.rs:1563 - c_directives	fn	54288..54467 | census implementation_rows filters the seams report's lines and include_names extracts names only; neither keeps both #define and #include lines of a C preamble.
- [reuses] crates/xtask/src/abi/tests.rs:1571 - darwin_nodump_reports_stale_linux_facts_and_accepts_its_platform_record	fn	54469..55932 | Builds its crate from the shared fixtures DARWIN_NODUMP/DARWIN_NODUMP_ABI/darwin_nodump plus row_files, then drives read_inventory/read_row_declarations/fact_differences.
- [reuses] crates/xtask/src/abi/tests.rs:1614 - a_shared_rows_linux_headers_stay_out_of_a_darwin_input	fn	56109..57660 | Keeps driving checked_inventory/preamble/c_source through include_names and only adds a windows.h preamble case.
- [reuses] crates/xtask/src/abi/tests.rs:1669 - checked_row_headers_reach_the_macro_scan_and_c_assertions_in_order	fn	57662..59810 | Replaces two `contains` checks with exact order via the new c_directives over checked_inventory/row_files/read_row_declarations/prove_declarations.
- [reuses] crates/xtask/src/abi/tests.rs:1739 - checked_row_headers_reach_the_native_musl_absence_probe_in_order	fn	59812..61244 | Same strengthening: exact c_directives equality around the existing prove_withheld, replacing a `contains` check.
- [departure] crates/xtask/src/fuzz/manifest.rs:420 - check	fn	16253..17919 | Only propagates check_sites's new Result with `?` (the site reader now reads the ADR itself); fuzz_deny/grants/cargo_env/require check are other rule pipelines.
- [reuses] crates/xtask/src/fuzz/manifest.rs:553 - check_sites	fn	20649..24342 | Reads the copy through the shared os::read_inventory and filters with the new Row::implemented instead of its own inline status scan and site_list path.
- [reuses] crates/xtask/src/fuzz/manifest/self_test.rs:27 - OS_ADR	const	1056..1103 | Aliases the existing os::inventory::ADR path constant.
- [extends] crates/xtask/src/fuzz/manifest/self_test.rs:44 - PLANTED_SITES	const	1794..3818 | Rewrites rows 1-3 to the ADR's full clauses, statuses and code so the new shared inventory reader accepts the planted copy, and adds the wholly approved fixture-staged row 4 paired with PLANTED_OS_ADR so a staged-header mirror can be planted on both inputs.
- [new] crates/xtask/src/fuzz/manifest/self_test.rs:69 - PLANTED_OS_ADR	const	3820..4639 | The planted ADR table pairing PLANTED_SITES, Linux ABI headers column included; nothing above the floor matched.
- [reuses] crates/xtask/src/fuzz/manifest/self_test.rs:84 - plant	fn	4997..5831 | Writes every planted file through the shared fixture write_file, adding the SITES/OS_ADR pair; the sibling plant fns plant other trees.
- [departure] crates/xtask/src/fuzz/manifest/self_test.rs:846 - run_cases	fn	30869..33812 | Keeps the judge/report/case-loop shape the deps run_in family also uses (score 100) but must drive the fuzz-manifest rules and the two new staged-header census cases, which those siblings do not carry.
- [reuses] crates/xtask/src/fuzz/manifest/self_test.rs:918 - stage_headers	fn	33814..34168 | Stages the mirror through the existing edit planter on both the ADR and the sites copy; the 40 matches are name-only.
- [new] crates/xtask/src/os.rs:1354 - read_inventory	fn	50860..51709 | deps.rs:1106 read_manifest and fuzz.rs:630 read_registry read their own tables; this stays the one reader for the sites.json+ADR pair, delegating to inventory::parse and inventory::problems.
- [new] crates/xtask/src/os.rs:1363 read_inventory violations	closure	51285..51378 | The closure only maps decoded problems into Violation::Inventory; nothing above the floor matched.
- [reuses] crates/xtask/src/os/contract/tests.rs:37 - every_row_of_the_adr_reads	fn	1149..1560 | Now also drives Table::extended_with_staged_headers through the same complete_rows/read_clauses loop; the 41-53 candidates are other readers.
- [extends] crates/xtask/src/os/inventory.rs:182 - Row	struct	7155..7651 | Extends Row with approved_headers, the staged Linux-header mirror of a wholly approved row; parse_row_fields writes it and header_problems/row_problems read it.
- [new] crates/xtask/src/os/inventory.rs:196 impl(Row) implemented	fn	7711..7859 | implemented_on answers per target and the 72 candidate is a consumer test; the any()-over-statuses predicate had no existing form.
- [reuses] crates/xtask/src/os/inventory.rs:228 - parse	fn	8486..9515 | Routes through the existing json::parse and the new members::problems before parse_row and the shared Identities; config's syntax.rs:183 parse reads another document format.
- [new] crates/xtask/src/os/inventory.rs:260 - Identities	struct	9517..9615 | Two BTreeSets memoising duplicate identities for parse and adr_rows; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory.rs:266 impl(Identities) problems	fn	9639..9994 | The sibling problems collectors (os/scan tests 42, binding 40, gaps 40, members 40) scan their own tables; this only yields duplicate row-number/site-id findings.
- [reuses] crates/xtask/src/os/inventory.rs:295 - parse_row	fn	10625..11635 | Delegates the field reads to parse_row_fields and the code to parse_code, keeping only the wholly-approved refusal; nothing above the floor matched.
- [reuses] crates/xtask/src/os/inventory.rs:321 - parse_row_fields	fn	11637..12882 | Reads the five columns through the file's existing text helper, reads status directly, and reads approved_headers through the new header_array; cell package, metadata declared and workflows destination parse other manifests.
- [new] crates/xtask/src/os/inventory.rs:357 - header_array	fn	12884..13256 | The file's array (old 288) returns &[Value] from a parent object; this maps one value to owned strings with per-item refusals, which array cannot express.
- [reuses] crates/xtask/src/os/inventory.rs:370 - parse_code	fn	13258..15517 | Reads code.headers through the shared header_array, replacing its own removed strings closure; parse_extern_blocks/parse_stand_in remain separate decoders.
- [reuses] crates/xtask/src/os/inventory.rs:655 - adr_rows	fn	23768..27660 | Adds duplicate row-number and site-id refusal through the shared Identities (also used by parse), not local sets; complete_rows/release_entry/sizes/registry parse read other tables.
- [departure] crates/xtask/src/os/inventory.rs:981 - table_problems	fn	34875..36637 | Pairs table rows by index with an Option row (identity drift must be reported, not skipped or zipped past) and compares mirrors only on same_row; the 40-45 candidates are other rule scans.
- [reuses] crates/xtask/src/os/inventory.rs:1027 - header_problems	fn	36639..38169 | Checks both the staged and implemented mirrors through the existing validate_headers and Contract::declares_on_linux; members problems, check_sites and wipe judge scan other tables.
- [reuses] crates/xtask/src/os/inventory.rs:1137 - row_problems	fn	40650..43351 | Holds the new approved_headers rules beside the old ones, all through the existing validate_headers; abi prove_row and contract_problems cover other rules.
- [new] crates/xtask/src/os/inventory/fixtures.rs:14 - SHARED_ADR	const	366..454 | include_str of the shared ADR fixture consumed only by this module; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:15 - SHARED_COPY	const	455..549 | include_str of the shared copy fixture; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:16 - HEADERS	const	550..592 | Compared abi/self_test.rs:63 HEADERS (40, same name; a five-header Linux list), not this two-entry ["a.h", "b.h"] array.
- [new] crates/xtask/src/os/inventory/fixtures.rs:17 - HEADER_CELL	const	593..634 | The ADR cell spelling of that array; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:18 - STAGED	const	635..702 | The staged approved_headers JSON member; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:20 - CODE	const	703..1087 | The implemented code JSON member; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:29 - LINUX	const	1088..1266 | The other LINUX constants hold other sets (os/tests.rs:15 one triple, os/self_test.rs:87 two gnu triples, binding/resolve tests one, fdpass's Rules), not this four-linux-triple domain.
- [new] crates/xtask/src/os/inventory/fixtures.rs:35 - MAC	const	1267..1326 | binding/tests MACOS and clauses DARWIN hold the same triple as per-file constants; matching that per-file neighbour convention is why a local const is kept.
- [new] crates/xtask/src/os/inventory/fixtures.rs:36 - ID	const	1327..1379 | The fixture's site id; the gate test's ID is another value.
- [new] crates/xtask/src/os/inventory/fixtures.rs:37 - ROW	const	1380..1426 | The ADR row label used in diagnostics; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:40 - Pair	struct	1428..1528 | The xdr Pair structs pair test values; this Pair holds an adr/copy fixture pair driving the reader.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:47 impl(Pair) write	fn	1622..1844 | Writes both inputs through the existing fixture::write_file at the exact paths the production reader reads; Fixture::write builds a whole manifest.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:52 impl(Pair) read	fn	1850..2071 | Writes then calls the production os::read_inventory, the reader under test.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:60 impl(Pair) copy_edit	fn	2077..2287 | Plants through the shared self_test::plant with the stale-plant refusal.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:67 impl(Pair) both_edit	fn	2293..2512 | Builds on Pair::copy_edit and the same plant for the mirrored edit.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:75 - shared	fn	2578..3525 | Assembles every variant from the shared fixtures through self_test::plant; the other `shared` fns are unrelated namesakes.
- [new] crates/xtask/src/os/inventory/fixtures.rs:106 - Case	struct	3527..3653 | The other Case structs (xdr reject, bans, canary, deps, fuzz) carry their own test fields; this one pairs a Pair with expected findings.
- [new] crates/xtask/src/os/inventory/fixtures.rs:113 impl(Case) new	fn	3671..3942 | The compared constructors (InitReply 76, StorePath 70, Step 70, ReplyTo, JournaldEncoder) build production types; this moves three fixture fields.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:126 impl(Case) check	fn	4029..4443 | Drives the production reader via Pair::read and compares through the existing finding_lines; cargo_env/space/sim checks are other rules.
- [new] crates/xtask/src/os/inventory/fixtures.rs:136 - mismatch	fn	4447..4645 | Formats the one expected header-mismatch diagnostic; the 40 candidates are other helpers.
- [departure] crates/xtask/src/os/inventory/fixtures.rs:142 - header_cases	fn	4647..8007 | Shares the Case::new/copy_edit loop shape with representation_cases (100) and the sibling lists, but each list plants a different field and expects different diagnostics, which no existing builder takes as parameters.
- [departure] crates/xtask/src/os/inventory/fixtures.rs:243 - representation_cases	fn	8009..11258 | header_cases' twin at 100: same shape, but the planted field is the code representation and the expected refusals differ accordingly.
- [new] crates/xtask/src/os/inventory/fixtures.rs:340 - name_cases	fn	11260..13248 | The compared lists (malformed_adr 70, member 66, status 66) plant other fields; none builds the ADR-and-copy name cases.
- [new] crates/xtask/src/os/inventory/fixtures.rs:402 - member_cases	fn	13250..16516 | Compared name_cases (66), status_cases (65) and malformed_adr_cases (62): they plant bad header names, status cells and malformed ADR rows; this one plants duplicate sites.json members at rows/id/status/code with equal, unequal and escaped-key variants.
- [new] crates/xtask/src/os/inventory/fixtures.rs:502 - placement_cases	fn	16518..18718 | table_cases and eligibility_cases drive clause cells; this one plants reserved members in unread places and substitute spellings.
- [departure] crates/xtask/src/os/inventory/fixtures.rs:560 - malformed_adr_cases	fn	18720..21030 | Same case-list shape as status_cases (96), but every case stacks the malformed ADR row onto a different staged field, which no shared builder expresses.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:561 malformed_adr_cases bad	closure	18812..19085 | The closure plants the malformed final ADR row through the shared self_test::plant.
- [new] crates/xtask/src/os/inventory/fixtures.rs:624 - table_cases	fn	21032..23935 | eligibility (74) and placement (70) cases drive other rules; this one pins table-text drift and clause grammar on both inputs.
- [departure] crates/xtask/src/os/inventory/fixtures.rs:695 - status_cases	fn	23937..26827 | malformed_adr_cases' twin at 96: same shape, but each case edits a status cell and expects status-specific diagnostics.
- [new] crates/xtask/src/os/inventory/fixtures.rs:750 - eligibility_cases	fn	26829..28595 | table_cases (74) and placement_cases (68) drive other cells; this one restricts declarations to macOS and expects the eligibility refusal.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:800 - cases	fn	28673..30466 | Composes shared() and every sibling builder (header_cases through eligibility_cases, live_cases, duplicate_identity) into the one list.
- [new] crates/xtask/src/os/inventory/fixtures.rs:849 - duplicate_identity	fn	30468..31134 | String surgery duplicating the fixture row in both inputs; no candidate scored at or above the floor.
- [new] crates/xtask/src/os/inventory/fixtures.rs:866 - live_row	fn	31205..32380 | Compared add_row (60, edits the planted registry), adr_row_cells (56, parses the live ADR row into columns by id), and core_limits/edit/run (40); none returns the raw ADR row line plus its sites.json copy as a Pair.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:893 - staged_fdpass	fn	32462..32931 | Trims live row 14 to its statuses and stages sys/socket.h+sys/uio.h on the shared live_row.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:906 - live_cases	fn	32933..35165 | Builds its five cases on live_row and staged_fdpass; cases() at 800 is the composer that calls this, not the other way round.
- [new] crates/xtask/src/os/inventory/fixtures.rs:952 - DARWIN_NODUMP	const	35167..35283 | include_str of the macOS-only row 11 source fixture; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures.rs:954 - DARWIN_NODUMP_ABI	const	35284..35408 | include_str of its abi declarations fixture; nothing above the floor matched.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:958 - darwin_nodump	fn	35486..36509 | Derives the macOS-only row 11 pair from live_row and plants the status switch through self_test::plant.
- [new] crates/xtask/src/os/inventory/fixtures/snapshot.rs:14 - ADR_BLOB	const	448..514 | Pinned blob id of the shared ADR fixture; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures/snapshot.rs:15 - STAGED_BLOB	const	515..584 | Pinned blob id of the staged copy; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/fixtures/snapshot.rs:16 - IMPLEMENTED_BLOB	const	585..659 | Pinned blob id of the implemented copy; nothing above the floor matched.
- [reuses] crates/xtask/src/os/inventory/fixtures/snapshot.rs:18 - pin	fn	661..1274 | Checks the written bytes through the existing repository::git_text hash-object reader; the cell pin helpers pin cargo state instead.
- [reuses] crates/xtask/src/os/inventory/fixtures/snapshot.rs:36 - accepted_row	fn	1276..1674 | Accepts through Pair::read and adr_rows and compares finding_lines; nothing above the floor matched.
- [reuses] crates/xtask/src/os/inventory/fixtures/snapshot.rs:47 - compare	fn	1676..2399 | Takes the five headings from contract::COLUMNS through Column::heading, the mapping the inventory table heading already uses (inventory.rs:832); then compares each accepted and candidate cell and the ordered headers.
- [reuses] crates/xtask/src/os/inventory/fixtures/snapshot.rs:72 - cases	fn	2480..5976 | Drives shared/accepted_row/pin/copy_edit/both_edit/duplicate_identity for the CLI report; fixtures.rs cases (80) is the sibling list, not called here.
- [new] crates/xtask/src/os/inventory/members.rs:11 - Position	enum	230..360 | The position grammar of decoded sites.json members; nothing above the floor matched.
- [new] crates/xtask/src/os/inventory/members.rs:22 impl(Position) member	fn	382..693 | workflows yaml Place::child (57) and the test member lookups walk other grammars; this decodes sites.json positions.
- [new] crates/xtask/src/os/inventory/members.rs:32 impl(Position) requires_unique	fn	699..865 | Only its sibling Position::allows scores (56) and it answers the opposite question; FieldKind::allows is the events grammar.
- [new] crates/xtask/src/os/inventory/members.rs:37 impl(Position) allows	fn	871..1271 | The 56 candidate is its own sibling requires_unique and FieldKind::allows is another grammar; no existing table names these members.
- [new] crates/xtask/src/os/inventory/members.rs:49 - problems	fn	1354..1507 | The sibling problems collectors (gaps 56, binding role_problems 47) scan their own tables; this is only the entry point delegating to the new walk.
- [new] crates/xtask/src/os/inventory/members.rs:55 - walk	fn	1509..2639 | census/deps/canonical walk token or source trees; this walks json::Value members collecting placement and uniqueness findings.
- [new] crates/xtask/src/os/inventory/members.rs:86 - member_path	fn	2641..3079 | rust_source join (89), resolve within (80) and items nested (70) build `::`-separated Rust paths; a sites.json path needs `.` joins and `["key"]` quoting for non-identifiers, so none fits.
- [reuses] crates/xtask/src/os/inventory/tests.rs:36 - approved_linux_row_accepts_its_staged_headers	fn	985..2518 | Stages row 23 from the rtnetlink-staged fixture through replace_once/with_adr_headers and drives parse/complete_rows/problems; linux_abi_headers (49) pins the live row instead.
- [reuses] crates/xtask/src/os/inventory/tests.rs:72 - checked_inventory_accepts_and_refuses_each_header_mirror_case	fn	2520..2905 | Runs every fixtures::cases entry through Case::check, i.e. the production reader; the 44-60 candidates are single tests or path idioms.
- [reuses] crates/xtask/src/os/inventory/tests.rs:82 - accepted_snapshot_rejects_coordinated_header_and_identity_drift	fn	2907..3196 | Drives fixtures::snapshot::cases and pins the case count; the 44 candidate is a text-shape match.
- [reuses] crates/xtask/src/os/inventory/tests.rs:90 - both_readers_refuse_mirrored_duplicate_identities	fn	3198..4173 | Builds the duplicated pair through fixtures::shared/duplicate_identity and checks adr_rows and adr_row_cells both refuse it; the copy path is the fixtures::cases mirrored duplicate-identity case via Pair::read.
- [reuses] crates/xtask/src/os/inventory/tests.rs:165 impl(Table) extended	fn	5623..5725 | Now delegates to the shared extended_copy instead of carrying its own row splice; the 40 candidates are other builders.
- [reuses] crates/xtask/src/os/inventory/tests.rs:170 impl(Table) extended_with_staged_headers	fn	5731..5852 | Delegates to extended_copy(true) rather than repeating the splice.
- [reuses] crates/xtask/src/os/inventory/tests.rs:175 impl(Table) extended_copy	fn	5858..7553 | Merges the old inline splice with the staged-header branch through the existing append_row/replace_once/with_adr_headers; the 40 candidates drive other tables.
- [reuses] crates/xtask/src/os/inventory/tests.rs:259 - adr_rows_match_expected_identities_and_copy	fn	8742..9489 | Adds Table::extended_with_staged_headers to the compared tables; the loop and the contract test twin (53) are unchanged readers.
- [departure] crates/xtask/src/os/inventory/tests.rs:362 - complete_rows_rejects_mirrored_reorder	fn	12112..13177 | Split from the removed reorder-and-duplicate loop into a reorder-only test; the duplicate half now lives in both_readers_refuse_mirrored_duplicate_identities, so the loop parameter is gone.
- [departure] crates/xtask/src/os/inventory/tests.rs:1238 - parse_reads_a_row_s_c_expressions_and_refuses_any_outside_their_alphabet	fn	40115..41862 | Only joins parse's refusal list (`.join("\\n")`) now parse returns every row's problems; the with/clock closures are unchanged from the old test.
- [departure] crates/xtask/src/os/inventory/tests.rs:1294 - parse_reads_a_row_s_feature_macros_and_refuses_any_but_gnu_source	fn	41864..42805 | Same one-line adaptation to parse's Vec<String> refusals; the sibling parse_reads tests (69/63) keep their own fields.
- [departure] crates/xtask/src/os/inventory/tests.rs:1323 - parse_reads_a_row_s_qualified_constants_and_refuses_any_it_does_not_record	fn	42807..44276 | Same adaptation at both refusal sites; nothing else in the body changed.
- [departure] crates/xtask/src/os/inventory/tests.rs:1451 - assert_caught	fn	47228..47720 | Takes parse's refusal list directly (`Err(found) => found`) instead of wrapping one String; the binding-test 40s are name-only.
- [departure] crates/xtask/src/os/inventory/tests.rs:1551 - both_header_lists_are_validated_independently	fn	50484..52095 | Only swaps the expected combined order to ADR-then-mirror, matching problems()'s new diagnostic order; the 40 candidates are unrelated checks.
- [reuses] crates/xtask/src/os/inventory/tests.rs:1587 - none_omits_the_staged_mirror_and_keeps_an_implemented_empty_array	fn	52097..53889 | Replaces the removed TODO(#402) empty-mirror test, driving the same parse/problems/with_adr_headers for both the staged and implemented mirrors.
- [reuses] crates/xtask/src/os/self_test.rs:523 - run	fn	18787..22969 | Delegates the inventory, snapshot and transition cases to the new inventory_cases; the 80-score run drivers are other checks' entry points.
- [reuses] crates/xtask/src/os/self_test.rs:640 - inventory_cases	fn	23045..24451 | Composes fixtures::cases, fixtures::snapshot::cases and mirrors::cases under one pass/caught report.
- [reuses] crates/xtask/src/os/self_test.rs:1488 - plant	fn	54886..55243 | Body unchanged, only visibility widened to pub(super) so inventory::fixtures can call it; candidates at 40-66 are other plant/failure helpers.
- [departure] crates/xtask/src/os/self_test/clauses.rs:574 - compare_row23	fn	21485..22832 | Adds only `approved_headers: None` to the Row literal, required by Row's new field; the 40 candidates are this file's other fixtures.
- [departure] crates/xtask/src/os/self_test/clauses.rs:1228 - role_fixture	fn	43396..44479 | Adds only `approved_headers: None` to the Row literal; the 60-score twins reviewed/safe/scalar_fixture get the same one field.
- [departure] crates/xtask/src/os/self_test/clauses.rs:1531 - reviewed_fixture	fn	54009..55680 | Adds only `approved_headers: None` to the Row literal, required by Row's new field.
- [departure] crates/xtask/src/os/self_test/clauses.rs:1838 - safe_fixture	fn	64962..66081 | Adds only `approved_headers: None` to the Row literal, required by Row's new field.
- [departure] crates/xtask/src/os/self_test/clauses.rs:1840 safe_fixture row	closure	65109..65642 | Adds only `approved_headers: None` inside the per-module row closure, required by Row's new field.
- [departure] crates/xtask/src/os/self_test/clauses.rs:2056 - scalar_fixture	fn	72934..74783 | Adds only `approved_headers: None` to the Row literal, required by Row's new field.
- [departure] crates/xtask/src/os/self_test/forms.rs:835 - positive	fn	30934..32701 | Adds only `approved_headers: None` to the Row literal; the 40 candidates are other fixtures.
- [new] crates/xtask/src/os/self_test/mirrors.rs:20 - SHARED	const	592..679 | include_str of the shared fixture source; nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/mirrors.rs:21 - SHARED_PATH	const	680..730 | The fixture source's path; nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/mirrors.rs:22 - NODUMP_PATH	const	731..778 | The row 11 source path; nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/mirrors.rs:23 - NODUMP_ABI_PATH	const	779..834 | The row 11 abi path; nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/mirrors.rs:24 - SHARED_ON_APPROVED	const	835..1038 | The one expected approved-side diagnostic; nothing above the floor matched.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:26 - checked	fn	1040..1222 | Reads each pair through Pair::read (the production reader) and reports via Error::self_test_findings; peer/binding/repository/tree checked read other tables.
- [departure] crates/xtask/src/os/self_test/mirrors.rs:31 - scan	fn	1224..1439 | Wraps the same production CrateFile::read as os/tests.rs:100 file but returns the self-test error instead of unwrapping, which the CLI report path requires.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:36 - hold	fn	1441..1668 | Compares through the existing finding_lines and Error::self_test_findings; the paired_write/allowlist cases inline their own expectations.
- [new] crates/xtask/src/os/self_test/mirrors.rs:44 - compiled	fn	1670..2085 | os/tests.rs:104 compiled builds a linux/windows map from path strings; this derives each target's file set from row membership over LINUX+MAC.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:61 - transition	fn	2167..3913 | Each step drives the production compare over shared()'s pair via checked/scan/hold/compiled.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:120 - approved_side	fn	3915..4323 | Same production compare over the approved side of a partial implementation.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:131 - nodump_linux	fn	4325..5077 | Selects row 11's files with the production os::in_module and drives compare against the live per-target selections.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:154 - nodump_mac	fn	5079..5460 | Scans the two fixture files and drives compare/compiled through hold.
- [new] crates/xtask/src/os/self_test/mirrors.rs:172 - site_name	fn	5462..5578 | Formats the row 11 diagnostic prefix; the 40 candidates are other helpers.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:176 - nodump_switches	fn	5580..7456 | Builds both row 11 pairs from live_row/darwin_nodump and switches through nodump_linux/nodump_mac/nodump_faults.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:222 - nodump_faults	fn	7458..11057 | Plants every fault through self_test::plant and reuses nodump_mac/scan/hold/compare.
- [reuses] crates/xtask/src/os/self_test/mirrors.rs:315 - cases	fn	11142..12754 | Runs the twelve transition steps, two approved_side cases and nodump_switches, all on the shared fixtures.
- [reuses] crates/xtask/src/os/self_test/mirrors/tests.rs:12 - mirror_transitions_match_exactly_the_sources_on_each_target	fn	246..1163 | Drives mirrors::cases over the live crate via read_crate; rtnetlink root (60) is only the same repo-path idiom.
- [departure] crates/xtask/src/os/tests.rs:26 - row	fn	818..1287 | Adds only `approved_headers: None` to the Row literal, required by Row's new field; triple/registry/require rows are other table types.

Written by codex:gpt-6.2-sol for the maintainer.
