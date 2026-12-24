<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# ironafs-xdr: the cap, bound and message-size errors built once

Class I, [#229](https://github.com/ironafs/ironafs/issues/229), part of
[#220](https://github.com/ironafs/ironafs/issues/220) (findings R18 and R42
of the consistency rescan).
Change: commit `0f25c23`, on base `d665f3a`. Patch SHA-256
`51e905c96ef787d8b38e6c74ff68e794dcfaf3d3b7158979c159cdd659f2ceaa`.
Main was merged into the branch at `1f1f2db` (base `6bf5ffa`) for the
reviews index.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer | codex `gpt-6.2-sol`, high | `d665f3a..0f25c23` | Complete |
| Class I review and consistency pass | glm `glm-5.4`, high | `d665f3a..0f25c23` | PASS, zero findings |
| Whole-change read (step 8) | glm `glm-5.4`, high, fresh session | `6bf5ffa..1f1f2db` | PASS, zero findings |

Quota headroom was not reported by either lane.

## What changed

`error.rs` gains three crate-private constructors, read like
`Error::default_arm_mismatch`: `Error::cap_exceeded` (a cap's name and byte
limit), `Error::over_bound` (a field's name and its declared bound, or
`u32::MAX` where none is declared) and `Error::message_too_large` (a
message's name and its cap). The decoder's `run`, `over_bound` and
`cap_exceeded` and the encoder's `size_within_cap`, `Sizer::charge`,
`opaque_word_length`, `Encoder::put_array`, `Encoder::overrun` and
`bounded_word_length` call them. The free `too_large`, `over_bound` and
`cap_exceeded` helpers in `encode.rs` are gone. The decoder still adds its
position, and still omits it for a secret message, at its own call sites.
`sum_overflow`, the unnamed standalone sizing error, is unchanged.

In `Sizer::charge`, the second pass keeps its `checked_sub(bytes)`; if it
ever failed, it now returns `CapExceeded` naming that frame's own cap, as
`docs/specs/xdr.md` A13 says, instead of `MessageTooLarge`. The arm is
unreachable through the public API (the first pass checks every active
frame), so its evidence is inspection. `Sizer::array` keeps its checked
depth increment and full-stack refusal.

## Findings and their dispositions

None. The class I review returned PASS with zero findings. Its three
uncertain points: it ran no Cargo command (read-only), so compilation, the
test suites and Clippy were not observed by it; it believed Clippy's
`redundant_closure` does not fire on the closure in `size_within_cap`; it
read `borrowed.rs`, `limits.rs` and the borrowed decode and encode modules
by search only, which found no direct construction of the three errors
there. The first two are settled by the executed checks below.

## Whole-change read

Step 8 applies because main was merged into the branch after the class I
review. Pins: target base `6bf5ffa`, pull request head `1f1f2db`, candidate
squash tree `8af303e1cdb4ac77683e7d1ea26995f4a1f47a00` (the head's tree). A
fresh GLM session read the whole substantive diff `6bf5ffa..1f1f2db`, the
six files under `crates/ironafs-xdr`, each in full, and returned PASS with
zero findings. It confirmed that the merge changed none of the six files,
that each shared construction is the base one moved, and that the refusal
predicates and their order, the checked arithmetic, the decoder's position
and secrecy handling, `sum_overflow` and the constructors' crate-private
visibility are as the contract requires. It noted that the `extent()`
assertion added to `assert_error` in `encode/tests.rs` is implied by the
`offset()` assertion before it; that is harmless, and is what the
acceptance item asked for.

The step 3 re-check after the merge: `git diff d665f3a 6bf5ffa` touches only
`crates/xtask/src/cell` and `docs/reviews`, so no file or contract this
change relies on (`crates/ironafs-xdr`, `docs/specs/xdr.md`) moved.

This record and its index row were added after the read. They are review
bookkeeping only and change no substantive file, so the read covers the
final candidate.

## Consistency

The class I review included the consistency pass at `0f25c23`. The
implementer's inventory, from `git diff d665f3a..0f25c23`: `error.rs`
(`Error::{over_bound, cap_exceeded, message_too_large}` and the `Cap`
import, compared with `Error::default_arm_mismatch`); `decode.rs` (`run`,
`Decoder::over_bound`, `Decoder::cap_exceeded`, their `locate` calls
compared with `Decoder::truncated` and the secret-position handling);
`encode.rs` (`size_within_cap` and its admission closures, `Sizer::charge`
and its subtraction closure, `opaque_word_length`,
`Encoder::{put_array, overrun}`, `bounded_word_length`, the three removed
helpers; compared with `sum_overflow` and the stack refusal); and the test
modules `error/tests.rs` (four constructor tests and `FIELD`, compared with
`accessors_return_what_was_built`), `decode/tests.rs` and `encode/tests.rs`
(expected errors written out instead of built with `super::too_large`). No
deliberate departure: `message_too_large` takes a name and a byte cap
because `Encoder` already holds them as separate fields.

## Evidence

- **EXECUTED by the implementer** (arm64 macOS, 2026-11-29, Cargo offline,
  on the tree whose diff is the patch above). Red before green for the four
  new tests in package `ironafs-xdr`, binary `ironafs_xdr`:
  `error::tests::cap_exceeded_names_the_cap_and_its_byte_limit`,
  `error::tests::over_bound_names_the_field_and_its_declared_bound`,
  `error::tests::over_bound_without_a_declared_bound_uses_the_word_maximum`
  and `error::tests::message_too_large_names_the_message_and_its_cap`. A
  `nextest list` with that exact filter selected exactly these four; against
  test-only stubs that omitted the limit they failed (exit 100, 0 of 4
  passed), and against the constructors they passed (exit 0, 4 of 4).
- **EXECUTED by the implementer**, same venue: `cargo fmt --all --check`;
  Clippy over all targets and the workspace with warnings denied and
  `--locked`; `cargo nextest run --workspace --retries 0 --no-tests fail`
  (1,214 passed); `cargo test --doc --workspace` (57 passed);
  `cargo test --doc -p ironafs-xdr`; `reuse lint`; `git diff --check`. Each
  exit 0. The XDR package's 158 tests include the golden, reject,
  round-trip and seed-replay suites, unchanged.
- **EXECUTED by the implementer**: the decoder call-path tests
  `decode_rejects_input_over_message_cap_before_reading`,
  `opaque_checks_bound_before_cap`, `opaque_over_cap_within_bound_is_cap_exceeded`
  and `secret_message_errors_carry_no_position`, and the encoder tests
  `encode_over_message_cap_reserves_nothing`,
  `value_writing_past_its_size_fails_and_leaves_nothing`,
  `value_writing_short_of_its_size_fails` and
  `a_write_past_the_capacity_is_refused_whatever_the_count`, passed with
  exact metadata; the plain message keeps offset 0 and extent 129, the
  secret one none.
- **INSPECTED by the implementer**: a search for direct construction of the
  three error kinds outside tests found only the three constructors in
  `error.rs` and `sum_overflow`'s unnamed `MessageTooLarge` in `encode.rs`.
- **CI**: the pull request's run on its final head, recorded in its
  description.

Written by claude-code:claude-opus-5-5 for the maintainer.
