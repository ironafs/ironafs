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
  section 10;
- sections 12 to 14: the quoted decision, the sources, this link;
- line breaks.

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
| N1 | Blocker | Contract | Only the new command had the machine check; `cell pin` stayed open to laptops, Podman and remote engines while the issues dropped the protections that covered them | Fixed: one shared entry for both commands (§3, §11) |
| N2 | Major | Contract | Three protections of #269 were dropped without appearing in the owner's table | Fixed: the table and #463 name each one |
| N3 | Major | Correctness | The search for leftovers missed stopped containers | Closed by removing the search: the machine is single-use, and §3 says leftovers are not looked for |
| N4 | Major | Correctness | The engine was called before its empty configuration existed; Podman could hide behind a `docker` command | Fixed: checks 4 and 6, and the order in §4 |
| N5 | Major | Correctness | Clean-up after a failure was stated for one case only | Fixed: §4, step 9, and a row in §11 |
| N6 | Major | Contract | #269's criterion 4 listed none of the refusals | Fixed in #269 |
| N7 | Minor | Contract | #353 lost clean-up after a failure | Fixed in #353 |
| N8 | Minor | Correctness | Empty boot ids, the lock's kind and container tools without marker files were not covered | Fixed: checks 2 and 5, and "What it cannot prove" |
| N9 | Minor | Consistency between parts | testing.md said `xtask` checks the base digest, and kept the old test's name | Fixed in both places |
| N10, F2 | Minor, major | Missing mechanism | Engine calls had no deadline of their own | Fixed: §4, "Time limits" |
| F1, G2 | Major, minor | Missing mechanism | A failed run printed neither server logs nor container states | Fixed: §7 |
| F3 | Minor | Other | The refusal on leftovers was not needed | Fixed with N3 |
| F4 | Minor | Correctness | Expected values were not parsed first, so empty could equal empty; the site line shows a name, not an address | Fixed: §5 |
| F5 | Minor | Correctness | A server's version line does not prove the package | Fixed: the package table does (§5) |
| F6 | Minor | Consistency between parts | The boot id check needs the builder, so it cannot come first | Fixed: checks 6 and 7 |
| F7 | Minor | Other | An object record on disk that nothing read | Removed (§6) |
| F8 | Minor | Consistency between parts | The installer on `main` commits a named image from the running builder | Fixed: §4, step 3 |
| F9 | Minor | Contract | A hosted job can write the cache service | Fixed: §2, and §10, trigger 1 |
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
merged. Before each run a second family (`codex:gpt-6.3-astra`, xhigh)
checked it, and before the second run it found no blocker or major. The
answers were read from each complete record twice, separately, by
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

