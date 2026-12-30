<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The personal, read-only mount: ADR 0020 (#634)

Class S, text only. This adds [ADR 0020](../adr/0020-personal-read-only-mount.md)
and amends [ADR 0005](../adr/0005-ironafs-os.md), sheets 14 and 15 (Working).
The consistency pass needs no verdict because Rust definitions are unchanged.
The maintainer’s session, `claude-code:claude-opus-5-6`, decided the launch
design after round 1.

- **First family, with the security review.** `gemini:gemini-4-neon-high` (high), a new session each round. Its family wrote none of this text. Uncalibrated on IronAFS for a strongest-tier ADR review. Quota headroom was not reported.
- **Second family.** `glm:glm-5.3` (max), uncalibrated on IronAFS.
  PASS 0/0/2, SECURITY PASS at `6c536fe2b95b1c8fbd02209776fcaa311f77ba02`.
- **Join with main.** Joined with `0f8c46e13f2e5625153de1d355d557954519eec9` and aligned with #41, #240, #498, #555, #632 and #633 at `bc9eb32d8cc16edebe0d9f267feca528772f7f54`.
- **Whole-change read of the join.** New sessions, base `0f8c46e1`, head `bc9eb32d`, tree `f94837eb35df61323088395928364f47f5627880`. Gemini 4 Neon: FAIL 0/2/1, SECURITY FAIL. GLM 5.3 (max): PASS 0/0/0, SECURITY PASS.
- **Check of the repair.** `098609a0c48b9d7f625338184fb152ee3957fc7f`, tree `ebd942a78c6720315e6e9f0f1b6424d52312f401`, both on `bc9eb32d..098609a0`. Gemini 4 Neon: PASS 0/0/0, SECURITY PASS. GLM 5.3 (max): PASS 0/0/0, SECURITY PASS, in the session of its whole-change read.
- **Check of the acceptance marks and this record.** `098609a0..94c8d2ea`. Gemini 4 Neon: PASS 0/0/2, SECURITY PASS. Both minors were in this record (the origin of a round 8 finding, and the list of changes in the join) and are corrected.
- **Basis for carrying the whole read forward.** The repair is three findings in three files, each checked by both families. After it this record changed, and the acceptance marks: "proposed" became "accepted" or "amended" where the ADR and the pages it amends name this decision, and one review note in the ADR says what this record holds.

## Rounds

Sections refer to [ADR 0020](../adr/0020-personal-read-only-mount.md).

Counts are blockers/majors/minors. Base `569afcbd0d132c064dcfb22602f4a2528f19b86e`.

| Round and sections | Gemini 4 Neon |
|---|---|
| 1 · Decision, Consequences and Acceptance evidence | FAIL 1/8/1, SECURITY FAIL |
| 2 · fix 1, decisions 2 and 4 and Acceptance evidence | FAIL 0/4/2, SECURITY FAIL |
| 3 · fix 2, decision 4 | FAIL 0/2/1, SECURITY FAIL |
| 4 · fix 3, decision 4 | PASS 0/0/1, SECURITY PASS |
| After 4 · busy-lock fix, decision 4 | No separate review |
| 5 · decision 4 and draft first mount §5.4a under #647 | FAIL 0/5/1, SECURITY FAIL |
| 6 · fix after 5, decision 4 and launcher specification | FAIL 0/3/1, SECURITY FAIL |
| 7 · fix after 6, launcher specification and draft first mount §5.4a under #647 | PASS 0/0/3, SECURITY PASS |
| 8 · joined text, whole change | FAIL 0/2/1, SECURITY FAIL |
| 9 · fix after 8 | PASS 0/0/0, SECURITY PASS |

**Convergence.** Blockers and majors fell 9, 4, 2, 0 before the stop alignment reopened launcher questions. After three rounds of mechanism findings, the controller redesigned decision 4. It states launch policy and moves the mechanics to a launcher specification that must be accepted before code, even for disposable runs. Round 7 found three wording omissions and passed security. Round 8 found one flaw in the caller scope and ID range that dated from fix round 1, and two places where the joined text had not followed main; round 9 found none.
**Fix rounds past the second.** The maintainer's session relied on what the owner wrote on 2026-12-24, “if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else”. This standing permission names no change. Workflow §3, step 7 requires permission for this change alone. Owner ratification of the departure is owed.

## Findings

Round 1's findings are pre-existing. Later ones were introduced by the fix before, unless marked carried.

| Round and finding | Kind | Disposition |
|---|---|---|
| 1 · two `sudo` calls left nobody to unmount, and the device was mounted before the settings were read | missing mechanism | One `sudo` call and one small parent that mounts, waits, reaps and unmounts. The worker validates the settings as the user first. |
| 1 · a private mount namespace hid a policy that appears on the host; no bound for noticing it | correctness | The host's namespace, checks at every boundary and at least once a second, with the window stated as a residual. |
| 1 · mount bound to a descriptor, provenance of standard input, unclear uid | correctness | Root-owned path for each uid, a lock, mountinfo read-back, sudo's own ids. The provenance claim is gone. |
| 1 · no-execute and kernel read-only flags broke an existing test | contract | Removed. The driver refuses writes. |
| 1 · prices in decisions 10, 16 to 18 and 21 understated | contract | Restated for each adversary, with silent return to unmanaged, stop and kill by the same uid, mappings and audit. |
| 1 and 2 · decisions that only work together | consistency between parts | A table says what stays closed if one is refused. |
| 1 and 2 · operating-system calls without an approved site | consistency between parts | A table names each, its route and the change that must bring it. |
| 1 · gates and tests missing or impossible | contract | Added real network, fixture loss, dump protection and refusal cases. Q2 runs as the one permitted uid. |
| 1 · amendments touched the shared daemon and the lab mount; incomplete sweep | consistency between parts | Restored, limited to this build, and the sweep recorded by rule and actor. |
| 1 · form of the ADR | other | Date, labels, evidence, alternatives and consequences. |
| 2 · parent death, busy unmount, timeouts and terminal signals | missing mechanism | Stop octet, end of file, kill before reap, no lazy detach. An administrator clears a mount that is left, stated as a price. |
| 2 · which descriptors the worker gets; thread check | contract | Standard input, output and error only, checked at entry. The control channel is standard output, which differs from the repair proposed and was accepted in round 3. |
| 2 · policy not checked before callback replies and control packets, nor links in the path | correctness | Checked before every packet, each path component walked. A finding ends the run. |
| 2 · ordinary runs keep no durable audit record | contract | Said in decision 17. |
| 2 · lab option in sheet 15; commit named in the context | consistency between parts; other | Corrected. |
| 3 · signals without a handler, and their order (ADR 0005, point 1.2) | contract | Masked before anything is opened. The parent waits without a handler. |
| 3 · failures before, during and after the mount not told apart; the worker's own end | missing mechanism | One table for every failure and end. |
| 3 · worker's entry order | correctness | Dump control, exact descriptors, one thread, then the drop. |
| 4 · "refuse a busy lock" lost in fix 3 | consistency between parts | Restored. |
| 5 · host namespace and disposable detach authority did not agree | consistency between parts | Decision 2 holds. The fixture controls the disposable host's own namespace; Q9 gates ordinary hosts. |
| 5 · worker executable was unspecified | contract | Fixed absolute worker path and empty worker environment. |
| 5 · busy-lock refusal and competing-start test lost again | carried; consistency between parts | Restored immediate refusal and a blocking-lock plant. |
| 5 · terminal signals could stop or kill the parent | correctness | Specify the safe mask and qualify delivery through sudo and the terminal. |
| 5 · unbounded control drain | correctness | Pending #647 text in first mount §5.4a bounds each drain and tests continuous worker output. It lands later. |
| 5 · row 31 missing at the reviewed base | other | The join includes the accepted #632 row and sheet 31. The model wait still needs its own approved route. |
| 6 · worker's original device and control descriptors survive dropping clones | contract | Only the parent starts a worker. The worker starts nothing and reserves stdout for control. Closure is proved at exit. |
| 6 · a second user could hold a shared lock | correctness | The launcher alone holds the lock. The joined text requires proof against shared and exclusive locks by another uid. |
| 6 · inherited ignored signals could defeat stop or reap | correctness | Treat inherited dispositions as untrusted. The launcher specification covers ignored stops, auto-reap and safe child signalling. |
| 6 · inherited memory and stack limits could defeat cleanup | contract | The inherited-state rule covers limits and the specification calls for memory and stack fault cases. |
| 7 · worker file type and root ownership fell out of the checklist | contract | Restored a regular executable and root ownership of every path component, including the file. |
| 7 · host mount authority and target dot components fell out of the checklist | contract | Require host mount authority and reject dot components, with a planted case for each. |
| 7 · personal and lab stop wording in the companion page | consistency between parts | Child ends and the lab and model wording belong to the pending #647 text, which lands later. |
| 8 · sheets 25 and 26 used by the personal worker, though ADR 0004 C5 point 5 and ADR 0005 admit only the A6 supervisor and launcher; the ID check allowed 4294967295 | introduced by fix round 1; consistency between parts | Decision 4 says the worker may use them only after an accepted amendment names it and both rows are implemented. The ID range is sheet 25's. |
| 8 · the Q2 gate lacked the measurements #555 added | introduced by the join; contract | The gate row asks for the buffered control, also after server exit, direct opens with zero lifetimes, and the fresh open and read after an abort. |
| 8 · inspection pin older than the joined main | introduced by the join; other | The pin is `0f8c46e1`. |
| GLM · another uid’s lock could deny launch | minor, correctness | Decision 4 forbids both shared and exclusive locks by another local uid. The launcher evidence tests both and immediate refusal on a busy lock. |
| GLM · fix rounds relied on standing permission | minor, other | Recorded as a departure from workflow §3, step 7. Owner ratification is owed. |

Written by claude-code:claude-opus-5-6 and codex:gpt-6.2-sol for the maintainer.
