<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Which strangers' packets count against a read (#631): reviews

Class S, text only: `docs/specs/callbacks.md` 5.1.1 and Q12,
`docs/specs/rx.md` 5.7, 5.12 and Q28, `docs/specs/first-read-only-mount.md`
4, 5.2, 5.10, 7 (F92) and 9.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | `7e58324b` | `gemini:gemini-4-neon-high` | FAIL 2/2/2 | not given |
| 1 | `7e58324b` | `claude-code:claude-mythos-5-2`* | FAIL 0/1/6 | PASS* |
| 2, fix round 1 | `8efac0f3` | `gemini:gemini-4-neon-high`* | PASS 0/0/0 | not given |
| 2, fix round 1 | `8efac0f3` | `claude-code:claude-mythos-5-2`* | PASS 0/0/2 | PASS* |
| 3, whole change after the join with #476 | base `2403a7e639382a1af667bbe0d660481e7c0ad078`, head `9f3209165b7dbe22eca3d18dca38a2f7b796dba0` | `gemini:gemini-4-neon-high`*, fresh session | FAIL 0/5/2 | PASS* |
| 4, fix round 2 | @@FIX@@ | `gemini:gemini-4-neon-high`* | @@LAST@@ | @@LASTS@@ |

Counts are blockers, majors and minors. `*` marks a use that is
uncalibrated on IronAFS. Every seat read the repository. Quota headroom was
not reported.

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the text. The
  maintainer's session, `claude-code:claude-opus-5-6`, wrote the issue's
  brief, which was reviewed before it was filed, decided on the findings, and
  wrote the wording at `4acacd05`, the repairs of round 3 and this record.
- **First seat and security review.** `gemini:gemini-4-neon-high` (high). Its
  family wrote none of this change.
- **A departure for the owner to accept.** Criterion 5 of the issue asks for
  two families that did not write the text. Gemini is one. The second read is
  by `claude-code:claude-mythos-5-2`, at its lane's default effort (not
  reported). It ran before `4acacd05`, but its family has since written the
  wordings named above, so it is not independent of the final text and is not
  listed in `AI-Reviewed-by:`. GLM had scarce quota until 2026-12-31, and
  DeepSeek is used only when the owner asks for it.

## Findings and what became of them

| Finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1, Gemini, blocker · packet types that no evidence settles were exempt | pre-existing | contract | Only ACK and ABORT are exempt, each with its own observations. |
| 1, Gemini, blocker, and Mythos, major · jumbo-marked data was exempt on the sponsored path | pre-existing | contract | It counts in both directions on both paths. |
| 1, Gemini, major · the identity exception left user status and bytes 24 and 25 unchecked | pre-existing | contract | Both must be zero. |
| 1, Gemini, major · data from a server passed with unassigned flag bits set | pre-existing | contract | Bits `0x10`, `0x20`, `0x40` and `0x80` must be clear. |
| 1 · a complete packet too short to hold a type was exempt on the sponsored path | pre-existing | contract | It counts on both paths. |
| 1, both · failure rates were called upper bounds | pre-existing | correctness | Corrected in the note on #631, outside this change: estimates, acknowledgement rounds charged, two strict bounds with their conditions. |
| 1, Mythos, minor · the check after a reported loss had no checkable result | pre-existing | consistency between parts | Restored, with the model's verdict for a loss that nobody reports. |
| 1, both, minors · the comparison after the final drain, a citation, F92 missing from section 9, one number | pre-existing | other | Repaired. |
| 2, Mythos, minor · a planted fault no longer named the jumbo reading | introduced by fix round 1 | other | Named, `4acacd05`. |
| 2, Mythos, minor · the author's report called the owed code work "sponsored" only | introduced by fix round 1 | other | "What is owed" below names the owner's receive check, which both paths use. |
| 3, major · F92 asked today's silent mount for a loss report that 5.10, point 5 does not count | introduced by the join with #476 | consistency between parts | The loss cases run on an owner with idle service. |
| 3, major · 5.2, point 7.3 implied object, volume and server counters on this mount | introduced by the join with #476 | correctness | The run-wide count stands in for them. |
| 3, major · this record left out authorship, calibration, route and effort | pre-existing in the record | contract | Added above. |
| 3, major · "What is owed" left out two gaps of the code | pre-existing in the record | contract | Added below. |
| 3, major · this table mixed two findings, left out one, and gave no origins | pre-existing in the record | contract | Corrected. |
| 3, minor · the glossary's suspect count was out of date | introduced by fix round 1 | consistency between parts | Points to the rule. |
| 3, minor · the scope line left out edited sections | pre-existing in the record | other | Added. |

Majors and blockers by reading: Gemini 4, 0, 5; Mythos 1, 0. Of the five, two
came from the join with newer rules and three concern this record.

## What is owed

- Code: the owner's receive check, which both paths use, counts less than the
  text now asks. It misses types other than ACK and ABORT; data from a server
  with any of the bits `0x10`, `0x20` (jumbo), `0x40` or `0x80` set; an
  otherwise matching identity question with a user status or bytes 24 and 25
  other than zero; and a complete packet too short to hold a type.
- Evidence: the identity question's reduced fixture (`docs/specs/rx.md` Q1,
  row 8), loss before Rx (Q28), and a run pinned to a revision, kernel and
  file tree for the rates.
- The owner's answer on the rates is recorded in #631: the strict rule stays.

Written by claude-code:claude-opus-5-6 for the maintainer.
