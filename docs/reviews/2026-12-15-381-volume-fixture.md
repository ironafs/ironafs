<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #381, sharing the volume-offline fixture

Class I. Branch `issue-381`. The reviewed range is
`697fbc12f71dcd31ee1b1806d8ed1d172964a318..5f337f76`. Short source paths
below start at `crates/ironafs-events/`.

## What the change does

The journald, syslog and fit encoder tests share a volume-7 offline event
fixture that accepts optional server text. The journald and fit builders
move into the shared fixture. The two syslog tests now pass
`Some(b"server message")` explicitly, preserving the message their old
builder supplied. The unit test
`volume_offline_preserves_optional_server_text` checks the fixture's
field contract.

## Seats and departures

| Seat | Agent, served model and effort | Result |
|---|---|---|
| Implementation | `codex`, `gpt-6.2-sol`, medium | Implemented `5f337f76` |
| First code review and consistency verdicts | `glm`, `glm-5.3`, high | PASS with one minor finding. Wrote all four verdicts. |
| Second-family verdict check | `deepseek`, `deepseek-flash`, max | FAIL with one major and two minor findings in the verdict text. PASS on the corrected list. |

The author was from OpenAI. The first GLM dispatch read a clone that
the controller's script had failed to check out at the branch. The
controller stopped that dispatch. The relaunch is the review of record.
Quota headroom was unreported.

**Minor, fixed in this record and the PR description**
(`origin: pre-existing`, `kind: consistency between parts`). GLM asked for
both [§3a departures](../workflow.md#3a-reuse-and-consistency) to be named.

- **Cross-build fixture location.** `tests/it/main.rs` loads
  `src/tests/volume.rs` via `#[path]`, following
  `ironafs-xdr`'s `encode/tests/shaded.rs`. Pure unit tests may use only
  `Property` and `Source` from `ironafs-test-support`.
- **Independent repetition of expected field positions and values.**
  The tests state their expectations independently of the fixture so a
  change to its fields can fail the assertions.

## Implementation evidence

EXECUTED locally by the implementer on macOS arm64 on 2026-12-15 PST.
The issue's contracts held at `697fbc12`. Git grep recorded the base and
candidate sites. The new unit test caught three scratch changes. Volume 8
failed the volume assertion, collapsing empty text to absence failed the
presence assertion, and pre-clipping failed the cut-flag assertion.

Omitting the message failed the journald and fit truncation assertions
and caused syslog's second encode to fail with `OverSizeLimit` (diagnostic,
200). The checks passed after restoration. The syslog test for required
fields that exceed the unqualified limit still expects that same error.

| EXECUTED command | Result |
|---|---|
| `cargo nextest run --workspace` | 2,271 passed and one skipped. |
| `cargo xtask check` | The controller recorded exit 0 at `5f337f76`. |

## Consistency pass

Commit: 5f337f760e6871acc360aceb29dc7e93594056e5

- [reuses] crates/ironafs-events/src/syslog/tests.rs:75 - server_text_is_left_out_whole_to_fit_and_marked	fn	2291..2963 | Builds its event through the shared crate::tests::volume::volume_offline fixture (import at syslog/tests.rs:14, call at :76) with the same b"server message" the removed no-argument builder fixed; the 54 candidate fit::text_counted_up_to_the_cap_is_marked_even_when_it_fits is the deliberate independent integration repetition of the expected marker the issue names as a departure, not a reuse target.
- [reuses] crates/ironafs-events/src/syslog/tests.rs:91 - an_event_whose_required_fields_do_not_fit_is_refused_below_qualification	fn	2965..3286 | Same shared fixture call at :93 with the explicit message; the expected EncodeError::OverSizeLimit{Diagnostic, 200} is unchanged from base. The 43 candidate tests/it/fit.rs:291 an_event_whose_required_fields_do_not_fit_is_refused is a separate integration test at a qualified cap (with_cap(exact) succeeds and with_cap(exact - 1) refuses the larger server.unreachable, id 100), not a repetition of this unqualified(50) below-qualification refusal, and is not a reuse target.
- [new] crates/ironafs-events/src/tests.rs:13 - volume_offline_preserves_optional_server_text	fn	291..1585 | Field-contract test for the shared fixture; tests.rs:13 has no ranked candidate (cut=0). Compared by hand the five sites listed under the shared fixture's row: tests/it/redaction.rs:41 volume_offline (80 there; volume 1234, fixed newline message), tests/it/server_text.rs:21 volume_offline (80; volume 1, caller bytes), tests/it/support.rs:86 golden_volume_offline (72; volume 536870915), src/event/tests.rs:75 with_refuses_a_value_of_another_kind (40), and src/event/tests.rs:124 build_accepts_a_missing_optional_field (40; volume 7 without the message, overlapping only this test's None branch) — none is a reusable helper or builds/asserts the fixture's message-parameterized cases, so nothing fits.
- [new] crates/ironafs-events/src/tests/volume.rs:9 - volume_offline	fn	303..702 | Consolidates journald/tests.rs:61 and fit.rs:20 verbatim and the removed no-argument syslog/tests.rs:74 builder, whose callers now pass Some(b'server message'). Compared the five displayed head candidates (cut=8): tests/it/redaction.rs:41 volume_offline (80; volume 1234, fixed newline message), tests/it/server_text.rs:21 volume_offline (80; volume 1, caller bytes), tests/it/support.rs:86 golden_volume_offline (72; volume 536870915, fixed golden message), src/event/tests.rs:75 with_refuses_a_value_of_another_kind (40), and src/event/tests.rs:124 build_accepts_a_missing_optional_field (40; volume 7 without the message) — none builds the volume-7 message-parameterized fixture, so none fits; top score 80 < 100. Loaded cross-build by #[path] from tests/it/main.rs:18 as the stated §3a departure for the fixture's cross-build location, following ironafs-xdr's encode/tests/shaded.rs, because pure unit tests may use only Property and Source from ironafs-test-support.

### Reviewed scope and findings

The reuse report for `697fbc12..5f337f76` contains four added or changed
definitions, two manual paths and three removals. GLM wrote the four
verdicts above. DeepSeek checked all four and rechecked the final list
after its corrections were applied verbatim.

- **Major, fixed** (`origin: pre-existing`, `kind: consistency between parts`).
  The initial `[new]` reason for `volume_offline` named no compared sites.
  The corrected reason names the five displayed candidates, with eight
  cut and a top score of 80.
- **Two minor findings, fixed** (`origin: pre-existing`,
  `kind: consistency between parts`). Two reasons cited the wrong
  candidates. The final verdicts give the corrected comparisons, including
  the manual comparison for the new unit test, which had no ranked
  candidate and a cut count of zero.

### Manual paths and removals

The manual paths are `src/lib.rs` and `tests/it/main.rs`. They cover the
unit-test module and the integration test's `#[path]` access to the fixture.
The three removed builders were in `src/journald/tests.rs`,
`tests/it/fit.rs` and `src/syslog/tests.rs`. The shared fixture carries
the journald and fit builders' logic and takes the message explicitly at
the two syslog call sites.

Written by codex:gpt-6.2-sol.
