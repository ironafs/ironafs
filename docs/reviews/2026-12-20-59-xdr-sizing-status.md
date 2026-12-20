<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# XDR sizing-order evidence status

Class I review of a specification status update for #59 on
`a095820d..c723f62f`. No code or test changes. The
[XDR specification](../specs/xdr.md) §10.2 ("Sizing error order") and
§10.6, the [specifications README](../specs/README.md) (evidence labels)
and [workflow §3c](../workflow.md#3c-evidence) govern it.

## What changed

§10.2 marked the encoder's sizing-order cases PROPOSED and §10.6 listed
them as a gap to follow under #59, though their tests landed in #193 and
#231. Each table row and observation is now labelled from the test that
exercises it. What no test shows keeps its label: allocator-wide activity
and a platform-width refusal at the final conversion are NOT INSPECTED,
and a direct check that a fresh caller buffer keeps its allocation
address after a forwarded write error is MISSING, now §10.6's gap.

## Authorship and review seats

`codex:gpt-6.2-sol` (medium; served model read from its rollout) mapped
each case to its test and wrote the edit; the controller committed it,
because the implementer's sandbox could not write the worktree's index.
`claude-code:claude-opus-5-5` wrote the fix of the two minors and this
record.

| Seat and served model | Effort | Scope | Verdict | Quota headroom |
|---|---|---|---|---|
| First reviewer, `gemini:gemini-4-neon-medium`, repository access (tracked-only clone) | medium | `a095820d..ef196137`; ran `cargo nextest run -p ironafs-xdr` and `cargo test -p ironafs-xdr` itself | PASS, two minors | not reported |

Neon medium with repository access is calibrated for specification
reviews in class I required reviews (workflow §2, "Model routing").
It took the first seat instead of GLM, the default for codex-written
work in workflow §2's "First reviewer, by author": the owner routed
class I and P reviews to Neon medium for this work (2026-12-20).

| Finding | Origin and kind | Disposition and evidence |
|---|---|---|
| N1, minor. The prose asks for an inspection of allocator calls outside reservation, but the change labelled only allocator-wide activity, leaving that inspection unlabelled. | `origin: pre-existing`, `kind: other` | Fixed in `c723f62f`: INSPECTED at `5447230a`, citing [#231's record](2026-12-05-231-shades-unit-case.md), which recorded that inspection (the one heap request is the write phase's reservation). |
| N2, minor. The passage named only #193; row 4's unit test (`default_arm_check_precedes_the_discriminant_charge`) landed in #231 (`d0e83590`). | `origin: pre-existing`, `kind: other` | Fixed in `c723f62f`: the passage names #231 for that case. |

Both findings were minor and fixed as recorded, with nothing else
changed, so under the stop rule no verification round follows.

## Evidence

- EXECUTED at `a095820d`, arm64 macOS: `cargo nextest run -p ironafs-xdr
  --retries 0 --no-tests fail`, 166 passed, 0 skipped (the implementer);
  the reviewer counted the same 166 (103 unit, 63 integration) with
  `cargo test -p ironafs-xdr`.
- EXECUTED at `ef196137`: `cargo deny check` and `reuse lint` pass.
  The implementer's `cargo xtask check` passed every step before
  `cargo deny`, which its sandbox could not run (2,319 tests passed,
  1 skipped; 88 doctests).
- INSPECTED: the case-to-test mapping, by the implementer and again by
  the reviewer, against `crates/ironafs-xdr/src/encode/tests.rs` and
  `tests/it/roundtrip.rs`.
