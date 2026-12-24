<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Opaque reference HMAC

Class S specification for [#77 part (b)](https://github.com/ironafs/ironafs/issues/77),
on base `50859e62f796b062c727c054524a22dacdcfcbc4`.
The design supplied as converged has SHA-256
`3aaa3008796f4b95bb52b05273b798a382bf7eda1cec77374120c1992c53994e`.
The [specification](../specs/opaque-reference-hmac.md) carries D4's
place list and security requirements. [ADR 0004 C5 and O28](../adr/0004-architecture.md)
and [ADR 0005 row and sheet 24](../adr/0005-ironafs-os.md#2-the-closed-list)
govern custody, injection and erasure.

## Decisions

| Date | Decision on #77 |
|---|---|
| 2026-11-22 | Carry RFC 4231's values in IronAFS's own fixture format, citing the RFC. No NIST CAVP files enter the tree. |
| 2026-12-21 | P2. Put both wipe helpers in test support from first use. Approve the first-party `ironafs-os` development edge under rule 21. The controller runs the dependency checklist when adding that edge. |
| 2026-12-21 | P3. Require independent synthetic vectors and both published HMAC conformance sets, with intake material for each. |
| 2026-12-21 | P4. Record assembly evidence per shipping target. The separate assembly gates block shipping on macOS Arm64 and Windows x64 and Arm64 until their evidence exists. |
| 2026-12-21 | P5. Allow the one RFC 4231 test-only data child, with integration integrity and private computation checks on the same revision. |

## Status and evidence

- INSPECTED: design pin, applicable ADR text, specification template and
  neighbouring behaviour specifications.
- EXECUTED (2026-12-21): the controller checked editions E53 and E78–E80.
  Specification §13 and the edition register record the results.
- MISSING: verification of the exact repository specification under its
  class and the merge that gives it reviewed status. The design's
  convergence and the dated owner decisions precede that promotion.
- PROPOSED: implementation evidence in specification §§9–10.
  Native runs, release assembly and code review belong to the
  implementation record.

## Conformance intake

The controller read RFC 4231 §§4.2–4.8 and transcribed the seven cases.
The controller checked the tags using OpenSSL 4.1.1 and Perl
Digest::SHA 6.02. Codex independently extracted and checked the
values from those sections on 2026-12-21. After writing the sole data
module, Codex compared case number, key, message, output width and
expected tag. All 35 fields agreed. Editorial erratum 3853 affects
the key label only.
[RFC 4231 intake](../../crates/ironafs-crypto/tests/conformance/ietf-rfc4231/SOURCE.md)

The controller pinned the unmodified Wycheproof file and checked its
Apache-2.0 terms. The full inventory admits 54 generation cases, with
108 verification-only cases and 12 other key widths skipped.
[Wycheproof intake](../../crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/SOURCE.md)

On 2026-12-21, the working change on `c55a9c21` passed all eight
integration integrity and parser checks in debug and release on
macOS 27.2.1 Arm64 before the computation runs. In both profiles,
RFC cases 1–7 and Wycheproof generation cases 1–27 and 82–108
failed their one-shot and streaming tag comparisons against the
all-zero stub. The three seeded computation tests failed as expected.

## Design review

The design was written before code by `codex:gpt-6.3-astra` (effort
xhigh, Codex CLI) from #77's contract. The contract text is
`claude-code:claude-opus-5-5`'s. The security family, reserved before the
design was assigned, is Gemini. B, M and m denote blockers, majors and
minors.

| Round and design | Seat, served model, effort and route | Verdict (B/M/m) | New B/M from preceding fix | Quota headroom |
|---|---|---|---|---|
| R1, v1 (`8a8b9b32`) | First review, `gemini:gemini-4-neon-high`, high, Antigravity CLI, repository access at `50859e62` | FAIL 0/3/4 (uncalibrated on IronAFS) | — | not reported |
| R1, v1 | Focused pass (key material and its wipe), `glm:glm-5.4`, high, read-only | PASS 0/0/0 | — | not reported |
| At source, v1 | Finding check, `codex:gpt-6.2-sol`, high, read-only, Codex CLI | F3 holds; F1, F2, F4, F5 and F7 hold in part; F6 does not hold | — | not reported |
| R2, v2 (`c6e6ba8c`) | Verification, `gemini:gemini-4-neon-high`, high | FAIL 0/1/0 (uncalibrated on IronAFS) | 1 of 1 | not reported |
| R2, v2 | Focus re-check, `glm:glm-5.4`, high, read-only | PASS 0/0/2 | — | not reported |
| R3, v3 (`ea4472e0`) | Verification, `gemini:gemini-4-neon-high`, high | PASS 0/0/1 (uncalibrated on IronAFS) | 0 | not reported |
| R3, v3 | Minor verification, `glm:glm-5.4`, high, read-only | PASS 0/0/0 | 0 | not reported |

Findings and dispositions:

- F1 (major, kind: correctness): the private core lacked RFC 2104's
  hashing of keys longer than the block. Fixed in round 1: K0 is derived
  for every key length inside listed storage; the public constructor stays
  32 bytes.
- F2 (major, kind: contract): a test-only address callback shipped in the
  public `Wipe`. Fixed in round 1: removed; the private field checks moved
  to unit tests with no shipped surface.
- F3 (major, kind: missing mechanism): the registration and erase logs had
  no common order. Fixed in round 1: one ordered event log.
- F4 to F5, F7 (minor): the purpose-table emptiness guard, the corpus scan
  outcome and stale citations. Fixed in round 1.
- F6 (minor): refuted. Coding standards rule 21 requires the owner's
  decision and the checklist for every dependency, first-party included
  (`docs/coding-standards.md` rule 21).
- N1 (major, origin: fix round 1, kind: contract): published values were
  placed in `src/` against the corpus rules of `docs/specs/README.md`.
  Fixed in round 2: Wycheproof stays unmodified under `tests/conformance/`;
  RFC 4231 has the one transcription P5 allows.
- G1, G2 (minor): the key's destructor had no address check, and an empty
  caller slice met the nonempty-range rule. Fixed in round 2.
- P5 citation (minor): widened after round 3 (design v4, `3aaa3008`),
  then stopped under the stop rule.

Convergence: the first-review seat's blocker and major count went 3, 1, 0.
Two fix rounds were used; none past the second. The design gate's owner
decisions are in "Decisions" above.

## Implementation

Test-first, one commit per step of the design's order, implementer
`codex:gpt-6.2-sol` (effort high, Codex CLI, web search disabled):
T1 `cb5a0cb0`, T2 `7edd819b`, T3 `c55a9c21`, T4 `311834a7`, T5
`067b3ec6`, T6 `b430e2a5`, T7 `388421fd`, T8 `42e3a935`, T9 `d61f07c8`;
`40315340` adds `.gitleaksignore`. Each red step failed on a compiling
wrong answer before its green step.

- A first T1 run was voided and redone in a fresh session. Its web
  search returned RFC 2104's appendix of sample code into its context,
  which this change's clean-room rule excludes. That run wrote only
  specification text, which was discarded unread; the session was never
  resumed. Every later run had web search disabled. The design author's
  session read the standards' prose and none of that appendix.
- During the edition checks, the controller read RFC 2104's errata
  listing for metadata. One entry (erratum 501, against the appendix)
  quotes one corrected line of the appendix's sample code, which reached
  the controller's context. The controller writes no implementation
  code, and no lane was given that page; the RFC text itself was not
  fetched for the checks.
- The seeded HMAC file was made by the controller outside the cargo
  graph (`GENERATION.md`). The RFC 4231 transcription was read twice
  independently and both readings agreed on all 35 fields.
- EXECUTED at `d61f07c8` on macOS Arm64: `cargo xtask check` (all checks,
  `cargo deny` included); `cargo nextest run -p ironafs-crypto --release`
  79 of 79.
- EXECUTED: gitleaks over the outgoing commits. Its 64 `generic-api-key`
  matches are the published `key` fields of the unmodified Wycheproof
  file; they are listed by fingerprint in `.gitleaksignore`.

## Consistency pass

Commit: 2ac37c7ab5ced57d012461a19af4c83d83a9fb6a

- [new] crates/ironafs-crypto/src/hmac256.rs:14 - KeyStorage	struct	288..372 | Crate-internal fixed-size boxed 32-byte key custody struct with an injected eraser; no candidates listed; compared sha256.rs:88 State and opaque_reference_hmac.rs:30 Key, neither of which owns a heap-allocated key slice with Drop erasure.
- [departure] crates/ironafs-crypto/src/hmac256.rs:20 impl(KeyStorage) allocate	fn	396..538 | Allocates a single zeroed 32-byte key box for KeyStorage; distinct type and layout from Core::allocate (hmac256.rs:68, 101, allocates three 64-byte pad boxes and two sha256::State boxes) and opaque_reference_hmac.rs:24 Wipe::new (40).
- [new] crates/ironafs-crypto/src/hmac256.rs:27 impl(KeyStorage) load	fn	544..642 | Copies a 32-byte key directly into KeyStorage's pre-allocated box; compared the five 40-score load functions in xtask (definition.rs:944, state.rs:415, fixture.rs:346, metadata.rs:146, tree.rs:234; cut=1), all unrelated file/workspace loaders.
- [departure] crates/ironafs-crypto/src/hmac256.rs:33 impl(Drop,for,KeyStorage) drop	fn	677..752 | Rust requires a separate Drop impl per type; erases place K (`self.bytes`) via `self.erase`, whereas Core::drop (hmac256.rs:48, 112) wipes nine computation places and the 80-score Drop impls (harness.rs:403, held.rs:24, linux_dontdump.rs:94, wipe.rs:153; cut=28) clean unrelated owners.
- [new] crates/ironafs-crypto/src/hmac256.rs:38 - Core	struct	756..971 | Crate-internal boxed HMAC-SHA-256 computation state holding padded key, inner/outer pads, two sha256::State boxes and eraser; no candidates listed; compared KeyStorage (:14) and sha256.rs:88 State.
- [departure] crates/ironafs-crypto/src/hmac256.rs:48 impl(Drop,for,Core) drop	fn	998..1254 | Rust requires a separate Drop impl per type; wipes B, I, O and calls State::wipe on inner and outer in O28 table order, whereas KeyStorage::drop (hmac256.rs:33, 112) wipes only K and the 80-score Drop impls (harness.rs:403, held.rs:24, linux_dontdump.rs:94, wipe.rs:153; cut=28) belong to unrelated types.
- [reuses] crates/ironafs-crypto/src/hmac256.rs:58 impl(Core) start	fn	1274..1401 | Reuses Core::for_key at :59 with the key's borrowed bytes and eraser; compared random.rs:116 CryptoRng::start, sched.rs:714 Run::start, wipe.rs:95 Scope::start and rust_source.rs:252 start (all 40), unrelated start methods.
- [reuses] crates/ironafs-crypto/src/hmac256.rs:62 impl(Core) for_key	fn	1407..1582 | Reuses Core::allocate (:68) at :63 and Core::initialize (:79) at :64; no candidates listed; compared Core::start (:58) which delegates here.
- [departure] crates/ironafs-crypto/src/hmac256.rs:68 impl(Core) allocate	fn	1588..1920 | Allocates Core's three 64-byte zeroed pad boxes and two boxed sha256::State::new instances; distinct struct and fields from KeyStorage::allocate (hmac256.rs:20, 101, single 32-byte key box) and opaque_reference_hmac.rs:24 Wipe::new (40).
- [departure] crates/ironafs-crypto/src/hmac256.rs:80 impl(Core) initialize	fn	1996..2990 | Performs RFC 2104 key normalization, long-key hash/wipe/reset, 0x36/0x5c pad XOR and initial pad absorption via sha256::State::{update, finalize, wipe, new}; shares signature and `self.inner.update` with Core::update (hmac256.rs:107, 100) and sha256.rs:109 State::update (44), which only absorb message bytes.
- [reuses] crates/ironafs-crypto/src/hmac256.rs:109 impl(Core) update	fn	2996..3109 | Reuses crate::sha256::State::update at :108; compared Core::initialize (hmac256.rs:79, 100, key/pad setup), sha256.rs:109 State::update (80, delegated target), ipc_schema_sha256.rs:52 Hasher::update (55) and opaque_reference_hmac.rs:71 Computation::update (40).
- [reuses] crates/ironafs-crypto/src/hmac256.rs:114 impl(Core) finish	fn	3200..3357 | Reuses crate::sha256::State::finalize and State::update at :112-113 to hash the borrowed inner digest into outer in place; compared the five 40-score finish methods (document.rs:234, ipc_schema_sha256.rs:58, opaque_reference_hmac.rs:79, wipe.rs:131, reader.rs:114; cut=5).
- [new] crates/ironafs-crypto/src/hmac256/rfc4231.rs:4 - CASES	const	125..2065 | Data-only RFC 4231 cases 1-7 table checked by tests/it/rfc4231.rs and src/hmac256/tests.rs; compared the five 40-score CASES tables in xtask (bans, canary, deps, fuzz/manifest, fuzz; cut=7), all unrelated self-test tables.
- [departure] crates/ironafs-crypto/src/hmac256/tests.rs:12 - clear	fn	364..413 | One-line `bytes.fill(0)` `fn(&mut [u8])` helper for `src/` unit tests; cannot import ironafs-test-support/src/wipe.rs:201 zero (100, private and disallowed in pure library source by xtask/src/pure.rs:81 TEST_SUPPORT_NAMES) or tests/it/hmac_vectors.rs:20 erase (100, separate integration-test crate); also compared wipe/tests.rs:88 keep_last (80), encode.rs:458 zero_to_capacity (60) and record_private (40; cut=10).
- [departure] crates/ironafs-crypto/src/hmac256/tests.rs:16 - SHA_BYTE_LIMIT	const	415..457 | Independent spec oracle `(1 << 61) - 1` matching sha256.rs:11 MAX_BYTES (60) and sha256/tests.rs:8 MAX_MESSAGE_BYTES (60) so HMAC length-limit unit tests do not depend tautologically on the private production constant.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:19 - inner_limit_preserves_the_accepted_prefix_after_refusal	fn	459..1064 | Unit test verifying Core::update refuses bytes past the inner SHA limit without mutating the accepted prefix; compared outer_limit_refuses_the_inner_digest_during_finish (:33, 48), sha256/tests.rs:11/38 (45, SHA-only tests), and siblings :44/:104 (40).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:33 - outer_limit_refuses_the_inner_digest_during_finish	fn	1066..1311 | Unit test verifying Core::finish propagates LengthError when outer SHA exceeds its byte limit; compared siblings w12 (:282, 52, checks wipe trace on the same fault) and :19 (48, tests inner limit).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:39 - seeded	fn	1313..1438 | Reuses ironafs_test_support::Source::from_choices and bulk_bytes at :40; no candidates listed; compared tests/it/hmac_vectors.rs:117 check_seeded_input which cross-checks the same expression against Input::Seeded.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:44 - private_seeded_vectors_match_at_all_key_widths	fn	1440..3303 | Reuses seeded (:39), Core::for_key, Core::update, Core::finish, clear (:12) and EXPECTED_TAGS (:372) across all 1,820 key-width/message rows; compared siblings :19/:104 (40) and tests/it/support.rs:207 hmac_inputs (40, separate integration-test crate).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:93 - rfc_row	fn	3305..3709 | Parses one tab-separated row from hmac256/rfc4231.rs CASES for the private RFC unit tests; compared xtask/src/reuse_report/require/rows.rs:42 Rows::row (66, unrelated reuse-report parser) and tests/it/rfc4231.rs:37 parse (separate integration-test crate).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:104 - check_rfc4231_case	fn	3711..4829 | Reuses rfc_row (:93), rfc_hex (:162), rfc_matches (:135), Core::for_key, Core::update, Core::finish and clear (:12) for all seven RFC 4231 unit tests; compared siblings :19/:44 (40) and tests/it/hmac_vectors.rs:329 (40).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:135 - rfc_matches	fn	4831..4944 | Prefix-aware tag comparator for RFC 4231 unit tests (including 128-bit case 5); compared tests/it/support.rs:359 MacCase::matches_tag (50), which lives in the separate `tests/it/` integration-test crate unreachable from `src/` unit tests.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:140 - rfc4231_computation_comparator_detects_retained_bits	fn	4946..5724 | Reuses rfc_row (:93), rfc_hex (:162) and rfc_matches (:135) to validate the unit-test comparator on full and truncated tags; compared tests/it/rfc4231.rs:136 (45), which tests the separate integration-test MacCase::matches_tag comparator.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:162 - rfc_hex	fn	5726..5982 | Decodes even-length hex strings for RFC 4231 unit tests inside `#![no_std]` `src/`; compared ironafs-xdr/tests/it/support.rs:27 hex (68), tests/it/support.rs:277 decode_hex (60) and seed readers (40), all in separate integration-test crates unreachable from `src/` unit tests.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:172 - rfc4231_case_1	fn	5984..6076 | Reuses check_rfc4231_case (:104) at :174 for RFC 4231 §4.2; no candidates listed; compared sibling rfc4231_case_2..7 (:178..:208).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:178 - rfc4231_case_2	fn	6078..6170 | Reuses check_rfc4231_case (:104) at :180 for RFC 4231 §4.3; no candidates listed; compared sibling rfc4231_case_1..7 (:172..:208).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:184 - rfc4231_case_3	fn	6172..6265 | Reuses check_rfc4231_case (:104) at :186 for RFC 4231 §4.4; compared sibling rfc4231_case_4 (:190, 43), which tests §4.5 with a 25-byte key.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:190 - rfc4231_case_4	fn	6267..6360 | Reuses check_rfc4231_case (:104) at :192 for RFC 4231 §4.5; compared sibling rfc4231_case_3 (:184, 43), which tests §4.4 with a 20-byte key.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:196 - rfc4231_case_5	fn	6362..6455 | Reuses check_rfc4231_case (:104) at :198 for RFC 4231 §4.6 (128-bit truncated tag); no candidates listed; compared sibling rfc4231_case_1..7 (:172..:208).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:202 - rfc4231_case_6	fn	6457..6551 | Reuses check_rfc4231_case (:104) at :204 for RFC 4231 §4.7 (131-byte long key); no candidates listed; compared sibling rfc4231_case_7 (:208).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:208 - rfc4231_case_7	fn	6553..6648 | Reuses check_rfc4231_case (:104) at :210 for RFC 4231 §4.8 (131-byte long key and 152-byte message); no candidates listed; compared sibling rfc4231_case_6 (:202).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:213 - TRACE_CAPACITY	const	6650..6683 | Fixed capacity (32) for W12's `core::sync::atomic` trace arrays in pure library unit tests; compared the five 60-score usize constants with value 32 (ipc_schema_sha256::LEN, opaque_reference_hmac::KEY_LEN/LEN, metrics::HISTOGRAM_BUCKETS_MAX, stand_in::EPIPE; cut=3), all unrelated.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:214 - TRACE_ADDRESS	static	6684..6790 | Atomic address log for W12 inside pure library unit tests where `check-pure` (xtask/src/pure.rs:81) forbids `std` and `ironafs_test_support::wipe`; compared sibling TRACE_LENGTH (:216, 80), which records slice lengths.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:216 - TRACE_LENGTH	static	6791..6896 | Atomic length log for W12 inside pure library unit tests where `check-pure` forbids `std` and `ironafs_test_support::wipe`; compared sibling TRACE_ADDRESS (:214, 80), which records slice addresses.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:218 - TRACE_NEXT	static	6897..6950 | Atomic write cursor for W12's private trace buffer; no candidates listed; compared sibling TRACE_OVERFLOW (:219) and ironafs-test-support/src/wipe.rs:15 SESSION (unreachable under `check-pure`).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:219 - TRACE_OVERFLOW	static	6951..7010 | Atomic overflow flag for W12's private trace buffer; no candidates listed; compared sibling TRACE_NEXT (:218) and ironafs-test-support/src/wipe.rs:16 FAILURE (unreachable under `check-pure`).
- [departure] crates/ironafs-crypto/src/hmac256/tests.rs:221 - record_private	fn	7012..7370 | Records wiped `(addr, len)` into static atomics and calls clear (:12) for W12; cannot reuse ironafs-test-support/src/wipe.rs:192 record (66) or :197 check (40) because `check-pure` (xtask/src/pure.rs:81 TEST_SUPPORT_NAMES) restricts pure library source to `Property` and `Source` only and forbids `std`; also compared clear (:12), erase (40) and mem_wipe::wipe (40; cut=5).
- [departure] crates/ironafs-crypto/src/hmac256/tests.rs:232 - identity	fn	7372..7460 | One-line `(bytes.as_ptr().addr(), bytes.len())` helper matching sha256::State::regions; matches ironafs-test-support/src/wipe/tests.rs:26 identity (140), which is a private `#[cfg(test)]` helper in another crate and unreachable under `check-pure` (xtask/src/pure.rs:81 TEST_SUPPORT_NAMES); also compared four 40-score identity functions in xtask.
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:236 - core_regions	fn	7462..7830 | Reuses sha256::State::regions at :237-238 and identity (:232) at :240-242 to collect all nine private Core slice identities in O28 order; no candidates listed; compared sha256.rs:153 State::regions.
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:252 - CORE_PLACES	const	7832..7915 | Nine O28 place names for Core's drop trace assertions in W12; no candidates listed; compared sibling INNER_PLACES (:253) and tests/it/wipe/trace.rs:25 CORE (separate integration-test crate).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:253 - INNER_PLACES	const	7916..7967 | Three O28 place names for U2's inner-hash reset trace assertions in W12; no candidates listed; compared sibling CORE_PLACES (:252).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:256 - check_private_trace	fn	7969..8758 | Verifies exact event count, no overflow and `(address, length)` match against W12's atomic trace; no candidates listed; compared tests/it/wipe/trace.rs:61 compare (separate integration-test crate using `ironafs_test_support::wipe::Report`).
- [reuses] crates/ironafs-crypto/src/hmac256/tests.rs:282 - w12_private_wipes_match_independently_borrowed_fields	fn	8760..12278 | Reuses record_private (:221), identity (:232), core_regions (:236), check_private_trace (:256), CORE_PLACES (:252), INNER_PLACES (:253), KeyStorage::allocate, Core::allocate and Core::for_key across K, C, U1, U2, U3 and outer-refusal paths; compared outer_limit (:33, 52) and xtask wipe/options/tests.rs:12 (40).
- [new] crates/ironafs-crypto/src/hmac256/tests.rs:372 - EXPECTED_TAGS	const	12280..130612 | Compiled 1,820-line expected tag projection for private seeded unit tests, verified byte-for-byte against hmac_seeded.txt by tests/it/hmac_vectors.rs:148; no candidates listed; compared hmac256/rfc4231.rs:4 CASES.
- [reuses] crates/ironafs-crypto/src/ipc_schema_sha256.rs:58 impl(Hasher) finish	fn	1484..1575 | Reuses crate::sha256::State::finalize at :59, updated to dereference the returned `&[u8; 32]`; compared the five 40-score finish methods (document.rs:234, hmac256.rs:111, opaque_reference_hmac.rs:79, wipe.rs:131, reader.rs:114; cut=5).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:10 - KEY_LEN	const	266..296 | Public 32-byte installation key width; compared ipc_schema_sha256.rs:11 LEN (86, digest length in a separate purpose module), sibling LEN (:13, 86, output reference length), and unrelated 60-score 32-valued constants (TRACE_CAPACITY, HISTOGRAM_BUCKETS_MAX, EPIPE; cut=3).
- [departure] crates/ironafs-crypto/src/opaque_reference_hmac.rs:13 - LEN	const	333..359 | Public 32-byte opaque reference length; must stay separate from ipc_schema_sha256.rs:11 LEN (100) under ADR 0004 C5.1 and `check-deps` purpose isolation (one purpose module cannot import another); also compared sibling KEY_LEN (:10, 86) and unrelated 60-score constants (cut=3).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:17 - Wipe	struct	419..487 | Public Copy wrapper holding the caller's `fn(&mut [u8])` eraser for key and computation custody; no candidates listed; compared random.rs:78 CryptoRng in the same crate.
- [departure] crates/ironafs-crypto/src/opaque_reference_hmac.rs:24 impl(Wipe) new	fn	595..688 | Const constructor for Wipe; each Rust type requires its own constructor, distinct from the 100-score single-field constructors wycheproof/reader.rs:22 Reader::new, fuse/wire.rs:21 Reader::new and time/seam.rs:212 ClockError::new, and 40-score constructors in store_path.rs (cut=73).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:30 - Key	struct	750..809 | Public opaque installation key handle owning crate::hmac256::KeyStorage; compared ironafs-config/tests/it/syntax.rs:111 Key (40) and ironafs-xdr/src/encode/tests.rs:750 Key (40), unrelated test structs in other crates.
- [reuses] crates/ironafs-crypto/src/opaque_reference_hmac.rs:39 impl(Key) new	fn	1007..1401 | Reuses crate::hmac256::KeyStorage::allocate (:44) and KeyStorage::load (:45) after length proof and erases the caller slice on every exit; compared cell_name.rs:66 CellName::new (42) and four 40-score constructors (store_path.rs, schema.rs, reader.rs; cut=71).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:52 - Computation	struct	1460..1518 | Public streaming opaque-reference computation handle owning crate::hmac256::Core; no candidates listed; compared ipc_schema_sha256.rs:36 Hasher, which owns unkeyed sha256::State.
- [reuses] crates/ironafs-crypto/src/opaque_reference_hmac.rs:61 impl(Computation) new	fn	1696..1862 | Reuses crate::hmac256::Core::start at :63, mapping LengthError to TooLong; compared the five 40-score `new` constructors in other crates (store_path.rs, cell_name.rs, schema.rs, reader.rs; cut=71).
- [reuses] crates/ironafs-crypto/src/opaque_reference_hmac.rs:71 impl(Computation) update	fn	2017..2170 | Reuses crate::hmac256::Core::update at :72 via `bytes.as_ref()` once, mapping LengthError to TooLong; compared ipc_schema_sha256.rs:52 Hasher::update (65), sha256.rs:109 State::update (58) and hmac256.rs:107 Core::update (40, delegated target).
- [reuses] crates/ironafs-crypto/src/opaque_reference_hmac.rs:79 impl(Computation) finish	fn	2333..2485 | Reuses crate::hmac256::Core::finish at :81, wrapping the result in Reference and mapping LengthError to TooLong; compared the five 40-score finish methods (document.rs:234, hmac256.rs:111, ipc_schema_sha256.rs:58, wipe.rs:131, reader.rs:114; cut=5).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:87 - Reference	struct	2521..2567 | Public opaque 32-byte reference value type with private array and no comparison/hash traits; compared ironafs-events/src/field.rs:301 Reference (40) and xtask/src/reuse_report/callers.rs:15 Reference (40), unrelated structs in other crates.
- [departure] crates/ironafs-crypto/src/opaque_reference_hmac.rs:94 impl(Reference) as_bytes	fn	2627..2707 | Inherent accessor returning `&[u8; LEN]` for Reference; Rust requires a per-type method, distinct from ironafs-fuse/src/reply.rs:325 Reply::as_bytes (100, `&[u8]` test accessor), ironafs-events/src/fit.rs:30 Encoded::bytes (86), schema.rs:41 SourceName::as_bytes (40) and vfs/name.rs:69 Name::as_bytes (40).
- [reuses] crates/ironafs-crypto/src/opaque_reference_hmac.rs:103 - compute	fn	2821..3005 | Reuses Computation::new (:61), Computation::update (:71) and Computation::finish (:79) at :104-106; compared tests/it/hmac_vectors.rs:34 streaming (90, chunked test driver over Computation).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:111 - WrongKeyLength	struct	3056..3127 | Public unit error returned by Key::new when input length is not 32; compared ipc_schema_sha256.rs:15 TooLong (60), sibling TooLong (:123, 60) and test-support clock.rs:103 TimeOverflow (60), distinct domain errors.
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:114 impl(fmt,::,Display,for,WrongKeyLength) fmt	fn	3172..3309 | Display impl formatting WrongKeyLength's specification message; compared the five 80-score Display/Debug impls in other crates (disk.rs:234, cell_name.rs:112/196, schema.rs:47/53; cut=119); each error type needs its own Display impl.
- [departure] crates/ironafs-crypto/src/opaque_reference_hmac.rs:123 - TooLong	struct	3404..3468 | Public unit error for HMAC message overflow; must stay separate from ipc_schema_sha256.rs:15 TooLong (100) under ADR 0004 C5.1 and `check-deps` purpose isolation and carries an HMAC-specific Display message; also compared WrongKeyLength (:111, 60) and TimeOverflow (60).
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:126 impl(fmt,::,Display,for,TooLong) fmt	fn	3506..3647 | Display impl formatting HMAC TooLong's specification message; compared the five 80-score Display/Debug impls in other crates (disk.rs:234, cell_name.rs:112/196, schema.rs:47/53; cut=119) and ipc_schema_sha256.rs:18 Display for TooLong.
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:134 impl(fmt,::,Debug,for,Wipe) fmt	fn	3709..3844 | Non-exhaustive Debug impl printing `Wipe { .. }` without leaking function pointers; matches ipc_schema_sha256.rs:70 Hasher Debug (90) and schema.rs:68/232/273/454 (90; cut=119); each type requires its own Debug impl.
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:140 impl(fmt,::,Debug,for,Key) fmt	fn	3878..4012 | Non-exhaustive Debug impl printing `Key { .. }` without exposing key contents; matches ipc_schema_sha256.rs:70 Hasher Debug (90) and schema.rs:68/232/273/454 (90; cut=119); each type requires its own Debug impl.
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:146 impl(fmt,::,Debug,for,Computation) fmt	fn	4054..4222 | Non-exhaustive Debug impl printing `Computation { .. }` without exposing keyed state; matches ipc_schema_sha256.rs:70 Hasher Debug (90) and schema.rs:68/232/273/454 (90; cut=119); each type requires its own Debug impl.
- [new] crates/ironafs-crypto/src/opaque_reference_hmac.rs:154 impl(fmt,::,Debug,for,Reference) fmt	fn	4262..4402 | Non-exhaustive Debug impl printing `Reference { .. }` without exposing reference bytes; matches ipc_schema_sha256.rs:70 Hasher Debug (90) and schema.rs:68/232/273/454 (90; cut=119); each type requires its own Debug impl.
- [extends] crates/ironafs-crypto/src/sha256.rs:122 impl(State) finalize	fn	2873..3608 | Extends base sha256.rs:121 State::finalize by folding removed final_blocks in place into `self.block` and returning `&[u8; 32]` to eliminate transient stack copies of keyed hash state; compared 40-score zeroers (clear, erase, zero).
- [new] crates/ironafs-crypto/src/sha256.rs:145 impl(State) wipe	fn	3685..3848 | Erases State's three persistent byte arrays (chaining, block, byte_count) in O28 order through an injected `fn(&mut [u8])`; compared 40-score wipe helpers (mem_wipe.rs:50, test-support wipe.rs:205, xdr encode.rs:445, xtask source_proof.rs:501), all different layers/types.
- [new] crates/ironafs-crypto/src/sha256.rs:153 impl(State) regions	fn	3927..4219 | Test-only accessor returning `(addr, len)` identities of chaining, block and byte_count for W12 field-binding checks in hmac256/tests.rs; no candidates listed; compared State::wipe (:145), which wipes the same three fields in the same order.
- [new] crates/ironafs-crypto/src/sha256.rs:162 impl(State) set_test_count	fn	4225..4348 | Test-only helper setting `byte_count` in little-endian bytes for limit tests in sha256/tests.rs and hmac256/tests.rs; compared sha256.rs:109 State::update (60) and 40-score helpers in metrics.rs and envelope.rs.
- [extends] crates/ironafs-crypto/src/sha256/tests.rs:11 - update_refuses_byte_over_limit_without_changing_state	fn	266..1111 | Extends base sha256/tests.rs:11 to use State::set_test_count, compare against a control State and assert an empty update succeeds at the limit; compared hmac256/tests.rs:19 (45) and sibling :38 (40).
- [extends] crates/ironafs-crypto/src/sha256/tests.rs:38 - update_accepts_byte_that_reaches_limit	fn	1113..1431 | Extends base sha256/tests.rs:27 to use State::set_test_count and assert the buffered tail byte; compared hmac256/tests.rs:19 (45) and sibling :11 (40).
- [extends] crates/ironafs-crypto/src/sha256/tests.rs:48 - padding_encodes_the_full_big_endian_bit_count	fn	1433..2415 | Extends base sha256/tests.rs:37 to test in-place State::finalize across pending lengths `[0, 5, 55, 56, 63]` instead of removed final_blocks; compared sibling :76 (40).
- [new] crates/ironafs-crypto/src/sha256/tests.rs:76 - finalize_clears_tail_of_a_previously_used_block	fn	2417..3019 | Unit test verifying in-place State::finalize zeroes stale bytes from a previously filled block before appending the bit count; compared sibling :48 (40), which tests high bit-count encoding across pending offsets.
- [extends] crates/ironafs-crypto/src/sha256/tests.rs:94 - finalize_leaves_state_available_to_its_owner	fn	3021..3690 | Extends base sha256/tests.rs:48 to assert State::finalize returns a borrow of `state.chaining` and leaves all three field addresses unchanged; no candidates listed; compared siblings :48 and :76.
- [departure] crates/ironafs-crypto/tests/it/hmac_vectors.rs:20 - erase	fn	537..597 | One-line `bytes.fill(0)` `fn(&mut [u8])` shared across `tests/it/` by hmac_vectors.rs and wycheproof.rs; separate crate from `src/hmac256/tests.rs:12 clear` (100) and private `ironafs-test-support/src/wipe.rs:201 zero` (100); widening test-support's public wipe module for a one-line `fill(0)` is unnecessary; also compared keep_last (80), zero_to_capacity (60) and record_private (40; cut=8).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:25 - public_one_shot_matches_seeded_tags	fn	599..686 | Reuses check_public_vectors (:45) with opaque_reference_hmac::compute at :26; no candidates listed; compared sibling public_streaming_matches_seeded_tags (:30).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:30 - public_streaming_matches_seeded_tags	fn	688..778 | Reuses check_public_vectors (:45) with streaming (:34) at :31; no candidates listed; compared sibling public_one_shot_matches_seeded_tags (:25).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:34 - streaming	fn	780..1073 | Reuses Computation::{new, update, finish} in 37-byte chunks with leading/trailing empty updates, shared with wycheproof.rs; compared opaque_reference_hmac.rs:103 compute (90, one-shot) and sha256_vectors.rs:123 streaming_digest (66, SHA-256).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:45 - check_public_vectors	fn	1075..1919 | Reuses vectors (:347), Key::new, Wipe::new, erase (:20) and Vector::check_digest to test all 260 32-byte seeded rows; compared wycheproof.rs:373 (56, tests Wycheproof MacCase rows), vectors (:347, 45), sibling :71 (40) and sha256_vectors.rs:132 check_vectors (40).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:71 - rejects_and_erases_every_other_fixture_width	fn	1921..2564 | Reuses vectors (:347), Key::new, Wipe::new and erase (:20) to verify all 1,560 non-32-byte widths return WrongKeyLength and erase input; compared sibling check_public_vectors (:45, 40).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:95 - source_and_seeded_input_agree_and_each_nonempty_width_has_a_nonzero_last_byte	fn	2566..3319 | Reuses vectors (:347) and check_seeded_input (:117) across every message and key row; no candidates listed; compared sibling tests in hmac_vectors.rs.
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:117 - check_seeded_input	fn	3321..3688 | Reuses Input::bytes and ironafs_test_support::Source::from_choices/bulk_bytes to verify both generators agree; compared ironafs-os/src/tests/determinism.rs:12 check_twice (40, unrelated determinism helper).
- [new] crates/ironafs-crypto/tests/it/hmac_vectors.rs:127 - TAGS_START	const	3690..3750 | Opening delimiter of `EXPECTED_TAGS` in `src/hmac256/tests.rs` passed to support::literal_parts; no candidates listed; compared rfc4231.rs:17 START (opening delimiter of `CASES`).
- [departure] crates/ironafs-crypto/tests/it/hmac_vectors.rs:128 - TAGS_END	const	3751..3784 | Closing delimiter literal matching support.rs:369 literal_parts::END (86) kept independent in hmac_vectors.rs so projection_rejects_wrong_delimiters_and_changed_missing_or_duplicate_tags (:161) tests `literal_parts` against an independent expectation.
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:130 - projection	fn	3786..3912 | Reuses support::literal_parts (:365) with TAGS_START (:127) at :131; compared unrelated 40-43 score helpers in xtask, config and sim (cut=7).
- [new] crates/ironafs-crypto/tests/it/hmac_vectors.rs:134 - tag_lines	fn	3914..4223 | Formats `[Vector<HmacInput>]` expected tags into newline-separated lowercase hex for comparison with `EXPECTED_TAGS`; no candidates listed; compared hmac256/tests.rs:64 (separate unit-test crate).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:148 - unit_tag_projection_matches_the_validated_file_byte_for_byte	fn	4225..4680 | Reuses tag_lines (:134), vectors (:347) and projection (:130) to prove compiled `EXPECTED_TAGS` matches `hmac_seeded.txt`; compared xtask rtnetlink.rs:16 root (49) and xdr support.rs:84 sealed_bytes (45), unrelated.
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:161 - projection_rejects_wrong_delimiters_and_changed_missing_or_duplicate_tags	fn	4682..5519 | Reuses tag_lines (:134), vectors (:347), projection (:130), TAGS_START and TAGS_END to exercise negative projection cases; no candidates listed; compared sibling :148.
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:182 - reader_refuses_empty_missing_duplicate_extra_and_reordered_rows	fn	5521..7500 | Reuses support::{read_hmac_vectors, parse_hmac_vectors} and vectors (:347) to test HMAC fixture inventory refusals; compared sha256_vectors.rs:31/49/62 (47-57, SHA-256 fixtures) and sibling :243 (56).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:187 reader_refuses_empty_missing_duplicate_extra_and_reordered_rows final_input	closure	5777..5854 | Local closure reusing support::parse_hmac_vectors to construct the expected last HmacInput for Missing and Extra assertions; no candidates listed; compared sha256_vectors.rs:114 empty_input_vector.
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:243 - reader_refuses_bad_rows_seeds_key_hex_and_truncated_tags	fn	7502..9563 | Reuses support::{read_hmac_vectors, parse_hmac_vectors} and vectors (:347) to test field/encoding/truncation refusals; compared sibling :182 (56), sha256_vectors.rs:36 (56) and unrelated xtask/os tests (40-45).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:312 - runner_refuses_one_changed_expected_byte	fn	9565..10037 | Reuses support::{read_hmac_vectors, parse_hmac_vectors}, vectors (:347) and Vector::check_digest to verify a single changed tag byte fails comparison; compared sha256_vectors.rs:98 (40, SHA-256 runner check).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:329 - debug_names_expose_no_contents_even_with_alternate_formatting	fn	10039..10749 | Reuses Wipe::new, erase (:20), Key::new and Computation::{new, finish} to assert standard and alternate Debug output for all four public types; compared hmac256/tests.rs:104 (40) and wipe.rs:203 (40).
- [reuses] crates/ironafs-crypto/tests/it/hmac_vectors.rs:347 - vectors	fn	10751..10858 | Reuses support::parse_hmac_vectors and support::read_hmac_vectors at :348, shared across hmac_vectors.rs and wipe.rs; compared sha256_vectors.rs:132 check_vectors (51) and sibling check_public_vectors (:45, 45).
- [new] crates/ironafs-crypto/tests/it/rfc4231.rs:8 - FILE	const	264..537 | Pinned CorpusFile descriptor (path, manifest, SHA-256, run/skip counts and inventory) for RFC 4231; compared wycheproof.rs:14 FILE (40, Wycheproof descriptor) and xtask FILE constants (40).
- [new] crates/ironafs-crypto/tests/it/rfc4231.rs:17 - START	const	539..597 | Opening literal delimiter of `src/hmac256/rfc4231.rs` passed to support::literal_parts; compared ironafs-sim/src/scenario.rs:302 START (40, unrelated) and hmac_vectors.rs:127 TAGS_START.
- [new] crates/ironafs-crypto/tests/it/rfc4231.rs:18 - SIZES	const	598..778 | Expected `(key_len, msg_len, tag_bits)` tuples for RFC 4231 cases 1-7; no candidates listed; compared wycheproof.rs:48 GROUPS (Wycheproof test-group inventory).
- [new] crates/ironafs-crypto/tests/it/rfc4231.rs:29 - BadRow	enum	780..903 | Structured refusal enum for the RFC 4231 transcription parser; no candidates listed; compared wycheproof/reader.rs:7 Invalid and support.rs:68 ReadError.
- [reuses] crates/ironafs-crypto/tests/it/rfc4231.rs:37 - parse	fn	905..2514 | Reuses support::literal_parts (:365), support::decode_hex (:277) and support::MacCase (:351) to validate `rfc4231.rs` structure and inventory; compared unrelated 45-48 score parsers in fuse and xtask (cut=21).
- [reuses] crates/ironafs-crypto/tests/it/rfc4231.rs:85 - rfc4231_integrity_and_inventory	fn	2516..2670 | Reuses CorpusFile::read (FILE) and parse (:37) to verify the tracked RFC 4231 file digest, manifest and 7-case inventory; compared wycheproof.rs:399 verified_inventory (59), siblings :106/:136 (44-45), wycheproof.rs:271 (44) and xtask pin/tests.rs:143 (40; cut=1).
- [reuses] crates/ironafs-crypto/tests/it/rfc4231.rs:92 - rfc4231_changed_file_and_manifest_fail_integrity	fn	2672..3323 | Reuses CorpusFile::read and CorpusFile::verify on RFC 4231 manifest and digest mutations; compared wycheproof.rs:257 (84, tests Wycheproof's own manifest lines and digest via the same CorpusFile::verify helper).
- [reuses] crates/ironafs-crypto/tests/it/rfc4231.rs:106 - rfc4231_parser_rejects_bad_declaration_and_rows	fn	3325..4693 | Reuses CorpusFile::read, support::literal_parts and parse (:37) to test all BadRow variants; compared wycheproof.rs:271 (56, JSON schema refusals), sibling :85 (44) and wycheproof.rs:399 (43).
- [new] crates/ironafs-crypto/tests/it/rfc4231.rs:116 rfc4231_parser_rejects_bad_declaration_and_rows module	closure	3950..4008 | Local closure wrapping mutated RFC rows in `{START}{rows}\n";\n` for negative parser tests; no candidates listed; compared hmac_vectors.rs:161 delimiter test strings.
- [reuses] crates/ironafs-crypto/tests/it/rfc4231.rs:136 - rfc4231_changed_expected_byte_and_prefix_boundaries_are_distinguished	fn	4695..5439 | Reuses CorpusFile::read, parse (:37) and MacCase::matches_tag to verify bit flips on full and 128-bit tags; compared wycheproof.rs:357 (55), wycheproof.rs:399 (46), hmac256/tests.rs:140 (45, unit-test comparator) and sibling :85 (45).
- [extends] crates/ironafs-crypto/tests/it/seed_replay.rs:14 - replay_seed	fn	326..837 | Extends base seed_replay.rs:11 to assert each seed's SHA-256 digest via ipc_schema_sha256::digest and support::decode_hex before calling check_input; compared crate-local seed_replay/read_seed helpers in ironafs-os and ironafs-fuse (68-86; cut=11).
- [extends] crates/ironafs-crypto/tests/it/seed_replay.rs:28 - replay_split_at_cap	fn	839..1013 | Extends base seed_replay.rs:20 by passing the pinned SHA-256 hex digest of `input-at-cap` to replay_seed (:14); no candidates listed; compared sibling replay_split_over_cap (:37).
- [extends] crates/ironafs-crypto/tests/it/seed_replay.rs:37 - replay_split_over_cap	fn	1015..1193 | Extends base seed_replay.rs:25 by passing the pinned SHA-256 hex digest of `input-over-cap` to replay_seed (:14); no candidates listed; compared sibling replay_split_at_cap (:28).
- [extends] crates/ironafs-crypto/tests/it/sha256_split.rs:47 - streaming_matches_one_shot_for_seeded_splits	fn	1416..1755 | Extends base sha256_split.rs:46 property description to reflect both SHA-256 and HMAC-SHA-256 checked by sha256_split_invariants::check_input; no candidates listed; compared sibling tests :78 and :84.
- [reuses] crates/ironafs-crypto/tests/it/sha256_split.rs:58 - check_received_parts	fn	1757..2332 | Reuses Split::new, synthetic_key, Split::update_parts, Computation::{new, update, finish}, compute and check_input to verify exact delivered slices; compared xdr support.rs:84 sealed_bytes (45) and 40-score tests in wipe.rs (cut=7).
- [reuses] crates/ironafs-crypto/tests/it/sha256_split.rs:78 - empty_message_delivers_every_empty_part	fn	2334..2491 | Reuses check_received_parts (:58) at :79-80 for empty messages and zero-offset cuts; no candidates listed; compared sibling boundary_cuts_deliver_every_part_in_order (:84).
- [reuses] crates/ironafs-crypto/tests/it/sha256_split.rs:84 - boundary_cuts_deliver_every_part_in_order	fn	2493..3122 | Reuses check_received_parts (:58) at :90 with unsorted/repeated/boundary cuts (0, 55, 56, 63, 64, 65, 67); compared generate (:12, 40), which builds random cut buffers for Property.
- [new] crates/ironafs-crypto/tests/it/sha256_split_invariants.rs:47 impl(<,'a,>,Split,<,'a,>) update_parts	fn	1547..2092 | Extracted from base Split::streaming_digest so streaming_digest (:66), checked_reference (:72) and sha256_split.rs:58 check_received_parts share one slice-splitting loop; no candidates listed; compared Split::new (:19).
- [reuses] crates/ironafs-crypto/tests/it/sha256_split_invariants.rs:66 impl(<,'a,>,Split,<,'a,>) streaming_digest	fn	2098..2285 | Refactored base :44 to reuse Split::update_parts (:47) with Hasher::{new, update, finish}; compared sha256_vectors.rs:123 streaming_digest (64, fixed 37-byte chunks) and ipc_schema_sha256.rs:29 digest (61, one-shot).
- [reuses] crates/ironafs-crypto/tests/it/sha256_split_invariants.rs:72 impl(<,'a,>,Split,<,'a,>) checked_reference	fn	2291..2993 | Reuses synthetic_key (:88), Split::update_parts (:47), Computation::{new, update, finish} and compute to assert streaming HMAC matches one-shot; no candidates listed; compared sibling streaming_digest (:66).
- [reuses] crates/ironafs-crypto/tests/it/sha256_split_invariants.rs:88 - synthetic_key	fn	2997..3298 | Reuses Key::new and Wipe::new (with an inline closure since fuzz targets do not depend on ironafs-test-support) to derive a 32-byte key from fuzz/property input; no candidates listed; compared tests/it/hmac_vectors.rs:51.
- [extends] crates/ironafs-crypto/tests/it/sha256_split_invariants.rs:96 - check_input	fn	3375..4242 | Extends base sha256_split_invariants.rs:63 to also check HMAC-SHA-256 streaming/one-shot agreement and replay stability via Split::checked_reference (:72); compared 40-56 score check_input/check_twice helpers in other crates (cut=5).
- [extends] crates/ironafs-crypto/tests/it/support.rs:42 - Vector	struct	999..1159 | Extends base support.rs:42 Vector with type parameter `T = Input` so SHA-256 and HMAC vector rows share Vector and Vector::check_digest; no candidates listed; compared HmacInput (:202).
- [extends] crates/ironafs-crypto/tests/it/support.rs:68 - ReadError	enum	1615..1901 | Extends base support.rs:68 ReadError with type parameter `T = Input` and adds OutOfOrder and FileEncoding variants for strict HMAC fixture checks; no candidates listed; compared IntegrityError (:307).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:87 impl(VectorFile) read	fn	2106..2206 | Refactored base :85 to delegate to shared read_vector_file (:147); compared 40-score read functions in config, crypto CorpusFile::read (:314) and os (cut=40).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:91 impl(VectorFile) parse	fn	2212..2417 | Refactored base :92 to delegate to shared parse_vectors (:154); compared 40-score parse functions in cache, config, rfc4231 and wycheproof (cut=18).
- [new] crates/ironafs-crypto/tests/it/support.rs:147 - read_vector_file	fn	4237..4504 | Extracted from base VectorFile::read so VectorFile::read (:87) and read_hmac_vectors (:262) share fixture path loading; compared 48-80 score file readers in xtask and ironafs-config (cut=34), all in other crates.
- [new] crates/ironafs-crypto/tests/it/support.rs:154 - parse_vectors	fn	4506..6000 | Extracted from base VectorFile::parse with generic input parser and `ordered` flag so SHA-256 and HMAC fixtures share row/digest validation; compared 42-48 score parsers in fuse and xtask.
- [new] crates/ironafs-crypto/tests/it/support.rs:202 - HmacInput	struct	6002..6140 | Ordered `(message, key)` pair for HMAC vector inventory sets; no candidates listed; compared Input (:21) and MacCase (:351).
- [new] crates/ironafs-crypto/tests/it/support.rs:207 - hmac_inputs	fn	6142..6806 | Builds the expected 1,820-row HmacInput BTreeSet for `hmac_seeded.txt` inventory checks; compared hmac256/tests.rs:44 (40, separate unit-test crate iterating the same lengths/widths) and VectorFile::expected_inputs (:97).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:228 - parse_hmac_input	fn	6808..7658 | Reuses decimal (:252), decode_hex (:277) and Input::bytes (:28) to parse and cross-check HMAC vector rows; no candidates listed; compared VectorFile::parse_input (:122).
- [new] crates/ironafs-crypto/tests/it/support.rs:252 - decimal	fn	7660..7868 | Strict canonical ASCII unsigned decimal parser rejecting leading zeros; compared xdr reject.rs:56 optional_number (44, panics on error), config parser.rs:553 decimal (40, config syntax) and xtask registry.rs:443 decimal_in_range (40).
- [new] crates/ironafs-crypto/tests/it/support.rs:259 - HMAC_FILE	const	7870..7923 | Filename constant `"hmac_seeded.txt"` shared by support.rs and hmac_vectors.rs; no candidates listed; compared VectorFile::name (:79).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:262 - read_hmac_vectors	fn	7925..8020 | Reuses read_vector_file (:147) with HMAC_FILE (:259) at :263; compared unrelated 40-score helpers in ironafs-os and ironafs-sim (cut=23).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:266 - parse_hmac_vectors	fn	8022..8379 | Reuses parse_vectors (:154), hmac_inputs (:207) and parse_hmac_input (:228) after strict ASCII/LF encoding check; no candidates listed; compared VectorFile::parse (:91).
- [extends] crates/ironafs-crypto/tests/it/support.rs:277 - decode_hex	fn	8381..8671 | Extends base support.rs:182 decode_hex by widening its visibility to `pub(super)` only, for reuse across support, rfc4231, wycheproof and seed_replay; the body is unchanged.
- [new] crates/ironafs-crypto/tests/it/support.rs:297 - CorpusFile	struct	8924..9173 | Shared conformance corpus descriptor (path, manifest, pinned SHA-256, run/skip counts and inventory lines) reused by rfc4231.rs and wycheproof.rs; no candidates listed; compared VectorFile (:15).
- [new] crates/ironafs-crypto/tests/it/support.rs:307 - IntegrityError	enum	9175..9267 | Manifest-vs-digest refusal enum for CorpusFile::verify; no candidates listed; compared ReadError (:68).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:314 impl(CorpusFile) read	fn	9291..9637 | Reuses CorpusFile::verify (:322) at :318 after loading the manifest and corpus file; compared 46-55 score read helpers in other crates (xtask, ironafs-os, ironafs-vfs; cut=43).
- [reuses] crates/ironafs-crypto/tests/it/support.rs:322 impl(CorpusFile) verify	fn	9643..10819 | Reuses decode_hex (:277) and ipc_schema_sha256::digest at :343-344 to validate manifest inventory lines and whole-file SHA-256; compared ironafs-xdr/tests/it/support.rs:84 sealed_bytes (45, unrelated).
- [new] crates/ironafs-crypto/tests/it/support.rs:351 - MacCase	struct	10823..11001 | Shared conformance test case (`id`, `key`, `message`, `tag`) reused by rfc4231.rs and wycheproof.rs; no candidates listed; compared Vector (:42).
- [new] crates/ironafs-crypto/tests/it/support.rs:359 impl(MacCase) matches_tag	fn	11022..11156 | Prefix-aware tag comparator shared by rfc4231.rs and wycheproof.rs; compared hmac256/tests.rs:135 rfc_matches (50), in the separate `src/` unit-test crate.
- [new] crates/ironafs-crypto/tests/it/support.rs:365 - literal_parts	fn	11241..11617 | Shared sole-multiline-string extractor reused by hmac_vectors.rs:130 projection and rfc4231.rs:37 parse; no candidates listed; compared wycheproof/reader.rs:44 string (JSON parser).
- [new] crates/ironafs-crypto/tests/it/support.rs:369 literal_parts END	const	11359..11387 | Closing literal delimiter constant local to literal_parts; compared hmac_vectors.rs:128 TAGS_END (86, independent test oracle for negative delimiter tests) and xtask os/self_test.rs:1450 END (40, unrelated).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:21 - production_wipe_clears_nonzero_slices_for_the_checking_wiper	fn	590..1388 | Reuses ironafs_test_support::wipe::{Scope::checking, check} and ironafs_os::wipe to verify the real OS wipe clears nonzero slices; compared ironafs-test-support/src/wipe/tests.rs:42/63/87/105/199 (40-53, test-support self-tests using synthetic erasers; cut=1).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:48 - production_wipe_can_be_supplied_directly_at_key_handover	fn	1390..1612 | Reuses Key::new, Wipe::new and ironafs_os::wipe at :50; no candidates listed; compared sibling :21.
- [new] crates/ironafs-crypto/tests/it/wipe.rs:54 - Path	struct	1614..1749 | Integration-test trace builder pairing a wipe Scope with Expected places and Checkpoints; compared ironafs-config/src/schema/reader.rs:206 Path (40, config schema field path), unrelated.
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:63 impl(Path) new	fn	1767..2225 | Reuses Scope::checking/check and Scope::recording/record with Wipe::new at :64-68; compared xdr support.rs:84 sealed_bytes (45) and 40-41 score `new` constructors in xtask/cache/config (cut=72).
- [new] crates/ironafs-crypto/tests/it/wipe.rs:78 impl(Path) at	fn	2231..2291 | Returns current checkpoint ordinal (`self.checkpoints.len()`); compared 40-score accessors in ironafs-config (schema.rs, reader.rs, error.rs, syntax/tests.rs; cut=21), unrelated.
- [new] crates/ironafs-crypto/tests/it/wipe.rs:82 impl(Path) note	fn	2297..2489 | Appends a Checkpoint with label, observed count and due count; compared 40-score `note` helpers in ironafs-xdr (test generator) and xtask seams/census.rs (unrelated).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:90 impl(Path) checkpoint	fn	2495..2597 | Reuses Path::note (:82) and Scope::count at :91; compared ironafs-test-support/src/source.rs:172 Source::mark_label (40, unrelated).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:94 impl(Path) handover	fn	2603..3210 | Reuses Path::checkpoint (:90), Key::new, Scope::count, Path::at (:78) and Path::note (:82) to record place Q on key handover; no candidates listed; compared sibling Path::key (:121).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:111 impl(Path) core	fn	3216..3463 | Reuses trace::CORE and Path::at (:78) to append the nine expected Core places for a lifetime window; compared sibling Path::key (:121, 55, appends one Place::K) and 40-41 score xtask/sim helpers (cut=2).
- [new] crates/ironafs-crypto/tests/it/wipe.rs:121 impl(Path) key	fn	3469..3681 | Appends the single expected Place::K entry using Path::at (:78) and KEY_LEN; compared sibling Path::core (:111, 55, extends 9 CORE places) and 40-score helpers in config, sim and xtask (cut=5).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:131 impl(Path) finish	fn	3687..3942 | Reuses Path::report (:137) and trace::compare at :132-133 to assert full trace agreement and cleared Q; compared 40-45 score finish methods in xtask, config and crypto (cut=6).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:137 impl(Path) report	fn	3948..4170 | Reuses Scope::report at :139 to return the finished Report alongside expected trace metadata; compared 40-score report methods in test-support and xtask (cut=4).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:147 - both	fn	4174..4322 | Reuses Path::new (:63) with None (recording) and Some(ironafs_os::wipe) (checking) for every W01-W11 test; no candidates listed; compared Path::new (:63).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:153 - w01_refusal_wipes_only_the_input	fn	4324..4750 | Reuses both (:147), Path::handover (:94) and Path::finish (:131) for W01 key-length refusals; compared sibling w02 (:168, 40).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:168 - w02_key_handover_and_drop	fn	4752..5171 | Reuses both (:147) and Path::{at, handover, key, checkpoint, finish} for W02; compared sibling W01/W03/W04/W10/W11 tests in wipe.rs (40-50; cut=1).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:183 - w03_one_shot_retires_the_computation	fn	5173..5866 | Reuses wipe_vectors (:234), both (:147), Path helpers, compute and Vector::check_digest for W03; compared sibling w04 (:203, 73, streaming), w11 (:415, 49), w10 (:378, 44), w02 (:168, 40) and config syntax/tests.rs:15 (45; cut=1).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:203 - w04_streaming_retires_the_computation	fn	5868..7041 | Reuses wipe_vectors (:234), both (:147), Path helpers, Computation::{new, update, finish} and Vector::check_digest for W04; compared sibling w03 (:183, 73, one-shot), w10 (:378, 45), w02 (:168, 40), hmac_vectors.rs:329 (40) and config syntax/tests.rs:15 (45; cut=3).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:234 - wipe_vectors	fn	7043..7455 | Reuses hmac_vectors::vectors (:347) to select 32-byte key rows for the requested message lengths; compared test-support sweep/tests.rs:31 assert_distinct (40, unrelated).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:247 - w05_abandonment_wipes_an_unused_or_partial_stream	fn	7457..8267 | Reuses both (:147) and Path helpers for unused and partial stream abandonment; compared sha256_split.rs:58 (40) and sibling wipe.rs tests (40; cut=4).
- [new] crates/ironafs-crypto/tests/it/wipe.rs:272 - SourceError	struct	8269..8320 | Test-only unit error for W06's simulated read failure before a second stream update; no candidates listed; compared opaque_reference_hmac.rs:111 WrongKeyLength.
- [new] crates/ironafs-crypto/tests/it/wipe.rs:274 - read_chunk	fn	8322..8400 | Test-only fallible chunk source returning Err(SourceError) for W06's `?` early-return path; no candidates listed; compared interrupted (:278).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:278 - interrupted	fn	8402..8777 | Reuses Path::{handover, checkpoint}, Computation::{new, update} and read_chunk (:274) to exercise early error return in W06; compared xdr support.rs:84 (45), sha256_split.rs:58 (40) and sibling wipe.rs tests (40; cut=2).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:290 - w06_source_error_drops_both_owners	fn	8779..9253 | Reuses both (:147), interrupted (:278) and Path::{at, core, key, checkpoint, finish} for W06; compared sibling w07 (:319, 49, unwind path).
- [departure] crates/ironafs-crypto/tests/it/wipe.rs:304 - Marker	struct	9255..9269 | Private zero-sized panic payload for `panic_any(Marker)` and `is::<Marker>()` in W07/W09; must stay private and distinct from ironafs-test-support/src/wipe/tests.rs:188 Marker (100) and unrelated 60-score unit structs in ironafs-sim (cut=23) so unwind checks match only this module's panic.
- [new] crates/ironafs-crypto/tests/it/wipe.rs:306 - PanickingBytes	struct	9271..9355 | Test-only `AsRef<[u8]>` implementor holding Scope and checkpoint Cell to trigger a panic inside Computation::update for W07; no candidates listed; compared ironafs-test-support/src/wipe/tests.rs:190 Owner.
- [new] crates/ironafs-crypto/tests/it/wipe.rs:312 impl(AsRef,<,[,u8,],>,for,PanickingBytes,<,'_,>) as_ref	fn	9403..9519 | Records Scope::count and calls `panic_any(Marker)` on AsRef<[u8]> dereference during W07; compared 40-60 score byte-slice accessors (schema.rs, reply.rs, linux_dontdump.rs, name.rs, fit.rs), none of which simulate an unwind.
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:319 - w07_unwind_inside_update_drops_both_owners	fn	9523..10525 | Reuses both (:147), Path helpers, PanickingBytes (:306) and Marker (:304) for W07; compared sibling w06 (:290, 49), w09 (:347, 45), test-support wipe/tests.rs:153/219 (44-45) and sha256_split.rs:58 (40; cut=7).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:347 - w09_unwind_after_handover_observes_return_before_marker	fn	10527..11580 | Reuses both (:147), Path helpers and Marker (:304) for accepted and refused W09 unwinds; compared sibling w07 (:319, 45) and test-support wipe/tests.rs:153/199/219 (40-48).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:378 - w10_interleaved_streams_outlive_the_key_and_retire_in_reverse_order	fn	11582..12922 | Reuses wipe_vectors (:234), both (:147), Path helpers and Vector::check_digest for W10; compared sibling wipe.rs tests (43-50) and sha256_split.rs:58 (40; cut=4).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:415 - w11_two_keys_and_successive_one_shot_calls_have_independent_lifetimes	fn	12924..15019 | Reuses wipe_vectors (:234), both (:147), Path helpers, compute and Vector::check_digest for W11; compared sibling wipe.rs tests (43-49), config syntax/tests.rs:15 (45) and sha256_split.rs:58 (40; cut=5).
- [reuses] crates/ironafs-crypto/tests/it/wipe.rs:470 - w13_no_op_eraser_flags_each_nonzero_slice	fn	15021..15994 | Reuses Path::new (:63) with a no-op eraser, Path::report (:137) and trace::compare for W13; compared sha256_split.rs:58 (40) and sibling wipe.rs helpers/tests (40; cut=2).
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:11 - Place	enum	239..392 | O28 place identifiers (Q, K, B, I, O, Ih, Ib, In, Oh, Ob, On) for public wipe trace comparisons; compared four 40-score Place enums in xtask (bans, fixture, os/scan, workflows/yaml), all unrelated.
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:25 - CORE	const	394..627 | Expected `(Place, length)` array for the nine Core wipe calls in O28 order; compared xtask/src/os/scan.rs:78 CORE (40, unrelated) and hmac256/tests.rs:252 CORE_PLACES (unit-test crate).
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:37 - Expected	struct	629..792 | Expected wipe event descriptor with place, length, optional exact address and live checkpoint range; no candidates listed; compared ironafs-test-support/src/wipe.rs:40 Event.
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:44 - Checkpoint	struct	794..918 | Expected vs observed callback count at a named execution point; no candidates listed; compared Expected (:37).
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:51 - Fault	enum	920..1195 | Structured mismatch enum returned by trace::compare (Checkpoint, Count, Length, Address, Overflow, Overlap, Nonzero); compared xtask/src/files/tests.rs:17 Fault (40, unrelated file-IO test fault).
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace.rs:61 - compare	fn	1197..2883 | Reuses overlaps (:109) at :91-92 to check checkpoints, count, lengths, exact addresses, overflow, live-range address overlaps and nonzero ordinals on `ironafs_test_support::wipe::Report`; compared 40-49 score compare/bulk functions in xtask and sim (cut=2), all unrelated.
- [new] crates/ironafs-crypto/tests/it/wipe/trace.rs:109 - overlaps	fn	2885..2983 | Half-open `Range<usize>` intersection predicate shared by lifetime and address checks in compare (:61); no candidates listed; compared hmac256/tests.rs:319 (inline non-overlap assertion in separate unit-test crate).
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace/tests.rs:10 - fabricate	fn	284..921 | Reuses trace::CORE, Expected, ironafs_test_support::wipe::{Event, Report} to build synthetic 11-event traces for comparator controls; compared unrelated 40-score helpers in xtask/src/os/.
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace/tests.rs:39 - comparator_distinguishes_overlap_from_private_identity	fn	923..2068 | Reuses fabricate (:10) and trace::compare to verify address vs overlap detection; compared sibling comparator control tests (:72, :127, 45).
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace/tests.rs:72 - comparator_allows_address_reuse_after_retirement_and_empty_q	fn	2070..3081 | Reuses fabricate (:10) and trace::compare to verify retired-address reuse, empty Q and address overflow; compared sibling comparator control tests (:39, :127, 45-49).
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace/tests.rs:101 - comparator_rejects_misordered_checkpoints_even_with_the_same_final_log	fn	3083..3753 | Reuses fabricate (:10), Checkpoint and trace::compare to verify checkpoint ordering checks; no candidates listed; compared sibling comparator control tests (:39, :72, :127).
- [reuses] crates/ironafs-crypto/tests/it/wipe/trace/tests.rs:127 - comparator_rejects_missing_extra_wrong_width_and_nonzero	fn	3755..4484 | Reuses fabricate (:10), Event and trace::compare to verify count, length and nonzero refusals; compared sibling comparator control tests (:39, :72, 45-49).
- [new] crates/ironafs-crypto/tests/it/wycheproof.rs:14 - FILE	const	417..848 | Pinned CorpusFile descriptor (path, manifest, SHA-256, run/skip counts and inventory lines) for Project Wycheproof HMAC-SHA-256; compared rfc4231.rs:8 FILE (40) and xtask FILE constants (40).
- [new] crates/ironafs-crypto/tests/it/wycheproof.rs:28 - Disposition	enum	850..957 | Classification of Wycheproof cases into Generate, VerificationOnly and OtherKeyWidth; compared ironafs-events/src/redaction.rs:33 Disposition (40, event redaction disposition), unrelated.
- [new] crates/ironafs-crypto/tests/it/wycheproof.rs:35 - Inventory	struct	959..1116 | Parsed Wycheproof corpus inventory split into generation cases and skipped id lists; compared four 40-score Inventory structs in xtask (purpose/walk, os/inventory, reuse_report, workflows), all unrelated.
- [new] crates/ironafs-crypto/tests/it/wycheproof.rs:41 - Group	struct	1118..1211 | Expected Wycheproof test group metadata (`key_bits`, `tag_bits`, `first`, `last`); compared xtask/src/deps/purpose/walk.rs:880 Group (40, token group), unrelated.
- [new] crates/ironafs-crypto/tests/it/wycheproof.rs:48 - GROUPS	const	1213..1864 | Exact six-group inventory table for the pinned Wycheproof HMAC-SHA-256 file (ids 1-174); compared xtask/src/os/contract.rs:126 GROUPS (40, unrelated) and rfc4231.rs:18 SIZES.
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:87 - parse	fn	1866..3208 | Reuses wycheproof::reader::Reader, read_notes (:131), read_group (:149) and GROUPS (:48) to parse and verify exact Wycheproof schema and id inventory; compared xtask/src/json.rs:69 parse (45, in xtask binary crate unreachable from crypto tests), rfc4231.rs:37 parse (43) and other 42-46 parsers (cut=18).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:131 - read_notes	fn	3210..3477 | Reuses Reader::{punct, field, next_field, end_object} and read_note (:140) to parse Wycheproof's `notes` object; compared siblings read_note (:140, 41), read_group (:149, 41) and read_case (:189, 40).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:140 - read_note	fn	3479..3727 | Reuses Reader::{punct, field, value, next_field, string, end_object} to validate one Wycheproof note entry; compared siblings read_case (:189, 50), read_group (:149, 46) and read_notes (:131, 41).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:149 - read_group	fn	3729..4995 | Reuses Reader methods and read_case (:189) to validate each Wycheproof testGroup against GROUPS; compared siblings read_note (:140, 46) and read_notes (:131, 41).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:189 - read_case	fn	4997..6285 | Reuses Reader methods, support::decode_hex and support::MacCase to parse and classify each Wycheproof test vector; compared read_note (:140, 50), read_notes (:131, 40) and unrelated 48-score helpers in fuse and xtask.
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:228 - wycheproof_integrity_and_inventory	fn	6287..6905 | Reuses verified_inventory (:399) to assert exact generation (27 x 16B + 27 x 32B) and skip (108 + 12) counts; no candidates listed; compared rfc4231.rs:85.
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:257 - wycheproof_changed_file_and_manifest_fail_integrity	fn	6907..7583 | Reuses CorpusFile::read and CorpusFile::verify on Wycheproof file and manifest mutations; compared rfc4231.rs:92 (84, tests RFC 4231's own manifest lines via the same CorpusFile::verify helper).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:271 - wycheproof_parser_rejects_schema_encoding_and_inventory_changes	fn	7585..10805 | Reuses CorpusFile::read and parse (:87) to exercise every Invalid variant and swapped-disposition check; compared rfc4231.rs:106 (56), verified_inventory (:399, 51), config syntax/tests.rs:28 (45) and rfc4231.rs:85 (44).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:357 - wycheproof_runner_refuses_one_changed_expected_byte	fn	10807..11289 | Reuses verified_inventory (:399) and MacCase::matches_tag to assert a single flipped tag byte fails for 16- and 32-byte tags; compared rfc4231.rs:136 (55, tests RFC 4231 full/truncated cases).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:373 - wycheproof_generation_vectors_match_both_public_modes	fn	11291..12258 | Reuses verified_inventory (:399), Key::new, Wipe::new, hmac_vectors::{erase, streaming}, compute and MacCase::matches_tag on all 54 generation cases; compared hmac_vectors.rs:45 check_public_vectors (56, seeded Vector rows) and unrelated 40-score functions (cut=26).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof.rs:399 - verified_inventory	fn	12260..12377 | Reuses CorpusFile::read (FILE) and parse (:87) across Wycheproof tests; compared xtask/src/os/tests.rs:85 inventory (66, unrelated OS test fixture) and rfc4231/wycheproof tests (43-59).
- [new] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:7 - Invalid	enum	182..330 | Refusal enum for the schema-locked Wycheproof JSON reader; no candidates listed; compared rfc4231.rs:29 BadRow and xtask/src/json.rs ParseError (separate xtask binary crate).
- [new] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:17 - Reader	struct	332..383 | Zero-allocation slice cursor for schema-locked JSON token reading in crypto integration tests (xtask/src/json.rs is in the xtask binary crate and unreachable); compared 40-score Reader structs in fuse, sim and xtask.
- [departure] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:22 impl(<,'a,>,Reader,<,'a,>) new	fn	411..481 | Constructor for wycheproof::reader::Reader; each Rust struct requires its own constructor, distinct from 100-score Wipe::new, fuse/wire.rs:21 Reader::new and time/seam.rs:212 ClockError::new, and 40-80 constructors in config/cache (cut=71).
- [new] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:26 impl(<,'a,>,Reader,<,'a,>) skip_space	fn	487..594 | Trims JSON ASCII whitespace (`' '`, `'\n'`, `'\r'`, `'\t'`) from `self.rest`; compared config syntax/parser.rs:443/189/196/178 (40-72, TOML-like config cursor) and xtask/src/json.rs:99 skip_whitespace (60, in xtask binary crate; cut=28).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:30 impl(<,'a,>,Reader,<,'a,>) take	fn	600..828 | Reuses Reader::skip_space (:26) at :31 before stripping a single symbol char; compared 40-42 score `take` helpers in ironafs-os, ironafs-events and ironafs-fuse (cut=4), all distinct domains.
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:40 impl(<,'a,>,Reader,<,'a,>) punct	fn	834..972 | Reuses Reader::take (:30) at :41, mapping false to Invalid::Syntax; compared sibling finish (:114, 40) and xtask/src/rust_source.rs:1123 punct (40, Rust token predicate).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:44 impl(<,'a,>,Reader,<,'a,>) string	fn	978..1364 | Reuses Reader::punct (:40) at :45 and reads an unescaped printable-ASCII JSON string; compared xtask/src/json.rs:285 Parser::string (40, full escaped JSON string in xtask binary crate) and unrelated 40-score helpers in config, test-support and xdr (cut=1).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:57 impl(<,'a,>,Reader,<,'a,>) field	fn	1370..1553 | Reuses Reader::string (:44) and Reader::punct (:40) at :58-61 to assert an expected object key and `:`; compared siblings next_field (:64, 66), value (:69, 46) and unrelated 40-score helpers in events/fuse (cut=1).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:64 impl(<,'a,>,Reader,<,'a,>) next_field	fn	1559..1688 | Reuses Reader::punct (:40) for `,` and Reader::field (:57) at :65-66; compared siblings field (:57, 66) and value (:69, 40).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:69 impl(<,'a,>,Reader,<,'a,>) value	fn	1694..1872 | Reuses Reader::string (:44) at :70 to match an expected profile string; compared siblings field (:57, 46) and next_field (:64, 40), xtask/src/json.rs:115 Parser::value (43) and config syntax helpers (40; cut=10).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:75 impl(<,'a,>,Reader,<,'a,>) number	fn	1878..2312 | Reuses Reader::skip_space (:26) at :76 and parses a canonical non-negative JSON integer without leading zeros; compared xtask/src/json.rs:205 Parser::number (40, general JSON number in xtask) and unrelated 40-score helpers in events/fuse/xtask, plus support.rs:252 decimal (pre-split field parser).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:86 impl(<,'a,>,Reader,<,'a,>) array	fn	2318..2854 | Reuses Reader::punct (:40) and Reader::take (:30) to read an exact-count JSON array; compared 40-42 score array helpers in xdr, config and sim (cut=3), all distinct formats.
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:107 impl(<,'a,>,Reader,<,'a,>) end_object	fn	2860..3028 | Reuses Reader::take (:30) (mapping trailing fields to Invalid::Field) and Reader::punct (:40) for `}`; no candidates listed; compared sibling array (:86).
- [reuses] crates/ironafs-crypto/tests/it/wycheproof/reader.rs:114 impl(<,'a,>,Reader,<,'a,>) finish	fn	3034..3188 | Reuses Reader::skip_space (:26) at :115 and refuses trailing tokens; compared the five 40-score finish methods in config and crypto (cut=6).
- [new] crates/ironafs-test-support/src/wipe.rs:15 thread_local! SESSION	static	327..399 | Thread-local active wipe session slot for recording/checking scopes; compared linux_mount/abi/stand_in.rs:16 PLAN (60) and test-support capture.rs:31 LOCATION (60), unrelated thread-locals.
- [new] crates/ironafs-test-support/src/wipe.rs:16 thread_local! FAILURE	static	404..473 | Thread-local first-fault latch for wipe protocol errors; compared 60-score thread-local Cells in ironafs-os stand-ins and wipe/tests.rs:15-16, all holding distinct test state.
- [new] crates/ironafs-test-support/src/wipe.rs:21 - TraceError	enum	524..1078 | Protocol fault enum for wipe Scope and callback invariants (Nested, MissingSession, WrongMode, ExcessEvents, Reentrant, Borrowed, Unavailable); no candidates listed; compared clock.rs:103 TimeOverflow.
- [new] crates/ironafs-test-support/src/wipe.rs:40 - Event	struct	1137..1339 | Recorded live slice identity `(address, length)` at wipe callback entry; compared ironafs-events/src/event.rs:210 Event (40) and ironafs-sim/src/witness.rs:49 Event (40), unrelated structs.
- [departure] crates/ironafs-test-support/src/wipe.rs:48 impl(fmt,::,Debug,for,Event) fmt	fn	1373..1509 | Rust requires a separate Debug impl per type; intentionally redacts `address` and `length` as `Event { .. }`, whereas ironafs-events/src/event.rs:219 Debug for Event (120) prints event name, direct flag and field names, and 90-score schema.rs impls (cut=119) format unrelated config types.
- [new] crates/ironafs-test-support/src/wipe.rs:55 - Report	struct	1586..1793 | Finished wipe trace holding ordered `events` and `nonzero` ordinals; compared four 40-score Report structs in sim and xtask (witness, reuse_report, census, workflows), all unrelated.
- [new] crates/ironafs-test-support/src/wipe.rs:62 - Session	struct	1795..1908 | Internal active thread-local wipe session state (eraser, capacity limit, reentrancy guard, Report); compared ironafs-fuse/src/session.rs:42 Session (40) and xtask/src/wipe/capture.rs:192 Session (40), unrelated.
- [new] crates/ironafs-test-support/src/wipe.rs:74 - Scope	struct	2025..2108 | `!Send`/`!Sync` RAII guard owning the current thread's wipe Session; compared xtask/src/reuse_report/items.rs:48 Scope (40) and xtask/src/seams/census.rs:43 Scope (40), unrelated.
- [reuses] crates/ironafs-test-support/src/wipe.rs:83 impl(Scope) recording	fn	2301..2406 | Reuses Scope::start (:95) with `None` at :84; no candidates listed; compared sibling Scope::checking (:91).
- [reuses] crates/ironafs-test-support/src/wipe.rs:91 impl(Scope) checking	fn	2588..2721 | Reuses Scope::start (:95) with `Some(erase)` at :92; no candidates listed; compared sibling Scope::recording (:83).
- [reuses] crates/ironafs-test-support/src/wipe.rs:95 impl(Scope) start	fn	2727..3534 | Reuses with_slot (:166) to check nesting/latched faults and install a pre-allocated Session; compared xdr support.rs:453 with_capacity (60) and 40-43 score start/report methods (random, hmac256, sched, wipe; cut=1).
- [reuses] crates/ironafs-test-support/src/wipe.rs:125 impl(Scope) count	fn	3701..3821 | Reuses with_session (:177) at :126 to read current logged event count; compared wipe/tests.rs:30 fill (60, calls with_session directly) and unrelated 40-score count methods in config, events and sim (cut=1).
- [reuses] crates/ironafs-test-support/src/wipe.rs:133 impl(Scope) report	fn	3992..4539 | Reuses with_slot (:166) at :134 to check FAILURE, take the Session and return its Report before dropping Scope; compared 40-42 score report methods in xtask, crypto and test-support (cut=5).
- [reuses] crates/ironafs-test-support/src/wipe.rs:153 impl(Drop,for,Scope) drop	fn	4569..4841 | Reuses with_slot (:166) and latch (:183) to clear SESSION and FAILURE on scope exit or unwind; compared 80-score Drop impls in crypto and os (cut=28), each cleaning a distinct type.
- [new] crates/ironafs-test-support/src/wipe.rs:166 - with_slot	fn	4845..5170 | Shared thread-local borrow helper mapping TLS unavailability and RefCell borrow conflicts to TraceError, reused by start, report, drop and with_session; no candidates listed; compared capture.rs:31.
- [reuses] crates/ironafs-test-support/src/wipe.rs:177 - with_session	fn	5172..5359 | Reuses with_slot (:166) at :178 and maps None to TraceError::MissingSession, reused by count, wipe and wipe/tests.rs:30; no candidates listed; compared with_slot (:166).
- [new] crates/ironafs-test-support/src/wipe.rs:183 - latch	fn	5361..5520 | Records the first TraceError in FAILURE without overwriting an earlier fault, reused by Scope::drop and wipe; no candidates listed; compared with_slot (:166).
- [reuses] crates/ironafs-test-support/src/wipe.rs:192 - record	fn	5583..5642 | Reuses wipe (:205) with `checking = false` at :193; compared hmac256/tests.rs:221 record_private (66, pure-library atomic recorder unable to import wipe under `check-pure`) and 40-score helpers (cut=18).
- [reuses] crates/ironafs-test-support/src/wipe.rs:197 - check	fn	5719..5776 | Reuses wipe (:205) with `checking = true` at :198; compared unrelated 40-score check/eraser helpers across config and crypto (cut=42).
- [departure] crates/ironafs-test-support/src/wipe.rs:201 - zero	fn	5778..5826 | Private one-line `bytes.fill(0)` default eraser for Scope::recording and wipe/tests.rs; separate compilation unit from `hmac256/tests.rs:12 clear` (100, forbidden from importing `wipe` by `check-pure`) and `tests/it/hmac_vectors.rs:20 erase` (100); also compared keep_last (80), zero_to_capacity (80) and record_private (40; cut=9).
- [reuses] crates/ironafs-test-support/src/wipe.rs:205 - wipe	fn	5828..7040 | Reuses with_session (:177), zero (:201) and latch (:183) to enforce mode/capacity/reentrancy, log Event, run eraser and read back nonzero bytes; compared 40-43 score wipe functions in xdr, xtask, sha256 and mem_wipe, all distinct layers.
- [new] crates/ironafs-test-support/src/wipe/tests.rs:14 thread_local! ERASE_CALLS	static	387..444 | Thread-local counter verifying the checking eraser runs once per slice in wipe unit tests; compared 60-86 score thread-local Cell<usize> statics in ironafs-os stand-ins, unrelated.
- [new] crates/ironafs-test-support/src/wipe/tests.rs:15 thread_local! ERASED	static	449..521 | Thread-local last-erased `(addr, len)` slot for wipe unit tests; compared 60-score thread-local Cells in ironafs-os stand-ins, wipe.rs:16 FAILURE and sibling :16 ENTRY_COUNT.
- [new] crates/ironafs-test-support/src/wipe/tests.rs:16 thread_local! ENTRY_COUNT	static	526..594 | Thread-local event-count snapshot captured inside `fill` to prove logging precedes erasure; compared 60-score thread-local Cells in ironafs-os stand-ins, wipe.rs:16 FAILURE and sibling :15 ERASED.
- [new] crates/ironafs-test-support/src/wipe/tests.rs:20 - assert_event	fn	598..884 | Asserts a logged Event's address and length at `ordinal` without printing addresses; no candidates listed; compared ironafs-crypto/tests/it/wipe/trace.rs:61 compare.
- [departure] crates/ironafs-test-support/src/wipe/tests.rs:26 - identity	fn	886..974 | Private unit-test one-line `(bytes.as_ptr().addr(), bytes.len())` helper; matches hmac256/tests.rs:232 identity (140), which cannot import `ironafs_test_support::wipe` under `check-pure` (xtask/src/pure.rs:81 TEST_SUPPORT_NAMES), and unrelated 40-score identity functions in xtask.
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:30 - fill	fn	976..1269 | Reuses super::with_session, identity (:26) and super::zero to observe checking-callback ordering; compared reenter (:179, 65), Scope::count (60), Rng::fill impls (41) and clear (40; cut=15).
- [new] crates/ironafs-test-support/src/wipe/tests.rs:39 - no_op	fn	1271..1296 | Empty `fn(&mut [u8])` test eraser for nonzero read-back and protocol-fault tests; compared 40-score slice functions (clear, record_private, erase, mem_wipe::wipe, record; cut=5), all of which write zeroes.
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:42 - recording_wipes_and_reports_live_slices_in_order	fn	1298..1972 | Reuses Scope::recording, identity (:26), record and assert_event (:20); compared sibling wipe tests (44-50) and crypto wipe.rs:21 (44; cut=1).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:63 - checking_calls_the_bound_eraser_once_on_each_nonzero_slice	fn	1974..3019 | Reuses Scope::checking, fill (:30), identity (:26), check and assert_event (:20); compared sibling wipe tests (40-57) and crypto wipe.rs:21 (52).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:87 - checking_reports_the_last_nonzero_byte_without_repairing_it	fn	3021..3554 | Reuses Scope::checking, keep_last (:88) and check to prove partial erasure is flagged without altering remaining bytes; compared keep_last (:88, 67), sibling tests (44-54) and crypto wipe.rs:21 (53; cut=5).
- [new] crates/ironafs-test-support/src/wipe/tests.rs:88 checking_reports_the_last_nonzero_byte_without_repairing_it keep_last	fn	3100..3221 | Local intentionally-broken eraser zeroing all but the last byte for :87; compared 80-score complete zeroers (clear, erase, zero) and record_private (40; cut=6), which zero the whole slice.
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:105 - checking_reports_each_no_op_on_nonzero_data	fn	3556..3952 | Reuses Scope::checking, no_op (:39) and check to verify empty slices pass while nonzero slices are flagged; compared sibling tests (40-57) and crypto wipe.rs:21 (49).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:120 - scope_rejects_nesting_without_replacing_the_active_session	fn	3954..4233 | Reuses Scope::{recording, checking}, no_op (:39) and record to assert TraceError::Nested preserves the active scope; compared sibling protocol-fault tests (:128, :142, :153, 45-59).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:128 - scope_surfaces_a_callback_without_a_session	fn	4235..4657 | Reuses record, check, Scope::{recording, checking} and no_op (:39) to assert TraceError::MissingSession is latched and cleared; compared sibling tests (:120, :153, :219, 45-59).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:142 - scope_rejects_the_wrong_mode	fn	4659..4988 | Reuses Scope::{recording, checking}, record, check and no_op (:39) to assert TraceError::WrongMode in both directions; compared sibling tests (:120, :153, :178, 43-58).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:153 - scope_reports_an_extra_event_even_during_unwind	fn	4990..5502 | Reuses Scope::recording, record, Owner (:190) and Marker (:188) to assert TraceError::ExcessEvents survives unwind; compared sibling tests (45-50) and crypto wipe.rs:319/347 (45; cut=2).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:168 - scope_latches_a_borrow_conflict	fn	5504..5776 | Reuses Scope::recording, super::SESSION and record to assert TraceError::Borrowed is latched; no candidates listed; compared sibling protocol-fault tests (:120..:178).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:178 - scope_rejects_a_reentrant_callback	fn	5778..6073 | Reuses Scope::checking, reenter (:179) and check to assert TraceError::Reentrant; compared sibling :142 (56) and local reenter (:179, 45).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:179 scope_rejects_a_reentrant_callback reenter	fn	5832..5925 | Local reentrant eraser calling record and super::zero for :178; compared fill (:30, 65), enclosing :178 (45) and 40-score zeroers (cut=6).
- [departure] crates/ironafs-test-support/src/wipe/tests.rs:188 - Marker	struct	6075..6089 | Private zero-sized panic payload for unwind tests in wipe/tests.rs; must stay private and distinct from ironafs-crypto/tests/it/wipe.rs:304 Marker (100) and unrelated 60-score unit structs in ironafs-sim (cut=23) so `is::<Marker>()` uniquely matches this module's panic.
- [new] crates/ironafs-test-support/src/wipe/tests.rs:190 - Owner	struct	6091..6122 | Test-only Drop wrapper around `&mut [u8]` calling `record` on unwind in :153 and :199; no candidates listed; compared ironafs-os/src/fdpass/tests/held.rs:21 Held.
- [departure] crates/ironafs-test-support/src/wipe/tests.rs:193 impl(Drop,for,Owner,<,'_,>) drop	fn	6154..6204 | Rust requires a separate Drop impl per type; calls `record(self.0)` to test wipe-on-unwind, whereas ironafs-os/src/fdpass/tests/held.rs:24 Held::drop (120) logs a stand-in fd integer and 80-score Drop impls (cut=30) belong to unrelated types.
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:199 - recording_keeps_drop_order_when_an_owner_unwinds	fn	6208..6831 | Reuses Scope::recording, Owner (:190), Marker (:188), record, assert_event (:20) and identity (:26); compared sibling tests (45-50) and crypto wipe.rs:21/319/347 (40; cut=5).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:219 - dropping_a_scope_on_return_or_unwind_clears_the_session	fn	6833..7244 | Reuses Scope::recording, record and Marker (:188) to verify Drop resets TLS state on normal exit and unwind; compared sibling tests (40-55) and crypto wipe.rs:319/347 (44-48).
- [reuses] crates/ironafs-test-support/src/wipe/tests.rs:234 - concurrent_threads_keep_their_modes_and_logs_isolated	fn	7246..8390 | Reuses Scope::{recording, checking}, record, check, no_op (:39), assert_event (:20) and identity (:26) across two synchronized threads; compared sibling tests (:42, :87, :199, 40-45).
- [new] crates/xtask/src/deps/purpose.rs:142 - JointGrant	struct	4802..4941 | Table row binding one shared test/fuzz Grant to two named purpose modules; no candidates listed; compared Grant (:115) and Purpose (:126).
- [extends] crates/xtask/src/deps/purpose.rs:149 - Algorithm	struct	5015..5254 | Extends base purpose.rs:142 Algorithm with `prerequisites: &'a [&'a str]` for directed private algorithm edges (`hmac256 -> sha256`); no candidates listed; compared Purpose (:126).
- [extends] crates/xtask/src/deps/purpose.rs:161 - Purposes	struct	5256..5559 | Extends base purpose.rs:148 Purposes with `joint_tests: &'a [JointGrant<'a>]`; no candidates listed; compared JointGrant (:142).
- [extends] crates/xtask/src/deps/purpose.rs:168 impl(Purposes,<,'_,>) NONE	const	5585..5719 | Extends base purpose.rs:154 Purposes::NONE to initialize `joint_tests: &[]`; compared ironafs-events/src/render.rs:25 Limits::NONE (40, unrelated).
- [new] crates/xtask/src/deps/purpose.rs:174 impl(Purposes,<,'_,>) grants	fn	5725..6037 | Yields all Grants for a Purpose (per-purpose `tests` chained with matching `joint_tests`), reused by naming (:610) and allowed_word (:749); no candidates listed; compared Grant::matches (:593).
- [extends] crates/xtask/src/deps/purpose.rs:184 - PURPOSES	const	6041..7823 | Extends base purpose.rs:160 PURPOSES with `opaque_reference_hmac`, `hmac256` (prerequisite `sha256`), and joint test grants for `it` and `ironafs-crypto_sha256_split`; no candidates listed; compared self_test/purpose_grants.rs:57 TABLE_PAIR.
- [extends] crates/xtask/src/deps/purpose.rs:281 - stale_allowances	fn	9281..12451 | Extends base purpose.rs:232 stale_allowances to check joint grants via shared check_grant (:292) and call check_relationships (:383); compared unrelated 40-score functions in xtask/src/os/ (cut=2).
- [new] crates/xtask/src/deps/purpose.rs:292 stale_allowances check_grant	closure	9648..10426 | Local closure extracting Z1/Z2 grant validation so per-purpose and joint grants run the exact same checks in stale_allowances (:281); no candidates listed; compared Grant::matches (:593).
- [new] crates/xtask/src/deps/purpose.rs:383 - check_relationships	fn	12453..14094 | Validates Z2 invariants on joint-grant member pairs and algorithm prerequisite references, called from stale_allowances (:281); no candidates listed; compared stale_allowances (:281).
- [extends] crates/xtask/src/deps/purpose.rs:492 - check_table	fn	15399..17392 | Extends base purpose.rs:379 check_table empty-table early return to also check `purposes.joint_tests.is_empty()` so joint-only tables are validated; compared xtask pure/self_test.rs:1069 (41) and purpose/walk.rs:636 (40).
- [extends] crates/xtask/src/deps/purpose.rs:604 - TABLE	const	19123..19189 | Widens base purpose.rs:488 TABLE from private to `pub(super)` for reuse in self_test/purpose_grants.rs and purpose/tests.rs; compared ironafs-fuse/src/opcode/tests.rs:10 TABLE (40, unrelated).
- [extends] crates/xtask/src/deps/purpose.rs:610 - naming	fn	19191..23921 | Extends base purpose.rs:494 naming to iterate `purposes.grants(purpose)` (:174), pass `purposes` to check_names, and admit declared algorithm prerequisites in K2's `allowed` set; compared sibling functions in purpose.rs (40; cut=1).
- [extends] crates/xtask/src/deps/purpose.rs:749 - allowed_word	fn	23923..24940 | Extends base purpose.rs:627 allowed_word to accept `purposes` and query `purposes.grants(purpose)` (:174) for both per-purpose and joint grants; compared siblings naming (:610) and protected (:858) (40).
- [extends] crates/xtask/src/deps/purpose.rs:813 - check_names	fn	25976..27526 | Extends base purpose.rs:691 check_names to forward `purposes` to allowed_word (:749); compared xtask pure/self_test.rs:1069 (48) and purpose.rs:488 check (41).
- [extends] crates/xtask/src/deps/purpose/tests.rs:777 - stale_allowances_reject_missing_production_entries_and_shared_grants	fn	24578..27262 | Extends base purpose/tests.rs:777 fixture table literal with `prerequisites: &[]` and `joint_tests: &[]`; compared unrelated 40-score fixture helpers in xtask cell, deps and grants.
- [reuses] crates/xtask/src/deps/purpose/tests.rs:936 - joint_only_table_rejects_unresolved_members	fn	29849..31350 | Reuses fixture::{test_dir, with_fresh_dir, git, remove_dir}, Fixture::load and purpose::check_table to pin B08 joint-only table validation; compared 40-score fixture runners in deps/self_test and purpose_grants (cut=1).
- [new] crates/xtask/src/deps/purpose/tests.rs:978 - production_table_pins_the_two_purposes_and_joint_targets	fn	31352..33579 | Unit test pinning the exact production PURPOSES table (purposes, algorithms, prerequisites and joint_tests) without raw purpose-word tokens; no candidates listed; compared purpose.rs:184 PURPOSES.
- [new] crates/xtask/src/deps/self_test.rs:36 - IT_GRANT	const	1467..1643 | Extracted from base FIXTURE_GRANTS for shared reuse by FIXTURE_GRANTS (:48) and self_test/purpose_grants.rs:31 JOINT_IT; no candidates listed; compared sibling FUZZ_GRANT (:42).
- [new] crates/xtask/src/deps/self_test.rs:42 - FUZZ_GRANT	const	1644..1794 | Extracted from base FIXTURE_GRANTS for shared reuse by FIXTURE_GRANTS (:48) and self_test/purpose_grants.rs:35 JOINT_FUZZ; no candidates listed; compared sibling IT_GRANT (:36).
- [reuses] crates/xtask/src/deps/self_test.rs:48 - FIXTURE_GRANTS	const	1795..1856 | Refactored base :34 to reuse extracted IT_GRANT (:36) and FUZZ_GRANT (:42); no candidates listed; compared purpose_grants.rs:31-35.
- [new] crates/xtask/src/deps/self_test.rs:57 - FIRST_ALGORITHM	const	2157..2327 | Extracted from base FIXTURE_TABLE (with `prerequisites: &[]`) for reuse by FIXTURE_TABLE (:62) and purpose_grants.rs:57 TABLE_PAIR; no candidates listed; compared purpose_grants.rs:52 KEYED_ALGORITHM.
- [extends] crates/xtask/src/deps/self_test.rs:62 - FIXTURE_TABLE	const	2328..2467 | Extends base self_test.rs:56 to reuse FIRST_ALGORITHM (:57) and set `joint_tests: &[]`; no candidates listed; compared TWO_PURPOSES (:67).
- [extends] crates/xtask/src/deps/self_test.rs:67 - TWO_PURPOSES	const	2468..2878 | Extends base self_test.rs:63 with `joint_tests: &[]`; no candidates listed; compared FIXTURE_TABLE (:62).
- [extends] crates/xtask/src/deps/self_test.rs:1296 - run_purpose_fixtures	fn	36814..40781 | Extends base self_test.rs:1291 to invoke `purpose_grants::run(dir, output)` after the legacy purpose plants; compared purpose_grants.rs:155 run (60, called here), reuse_report requirement.rs:422 run (60) and 40-score self-test helpers.
- [extends] crates/xtask/src/deps/self_test.rs:1675 - CASES	const	51671..106148 | Extends base self_test.rs:1670 CASES with B12 (`ironafs-crypto` normal OS dep) and B11 (`ironafsd` normal test-support dep) plants and labels existing B11 build-dep plant; compared 40-score CASES tables in crypto/xtask (cut=7).
- [extends] crates/xtask/src/deps/self_test.rs:3368 - CONTROLS	const	115094..116401 | Extends base self_test.rs:3339 CONTROLS to add `ironafs-os` to `ironafs-crypto`'s `[dev-dependencies]` control (B12); compared 40-score CONTROLS tables in xtask abi and pure.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:20 - SECOND_FILE	const	572..649 | Fixture path for the second purpose module in B01-B11 self-tests; no candidates listed; compared self_test.rs:31 PURPOSE_SOURCE.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:21 - KEYED	const	650..693 | Crate-relative path for the fixture keyed algorithm file; no candidates listed; compared self_test.rs:32 ALGORITHM_SOURCE.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:22 - SECOND	const	694..744 | Crate-relative path for the second fixture purpose file; compared 40-score SECOND constants in events, time and reuse_report, all unrelated.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:23 - IT	const	745..803 | Repository-relative path to fixture `tests/it/main.rs` reused across B01-B10 assertions; no candidates listed; compared self_test.rs:36 IT_GRANT.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:24 - FUZZ	const	804..842 | Repository-relative path to fixture `fuzz/src/main.rs` reused across B01-B05 assertions; compared xtask/src/length/self_test.rs:16 FUZZ (40, unrelated).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:25 - HELPER	const	843..907 | Repository-relative path to shared fixture helper reached by both `it` and `fuzz`; no candidates listed; compared sibling IT (:23) and FUZZ (:24).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:26 - LIB	const	908..1028 | Fixture `ironafs-crypto/src/lib.rs` declaring both algorithms and both purposes; compared xtask/src/reuse_report/self_test.rs:22 LIB (40, unrelated) and self_test.rs:33 LIBRARY.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:27 - SECOND_SOURCE	const	1029..1254 | Minimal guarded-surface source for `fixture_purpose_two` (Key, Computation, Wipe); no candidates listed; compared self_test.rs:95.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:28 - KEYED_SOURCE	const	1255..1373 | Minimal fixture keyed algorithm calling its declared prerequisite `crate::fixture_algorithm::digest()`; no candidates listed; compared self_test.rs:90.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:30 - MEMBERS	const	1374..1448 | Two-purpose member array shared by JOINT_IT (:31) and JOINT_FUZZ (:35); compared xtask/src/fuzz/manifest/self_test.rs:20 MEMBERS (40, unrelated).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:31 - JOINT_IT	const	1449..1540 | Reuses MEMBERS (:30) and super::IT_GRANT (self_test.rs:36); no candidates listed; compared sibling JOINT_FUZZ (:35).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:35 - JOINT_FUZZ	const	1541..1636 | Reuses MEMBERS (:30) and super::FUZZ_GRANT (self_test.rs:42); no candidates listed; compared sibling JOINT_IT (:31).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:39 - FIRST	const	1637..1734 | Reuses super::FIRST_PURPOSE (self_test.rs:49) via struct update with `production: None` and `tests: &[]`; compared reuse_report/self_test/requirement.rs:14 FIRST (40, unrelated).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:44 - SECOND_ROW	const	1735..1972 | Fixture Purpose entry for `fixture_purpose_two` mirroring `opaque_reference_hmac`'s storage fields; no candidates listed; compared FIRST (:39).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:52 - KEYED_ALGORITHM	const	1973..2154 | Fixture Algorithm entry for `fixture_keyed` with prerequisite `fixture_algorithm`; no candidates listed; compared self_test.rs:57 FIRST_ALGORITHM.
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:57 - TABLE_PAIR	const	2155..2332 | Reuses FIRST (:39), SECOND_ROW (:44), super::FIRST_ALGORITHM, KEYED_ALGORITHM (:52), JOINT_IT (:31) and JOINT_FUZZ (:35); no candidates listed; compared self_test.rs:62 FIXTURE_TABLE.
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:62 - BOTH	const	2333..2418 | Fixture helper source importing both fixture purposes; no candidates listed; compared DIRECT (:66), ALIAS (:67), GLOB (:68).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:63 - IT_LOADER	const	2419..2457 | Fixture `tests/it/main.rs` body loading `helper`; no candidates listed; compared sibling FUZZ_LOADER (:64).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:64 - FUZZ_LOADER	const	2458..2576 | Fixture `fuzz/src/main.rs` body loading `helper.rs` via `#[path]`; no candidates listed; compared sibling IT_LOADER (:63).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:66 - DIRECT	const	2577..2653 | Direct path reference fixture snippet for B01-B03; no candidates listed; compared siblings ALIAS (:67) and GLOB (:68).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:67 - ALIAS	const	2654..2749 | Aliased import fixture snippet for B01-B03; compared xtask/src/workflows/yaml.rs:84 ALIAS (40, unrelated) and siblings DIRECT (:66), GLOB (:68).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:68 - GLOB	const	2750..2831 | Glob import fixture snippet for B01-B03; no candidates listed; compared siblings DIRECT (:66) and ALIAS (:67).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:70 - shared_fixture	fn	2833..3647 | Reuses super::purpose_fixture (self_test.rs:83, 77) at :71 and super::purpose_fuzz (self_test.rs:1291) at :85 to build the clean two-purpose shared-target fixture; compared 42-63 score fixture builders in seams, grants and pure (cut=3).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:95 - set_source	fn	3649..3952 | Reuses Fixture::file and Fixture::root_file to write either crate or workspace-root fixture paths; compared super::purpose_fuzz (self_test.rs:1291, 40, writes fuzz manifest and main).
- [new] crates/xtask/src/deps/self_test/purpose_grants.rs:106 - Cases	struct	3954..4024 | Test-runner context holding temp directory and output writer for B01-B11 plants; compared xtask/src/reuse_report/self_test/requirement.rs:37 Cases (40, unrelated).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:112 impl(Cases,<,'_,>) check	fn	4047..5296 | Reuses Fixture::load, fixture::git, purpose::check_table, super::report and Error::self_test_findings (with Z1/Z2 uniqueness check); compared 44-45 score check helpers in xtask and sim (cut=36).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:143 impl(Cases,<,'_,>) plant	fn	5302..5601 | Reuses shared_fixture (:70) and Cases::check (:112) with TABLE_PAIR (:57); compared unrelated 40-score plant helpers in ironafs-os and xtask.
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:155 - run	fn	5605..6073 | Reuses Cases::check (:112), shared_fixture (:70) and the eight B01-B11 scenario functions (:169..:621); compared run_purpose_fixtures (self_test.rs:1296, 60, calls this) and 42-48 score xtask runners (cut=53).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:169 - purpose_access	fn	6075..8802 | Reuses Cases::plant (:143), set_source (:95) and DIRECT/ALIAS/GLOB snippets for B01-B04 access and re-export cases; compared sibling scenario helpers (:258, :286, :500, :566, :621, 46-53; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:258 - forwarding	fn	8804..9877 | Reuses Cases::plant (:143) and set_source (:95) for B05 forwarding cases; compared sibling scenario helpers (43-53) and purpose.rs:21 forwarding (40, the production rule under test; cut=3).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:286 - grant_components	fn	9879..11567 | Reuses Cases::plant (:143), Cases::check (:112), shared_fixture (:70) and IT_GRANT/JOINT_FUZZ/TABLE_PAIR for B06 grant-component and rename cases; compared sibling scenario helpers (46-80; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:358 - grant_members	fn	11569..13023 | Reuses Cases::check (:112), shared_fixture (:70) and FIXTURE_GRANTS/TABLE_PAIR for B07 member-scope cases; compared sibling scenario helpers (42-68; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:407 - grant_declarations	fn	13025..15530 | Reuses Cases::check (:112), Cases::plant (:143), shared_fixture (:70) and super::purpose_fuzz for B08 stale/duplicate/invalid joint-grant declaration cases; compared sibling scenario helpers (43-72; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:500 - private_paths	fn	15532..17536 | Reuses Cases::plant (:143), Cases::check (:112), shared_fixture (:70) and set_source (:95) for B09 directed private prerequisite cases; compared sibling scenario helpers (47-80; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:566 - guarded_surface	fn	17538..18982 | Reuses Cases::plant (:143) and SECOND_SOURCE/LIB for B10 guarded-surface, re-export, second-edge and doc-mention cases; compared sibling scenario helpers (46-50; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants.rs:621 - shipped_bindings	fn	18984..19976 | Reuses Cases::plant (:143) to verify B11 refuses shipped binary Wipe bindings to local, test-support and OS wipers; compared sibling scenario helpers (44-50; cut=2).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants/tests.rs:11 - shared_layout_accepts_both_named_targets	fn	279..726 | Reuses fixture::{test_dir, remove_dir}, shared_fixture, Cases::check and TABLE_PAIR to isolate the B01 shared-target control; compared sibling :26 (40), purpose/tests.rs:936 (40) and xdr roundtrip.rs:421 (40).
- [reuses] crates/xtask/src/deps/self_test/purpose_grants/tests.rs:26 - declared_private_prerequisite_is_available_to_its_algorithm_file	fn	728..1267 | Reuses fixture::{test_dir, remove_dir}, shared_fixture, Cases::check and TABLE_PAIR to isolate the B09 private-prerequisite control; compared sibling :11 (40), purpose/tests.rs:936 (40) and xdr roundtrip.rs:421 (49).


Report: `cargo xtask reuse-report 50859e62..40315340` (floor 40, cap 5),
322 added or changed definitions.

- Writer: `gemini:gemini-4-neon-high`, repository access at `40315340`,
  322 verdicts, no `[finding]`.
- Verifier: `glm:glm-5.3`, effort high, reading only, a second
  non-author family. It reconciled 322 of 322 rows and found one wrong
  reason (`decode_hex`: only its visibility changed) and three stale line
  citations. All four are corrected above. The labels stood.
- Carried to `2ac37c7a`: that commit adds comments citing RFC 2104 and
  FIPS 198-1 to three `Core` methods. Their identities moved by line and
  span only; the three verdicts are carried unchanged with the new spans.
  The other 319 rows are identical in both reports.

Manual and other rows:

- Manual .gitleaksignore: adds the new repository-root gitleaks allowlist with SPDX header and fingerprints scoped exclusively to Project Wycheproof's published HMAC-SHA-256 test keys in `hmac_sha256_test.json`; compared against `.github/` and `REUSE.toml` conventions; consistent, no issues.
- Manual Cargo.toml: adds `ironafs-os = { path = "crates/ironafs-os", version = "=0.0.0" }` in alphabetical order under `[workspace.dependencies]`; compared neighboring workspace dependency entries (`ironafs-test-support`, `ironafs-time`, `ironafs-vfs`); matches exact format.
- Manual REUSE.toml: adds `hmac_seeded.txt` to the GPL-3.0-or-later fixture list and adds three third-party annotation blocks for `rfc4231.rs`, `hmac_sha256_test.json` (Apache-2.0) and `ietf-rfc4231/NOTICE` (`LicenseRef-RFC4231-Values`); compared existing `sha256_*.txt` entries and `LICENSES/`; consistent.
- Manual crates/ironafs-crypto/Cargo.toml: adds target-gated `[target.'cfg(not(all(target_os = "macos", target_arch = "x86_64")))'.dev-dependencies] ironafs-os.workspace = true` for wipe integration tests while keeping normal dependencies pure; compared sibling pure crates' manifests and `check-deps` controls; consistent.
- Manual crates/ironafs-crypto/src/lib.rs: declares private `mod hmac256;` and `pub mod opaque_reference_hmac;` and updates the crate-level ADR 0004 C5.1 doc note beside `ipc_schema_sha256` and `sha256`; compared existing module declarations in `lib.rs` and `check-deps` K1/K2 rules; consistent.
- Removed crates/ironafs-crypto/src/sha256.rs:131 impl(State) final_blocks fn 3155..3917: folded into `State::finalize` (:122) so padding runs in place on `self.block` without copying keyed state onto the stack; callers in `sha256/tests.rs` were updated to test `State::finalize` directly; no dangling references remain.
- Manual crates/ironafs-crypto/tests/conformance/ietf-rfc4231/NOTICE: adds the verbatim five-line Internet Society (2005) BCP 78 notice for RFC 4231 values, covered by `REUSE.toml` and `docs/provenance.md`; compared conformance directory layout with `wycheproof-hmac-sha256/`; consistent.
- Manual crates/ironafs-crypto/tests/conformance/wycheproof-hmac-sha256/hmac_sha256_test.json: adds the unmodified Project Wycheproof v0.9 HMAC-SHA-256 test vector file (174 cases), pinned by SHA-256 in `SOURCE.md` and `tests/it/wycheproof.rs` and covered by `REUSE.toml` and `docs/provenance.md`; consistent.
- Manual crates/ironafs-crypto/tests/fixtures/vectors/hmac_seeded.txt: adds 1,820 independent seeded HMAC-SHA-256 vectors with SPDX and generation metadata header, validated by `tests/it/support.rs` and `tests/it/hmac_vectors.rs`; compared sibling `sha256_seeded.txt` and `GENERATION.md`; consistent.
- Manual crates/ironafs-crypto/tests/it/main.rs: wires `hmac_vectors`, `rfc4231`, `wycheproof` and target-gated `wipe` beside existing `random`, `seed_replay`, `sha256_split`, `sha256_split_invariants`, `sha256_vectors` and `support`; compared existing module declarations and `Cargo.toml` target gate; consistent.
- Moved crates/ironafs-crypto/tests/it/support.rs:55 impl(<,T,>,Vector,<,T,>) check_digest fn 1325..1611 (from impl(Vector) check_digest 1312..1598): body unchanged when `Vector` gained generic parameter `T = Input` so both SHA-256 and HMAC vector rows reuse `check_digest`; compared callers in `sha256_vectors.rs`, `hmac_vectors.rs` and `wipe.rs`; consistent.
- Manual crates/ironafs-test-support/src/lib.rs: adds `pub mod wipe;` in alphabetical order beside `timing` and `wire`; compared existing module exports in `ironafs-test-support/src/lib.rs`; consistent.
- Manual fuzz/decoders.tsv: updates the `ironafs-crypto` crate and `ironafs-crypto_sha256_split` property descriptions to note both SHA-256 and HMAC-SHA-256 share the 4,096-byte split property; compared neighboring rows and `fuzz/registry.rs` schema; consistent.
- Manual fuzz/fuzz_targets/ironafs-crypto_sha256_split.rs: updates the module doc comment to reflect both SHA-256 and HMAC-SHA-256; harness continues to include `sha256_split_invariants.rs` via `#[path]` and call `check_input(input)`; compared sibling fuzz targets; consistent.

## Planted variants and compiler probes

Specification §10.5's M1 to M7 and M5K are the planted variants of the
design's D6.5. Each ran on a disposable copy of the tree, in debug and
release, at T7 (`388421fd`) and again at T8 (`42e3a935`); the clean copy
passed before and after each plant. W01 to W13 are the tests in
`crates/ironafs-crypto/tests/it/wipe.rs` (W12 in `src/hmac256/tests.rs`).

| Plant | What it changes | Rejected by |
|---|---|---|
| M1 | Omits the inner-pad wipe | W03–W07 (one missing event); W12 |
| M2 | Omits the outer-state wipe | W03–W07 (three missing events); W12 |
| M3 | Omits the caller-slice wipe on acceptance, and separately on refusal | W02 and W09 (acceptance); W01 and W09 (refusal) |
| M4a | Wipes the inner pad twice in place of the outer pad | W03–W07 (overlap); W12 (outer pad address) |
| M4b | Wipes the inner state twice in place of the outer state | W03–W07 (three overlaps); W12 |
| M4c | Both substitutions | W03–W07 (four overlaps); W12 |
| M5 | Wipes a fresh 64-byte array in place of the inner pad | W12 (address); W03 passes, as designed |
| M5K | Wipes a fresh 32-byte array in place of the key | W12 (address); W02 passes, as designed |
| M6 | Binds a no-op to the checking wiper | W02 and the 8-, 32- and 64-byte read-back checks; W13 confirms the comparator rejects it |
| M7 | Omits the byte-count field's wipe, and separately swaps the state wipe order | W03 and W12 (omission); W12 (swap) |

The comparator's own controls are the `comparator_*` tests in
`tests/it/wipe/trace/tests.rs`. T8 also planted, and its tests rejected:
the W08 length caps at 96 and 95 bytes (a cap that refuses the prefix,
one that accepts the extra byte, and wrappers that swallow or replace
`TooLong`); the SHA limit and finalisation defects; the omission of each
key width's last byte; and hashing a 64-byte key or truncating a 65-byte
one.

Compiler refusal probes, each a snippet built against the crate at T3
(`c55a9c21`); T8 repeated the owned array, `Clone`, storage field,
equality and verify probes. A positive control compiled construction,
updates, finish and access to the reference. These were refused: an
owned key array passed to `Key::new` (E0308); `Clone`, `Copy` and
`Default` on `Key`, `Computation` and `Reference` (E0277); a key byte
accessor (E0599); the key's storage field (E0616); `==` on `Reference`
(E0369); and a verification function, as a call (E0425) and as an import
(E0432).

## Code review

Pinned clones of the branch, reading only, remotes removed.

| Seat | Served model, effort, route | Range | Verdict | Findings |
|---|---|---|---|---|
| First code seat | `glm:glm-5.4`, high, GLM lane | `50859e62..91cf5a86` | PASS | 1 minor |
| Security seat | `gemini:gemini-4-neon-high`, high, Antigravity CLI, repository access | `50859e62..b6ab2f6e` | PASS (uncalibrated on IronAFS) | none |

- First seat's minor (kind: consistency): the HMAC steps cited no
  standard and the edition rows E78 and E79 were pending. Fixed at
  `2ac37c7a` (comments citing RFC 2104 §2 and FIPS 198-1 §4; the edition
  checks recorded). Nothing else changed in code.
- The security seat read the change after that fix, at `b6ab2f6e`.

## Whole-change read (step 8)

A fresh `glm:glm-5.4` session (effort high, reading only) read the full
substantive diff. Pins: target base `50859e62`, pull request head
`b6ab2f6e`, candidate squash tree
`15ce16450c3e0d5c83a2f83c2e977eea611bfcfd`. Verdict PASS, two minors
(kind: consistency): the specification's compiler probes and its M1 to
M7 had no record a reader could find. Both are recorded above, in this
record only. The specification and the code did not change, so the
read covers the candidate: the later commit is review-only bookkeeping
(ADR 0002).
