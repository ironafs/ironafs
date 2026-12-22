<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The disposable test cell: design and bring-up measurement

Class S. The [test cell specification](../specs/test-cell.md) for
[#269](https://github.com/ironafs/ironafs/issues/269), the change it makes
to [testing.md](../specs/testing.md) §5.5, point 7, and section 10, and the
[record of the bring-up measurement](evidence/269/README.md#bring-up-measurement-of-the-test-cell).
Base: `a38c34ae37403885fa2736870c2415de35bb3344`. No code is in this change.
What #269 no longer promises is in #463.

## Where the text comes from

`claude-code:claude-opus-5-6` wrote the design, the issue texts and this
record. The specification is design version 4 (SHA-256 `bbff40ab`), whose
design text is that of the reviewed version 3. Landing it changed only:

- the status line, and the kind and class beside it;
- the paragraph that says why its sections differ from the template's;
- links from "step N" to the two evidence files, and #463's number in
  the section on the parked work;
- sections 12 to 14: the quoted decision, the sources, this link;
- line breaks;
- what the review of this change asked for, below: section 10 now holds the
  cases, one id each, and section 11 the parked work's triggers; source
  labels; five open facts; two limits on section 7.

Section numbers in the design review's findings are those of the
specification as landed.

The testing.md text is word for word what the owner approved. The evidence
files were cut from the complete records by a script; the evidence README
says what was left out.

## Design review

B, M and m are blockers, majors and minors. Every seat read the repository
at `a38c34ae`. Quota headroom was not reported.

| Round | Seat | Served model and effort | Verdict (B/M/m) |
|---|---|---|---|
| 1, version 2 (`03c49816`) | First review | `glm:glm-5.3`, high | PASS 0/0/5 (uncalibrated on IronAFS) |
| 1 | Security | `gemini:gemini-4-neon-high` | FAIL 1/5/4 (uncalibrated on IronAFS) |
| 1 | Extra attack, the author's own family, not a required seat and not credited | Claude, Mythos 5.2 | FAIL 0/2/10 |
| 2, version 3 (`bbff40ab`) | Verification of fix round 1 | `glm:glm-5.3`, high | PASS 0/0/0 (uncalibrated on IronAFS) |
| 2 | Verification of fix round 1 | `gemini:gemini-4-neon-high` | PASS 0/0/3 (uncalibrated on IronAFS) |

One fix round. The three minors of round 2 were then fixed with the
reviewer's own wording and nothing else changed.

## Findings

Origin is pre-existing unless the row says otherwise. N is the security
seat, G the first review, F the extra attack. "Fixed" means both required
seats found it closed in round 2.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| N1 | Blocker | Contract | Only the new command had the machine check; `cell pin` stayed open to laptops, Podman and remote engines while the issues dropped the protections that covered them | Fixed: one shared entry for both commands (§3, §10) |
| N2 | Major | Contract | Three protections of #269 were dropped without appearing in the owner's table | Fixed: the table and #463 name each one |
| N3 | Major | Correctness | The search for leftovers missed stopped containers | Closed by removing the search: the machine is single-use, and §3 says leftovers are not looked for |
| N4 | Major | Correctness | The engine was called before its empty configuration existed; Podman could hide behind a `docker` command | Fixed: checks 4 and 6, and the order in §4 |
| N5 | Major | Correctness | Clean-up after a failure was stated for one case only | Fixed: §4, step 9, and case R25 in §10 |
| N6 | Major | Contract | #269's criterion 4 listed none of the refusals | Fixed in #269 |
| N7 | Minor | Contract | #353 lost clean-up after a failure | Fixed in #353 |
| N8 | Minor | Correctness | Empty boot ids, the lock's kind and container tools without marker files were not covered | Fixed: checks 2 and 5, and "What it cannot prove" |
| N9 | Minor | Consistency between parts | testing.md said `xtask` checks the base digest, and kept the old test's name | Fixed in both places |
| N10, F2 | Minor, major | Missing mechanism | Engine calls had no deadline of their own | Fixed: §4, "Time limits" |
| F1, G2 | Major, minor | Missing mechanism | A failed run printed neither server logs nor container states | Fixed: §7 |
| F3 | Minor | Other | The refusal on leftovers was not needed | Fixed with N3 |
| F4 | Minor | Correctness | Expected values were not parsed first, so empty could equal empty | Fixed: §5 |
| F5 | Minor | Correctness | A server's version line does not prove the package | Fixed: the package table does (§5) |
| F6 | Minor | Consistency between parts | The boot id check needs the builder, so it cannot come first | Fixed: checks 6 and 7 |
| F7 | Minor | Other | An object record on disk that nothing read | Removed (§6) |
| F8 | Minor | Consistency between parts | The installer on `main` commits a named image from the running builder | Fixed: §4, step 3 |
| F9 | Minor | Contract | A hosted job can write the cache service | Fixed: §2, and §11, trigger 1 |
| F10 | Minor | Other | A cancellation trial would prove nothing about clean-up | Removed from #353 |
| F11 | Minor | Correctness | Wrong step cited for the empty answers; the second dependency was not named | Fixed: §4 |
| F12 | Minor | Correctness | Said the text claims that a set-up with a key was measured | Refuted: §8 already listed keys as not measured, and the first run's steps 131 to 134 show that the key was never added. The security seat agreed in round 2 |
| G1 | Minor | Correctness | `IRONAFS_CELL_ENGINE` could still select Podman | Fixed with N4 |
| G3 | Minor | Consistency between parts | The size estimate's staged rollout contradicts the workflow check | Fixed in the working notes |
| G4 | Minor | Contract | The header claimed ADR 0004's O48, point 1 | Fixed: the claim is gone |
| G5 | Minor | Contract | No closing condition for #353 | Fixed in #353 |
| Round 2, 1 | Minor, from fix round 1 | Consistency between parts | #269's failure case bound `cell pin` to an ownership rule it does not have | Fixed in #269 |
| Round 2, 2 | Minor, from fix round 1 | Contract | R3-S2 was called closed, though something can still write between today's checks in the running builder and its stop | Fixed in #269 and #463: closed in part |
| Round 2, 3 | Minor, from fix round 1 | Consistency between parts | The estimate placed the server's name check in a change with no real server | Fixed in the working notes |

## The measurement

EXECUTED on 2026-12-22, twice, each time on a new single-use virtual
machine: first at `57443038`, then at `b92611d3` after the order of start
was changed. The harness only records; it gives no verdict. It is not
merged. Before each run `codex:gpt-6.3-astra`, xhigh, through the codex CLI,
checked it (both verdicts uncalibrated on IronAFS):

| Commit | Verdict (B/M/m) | What followed |
|---|---|---|
| `57443038` | FAIL 0/2/1 | Both majors were about the machine's network, not the harness: a default route could return, and the host's firewall was not verified. The minor was that the guide's list of allowed connections left out DNS; public resolvers were then allowed and name resolution checked. The machine was set up so that no route could return, and its isolation was tested live, from the machine and from a container, before the run. There was no second verdict |
| `b92611d3` | PASS 0/0/3 | The three were recorded, not fixed: a leftover image could be missed if its removal failed, two time limits run slightly over, and the guide called two known answers unknown |

The answers were read from each complete record twice, separately, by
`claude-code:claude-opus-5-6` and `codex:gpt-6.3-astra`; for the corrected
run both gave the same answers.

The design does not rely on the earlier isolation measurements. They are
listed in the evidence README for #463.

## The owner's decisions, 2026-12-22

- The smaller route: one command on a single-use machine, with the
  protections it does not need moved to #463.
- The exact texts of #269, #353, #463 and testing.md, with the table of
  what they give up.
- The full package list, for the next change.

## Review of this change

The first round read `a38c34ae..bc7af483`. The second read the fixes,
`bc7af483..d5e0f146`, and the specification again. The third read fix round
2, `d5e0f146..f2ef58e5`. Quota headroom was not reported.

| Round | Seat | Served model and effort | Verdict (B/M/m) |
|---|---|---|---|
| 1 | First review, codex CLI | `codex:gpt-6.3-astra`, xhigh | FAIL 0/2/6 (uncalibrated on IronAFS) |
| 1 | Security | `gemini:gemini-4-neon-high` | PASS 0/0/2 (uncalibrated on IronAFS) |
| 2 | Verification of fix round 1, codex CLI | `codex:gpt-6.3-astra`, xhigh | PASS 0/0/4 (uncalibrated on IronAFS) |
| 2 | Verification of fix round 1, security | `gemini:gemini-4-neon-high` | PASS 0/0/2 (uncalibrated on IronAFS) |
| 3 | Verification of fix round 2, codex CLI | `codex:gpt-6.3-astra`, xhigh | PASS 0/0/0 (uncalibrated on IronAFS) |
| 3 | Verification of fix round 2, security | `gemini:gemini-4-neon-high` | PASS 0/0/1 (uncalibrated on IronAFS) |
| Whole change | Fresh session, below | `glm:glm-5.3`, high | PASS 0/0/0 (uncalibrated on IronAFS) |

The first review was dispatched to `glm:glm-5.3` first. One attempt ran and
reached the account's usage limit before a verdict; the others never started
or were refused by the provider's limits. None counts. The seat then went to
GPT, which wrote none of the change.

Every finding was checked at its source. Origin is pre-existing unless the
row says otherwise. A is the first review, S the security seat. Both seats found
all of round 1's fixed, except that the first review called A2 fixed in
part: B1 to B3 are what was left. The minors of round 2 (B) were then fixed
as the seats proposed, and nothing else changed: fix round 2. Round 3's one
minor was about this record, which had called every finding of round 1
pre-existing; the sentence on origin above replaces that.

| Id | Severity | Kind | Finding | Disposition |
|---|---|---|---|---|
| A1, S1 | Major, minor | Contract | The refusal cases had no ids in section 10, where the refusal-coverage check looks for them, and the table left out Windows, a mark others can write and a mark that is no regular file | Fixed: §10 lists each case with its id |
| A2, S2 | Major, minor | Contract | Numbered points had no source label, platform facts were passed off as choices, and T1 and T2 lacked EXECUTED | Fixed: labels, and Q1 to Q5 in §13 |
| A3 | Minor | Correctness | Steps 39 and 46 alone do not show the host's boot id | Fixed: the record's own entry for it is restored; the three values are equal in the complete record |
| A4 | Minor | Consistency between parts | Section 7 printed and copied output that testing.md §5.5, point 2, withholds in scheduled jobs | Fixed: §7 |
| A5 | Minor | Consistency between parts | A failed removal cannot be preceded by diagnostics of every container | Fixed: §7 |
| A6 | Minor | Correctness | F4 took a redacted address in the site line for a name | Fixed: the clause is gone |
| A7 | Minor | Correctness | The first run's table said a key was set up; its installation had failed | Fixed in the evidence README |
| A8 | Minor | Contract | The harness checks lacked route, first verdict and calibration note | Fixed: "The measurement" |
| B1, first review | Minor | Contract | §3 stated what replay tools and other container tools do, which Q2 does not measure, and R8 asked for any container to be noticed | Fixed: the first is an assumed threat, the second a condition, and R8 names the two files |
| B2, first review | Minor | Contract | §4 called the no-authorization mode documented and said who is an administrator; neither was shown | Fixed: the design treats them as administrators |
| B3, both seats | Minor, from fix round 1 | Consistency between parts | T3's row in §13 left out §4, whose new labels cite it | Fixed |
| B4, first review | Minor, from fix round 1 | Contract | The record counted one minor of the first harness check without saying what it was | Fixed: "The measurement" |
| B5, security | Minor | Consistency between parts | §10 said only R1 to R11 hold for `cell pin`, though §3 gives it every check, and did not say that R14's refused run calls no engine | Fixed: §10 |

### Whole-change read

Two fix rounds were completed, so a seat that wrote none of the change read
all of it in a fresh session (`docs/workflow.md` §3, step 8).

- Target base: `a38c34ae37403885fa2736870c2415de35bb3344`.
- Pull request head: `f2ef58e5069a63fb45a6cc22ebc6ff63620c2d88`.
- Squash tree: `9a8653bdcbce3ee3cefd14791d1630b8922c93ac`.
- Read: every changed file, with the evidence steps the specification
  cites, ADR 0004, ADR 0009, `docs/workflow.md` and
  `docs/reviews/README.md` where the change relies on them.
- Verdict: PASS, no finding.
- Not checked by the seat: the digests in the evidence README, because it
  could run no hashing command. The controller recomputed all four and they
  match. The complete records are private, so the seat took their contents
  on this record's word.

The commit after that head changes this record only: round 3, this section
and the sentence on origin. The specification, testing.md and the evidence
are the bytes that were read, so the read still covers the change.
