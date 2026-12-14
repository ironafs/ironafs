<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell: `cell pin` refuses a package over the installer's limit

Class I, closes [#285](https://github.com/ironafs/ironafs/issues/285).
The change is `crates/xtask/src/cell.rs` and `crates/xtask/src/cell/`
(`install.rs`, `pin.rs` and their test modules), first on base `15e3f40`,
commits `be6a29c` to `c3f696f`. `4fca532` merged `main` at `1161f28`, which
holds #283 (PR #289), so the base is now `1161f28`. Written by Claude Opus 5.5 (a Claude Code
subagent, from the issue's brief); no other family's text is in it.

| Seat | Model and effort | Range | Result |
| --- | --- | --- | --- |
| First review, with the §3a consistency pass | `glm:glm-5.4` high, review mode, read-only, on a clone of the head | `15e3f40..4d60a69` | PASS, one minor |
| Whole-change read (`docs/workflow.md` §3 step 8), owed by the merge of `main`; a fresh session | `glm:glm-5.4` high, review mode, read-only, on a clone of the head | `1161f28..4fca532` | PASS, no findings |

The lane logs attest the served model, the effort and the check code of
both: 47 turns for the first review, 40 for the whole-change read. The
whole-change read pinned the base `1161f28`, the head `4fca532` and its
tree `8c567225c8c3` (the squash candidate then), and read the full diff of
`crates/xtask/src/cell.rs`, `install.rs`, `pin.rs`, their tests, this
record and its index row. The minor (below) was fixed in `c3f696f`, a doc comment only; under
ADR 0002 as amended by ADR 0003, a recorded fix of the seat's own minor
finding needs no new review.

## Re-check

At `15e3f40` every claim of the issue's "Today" held. `sizes` refused only
a record over `PACKAGE_LIMIT`; `resolve` and `pin` never compared a
record's size with it; the `install` module was still unused outside tests
(`TODO(#47)` in `cell.rs`); the largest fixture package is 1,877,300
bytes. The issue's line numbers were taken at `3a9b4b3`; the items were
found by name.

## What changed

- `install::over_package_limit(size)` is the one comparison with
  `PACKAGE_LIMIT`; `install::sizes` and `pin::resolve` both call it, so a
  package of exactly the limit is accepted by both and one byte more is
  refused by both.
- `pin::resolve` refuses a fully bound record over the limit with the new
  `BindError::TooLarge { file, size }`. The size compared is the signed
  index record's, never the size apt printed.
- `install::write_too_large` writes the refusal message for both
  `BindError::TooLarge` and `InstallViolation::TooLarge`, so the two
  cannot drift in wording. The message names the package, its size and
  the limit.
- The documentation the change made untrue is corrected (coding standards
  rule 14): `BindError`'s summary, `resolve`'s summary and `# Errors`,
  `pin`'s `# Errors`, `PACKAGE_LIMIT`'s own doc, and, after the review,
  `Failure::Bind` in `cell.rs`.

## Acceptance evidence

EXECUTED by the implementer on the maintainer's machine (macOS, arm64) on
2026-12-01 UTC, and the check also by the controller.

1. `pin_package_over_the_package_limit_is_refused_naming_its_size_and_the_limit`
   drives `pin::pin` through the scripted engine double. At `b78cf66`,
   before the fix, it fails (exit 100: `pin` returns `Ok(())` where the
   error naming `krb5-config_2.7_all.deb`, 268435457 bytes and the
   268435456-byte limit was expected); at `4d60a69` it passes.
   `pin_package_at_the_package_limit_is_pinned` accepts a package of
   exactly the limit.
2. `sizes_signed_size_at_the_hard_limit_is_accepted` sits beside the
   existing one-byte-over test. With the comparison planted as
   `size >= PACKAGE_LIMIT`, it and `pin_package_at_the_package_limit_is_pinned`
   both fail; the plant was reverted.
3. `resolve_record_over_the_package_limit_is_refused` asserts the exact
   variant, `BindError::TooLarge`. With the check in `resolve` disabled it
   fails (exit 100), then passes.
4. `git grep -n PACKAGE_LIMIT` at `4d60a69`: one definition
   (`install.rs:141`) and one comparison (`install.rs:149`, inside
   `over_package_limit`); every other hit is message text, a doc link, a
   test or an earlier review record.
5. `cargo xtask check` at `4d60a69` and at `c3f696f`: exit 0, 1,461 tests,
   by the implementer and again by the controller; at the merge `4fca532`:
   exit 0, 1,464 tests, by both; `cargo fmt --all
   --check` clean.
6. This review, recorded here.

## Findings

| Seat | Severity | Finding | Origin and kind | Disposition |
| --- | --- | --- | --- | --- |
| GLM | Minor | `Failure::Bind`'s doc (`cell.rs:84`) still says only that a package is not bound to the signed index, though the variant now also carries a bound package over the limit | Initial change, consistency between parts (rule 14) | Fixed in `c3f696f`: the doc now matches `BindError`'s summary. A search of `crates/xtask` for the old claim found no other copy. |

## Consistency pass

GLM's pass inventoried the changed functions and tests and their
siblings and found no second copy of the comparison or of the message. It
read the departures below and raised none of them as a finding. Two points
it could not settle without building, and the controller's check covers
them: the new crate-private doc links, and the `install` module's
`expect(dead_code)`, which still holds because the installer itself is
unused outside tests.

## The merge of `main`

#283 changed the same functions. The merge keeps its shared lookup,
`Index::pool_file`, in `install::sizes` and `pin::resolve`, and replaces
the comparison `sizes` had inline with the call to `over_package_limit`,
so `git grep -n PACKAGE_LIMIT` still finds one definition and one
comparison. The refusal order is unchanged in both: the size limit is
checked last, on a record bound by name, version, architecture, pool file
and SHA-256. The package-limit tests and every `sizes_*` and `resolve_*`
test pass at `4fca532`. The fresh whole-change read checked the merged
code against the issue and #283's new helpers.

## Departures

- `install::write_too_large`, a shared message, is beyond the issue's
  shared comparison; it keeps the two refusals' wording identical.
- `BindError::TooLarge` carries no `limit` field. It follows
  `InstallViolation::TooLarge`, the sibling whose message it shares,
  rather than `IndexError::TooLarge`.
- The check in `resolve` runs after the record is fully bound, so a
  package is refused for its size only once it is bound to a record of
  the signed index.
- `b78cf66` is red on purpose: the failing test is committed before the
  fix.
- `install`'s `expect(dead_code)` with `TODO(#47)` is left as it is,
  although `PACKAGE_LIMIT` and the two functions are now used from
  `pin.rs`.

```text
Class: I
Assisted-by: claude-code:claude-opus-5-5
AI-Reviewed-by: glm:glm-5.4
```

Written by claude-code:claude-opus-5-5 for the maintainer.
