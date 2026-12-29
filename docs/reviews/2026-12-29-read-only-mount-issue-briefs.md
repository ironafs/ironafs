<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief reviews for #631, #632, #633 and #634

This record covers four Class S issue briefs for a read-only mount, reviewed together on 2026-12-29 before filing ([workflow §3, step 3](../workflow.md#3-how-a-change-runs)). Brief 1 (#631) decides which strangers' packets may make a read fail. Brief 2 (#632) is one wait for the FUSE device, the socket and a stop signal. Brief 3 (#633) is one account in bytes for the client's memory. Brief 4 (#634) decides the rules of a personal, read-only mount: an ADR, no program.

`claude-code:claude-opus-5-6` drafted all four, made the fixes and drafted this record from the reviewers' answers. The controller, also `claude-code:claude-opus-5-6`, made the wording changes in brief 4 after round 5 and the last edits of all four after round 8. Both reviewing families are non-authors.

**INSPECTED.** The answers of all sixteen runs, their briefs, the run headers and the list of dispositions. **EXECUTED.** On 2026-12-29, on the maintainer's machine, `shasum -a 256` on the final drafts gave the prefixes in the last row of each table. The prefixes of earlier revisions come from the reviewers' own output, from the reviewed copies, or from text rebuilt out of the retained diff or run output that gave the same hash. After filing, the four issue bodies were read back and match the final drafts. **NOT INSPECTED.** Pickup and later code reviews: there are none yet.

## Seats

All runs checked the drafts against `main` at `4bdea95fcf4323fc4d061e75401d7fce0554122a`, with read access to the repository.

| Seat | Served model and effort | Route |
|---|---|---|
| GPT, full read, then the fixes; round 6 a fresh full read of all four | `codex:gpt-6.2-sol`; **high** in rounds 1 to 4, **xhigh** in rounds 5 to 9 | codex CLI, read-only sandbox; one session resumed through round 5, a new one for round 6, resumed for rounds 7 to 9 |
| Gemini, second pass on the same revision, then the fixes | `gemini:gemini-4-neon-high` | Antigravity CLI, reading a clean clone, a new conversation for each round; a full read of all four in round 7, none in rounds 6 and 9 |

[Workflow §2](../workflow.md#2-roles-and-lanes) pins the GPT seat for a Class S design review before code at xhigh. The run headers of rounds 1 to 4 say high, below that pin.

**What the earlier passes were worth.** Ten runs came before round 6: four of GPT at high, one of GPT at xhigh in the same resumed session, and five of Gemini at high. None had found the 12 majors that a new GPT session at xhigh then found in one full read, on texts that both seats had passed (brief 4 but for the wording changed after round 5). All 12 held at their sources. Passes like those ten are not enough evidence that a brief is ready. This record cannot tell the effect of the effort from that of the fresh session. Gemini's full read in round 7 passed all four briefs while GPT found four more majors.

Every verdict here is uncalibrated on IronAFS: no calibration covers issue briefs. Quota headroom was not recorded. One run answers for all briefs in its round and counts once for each brief.

## Verdicts

Counts are blockers/majors/minors, as the seats graded them. A finding that names several briefs is counted in each: a GPT minor of round 1 (briefs 3 and 4) and of round 6 (all), and the opening line in round 8 (all, both seats). Rounds 8 and 9 read only what had changed. Not in the counts: two ungraded wording remarks of GPT on brief 4, in rounds 2 and 4, both taken, and its objection in round 7 to a refusal.

| Round | Brief 1 | GPT | Gemini | Brief 4 | GPT | Gemini |
|---|---|---|---|---|---|---|
| 1 | `21cd4e682f55` | FAIL 1/2/1 | FAIL 0/2/1 | `86555577399b` | FAIL 3/1/1 | FAIL 1/3/0 |
| 2 | `87cdd2aea621` | FAIL 0/1/1 | PASS 0/0/0 | `ca9d87d0769b` | FAIL 1/3/0 | FAIL 0/2/2 |
| 3 | `1bffc637f996` | PASS 0/0/1 | PASS 0/0/0 | `3ecd27233d8e` | FAIL 1/2/0 | FAIL 0/2/3 |
| 4 | `cb1843957dd4` | PASS 0/0/1 | PASS 0/0/0 | `0a06faf79dd5`, redesigned | FAIL 0/3/1 | FAIL 0/2/3 |
| 5 | `96b8e67611d4` | PASS 0/0/0 | PASS 0/0/0 | `8b9076d36a65` | PASS 0/0/3 | PASS 0/0/2 |
| 6 | `96b8e67611d4` | FAIL 0/3/1 | no run | `46a9812a703d` | FAIL 0/4/1 | no run |
| 7 | `f0741cbca0f5` | FAIL 0/1/1 | PASS 0/0/0 | `bf8fd99ac71b` | FAIL 0/2/1 | PASS 0/0/2 |
| 8 | `72ab9f9863c7` | FAIL 0/1/1 | PASS 0/0/1 | `ea8dd15f36b8` | FAIL 0/1/1 | PASS 0/0/1 |
| 9, final | `dd12828bdb19` | PASS 0/0/0 | no run | `a3e0573fcb09` | PASS 0/0/0 | no run |

| Round | Brief 2 | GPT | Gemini | Brief 3 | GPT | Gemini |
|---|---|---|---|---|---|---|
| 1 | `ed0427a81080` | FAIL 0/2/1 | FAIL 0/4/0 | `e3fd9faa3da6` | FAIL 0/3/1 | FAIL 0/3/0 |
| 2 | `0cbfe065e54c` | PASS 0/0/1 | PASS 0/0/0 | `6a9a0be0fc1a` | PASS 0/0/1 | PASS 0/0/0 |
| 3 | `d10a65937464` | PASS 0/0/0 | PASS 0/0/0 | `a07e7bca1bee` | PASS 0/0/0 | PASS 0/0/0 |
| 6 | `d10a65937464` | FAIL 0/2/2 | no run | `a07e7bca1bee` | FAIL 0/3/1 | no run |
| 7 | `6765f4bd7560` | FAIL 0/1/1 | PASS 0/0/1 | `7a25966136e0` | PASS 0/0/1 | PASS 0/0/0 |
| 8 | `1c9aaa953474` | PASS 0/0/2 | PASS 0/0/1 | `0602f4ad8cf8` | PASS 0/0/1 | PASS 0/0/1 |
| 9, final | `eaa5a42a8c8b` | PASS 0/0/0 | no run | `b5cacbef3d56` | PASS 0/0/0 | no run |

**Who saw the final lines.** GPT read every line changed after round 8, and passed all four. Gemini did not reread them: the opening paragraph of each brief, criterion 3 of brief 1, criterion 5 of brief 2, and the opening and first line of the gates in brief 4. It had passed the texts before them, with the opening line as its one open minor. All other lines are as both seats had read them by round 8.

## Findings of round 1, and fix round 1

All are `origin: pre-existing`. "Both" means that both seats found it. Fixed unless the line says otherwise. In this and later sections one entry for each brief holds its findings; "Also" starts the next one, with its own labels.

- **Brief 1** · `kind: correctness` · **Exceptions by index, address or route.** Both: these prove nothing, because an existing connection uses its own values. The brief now asks for proof over the complete packet, a near miss for each exception and a harmless control. **Also** · `kind: correctness` · **The rate.** Both: the table assumed two equal, independent tries, and address rules were called the only way further. The calculation is now an illustration, and named commands are asked for. **Also** · `kind: missing mechanism` · **Failure cases and ownership.** Gemini: jumbo packets, the disputed procedure 65540 and a full socket buffer were missing. GPT: ownership was unclear against #476, #541 and ADR 0015, row 3. Added.
- **Brief 2** · `kind: contract` · **Bounds of the wait.** Both: no finite idle limit, clocks, due times, interruption or refusal of zero and negative times. The design must now settle each. **Also** · `kind: contract` · **Files, checks and tier.** Both: the header mirror, the site inventory, checks and earlier ADR lines were missing, and the review tier of the first pull request was too low. Added. **Also** · `kind: missing mechanism` · **Evidence from the device.** Both: a withdrawn request, a closed stop pipe and sources ready together. Added.
- **Brief 3** · `kind: correctness` · **What is promised.** Both: a limit for the whole client, a "second limit" and a setting under #93 had no owner. The brief now covers the mechanism and names who charges what. **Also** · `kind: correctness` · **Tests that could pass wrongly.** Both: allocation before the charge, a map without a visible capacity, overflow and double release, and no progress at a full account. Criteria 3 to 6 were rewritten.
- **Brief 4** · `kind: correctness` · **"Outside the machine".** Both: it cannot be checked and does not confine the program. Replaced by exact address and port pairs. **Also** · `kind: missing mechanism` · **Suppliers.** Gemini: nobody supplied the root step for mounting or the driver. GPT: private mappings, session end and a bounded stop were open. Named as not filed, or as gates. **Also** · `kind: contract` · **Managed machines and missing ADR lines.** Both. The state directory, the boot record and the lines were added.
- **Briefs 3 and 4** · `kind: other` · GPT minor: bare "MISSING" and terse wording. Replaced.

**Refused, with the reason.** In round 2 each seat checked the refusals of its own findings and accepted them.
- **Brief 4**, GPT blocker, in part: check every earlier part of the settings file's path. The owner had accepted this price for the build, and the brief states it. GPT minor: drop the price and the "no release" words. They are what the owner is asked to accept.
- **Brief 2**, Gemini major, in part: remove the network-change descriptor. One wait that could not take it later would need a second row. Its source stays with #97.
- **Brief 3**, Gemini major, in part: name a limit of the operating system. The brief claims no enforced process limit.

## Findings of round 2, and fix round 2

Round 2 confirmed the earlier findings on briefs 2 and 3 as settled.

- **Brief 1** · `origin: pre-existing` · `kind: missing mechanism` · GPT major: nobody supplied the calls of `cat` and `readlink`. The author now records them or derives a safe upper bound.
- **Briefs 1 to 3** · `origin: introduced by fix round 1` · GPT minors, one each: loose wording on admission state and wire examples (`kind: correctness`); "at the same moment" is no testable condition (`kind: contract`); criterion 5 of brief 3 seemed to need the whole client (`kind: consistency between parts`). Corrected.
- **Brief 4** · `origin: introduced by fix round 1` · `kind: correctness` · GPT blocker, Gemini minor: only the demonstration was isolated, and the pairs were not called constants. Isolation was asked for at every launch. **Also** · `origin: introduced by fix round 1` · `kind: consistency between parts` · Both, major: #485 held back a run with one thread that does not need it. Removed as a blocker. **Also** · `origin: pre-existing` · `kind: contract` · GPT majors: a second start in the same boot, mappings on a disposable system, and the rows of ADR 0015 with their triggers. Gemini major: #485 does not supply private mappings. Gemini minor: the boot record was missing from the check. All corrected.

## Findings of round 3

Both seats passed briefs 1 to 3. Brief 4 failed.

- **Brief 1** · `origin: introduced by fix round 1` · `kind: correctness` · GPT minor: "call data from a server" can include replies. Corrected.
- **Brief 4** · `origin: introduced by fix round 2` · `kind: correctness` · GPT blocker: a check at launch does not show who owns the endpoints or that isolation lasts. Both, major: location servers and file servers were mixed, and one check cannot catch every wrong port. **Also** · `origin: introduced by fix round 2` · `kind: contract` · Both, major: #485, part (b), was named for kept answers and several users. Gemini minors: "cannot be read" for "cannot be judged", and an incomplete list of what a later opening removes. Gemini minor, `origin: pre-existing`: C15, point 2, was missing.

**Brief 4 was split and redesigned here.** Its scope went from one ADR and a program to the ADR alone. Mechanisms became questions that the ADR must answer. The program gets its own brief after that ADR, and its old text is kept by the maintainer. [Step 7](../workflow.md#3-how-a-change-runs) starts a new count for a redesign, and this record treats it as one.

## Findings of rounds 4 and 5, and their fixes

The round 4 findings on brief 4 are `origin: pre-existing` in the redesigned text. In round 5 both seats passed both briefs.

- **Brief 1** · `origin: introduced by fix round 1` · `kind: correctness` · Round 4, GPT minor: the identity exception holds only on a good clock sample. Now stated.
- **Brief 4** · `kind: contract` · Round 4, GPT major: "no policy" conflicts with ADR 0015, point 2, and N7's inputs were not asked for. Now "no policy delivery from the system and no kept state", with a question. **Also** · `kind: consistency between parts` · Round 4, both, major: session end also applies to model runs, and the gates had the wrong triggers. Runs before the gates are now limited to disposable systems, and each group of gates has its own trigger. **Also** · `kind: missing mechanism` · Round 4, Gemini major: no question on the root step, the mount path and the hand-over of the device. Added. **Also** · `kind: contract` · Round 4, minors of both: the scope of supplier G and of #91, ADR 0016, points 1 and 2, the boot record path, and what appears during a run. Corrected. **Also** · `kind: contract` · Round 5, five minors, four of them `origin: introduced by the last fix`: #91 as owner of the whole cache, "first own use" (both seats), "without a delivery"; and, `origin: pre-existing`, "no endpoints". Four lines changed.

## Findings of round 6, and the fix round after it

GPT only. All majors were accepted. `origin: pre-existing` unless the line says otherwise. Round 7 checked the repairs.

- **Brief 1** · `kind: contract` · Major: it did not say where the count applies beside the checks for reachable reads. Now the first point to settle. **Also** · `origin: introduced by fix round 1` · `kind: correctness` · Major: the case of a full socket buffer had no required verdict. Now an empty drain proves nothing, and the evidence still owed is named. **Also** · `kind: correctness` · Major: retries of single calls could be taken for retries of a command. The rate is now for whole commands, before and after, by kind of packet.
- **Brief 2** · `kind: contract` · Major: green checks miss an edit to both header lists. The pinned comparison and the native proof for each target (ADR 0011, points 3 and 4) are now asked for. **Also** · `kind: missing mechanism` · Major: the wait can pass while its caller spins or blocks. What the service loop must prove is now listed apart.
- **Brief 3** · `kind: contract` · Major: ADR 0004 L1 (Firm) limits dependencies by itself. The design must show the path under L1 and C4. **Also** · `kind: missing mechanism` · Major: nothing said what must complete at a full account, or who owns each reserve. Now asked, with competing consumers. **Also** · `origin: introduced by fix round 1` · `kind: correctness` · Major: a test hook inside the account misses what bypasses it. The observation is now independent, with a planted bypass.
- **Brief 4** · `kind: contract` · Majors: the mount binding always sets `allow_other`; ADR 0004 L2, point 5, and four open questions of the mount specification were missing from the gates; gates lacked revision, venue and closed action, and three Working lines were not marked so. All corrected. **Also** · `kind: correctness` · Major: default settings send DNS queries. The ADR must name all traffic, and the settings file is checked on one opened descriptor.
- **All four** · `kind: contract` · Minor: file names, now given in briefs 1 and 4. The opening lines, re-check and reuse rule of workflow §3, step 3 were first refused, as matter for the implementer's brief, and accepted after round 7. Minor on brief 2 alone: ADR 0005, point 5.2, and rows 30 and 23. Added.

## Findings of round 7, and the fix round after it

GPT found its majors of round 6 repaired, and four new ones. Two came from cuts made to keep each brief under 1,000 words, two from new wording of the round 6 fix that was too short. Gemini passed all four. The limit is now 1,100 words. All findings were accepted. Round 8 checked the repairs. `origin: introduced by the last fix` unless the line says otherwise.

- **Brief 1** · `kind: correctness` · GPT major: exposure shared by several calls was added up more than once. It counts once now, and a safe bound is labelled. GPT minor: short and oversized datagrams are failure cases again.
- **Brief 2** · `kind: contract` · GPT major, from a cut: the approval could rest on open answers of #553 or #97. Now excluded. GPT minor: the late return is back. Gemini minor, `origin: pre-existing`: the kernel run now names all four descriptors.
- **Brief 3** · `kind: contract` · GPT minor: a superseding ADR was asked for too widely. Now only for a path that L1 forbids.
- **Brief 4** · `kind: contract` · GPT majors: the existing settings format was cut, and three triggers of ADR 0015 were put into one. Both restored. GPT minor: a second user is refused by path, and a deliberate hand-over is checked apart. Gemini minors: the sweep's files and, `origin: pre-existing`, the two repository checks.
- **All four** · `kind: contract` · GPT: the refusal in round 6 does not meet the letter of the workflow. A line at the foot of each brief then asked work briefs for them.

## Findings of round 8, the last fix round, and round 9

All are `origin: introduced by the last fix` and were accepted. The controller made these edits. Round 9, GPT alone on exactly those lines, found all settled.

- **Brief 1** · `kind: correctness` · GPT major: the new wording no longer said that exposure runs through the last check, so the last drain could be left out. Now it does, with the drain named.
- **Brief 4** · `kind: contract` · GPT major: the short summary of ADR 0015's exceptions for evidence was wider than the ADR. The brief now takes triggers, exceptions and suppliers from its "Prerequisites" by reference.
- **Brief 2** · `kind: correctness` · GPT minor: "meets deadlines" promised too much after a late return. The clocks are read again after each wait, and work past its deadline is refused.
- **All four** · `kind: contract` · Both, minor: the line at the foot did not give the brief itself the opening that the workflow asks for. The opening lines, the re-check and the reuse rule now open each brief.

## Convergence and permission

This note was brought up to date after round 9. The review material holds no separate note from before fix rounds 3 and 4.

- **GPT at xhigh, the session of rounds 6 to 9.** Majors over all four briefs: 12, 4, 2, 0, and no blocker. By brief: 3, 1, 1, 0; 2, 1, 0, 0; 3, 0, 0, 0; 4, 2, 1, 0. Two of the 12, and all of the 4 and the 2, came from earlier fixes. The kind narrowed from missing contracts and evidence to wording lost or shortened in the fix before. Open correctness or contract findings after round 9: none.
- **Before that,** blockers and majors by round. Brief 1: GPT 3, 1, 0, 0, 0; Gemini 2, 0, 0, 0, 0. Brief 2: GPT 2, 0, 0; Gemini 4, 0, 0. Brief 3: GPT 3, 0, 0; Gemini 3, 0, 0. Brief 4 after the redesign: GPT 3, 0; Gemini 2, 0. These zeros looked like convergence and were not. Gemini found no major in rounds 7 and 8.
- **Brief 4 before the redesign.** GPT 4, 4, 3; Gemini 4, 2, 2. Seven of the eight findings of round 3 came from fix round 2, and the kind had drifted to details of confinement that the fixes had added. So patching stopped.
- **Fix rounds.** Brief 1 had seven, briefs 2 and 3 five each. Brief 4 had two before the redesign and five after it. The third fix of briefs 2 and 3 answered gaps that a first full read should have found; the later ones mostly restored what the fix before had lost.

[Step 7](../workflow.md#3-how-a-change-runs) asks for the owner's permission for each change alone past two fix rounds. For these rounds the maintainer's session relied on what the owner wrote on 2026-12-24: "if we need more then 2, you can decide if you think a few more rounds might get us there or we need to do something else". This is a standing permission. It names no brief and was not given for these briefs. This record holds no separate request for them.

**Owner's approval to file:** on 2026-12-29 the owner, shown the four final texts, wrote "File the four issues". It covers the filing alone. For the rounds past the second this record rests on the standing permission above.

## Counts

Sixteen runs in all: nine of GPT, seven of Gemini. Each issue's own pull request completes its count of acceptance defects.

| Brief | Review runs per brief filed | Acceptance defects |
|---|---:|---|
| 1, #631 | 16 | none yet, not picked up |
| 2, #632 | 12 | none yet, not picked up |
| 3, #633 | 12 | 1 — criterion 4 needed a ruling on allocator excess ([design review, round 2](2026-12-29-633-byte-account.md#findings)) |
| 4, #634 | 10 since the redesign, 16 in all | none yet, not picked up |

Written by claude-code:claude-opus-5-6 for the maintainer.
