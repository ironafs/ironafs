<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the README's outbound data promise (#518)

Class P. Base `5ee18e2f5639ee641488412b3938c17492aa3bde`. The reviews below
read the change before its commit; the commit holds the same content.

ADR 0004, O20, point 4, says that the README carries the promise that nothing
phones home. It did not. The change adds the one sentence that #518 gives, to
the README's security section, and nothing else.

## Seats

Both verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Wording, in the issue | `codex`, `gpt-6.3-astra` | the sentence |
| Whole change against the issue and ADR 0004 | `gemini`, `gemini-4-neon-high`, high | PASS 0/0/0 |
| Whole change against the issue and ADR 0004 | `glm`, `glm-5.3`, max | PASS 0/0/0 |

GLM notes one limit, kept: read alone, the sentence does not say that ordinary
AFS and Kerberos traffic goes out. O20, point 4, gives that to the
administrator's guide, which does not exist yet.

## Consistency pass

Commit: 890918d0238bc17ee9e6daa4cdfef2aac4b0b560

The change has no Rust definition, so the reuse report has no row. Compared by
hand by both seats: the sentence against O20, points 1, 2 and 4, of
`docs/adr/0004-architecture-3-operations.md`, and a search of the tree for
another statement of the same promise. There is none outside the ADR.

Written by claude-code:claude-opus-5-6 for the maintainer.
