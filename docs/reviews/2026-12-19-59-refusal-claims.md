<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# XDR refusal claims and red-then-green evidence

Class I review of a test-and-record slice of #59 on `b1f0e343..02dcb0e8`.
No codec code changes. The [XDR specification](../specs/xdr.md) §10 and
the [testing specification](../specs/testing.md) §5.2.1 (D1 to D10) and
§5.2.8 (N1, N2) govern it.

## What changed

`crates/ironafs-xdr/tests/refusal-cases.txt` claims every reject-corpus
case of xdr.md §10.3, R1 to R17 with their lettered variants, by the test
that asserts its exact refusal. R15 is claimed by two tests. Every claimed
name is in the crate's nextest inventory. The D1 to D10 checklist for the
whole codec is in the pull request description.

## Authorship and review seats

`gemini:gemini-4-neon-medium` wrote the claim lines and the checklist in a
read-only run that returned exact edits; the controller applied them.
`claude-code:claude-opus-5-5`, in a subagent the controller dispatched, ran
the red-then-green plants below on a scratch clone and kept none of them;
the controller wrote this record. No retained text in the change is
Anthropic's.

| Seat and served model | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| First reviewer, `glm:glm-5.3` | high | `b1f0e343..02dcb0e8`, review mode, tracked-only clone, 57 turns, GATE OK, with the checklist and the red-then-green summary inlined | PASS, one minor | not reported |

`glm-5.3` at high passed the IronAFS code-review suite
([calibration record](2026-11-21-lane-calibration.md#what-the-pass-covers)).

| Finding | Origin and kind | Disposition and evidence |
|---|---|---|
| G1, minor. The R16 row gave the plant site as `ledger.rs:71`, a doc comment; the guard the plant removes is the budget filter at `ledger.rs:88-92`. | `origin: pre-existing`, `kind: other` | Fixed in this record: the plant's diff hunk is at line 91 (`.filter(&#124;total&#124; *total <= self.budget)`), and the table below says so. The evidence is unchanged. |

GLM also noted two checklist citations one line above their functions
(`decode_invariants.rs:33` and `:116`, the `#[track_caller]` lines);
the pull request description cites the function lines.

## Red then green, per refusal

For each case a plant in `crates/ironafs-xdr/src/` disabled exactly the
guard that refuses it; the asserting test failed on that case's own
fixture, the file was restored from git with a clean status, and the same
test passed. No plant failed to build and every run selected a test. The
full `cargo nextest run -p ironafs-xdr --retries 0 --no-tests fail` then
passed, 166 of 166, on the clean clone at `b1f0e343`. "Corpus" is
`reject::reject_corpus_fails_with_exact_kind_offset_and_reservations`,
which stops at the first failing fixture, so a plant counted only when the
failure named its own fixture.

| Case | Test (filter) | Plant site | Red at intended assertion | Green | Notes |
|---|---|---|---|---|---|
| R1 | corpus; `reject::sealed_errors_name_kind_and_field_only` | src/decode.rs:916 (`length`, bound +1) | yes: r01-title-over-bound, CapExceeded ≠ LengthOverBound | yes | Same guard also decides R15's key case: the sealed test goes red at reject.rs:288 (it would be r15-sealed-key-over-bound in the corpus, masked by r01 failing first) |
| R1a | corpus | src/decode.rs:841 (`array`, count bound +1) | yes: r01a, Ok(()) | yes | |
| R2 | corpus | src/decode.rs:919 (`length`, cap +1 byte) | yes: r02, Ok(()) | yes | Widening by one leaves R3 alone (ffffffff is still over) |
| R3 | corpus | src/decode.rs:919–922 (cap check moved after the input-end check) | yes: r03, Truncated ≠ CapExceeded | yes | Removing the cap check entirely would go red at r02 first; the reorder isolates the 3.3-before-3.4 order |
| R4 | corpus | src/decode.rs:846 (count × s_min cap filter removed) | yes: r04, Truncated ≠ CapExceeded | yes | |
| R4a | corpus | src/decode.rs:848 (array entry check removed) | yes: r04a, offset 12 ≠ 0 | yes | |
| R5 | corpus | src/decode.rs:922 (length's item-end check made blind to the array limit) | yes: r05, offset 16 ≠ 12 | yes | The per-read check in `take` then catches it at 16, so the offset assertion is what goes red |
| R5b | corpus | src/decode.rs:954 (`take` limit check removed) + :922 (length's end check skipped when n = 0) | yes: r05b, Ok(()) | yes | Two sites needed. The `take`-only plant **survived the whole crate** (R5b-take-only): the length's post-word end check backs it up for every current type |
| R5a | corpus | src/decode.rs:898 (fixed-array entry check removed) | yes: r05a, offset 4 ≠ 0 | yes | |
| R6 | corpus | src/decode.rs:976 (padding check disabled) | yes: r06-padding-length1-byte5 | yes | The whole-guard plant trips all six files. Five padding-position plants (R6-l1-b6, -l1-b7, -l2-b6, -l2-b7, -l3-b7) each go red at their own file, so all six are evidenced |
| R7 | corpus | src/decode.rs:687 (`1 \| 0xffff_ffff`, then `1 \| 2` accepted as TRUE) | yes: r07-bool-all-ones and r07-bool-two, one plant each | yes | |
| R8 | corpus | src/decode.rs:706 (read_enum maps 2 → 1 before `declared`) | yes: r08, Ok(()) | yes | Unscoped, so it would also trip R9b (masked by r08 failing first) |
| R9 | corpus | src/decode.rs:617 (`unknown_discriminant` reports UnknownEnumValue) | yes: r09, UnknownEnumValue ≠ UnknownDiscriminant | yes | A wrong-kind plant, not a removal. The arm-less decision (`Kind::Retired =>`) is in the hand-written test type (tests/it/types.rs), so a production plant cannot make R9 accept |
| R9a | corpus | src/decode.rs:706 (7 → 0) | yes: r09a, Ok(()) | yes | |
| R9b | corpus | src/decode.rs:706 (2 → 1 on `test.shaded.tone` only) | yes: r09b, Ok(()) | yes | Scoped by field so r08 stays green |
| R10 | corpus; R10a test | src/decode.rs:599 (trailing check removed) | yes: r10, Ok(()) | yes | Also trips R11 (masked) and R10a (reject.rs:257 red) |
| R10a | `reject::every_at_message_cap_rejects_trailing_bytes_after_decoding` | src/decode.rs:599 (same plant as R10) | yes: reject.rs:257 `unwrap_err()` on Ok | yes | |
| R11 | corpus | src/decode.rs:599 (`remaining > 1`) | yes: r11, Ok(()) | yes | |
| R12 | corpus; R12a test | src/decode.rs:591 (message cap +1) | yes: r12, TrailingBytes ≠ MessageTooLarge | yes | Same plant trips R12a |
| R12a | `reject::every_over_message_cap_rejects_before_reserving` | src/decode.rs:591 (same plant) | yes: reject.rs:271, TrailingBytes ≠ MessageTooLarge | yes | |
| R13 | corpus | src/decode.rs:953 (`take` returns zero bytes for an empty input) | yes: r13, Ok(()) | yes | Three layers guard this (check_end's input bound, the slice `get`, `first_chunk`); any one of them alone gives the same Truncated(0). The plant bypasses all three, for empty input only. A broader removal goes red at r04a first |
| R14 | corpus | src/decode.rs:922 (length's up-front input-end check removed, limit half kept) | yes: r14, offset 4 ≠ 0 | yes | `take` still catches it, so the offset is what goes red. Removing the whole check would go red at r05 first |
| R15 (key over bound) | corpus; sealed test | src/decode.rs:1038 (`locate`) + :1048 (`redact`), secret branches off | yes: r15-sealed-key-over-bound, offset Some(0) ≠ None; sealed test reject.rs:288, text gains ", at offset 0" | yes | The bound half is R1's guard (see R1). `locate` alone (R15-locate-only) **survives** the corpus and the sealed test, because `redact` strips the position. The whole crate goes red only at the unit test `decode::tests::secret_message_errors_carry_no_position` |
| R15 (truncated) | corpus; sealed test | src/decode.rs:1038 + :1048, scoped to Truncated | yes: r15-sealed-truncated, offset Some(4) ≠ None; sealed test reject.rs:298, "input truncated, at offset 4, 2 bytes there" | yes | |
| R16 | corpus | src/decode/ledger.rs:91 (budget filter removed) | yes: r16, Ok(()) | yes | |
| R17 | corpus | src/decode.rs:760 (`fixed_opaque_owned` entry check removed) | yes: r17, at the requests assertion: [test.every.big:100] ≠ [] | yes | Kind, offset and extent are unchanged (Truncated 32/4); only the reservation trace catches it |
| P4 note.body (encoder CapExceeded) | `roundtrip::encoder_refuses_what_decoder_rejects` | src/encode.rs:697 (`opaque_word_length` cap +1) | yes: roundtrip.rs:336 `unwrap_err()` on Ok | yes | One check serves both sizing and writing |
| P4 note.title (encoder LengthOverBound) | same | src/encode.rs:696 (`opaque_word_length` skips the bound) | yes: roundtrip.rs:364, CapExceeded ≠ LengthOverBound | yes | |
| P4 tags (encoder LengthOverBound) | same | src/encode.rs:638 (Sizer::array) + :934 (put_array) | yes: roundtrip.rs:372 `unwrap_err()` on Ok | yes | The sizer-only plant **survives P4**: put_array's write-phase check backs it up. The whole crate goes red at `encode::tests::array_len_compares_count_with_bound_and_bytes_with_cap` |
| P4 names (encoder CapExceeded) | same | src/encode.rs:645 (sizer array cap +4) + :939 (put_array) | yes: roundtrip.rs:383 `unwrap_err()` on Ok | yes | The sizer-only plant **survives P4**. The whole crate goes red at `encode::tests::arrays_require_each_element_to_charge_positive_whole_units` and `enclosing_cap_precedes_a_later_element_failure` |
| DefaultArmMismatch (P1/P3, shaded) | `golden::shaded_refuses_default_with_an_explicit_discriminant` | src/error.rs:147 (constructor reports UnknownDiscriminant) | yes: golden.rs:271, UnknownDiscriminant ≠ DefaultArmMismatch | yes | A wrong-kind plant. The arm check itself (`Shaded::parts`) is fixture code in src/encode/tests/shaded.rs, so a production plant cannot make the value encode. That sizing comes before reservation is structural: the reservation needs the size |

Three limits of this evidence:

- R9 and the default-arm mismatch are decided in test-side types (the
  hand-written union's arm-less match and the fixture's `parts()`), so the
  only production plant was the error constructor's kind. R8, R9a and R9b
  read the declared values from the test type, so their plant swaps the
  input value inside `read_enum`.
- Two guards are backed up by another: removing only the per-read limit
  in `take` (`src/decode.rs:954`) survived the whole crate, because the
  length's end check covers it for every current type; turning off only
  `locate`'s secret branch passes both R15 tests, because `redact` removes
  the position, and only `decode::tests::secret_message_errors_carry_no_position`
  catches it.
- The P4 sizer plants for `tags` and `names` alone pass P4, because
  `put_array` refuses at write time; the unit tests in
  `src/encode/tests.rs` catch them.

## Gaps named, not claimed

- D2 / N1: docs/specs/xdr.md §10 defines no case ids for encoder refusal cases (DefaultArmMismatch, LengthNotRepresentable, or the §10.2 sizing-error-order table), so tests/refusal-cases.txt cannot claim them by id under N1.
- D2: reject::reject_corpus_fails_with_exact_kind_offset_and_reservations (crates/ironafs-xdr/tests/it/reject.rs:182) asserts kind, offset, name, extent, and reservations on the 30 text fixtures, but does not assert error.limit_value().
- D3: No test type declares a tolerance under docs/specs/xdr.md §5.4 point 11, so decoding a tolerated non-canonical input and re-encoding it canonically is not exercised yet.
- D4 / D7 / D8: Codec-generator checks (cap-table parsing, conflicting secret-mark rejection, emitting Display-free secret types, and emitting inline-size, depth, and memory-budget assertions) await the codec generator (docs/specs/xdr.md §10.6).
- D5: sealed has no every-proper-prefix truncation property test (P5); only one cut is checked in r15-sealed-truncated.txt and one cut of Tight<true> in entry.rs:121.
- D6: non_zero_padding_is_rejected_at_its_offset (roundtrip.rs:421) does not cover sealed or every, and there is no deterministic test mutating a valid union's discriminant to each other defined arm to verify decoding as that arm or failing as specified.
- D7: No direct overflow-edge unit tests for A3, A4 (n * s_min overflowing u64), A5 (offset + cap overflowing u64), A6 (u64 to usize failure), A8's reservations * cap overflow independent of HEAP_RATIO, or A11's total.checked_add(bytes) overflow at u64::MAX inside Ledger::reserve.
- D9: fuzz/seeds/ironafs-xdr_decode/ currently tracks 8 seeds and does not yet include the remaining golden vectors (G1–G13) and reject corpus fixtures (R1–R9a, R10, R11, R12, R13–R17) specified in docs/specs/xdr.md §10.4.
- D9: decode_invariants::decode_once (crates/ironafs-xdr/tests/it/decode_invariants.rs:71) checks memory budget and r(T) * L, but does not assert the reservation-count bound seen.len() <= q(T) * L / 4 that roundtrip::check_ledger checks.

The refusal-coverage check that would read these claims (testing §5.2.8,
N1) has no supplier yet, and the timed fuzz run of `ironafs-xdr_decode`
waits for #75's scheduled job, so #59 stays open.

## Gates

EXECUTED at `02dcb0e8`: `cargo nextest run -p ironafs-xdr --retries 0
--no-tests fail` passes 166 tests; `cargo fmt --all --check` and `reuse
lint` exit 0. `cargo xtask reuse-report --worktree` reports no added or
changed definitions, so the consistency pass has no rows and CI requires
no verdicts. One review round, no fix round, so no whole-change read is
required.
