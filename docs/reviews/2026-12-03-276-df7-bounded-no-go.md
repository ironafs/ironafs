<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# DF7 closure on a bounded no-go

Named Class S correction for [#276](https://github.com/ironafs/ironafs/issues/276),
raised during the [DF1c design work](https://github.com/ironafs/ironafs/issues/295#issuecomment-7384867187).
A bounded no-go may close C before the DF7 decision is reached. When its
exclusion leaves a shared-binding scope open, the old DF7 disposition list
provided no administrative closure reason for that case. The correction puts
that reason in §13.7 property 3. It keeps the reopening evidence or decision
in both the DF7 disposition and the open IC18.5 issue. The applicable
supersession still governs served-arm authorisation.

## Reviewed and accepted text

- Accepted criteria baseline: `fe4eb49ae0dba271aafc625106fe292f5847d42c`.
- Review candidate SHA-256: `b42a157ad3ece0cfcfab2daf7e5265a72d87b137685095de8a2c30696cba30bd`.
- Exact patch SHA-256: `4357fc8fd13ba6e425a5eb23812f95f6c5df83ea23f423954bd0a876f0e1f492`.
- Task-branch base: `d9cd312a43f7faf1969113504d29a4f853902ec5`. The
  resulting criteria file's SHA-256 is
  `382c2d88d8cb08982f6dbe23e9913e9e4695a2cbebce2482679271a448b24213`.
- The owner accepted the correction on 2026-12-03 Pacific: “Accept the DF7
  bounded-no-go criteria correction at b42a157ad3ec”.

| Seat | Served model and effort | Initial review | Scoped fix verification |
| --- | --- | --- | --- |
| Design and consistency | DeepSeek Flash Max | PASS with wording findings, `f9610237ec1a` | PASS, all in-scope findings closed, `74bd30e2a748` |
| Independent security | GLM 5.4 Max | PASS with wording findings, `4588acee08f8` | PASS, all in-scope findings closed, `6a3b2ae0b31a` |

The initial reviews covered candidate `f4e784a04ebf`. Both seats verified the
fix on `b42a157ad3ec` in their original sessions. The controller verified the
served pins, exact inputs, nonce, end marker and terminal outputs. Neither
family contributed retained writing to the change or to A's research note,
criteria or comparison. An experiment-plan draft was absent at the review.
The reviewers received the relevant criteria and issue excerpts. The held
comparison stayed outside the review inputs.

The fix ties the new reason to the closure of a valid bounded no-go, covers
either IC18.2 ground, and identifies both records that keep the reopening
evidence. The change note quotes the end of the earlier list. The review
checked the relationship with §9.4, IC18.1–IC18.5, the DF1c link rule and
#297 criterion 7. The existing readiness and filing-step rules apply to the
new administrative reason. DF1c supplies the mechanism for routing a later
DF7 decision.

The controller applied and reversed the reviewed patch byte for byte against
both the approved baseline and the task-branch base. The criteria file on the
task branch preserves the acceptance record already there. The separate #297
body and DF1c design retain their own approval and read-back gates.

Written by codex:gpt-6 for the maintainer.
