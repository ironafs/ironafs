<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Measure a FUSE reply write at an abort (#554)

Class S: a rule for logout will rest on the result. Refs [#554](https://github.com/ironafs/ironafs/issues/554). This change adds measurements, their program and the observed cases. It makes no rule and changes no client code. The issue is closed by hand after the merge, with the answers to its questions.

- Base: `main` at `569afcbd0d132c064dcfb22602f4a2528f19b86e`
- Reviewed commit: `4818b74edb6545a8ae74c1b705ad97d095fb118a`. Four minor findings of round 8 were repaired after it; see "After the last read"
- `claude-code:claude-opus-5-6` wrote the program, its tests, the evidence, the specification text and this page, and ran the emulated measurements. The controller, the same model in another session, started the hosted runs. An earlier program by `codex:gpt-6.2-sol` was discarded after round 1; nothing of it remains. So neither reviewer wrote any of this change.
- The evidence is [evidence/554](evidence/554/README.md): the hosted workflow run [52498741063](https://github.com/ironafs/ironafs/actions/runs/52498741063) at `aa90fc8a3d74aab6b92b6dabef6da249a41ae645`, and the emulated runs beside it. Two earlier hosted runs, [52491345018](https://github.com/ironafs/ironafs/actions/runs/52491345018) and [52495300969](https://github.com/ironafs/ironafs/actions/runs/52495300969), are superseded, because their probes had looser rules.

## Rounds

The counts are blocker, major and minor. The seat of rounds 1 to 4 is `gemini:gemini-4-neon-high`. Those rounds read the program and private reports, not the text of this change. `codex:gpt-6.2-sol` ran at effort xhigh in the codex CLI. No lane reported its quota headroom. Both reviewers are uncalibrated on IronAFS for fix verifications and security reviews.

| Round | What | Verdict |
|---|---|---|
| 1 | the first program | FAIL 3/4/2; discarded |
| 2 | the new program and its first results | FAIL 0/3/4 |
| 3 | repairs, and pages cached before the abort | PASS 0/0/4 |
| 4 | the kernels of Ubuntu, emulated | PASS 0/0/4 |
| 5 | this change at `1763f1f6a1e14720e8e58d38e15d073ec0a369b3`, with a first hosted run | `codex:gpt-6.2-sol` FAIL 0/3/4, SECURITY FAIL; `gemini:gemini-4-neon-high` FAIL 0/3/3 |
| 6 | the repairs at `7eeacee53d75dea575856f8c4132618ad1a18427`, with a second hosted run | `codex:gpt-6.2-sol` FAIL 0/2/2, SECURITY PASS; `gemini:gemini-4-neon-high` PASS 0/0/3, SECURITY PASS |
| 7 | the last repairs at `4e868235efb13d8a993260db632beda54aa32f97`, with a third hosted run | `codex:gpt-6.2-sol` FAIL 0/1/3, SECURITY PASS; `gemini:gemini-4-neon-high`, the whole change, PASS 0/0/4; its kept result has no line on security |
| 8 | the repairs of round 7 at `4818b74edb6545a8ae74c1b705ad97d095fb118a` | `codex:gpt-6.2-sol`, the repairs, PASS 0/0/1, SECURITY PASS; `gemini:gemini-4-neon-high`, the whole change, PASS 0/0/3, SECURITY PASS |

**Rounds 2 to 4 were marked INCONCLUSIVE by the review tool, and count here.** The tool gives each brief a random code and wants it back in two places: a line in the list of uncertain points, and a field for the check code. In these rounds the line was there, but the field held another code, which the brief itself had asked for. That is the whole of the tool's reason, "missing original brief readback". The kept output of each round shows a finished run, a verdict, findings with place, defect and consequence, the brief's last line repeated, and the calls that read the program and the result files. The two codes in one brief were a fault of the brief, not of the review. The tool's status was not changed.

**Convergence.** Rounds 1 to 4 had 3 blockers and 4 majors, then 3 majors, then none twice. Round 5 was the first to read the text and had a second reviewer: 3 majors from each, then 2, 1 and none. No finding changed a measured result.

**Fix rounds and permission.** Round 1 ended in a new program, which starts a new count. Seven fix rounds followed, the last without a new read. [Workflow §3, step 7](../workflow.md#3-how-a-change-runs) asks for the owner's permission for each change alone past two. The maintainer's session relied on what the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". This is a standing permission. It names no change and was not given for this one. The note on convergence above was written at the end, not before the later fix rounds.

**The whole-change read** is the one of round 8, in a fresh session: base `569afcbd0d132c064dcfb22602f4a2528f19b86e`, head `4818b74edb6545a8ae74c1b705ad97d095fb118a`, tree `9f5f27ac395bb04b355f583bb824dad2118c38c1`. Read: the issue, the closing comment, all files of the four hosted artifacts, all six files of `evidence/554`, `README.md`, `first-read-only-mount.md`, `fuse-codec.md`, `vfs-contract.md` and `seams-and-scheduling.md` of `docs/specs/`, both architecture parts of ADR 0004, and ADR 0007. The reviewer ran the 58 tests, made the hosted table again byte for byte, and checked digests, counts, times and the comparison of the tables. It did not have the complete files of the emulated runs, so it checked `rounds.tsv` only against itself and the page.

`origin:` pre-existing in the work reviewed.

| Round | Finding | `kind:` | Repair |
|---|---|---|---|
| 1 | The program could not hold a write in flight, could count a round as reached that was not, and changed a shipped crate (three blockers, four majors, two minors) | correctness, contract | replaced by a program that holds the write with a page of a second mount |
| 2 | Debian 13 was counted as a Tier 1 venue (major) | contract | named an extra; the four venues measured |
| 2 | After its time limit the program left processes and mounts behind (major) | correctness | the whole process group is ended; tests |
| 2 | A round counted as reached although a call had failed or had not ended (major) | correctness | the verdict checks each call; kept results judged again, none changed |
| 2 | Exit 0 after a failed run; an end of the device read too early; two limits not stated; no system facts in the results (minors) | correctness, missing mechanism | repaired; one limit replaced by the `cached` scenario |
| 3 | A test's cleanup; no handler for SIGTERM; the order of the device's end and the later read; two sentences too wide (minors) | correctness, contract | repaired, with tests |
| 4 | A hung touch of the mapping still counted as reached; the kind of mapping not named; results of single builds written as rules for versions; stale counts (minors) | correctness, contract | repaired, with tests; kept results judged again, none changed |
| 5 | The program could count a round with an abort as reached although the abort call had not succeeded in full, no sample showed the held write after the abort had returned, the connection had not ended, or the waiting read had ended after the release (major) | correctness | each is now a condition, with a test that fails under the old rules; all kept results judged again, no verdict in the tables changed |
| 5 | The control could count as reached without the reply being delivered, and later replies had the same bytes (major) | correctness | the write's length, H's READ and the marker are conditions; later replies have other bytes |
| 5 | The contract still called the wait for a write bounded, and did not say in Q11 that cached pages stay readable (major) | contract | 5.8, point 9; 5.9, point 4; Q11 |
| 5 | The codec's Q11 asked for FM1 to FM20 only on the kernels still to be measured (major) | contract | all of FM1 to FM26, on each row's own kernel |
| 5 | The compared cells were not defined, and their number could not be repeated (major) | correctness | ten named columns, 1,140 cells for each pair |
| 5 | Weak conditions for the unknown id, D and the mapping; the tables lacked the reader's end and whether H was asked (minors) | missing mechanism | conditions and two columns added |
| 5 | Conclusions wider than the cases; a documentation passage not registered; stale pointers; rows called rounds (minors) | contract | repaired; row E72 lists the passage |
| 6 | A round of A could count after only milliseconds of watching, and a sample's time was taken only after it was read (major) | correctness | the time runs from the abort's received end; each sample has the time before and after its reading; A has a minimum of 0.29 s; tests |
| 6 | The codec's Q11 asked for every case on every row, also for STATX on a kernel of 7.23, and shut out the guest that ADR 0004 names (major) | contract | each case that applies, at the venue of the row; else "does not apply" with the reason |
| 6 | The reduction paired a reader's line with the last line of A, whatever its round, and took 0.0 for "not asked" (minors) | correctness | paired by the whole key, and a missing or second partner is refused; tests |
| 6 | D did not check when its first read ended, and the unknown id did not check the holder; the page did not name A's condition on the waiting read, and promised one reason for a write that an abort ends (minors) | missing mechanism, contract | conditions, tests and text added |
| 6 | The author's own look at the rules: a sample or H's READ after the abort began could count as before it; the order of the later read, the mapping's touch, the cached read and the device's end was not checked; H's failed answer and a process that ended early or could not be ended were not looked at | correctness | conditions, each with a test. Lines of the earlier probes are `older`, not `reached` |
| 7 | The summaries gave the emulated kernels the 0.3 s and 3 s that only the hosted runs show (major) | contract | the times are given to the hosted kernels; for the emulated ones the time that is certain, 0.17 s and 1.52 s |
| 7 | The reduction failed on a round whose abort did not end; a line of this probe without the times before its samples, or without the mapping, could be judged by the rules for older files; one older sample was taken to prove a time (minors) | correctness | repaired, with tests |
| 7 | The order of the later read and the mapping's touch, and the request for attributes valid for 0 s, were not conditions (minor) | missing mechanism | conditions, with tests |
| 7 | "Does not apply" could excuse a missed test; the codec's list of uses and the closing comment were incomplete (minors) | contract | repaired |
| 8 | In B, C and D the later read's start was not compared with the end of the write (minor) | missing mechanism | a condition, with tests |
| 8 | The `cached` scenarios did not check the first read's bytes or that it ended before the second, and a second read that never ended would have stopped the program (minor) | missing mechanism | conditions, with tests |
| 8 | The list of what was not measured named only one of the two `cached` scenarios as never run without a mapping (minor) | contract | both are named |
| 8 | "After the page came" says more than the log, which has the time when H was told to answer (minor) | contract | the texts say that |

After the third hosted run only the judging and the reduction changed, not what the program collects, so there was no new run.

**After the last read.** The four repairs of round 8 were not read again by a reviewer. Their evidence: with the final program, SHA-256 `cc4402b091`…, the kept files of the hosted run were judged again. All 456 rows are `reached`, and both tables are byte for byte the same. The three tests extended for these repairs fail with the program of `4818b74e`.

## Checks

- Every number of the evidence page was compared with the raw files by two scripts: 15,780 comparisons for the emulated runs, 7,079 for the hosted ones, none wrong. Planted errors made them fail.
- Hosted and emulated tables were compared cell by cell: [evidence/554](evidence/554/README.md), "Results".
- `test_probe.py`: 58 pass. `reuse lint`, `cargo xtask check-length`: exit 0.
- `cargo xtask check` on the final commit: in the pull request.

## Consistency pass

The change has no Rust definition. The report's five `manual` rows are the Python files and the two tables.
