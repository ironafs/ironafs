<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Which strangers' packets count against a read (#631): reviews

Class S, text only: `docs/specs/callbacks.md` 5.1.1, `docs/specs/rx.md`
5.12 and Q28, `docs/specs/first-read-only-mount.md` 5.2 and its cases.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | `7e58324b` | `gemini-4-neon-high`, repository access | FAIL: 2 blockers, 2 majors, 2 minors | not given |
| 1 | `7e58324b` | `claude-mythos-5-2` | FAIL: 1 major, 6 minors | PASS |
| 2, the fixes | `8efac0f3` | `gemini-4-neon-high` | PASS: no finding | @@NEONSEC@@ |
| 2, the fixes | `8efac0f3` | `claude-mythos-5-2` | PASS: 2 minors, both wording | PASS |
| whole change after the join | @@HEAD@@ | @@WHOLE@@ | @@WHOLE@@ | @@WHOLE@@ |

The text was written by `gpt-6.2-sol` (xhigh). The issue's brief was
written by `claude-opus-5-6` and reviewed before it was filed; the
decisions on the findings were made by the maintainer's session
(`claude-opus-5-6`), which also wrote one wording fix.

## Findings and what became of them

| Finding | Kind | Disposition |
|---|---|---|
| Packet types that no evidence settles were exempt | contract | fixed: only ACK and ABORT, each with its own observations |
| Jumbo-marked data was exempt on the sponsored path | contract | fixed: it counts in both directions on both paths |
| The identity exception left header fields unchecked | contract | fixed: every field it relies on is named, with unassigned flag bits clear |
| Failure rates were called upper bounds | correctness | fixed: called estimates, acknowledgement rounds charged, two strict bounds given with their conditions |
| The check after a reported loss was lost | consistency between parts | fixed: restored, and the model's verdict for an unreported loss named |
| Wording, a citation, an index row, one number | other | fixed |

## What is owed

- Code: the owner's receive check counts less than the text now asks: types other than ACK and ABORT, jumbo-marked data from a server, and a complete packet too short to hold a type.
- Evidence: the identity question's reduced fixture (`docs/specs/rx.md` Q1, row 8), loss before Rx (Q28), and a run pinned to a revision, kernel and file tree for the rates.
- The owner's answer on the rates is recorded in #631.

Written by claude-code:claude-opus-5-6 for the maintainer.
