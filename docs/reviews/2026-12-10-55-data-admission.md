<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #55 DATA validation and admission

Class S. This change applies decision (2).5 from the
[Stage A review](2026-12-08-55-rx-stage-a.md) to the Rx specification.
It covers placement, DATA validation, class open, admission, peer-heard
time and receive credit. Other #55 decisions remain open.

## Approved design

The source base is `66d10a13e7487f7559580f01ffae693a696b763b`. The
maintainer approved the design on 2026-12-10 after reviewing the draft
with SHA-256 `81d7b7513983044ea4e8813016bf500a5cc3cafc4d55e6f568c42b7296266f21`.
The design's acceptance cases are [R11, R13 and R14](../specs/rx.md#103-reject-corpus)
and [A28](../specs/rx.md#105-acceptance-cases).

| Design round | Non-author seat | Verdict | Quota headroom before and after |
|---|---|---|---|
| 1 | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | FAIL, three major and two minor | Not reported |
| 2 | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | PASS, zero findings on the repaired design | Not reported |
| 2 | GLM `glm-5.4`, High | PASS, zero findings on the same design | Not reported |

All five findings originated in the first design. The fixes separate
receive credit and peer-heard updates from cap-only overload (major,
contract), check sequence zero before class open and key diagnostics to
feedback classification (major, contract), define how stale and retiring
channels are refused (major, contract), make the proposed class update
conditional on receive acceptance (minor, contract), and add acceptance
cases for all four changes (minor, correctness). Gemini verified the
fixes on the approved design. GLM completed its native continuation on
the same pinned draft with valid readback and a terminal verdict.

The design was checked against ADR 0004 C30–C32 and N45, ADR 0006 D1.1
and D1.4, and the existing observation labels in the Rx specification.
The admission order is IronAFS's own rule. R11–R14 and A28 specify
checks for the later machine implementation.

## Applied specification review

The applied reviews covered `docs/specs/rx.md` and the design record in
`66d10a13e7487f7559580f01ffae693a696b763b` to
`78a649aa92351dd47ee3335525cc80507f77cb68`, tree
`b227aa761bb6462fa0dd7eb75ed3e869312f9a30`.

| Seat | Model and effort | Verdict | Quota headroom before and after |
|---|---|---|---|
| Primary consistency | GLM `glm-5.4`, High | Incomplete after two wall-clock limits on the same session | Not reported |
| Fallback consistency | DeepSeek `deepseek-flash`, default (uncalibrated on IronAFS) | PASS, zero findings | Not reported |
| Independent security | Gemini `gemini-4-neon-high`, High (uncalibrated on IronAFS) | PASS, zero findings | Not reported |

DeepSeek and Gemini checked the committed ordering against the
approved design. The controller confirmed that 5.6, point 7 defines
the call lookup cited by 5.4, point 7 and checked preserved ACK length,
receive-window, pause generation and observation text against the
base. The offline repository check passed with 1,764 workspace tests
and the doc tests. Formatting and Clippy also passed. The ABI check
was inapplicable on the local macOS host. The Rx machine cases remain
specified for the later implementation.
