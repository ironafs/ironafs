<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# One wait for the Linux mount (#632)

Class S, strongest tier. This approval covers a finite wait in ADR 0005
row 31 and an owned result validator in ADR 0018. The site and its fuzz
target follow owner acceptance and the ADR 0011 pin.

- Base of both rounds: `9cd9bcf48639ff97cf515ab4a7f8d412b847fdce`.
- **Authors.** `codex:gpt-6.2-sol` wrote the proposal, the repairs, the probe
  and the evidence page. The controller, `claude-code:claude-opus-5-6`, wrote
  the four wording changes at `826c0307`, small edits inside `93ab0623` and
  `89abc118`, and the corrections after the last read: in this record, in
  ADR 0005's Review entry and in the evidence page. Its family also wrote
  parts of ADR 0005 as it stood before, among them points that this change
  amends. The join at `f3226ccc` adds the mount brief review record.
- **The first seat** and the security reviews are `gemini:gemini-4-neon-high`,
  high. Its family wrote none of this change. It is uncalibrated on IronAFS
  for the strongest tier, security reviews, fix verifications and the
  consistency pass.
- **The second read** is by `claude-code:claude-mythos-5-2`, in a session of
  its own, uncalibrated on IronAFS, at its lane's default effort, which was
  not reported. It is not listed in `AI-Reviewed-by:`.
- **A departure for the owner to accept.** Criterion 6 of the issue asks for
  "two families that wrote neither it nor the points it changes". Neither
  reviewing family meets all of it.
  - Gemini wrote none of this change, so it is independent by
    `docs/workflow.md`, §2. But it wrote the wait of #626 (`136127b9`,
    `9e1b2b7d`): parts of ADR 0005, points 1.3, 2, 5.2 and 5.5, of ADR 0004,
    C5.5, and of ADR 0017, which this change amends or extends.
  - Anthropic wrote small parts of this change and of the amended points.
    "The second seat" in §2 would let a session of that family take the
    second seat, but it leaves out work whose own plan is stricter, as this
    issue's is.
  - GLM had scarce quota until 2026-12-31. DeepSeek is used only when the
    owner asks for it, and was not asked for here.

  So the merge needs the owner's explicit acceptance of these two readers.
- Quota headroom was unreported.

## Rounds

| Round | Reviewed pin | Gemini | Mythos (second read) |
|---|---|---|---|
| 1 | `f945f878ed07a402a6093616699c6463f5d4ea16` | FAIL 0/3/2, SECURITY FAIL | FAIL 0/2/6, SECURITY FAIL |
| 2 | `93ab0623ab30bc712aeb3487e0bce50ace536921` | PASS 0/0/1, SECURITY PASS | PASS 0/0/3, SECURITY PASS |

Counts are blockers, majors and minors. Both final verdicts cover the
repair pin. Four wording changes followed, then the join and hosted evidence.

## Findings and dispositions

Round 1 findings have origin **pre-existing** in the proposal. All were accepted.

| Seat and grade | Kind | Finding and disposition |
|---|---|---|
| Mythos 1, major | correctness | No-progress pause could delay device work under bad datagrams. Capped at 1 ms awake, earliest due time and the stop watch. |
| Mythos 2, major | correctness | A second device request makes the active wait spin or hides fast UDP replies. The serial owner keeps row 30 while awaiting the answer. |
| Mythos 3, minor | correctness | Probe used the wrong release metadata API. Moved to `platform.freedesktop_os_release`, records `OSError` and tests both outcomes. |
| Mythos 4, minor | contract | ADR 0005 5.2 omitted row 31. Added the row-local declaration and differentiated calls by count. |
| Mythos 5, minor | missing mechanism | The opener's `O_NONBLOCK` source and proof were absent. Deferred the constant and native opener proof to the service-loop issue. |
| Mythos 6, minor | contract | Proposal markings would survive the merge and make acceptance ambiguous. §14 records the review. Dated acceptance wording follows #626. |
| Mythos 7, minor | correctness | Retiring a required role leaves no valid wait. Terminal states end service. A live UDP error-only report first gets a nonblocking receive. |
| Mythos 8, minor | contract | No reason given for the 250 ms cap. The design uses the margin inside #476's proposed 1 boot second socket-gap rule. |
| Gemini 1, major | correctness | Both the blind pause and in-flight device readiness could starve work. Bounded the pause and kept row 30 for the serial request. |
| Gemini 2, major | consistency between parts | ADR 0005 status, 5.2 and glibc accounting omitted row 31. All three now cover it. |
| Gemini 3, major | consistency between parts | Index and appendix links and actor sweep were incomplete. Added the cross-references, search terms, dispositions and actor checks. |
| Gemini 4, minor | correctness | A late failed check could leave a row marked reached. Mark success once after the checks and cleanup. Test a late companion failure. |
| Gemini 5, minor | correctness | Unused fourth fd could alias stdin and an error-only UDP report could end service without a receive. Require `fd = -1` and attempt the receive. |

Round 2 findings have origin **introduced by fix round 1**. The controller
took the four wording repairs at `826c0307`.

| Seat and grade | Kind | Finding and disposition |
|---|---|---|
| Mythos a, minor | correctness | A repeated UDP error could end service without a terminal condition. A receive returning the error counts as progress. A repeat without progress takes the bounded pause. |
| Mythos b, minor | consistency between parts | A fractional wait at each periodic UDP check could double the quiet wake count. Run that check up to 1 ms early. |
| Mythos c, minor | other | Review entries used loose model names. ADR 0005 uses exact IDs and ADR 0018 refers to the verdict record. |
| Gemini 1, minor | contract | A future caller that can serve all roles while a request runs had no 1 ms cap. Restored the cap for any active wait. |

## Evidence and remaining work

- **EXECUTED.** [Criterion 1](evidence/632/README.md), run 52500872496 at
  `e0f8d7fbd3453041607a9d87a2772186608f7bf9`: 160/160 reached and four
  exits 0. The independent row check agreed with the reducer, including
  both device modes and mixed readiness.
- **INSPECTED.** The approval adds row 31 to `EXPECTED` and mirrors
  `poll.h` in the approved inventory. The full-change reuse report has
  that one Rust definition and the manual inventory, licence and
  evidence files. See "Consistency pass".
- Criterion 4 still owes real site wake, timing and idle-cost evidence.
  #553 owns idle deadline startup and waiting through clock faults. The
  service-loop issue owns the nonblocking opener proof and the dispatch
  evidence in criterion 5. #97 owns the optional network source.

## Final whole-change read

`gemini:gemini-4-neon-high`, high, in a fresh session. Base
`569afcbd0d132c064dcfb22602f4a2528f19b86e`, head
`bfcb96dfe9e7983322a6ed484c22363a99b8b45d`, candidate tree
`94988808f8b546889b1d0248128316f35a496f05`. **FAIL 0/1/2, SECURITY PASS.**
All three findings are about this record and the evidence page. It found
nothing against the row, the ADRs, the rules of the wait or the measurement.

Read: the issue; ADR 0004 and its first part, 0005, 0008, 0010, 0011, 0017,
0018 and the index; the specifications' index, `seams-and-scheduling.md` and
`first-read-only-mount.md`; `coding-standards.md` and `workflow.md`;
`sites.json`, `linux_poll_read.rs`, the inventory tests, three more `xtask`
modules and the fuzz manifest reader; this record, five earlier review
records or evidence pages; and all of `evidence/632`.

| Grade | Kind | Finding and disposition |
|---|---|---|
| major | contract | The record did not say why no second independent family reviewed, nor name all commits of the second reader's family. Corrected above and in ADR 0005's Review entry. |
| minor | contract | The probe is in the change, although criterion 1 says it is never merged. The evidence page now says what stays unmerged and why the script is kept, and marks this as a departure for the owner to accept. |
| minor | contract | Uncalibrated uses, the second seat's effort and the results of the checks were missing. Added. |

The same family then checked the corrected record twice:

- at `96e3e3e5464b83e5f34bf049521460907695116e`, FAIL 0/1/3, SECURITY PASS.
  The workflow's fallback had been used for the second read, although this
  issue's plan is stricter. Authorship and uncalibrated uses were
  incomplete, and keeping the probe was not marked as a departure;
- at `885a304488a9178810e3b892f622182963481536`, FAIL 0/1/2, SECURITY PASS.
  The record hid that Gemini wrote the wait of #626. The entry on the
  consistency pass lacked its pin's facts, and ADR 0005 gave an imprecise
  reason.

All are contract findings on this record and on ADR 0005's Review entry. Each
was corrected as the finding says. @@LAST@@

## Checks

`cargo xtask check` on the final commit: in the pull request.

## Consistency pass

Commit: bfcb96dfe9e7983322a6ed484c22363a99b8b45d

- [extends] crates/xtask/src/os/inventory/tests.rs:113 - EXPECTED	const	4214..5104 | Extends the existing independent list of row identities with ("31", "linux-poll-mount") in table order; compared rows 25, 26, 29 and 30 in EXPECTED and its direct readers in crates/xtask/src/os/inventory/tests.rs (approved_linux_row_accepts_its_staged_headers, wipe_number, Table::current, Table::extended_inputs, complete_rows_rejects_empty_tables, complete_rows_rejects_mirrored_addition, complete_rows_rejects_mirrored_removal, complete_rows_rejects_missing_adr_tail, complete_rows_rejects_mirrored_reorder, complete_rows_rejects_mirrored_id_and_number_substitutions, assert_malformed_lines, extended_tables_preserve_rendered_rows_and_lookup_cells, data_rows_cannot_stand_in_for_the_header_pair) and complete_rows, which takes the list as a parameter; all stay unchanged.

- **Writer and verifier.** `gemini:gemini-4-neon-high` (high) wrote the verdict. The second seat was `claude-code:claude-opus-5-6` in a session of its own, by the fallback of `docs/workflow.md`, §2, for the reasons above. It ran at its default effort, not reported, and is uncalibrated on IronAFS. It checked it against the difference, the code and the full report: the label is right, but the reason named, among its readers, one function that takes the list as a parameter and one wrapper, and left out eleven of the 13 direct readers. It wrote the reason above, and `gemini:gemini-4-neon-high` confirmed all 13.
- **Report.** `cargo xtask reuse-report 569afcbd..bfcb96df`: one changed definition, floor 40, cap 5, no candidate and none cut.
- **By hand.** Row 31 of `crates/ironafs-os/sites.json` was compared with rows 25, 26, 29 and 30 and with its row and sheet in ADR 0005: its eight cells are equal, and its form is that of the approved rows.

Written by codex:gpt-6.2-sol and claude-code:claude-opus-5-6 for the maintainer.
