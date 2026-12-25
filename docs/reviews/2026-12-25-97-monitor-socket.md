<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The network monitor's socket: ADR 0005, row 23, and ADR 0014

Class S. The change proposes the amended row 23 of [ADR 0005](../adr/0005-ironafs-os.md), [ADR 0014](../adr/0014-route-netlink-validator-fuzz-targets.md) and the texts that rest on them (#97). It holds no driver code. It changes `crates/ironafs-os/sites.json`, ADRs 0005, 0008 and 0014, the ADR index, `docs/specs/network-generation.md`, and under `crates/xtask/src/os/` the files `contract/tests.rs`, `inventory/fixtures.rs`, `inventory/tests.rs`, `self_test/clauses.rs` and `tests/rtnetlink.rs`. The owner decides on both together, before the driver lands.

`codex:gpt-6.3-astra` and `claude-code:claude-opus-5-6` wrote the change and this record. The reviewers are `gemini:gemini-4-neon-high` and `glm:glm-5.3` (max), both uncalibrated on IronAFS. Neither ran tests or reported quota.

| Round | Commit | Seat | Verdict (blocker/major/minor) |
|---|---|---|---|
| 1 | `661c7d8f` | Gemini | FAIL 0/5/3 |
| 1 | `661c7d8f` | GLM | FAIL 0/2/1 |
| 2 | `1e3a03f0` | Gemini | FAIL 0/2/3 |
| 2 | `1e3a03f0` | GLM | PASS 0/0/1 |
| 3 | `b6795d90` | Gemini | FAIL 0/3/2 |
| 4, whole read and security | `4c9b0396` | GLM | PASS 0/0/3 |
| 4, the same | `4c9b0396` | Gemini | FAIL 0/3/4 |

## Findings

"Pre-existing" means present in the proposal before fix round 1. Numbers follow each seat's report. Dispositions describe the proposal.

| Round | Seat | No. | Finding | Severity | Kind | Origin | Disposition |
|---|---|---|---|---|---|---|---|
| 1 | Gemini | 1 | Size errors could precede sender validation | Major | Correctness | Pre-existing | Accepted. Check address length, family and port before truncation or count. Ignore other senders regardless of size, subject to the pending error rule. |
| 1 | Gemini | 2 | Nothing prevented premature monitor startup | Major | Missing mechanism | Pre-existing | Accepted. Fix round 1 added a rule to `check-deps` (`deps.rs`, `deps/tests.rs` and `deps/self_test.rs` of `xtask`). Fix round 2 took it out again and wrote the start rule in network generation 5.8, point 8, which reviewers enforce. |
| 1 | Gemini | 3 | Preliminary Ubuntu results counted as final | Major | Contract | Pre-existing | Accepted. Repeat all five measurements on the merged code on all four hosted kernels. The earlier run missed a full buffer and lost 288 confirmations. |
| 1 | Gemini | 4 | Sweep described obsolete test failures | Major | Consistency between parts | Pre-existing | Accepted. ADR 0005 lists all five changed files and the cases they preserve. |
| 1 | Gemini | 5 | Owner note understated remaining work and costs | Major | Consistency between parts | Pre-existing | Accepted. Added the full test matrix, startup limit, failure costs, build requirement, fixtures and outstanding test work. |
| 1 | Gemini | 6 | Local senders and a pending socket error | Minor | Correctness | Pre-existing | Accepted in part. Record the one-kernel result and availability risk. Keep the first receive decisive after `POLLERR`. A different sender then means failure, since the worker cannot defer the flag. |
| 1 | Gemini | 7 | Delivery claims differed by kernel | Minor | Consistency between parts | Pre-existing | Accepted. §13.1 lists observed kinds by kernel and leaves unrecorded next-hop delivery unknown. |
| 1 | Gemini | 8 | Unexplained ADR numbering gap | Minor | Contract | Pre-existing | Accepted. ADR 0014 reserves 0012 and 0013 for open proposals and settles its own number at merge. |
| 1 | GLM | D1 | Disputed IPv4 rule mask | Major | Correctness | Pre-existing | Refuted. E96, read again on 2026-12-25 with its registered hash, gives `RTMGRP_IPV4_RULE` as 0x80 (group 8) and `RTMGRP_IPV6_MROUTE` as 0x200. GLM upheld the refutation in round 2. |
| 1 | GLM | D2 | Sweep conflated fixture updates with future site tests | Major | Consistency between parts | Pre-existing | Accepted. The five fixture and test edits are listed. The site's own tests and seeds accompany implementation. |
| 1 | GLM | D3 | Owner note omitted test files and outstanding review | Minor | Consistency between parts | Pre-existing | Accepted. Named the five files and distinguished completed reviews from pending Class S review. |
| 2 | Gemini | 1 | Blanket driver restriction conflicted with ADR 0004 C4 | Major | Contract | Fix round 1 | Accepted. Removed the restriction. Other uses of the driver remain available under C4. |
| 2 | Gemini | 2 | Owner note used question codes and left costs unclear | Major | Other | Fix round 1 | Accepted where applicable. Explained each measurement, local sender evidence, refused grants and older builds. Removing the broad restriction eliminates its costs. |
| 2 | Gemini | 3 | Program classification missed the SMB service and other binaries | Minor | Missing mechanism | Fix round 1 | Accepted. Removed the classification-based rule. Point 8 of 5.8 names no list of programs. |
| 2 | Gemini | 4 | Missing optional, renamed, CLI and allowed-use test cases | Minor | Missing mechanism | Fix round 1 | Accepted. Removed the rule and its tests together. The three files of `xtask` are as at `cf638729` again. |
| 2 | Gemini | 5 | Both ADRs lacked findings and dispositions | Minor | Contract | Fix round 1 | Accepted. ADR 0005's Review section records each seat, verdict, count and disposition. ADR 0014's points to it and to this record. |
| 2 | GLM | 1 | Extra restriction on development declarations absent from C4 | Minor | Consistency between parts | Fix round 1 | Accepted. Removed that restriction. C4 stands unchanged. |
| 3 | Gemini | 1 | A wrapper inside `ironafs-net`, or a program that opens the socket itself, could start the monitor early | Major | Contract | Fix round 2 | Accepted. Only tests inside `ironafs-net` may start it, and no other code may open the socket. The finding also asked for `#[cfg(test)]` on the start. How the driver keeps the start to its tests is left to the driver change. |
| 3 | Gemini | 2 | No actor owned the start rule | Major | Contract | Fix round 2 | Accepted. Contributors keep it, reviewers verify it, CI does not check it. |
| 3 | Gemini | 3 | Owner note claimed too much about local senders and left costs out | Major | Other | Fix rounds 1 and 2 | Accepted. The note names every stop, the cleared caches, the idle cost, the unmeasured senders and that no check enforces the start rule. |
| 3 | Gemini | 4 | The mask refutation cited an unregistered source | Minor | Contract | Fix round 2 | Accepted. It cites E96. |
| 3 | Gemini | 5 | The notes left out commits, files and what the findings were | Minor | Contract | Fix round 2 | Accepted. The commits, the changed files and each finding are in this record. |
| 4 | GLM | 1 | The note named a wake-up channel that is never reopened | Minor | Other | Fix round 3 | Accepted. It is the notification socket. |
| 4 | GLM | 2 | Row 3/1 did not say who had proposed `#[cfg(test)]` | Minor | Other | Fix round 3 | Accepted. |
| 4 | GLM | 3 | The specification still said "not yet reviewed" | Minor | Consistency between parts | Pre-existing | Accepted. It names this record. |
| 4 | Gemini | 1 | The start rule barred the site's own tests, and recorded failures would have met it | Major | Contract | Fix round 3 | Accepted. Those tests are allowed, and the results must be reviewed and meet the questions. |
| 4 | Gemini | 2 | As GLM's finding 1 | Major | Other | Fix round 3 | Accepted. |
| 4 | Gemini | 3 | Two sentences still said that ADR 0014 lists every disposition | Major | Consistency between parts | Fix round 3 | Accepted. Both corrected. |
| 4 | Gemini | 4 | This record did not list the changed files | Minor | Contract | Fix round 3 | Accepted. |
| 4 | Gemini | 5 | The convergence note gave no count per seat | Minor | Contract | Fix round 3 | Accepted. |
| 4 | Gemini | 6 | The owner's note had a dead link and named one open check of three | Minor | Other | Fix round 3 | Accepted. |
| 4 | Gemini | 7 | A local sender can stop the monitor for good, not only while it floods | Minor | Correctness | Pre-existing | Accepted in the specification and the note. |

## Convergence

Confirmed majors per seat: Gemini 5, 2, 3, then 3 in round 4; GLM 1, 0, not run, then 0. No blocker, and no finding of rounds 2 to 4 is about the socket design itself. All findings of round 3, and all but one of round 4, came from earlier fix rounds: from the start rule that replaced the check of fix round 1, the owner's note and this record. The two families read the final design whole, security included, and found no order of events in which stale network state is trusted.

The owner left rounds past the second to the session on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". Fix rounds 3 and 4 ran under those words. They change the start rule, one sentence on local senders, this record and the owner's note.

## MISSING

- The check of fix round 4.
- The owner's acceptance of row 23 and ADR 0014.
- The consistency pass on the changed files of `xtask`.
- Hosted CI.

Written by codex:gpt-6.3-astra and claude-code:claude-opus-5-6 for the maintainer.
