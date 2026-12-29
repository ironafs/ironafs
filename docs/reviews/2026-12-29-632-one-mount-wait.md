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
  the Review entries of ADR 0005 and ADR 0018, in the evidence page and, when
  joining `main` at `4dbbe46b` and after the read of that join, in
  `seams-and-scheduling.md`, 5.7a and section 14. Its family also wrote parts of ADR 0005 as it stood before, among
  them points that this change amends. The join at `f3226ccc` adds the mount
  brief review record; the join at `4dbbe46b` brings in the common callback
  rules (#476, `2403a7e6`).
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
| Mythos 8, minor | contract | No reason given for the 250 ms cap. The design uses the margin inside the 1 boot second socket-gap rule (#476). |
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
  In a single-threaded mount that serves while idle, a failed clock
  sample is terminal; #553 owns idle deadline startup, and waiting through
  clock faults only for a later driver whose rules allow recovery. The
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

The same family then checked the corrected record at `96e3e3e5`
(FAIL 0/1/3, SECURITY PASS) and `885a3044` (FAIL 0/1/2, SECURITY PASS), and
read the whole change again, in a fresh session, after the join with #476:
base `2403a7e639382a1af667bbe0d660481e7c0ad078`, head
`4dbbe46b612a774e2efb58ff9c805c874ede7ba3`, candidate tree
`c311487fc2f3d3d8b9d52ec5db4417cff0409b91`. **FAIL 0/2/3, SECURITY FAIL**:
the join left one rule of the wait against the rule that had just landed.

It read the full difference and the branch's history, the files above, and
`callbacks.md`, `fuse-codec.md`, `testing.md`, the review index, the records of
#476 and of the mount's issue briefs, `poll_read.rs`, `fuzz/decoders.tsv` and
the remaining `xtask` modules for the operating system.

| Pin | Grade | Origin | Kind | Finding and disposition |
|---|---|---|---|---|
| `bfcb96df` | major | pre-existing in the record | contract | It did not say why no second independent family reviewed, nor name all commits of the second reader's family. Corrected. |
| `bfcb96df` | minor | pre-existing in the evidence page | contract | The probe is in the change, although criterion 1 says it is never merged. The page now says what stays unmerged and why the script is kept, and marks this as a departure for the owner to accept. |
| `bfcb96df` | minor | pre-existing in the record | contract | Uncalibrated uses, the second seat's effort and the results of the checks were missing. Added. |
| `96e3e3e5` | major | introduced by fix round 2 | contract | The workflow's fallback was used for the second read, although this issue's plan is stricter. It is now a departure for the owner to accept. |
| `96e3e3e5` | minor | introduced by fix round 2 | contract | A wrong cross-reference, and authorship named incompletely. Corrected. |
| `96e3e3e5` | minor | introduced by fix round 2 | contract | Two uncalibrated uses were missing. Added. |
| `96e3e3e5` | minor | pre-existing in the evidence page | contract | Keeping the probe was not marked as a departure. Marked. |
| `885a3044` | major | introduced by fix round 3 | contract | The record hid that Gemini wrote the wait of #626. Said, with its places. |
| `885a3044` | minor | introduced by fix round 3 | contract | The entry on the consistency pass lacked its pin's facts and miscounted the readers. Corrected. |
| `885a3044` | minor | introduced by fix round 3 | contract | ADR 0005 gave an imprecise reason for the departure. Corrected. |
| `4dbbe46b` | major | introduced by the join with #476 | consistency between parts | 5.7a, point 4, left waiting through a failed clock open for a mount that must now stop there. The terminal stop is stated; the open part is only for a later driver. |
| `4dbbe46b` | major | pre-existing in the record | contract | It showed neither the convergence nor the permission for the later fix rounds, nor each finding's origin. This table and the next section. |
| `4dbbe46b` | minor | introduced by the join with #476 | contract | The join's author and content were not named. Added. |
| `4dbbe46b` | minor | pre-existing | contract | ADR 0005 and ADR 0018 called the final read still due. Corrected. |
| `4dbbe46b` | minor | pre-existing in the record | contract | The comparison by hand left out `REUSE.toml` and the scripts. Added. |

The repairs of the last five were checked by the same family at
`56f4b4c7130ba9d29e29a65c462468531e87f4a4`: **PASS 0/0/2, SECURITY PASS**. It
closes all five and holds the whole-change read for this head, tree
`c01bcffe536773652541b527066de162c2ef040d`, as passed. Its two minor findings
were gaps in this record: the tree, the files read and two verdicts above, and
two one-line edits missing under Authors. Both are filled in.

### The read is carried forward

`main` was then joined at `c9a6d9f7204a999aa735111b0601884a7aff0b6d`, which
brings in the measurement of an aborted FUSE connection (#554, `625a40e7`). That
change and this one share no file, and the lines that this change adds and
removes are the same before and after the join. Its new facts agree with the
rule for a device that has ended: after each abort, the next read from the
device failed with `ENODEV` (`fuse-codec.md`, 12.1, FM24). So the verdicts stand
for this head. The controller made this comparison; no seat has read the joined
tree.

`main` was joined once more at `17d232184c2450742a7365e2474fc8bb1d5d1dee`, with
the idle service of the lab mount (#66, `28c2866e`), text only. The two share
only the index of the ADRs, on different lines. The lines that this change adds
and removes are again the same, so the verdicts stand by the same comparison.

### Convergence and permission

Gemini's majors by reading: 3, 0, then 1, 1, 1 on the record, then 2. The design
itself had no blocker or major after round 1 until the join brought in a newer
rule. The others concern the record, the evidence page and ADR 0005's Review
entry: each correction of the record had left or made another gap in it.

Fix rounds: `93ab0623`, `96e3e3e5`, `885a3044`, `beb679a8`, and the repair after
the join. For the third and later ones the maintainer's session relied on what
the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you
think a few more rounds might get us there or we need to do something else".
That is a standing permission. It names no change and was not given for this
one, so the owner accepts its use here with the merge.

## Checks

`cargo xtask check` on the final commit: in the pull request.

## Consistency pass

Commit: 17d232184c2450742a7365e2474fc8bb1d5d1dee

- [extends] crates/xtask/src/os/inventory/tests.rs:113 - EXPECTED	const	4214..5104 | Extends the existing independent list of row identities with ("31", "linux-poll-mount") in table order; compared rows 25, 26, 29 and 30 in EXPECTED and its direct readers in crates/xtask/src/os/inventory/tests.rs (approved_linux_row_accepts_its_staged_headers, wipe_number, Table::current, Table::extended_inputs, complete_rows_rejects_empty_tables, complete_rows_rejects_mirrored_addition, complete_rows_rejects_mirrored_removal, complete_rows_rejects_missing_adr_tail, complete_rows_rejects_mirrored_reorder, complete_rows_rejects_mirrored_id_and_number_substitutions, assert_malformed_lines, extended_tables_preserve_rendered_rows_and_lookup_cells, data_rows_cannot_stand_in_for_the_header_pair) and complete_rows, which takes the list as a parameter; all stay unchanged.

- **Writer and verifier.** `gemini:gemini-4-neon-high` (high) wrote the verdict. The second seat was `claude-code:claude-opus-5-6` in a session of its own, by the fallback of `docs/workflow.md`, §2, for the reasons above. It ran at its default effort, not reported, and is uncalibrated on IronAFS. It checked it against the difference, the code and the full report: the label is right, but the reason named, among its readers, one function that takes the list as a parameter and one wrapper, and left out eleven of the 13 direct readers. It wrote the reason above, and `gemini:gemini-4-neon-high` confirmed all 13.
- **Report.** `cargo xtask reuse-report 569afcbd..bfcb96df`: one changed definition, floor 40, cap 5, no candidate and none cut. Both seats judged it at `bfcb96df`. The commit named above is the later join with `main` at `28c2866e`: its report has the same one line, and `crates/xtask/src/os/inventory/` is unchanged between the two commits. The maintainer's session compared them; the seats did not read the line again.
- **By hand.** Row 31 of `crates/ironafs-os/sites.json` was compared with rows 25, 26, 29 and 30 and with its row and sheet in ADR 0005: its eight cells are equal, and its form is that of the approved rows. `REUSE.toml` adds one evidence glob in the form of the entries for `docs/reviews/evidence/269/`. The three Python files under `docs/reviews/evidence/632/` have no Python helper or test harness in the repository to reuse; `probe.py` uses the framing constants of `fuse-codec.md`, 5.1, 5.3 and 5.5.

Written by codex:gpt-6.2-sol and claude-code:claude-opus-5-6 for the maintainer.
