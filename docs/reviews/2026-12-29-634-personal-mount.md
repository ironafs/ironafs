<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The personal, read-only mount: ADR 0020 (#634)

Class S, text only. It adds [ADR 0020](../adr/0020-personal-read-only-mount.md) with its sweep notes, and amends [ADR 0005](../adr/0005-ironafs-os.md), sheets 14 and 15 (Working). No Rust definition changes, so the consistency pass needs no verdict. Written by `codex:gpt-6.2-sol`; the launch design after round 1 was decided by the maintainer's session, `claude-code:claude-opus-5-6`.

- **First family, with the security review.** `gemini:gemini-4-neon-high` (high), a new session each round. Its family wrote none of this text. Uncalibrated on IronAFS for a strongest-tier ADR review. Quota headroom was not reported.
- **Second family (criterion 1 of the issue):** @@SECOND@@
- Last whole-change read (base, head, tree, verdict): @@WHOLE@@

## Rounds

Counts are blockers/majors/minors. Base `569afcbd0d132c064dcfb22602f4a2528f19b86e`.

| Round and head | Gemini 4 Neon |
|---|---|
| 1 · `6c743208d4659609bc733b5d9bc0c1dd4b0b748d` | FAIL 1/8/1, SECURITY FAIL |
| 2 · fix 1, `f7f98ae2e5bbf11a24ad4c1fc5d24ad0171e8050` | FAIL 0/4/2, SECURITY FAIL |
| 3 · fix 2, `7a2044ee74a75c879d60913971c34144ec458642` | FAIL 0/2/1, SECURITY FAIL |
| 4 · fix 3, `2c00780dd22188d92554f9725385115864579752` | PASS 0/0/1, SECURITY PASS |
| After 4 · busy-lock fix, `50fc5c6e0de81017935b11c2be6d6fbce01a5139` | No separate review |
| 5 · stop alignment, `4f49eb57ce2a879c991c2633479343c2fa9fc4fb` | FAIL 0/5/1, SECURITY FAIL |
| 6 · fix after 5, `2315e168f405eaa41aa39a701459c6cbed1da576` | FAIL 0/3/1, SECURITY FAIL |
| 7 · fix after 6, `ba12d4b35710e42e222d4f35c9c7c04478b3f09c` | PASS 0/0/3, SECURITY PASS |

**Convergence.** Blockers and majors fell 9, 4, 2, 0 before the stop alignment reopened launcher questions. After three rounds of mechanism findings, the controller redesigned decision 4. It states launch policy and moves the mechanics to a launcher specification that must be accepted before code, even for disposable runs. Round 7 found three wording omissions and passed security.
**Fix rounds past the second.** The maintainer's session relied on what the owner wrote on 2026-12-24, “if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else”. This standing permission names no change and was not given for this one alone.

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
| 5 · unbounded control drain | correctness | The stop specification under #647 bounds each drain and tests a worker that keeps writing. |
| 5 · row 31 missing at the reviewed base | other | Kept the reference for the join with #644. The UDP row does not approve the model wait. |
| 6 · worker's original device and control descriptors survive dropping clones | contract | Only the parent starts a worker. The worker starts nothing and reserves stdout for control. Closure is proved at exit. |
| 6 · a second user could hold a shared lock | correctness | Only the launcher may acquire the lock; test refusal of another uid’s shared lock. |
| 6 · inherited ignored signals could defeat stop or reap | correctness | Treat inherited dispositions as untrusted. The launcher specification covers ignored stops, auto-reap and safe child signalling. |
| 6 · inherited memory and stack limits could defeat cleanup | contract | The inherited-state rule covers limits and the specification calls for memory and stack fault cases. |
| 7 · worker file type and root ownership fell out of the checklist | contract | Restored a regular executable and root ownership of every path component, including the file. |
| 7 · host mount authority and target dot components fell out of the checklist | contract | Require host mount authority and reject dot components, with a planted case for each. |
| 7 · personal and lab stop wording in the companion page | consistency between parts | Follow up in #647 on child ends and the scope of the lab and model wording. |

Written by claude-code:claude-opus-5-6 for the maintainer.
