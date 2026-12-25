<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The network monitor's socket: ADR 0005, row 23, and ADR 0014

Class S. The change covers the amended row 23 of [ADR 0005](../adr/0005-ironafs-os.md), [ADR 0014](../adr/0014-route-netlink-validator-fuzz-targets.md) and the texts that rest on them (#97). It holds no driver code. It changes `crates/ironafs-os/sites.json`, ADRs 0005, 0008 and 0014, the ADR index, `docs/specs/network-generation.md`, and under `crates/xtask/src/os/` the files `contract/tests.rs`, `inventory/fixtures.rs`, `inventory/tests.rs`, `self_test/clauses.rs` and `tests/rtnetlink.rs`.

`codex:gpt-6.3-astra` and `claude-code:claude-opus-5-6` wrote the change and this record. The reviewers are `gemini:gemini-4-neon-high` and `glm:glm-5.3` (max), both uncalibrated on IronAFS. Neither ran tests or reported quota.

| Round | Commit | Seat | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `661c7d8f` | Gemini | FAIL 0/5/3 |
| 1 | `661c7d8f` | GLM | FAIL 0/2/1 |
| 2 | `1e3a03f0` | Gemini | FAIL 0/2/3 |
| 2 | `1e3a03f0` | GLM | PASS 0/0/1 |
| 3 | `b6795d90` | Gemini | FAIL 0/3/2 |
| 4, whole read and security | `4c9b0396` | GLM | PASS 0/0/3 |
| 4, the same | `4c9b0396` | Gemini | FAIL 0/3/4 |

## Findings

"Pre-existing" means present in the proposal before fix round 1. Numbers follow each seat's report. Dispositions describe the proposal.

| Round | Seat | No. | Finding | Severity | Kind | Origin | Disposition |
|---|---|---|---|---|---|---|---|
| 1 | Gemini | 1 | Size errors could precede sender validation | Major | Correctness | Pre-existing | Accepted. Check address length, family and port before truncation or count. Ignore other senders regardless of size, subject to the pending error rule. |
| 1 | Gemini | 2 | Nothing prevented premature monitor startup | Major | Missing mechanism | Pre-existing | Accepted. Fix round 1 added a rule to `check-deps` (`deps.rs`, `deps/tests.rs` and `deps/self_test.rs` of `xtask`). Fix round 2 took it out again and wrote the start rule in network generation 5.8, point 8, which reviewers enforce. |
| 1 | Gemini | 3 | Preliminary Ubuntu results counted as final | Major | Contract | Pre-existing | Accepted. Repeat all five measurements on the merged code on all four hosted kernels. The earlier run missed a full buffer and lost 288 confirmations. |
| 1 | Gemini | 4 | Sweep described obsolete test failures | Major | Consistency between parts | Pre-existing | Accepted. ADR 0005 lists all five changed files and the cases they preserve. |
| 1 | Gemini | 5 | Owner note understated remaining work and costs | Major | Consistency between parts | Pre-existing | Accepted. Added the full test matrix, startup limit, failure costs, build requirement, fixtures and outstanding test work. |
| 1 | Gemini | 6 | Local senders and a pending socket error | Minor | Correctness | Pre-existing | Accepted in part. Record the one-kernel result and availability risk. Keep the first receive decisive after `POLLERR`. A different sender then means failure, since the worker cannot defer the flag. |
| 1 | Gemini | 7 | Delivery claims differed by kernel | Minor | Consistency between parts | Pre-existing | Accepted. §13.1 lists observed kinds by kernel and leaves unrecorded next-hop delivery unknown. |
| 1 | Gemini | 8 | Unexplained ADR numbering gap | Minor | Contract | Pre-existing | Accepted. ADR 0014 reserves 0012 and 0013 for open proposals and settles its own number at merge. |
| 1 | GLM | D1 | Disputed IPv4 rule mask | Major | Correctness | Pre-existing | Refuted. E96, read again on 2026-12-25 with its registered hash, gives `RTMGRP_IPV4_RULE` as 0x80 (group 8) and `RTMGRP_IPV6_MROUTE` as 0x200. GLM upheld the refutation in round 2. |
| 1 | GLM | D2 | Sweep conflated fixture updates with future site tests | Major | Consistency between parts | Pre-existing | Accepted. The five fixture and test edits are listed. The site's own tests and seeds accompany implementation. |
| 1 | GLM | D3 | Owner note omitted test files and outstanding review | Minor | Consistency between parts | Pre-existing | Accepted. Named the five files and distinguished completed reviews from pending Class S review. |
| 2 | Gemini | 1 | Blanket driver restriction conflicted with ADR 0004 C4 | Major | Contract | Fix round 1 | Accepted. Removed the restriction. Other uses of the driver remain available under C4. |
| 2 | Gemini | 2 | Owner note used question codes and left costs unclear | Major | Other | Fix round 1 | Accepted where applicable. Explained each measurement, local sender evidence, refused grants and older builds. Removing the broad restriction eliminates its costs. |
| 2 | Gemini | 3 | Program classification missed the SMB service and other binaries | Minor | Missing mechanism | Fix round 1 | Accepted. Removed the classification-based rule. Point 8 of 5.8 names no list of programs. |
| 2 | Gemini | 4 | Missing optional, renamed, CLI and allowed-use test cases | Minor | Missing mechanism | Fix round 1 | Accepted. Removed the rule and its tests together. The three files of `xtask` are as at `cf638729` again. |
| 2 | Gemini | 5 | Both ADRs lacked findings and dispositions | Minor | Contract | Fix round 1 | Accepted. ADR 0005's Review section records each seat, verdict, count and disposition. ADR 0014's points to it and to this record. |
| 2 | GLM | 1 | Extra restriction on development declarations absent from C4 | Minor | Consistency between parts | Fix round 1 | Accepted. Removed that restriction. C4 stands unchanged. |
| 3 | Gemini | 1 | A wrapper inside `ironafs-net`, or a program that opens the socket itself, could start the monitor early | Major | Contract | Fix round 2 | Accepted. Only tests inside `ironafs-net` may start it, and no other code may open the socket. The finding also asked for `#[cfg(test)]` on the start. How the driver keeps the start to its tests is left to the driver change. |
| 3 | Gemini | 2 | No actor owned the start rule | Major | Contract | Fix round 2 | Accepted. Contributors keep it, reviewers verify it, CI does not check it. |
| 3 | Gemini | 3 | Owner note claimed too much about local senders and left costs out | Major | Other | Fix rounds 1 and 2 | Accepted. The note names every stop, the cleared caches, the idle cost, the unmeasured senders and that no check enforces the start rule. |
| 3 | Gemini | 4 | The mask refutation cited an unregistered source | Minor | Contract | Fix round 2 | Accepted. It cites E96. |
| 3 | Gemini | 5 | The notes left out commits, files and what the findings were | Minor | Contract | Fix round 2 | Accepted. The commits, the changed files and each finding are in this record. |
| 4 | GLM | 1 | The note named a wake-up channel that is never reopened | Minor | Other | Fix round 3 | Accepted. It is the notification socket. |
| 4 | GLM | 2 | Row 3/1 did not say who had proposed `#[cfg(test)]` | Minor | Other | Fix round 3 | Accepted. |
| 4 | GLM | 3 | The specification still said "not yet reviewed" | Minor | Consistency between parts | Pre-existing | Accepted. It names this record. |
| 4 | Gemini | 1 | The start rule barred the site's own tests, and recorded failures would have met it | Major | Contract | Fix round 3 | Accepted. Those tests are allowed, and the results must be reviewed and meet the questions. |
| 4 | Gemini | 2 | As GLM's finding 1 | Major | Other | Fix round 3 | Accepted. |
| 4 | Gemini | 3 | Two sentences still said that ADR 0014 lists every disposition | Major | Consistency between parts | Fix round 3 | Accepted. Both corrected. |
| 4 | Gemini | 4 | This record did not list the changed files | Minor | Contract | Fix round 3 | Accepted. |
| 4 | Gemini | 5 | The convergence note gave no count per seat | Minor | Contract | Fix round 3 | Accepted. |
| 4 | Gemini | 6 | The owner's note had a dead link and named one open check of three | Minor | Other | Fix round 3 | Accepted. |
| 4 | Gemini | 7 | A local sender can stop the monitor for good, not only while it floods | Minor | Correctness | Pre-existing | Accepted in the specification and the note. |

## Convergence

Confirmed majors per seat: Gemini 5, 2, 3, then 3 in round 4; GLM 1, 0, not run, then 0. No blocker, and no finding of rounds 2 to 4 is about the socket design itself. All findings of round 3, and all but two of round 4, came from earlier fix rounds: from the start rule that replaced the check of fix round 1, the owner's note and this record. The two families read the final design whole, security included, and found no order of events in which stale network state is trusted.

The owner left rounds past the second to the session on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". Fix rounds 3 and 4 ran under those words. They change the start rule, one sentence on local senders, this record and the owner's note.

## Consistency pass

Commit: bbea5f077eadc747819c232e4a273656026939ea

- **Writer:** Gemini, `gemini:gemini-4-neon-high` (uncalibrated on IronAFS for this seat). The same read checked fix round 4: PASS, with two one-line repairs to this record and ADR 0014, both made.
- **Verifier:** GLM, `glm:glm-5.3` at max (uncalibrated on IronAFS for this seat): PASS, no finding. It checked the 14 lines, the comparison by hand and the two repairs that followed fix round 4, on `1ab037f887360853892d1610762a05c27c7b9981`. It ran nothing.
- **Report:** `cargo xtask reuse-report 646baab4b2a1499b1e037d9f1ba3657cbebf5398..bbea5f077eadc747819c232e4a273656026939ea`, floor 40, cap 5.
- **By hand:** row 23 of `crates/ironafs-os/sites.json` against row 23 of ADR 0005 and the approved Linux rows 25, 26 and 29. The values match the ADR, and the row has the same form as its neighbours.

- [reuses] crates/xtask/src/os/contract/tests.rs:125 - pending_names_the_prerequisites_that_refuse_implementation	fn	4010..4647 | Calls fixtures::pending_route (crates/xtask/src/os/inventory/fixtures.rs), adr_rows, Contract::read and contract in contract/tests.rs; compared rtnetlink.rs:root (60), self_test/mirrors/tests.rs:mirror_transitions_match_exactly_the_sources_on_each_target (45), and abi/tests.rs:invalid_inventory_writes_no_abi_or_build_input, wholly_approved_fdpass_supplies_no_selection_or_qualified_probe, darwin_nodump_reports_stale_linux_facts_and_accepts_its_platform_record (40 each; cut=7), which match only on the CARGO_MANIFEST_DIR root path.
- [new] crates/xtask/src/os/inventory/fixtures.rs:1037 - STAGED_ROUTE	const	37167..37238 | Extracts the shared row 23 case label used by both pending_route and live_cases in inventory/fixtures.rs; no candidates at floor=40; compared against the module's case labels in live_cases and eligibility_cases and constants DARWIN_NODUMP and DARWIN_NODUMP_ABI.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:1040 - pending_route	fn	37310..37554 | Calls live_row, Pair::both_edit and STAGED_ROUTE in inventory/fixtures.rs to build the shared row 23 pending fixture used by live_cases, contract/tests.rs and tests/rtnetlink.rs; compared staged_fdpass (40) and darwin_nodump (40), sibling live_row builders for rows 14 and 11 that rewrite code and status fields instead of the targets cell.
- [reuses] crates/xtask/src/os/inventory/fixtures.rs:1048 - live_cases	fn	37556..39666 | Calls pending_route, live_row, staged_fdpass, Pair::copy_edit and Case::new in inventory/fixtures.rs and supplies live-row cases appended by cases; compared cases (106, its caller) and eligibility_cases (60, synthetic fixture-shared eligibility cases).
- [reuses] crates/xtask/src/os/inventory/tests.rs:36 - route_inputs	fn	1062..1933 | Calls inventory_text, adr_text, split_unique, replace_once and with_adr_headers in inventory/tests.rs to deduplicate row 23 header rewriting across four callers; no candidates at floor=40; compared Table::extended_inputs and fixtures::pending_route (which builds a single-row Pair rather than full-table texts).
- [reuses] crates/xtask/src/os/inventory/tests.rs:57 - approved_linux_row_accepts_its_staged_headers	fn	1935..3136 | Calls route_inputs(true), parse, complete_rows and problems in inventory/tests.rs; compared none_omits_the_staged_mirror_and_keeps_an_implemented_empty_array (44, exercises route_inputs(false) and mem-wipe) and binding/tests.rs:a_conforming_row_passes (41, linux-udp6 binding test).
- [reuses] crates/xtask/src/os/inventory/tests.rs:185 impl(Table) extended	fn	6339..6470 | Delegates to Table::extended_inputs with (adr_text(), inventory_text()) in inventory/tests.rs; compared sibling Table::extended_with_staged_headers (56, passes route_inputs(true)) and unrelated zero-argument constructors Builder::new, SyntaxError::file_too_large, Hasher::new and Hasher::default (40 each; cut=26).
- [reuses] crates/xtask/src/os/inventory/tests.rs:190 impl(Table) extended_with_staged_headers	fn	6476..6615 | Delegates to Table::extended_inputs with route_inputs(true) in inventory/tests.rs; compared sibling Table::extended (56, passes live repository texts) and unrelated zero-argument constructors Builder::new, SyntaxError::file_too_large, Hasher::new and Hasher::default (40 each; cut=25).
- [reuses] crates/xtask/src/os/inventory/tests.rs:195 impl(Table) extended_inputs	fn	6621..7930 | Calls append_row and parse in inventory/tests.rs and takes prebuilt (adr, text) inputs instead of duplicating row 23 staging; compared InitReply::new (60), Mint::caller (48), Mint::handle (48), self_test.rs:replace_compiled (48) and caller extended_tables_preserve_rendered_rows_and_lookup_cells (48; cut=4).
- [reuses] crates/xtask/src/os/inventory/tests.rs:1258 - extended_tables_preserve_rendered_rows_and_lookup_cells	fn	41439..42950 | Calls Table::extended_inputs(route_inputs(staged)), complete_rows and Pair::read in inventory/tests.rs; compared adr_rows_match_expected_identities_and_copy (50), Table::extended_inputs (48), lookup_refuses_a_missing_or_empty_table (45), none_omits_the_staged_mirror_and_keeps_an_implemented_empty_array (44) and unproved_spans_cannot_mask_raw_html (40).
- [reuses] crates/xtask/src/os/inventory/tests.rs:2006 - none_omits_the_staged_mirror_and_keeps_an_implemented_empty_array	fn	67622..69419 | Calls route_inputs(false), with_adr_headers and problems in inventory/tests.rs; compared parse_reads_statuses_and_the_code_of_implemented_rows (52), approved_linux_row_accepts_its_staged_headers (44), extended_tables_preserve_rendered_rows_and_lookup_cells (44), abi/tests.rs:linux_random_and_fdpass_preambles_keep_their_checked_c_inputs (43) and a_clause_the_grammar_refuses_is_reported_from_the_adr_row (43; cut=4).
- [reuses] crates/xtask/src/os/self_test/clauses.rs:822 - settled_cells	fn	30227..30633 | Calls adr_cells and super::plant (crates/xtask/src/os/self_test.rs) to enforce a unique substitution of row 23's bind mask with the fixture's two-group union; compared adr_cells (60, its direct input helper).
- [reuses] crates/xtask/src/os/self_test/clauses.rs:835 - compare_row23	fn	30778..32409 | Calls empty_code, record_of and compare in self_test/clauses.rs while adding row 23's 12 newly declared ABI constants to the synthetic Code record; compared other_target, role_fixture, reviewed_fixture, safe_fixture and scalar_fixture (40 each; cut=3), each building a distinct single-feature fixture inventory.
- [reuses] crates/xtask/src/os/tests/rtnetlink.rs:30 - a_pending_group_set_refuses_the_same_source	fn	1082..2018 | Calls pending_route (crates/xtask/src/os/inventory/fixtures.rs), fixture, parse, empty_code, record_of and problems in tests/rtnetlink.rs, replacing the removed the_real_adr_s_pending_group_set_refuses_the_same_source and repository helper; compared the_historical_route_monitor_misses_two_calls (57), inventory/tests.rs:a_clause_the_grammar_refuses_is_reported_from_the_adr_row (53), binding/tests.rs:a_safe_call_use_off_the_list_fails (50), contract/tests.rs:the_settled_group_union_and_bare_alternatives_read (50) and contract/tests.rs:a_clause_nested_too_deep_is_refused (45; cut=19).

## Acceptance

On 2026-12-25 the owner received the note "Decision on the Linux network monitor" and pull request #546 and answered "Accept ADR 0005 row 23 and ADR 0014 (#546)".

## MISSING

- The consistency pass on the join with `main`.
- Hosted CI.

Written by codex:gpt-6.3-astra and claude-code:claude-opus-5-6 for the maintainer.
