<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #343, source predicates

Issue #343, class S. Branch `issue-343`, based on
`2bae52a94a9ce6036bfc2c8917f81239e138d4a2` on `main`. This record covers
the first piece through `5a3cc7cc`, including the ADR amendment accepted
at `08cbf2d9`, the implementation at `ffa1d42c` and its fixes.

## What the change does

The checker proves `clock_private_site` (row 1) and
`wipe_exclusive_slice_and_order` (row 24) from source after the existing
structural and operand binding. It accepts the closed shapes in
[ADR 0005, sheets 1 and 24](../adr/0005-ironafs-os.md)
and refuses unproved shapes. It retires exactly the two source-rule pins.
Ten other pins remain. Evidence, receipt, hook and workflow changes
belong to later pieces.

## Seats and rounds

| Seat | Revision | Agent, served model and effort | Verdict |
|---|---|---|---|
| Design and both design fixes | v1 to v3 | `codex` CLI, `gpt-6.2-sol`, high | authored |
| Design review | v1 | `glm`, `glm-5.3`, high | PASS, two minors to fix before code (uncalibrated on IronAFS) |
| Second design reading | v1 | `deepseek`, `deepseek-flash`, default | five minors (uncalibrated on IronAFS) |
| Design security review | v1 | `gemini`, `gemini-4-neon-high`, high | FAIL, two blockers and nine other findings (uncalibrated on IronAFS) |
| Design fix verification and deferral review | v2 | `glm`, `glm-5.3`, high | PASS, both minors fixed, both deferrals accepted in scope (uncalibrated on IronAFS) |
| Design fix verification | v2 | `deepseek`, `deepseek-flash`, default | five fixes confirmed, one major and three minors raised (uncalibrated on IronAFS) |
| Design security fix verification | v2 | `gemini`, `gemini-4-neon-high`, high | FAIL, one new blocker (uncalibrated on IronAFS) |
| Design fix verification | v3 | `glm`, `glm-5.3`, high | PASS holds, no new findings (uncalibrated on IronAFS) |
| Design follow-up | v3 | `deepseek`, `deepseek-flash`, default | fixes confirmed in substance, with filing and owner decisions pending (uncalibrated on IronAFS) |
| Design security fix verification | v3 | `gemini`, `gemini-4-neon-high`, high | PASS (uncalibrated on IronAFS) |
| ADR proposal and fix | `9ddf1282`, `3c7f6507` | `codex` CLI, `gpt-6.2-sol`, high | authored |
| ADR review | `9ddf1282` | `glm`, `glm-5.3`, high | PASS, two minors (uncalibrated on IronAFS) |
| ADR security review | `9ddf1282` | `gemini`, `gemini-4-neon-high`, high | FAIL, five majors and one minor (uncalibrated on IronAFS) |
| ADR fix verification | `3c7f6507` | `glm`, `glm-5.3`, high | PASS, one fix and one finding retracted (uncalibrated on IronAFS) |
| ADR security fix verification | `3c7f6507` | `gemini`, `gemini-4-neon-high`, high | PASS, zero findings (uncalibrated on IronAFS) |
| Implementation and code fixes | `ffa1d42c`, `b0845f05`, `9e1eba2f`, `5a3cc7cc` | `codex` CLI, `gpt-6.2-sol`, high | authored |
| Code review, round 1 | `2bae52a9..ffa1d42c` | `glm`, `glm-5.4`, high | PASS, three minors (uncalibrated on IronAFS) |
| Code security review, round 1 | `2bae52a9..ffa1d42c` | `gemini`, `gemini-4-neon-high`, high | FAIL, two blockers (uncalibrated on IronAFS) |
| Code fix verification, round 1 | `ffa1d42c..b0845f05` | `glm`, `glm-5.4`, high | PASS, zero findings (uncalibrated on IronAFS) |
| Code security fix verification, round 1 | `ffa1d42c..b0845f05` | `gemini`, `gemini-4-neon-high`, high | PASS, zero findings (uncalibrated on IronAFS) |
| Code fix verification, round 2 | `b0845f05..9e1eba2f` | `glm`, `glm-5.4`, high | PASS, one test-quality minor (uncalibrated on IronAFS) |
| Code security fix verification, round 2 | `b0845f05..9e1eba2f` | `gemini`, `gemini-4-neon-high`, high | PASS, zero findings (uncalibrated on IronAFS) |
| Code follow-up verification | `9e1eba2f..5a3cc7cc` | `glm`, `glm-5.4`, high | PASS, minor fixed (uncalibrated on IronAFS) |
| Consistency verdict writer | `08cbf2d9..ffa1d42c`, `08cbf2d9..b0845f05`, `08cbf2d9..5a3cc7cc` | `glm`, `glm-5.3`, high | 60, 65 and 66 added or changed definitions, respectively (uncalibrated on IronAFS) |
| Consistency verifier | same three ranges | `deepseek`, `deepseek-flash`, default | NOT VERIFIED, 15 findings; NOT VERIFIED, five findings; VERIFIED, zero findings (uncalibrated on IronAFS) |

Quota headroom was not reported for any dispatch. The controller
independently executed both code security findings and their replays.

## Pre-code design

The design reviews pinned `803642188937ced9ca378f992b1b27b4d22e6da0`.
Two fix rounds led from v1 (SHA-256 prefix `e990cfdba411c922`) through
v2 (`7e3218356f168985`) to the frozen v3 (`970e7574`). The following
findings cover the full design. Their dispositions here concern design
changes, with implementation evidence below limited to the first piece.

### Findings on v1

| Finding | Origin and kind | Disposition and verification |
|---|---|---|
| S1, blocker. Receipt provenance lacked producer-slot authorization, isolated execution and closed workflow policy. | origin: pre-existing. kind: missing mechanism. | Defined the slots, permitted cases and workflow constraints. Qualification of immutable artifact IDs, isolation and structured runner output is deferred to the draft specification item that blocks strict CI receipt activation. |
| S2, blocker. Source-only rows 1 and 24 would have no receipt requirement after pin retirement. | origin: pre-existing. kind: contract. | Clarified two independent gates. The source predicates alone retire these two pins. ADR platform and shipping requirements still govern execution, including where native runners are unavailable. |
| S3, major. Missing musl toolchains could silently reduce strict coverage, and an ordinary local aggregate could not supply all native receipts. | origin: pre-existing. kind: correctness. | Required all seven implemented targets in strict CI, including both musl targets. Defined a local source preflight. |
| S4, major. The proposed digests omitted governing ADR text, ABI inventory fields, Cargo inputs and Miri stand-ins. | origin: pre-existing. kind: correctness. | Added the shared rules, explicit sheet and cross-sheet inputs, inventory, manifests, configuration and stand-ins. Bound issuance to admitted inputs. |
| S5, major. Removing the last gap pin could silently admit unsupported operand clauses. | origin: pre-existing. kind: correctness. | Put the unsupported-operand refusal in the comparison itself and retained the `non_null()` plant. |
| S6, major. Errno capture, field forwarding, helper confinement and the shared `nanos` conversion were insufficiently specified. | origin: pre-existing. kind: correctness. | Required immediate error capture on every nonzero status, exact field order and forwarding, direct verification of `nanos`, and a target-wide helper-use census. |
| S7, major. Production caller discovery for row 20 could omit binaries and transitive workspace code or miss a sender that bypasses authentication. | origin: pre-existing. kind: missing mechanism. | Deferred compiler-backed or closed caller analysis and IPC confinement to a draft specification item that blocks production row 20. The synthetic caller-boundary case remains in the design. |
| S8, major. The JSON reader alone allowed duplicate decoded keys and did not establish closed records or input bounds. | origin: pre-existing. kind: correctness. | Required bounded decoding, duplicate and unknown member refusal, and unmatched-record refusal in both inputs, with plants. |
| S9, major. A claimed review round was unbound to the evidence it purported to review. | origin: pre-existing. kind: correctness. | Required a passing independent review round covering the exact input digests and, where applicable, the operand. |
| S10, minor. The fdpass handoff and later reviewed reads were under-specified. | origin: pre-existing. kind: correctness. | Required resolved `RULES` and the actual receive-output chain. Matching rules for future reviewed reads remain a design specification item before those rows can be implemented. |
| S11, minor. The ABI producer could compile through a different Rust toolchain or wrapper. | origin: pre-existing. kind: consistency between parts. | Specified the same pinned Rust compiler and cleared wrappers as `check-os`. |
| G1, minor. “the pre-push hook migration is unspecified” in the first design review. | origin: pre-existing. kind: contract. | Specified the new command, compatibility through the local default and explicit refresh of installed managed hooks. GLM confirmed the fix. |
| G2, minor. “the execution-case catalog is not mechanically tied to amended sheet text” in the first design review. | origin: pre-existing. kind: consistency between parts. | Pinned the catalog to the governing ADR spans and specified a stale-catalog plant. GLM confirmed the fix. |
| D1, minor. Headerless evidence and fixture paths lacked REUSE annotations. | origin: pre-existing. kind: consistency between parts. | Named the exact paths and the `REUSE.toml` edit. DeepSeek confirmed the fix. |
| D2, minor. The per-sheet digest omitted the rules common to every sheet. | origin: pre-existing. kind: correctness. | Included those rules in every applicable digest. DeepSeek confirmed the fix. |
| D3, minor. The proposed extension called the wipe reader an object-format reader. | origin: pre-existing. kind: other. | Corrected it to Rust assembly text shards, target lists and store patterns. DeepSeek confirmed the fix. |
| D4, minor. The design omitted the workflow policy pins and the hook and dispatch edits from the change scope. | origin: pre-existing. kind: consistency between parts. | Named those files and updates. DeepSeek confirmed the fix. |
| D5, minor. “Admitted spans” misdescribed the shared fdpass file, where row-grammar findings are nonfatal. | origin: pre-existing. kind: contract. | Specified lexer and scan facts with explicit closed handoff shapes. DeepSeek confirmed the fix. |

### Findings on v2

| Finding | Origin and kind | Disposition and verification |
|---|---|---|
| S12, blocker. The proposed strict aggregate would run workspace unit tests and doc-tests alongside downloaded receipts. | origin: introduced by fix round 1. kind: correctness. | The dedicated verifier runs standalone `cargo --locked xtask check-os` with the pinned targets and both musl stdlibs. It runs zero workspace unit tests or doc-tests. The aggregate stays receipt-free. Gemini and GLM verified the correction. |
| A1, major. The receipt trust mechanism was deferred without a named specification issue or a blocker link. | origin: introduced by fix round 1. kind: contract. | V3 specified Linux collection and transport. It drafted “Qualify CI producer isolation and same-run receipt transport for strict `check-os`” as the production receipt blocker and a separate production Windows caller-discovery blocker for row 20. DeepSeek found the substance fixed and filing and linkage pending. |
| A2, minor. The cross-sheet catalog missed `24→12` and `24→18`. | origin: introduced by fix round 1. kind: consistency between parts. | Added both after checking all ten implemented sheets. DeepSeek verified the additions. |
| A3, minor. `bans::cargo_env` is private and the design omitted the visibility change. | origin: introduced by fix round 1. kind: consistency between parts. | Specified the visibility change and added `crates/xtask/src/bans.rs` to the proposed scope. DeepSeek verified the proposed fix. |
| A4, minor. The local aggregate alone would not exercise the issue's evidence acceptance check. | origin: introduced by fix round 1. kind: contract. | Drafted an amendment to #343 acceptance item 4 requiring the local aggregate and standalone strict CI check. DeepSeek verified the wording in substance. Owner acceptance of this issue amendment was pending. |

The v3 pass converged for the source piece. The production receipt and
row 20 specification items were still drafts. The deferral review
confirmed that the source and synthetic-fixture pieces do not depend
on either decision. Strict receipts and production row 20 remain gated
on their respective decisions.

## ADR amendment

The [ADR 0005 Review entry](../adr/0005-ironafs-os.md#review) records the
point 7.2 amendment to sheets 1 and 24. The proposal was `9ddf1282`.
Both seats verified `3c7f6507` after one fix round. The owner accepted
that text on 2026-12-15, recorded in `08cbf2d9`.

| Finding | Origin and kind | Disposition and verification |
|---|---|---|
| GLM f1, minor. “the three new proposed-amendment records omit the proposal date.” | origin: pre-existing. kind: other. | Fixed in `3c7f6507`. GLM checked the date in the status line, the Review entry and the ADR index. |
| GLM f2, minor/informational. Alleged that the clock-id sentence differed by one word from the converged text. | origin: pre-existing (alleged). kind: consistency between parts. | Refuted. At `9ddf1282`, ADR 0005:675 already read “Its clock id is selected”. GLM checked the pinned text and retracted the finding as a transcription error. |
| Security S1, major. The paragraph did not explicitly require `nanos` to propagate a failed read as an error. | origin: pre-existing. kind: correctness. | Fixed by requiring failed reads and invalid or overflowing inputs to return errors, with only the checked sum accepted. |
| Security S2, major. The output local was not bound to the ABI-checked type and the raw borrow left room for transformation. | origin: pre-existing. kind: correctness. | Fixed by requiring the ABI `timespec`, both fields initialized to zero, and the direct exclusive raw borrow. |
| Security S3, major. The status test and successful result left room for extra conditions, side effects or result changes. | origin: pre-existing. kind: correctness. | Fixed by closing the entire read body around the exact nonzero status test, immediate errno capture and direct ordered field return. |
| Security S4, major. The helper text did not close actions before pointer formation. | origin: pre-existing. kind: correctness. | Fixed by making pointer formation directly from the reference and the zero volatile write the helper's complete body. |
| Security S5, major. The wipe contract left room for guards, exits and fences outside the required loop and trailing fence. | origin: pre-existing. kind: correctness. | Fixed by making the exclusive-slice loop and one trailing `SeqCst` fence the complete wrapper body, including for empty slices. |
| Security S6, minor. “Reached in production only through” was ambiguous about the private clock helper's sole use. | origin: pre-existing. kind: contract. | Fixed by requiring a single direct production call in the wrapper across each target's compiled crate. |

The security seat checked the six corrected shapes against the cited
source and reported no remaining finding.

## Code findings and fixes

### Initial implementation

`ffa1d42c` adds the two source proofs and their fixtures and retires
the two pins. The implementer ran every initial source plant with and
without a passing fixture review on each implemented target. In the red
control, the checker without the new proof admitted the plant. With
the proof active, each run returned exactly its expected violation
per target.

| Plant | Exact source refusal reason (after the predicate prefix) |
|---|---|
| `clock_nonzero_local` | output operand is not an exclusive borrow of a zero-initialized local timespec |
| `wipe_fence_before_loop` | the sole SeqCst compiler fence must follow the slice loop |
| `clock_intervening_call`, `clock_checks_only_negative_status` | clock status must be checked immediately and capture errno on every nonzero result |
| `clock_inverted_fields` | clock output must be forwarded as seconds then nanoseconds |
| `clock_suppressed_read_error` | read_clock must forward the read result to nanos |
| `clock_unchecked_arithmetic` | nanos must reject invalid fields and check arithmetic |
| `clock_helper_used_by_child`, `wipe_helper_used_by_child` | private helper has an additional or unresolved production use |

The red control also admitted `clock_no_output_operand_checker`.
The active comparison refused it with
`` has no operand checker for `arg(clock_gettime, 1, non_null())` (ADR 0005, point 2) ``.
This is an operand-binding refusal.

### Fix round 1

Review range `2bae52a9..ffa1d42c`. Fixed in `b0845f05`, tree
`33d52937ae0d405c05eef33c3c07e8358edeb4b6`. The controller planted G1
and G2 separately. On each original plant, both `cargo xtask check-os`
and `cargo check -p ironafs-os --lib --target x86_64-unknown-linux-gnu`
exited 0. After the fix, the same source replays with
`cargo xtask check-os` exited 1. G1 was refused on all four implemented
Linux targets and the G2 wipe replay on all seven implemented targets.

| Finding | Origin and kind | Fix and acceptance evidence |
|---|---|---|
| G1, security blocker. “It does not reject item-position macros” in the shared module. The lexical scope check also ignored nested imports. A rebound error constructor could turn invalid clock input into success. | origin: pre-existing. kind: correctness. | `source_proof.rs` closes the shared module to the allowed item shapes and imports, refuses an altered prelude on the root clock declaration and excludes rebinding around `nanos`. Confirmed by the controller replay. `clock_macro_import` and `clock_local_try_from_trait` were both red (admitted without the fix) and green with exactly “nanos must reject invalid fields and check arithmetic” on every Linux target, in both review modes. |
| G2, security blocker. “the checker can be redirected to inspect a dead child module's wrapper while leaving the exported module-level wrapper unchecked.” | origin: pre-existing. kind: correctness. | `source_proof.rs` ties the site and wrapper to `src/linux_clock.rs` or `src/mem_wipe.rs`, the canonical crate path and its re-export in `src/lib.rs`. Confirmed by the controller wipe replay. `clock_site_moved_to_child` and `wipe_site_moved_to_child` were red (admitted without the fix) and green with exactly “read_clock must be the exported linux_clock::read_clock” and “wipe must be the exported mem_wipe::wipe”, respectively, on every implemented target in both review modes. |
| GLM minor 1. “A `trait TryFrom<T>` declared in src/clock.rs (shared, no row grammar) shadows the prelude”. | origin: pre-existing. kind: correctness. | The same G1 scope closure excludes local traits. The `clock_local_try_from_trait` red/green proves the shared refusal. |
| GLM minor 2. “The reused `unestablished` plant asserts only that one violation matches”. | origin: pre-existing. kind: correctness. | `self_test/clauses.rs` now compares the entire expected and actual violation sets, one binding violation per implemented target. The round-1 self-test passed. |
| GLM minor 3. “No clean source-rule fixture is asserted to pass”. | origin: pre-existing. kind: correctness. | `source_cases` asserts the unmodified fixture has no source-proof violation for any implemented target. The round-1 self-test passed. |

Both code seats verified the round-1 delta and returned PASS with
zero findings.

### Fix round 2 and follow-up

The consistency verifier found two unplanted refusal reasons in
`b0845f05`, item 1 of its second list below. “`CLOCK_ID` ... and
`WIPE_HELPER` ... have no plant anywhere in the repo.” Origin:
pre-existing. Kind: correctness. Fixed by two entries in
`SOURCE_PLANTS` in `9e1eba2f`. The implementer ran deliberate
expectation mismatches separately for each plant in both review modes.
Each mismatch was red. The correct expectations were green, with
the entire violation set checked on every implemented target.

| Plant | Exact source refusal reason | Implemented targets |
|---|---|---|
| `clock_ids_swapped` | read must select the ABI clock id from OsClock | Four Linux targets |
| `wipe_writes_to_local_byte` | the wipe helper must write zero directly through its exclusive byte reference | All seven targets |

GLM passed with one minor. Gemini passed with zero findings. The
Gemini brief carried a stale seat line above the correct round-2 line.
The answer addressed the round-2 delta, including both new plants, so
the brief defect had no effect on the verdict.

**GLM round-2 minor.** The edit “renames the parameter to `input` as
well as copying the byte, so the checker refuses it at the signature
match”. Origin: introduced by fix round 2. Kind: correctness.
`5a3cc7cc` keeps `fn zero(byte: &mut u8)` and plants a write through
a pointer to a local copy. It uses a distinct pointer identifier and
updates the planted row's operand binding in its fixture so the
binding checks reach the provenance condition. The implementer's
temporary diagnostic probe at the one-statement check in
`source_proof.rs:511` exited 1 and identified that condition on all
seven targets in both review modes. With the ordinary diagnostic
restored, the self-test exited 0 and returned exactly the same
`WIPE_HELPER` refusal for the plant. Clippy and the formatting check
exited 0. GLM verified that the signature matches, the provenance
condition refuses the plant and the fixture adjustment is scoped to
this plant. The follow-up was test-only.

**Code convergence.** Round 1 closed both security blockers and all
three initial minors. Round 2 addressed only the two unplanted refusal
reasons. The controller requested the provenance-only follow-up on
2026-12-15, scoped to the remaining test-quality finding. The follow-up
closed that finding with no production change. A separate dated owner
answer and a pre-dispatch controller check of the updated convergence
note are not recorded in the available review evidence.

### Execution evidence

The controller's aggregate runs at the implementation, round-1 fix,
round-2 fix and follow-up completed. The self-test counts were 335,
339, 341 and 341, respectively. The workspace run reported 2,285 passed
and one skipped. The tests, doc-tests, Clippy, formatting and repository
checks completed through the final dependency advisory, ban, license
and source checks. These are execution results for the reviewed code
pins.

## Consistency pass

Commit: e109b1ff6b26acdfaa9fd31219bb07f94a6f7445

- [extends] crates/xtask/src/os.rs:764 - clause_problems	fn	28693..30914 | Adds the source_proof::problems stage after the row's own checks, gated on their emptiness, a whole-crate read and no test or stand-in file (os.rs:828-840); binding.rs:93 problems is the binding stage already entered through binding::checked, os.rs:619 compare_with_evidence is the comparison entry point, and self_test/clauses.rs:359 clause_problems only filters one row's violations, so none supplies predicate dispatch.
- [extends] crates/xtask/src/os/binding.rs:1614 - unchecked	fn	58186..59933 | A source_proof clause is now listed only when source_proof::enforces refuses its closed predicate, and arg/pointee/operand_type gaps are suppressed while source_proof::requires_operands holds (binding.rs:1625-1635); os.rs:847 unchecked is the inventory-level gaps driver and binding.rs:1360 safe_call_problems the safe-call binding stage, both other stages.
- [extends] crates/xtask/src/os/binding/tests.rs:771 - unchecked_lists_each_clause_not_yet_established_with_its_reason	fn	27969..29500 | Keeps the same unchecked/adr_contract driver but now asserts both source-proved rows (linux-clock, mem-wipe) list no gaps, dropping the retired SOURCE_RULE expectation; nothing above the floor matched.
- [extends] crates/xtask/src/os/gaps.rs:42 - PINNED	const	1565..3459 | Retires the linux-clock and mem-wipe source_proof gap pins whose predicates this change proves from source, keeping the remaining entries and dropping the SOURCE_RULE import; nothing above the floor matched.
- [extends] crates/xtask/src/os/gaps/tests.rs:58 - an_entry_that_is_no_longer_a_gap_fails_on_the_targets_built	fn	1582..2326 | The stale-entry assertion now names the pinned list's new first surviving entry, linux-dontdump's proof gap, where it named the retired clock source rule, keeping the unbuilt-target proviso; nothing above the floor matched.
- [extends] crates/xtask/src/os/gaps/tests.rs:81 - an_entry_on_no_group_of_point_5_3_fails	fn	2328..2837 | Plants the no-group diagnostic on linux-dontdump's proof entry instead of the retired clock entry; the ranked hits are the sibling gap tests gaps/tests.rs:96 an_entry_pinned_twice_fails (56) and :109 a_gap_found_twice_on_one_target_fails (48), the binding tests binding/tests.rs:253 and :539 (43, 40), and ironafs-test-support/src/shrink/tests.rs:240 assert_struct_elements_reach_minimum, a shrink helper asserting the exact minimum, neither a sibling gap test nor binding fixture.
- [extends] crates/xtask/src/os/gaps/tests.rs:96 - an_entry_pinned_twice_fails	fn	2839..3268 | The twice-pinned plant now duplicates linux-dontdump's proof entry where it duplicated the clock's; the ranked hits are the sibling gap tests gaps/tests.rs:81 (56) and :109 (52) with the same plant idiom, and the binding tests binding/tests.rs:253, :539 and :975 counts_that_overflow_fail (44, 40, 40), which assert other refusals.
- [extends] crates/xtask/src/os/gaps/tests.rs:109 - a_gap_found_twice_on_one_target_fails	fn	3270..3930 | The twice-found plant now doubles linux-dontdump's proof entry on one target; the ranked hits are the sibling gap tests gaps/tests.rs:96 (52) and :81 (48), and the binding tests binding/tests.rs:253, :539 and :975 counts_that_overflow_fail, all asserting other refusals.
- [extends] crates/xtask/src/os/operand.rs:110 - Reader	struct	4225..4523 | Fields unchanged; only modules is widened to pub(super), so source_proof::definition can resolve paths (source_proof.rs:108); the ranked Readers are other modules' readers (ironafs-fuse/src/wire.rs:16 a byte cursor, ironafs-sim/src/model/envelope.rs:441 an envelope value reader, os/contract.rs:921 a clause-text reader), none carrying a row's contract and ABI check.
- [extends] crates/xtask/src/os/operand.rs:497 impl(Reader,<,'_,,,'_,>) path_is	fn	16793..16994 | Body unchanged; pub(super) only, for source_proof::site and the clock proof's canonical-path checks (source_proof.rs:156, 229-240); no candidate reached the floor.
- [extends] crates/xtask/src/os/operand.rs:504 impl(Reader,<,'_,,,'_,>) helper_uses	fn	17072..20266 | Body unchanged; pub(super) only, for source_proof::check_use (source_proof.rs:181-189); the ranked hits are binding.rs:1360 safe_call_problems, the safe-call binding stage, grammar.rs:1404 reserved, a name-membership check, operand.rs:865 constant, a const value reader, and seams.rs:124 name, the last path segment, none of which closes a private helper's uses across the crate.
- [extends] crates/xtask/src/os/operand.rs:687 impl(Reader,<,'_,,,'_,>) declaration	fn	24946..25396 | Body unchanged; pub(super) only, for source_proof::definition (source_proof.rs:109); metadata/tests.rs:124 declaration builds a fixture Declaration literal, adoption.rs:160 descriptor_result checks an extern declaration's result type, and adoption.rs:290 reviewed_handoff is a handoff lookup that finds receive_fd and walks its statements, none resolving a path to its defining file and item.
- [extends] crates/xtask/src/os/operand.rs:723 impl(Reader,<,'_,,,'_,>) read_type	fn	26216..27618 | Body unchanged; pub(super) only, for source_proof::clock_output and wipe's pointer checks (source_proof.rs:303-307, 523-527); ironafs-time/tests/it/seam.rs:71 boxed and ironafs-xdr/tests/it/support.rs:448 heap boxed are Box::new test wrappers, and abi.rs:515 read_type parses C declarations' types from tokens, none resolving Rust types through modules.
- [extends] crates/xtask/src/os/operand.rs:964 - Type	enum	35006..35220 | Variants unchanged; pub(super) only, for the types source_proof matches (Type::Struct, Type::Pointer, Type::Named at source_proof.rs:294-307, 523-527); no candidate reached the floor.
- [extends] crates/xtask/src/os/operand.rs:1124 - Fault	struct	39489..39574 | Fields unchanged; pub(super) only, alongside helper_uses whose pub(super) return type names it; no candidate reached the floor.
- [extends] crates/xtask/src/os/operand.rs:1251 - enclosing	fn	43295..43580 | Body unchanged; pub(super) only, for source_proof::site (source_proof.rs:161); reuse_report/callers.rs:101 enclosing picks the containing report entry by interval partitioning, and adoption.rs:290 reviewed_handoff is a handoff lookup over receive_fd's statements, neither scanning a file's items for the enclosing function.
- [extends] crates/xtask/src/os/operand.rs:1278 - Call	struct	44262..44432 | Fields unchanged; pub(super) only, for the Call source_proof::site reads (source_proof.rs:159-164); no candidate reached the floor.
- [extends] crates/xtask/src/os/operand.rs:1286 impl(<,'a,>,Call,<,'a,>) read	fn	44458..44860 | Body unchanged; pub(super) only; deps.rs:1230 reachable is a workspace package reachability walk, unrelated to the read constructor, while operand.rs:2030 Borrow::read, :2430 Refusal::read and :1541 Local::read are this module's sibling token readers, and ironafs-os/src/linux_peercred.rs:129 read is the production SO_PEERCRED site function the checker proves.
- [extends] crates/xtask/src/os/operand.rs:1455 - plain_function	fn	50275..50721 | Body unchanged; pub(super) only, for source_proof::body (source_proof.rs:169); source_proof.rs:430 clock_item is the clock module's item filter, operand.rs:819 repr_c the repr(C) attribute scanner, and source_proof.rs:470 conversion_attributes the conversion attribute filter — independent attribute scanners, none of which consumes or duplicates this statement-start check.
- [extends] crates/xtask/src/os/operand.rs:1477 - strip_attributes	fn	50985..51357 | Body unchanged; pub(super) only, for the clock status head and the wipe helper head (source_proof.rs:252, 520); operand.rs:1496 statement_end delimits a statement across nested groups, scan.rs:264 calls_at tests a direct call's open paren, seams.rs:555 is_punct and :551 is_ident are token-kind tests, and abi.rs:651 read_functions reads the extern block's C declarations — none returns the statement head after an item's admitted expect attributes.
- [extends] crates/xtask/src/os/operand.rs:1534 - Local	struct	53128..53223 | Fields unchanged; ty and init widened to pub(super) only, for clock_output and wipe (source_proof.rs:291-308, 514-529); no candidate reached the floor.
- [extends] crates/xtask/src/os/operand.rs:1541 impl(Local) read	fn	53242..53643 | Body unchanged; pub(super) only; the ranked hits are this module's sibling token readers (operand.rs:2430 Refusal::read, :1561 Initializer::read, :2030 Borrow::read, :1286 Call::read) and allowlist.rs:243 read, the cfg-predicate reader.
- [extends] crates/xtask/src/os/operand.rs:2685 impl(Reader,<,'_,,,'_,>) expected_type	fn	95273..95868 | Body unchanged; pub(super) only, for source_proof::clock_output's timespec lookup (source_proof.rs:294); grammar.rs:1404 reserved is a reserved-name membership check.
- [new] crates/xtask/src/os/resolve.rs:420 - COMPILER_FENCE	const	14581..14658 | Names the compiler fence's canonical path once for call binding, in operand.rs:44 VOLATILE's canonical external-path idiom: LIST's own entry now spells it (resolve.rs:427) and source_proof::wipe binds the safe_call record against it (source_proof.rs:545); nothing above the floor matched.
- [extends] crates/xtask/src/os/resolve.rs:424 - LIST	const	14795..17208 | Only the compiler-fence entry changes, from its own literal to the shared COMPILER_FENCE const; ironafs-xdr/tests/it/types.rs:770 LIST is a Cap fixture and cell/ca.rs:110 LIST a tar file-list script, neither an external-item list.
- [new] crates/xtask/src/os/self_test/clauses.rs:101 - CLOCK_SOURCE	const	4234..4282 | The clock source path the clause plants edit, in this module's own path-const idiom (RANDOM_SOURCE at clauses.rs:2024 and forms.rs:29-33's MEM/RANDOM/NUMBER/UDP6_ABI); nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/clauses.rs:102 - WIPE_SOURCE	const	4283..4327 | The wipe source path the clause plants edit, named against forms.rs:29 MEM (60), the forms self-test's own src/mem_wipe.rs constant: each self-test module keeps its own source paths (clauses.rs:2024's RANDOM_SOURCE already repeats forms.rs:30 RANDOM's value), so no shared item exists to call.
- [new] crates/xtask/src/os/self_test/clauses.rs:103 - WIPE_LOCAL_BYTE	const	4328..4386 | The wipe plant's case name, held as a const so source_cases can pick out that one plant and rebuild its row's recorded inventory (clauses.rs:540-543, through the recorded helper at :425); in the module's case-name idiom beside the NAME and CASE consts (:458, :616, :645, :972), which name cases for diagnostics where this one is selected on; nothing above the floor matched.
- [new] crates/xtask/src/os/self_test/clauses.rs:105 - SOURCE_PLANTS	const	4388..11293 | The source-predicate plants, one per refusal text the closed predicates report — all eleven, with clock_ids_swapped (:113) planting the ABI id selection and wipe_writes_to_local_byte (:139) the exclusive byte reference — in this module's Plant idiom beside its own PLANTS (:51) and the operand plants (OBJECT_PLANTS at :1291, POINTER_PLANTS at :1372); nothing above the floor matched.
- [extends] crates/xtask/src/os/self_test/clauses.rs:296 - run	fn	11433..12891 | Adds the source_cases stage to the same loop-and-report shape and the returned count; the ranked run entry points are the sibling self-test drivers (os/self_test.rs:523, bans/self_test.rs:309, pure/self_test.rs:772, seams/census/self_test.rs:27) and ironafs-sim/src/supervisor.rs:78 run, the sim supervisor's child-process runner, none of which plants clause cases.
- [new] crates/xtask/src/os/self_test/clauses.rs:506 - source_cases	fn	18315..21931 | Drives the SOURCE_PLANTS through compare and compare_with_evidence into report_plant after an unplanted clean pass, rebuilding the row's recorded inventory for the wipe_writes_to_local_byte plant whose changed write-operand spelling the row copy records (clauses.rs:540-543, through the same recorded helper code_plant uses); the ranked case lists are the snapshot controls (os/inventory/fixtures/snapshot.rs:72 cases), the target-planting driver (os/self_test.rs:1239 planted_cases) and this module's sibling gap_cases (:968) and operand_cases (:1919) drivers, and abi/tests.rs:1614 is a header-allowance test — none plants source predicates.
- [extends] crates/xtask/src/os/self_test/clauses.rs:609 - unestablished	fn	22011..23165 | Reworked onto the clean planted files: it appends the unsupported arg clause to linux-clock's row and reports the operand-checker refusal through report_plant; inventory/tests.rs:2049 and :2138 are inventory rule tests, source_cases (:506) is this module's plant driver, target_diagnostic (:2281) the shared matching-violation lookup, and tests/rtnetlink.rs:34 the ADR pending-group test.
- [extends] crates/xtask/src/os/self_test/clauses.rs:616 unestablished NAME	const	22196..22249 | The case name still names the operand-checker plant it heads; ironafs-xdr/src/decode/tests.rs:24 NAME is a Cap fixture for a string cap, abi/self_test/qualified.rs:28 NAME a #define header fixture, bans/canary.rs:18 NAME the canary package name, and this module's other_target (:458) and unreadable (:645) NAMEs are the sibling case-name consts.
- [new] crates/xtask/src/os/self_test/clauses.rs:617 unestablished REASON	const	22254..22340 | The expected refusal text, the same has-no-operand-checker message source_proof::problems formats (source_proof.rs:74); nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:20 - CLOCK	const	657..698 | The clock predicate's site operand clock_private_site, which enforces selects; the ranked CLOCKs are test and ban texts (abi/tests.rs:225 an extern-block source, resolve/tests.rs:51 a module table, scan/tests.rs:32 and os/tests.rs:94 fixture sources, deps/pure_source.rs:37 a ban message), none a clause operand.
- [new] crates/xtask/src/os/source_proof.rs:21 - WIPE	const	699..751 | The wipe predicate's site operand wipe_exclusive_slice_and_order, which enforces selects; binding/tests.rs:585 WIPE is the fixture mem-wipe source text, not a clause operand.
- [new] crates/xtask/src/os/source_proof.rs:22 - OUTPUT	const	752..858 | The clock output refusal text, in this module's reason-const idiom beside its sibling predicates and binding.rs:1603-1605's EVIDENCE/SOURCE_RULE/OPERAND; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:24 - CLOCK_ID	const	859..931 | The id-selection refusal text (read must select the ABI clock id from OsClock), planted by the clock_ids_swapped case (clauses.rs:113-122), in the same reason-const idiom as OUTPUT and binding.rs:1603-1605; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:25 - CLOCK_STATUS	const	932..1048 | The status-check refusal text (clock status must be checked immediately and capture errno on every nonzero result), same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:27 - CLOCK_FIELDS	const	1049..1137 | The seconds-then-nanoseconds forwarding refusal text, same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:28 - CLOCK_EXPORT	const	1138..1223 | The exported-wrapper refusal text added with the wrapper binding, same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:29 - CLOCK_WRAPPER	const	1224..1303 | The read_clock-must-forward-to-nanos refusal text, same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:30 - NANOS	const	1304..1380 | The nanos conversion refusal text (reject invalid fields and check arithmetic), same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:31 - HELPER_USE	const	1381..1470 | The helper-use refusal text, which check_use also passes as helper_uses's two fault reasons, same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:32 - WIPE_EXPORT	const	1471..1540 | The wipe exported-wrapper refusal text added with the wrapper binding, same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:33 - WIPE_FENCE	const	1541..1626 | The fence-order refusal text (the sole SeqCst compiler fence must follow the slice loop), same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:34 - WIPE_HELPER	const	1627..1737 | The exclusive-byte-reference refusal text, planted by the wipe_writes_to_local_byte case (clauses.rs:139-153), same idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:38 - enforces	fn	1806..1942 | Selects the two closed source predicates by clause name and operand, sharing one selection between checking and gap reporting in the idiom of operand.rs:49 enforces, which instead selects the operand clauses (arg/operand_type/pointee) by their null/non_null predicates and safe_call presence.
- [reuses] crates/xtask/src/os/source_proof.rs:44 - requires_operands	fn	2039..2153 | Delegates wholly to the sibling enforces (source_proof.rs:38) over the row's clauses, for binding.rs:1626's operand-gap suppression.
- [new] crates/xtask/src/os/source_proof.rs:50 - problems	fn	2272..3259 | Dispatches the two closed predicates and the operand-checker requirement into the report's clause problems; the ranked problems are other stages — binding.rs:93 problems delegates to checked, inventory/members.rs:49 problems walks the decoded JSON, gaps.rs:115 problems diffs the pinned list, and binding.rs:655 role_problems and :997 arity_problems are binding stages — none proves a predicate from source.
- [new] crates/xtask/src/os/source_proof.rs:83 - matches	fn	3406..3861 | Compares a complete span's tokens with an admitted shape string, through tokens_with_strings, token_shape and the lexer's raw and after_literal boundaries, in grammar.rs's text/first_at_depth idiom; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:99 - token_shape	fn	3863..3974 | The (kind, raw, after_literal) triple that matches compares, beside this module family's word token helper (operand.rs:1223); nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:103 - definition	fn	3976..4272 | Resolves a path from the site's file to the defining file and item for predicate binding; operand.rs:710 abi_item binds a C name through the ABI declarations with its defining-file and kind cross-checks, and operand.rs:761 named_type resolves a path to read a type, neither handing back the defining item.
- [new] crates/xtask/src/os/source_proof.rs:114 - exported_wrapper	fn	4350..5263 | Binds the site's file to the wrapper the crate root declares and re-exports — the cfg-gated mod linux_clock pair for read_clock, the plain pair for mem_wipe::wipe — through definition and matches over the root's items; no existing item binds an export.
- [new] crates/xtask/src/os/source_proof.rs:141 - site	fn	5265..5935 | Finds the single block site of the named operation and reads its Call through Call::read and enclosing; reuse_report/items.rs:347 site builds a report Site record from a token range, envelope.rs:395 and :533 site are the sim envelope's Site serializer pair, ironafs-sim/src/model/vl/tests.rs:15 site is a test Site builder, and trace.rs:215 Decision::parse parses a decision line — none locates a call site in scanned source.
- [new] crates/xtask/src/os/source_proof.rs:167 - body	fn	5937..6255 | Returns a plain function's body span under its admitted signature and visibility, through plain_function and matches; wipe/shards.rs:115 body resolves an assembly symbol's body lines through its alias chain, a different body reader.
- [reuses] crates/xtask/src/os/source_proof.rs:175 - check_use	fn	6257..6598 | Delegates to the widened Reader::helper_uses (operand.rs:504) with the wrapper's callee and the helper, mapping its (CrateFile, Fault) error onto HELPER_USE.
- [new] crates/xtask/src/os/source_proof.rs:192 - clock	fn	6600..9459 | Proves the clock predicate from the site's call — read's closed body, the id selection, the output operand, the immediate status check, the field forwarding and the wrapper binding; the ranked hits are other-crate clock accessors (ironafs-sim/src/sched/task.rs:99 TaskCx::clock, ironafs-time/src/seam.rs:218 ClockError::clock, ironafs-time/src/wait.rs:186 Deadline::clock) and the sibling source_proof.rs:501 wipe, this module's wipe predicate checker, none a source proof.
- [new] crates/xtask/src/os/source_proof.rs:286 - clock_output	fn	9461..10427 | Closes the timespec output operand — a zero-initialised local, an exclusive raw-mut pointer to abi's timespec, the id and out arguments — through Local::read, read_type and expected_type; the ranked source_proof.rs:501 wipe is the wipe predicate checker, not an output check.
- [new] crates/xtask/src/os/source_proof.rs:313 - clock_wrapper	fn	10429..11375 | Closes the exported wrapper read_clock's forwarding body to nanos and binds its helper use through check_use and definition; the ranked source_proof.rs:501 wipe is the wipe predicate checker.
- [new] crates/xtask/src/os/source_proof.rs:348 - nanos_conversion	fn	11377..13282 | Closes the nanos conversion against its complete admitted body, the NANOS_PER_SECOND scale and shared_clock_scope's environment, through body and definition; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:399 - shared_clock_scope	fn	13284..14442 | Admits only the crate root's plain mod clock and the clock module's own imports and items, closing the conversion's environment where a cfg attribute could suppress it, through doc_attribute and clock_item; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:430 - clock_item	fn	14590..16014 | Admits only the clock module's own definitions and attributes — private uses, the cfg(test) mod tests, NANOS_PER_SECOND and nanos through conversion_attributes, the enums' derive attributes, the four admitted impls; source_proof.rs:470 conversion_attributes is the attribute filter it reuses, while operand.rs:819 repr_c and :1455 plain_function are independent attribute scanners, not item filters.
- [new] crates/xtask/src/os/source_proof.rs:466 - doc_attribute	fn	16016..16131 | Compares an attribute's single `doc` token (attr.open + 1..attr.open + 2, source_proof.rs:467) through matches, whose token-at-end after_literal check (source_proof.rs:88-90) keeps a literal continuation from passing; clock_item, shared_clock_scope and conversion_attributes reuse it; nothing above the floor matched.
- [new] crates/xtask/src/os/source_proof.rs:470 - conversion_attributes	fn	16133..17168 | Admits, per item, only doc attributes or the exact cfg_attr(all(not(target_os = "linux"), not(test)), expect(dead_code, reason = …)) form with its reason string and two closing parens (source_proof.rs:476-497); source_proof.rs:430 clock_item is the item filter that calls it, and operand.rs:819 repr_c, operand.rs:1455 plain_function and grammar.rs:493 item are independent attribute and item scanners.
- [new] crates/xtask/src/os/source_proof.rs:501 - wipe	fn	17170..19709 | Proves the wipe predicate from the site's write_volatile call — zero's exclusive byte reference, the wrapper's loop-and-single-SeqCst-fence body and its helper use; ironafs-xdr/src/encode.rs:445 wipe (44) is the encoder's best-effort Vec buffer wiper, ironafs-os/src/mem_wipe.rs:50 wipe is the production wiper this proof checks, and the clock (:192), clock_output (:286), clock_wrapper (:313) hits are this module's own clock predicate proofs, none a checker for the wipe shape.

Removed definitions

crates/xtask/src/os/self_test/clauses.rs:104 - UNESTABLISHED	const	4407..4593 (base-coordinate identity) — the (row, from, to) triple that planted a `non_null` restriction as an unchecked gap is deleted; its case now lives in the reworked `unestablished` (clauses.rs:609-641) as a plant with its own NAME and REASON consts reporting through the shared report_plant, and the source predicates themselves are planted by SOURCE_PLANTS, so no gap remains from the deletion.

crates/xtask/src/os/self_test/clauses.rs:1748 - FENCE	const	62297..62354 (base-coordinate identity) — the module's private copy of the fence path is deleted in favour of importing resolve::COMPILER_FENCE as FENCE (clauses.rs:31), the one canonical constant the safe_call fence cases (clauses.rs:2134, 2207, 2235) and source_proof::wipe's record binding (source_proof.rs:545) share; the removal itself is the reuse.

### Coverage and comparisons

The consistency verdict writer (`glm:glm-5.3`, high) and the second
non-author family verifier (`deepseek:deepseek-flash`, default) used
the pinned diff, code and full candidate report. The final range was
`08cbf2d9..5a3cc7cc`. It contains 39 added and 27 changed definitions
and the two removals above. Both seats checked the final list above,
including rows without a ranked hit. The verifier rechecked changed
rows and reasons and spot-checked carried rows from the prior verified
subset. The passes were confined to the implementation and its tests.
The ADR changes are covered by the separately pinned ADR review.

The final `cargo --locked xtask reuse-report 08cbf2d9..5a3cc7cc` has
floor 40 and cap 5. No top score reaches 100. The writer inspected the
ranked candidates and relevant neighbors, including the operand,
binding, module resolution and self-test readers. The verifier matched
the list against the code and candidate report, including the
same-name wipe implementations, parser and fixture hits, independently
implemented attribute scanners and rows without hits. Report cuts
were as follows.

| Definition | Additional candidates cut |
|---|---:|
| `gaps/tests.rs` `an_entry_on_no_group_of_point_5_3_fails` | 2 |
| `gaps/tests.rs` `an_entry_pinned_twice_fails` | 1 |
| `gaps/tests.rs` `a_gap_found_twice_on_one_target_fails` | 1 |
| `operand.rs` `Call::read` | 35 |
| `operand.rs` `strip_attributes` | 1 |
| `operand.rs` `Local::read` | 35 |
| `self_test/clauses.rs` `run` | 51 |
| `self_test/clauses.rs` `source_cases` | 19 |
| `self_test/clauses.rs` `unestablished`'s `NAME` | 3 |
| `source_proof.rs` `problems` | 5 |
| `source_proof.rs` `site` | 4 |

The manual comparisons inspected `os.rs`'s existing clause
dispatch against `source_proof::problems`, `binding::unchecked` against
the new unsupported-operand refusal, and `operand.rs`'s call, local,
type and use readers against their widened visibility and new callers.
The comparison runs the source checks after normal binding. The
remaining gap checks still use `binding::unchecked` to report
unestablished entries. Existing readers keep their behavior for
existing callers. The source proof reuses the readers and closes the
token sequences and lexical scope specific to the two sheets. Existing
ABI declaration, adoption and grammar scanners have separate contracts,
as the named comparisons in the list show. The test driver feeds the
same comparator and plant-reporting helpers used by the other clause
cases. The `mem_wipe` comparison distinguishes the production wiper
and the XDR encoder's independent best-effort wiper from the source
proof. The shared fence path replaces the removed test copy, with the
existing safe-call fixtures and the new wipe proof as callers.

### Verifier findings and corrections

**First list, `08cbf2d9..ffa1d42c`.** NOT VERIFIED. All 62 identities
matched the report, including two removals, and no ranked equivalent
was missed. The verifier confirmed 46 rows in full and reported these
15 findings.

1. Removed `UNESTABLISHED` and `FENCE` were verdict items. Origin: pre-existing. Kind: contract. Both now appear in ordinary prose with the base identities.
2. `Call::read` omitted the top `deps::reachable` candidate and called the hits same-shaped. Origin: pre-existing. Kind: consistency between parts. The reason now distinguishes the workspace reachability walk.
3. `wipe` omitted the XDR encoder's wipe and the three sibling clock proofs. Origin: pre-existing. Kind: consistency between parts. The reason names and distinguishes all four.
4. `plain_function` said `repr_c` and `conversion_attributes` consumed it. Origin: pre-existing. Kind: consistency between parts. The reason records independent scanners.
5. `enclosing` attributed a call to the ranked `reviewed_handoff` body. Origin: pre-existing. Kind: consistency between parts. The reason distinguishes its handoff lookup from the actual callers.
6. `conversion_attributes` omitted `plain_function` and misstated the admitted attribute forms. Origin: pre-existing. Kind: consistency between parts. The reason names the comparison and the exact `cfg_attr` shape.
7. `site` omitted the VL test's `site` builder. Origin: pre-existing. Kind: consistency between parts. The reason includes the test builder and distinguishes the trace and envelope readers.
8. `clock` listed the sibling wipe as a ranked hit. Origin: pre-existing. Kind: consistency between parts. The reason accounts for the actual accessor hits.
9. `strip_attributes` omitted `abi::read_functions`. Origin: pre-existing. Kind: consistency between parts. The reason names the C declaration reader.
10. `unestablished`'s `NAME` missed the XDR decode test's Cap fixture. Origin: pre-existing. Kind: consistency between parts. The `NAME` comparison now includes it.
11. `an_entry_on_no_group_of_point_5_3_fails` omitted the test-support shrink assertion. Origin: pre-existing. Kind: consistency between parts. The reason includes it.
12. `problems` omitted the role and arity candidates. Origin: pre-existing. Kind: consistency between parts. The reason describes them as other binding stages.
13. `run` omitted the simulator supervisor's `run`. Origin: pre-existing. Kind: consistency between parts. The reason includes that entry point.
14. `source_cases` omitted two ABI tests. Origin: pre-existing. Kind: consistency between parts. The reason names both comparisons.
15. `unestablished` omitted the paired self-test candidates. Origin: pre-existing. Kind: consistency between parts. The reason includes `paired_write_case` and `paired_case`.

**Second list, `08cbf2d9..b0845f05`.** NOT VERIFIED. The verifier
confirmed all 65 identities and labels, one verdict per added or
changed item, all candidate comparisons, and prose for both removals.
Sixty reasons were confirmed in full. Five needed correction.

1. `SOURCE_PLANTS` claimed one plant per reported failure. The 13 plants then exercised nine of 11 distinct refusal reasons. Origin: pre-existing. Kind: correctness. `9e1eba2f` added the `CLOCK_ID` and `WIPE_HELPER` plants. The final reason describes coverage by refusal text.
2. `CLOCK_SOURCE` pointed one line after `RANDOM_SOURCE`. Origin: pre-existing. Kind: consistency between parts. The final cited line, `clauses.rs:2024`, is correct.
3. `WIPE_SOURCE` had the same off-by-one reference. Origin: pre-existing. Kind: consistency between parts. The cited duplicate value is at `clauses.rs:2024`.
4. `COMPILER_FENCE` pointed to the next list tuple. Origin: pre-existing. Kind: consistency between parts. The exact matching list entry is at `resolve.rs:427`.
5. `doc_attribute` described a two-token test. Origin: pre-existing. Kind: consistency between parts. The final reason describes the one-token `doc` match and the literal-continuation boundary check.

**Final list, `08cbf2d9..5a3cc7cc`.** VERIFIED, zero findings. Bookkeeping refresh: the whole-change read's minor fix (`e109b1ff`) edited only `clause_problems`' doc comment, which moved that one row's span from `28690..30911` to `28693..30914`; the pin moves to `e109b1ff` and that identity is updated, with no verdict, tag or reason changed. The
verifier confirmed all five corrections, all 66 identities and labels
and both removal paragraphs. This supersedes the first two lists.

CI runs `cargo --locked xtask reuse-report --require "$PR_BASE_SHA" "$PR_HEAD_SHA"`
against the committed record. It checks the scoped tree at the pin
against the PR head, then checks the verdict identities and labels
against the report. The ADR-only commits between the PR base and
`08cbf2d9` leave the reuse scope unchanged. The review record itself
is outside that scope.

## Whole-change read

Workflow §3 step 8 required a fresh whole-change read for PR #432.
The branch had merged `main` after review began and had completed two
fix rounds. The seat was `glm`, served model `glm-5.3`, high effort,
in a fresh session. Quota headroom was not reported.

- Target base `a172d84640bc29ec69cf1a90d81beb2c1f9e4f61`.
- PR head `fe339b38bf48b69cc3f02f1fd46d4dd84c6a3761`.
- Candidate squash tree `82e51c094ece5f5bd94a99bbdb2b916523596bb2`.

PR #431 was the sole change on `main` from `2bae52a9` to `a172d846`.
It touched `docs/specs/config-schema.md` and added
`docs/reviews/2026-12-15-m2a-93-schema-amendment.md`. The step 3
contract re-check on the moved base found that #343 reads or relies
on neither file and its contract still holds.

The seat read the full substantive diff, including
`docs/adr/0005-ironafs-os.md`, `docs/adr/README.md`, this review record,
`crates/xtask/src/os.rs` and, under `crates/xtask/src/os/`,
`binding.rs`, `binding/tests.rs`, `gaps.rs`, `gaps/tests.rs`,
`operand.rs`, `resolve.rs`, `self_test/clauses.rs` and `source_proof.rs`.
It read both ADR source predicates and `source_proof.rs` in full,
checked the row cells against `crates/ironafs-os/sites.json`, and read
the relevant spans of `crates/xtask/src/os/scan.rs` and
`crates/xtask/src/rust_source.rs`. It compared the closed shapes with
`linux_clock.rs`, `mem_wipe.rs`, `clock.rs`, `lib.rs` and
`linux_clock/abi.rs` under `crates/ironafs-os/src/`.

**PASS, one minor** (origin: introduced by the change. kind:
consistency between parts). “os.rs:762-764's doc comment omits the new
source-proof stage the function dispatches — stale after this change;
fix by naming it.” The doc comment now names the source proofs.
The same seat, resumed in the same session, verified the fix at `b2ac818e`: PASS, with only that comment line changed in code and the record's pins, files, verdict and finding stated correctly.

**Carrying the read forward.** The candidate moved after the read: PR head `b2ac818eaed56f488ba73bad89e3390f09dd67db`, squash tree `ebbde968963ba7f14388cc4fffc8567e265c67c5` on the same base `a172d846`. The only changes since `fe339b38` are the verified doc-comment fix and record bookkeeping (this section and the consistency-pass pin), so the read still covers the candidate; any later commit that only updates this record is review-only bookkeeping under ADR 0002. The target base then moved to `535cc4d38b1cfa7425fb49ed1ff8baa6d269622a` by PR #433, which changed only `docs/specs/config-schema.md` and `docs/reviews/2026-12-15-m2a-93-schema-amendment.md`; this change neither touches nor relies on either, so step 3's contract re-check finds nothing changed and the read still covers the refreshed candidate (squash tree computed at merge time from that base and this record's head).

The read checked the implementation
and record references by inspection. It left the execution and process
claims to their original evidence.

Written by codex:gpt-6.2-sol for the maintainer.
