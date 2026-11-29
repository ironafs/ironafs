<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell: remove only base images the run pulled

Class I, part of [#47](https://github.com/ironafs/ironafs/issues/47).
Review range `d665f3a..e4eece3` (commits `daea7e5`, `67b42d0`, `e4eece3`).
Patch SHA-256 `140b191541df0ad430a46dffb9b30e5de138c77030e2a831ed11683d42039f5f`.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| Implementer | claude-code `claude-opus-5-5`, effort unrecorded | `d665f3a..e4eece3` | Complete |
| Class I review and consistency pass | glm `glm-5.4`, high | `d665f3a..67b42d0` | PASS, three minors |
| Verification of the fixes | glm `glm-5.4`, high | `67b42d0..e4eece3` | PASS, zero findings |

## What changed

`prepare` inspects the exact repository and platform-digest reference before
pulling. A successful inspect must return one UTF-8 `os/arch` line, with
nonempty lowercase ASCII alphanumeric parts and an optional final LF. A
matching platform is reused without a pull or an ownership row. A platform
mismatch or malformed reply stops preparation. A failed inspect counts as
absent only when stderr contains `no such image` or `image not known`,
case-insensitively. Other inspect failures stop preparation.

For an absent base, `prepare` writes a `pulled` row before pulling, so
teardown can attempt removal after a failed or interrupted pull. If the write
fails, `State::record` drops the in-memory row and `prepare` stops before
pulling. Legacy `image` rows naming digest references load as `OwnerUnknown`.
Teardown reports and retains them without passing the digest to the engine.
The internal `down` helper can explicitly forget them. The archive, install
and pin tests that exercise `prepare` use the strict fake.

## Findings and their dispositions

1. **Minor** (`origin: pre-existing`, `kind: correctness`). At first review,
   an unknown-owner row could never be cleared. Fixed in `e4eece3`.
   `down_forgets_an_image_of_unknown_owner_only_when_told` checks that
   `Unknown::Keep` retains and reports the row, and that `Unknown::Forget`
   lets teardown remove the run directory without sending the digest to the
   engine.
2. **Minor** (`origin: pre-existing`, `kind: contract`). Engine assumptions
   were presented as facts. Fixed in `e4eece3`. The comments identify the
   unverified inspect and missing-image assumptions. The
   `base_image_answer_other_than_one_platform_line_is_refused` test checks
   eleven malformed replies, and
   `base_image_answer_without_a_final_newline_is_read` checks the valid
   no-final-LF case.
3. **Minor** (`origin: pre-existing`, `kind: consistency between parts`).
   The sibling install and pin tests used the lenient fake. Fixed in
   `e4eece3` by scripting the steps on the strict fake.
   `pin_teardown_removes_its_builders_and_only_the_base_it_pulled` calls
   `pin::pin` and then tears down from reloaded state. It checks removal of
   both builders and only the cold arm64 base.

## Consistency

The first review included the consistency pass at `67b42d0`. The scoped
verification covered the fixes in `e4eece3`, including the new
`platform_line` function and `Unknown` type. The patch reuses the existing
runner and state file. Both inspect and image removal use `image_absent`,
which delegates to `has_marker`. The five changed test modules are archive,
install, pin, runtime and state. The controller's inventory, from
`git diff d665f3a..e4eece3`: `cell.rs` (`Failure`'s two new variants);
`cell/archive.rs` (`Presence`, `base_presence`, `platform_line`, `prepare`);
`cell/state.rs` (`NO_SUCH_IMAGE`, `image_absent`, `has_marker`, `Object`
and its `pass`, `name`, `parse`, `removal`, `remove`, `State::record`,
`State::load`, `teardown`, `Unknown`, `down`); and the test helpers
`FakeRun::strict`, `script_ok`, `unused` and `no_such_image`. It agrees
site by site with the sites the reviewer's consistency pass and
verification read.

## Evidence

- **Reported by the implementer** (arm64 macOS, Rust 1.100.0, 2026-11-28, at
  `e4eece3`): `cargo fmt --all --check`, workspace Clippy with warnings
  denied, `cargo nextest run --workspace --retries 0 --no-tests fail` (1,231
  passed), `cargo test --doc --workspace`, `reuse lint` and
  `cargo xtask check`, each exit 0. An independent CI result for this patch is not
  recorded here.
- **Reported by the implementer**, red before green: 10 of 16 ownership tests
  failed against the old code, with a `remove image` step in the warm-cache
  case. Four state tests failed with the old behaviour restored. The forget
  test and the empty-line inspect case failed before their fixes. The exact
  assertion output is not kept in this record.
- **MISSING.** The engine facts the rules assume (inspect output fields and
  form, the "no such image" wording and exit status on Docker and Podman,
  removal by digest across aliases), and cold and warm runs on a dedicated
  engine, stay owed under #47.

Written by claude-code:claude-opus-5-5 for the maintainer, with wording from codex:gpt-6.2-sol.
