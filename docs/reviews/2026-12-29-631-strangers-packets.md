<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Which strangers' packets count against a read (#631): reviews

Class S, text only: `docs/specs/callbacks.md` 5.1.1 and Q12,
`docs/specs/rx.md` 5.7, 5.12 and Q28, `docs/specs/first-read-only-mount.md`
4, 5.2, 5.10, 7 (F92) and 9.

## Seats

| Round | Revision | Seat | Verdict | Security |
|---|---|---|---|---|
| 1 | `7e58324b` | `gemini:gemini-4-neon-high` | FAIL 2/2/2 | FAIL* |
| 1 | `7e58324b` | `claude-code:claude-mythos-5-2`* | FAIL 0/1/6 | PASS* |
| 2, fix round 1 | `8efac0f3` | `gemini:gemini-4-neon-high`* | PASS 0/0/0 | not given |
| 2, fix round 1 | `8efac0f3` | `claude-code:claude-mythos-5-2`* | PASS 0/0/2 | PASS* |
| 3, whole change after the join with #476 | base `2403a7e639382a1af667bbe0d660481e7c0ad078`, head `9f3209165b7dbe22eca3d18dca38a2f7b796dba0`, tree `0cac437991a9fceb63f31fa79623608335e2bd4e` | `gemini:gemini-4-neon-high`*, fresh session | FAIL 0/5/2 | PASS* |
| 4, fix round 2 | `2918e886`, tree `9855e75b6ca0ef2012864f18112c5741fa17d370` | `gemini:gemini-4-neon-high`* | FAIL 0/4/1, all on this record | PASS* |
| 4, fix round 2, specifications only | `2918e886` | `claude-code:claude-mythos-5-2`* | PASS 0/0/1 | PASS* |
| 5, fix round 3: this record and one sentence of the mount page | `993d7200`, tree `de5ef787021d7b80645f0dd4f71a1d12351ae8cb` | `gemini:gemini-4-neon-high`*, fresh session | PASS 0/0/2 | PASS* |
| 6, whole change after the join with #497 | base `2f2a22f48d53afd0248a09d07dfa93128d3f66ff`, head `527af6d93390f34239fa5a35cd87fe5aa335f148`, tree `5f8ce3f544e3cf1170698c41c10d0884c393c310` | `gemini:gemini-4-neon-high`*, fresh session | PASS 0/0/3, all on this record | PASS* |

Counts are blockers, majors and minors. `*` marks a use that is
uncalibrated on IronAFS. Every seat read the repository. Quota headroom was
not reported.

- **Authors.** `codex:gpt-6.2-sol` (xhigh, codex CLI) wrote the text. The
  maintainer's session, `claude-code:claude-opus-5-6`, wrote the issue's
  brief, which was reviewed before it was filed, decided on the findings, and
  wrote the wording at `4acacd05`, the repairs of rounds 3 and 4 and this record.
  The sentence added at `993d7200` is in the words of
  `claude-code:claude-mythos-5-2`.
- **First seat and security review.** `gemini:gemini-4-neon-high` (high). Its
  family wrote none of this change.
- **A departure for the owner to accept.** Criterion 5 of the issue asks for
  two families that did not write the final text. Gemini is the only one that
  has reviewed it. The second read is by `claude-code:claude-mythos-5-2`, at
  its lane's default effort (not reported). Its family wrote the wording at
  `4acacd05`, the repairs at `2918e886`, two of them of major findings, and
  the sentence added after round 4, so
  it is not independent of the final text and is not listed in
  `AI-Reviewed-by:`. Where an issue's own plan is stricter, the workflow keeps
  both seats independent and the change waits (`docs/workflow.md`, section 2,
  "The second seat"). GLM had little quota before 2026-12-31, and DeepSeek was
  not run. Landing with Gemini alone needs the owner's acceptance.

## Whole-change read

`gemini:gemini-4-neon-high`, high, in a fresh session, at the base, head and
tree of round 3 above. It read the full difference, this record, the records
of #476 and of the mount's issue briefs, and the review index; `callbacks.md`,
`rx.md`, `first-read-only-mount.md` and `seams-and-scheduling.md`; ADR 0006,
0015 and 0016; `docs/workflow.md`; the client's `owner/transport.rs` with its
tests; and `packet.rs` of the Rx crate.

Round 6 is the read that counts for the merge. It covers the change joined
with `main` after #554, #66, #632 and #497. The join resolved two files by
hand. In `first-read-only-mount.md` the glossary keeps this change's Suspect
count, and the table of cases keeps its F92 and takes the fuller lab-mount
row of `main`. In `rx.md`, Q28 keeps this change's evidence rules and takes
the idle-service sentences of `main`. The read compared both sides, found no
sentence lost and no contradiction with what `main` had gained, and read the
three specifications, ADR 0015, 0016 and 0018 and this record. After it only
this record changed.

**Carried forward over #641.** `main` moved to
`d2550ce38082a7d31fe7ca9bedd87e08e992c083`. The join (`670e39ac`, tree
`22add214913834c3b7e3af6712dc81199acb49d6`) had no conflict, and this
change's added and removed lines are the same as before it. #641 changed two
of the pages this change touches: `first-read-only-mount.md` gained one
paragraph that the loop charges its storage to the byte account, and `rx.md`
gained the closed list of crates that `ironafs-rx` may depend on. Neither
says which packets count, and the count is one integer that takes no storage
per packet. READ by the maintainer's session; round 6 was not repeated.

**Carried forward over #642.** `main` moved to
`0e65ced3a17735e647d66e4e21e9ff25e58cb404`. The join (`158cfecd`, tree
`6889ef51e3ab65caebdcc64bb83bc3daf023ab65`) had no conflict, and this
change's added and removed lines are the same as before it. #642 shares only
`callbacks.md` with this change and adds what one lab run observed (CB3, Q1).
It changes no rule. The breaks and the reset it saw all count under this
change's table, and its finding that a loss before Rx can go unseen agrees
with the rule that an empty socket proves no more than that. READ by the
maintainer's session; round 6 was not repeated.

## Findings and what became of them

| Finding | Origin | Kind | Disposition |
|---|---|---|---|
| 1, Gemini, blocker · packet types that no evidence settles were exempt | pre-existing | contract | Only ACK and ABORT are exempt, each with its own observations. |
| 1, Gemini, blocker, and Mythos, major · jumbo-marked data was exempt on the sponsored path | pre-existing | contract | It counts in both directions on both paths. |
| 1, Gemini, major, first half · the identity exception left user status and bytes 24 and 25 unchecked | pre-existing | contract | Both must be zero. |
| 1, Gemini, the same major, second half · data from a server passed with unassigned flag bits set | pre-existing | contract | Bits `0x10`, `0x20`, `0x40` and `0x80` must be clear. |
| 1, the controller's decision, no reviewer's finding · a complete packet too short to hold a type was exempt on the sponsored path | pre-existing | contract | It counts on both paths. |
| 1, Gemini, major, and Mythos, minor · failure rates were called upper bounds | pre-existing | correctness | Corrected in the note on #631, outside this change: estimates, acknowledgement rounds charged, two strict bounds with their conditions. |
| 1, Mythos, minor · the check after a reported loss had no checkable result | pre-existing | consistency between parts | Restored, with the model's verdict for a loss that nobody reports. |
| 1, both, minors · the comparison after the final drain, two citations, a near miss the driver cannot produce, F92 missing from section 9 | pre-existing | other | Repaired. |
| 1, both, minors · in the note on #631, outside this change: one number, and the assumed file tree and kernel | pre-existing | other | The number is corrected. The assumption is stated, and a pinned run is owed below. |
| 2, Mythos, minor · a planted fault no longer named the jumbo reading | introduced by fix round 1 | other | Named, `4acacd05`. |
| 2, Mythos, minor · the author's report called the owed code work "sponsored" only | introduced by fix round 1 | other | "What is owed" below names the owner's receive check, which both paths use. |
| 3, major · F92 asked today's silent mount for a loss report that 5.10, point 5 does not count | pre-existing, sharpened in fix round 1 | consistency between parts | The loss cases run on an owner with idle service. |
| 3, major · 5.2, point 7.3 implied object, volume and server counters on this mount | pre-existing | correctness | The run-wide count stands in for them. |
| 3, major · this record left out authorship, calibration, route and effort | pre-existing in the record | contract | Added above. |
| 3, major · "What is owed" left out two gaps of the code | pre-existing in the record | contract | Added below. |
| 3, major · this table mixed two findings, left out one, and gave no origins | pre-existing in the record | contract | Corrected. |
| 3, minor · the glossary's suspect count was out of date | introduced by fix round 1 | consistency between parts | Points to the rule. |
| 3, minor · the scope line left out edited sections | pre-existing in the record | other | Added. |
| 4, major · this record blamed the join with #476 for two majors of round 3 | introduced by fix round 2 | correctness | The join changed no file. Both stood in the text of `7e58324b`, and rounds 1 and 2 missed them. |
| 4, major · round 1's security verdict was recorded as not given | pre-existing in the record | correctness | It was FAIL. |
| 4, major · the whole-change read lacked its tree and the files read | introduced by fix round 2 | contract | Added above. |
| 4, major · the departure misstated the workflow's rule for DeepSeek and what Anthropic wrote | introduced by fix round 2 | contract | Rewritten above. |
| 4, minor · round 1's findings were attributed wrongly | introduced by fix round 2 | correctness | Corrected. |
| 4, Mythos, minor · 5.2, point 7.3 no longer said that a read keeps the other checks of callbacks.md, 5.1.1 | introduced by fix round 2 | contract | Said, in words that fit the sentence before it: the count stands in for the daemon's counters only. |
| 5, minor · the origin of one finding of round 4 was wrong | introduced by fix round 3 | correctness | Corrected. |
| 5, minor · the note below lacked two of its counts, and did not say that no separate request was made | introduced by fix round 3 | contract | Added. |
| 6, minor · a blank line cut the table of findings in two | introduced by fix round 3 | other | Removed. |
| 6, minor · the authors left out Mythos, whose words stand in one sentence | introduced by fix round 3 | contract | Named. |
| 6, minor · the basis for carrying the read forward was out of date after the join | introduced by the join | contract | Replaced by round 6. |

Blockers and majors by reading: Gemini 4, 0, 5, 4, 0, 0; Mythos 1, 0, 0.
Confirmed correctness or contract findings of any severity: Gemini 4, 0, 4, 5,
2, 2; Mythos 2, 0, 1. Of round 3's five majors, two were defects of the
specification that the earlier rounds had missed and three were in this
record. All four majors of round 4 are in this record. Fix round 2 introduced
five of round 4's six findings, three majors and both minors: the defects had
moved from the specifications to this record. The specifications have had no
blocker or major since `2918e886`, and nothing is open in them.

Fix round 3 corrects this record and adds that one sentence. For it the
maintainer's session relied on what the owner wrote on 2026-12-24: "if we need
more then 2, you can decide if you think a few more rounds might get us there
or we need to do something else". That is a standing permission. It names no
change and was not given for this one. There was no separate request,
recommendation or convergence note before the round, so the owner accepts its
use here with the merge. The findings of rounds 5 and 6 were then corrected in
this record. Round 6 read the repairs of round 5; its own were not read again.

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
