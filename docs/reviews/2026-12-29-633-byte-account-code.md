<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Process byte account code (#633): reviews

Class S, second pull request. The contract and ADR 0004 amendment landed in
#641 at `d2550ce38082a7d31fe7ca9bedd87e08e992c083`. This change adds the
`ironafs-budget` crate, its tests, the VFS exports and error mapping, and
the crate checks. It makes the specification and ADR Review text current.
The [contract review](2026-12-29-633-byte-account.md) records criteria 1 and 2.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | `c12700d46f2654b1e8aadf41bc3ed74eae89fe77` | `gemini:gemini-4-neon-high`, high | FAIL 0/3/3 | PASS* |
| 2, fix round 1 | `969876cfe488226c5443882b8b2eccf21edb2b34` | `gemini:gemini-4-neon-high`, high | PASS* 0/0/0 | PASS* |
| 2, second code read and consistency verifier | `969876cfe488226c5443882b8b2eccf21edb2b34` | `claude-code:claude-opus-5-6`, separate session, effort unreported | PASS* 0/0/2 | PASS*, additional |
| Whole change after the join with `main` | base `6ba61f1775c83637c71ce00b5de7f71dfd86ba5e`, head `dcb21d9efddb80850486c0ff578427c111eead39`, tree `7af274f6e99eec42d71bf739cf264d6782f8ff2a` | `gemini:gemini-4-neon-high`, high, fresh session | PASS* 0/0/0 | PASS* |
| Check of the ADR sentence, fix round 2 | `630cd14e3c87714278949d9c4db491c69770e1aa`, read at `dcb21d9e` | `gemini:gemini-4-neon-high`, high | PASS* 0/0/0 | not asked |
| Check of the fuzz list row, fix round 3 | `ccaaf246d7c8ac929c774e5e86912fcc939d4ffe` | `gemini:gemini-4-neon-high`, high | PASS* 0/0/0 | not asked |

Counts are blockers, majors and minors. `*` marks a use that is
uncalibrated on IronAFS. The seats had repository access. Quota headroom
was unreported.

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the first code and
  the repairs. The maintainer's session, `claude-code:claude-opus-5-6`, wrote
  the briefs, decided on the findings and rewrote one sentence in ADR 0004's
  Review section at `630cd14e3c87714278949d9c4db491c69770e1aa` and the fuzz list
  row at `ccaaf246`.
- **First seat and security review.** Gemini wrote none of the code or the
  contract. Its security reads checked arithmetic and refusal, thread
  confinement, receipt return and dependency isolation. The Opus security
  assessment is supplementary. Gemini fills the required security seat.
- **A departure for the owner to accept.** Criterion 7 asks for two code
  review families. Under workflow §2 both must be independent where the
  issue's plan is stricter. OpenAI wrote the code. Anthropic co-wrote the
  contract in #641 and wrote the Review sentence named above. The separate
  Opus session supplied a second reading and verified the comparison list
  under the second-seat fallback. Only Gemini counts as independent and is
  credited in `AI-Reviewed-by:`. The contract record says GLM helped write an
  amended point and had scarce quota, and that DeepSeek is used at the
  owner's request. No DeepSeek review is on record here. The owner needs to
  accept the single independent code review and use of the fallback for the
  comparison list with that availability record.
- **A departure for the owner to accept.** Fix round 3 is past the second. It
  is one line in the fuzz list and rests on the owner's standing permission
  of 2026-12-24, which names no change.
- **A departure for the owner to accept.** The comparison list was first
  written after the first code review. Workflow §3, step 5, and §3a call for
  the consistency pass before review. The later pass found the duplicated
  Clippy configuration and checked the repaired code.

## Whole-change read

The fresh Gemini read is required by workflow §3, step 8, because `main`
was joined after review began. The pins are in the seats table. Its scope
is the substantive diff from `6ba61f17` to the candidate tree.

**PASS 0/0/0, SECURITY PASS, uncalibrated on IronAFS.** By its own list the
seat read:

- the full difference of all 26 files, and what #642 and #643 changed on
  `main`;
- the budget crate with its tests, and the changed VFS and xtask files;
- the neighbours that the comparison list names in the XDR, client, events
  and test-support crates;
- ADR 0004 with its three parts, ADR 0015, the coding standards, the
  workflow, the charge inventory, the contract's record, and the
  specifications of the byte account, the first mount, the seams, the VFS
  contract and testing.

It confirmed all eight lines of the comparison list that the second seat had
corrected. It ran no tests and relied on the runs recorded below.

**Carrying it forward.** After this read, `ccaaf246` added one line to
`fuzz/decoders.tsv`, which says that the crate reads no input. No code, test
or specification changed. Gemini checked that line by itself, so the
whole-change read was not repeated.

**The join after #644.** `46631c8a`, tree
`17423aeaf26589c02c951c74b8f21240fd0a5e39`, joins `main` at
`a248eb4856c95a4cfb965ba05d1df203825850a7`. This change's added and removed
lines are the same as before. #644 added the wait for the mount. The two
changes share two files, the seams page and the fuzz list, in separate
places: #644 changed one sentence on the wait's idle cost, and rows for its
site and target. The wait allocates nothing that this account counts, and
the budget crate does not depend on `ironafs-os`. READ by the maintainer's
session; the whole-change read was not repeated. In the comparison list only
the numbers of cut candidates changed, and the maintainer's session updated
them from the new report by script.

**The join after #645.** `b781e6e8`, tree
`b1899d4b7600a3af29c8d47623a4311d2e5d6594`, joins `main` at
`4a95232afdb14e1ed71565094ce0376053267c87`. The difference of the whole
change is byte for byte the same as after #644, and the two changes share no
file. #645 changed which packets count against a read, in the client, Rx and
lab crates. None of them uses the account yet, and the account uses none of
them. READ by the maintainer's session; the whole-change read was not
repeated. In the comparison list, numbers of cut candidates and line numbers
of compared items moved, and the maintainer's session updated them from the
new report by script.

**Join with `main`.** READ on the candidate. `dcb21d9e` joins `630cd14e`
with `6ba61f17` after #642 and #643. Against #641, the two sides change
no common file. The join preserves this change's added and removed lines.
`main` added documentation only. The mount still places storage charges
in the future service loop, and the Rx rules still permit the leaf. The
new packet-count and lab-observation text supplies no allocation or budget
change. The ADR sentence is the sole change to this patch since `969876cf`.

## Findings and what became of them

| Finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1, Gemini, major · missing working ceiling | pre-existing | contract | `969876cf` adds and exports `PROCESS_BYTES` at 128 MiB. `process_ceiling_is_128_mib` failed with a compiling zero stub and passes with the specified value. |
| 1, Gemini, major · fixture vector could grow outside observation | pre-existing | correctness | `969876cf` uses slices and bounded mutations. The teardown capacity check caught a planted allocation that bypassed observation. |
| 1, Gemini, major · safety cases and startup rollback lacked coverage | pre-existing | contract | `969876cf` adds audit gap, epoch, fallback suspicion, ACK, refusal and two-workspace startup cases. Plants omitted or corrupted the state changes or leaked the first workspace and were caught. Startup tests cover reservation and allocation failure. |
| 1, Gemini, minor · Linux sampling selected refused capacity | pre-existing | correctness | `969876cf` samples after reconciliation, with a touched 4 MiB buffer. The deciding test failed at 12 B versus 4 B with the old hook. Transient unreconciled capacity is reported separately. |
| 1, Gemini, minor · boundary coverage was incomplete | pre-existing | contract | `969876cf` tests Overflow before Busy, repeated and saturating fault counts, and both error strings. Each corresponding plant failed. |
| 1, Gemini, minor · the specification still described the crate and VFS exports as future work | pre-existing | consistency between parts | `969876cf` updates the byte-account and VFS pages. The live storage wiring remains assigned to later work. |
| Consistency writer, minor · the crate copied the root `clippy.toml` | pre-existing | consistency between parts | `969876cf` deletes the copy. All 15 root ban plants were caught, and a planted `Instant::now()` call in the crate failed Clippy. |
| 2, Opus, minor · ADR 0004 referred to a coverage checker | pre-existing in the contract Review text | consistency between parts | `630cd14e` names the dependency checker and the testing specification's coverage table. The sentence, checker and table agree by inspection. Gemini checked the sentence against the checker and the table, and passed it. |
| 2, Opus, minor · eight comparison reasons or references needed correction | pre-existing in the list or introduced by its fix-round-1 refresh | consistency between parts | Corrected references to the constants, layout types and sorted map, the description of the XDR `Visit` guard, and the shutdown scope. All labels were upheld. See Consistency pass below. |
| Maintainer's full check, major · `fuzz/decoders.tsv` had no row for the new crate | introduced by the first code | contract | `ccaaf246` adds the row, class `none`. `check-fuzz-manifest` failed without it and passes with it. Gemini checked the row and searched for other lists that need the crate; none does. |

Gemini's blocker and major counts went from three to zero in fix round 1.
It cleared all six findings. Opus found no blocker or major. Its two
minors concerned the Review text and the comparison list. The ADR edit
leaves the Rust code at the revision both seats read. It is fix round 2.
Gemini checked it by itself, with no finding.

## Evidence

- **EXECUTED**, author, first implementation and repairs on 2026-12-29,
  macOS Arm64, Darwin 27.2.0, Rust 1.100.0 and nextest 0.9.143. At
  `c12700d4`, targeted nextest passed 1,643 tests and workspace doc-tests
  passed 151. Dependency, pure, ban and seam checks and `reuse lint`
  passed. The dependency self-test caught 163 plants. A planted edge from
  the budget crate to the cache failed the dependency check and reported
  the forbidden FUSE path through VFS. `check-length` failed against
  working files that differed from the staged blobs. The author inspected
  the changed Rust files and the opening reason for the long dependency
  self-test file. The locked fuzz manifest resolved.
- **EXECUTED**, author, repairs at `969876cf`, same host and toolchain.
  Targeted nextest passed 1,655 tests and the budget and VFS doc-tests
  passed 52. Clippy passed for macOS Arm64, Linux x86-64 and Windows x86-64.
  Format, dependency, pure and ban checks and `reuse lint` passed. After
  removal of the duplicate configuration, the three crate checks, host
  Clippy for the budget crate and `reuse lint` passed again. The existing
  ignored gitleaks hook test was skipped in the default nextest runs.
- **EXECUTED**, author, seeded buffer and map test
  `workload::seeded_buffer_and_map_keep_usable_capacity_charged` ran 256
  scripts at seed `0x00000000000633a2`. The observer measured the fixture's
  allocation attempts and usable capacity separately from its account.
  Coverage includes overlapping charges, both live copies during growth,
  allocation failure, refused excess, a bypass plant and a zero balance
  after normal teardown. The safety fixture used charged startup storage
  under ordinary budget pressure. All temporary plants were restored.
- **READ**, Gemini, first code and repair verification as pinned above.
  The repair seat also **EXECUTED** `cargo nextest run --offline -p
  ironafs-budget -p ironafs-vfs` at `969876cf` and got exit 0.
- **READ** and **EXECUTED**, Opus second seat, `969876cf` on macOS Arm64.
  It read the whole diff. It passed 127 budget and VFS tests, 118 dependency
  and pure checker tests, the two crates' doc-tests, `check-deps` and its
  self-test, `check-pure`, Linux x86-64 Clippy for the leaf and formatting.
  It caught and restored 19 plants affecting admission and returns, fixture
  lifetime and cancellation, confinement, VFS conversion and dependency
  rules. **NOT RUN** by this seat: the Linux probe, host or Windows Clippy,
  `check-bans`, `reuse lint`, fuzz lock resolution and full `cargo xtask check`.
  It did not replay the author's plants or review the contract sizing.
- **EXECUTED**, maintainer, repaired fixture in a closed Arm64 container on
  Linux `7.1.4-200.fc44.aarch64`. Three runs of
  `linux_memory::anonymous_memory_at_rest_and_fixture_peak` passed. Anonymous
  RSS was 64–68 KiB at rest and 4,168–4,172 KiB at the admitted fixture peak.
  Admitted capacity reached the fixture ceiling of 4,194,432 B. Transient
  unreconciled capacity reached 4,194,482 B. Anonymous RSS exceeded the
  fixture ceiling by 73,600–77,696 B. This measures the test process,
  including the harness. The complete client measurement remains owed.

- **EXECUTED**, maintainer, the join `dcb21d9e`, macOS Arm64: the full
  `cargo xtask check` stopped with exit 1 at the missing row of the fuzz
  list. All 3,931 tests had passed.
- **EXECUTED**, maintainer, `ccaaf246`, macOS Arm64: the full
  `cargo xtask check` ended with exit 0. 3,931 tests passed and 3 were
  skipped.

## Consistency pass

Commit: b781e6e85a19e02dd785a4e1ff14b775c839bd76

- **Author's checks.** `codex:gpt-6.2-sol` ran `cargo xtask reuse-report
  --worktree HEAD` against `d2550ce3` for the first patch and against
  `c12700d4` for the repairs, again after removing the duplicate file. The
  author checked ranked matches and callers. The XDR ledger counts requests
  in one decode. The new account owns refundable charges. The fixture uses
  the client's sorted-vector pattern with a separate, observed replacement
  so both allocations can be measured. The VFS conversion is exercised by
  its test. The checks use the existing crate tables and dependency fixtures.
- **Writer and verifier.** `gemini:gemini-4-neon-high` (high, uncalibrated on
  IronAFS for this pass) wrote 77 verdicts at `c12700d4` and 108 at
  `969876cf`. The comparison runs use `d2550ce3` as their base. They show
  candidates at scores of 40 and above, up to five per item. The list gives
  the compared candidates and cuts. Gemini found the duplicate Clippy file
  in its first pass. `claude-code:claude-opus-5-6` (separate session, effort
  unreported) checked all 108 final identities and the manual prose at
  `969876cf` against the pinned diff, code and report. It checked order,
  scores and cuts by script, and each label and reason by reading the changed
  code and cited candidates. Candidates cut from the report were not all
  opened. It corrected eight lines. The list has 64 new, 34 reuses and 10
  extends. No `[new]` reached 100. The ADR edit and the document-only join
  leave the scoped paths and their base contents the same.
- **By hand.** The fuzz list row follows the rows of the other crates that
  read no input. The workspace entry matches its pinned-version neighbours.
  The leaf manifest follows XDR and configuration manifests and uses one
  test-support dev dependency. It inherits root Clippy bans like the VFS
  and configuration crates. The integration test entry follows the VFS
  harness. The VFS dependency and public exports follow the neighbouring
  declarations. `VfsError` has comment-only context edits beside the new
  conversion. The pure-crate census replaces the old thirteen-crate test
  with the fourteen-crate test. Nothing moved. Generated locks and prose
  are outside the definition inventory.

### The list

- [new] crates/ironafs-budget/src/lib.rs:37 - PROCESS_BYTES	const	1193..1238 | Public constant setting the working 128 MiB (`134_217_728`-byte) process byte ceiling, re-exported by `ironafs-vfs`. Compared with `MAX_DATA_BYTES` (`crates/ironafs-vfs/src/range.rs:20`) and `MAX_LISTING_BYTES` (`crates/ironafs-vfs/src/listing.rs:36`), which are per-request 1 MiB caps rather than a process-wide byte ceiling.
- [new] crates/ironafs-budget/src/lib.rs:53 - Account	struct	1541..1685 | Thread-confined byte account holding a fixed ceiling, reserved byte cell, invalid-refund fault counter and `!Send`/`!Sync` marker. Compared with `Ledger` (`crates/ironafs-xdr/src/decode/ledger.rs:34`), which tracks a monotonic decode budget without refunds, and `ListingBudget` (`crates/ironafs-vfs/src/listing.rs:49`), which is an immutable page cap value.
- [new] crates/ironafs-budget/src/lib.rs:63 impl(Account) new	fn	1758..1971 | Const constructor that starts an empty `Account` for `ceiling` bytes without allocating. Top candidate `Frames::new` (`crates/ironafs-client/tests/it/vl_fs.rs:33`, score 80, cut 158) loads hex test fixtures, and `Stream::new` (`crates/ironafs-test-support/src/scripted/stream.rs:177`, score 80) initializes a scripted invalidation stream rather than a byte account.
- [new] crates/ironafs-budget/src/lib.rs:79 impl(Account) reserve	fn	2274..2705 | Checks addition overflow and ceiling bounds on `Account`, adds `bytes` to `reserved`, and returns an RAII `Reservation`. Top candidate `Account::reserved` (`crates/ironafs-budget/src/lib.rs:103`, score 60, cut 1) only reads the counter; `Ledger::reserve` (`crates/ironafs-xdr/src/decode/ledger.rs:79`, score 44) and `directory::reserve` (`crates/ironafs-proto/src/directory.rs:216`, score 43) allocate a `Vec` against a one-way decode budget with no refund receipt.
- [new] crates/ironafs-budget/src/lib.rs:97 impl(Account) ceiling	fn	2755..2836 | Const accessor returning the account's fixed byte ceiling. Top candidate `Account::reserved` (`crates/ironafs-budget/src/lib.rs:103`, score 40, cut 39) reads the mutable reserved byte cell, and `SortedMap::len` (`crates/ironafs-client/src/mount_tables/sorted_map.rs:20`, score 40) returns an entry count on a client map.
- [new] crates/ironafs-budget/src/lib.rs:103 impl(Account) reserved	fn	2887..2970 | Accessor reading the bytes currently charged to `Account`. Top candidate `Account::reserve` (`crates/ironafs-budget/src/lib.rs:79`, score 60, cut 42) charges bytes and returns a receipt, while `Account::refund` (`crates/ironafs-budget/src/lib.rs:113`, score 60) subtracts a returned charge.
- [new] crates/ironafs-budget/src/lib.rs:109 impl(Account) faults	fn	3050..3129 | Accessor reading the saturated count of invalid refunds on `Account`. Top candidate `Ledger::faults` (`crates/ironafs-test-support/src/scripted/ledger.rs:455`, score 80, cut 41) looks up per-binding layer faults in a test double's `BTreeMap`.
- [new] crates/ironafs-budget/src/lib.rs:113 impl(Account) refund	fn	3135..3374 | Private helper that subtracts `bytes` from `self.reserved` or leaves it unchanged and increments `self.faults` with saturation on underflow. Top candidates `Account::reserved` (`crates/ironafs-budget/src/lib.rs:103`, score 60) and `Account::faults` (`crates/ironafs-budget/src/lib.rs:109`, score 60) only read those cells without modifying them.
- [new] crates/ironafs-budget/src/lib.rs:140 - Reservation	struct	3880..4035 | `#[must_use]` non-`Clone`, non-`Send` receipt borrowing `Account` and refunding its bytes on drop. Top candidate `Reservation` (`crates/ironafs-xdr/src/decode/ledger.rs:25`, score 40) is a `Copy` trace record of requested bytes and a cap name for XDR decode hooks with no ownership or drop refund.
- [new] crates/ironafs-budget/src/lib.rs:148 impl(Reservation,<,'_,>) bytes	fn	4115..4192 | Const accessor returning the byte charge owned by a `Reservation`. Top candidate `Encoded::into_bytes` (`crates/ironafs-events/src/fit.rs:36`, score 86, cut 51) consumes an encoded event into a `Vec<u8>`, and `Slot::bytes` (`crates/ironafs-test-support/src/scripted/stream.rs:111`, score 80) computes an invalidation slot size estimate.
- [reuses] crates/ironafs-budget/src/lib.rs:154 impl(Drop,for,Reservation,<,'_,>) drop	fn	4232..4299 | Calls `Account::refund` (`crates/ironafs-budget/src/lib.rs:113`) to return `self.bytes` when a `Reservation` drops. Top candidate `Drop for Live` (`crates/ironafs-budget/tests/it/allocation.rs:155`, score 80, cut 79) updates the test observer's held capacity and checks release order rather than refunding an `Account`.
- [new] crates/ironafs-budget/src/lib.rs:161 - ReserveError	enum	4340..4534 | Two-variant refusal enum (`Busy`, `Overflow`) for `Account::reserve`. Compared with `VfsError` (`crates/ironafs-vfs/src/error.rs:35`) and `LimitError` (`crates/ironafs-events/src/limit.rs:30`); `ironafs-budget` is a leaf crate with no production dependencies and cannot depend on `VfsError`.
- [new] crates/ironafs-budget/src/lib.rs:169 impl(fmt,::,Display,for,ReserveError) fmt	fn	4577..4813 | Formats `ReserveError` variants as lowercase messages with no trailing period. Top candidate `Display for VfsError` (`crates/ironafs-vfs/src/error.rs:160`, score 98, cut 178) and `Display for LimitError` (`crates/ironafs-events/src/limit.rs:38`, score 95) use the same `formatter.write_str(match self { ... })` style for distinct error enums.
- [new] crates/ironafs-budget/src/tests.rs:9 - repeated_return_below_zero_counts_a_fault_without_refunding	fn	196..676 | Unit test calling `Account::new`, `Account::reserve`, private `Account::refund`, `Account::reserved`, and `Account::faults` to verify repeated underflowing refunds increment faults without reducing the charge. Top candidate `invalid_refunds_saturate_the_fault_count` (`crates/ironafs-budget/src/tests.rs:25`, score 45) starts `faults` at `usize::MAX - 1` to test saturation rather than repeated underflow counting.
- [new] crates/ironafs-budget/src/tests.rs:25 - invalid_refunds_saturate_the_fault_count	fn	678..1096 | Unit test setting `account.faults` to `usize::MAX - 1` and calling private `Account::refund` twice to verify the fault counter saturates at `usize::MAX` without reducing `reserved`. Top candidate `reservation_overflow_leaves_the_charge_intact` (`crates/ironafs-budget/tests/it/account.rs:55`, score 46) tests public `Account::reserve` addition overflow rather than private fault-count saturation.
- [new] crates/ironafs-budget/tests/it/account.rs:9 - process_ceiling_is_128_mib	fn	245..402 | Public-API test asserting `PROCESS_BYTES` equals `134_217_728` and `Account::new(PROCESS_BYTES).ceiling()` returns it. Compared with sibling tests in `crates/ironafs-budget/tests/it/account.rs` (`reservations_compete_for_one_ceiling` at line 37); no other test verifies the `PROCESS_BYTES` constant value.
- [new] crates/ironafs-budget/tests/it/account.rs:15 - overflowing_sum_is_out_of_range_even_above_the_ceiling	fn	404..788 | Public-API test checking on a small ceiling (`2`) that an overflowing sum returns `ReserveError::Overflow` rather than `ReserveError::Busy` while a representable over-ceiling request returns `ReserveError::Busy`. Top candidate `reservation_overflow_leaves_the_charge_intact` (`crates/ironafs-budget/tests/it/account.rs:55`, score 54) uses ceiling `usize::MAX` where `Busy` cannot occur.
- [new] crates/ironafs-budget/tests/it/account.rs:28 - reservation_error_display_names_each_refusal	fn	790..1029 | Public-API test checking the `Display` strings of `ReserveError::Busy` and `ReserveError::Overflow`. Compared with `added_errors_name_their_condition` (`crates/ironafs-vfs/src/error/tests.rs:116`), which checks `VfsError` display messages in `ironafs-vfs`.
- [new] crates/ironafs-budget/tests/it/account.rs:37 - reservations_compete_for_one_ceiling	fn	1031..1618 | Public-API test checking `Account::ceiling`, competing `Account::reserve` calls, `ReserveError::Busy` refusal, `Reservation::bytes`, drop refunds, and zero faults. Top candidate `zero_reservation_succeeds_at_the_ceiling` (`crates/ironafs-budget/tests/it/account.rs:68`, score 52, cut 1) tests only a zero-byte reservation at ceiling 0.
- [new] crates/ironafs-budget/tests/it/account.rs:55 - reservation_overflow_leaves_the_charge_intact	fn	1620..1974 | Public-API test checking on a `usize::MAX` ceiling that overflowing `Account::reserve(usize::MAX)` returns `ReserveError::Overflow`, leaves the existing charge intact, and refunds to zero on drop. Top candidate `overflowing_sum_is_out_of_range_even_above_the_ceiling` (`crates/ironafs-budget/tests/it/account.rs:15`, score 54) tests `Overflow`-over-`Busy` precedence on a ceiling of `2`.
- [new] crates/ironafs-budget/tests/it/account.rs:68 - zero_reservation_succeeds_at_the_ceiling	fn	1976..2240 | Public-API test checking that `Account::reserve(0)` succeeds on a zero-ceiling account and drops cleanly with zero faults. Top candidate `reservation_overflow_leaves_the_charge_intact` (`crates/ironafs-budget/tests/it/account.rs:55`, score 53, cut 1) tests addition overflow instead.
- [new] crates/ironafs-budget/tests/it/account.rs:78 - leaked_receipt_keeps_its_charge	fn	2242..2522 | Public-API test using `core::mem::forget` on a `Reservation` to verify that a leaked receipt keeps its charge without counting a fault. Top candidate `repeated_return_below_zero_counts_a_fault_without_refunding` (`crates/ironafs-budget/src/tests.rs:9`, score 40) exercises an invalid private refund rather than a leaked receipt.
- [new] crates/ironafs-budget/tests/it/allocation.rs:18 - Row	type	718..748 | Test-only 2-byte element alias (`[u8; 2]`) shared across `allocation`, `safety`, and `workload` tests. Top candidate `Row` (`crates/xtask/src/workflows/matrix.rs:13`, score 40) aliases a `BTreeMap` of workflow matrix dimensions.
- [new] crates/ironafs-budget/tests/it/allocation.rs:21 - Injection	enum	750..849 | Test-only allocator fault-injection enum (`Exact`, `Excess(usize)`, `Fail`) driving `Observer::allocate`. Compared with `crates/ironafs-test-support/src/lib.rs` and `crates/ironafs-xdr/tests/it/support.rs`; no existing helper injects allocator excess or failure.
- [new] crates/ironafs-budget/tests/it/allocation.rs:28 - Attempt	enum	851..1074 | Test-only record of an `Observer::allocate` attempt (`Returned` with requested, capacity and injected-excess bytes, or `Failed`). Compared with `Reservation` (`crates/ironafs-xdr/src/decode/ledger.rs:25`), which records only decode request size and cap name.
- [new] crates/ironafs-budget/tests/it/allocation.rs:40 - Refused	enum	1076..1190 | Test-only refusal enum separating `Charge(ReserveError)` from `Allocation` failure in `Storage::allocate` and `replace`. Compared with `OpenRefusal` (`crates/ironafs-client/src/owner.rs:66`), which classifies RPC open refusals.
- [new] crates/ironafs-budget/tests/it/allocation.rs:45 - BUSY	const	1192..1261 | Shared test constant for `Refused::Charge(ReserveError::Busy)` used in `safety.rs` and `workload.rs`. Compared with constants in `crates/ironafs-budget/tests/it/safety.rs` and `workload.rs`; no existing `Refused` constant exists.
- [new] crates/ironafs-budget/tests/it/allocation.rs:48 impl(From,<,ReserveError,>,for,Refused) from	fn	1305..1377 | Wraps `ReserveError` into `Refused::Charge` for `?` propagation in `Storage::allocate`. Top candidate `From<RpcError> for OpenRefusal` (`crates/ironafs-client/src/owner.rs:75`, score 40, cut 8) wraps an unrelated client RPC error enum.
- [new] crates/ironafs-budget/tests/it/allocation.rs:54 - Observer	struct	1456..1779 | Independent test allocation boundary tracking held capacity, attempts, last attempt, early-return and out-of-band capacity-change flags, peak unreconciled capacity, and an admitted-capacity callback against an `Account`. Compared with `Ledger` (`crates/ironafs-xdr/src/decode/ledger.rs:34`) and `crates/ironafs-test-support/src/lib.rs`; no existing test helper observes live `Vec` capacity and receipt release order.
- [new] crates/ironafs-budget/tests/it/allocation.rs:66 impl(<,'a,>,Observer,<,'a,>) new	fn	1809..2207 | Initializes an empty `Observer` bound to an `Account` and admitted-capacity callback. Top candidate `Draw::new` (`crates/ironafs-client/tests/it/script.rs:351`, score 57, cut 158) constructs a scripted RNG test double, and `Sizer::new` (`crates/ironafs-xdr/src/encode.rs:538`, score 53) initializes XDR encoding size state.
- [new] crates/ironafs-budget/tests/it/allocation.rs:80 impl(<,'a,>,Observer,<,'a,>) reconciled	fn	2213..2706 | Asserts no out-of-band capacity change or early receipt return occurred, `held == account.reserved()`, and `charged <= ceiling`. Top candidate `Model::assert_acks_sent` (`crates/ironafs-rx-lab/tests/it/listing/model.rs:214`, score 53, cut 22) asserts Rx ACK delivery in a lab listing test model.
- [new] crates/ironafs-budget/tests/it/allocation.rs:96 impl(<,'a,>,Observer,<,'a,>) allocate	fn	2712..4345 | Performs one `try_reserve_exact` allocation with optional injected excess or failure, checks full upfront charge coverage, records `peak_unreconciled` on excess capacity, and returns a `Live` drop guard. Top candidate `Storage::allocate` (`crates/ironafs-budget/tests/it/allocation.rs:173`, score 47) is its caller that reserves bytes before and excess after this boundary.
- [new] crates/ironafs-budget/tests/it/allocation.rs:148 - Live	struct	4349..4446 | Drop guard pairing one test allocation's held capacity and unreconciled excess with its `Observer`. Top candidate `Live` (`crates/ironafs-rx/src/acceptor.rs:76`, score 40) tracks an active incoming Rx call slot rather than an allocation guard.
- [new] crates/ironafs-budget/tests/it/allocation.rs:155 impl(Drop,for,Live,<,'_,>) drop	fn	4477..4735 | Checks on storage drop whether its receipt was already returned (`held - unreconciled > reserved`), sets `early_return` if so, and subtracts `self.capacity` from `observer.held`. Top candidate `Drop for Visit` (`crates/ironafs-xdr/src/encode.rs:515`, score 85, cut 79) latches an error on an unfinished XDR `Sizer` visit and restores the parent's positive flag, and `Drop for Storage` (`crates/ironafs-budget/tests/it/allocation.rs:227`, score 84) checks for out-of-band capacity growth before the `Vec` drops.
- [new] crates/ironafs-budget/tests/it/allocation.rs:164 - Storage	struct	4739..4991 | Test container holding `(Vec<Row>, Live)` ahead of `_requested` and `_excess` `Reservation` receipts so storage drops before receipts. Compared with `Observer` and `Live` in `allocation.rs`; no existing test container binds a `Vec` to two `Reservation` receipts.
- [reuses] crates/ironafs-budget/tests/it/allocation.rs:173 impl(<,'a,>,Storage,<,'a,>) allocate	fn	5020..5795 | Calls `Account::reserve`, `Observer::allocate`, a second `Account::reserve` for excess capacity, `Observer::reconciled`, and `on_admitted` to implement exact reservation and reconciliation for `safety.rs` and `workload.rs`. Top candidate `Observer::allocate` (`crates/ironafs-budget/tests/it/allocation.rs:96`, score 47) is the lower allocation boundary this method calls.
- [new] crates/ironafs-budget/tests/it/allocation.rs:195 impl(<,'a,>,Storage,<,'a,>) rows	fn	5801..5871 | Shared slice accessor returning `&[Row]` for `Storage`'s inner vector without exposing capacity-changing methods. Top candidate `Storage::rows_mut` (`crates/ironafs-budget/tests/it/allocation.rs:199`, score 56) is its mutable sibling, and `Inventory::rows` (`crates/xtask/src/reuse_report.rs:337`, score 40) builds reuse-report rows.
- [new] crates/ironafs-budget/tests/it/allocation.rs:199 impl(<,'a,>,Storage,<,'a,>) rows_mut	fn	5877..5963 | Mutable slice accessor returning `&mut [Row]` for in-place element updates without allowing vector reallocation. Top candidate `Storage::rows` (`crates/ironafs-budget/tests/it/allocation.rs:195`, score 56) is its shared-slice sibling.
- [new] crates/ironafs-budget/tests/it/allocation.rs:203 impl(<,'a,>,Storage,<,'a,>) capacity	fn	5969..6052 | Returns the slot capacity of `Storage`'s inner vector so callers can bound mutations without direct `Vec` access. Top candidate `SortedMap::capacity` (`crates/ironafs-client/src/mount_tables/sorted_map.rs:25`, score 80, cut 40) reports backing vector capacity on a client mount table in another crate.
- [new] crates/ironafs-budget/tests/it/allocation.rs:207 impl(<,'a,>,Storage,<,'a,>) insert	fn	6058..6221 | Asserts `len < capacity` using `Storage::rows` and `Storage::capacity` before inserting one `Row` at `index`, preventing unobserved vector growth. Top candidate `BindingState::insert_open` (`crates/ironafs-test-support/src/scripted/binding.rs:208`, score 60) inserts an open request into a `BTreeMap`, and `SortedMap::insert` (`crates/ironafs-client/src/mount_tables/sorted_map.rs:58`, score 42) performs key-based binary search in `ironafs-client`.
- [new] crates/ironafs-budget/tests/it/allocation.rs:212 impl(<,'a,>,Storage,<,'a,>) remove	fn	6227..6321 | Removes one `Row` at `index` from `Storage`'s inner vector in place without changing capacity. Top candidate `Run::forget` (`crates/ironafs-client/src/mount_tables/chains/tests/model.rs:92`, score 57, cut 8) decrements a chain-model node refcount and removes entries by random draw, and `SortedMap::remove` (`crates/ironafs-client/src/mount_tables/sorted_map.rs:69`, score 40) removes by key in `ironafs-client`.
- [new] crates/ironafs-budget/tests/it/allocation.rs:216 impl(<,'a,>,Storage,<,'a,>) extend	fn	6327..6499 | Asserts `rows` fits in remaining `Storage` capacity before appending with `extend_from_slice`, preventing unobserved reallocation. Top candidate `Writer::raw` (`crates/ironafs-sim/src/model/envelope.rs:355`, score 48) appends unchecked bytes to a simulator envelope `Vec<u8>`, and `Sink::put for Vec<u8>` (`crates/ironafs-events/src/sink.rs:18`, score 40) appends rendered event bytes.
- [new] crates/ironafs-budget/tests/it/allocation.rs:221 impl(<,'a,>,Storage,<,'a,>) fill_to_capacity	fn	6505..6620 | Resizes `Storage`'s inner vector to `self.capacity()` with `row` so resident pages are touched without growing capacity. Top candidate `Storage::capacity` (`crates/ironafs-budget/tests/it/allocation.rs:203`, score 44) only reads the vector's slot capacity.
- [new] crates/ironafs-budget/tests/it/allocation.rs:227 impl(Drop,for,Storage,<,'_,>) drop	fn	6656..6934 | Checks before `Storage`'s `Vec<Row>` drops whether its byte capacity drifted from `live.capacity` and sets `observer.capacity_changed` if an unobserved allocation occurred. Top candidate `Drop for Live` (`crates/ironafs-budget/tests/it/allocation.rs:155`, score 84, cut 79) runs after the `Vec` drops to check receipt release order and decrement `observer.held`, and `Drop for Visit` (`crates/ironafs-xdr/src/encode.rs:515`, score 84) latches an error on an unfinished XDR `Sizer` visit and restores the parent's positive flag.
- [reuses] crates/ironafs-budget/tests/it/allocation.rs:236 - replace	fn	6938..7359 | Calls `Storage::allocate`, `Storage::rows`, and `Storage::extend` to allocate a replacement while keeping the old storage alive, copy rows after reconciliation, and drop old storage on replacement. Top candidate `Models::replace` (`crates/ironafs-rx-lab/src/model.rs:428`, score 46) replaces a simulated fileserver object in the lab model.
- [reuses] crates/ironafs-budget/tests/it/allocation.rs:252 - admitted_samples_skip_refused_allocator_excess	fn	7361..8010 | Test calling `Observer::new`, `Storage::allocate`, and `Observer::reconciled` to verify that the `on_admitted` callback ignores refused allocator excess while `peak_unreconciled` records it. Top candidate `bounded_mutations_preserve_observed_capacity` (`crates/ironafs-budget/tests/it/allocation.rs:271`, score 40) exercises `Storage`'s bounded mutation methods instead of excess refusal.
- [new] crates/ironafs-budget/tests/it/allocation.rs:255 admitted_samples_skip_refused_allocator_excess sample	closure	7491..7542 | Local callback closure tracking the maximum admitted byte count reported to `Observer::new` in `admitted_samples_skip_refused_allocator_excess`. Compared with the peak-tracking callback inside `anonymous_memory_at_rest_and_fixture_peak` (`crates/ironafs-budget/tests/it/linux_memory.rs:46`), which also samples `/proc/self/smaps_rollup` above `resident_bytes`.
- [reuses] crates/ironafs-budget/tests/it/allocation.rs:271 - bounded_mutations_preserve_observed_capacity	fn	8012..8480 | Test calling `Observer::new`, `Storage::allocate`, `Storage::extend`, `Storage::insert`, `Storage::rows_mut`, `Storage::remove`, and `Observer::reconciled` to verify bounded mutations preserve observed capacity through drop. Top candidate `admitted_samples_skip_refused_allocator_excess` (`crates/ironafs-budget/tests/it/allocation.rs:252`, score 40) checks excess-refusal sampling rather than in-place mutations.
- [new] crates/ironafs-budget/tests/it/linux_memory.rs:14 - RESIDENT_ROWS	const	461..527 | Row count (`2_097_152` 2-byte rows, 4 MiB) for the touched resident buffer in the Linux anonymous-memory measurement test. Compared with `workload::CEILING` (`crates/ironafs-budget/tests/it/workload.rs:15`), which sets the 128-byte buffer-and-map test ceiling.
- [new] crates/ironafs-budget/tests/it/linux_memory.rs:16 - anonymous_kib	fn	529..1151 | Rewinds `/proc/self/smaps_rollup` into a 4 KiB stack buffer without allocating on the heap and parses the `Anonymous:` KiB value. Top candidate `group` (`crates/xtask/src/os/grammar.rs:1079`, score 40) parses Rust import groups; compared with `crates/ironafs-os/src/linux_dontdump/tests/kernel.rs:48`, which reads `VmFlags` from `/proc/self/smaps` via heap-allocated `read_to_string` in a separate crate.
- [reuses] crates/ironafs-budget/tests/it/linux_memory.rs:40 - anonymous_memory_at_rest_and_fixture_peak	fn	1153..2393 | Ignored Linux measurement test calling `anonymous_kib`, `workload::run` with `RESIDENT_ROWS`, and `workload::CEILING` to report process anonymous memory at rest and at admitted fixture peak alongside `/proc/sys/kernel/osrelease` (matching `measure_statx_times_with_clear_mask_bits` at `crates/ironafs-fuse/src/driver/mount_tests.rs:956`). Top candidate `ThisMachine::system` (`crates/xtask/src/cell/machine.rs:214`, score 40) only returns `std::env::consts::OS`.
- [new] crates/ironafs-budget/tests/it/safety.rs:11 - State	enum	292..401 | Six-slot index enum (`Node`, `Handle`, `Break`, `Request`, `Service`, `Suspect`) for the test safety owner's preallocated state storage. Top candidate `State` (`crates/ironafs-events/tests/it/limit.rs:106`, score 40) represents rate-limiter bucket states in `ironafs-events`.
- [new] crates/ironafs-budget/tests/it/safety.rs:20 - START	const	403..476 | Initial six-row state array loaded by `Owner::start`. Top candidate `START` (`crates/ironafs-crypto/tests/it/rfc4231.rs:17`, score 40) is a string header marker for RFC 4231 vectors.
- [new] crates/ironafs-budget/tests/it/safety.rs:21 - CONTROL_START	const	477..521 | Initial four-row control-workspace array loaded by `Owner::start` for audit, epoch, and terminal slots. Compared with sibling `START` (`crates/ironafs-budget/tests/it/safety.rs:20`), which initializes the six-row state workspace.
- [new] crates/ironafs-budget/tests/it/safety.rs:24 - Control	enum	523..617 | Four-slot index enum (`AuditQueue`, `AuditGap`, `Epoch`, `Terminal`) for the test safety owner's preallocated control workspace. Compared with sibling `State` (`crates/ironafs-budget/tests/it/safety.rs:11`), which indexes the separate state workspace.
- [new] crates/ironafs-budget/tests/it/safety.rs:31 - Owner	struct	619..689 | Minimal test-only owner wrapping two preallocated `Storage<'a>` workspaces (`state` and `control`) for ceiling-pressure safety tests. Top candidate `Owner` (`crates/ironafs-client/src/owner.rs:97`, score 40) is the full client protocol owner, and `Owner` (`crates/ironafs-test-support/src/wipe/tests.rs:199`, score 40) wraps a byte slice for wipe drop-order tests.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:37 impl(<,'a,>,Owner,<,'a,>) start	fn	716..1160 | Calls `Storage::allocate` (`crates/ironafs-budget/tests/it/allocation.rs:173`) and `Storage::extend` to preallocate both the `START` state and `CONTROL_START` control workspaces before admitting work. Top candidate `StorePath::new` (`crates/ironafs-cache/src/store_path.rs:90`, score 60, cut 19) only constructs a two-field cache path struct.
- [new] crates/ironafs-budget/tests/it/safety.rs:49 impl(<,'a,>,Owner,<,'a,>) control	fn	1166..1256 | Reads one `Control` slot from `Owner`'s preallocated control workspace. Top candidate `Owner::control_mut` (`crates/ironafs-budget/tests/it/safety.rs:53`, score 48) returns a mutable reference to the same slot, and `msghdr::control` (`crates/ironafs-os/src/linux_fdpass/abi/gnu.rs:77`, score 40) returns a raw POSIX control-buffer pointer.
- [new] crates/ironafs-budget/tests/it/safety.rs:53 impl(<,'a,>,Owner,<,'a,>) control_mut	fn	1262..1374 | Returns a mutable reference to one `Control` slot in `Owner`'s preallocated control workspace for in-place updates. Top candidate `Owner::control` (`crates/ironafs-budget/tests/it/safety.rs:49`, score 48) returns the slot by value.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:57 impl(<,'a,>,Owner,<,'a,>) audit	fn	1380..1604 | Calls `Owner::control` and `Owner::control_mut` (`crates/ironafs-budget/tests/it/safety.rs:49`, `:53`) to fill `Control::AuditQueue` or increment `Control::AuditGap` in place without allocating. Top candidate `Owner::advance_epoch` (`crates/ironafs-budget/tests/it/safety.rs:65`, score 72, cut 78) only increments `Control::Epoch`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:65 impl(<,'a,>,Owner,<,'a,>) advance_epoch	fn	1610..1695 | Calls `Owner::control_mut` (`crates/ironafs-budget/tests/it/safety.rs:53`) to increment `Control::Epoch` in place without allocating. Top candidate `Owner::audit` (`crates/ironafs-budget/tests/it/safety.rs:57`, score 72, cut 78) branches between `Control::AuditQueue` and `Control::AuditGap`.
- [new] crates/ironafs-budget/tests/it/safety.rs:69 impl(<,'a,>,Owner,<,'a,>) record_fallback_suspicion	fn	1701..1974 | Marks one server or all servers in `State::Suspect` in place without allocating when a break cannot be staged. Top candidate `Walk::generics` (`crates/xtask/src/os/grammar.rs:1706`, score 44) checks Rust generic parameter names in `xtask`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:78 impl(<,'a,>,Owner,<,'a,>) suspects	fn	1980..2048 | Calls `Owner::state` (`crates/ironafs-budget/tests/it/safety.rs:90`) to read the `State::Suspect` slot. Compared with `Owner::control` (`crates/ironafs-budget/tests/it/safety.rs:49`), which reads from the separate control workspace.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:82 impl(<,'a,>,Owner,<,'a,>) send_ack	fn	2054..2136 | Calls `Owner::control_mut` (`crates/ironafs-budget/tests/it/safety.rs:53`) to record a transport acknowledgement in byte 0 of `Control::Terminal` without allocating. Top candidate `Owner::send_refusal` (`crates/ironafs-budget/tests/it/safety.rs:86`, score 90, cut 78) records a refusal in byte 1 of `Control::Terminal` instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:86 impl(<,'a,>,Owner,<,'a,>) send_refusal	fn	2142..2228 | Calls `Owner::control_mut` (`crates/ironafs-budget/tests/it/safety.rs:53`) to record a refusal reply in byte 1 of `Control::Terminal` without allocating. Top candidate `Owner::send_ack` (`crates/ironafs-budget/tests/it/safety.rs:82`, score 90, cut 78) records a transport acknowledgement in byte 0 of `Control::Terminal` instead.
- [new] crates/ironafs-budget/tests/it/safety.rs:90 impl(<,'a,>,Owner,<,'a,>) state	fn	2234..2320 | Reads one `State` slot from `Owner`'s preallocated state workspace. Top candidate `Model::state` (`crates/ironafs-events/tests/it/limit.rs:88`, score 40) computes GCRA rate-limiter bucket state.
- [new] crates/ironafs-budget/tests/it/safety.rs:94 impl(<,'a,>,Owner,<,'a,>) forget	fn	2326..2416 | Clears `State::Node` in place without allocating. Top candidate `Owner::close` (`crates/ironafs-budget/tests/it/safety.rs:98`, score 82, cut 90) clears `State::Handle` for the separate handle-close operation.
- [new] crates/ironafs-budget/tests/it/safety.rs:98 impl(<,'a,>,Owner,<,'a,>) close	fn	2422..2513 | Clears `State::Handle` in place without allocating. Top candidate `Owner::forget` (`crates/ironafs-budget/tests/it/safety.rs:94`, score 82, cut 85) clears `State::Node`, and `FrontStream::close` (`crates/ironafs-sim/src/model/front.rs:108`, score 80) closes a simulator stream.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:102 impl(<,'a,>,Owner,<,'a,>) record_break	fn	2519..2648 | Marks suspicion in `State::Break` in place and calls `Owner::acknowledge_break` (`crates/ironafs-budget/tests/it/safety.rs:107`). Top candidate `Owner::acknowledge_break` (`crates/ironafs-budget/tests/it/safety.rs:107`, score 87, cut 79) asserts suspicion precedes acknowledgement and sets the acknowledgement byte.
- [new] crates/ironafs-budget/tests/it/safety.rs:107 impl(<,'a,>,Owner,<,'a,>) acknowledge_break	fn	2654..2905 | Asserts suspicion is already set in `State::Break` before setting the acknowledgement byte in place. Top candidate `Owner::record_break` (`crates/ironafs-budget/tests/it/safety.rs:102`, score 87, cut 78) is its caller that records suspicion first.
- [new] crates/ironafs-budget/tests/it/safety.rs:116 impl(<,'a,>,Owner,<,'a,>) cancel	fn	2911..3004 | Clears `State::Request` in place without allocating. Top candidate `Owner::forget` (`crates/ironafs-budget/tests/it/safety.rs:94`, score 82, cut 82) clears `State::Node` instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:120 impl(<,'a,>,Owner,<,'a,>) shutdown	fn	3010..3173 | Calls `Owner::forget`, `Owner::close`, and `Owner::cancel`, then clears `State::Service` in place to drain the node, handle, request and service slots without allocating (`State::Break` and `State::Suspect` stay as they are). Top candidate `Owner::forget` (`crates/ironafs-budget/tests/it/safety.rs:94`, score 82, cut 79) clears only `State::Node`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:129 - at_ceiling	fn	3177..4324 | Shared test harness calling `Observer::new`, `Owner::start`, `Storage::allocate`, and `Observer::reconciled` to fill the ceiling over `START` and `CONTROL_START`, check `BUSY` refusal and pinned-node retention, run a safety action with zero allocation attempts, and verify clean teardown. Top candidate `zero_reservation_succeeds_at_the_ceiling` (`crates/ironafs-budget/tests/it/account.rs:68`, score 48, cut 1) tests only `Account::reserve(0)`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:162 - forget_at_ceiling_releases_node	fn	4326..4485 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::forget`, and `Owner::state` to verify node release at the ceiling without allocating. Top candidate `close_at_ceiling_releases_handle` (`crates/ironafs-budget/tests/it/safety.rs:170`, score 64, cut 1) tests `Owner::close` on `State::Handle`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:170 - close_at_ceiling_releases_handle	fn	4487..4648 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::close`, and `Owner::state` to verify handle release at the ceiling without allocating. Top candidate `forget_at_ceiling_releases_node` (`crates/ironafs-budget/tests/it/safety.rs:162`, score 64, cut 1) tests `Owner::forget` on `State::Node`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:178 - break_at_ceiling_records_suspicion_before_acknowledging	fn	4650..4840 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::record_break`, and `Owner::state` to verify break handling records suspicion before acknowledging at the ceiling without allocating. Top candidate `unstaged_break_marks_suspicion_in_place_at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:245`, score 51) tests fallback suspect marking when a break cannot be staged.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:186 - cancel_at_ceiling_clears_request	fn	4842..5005 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::cancel`, and `Owner::state` to verify request cancellation at the ceiling without allocating. Top candidate `forget_at_ceiling_releases_node` (`crates/ironafs-budget/tests/it/safety.rs:162`, score 56, cut 1) tests `Owner::forget` instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:194 - shutdown_at_ceiling_drains_existing_state	fn	5007..5270 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::shutdown`, and `Owner::state` to verify shutdown drains the node, handle, request and service slots at the ceiling without allocating. Top candidate `forget_at_ceiling_releases_node` (`crates/ironafs-budget/tests/it/safety.rs:162`, score 40) tests only `Owner::forget`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:204 - startup_refusal_leaves_no_safety_charge	fn	5272..5935 | Calls `Observer::new`, `Owner::start`, and `Observer::reconciled` to verify that ceiling refusal (`BUSY` with zero attempts) and injected allocation failure on the first startup workspace leave no safety charge. Top candidate `second_workspace_failure_returns_the_first_workspace_charge` (`crates/ironafs-budget/tests/it/safety.rs:271`, score 50) lets the first workspace succeed and fails the second.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:225 - full_audit_queue_records_gap_at_ceiling	fn	5937..6283 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::audit`, and `Owner::control` to verify a full audit queue counts gaps in place at the ceiling without allocating. Top candidate `epoch_advances_at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:237`, score 54, cut 1) tests `Owner::advance_epoch` on `Control::Epoch`.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:237 - epoch_advances_at_ceiling	fn	6285..6450 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::advance_epoch`, and `Owner::control` to verify epoch advancement succeeds in place at the ceiling without allocating. Top candidate `full_audit_queue_records_gap_at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:225`, score 54, cut 1) tests `Owner::audit` queue overflow instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:245 - unstaged_break_marks_suspicion_in_place_at_ceiling	fn	6452..6741 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::record_fallback_suspicion`, and `Owner::suspects` to verify an unstaged break marks one server or all servers suspect in place at the ceiling without allocating. Top candidate `break_at_ceiling_records_suspicion_before_acknowledging` (`crates/ironafs-budget/tests/it/safety.rs:178`, score 51) tests staged break suspicion and acknowledgement.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:255 - transport_ack_uses_startup_room_at_ceiling	fn	6743..6923 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::send_ack`, and `Owner::control` to verify a transport acknowledgement uses preallocated terminal room at the ceiling without allocating. Top candidate `refusal_uses_startup_room_at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:263`, score 66) tests `Owner::send_refusal` instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:263 - refusal_uses_startup_room_at_ceiling	fn	6925..7103 | Calls `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), `Owner::send_refusal`, and `Owner::control` to verify a refusal reply uses preallocated terminal room at the ceiling without allocating. Top candidate `transport_ack_uses_startup_room_at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:255`, score 66) tests `Owner::send_ack` instead.
- [reuses] crates/ironafs-budget/tests/it/safety.rs:271 - second_workspace_failure_returns_the_first_workspace_charge	fn	7105..7931 | Calls `Observer::new`, `Owner::start`, and `Observer::reconciled` to verify that ceiling refusal (`BUSY`) or allocation failure on the second startup workspace unwinds and refunds the first workspace's charge. Top candidate `startup_refusal_leaves_no_safety_charge` (`crates/ironafs-budget/tests/it/safety.rs:204`, score 50) fails on the first startup workspace before any charge is kept.
- [new] crates/ironafs-budget/tests/it/workload.rs:14 - SEED	const	455..485 | Fixed deterministic seed (`0x0006_33a2`) for the budget buffer-and-map property run. Top candidate `SEED` (`crates/ironafs-client/src/mount_tables/chains/tests/model.rs:20`, score 40) seeds the client crossing-chain table model in another crate.
- [new] crates/ironafs-budget/tests/it/workload.rs:15 - CEILING	const	486..524 | 128-byte fixture ceiling shared by `workload::exercise` and `linux_memory::anonymous_memory_at_rest_and_fixture_peak`. Top candidate `LINUX_O_EXCL` (`crates/ironafs-fuse/src/driver/convert.rs:63`, score 60, cut 1) shares only the numeric value `128` (`0o200`) for a Linux open flag.
- [new] crates/ironafs-budget/tests/it/workload.rs:16 - KEYS	const	525..548 | Maximum distinct key count (`16`) for the workload's sorted map fixture. Top candidate `POSITION_BITS` (`crates/ironafs-client/src/mount_tables/listing.rs:13`, score 60, cut 20) shares only the numeric value `16` for a listing cookie bit-width.
- [new] crates/ironafs-budget/tests/it/workload.rs:19 - Action	enum	550..696 | Generated workload action enum (`Buffer`, `Put`, `Remove`, `Compact`, `FreeBuffer`) for the seeded byte-account property test. Top candidate `Action` (`crates/ironafs-client/tests/it/refusals.rs:20`, score 40) drives client protocol refusal actions.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:27 - script	fn	698..1497 | Uses `ironafs_test_support::Source` (`mark_label`, `usize_in`, `u8`) to generate 1..=64 `Action` steps with injected allocation failures and excess capacity. Top candidate `planted::script` (`crates/xtask/src/prepush/tests.rs:435`, score 48) writes executable shell scripts in `xtask` tests.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:48 - put	fn	1499..2170 | Calls `replace` (`crates/ironafs-budget/tests/it/allocation.rs:236`), `Storage::rows`, `Storage::rows_mut`, `Storage::capacity`, and `Storage::insert` to maintain a sorted `Row` map with capped doubling growth (`1..=KEYS`); cannot reuse `SortedMap` (`crates/ironafs-client/src/mount_tables/sorted_map.rs:9`) because `ironafs-budget` is a leaf crate and `put` routes allocations through `Observer` with injected faults. Top candidate `Count::put` (`crates/ironafs-events/src/sink.rs:36`, score 44, cut 5) counts sink bytes in `ironafs-events`.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:71 - forced_transitions	fn	2172..4206 | Calls `replace`, `put`, `Storage::extend`, and `Observer::reconciled` to force excess reconciliation, initial `BUSY` refusal without allocation, allocation failure, excess-refusal unwind, failed map growth, and growth recovery before each generated script. Compared with `at_ceiling` (`crates/ironafs-budget/tests/it/safety.rs:129`), which tests ceiling-pressure safety operations rather than growth and replacement refusals.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:139 - exercise	fn	4208..7396 | Calls `Observer::new`, `Storage::allocate`, `Storage::fill_to_capacity`, `forced_transitions`, `replace`, `put`, `Storage::extend`, `Storage::remove`, and `Observer::reconciled` to run a generated action script against an expected-map oracle and return peak unreconciled capacity. Top candidate `reservations_compete_for_one_ceiling` (`crates/ironafs-budget/tests/it/account.rs:37`, score 40) tests only direct `Account::reserve` calls without containers or scripts.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:225 - run	fn	7398..7864 | Calls `ironafs_test_support::Property::new`, `.seed(SEED)`, `.require_label`, and `.check(script, ...)` to run `exercise` with `resident_rows` and `on_admitted` for both `seeded_buffer_and_map_keep_usable_capacity_charged` and `linux_memory::anonymous_memory_at_rest_and_fixture_peak`, returning peak unreconciled bytes. Top candidate `sched::run` (`crates/ironafs-sim/src/sched.rs:425`, score 46, cut 73) executes a simulator scenario incarnation.
- [reuses] crates/ironafs-budget/tests/it/workload.rs:238 - seeded_buffer_and_map_keep_usable_capacity_charged	fn	7866..7973 | Test entry point calling `run(0, &|_| {})` (`crates/ironafs-budget/tests/it/workload.rs:225`) and asserting unreconciled peak capacity exceeds `CEILING` so the seeded property test shares its runner with `linux_memory.rs`. Compared with `anonymous_memory_at_rest_and_fixture_peak` (`crates/ironafs-budget/tests/it/linux_memory.rs:40`), which calls the same `run` with `RESIDENT_ROWS` and a procfs peak sampler.
- [new] crates/ironafs-vfs/src/error.rs:198 impl(From,<,crate,::,ReserveError,>,for,VfsError) from	fn	7728..7927 | Maps `ReserveError::Busy` to `VfsError::Busy` and `ReserveError::Overflow` to `VfsError::OutOfRange` per the byte-account contract. Top candidate `From<ReserveError> for Refused` (`crates/ironafs-budget/tests/it/allocation.rs:48`, score 40, cut 8) wraps `ReserveError` directly into a test-only refusal enum.
- [new] crates/ironafs-vfs/src/error/tests.rs:147 - reservation_errors_map_to_vfs_errors	fn	4687..4916 | Unit test checking `VfsError::from` on `ReserveError::Busy` and `ReserveError::Overflow`. Compared with sibling tests in `crates/ironafs-vfs/src/error/tests.rs` (`out_of_range_reaches_applications_as_invalid_argument`, `token_errors_say_which_token_failure`), which check `VfsError::surface` and `Display` strings.
- [extends] crates/xtask/src/deps.rs:49 - CRATES	const	1383..2692 | Extends `CRATES` with `("ironafs-budget", Kind::Pure)` so `check-deps` and `pure::matrix::pure_list` classify `ironafs-budget` as a pure crate, matching sibling `Kind::Pure` rows (`ironafs-vfs`, `ironafs-time`, `ironafs-xdr`).
- [extends] crates/xtask/src/deps.rs:100 - RX_MAY_USE	const	3248..3364 | Extends `RX_MAY_USE` with `"ironafs-budget"` alongside `"ironafs-xdr"`, `"ironafs-time"`, and `"ironafs-crypto"` so `ironafs-rx` may depend on the leaf byte account.
- [extends] crates/xtask/src/deps.rs:165 - THIRD_PARTY	const	5980..6839 | Extends `THIRD_PARTY` with `("ironafs-budget", &[])`, matching every other pure crate's empty third-party allowance.
- [extends] crates/xtask/src/deps.rs:444 impl(Rule) text	fn	13567..16685 | Extends `Rule::text`'s `Self::RxKnowsAfs` arm to name `ironafs-budget` alongside `ironafs-xdr`, `ironafs-time`, and `ironafs-crypto`, matching `RX_MAY_USE`. Top candidate `ErrorKind::text` (`crates/ironafs-xdr/src/error.rs:80`, score 80, cut 28) formats XDR codec error kinds.
- [extends] crates/xtask/src/deps.rs:516 impl(fmt,::,Display,for,Violation) fmt	fn	16927..26008 | Extends `Display for Violation`'s `DependencyScope::Production` arm to cite `"process byte account, section 2.3"` for `"ironafs-budget"` while keeping `"XDR specification, section 3, point 6"` for `"ironafs-xdr"`. Top candidates `Display for Violation` in `crates/xtask/src/grants.rs:85` (score 120, cut 178) and `crates/xtask/src/pure.rs:242` (score 120) format unrelated checker violation enums.
- [extends] crates/xtask/src/deps.rs:1115 - dependency_table_violations	fn	41518..42641 | Extends `dependency_table_violations` to enforce `DependencyScope::Production` on `"ironafs-budget"` alongside `"ironafs-xdr"`, reusing the same `metadata::declarations` loop. Top candidates `lint_violations` (`crates/xtask/src/deps.rs:979`, score 56) and `edition_violations` (`crates/xtask/src/deps.rs:1166`, score 56) check manifest lints and editions instead of dependency tables.
- [extends] crates/xtask/src/deps/self_test.rs:1429 - clean	fn	42449..45022 | Extends `deps::self_test::clean` with `ironafs-budget` (no production dependencies, `ironafs-test-support` dev-dependency) and the `ironafs-vfs -> ironafs-budget` edge so the clean fixture matches the workspace graph. Top candidate `pure::self_test::clean` (`crates/xtask/src/pure/self_test.rs:79`, score 88, cut 7) constructs a smaller fixture for `check-pure`.
- [extends] crates/xtask/src/deps/self_test.rs:1702 - CASES	const	52772..110327 | Extends `deps::self_test::CASES` with `"ironafs-budget with a production dependency"` asserting `Violation::DependencyTable` with `DependencyScope::Production`, matching neighbouring planted cases. Top candidate `CASES` (`crates/ironafs-crypto/src/hmac256/rfc4231.rs:4`, score 40, cut 8) holds RFC 4231 HMAC test vectors.
- [extends] crates/xtask/src/deps/tests.rs:96 - crate_table_names_every_crate_of_the_architecture_once	fn	3182..4788 | Extends the expected architecture crate list with `"ironafs-budget"`, matching `deps::CRATES`. Top candidate `group_operand` (`crates/xtask/src/os/contract.rs:1475`, score 40) checks OS contract operand names.
- [reuses] crates/xtask/src/deps/tests.rs:842 - budget_is_a_leaf_reachable_through_vfs_and_rx	fn	28841..29598 | Calls `workspace`, `graph_violations_of`, and `edge` in `crates/xtask/src/deps/tests.rs` to verify `ironafs-fuse -> ironafs-vfs -> ironafs-budget` and `ironafs-rx -> ironafs-budget` pass while a planted `ironafs-budget -> ironafs-cache` edge reports `Rule::LayerBypassesCore`. Top candidate `graph_violations_refuse_a_layer_on_ironafs_time_but_not_through_vfs_or_crypto` (`crates/xtask/src/deps/tests.rs:516`, score 50) tests `ironafs-time` reachability instead.
- [extends] crates/xtask/src/pure/matrix/tests.rs:25 - pure_list_names_the_fourteen_crates_of_c4_point_1	fn	682..1015 | Renames and extends the removed `pure_list_names_the_thirteen_crates_of_c4_point_1` (`crates/xtask/src/pure/matrix/tests.rs:25` in base), updating the expected `pure_list()` count from 13 to 14 and checking `"ironafs-budget"`.

## What is owed

- **Idle service loop and first kept answers (criteria 3–5).** Composition
  creates the live account and shares it with core and driver. Rx and the
  other owners in the [charge inventory](../memory-charge-inventory.md)
  wire in their charges and startup reserves. Convert opaque maps and the
  pending-token set to capped storage. Charge old and new allocations
  through growth, keep retained capacity charged on failure, and publish
  related table changes only after all reservations succeed. Wire capped
  admission and eviction for kept answers, and preserve pinned nodes.
- **Live safety under pressure (criterion 5).** Exercise real forget
  batches, both release paths, interrupt and cancel, transport ACK and
  refusal, break and reset suspicion before reply or discard, the in-place
  fallback and shutdown. Size the open Rx and core safety layouts. The
  audit owner owes the queue and gap frame. The IPC binding owes epoch
  delivery, its output reserve and cross-thread receipt ownership.
- **Completion and process memory (criterion 6 and case A4).** During
  encode, refusal, cancellation and close, dispose of the completion before
  settlement or core end. Keep the core workspace charged until settlement
  or teardown and the driver's copy charged until write or discard. A
  transfer that settles first must keep the receipt with the buffer and
  needs its own reviewed evidence. Measure complete-client anonymous RSS
  at rest and at peak, and report the observed allowance above the account.

Drafted by codex:gpt-6.2-sol and completed by claude-code:claude-opus-5-6 for the maintainer.
