<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #389, sharing the cell runtime argument helper

Class I. Branch `issue-389`. The implementation and code review are pinned
to base `697fbc12f71dcd31ee1b1806d8ed1d172964a318` on `main` and
implementation commit `c0fec5af`.

## What the change does

The state tests import the shared cell runtime argument helper, replacing
their local `os()` function. The diff is limited to the import and the
function removal.

## Seats and departures

| Seat at `697fbc12..c0fec5af` | Agent, served model and effort | Result |
|---|---|---|
| Implementation | `codex`, `gpt-6.2-sol`, medium | Implemented `c0fec5af` |
| First code review, initial dispatch | `glm`, `glm-5.3`, high | Stopped and void |
| First code review, relaunch | `glm`, `glm-5.3`, high | PASS, zero findings |

The implementation family was OpenAI. The first GLM launch read a clone
that the controller script had left on a different checkout. The relaunch
is the review of record. Quota headroom was unreported.

## Implementation and code review

EXECUTED by the implementer on macOS arm64 on 2026-12-15 PST. The
contracts held at `697fbc12`, and all six state tests passed on the base and
candidate. Appending a marker only to the shared helper's result caused
all six candidate tests to fail at the argument comparison. The marker
appeared once at the end of each of the 19 expected vectors. The pin
control behaved as specified in #389. The tests passed again after
restoration.

| Command | Result |
|---|---|
| `cargo nextest run --workspace` | 2,270 passed, one skipped |
| Workspace doc-tests | 80 passed |

EXECUTED by the controller at `c0fec5af`. `cargo xtask check` exited 0 on
the second run. The first failed with `unexpected output from actionlint`,
a known flaky self-test. The implementation diff is confined to the state
test import and helper removal.

## Consistency pass

Commit: c0fec5afab4e64b94f387c7565cbc399ccec38ac

EXECUTED `cargo xtask reuse-report 697fbc12..c0fec5af`. The report has
zero added or changed rows and one removed row, the local `os()`. The
verdict writer and verifier had empty coverage, so the pass required zero
verdicts.

### Manual comparisons and departures

The import and removal route all six state tests through the shared
helper, as the marker check shows. The implementer's §3a departure keeps
the commands, operands and order independently spelled in the six tests
so their expected arguments can detect changes in the shared helper's
output.

Written by codex:gpt-6.2-sol.
