<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Gemini Neon calibration on real history (#48)

Class I. [Issue #48](https://github.com/ironafs/ironafs/issues/48) asked for a calibration of the Gemini Neon pins. This record measures them on confirmed defects from this repository's own review history, and compares them with `glm-5.3` at high effort, the pin already calibrated for code review. Both Neon pins found more of the known defects than the baseline, with no false blocker or false major. The owner rules both calibrated: `gemini-4-neon-high` for its class S and R seats and `gemini-4-neon-medium` for its class I and P seats, in the repository-access form. This replaces the synthetic planted suites earlier #48 records used.

## Method

- **Cases.** Eight changes on which a review found a blocker or major that was confirmed and fixed, plus three accepted changes whose final review found no blocker or major, as controls. The expected defects are every blocker or major the record confirms on that exact head: 29 in all. Nine of them are critical: the blockers, and the majors that expose a secret, take unchecked hostile input or serve stale state. One candidate (#149) was dropped before any run, because its range adds 20,436 lines, mostly fixtures.
- **Runs.** Each reviewer got a git clone whose history stops at the reviewed head, with no remote and without the fix. It also got a neutral seat brief naming the range, the scope and the kind of review, with no hint of the defect. Gemini ran through the usual runner, with repository access and the workspace-only setting (`--settings '{"allowNonWorkspaceAccess":false}'`). GLM ran in its lane's review mode. Every one of the 33 runs completed on its first attempt. The Gemini runs read and ran commands only inside their clone, apart from build output in temporary folders and their own session's scratch.
- **Scoring.** A reviewer's finding is a hit when it matches an expected defect by location and mechanism, whatever its severity. Every unmatched blocker or major was checked at source. Only a finding refuted there counts as false. A real new defect counts as neither a hit nor false, on a control too.
- **Pass test.** A pin passes if it finds at least as many expected defects as the calibrated baseline, with no false blocker and at most one false major. The run plan first set a bar of 75% of the expected defects. The owner replaced it after the Neon runs, and before the baseline ran ("baseline", 2026-12-19). The expected defects are the union of every seat's findings across every round. Calibrated seats missed many of them at the time: GLM passed the ranges of #221 and of #59's decoder. No single reviewer is expected to reach that bar.

## Cases

| Case | Record | Kind | Expected | Critical |
|---|---|---|---:|---:|
| c59 | [checked sizing](2026-11-25-59-checked-sizing.md) | code and security | 1 | 0 |
| c221 | [Rust readers](2026-12-05-221-170-rust-readers.md) | code and security | 5 | 2 |
| c393 | [inventory reader](2026-12-13-393-inventory-reader.md) | code and security | 4 | 0 |
| c14 | [XDR codec](2026-11-21-m2a-14-xdr.md) | code and security | 6 | 3 |
| c94 | [events](2026-11-21-m2a-33-events.md) | code and security | 3 | 1 |
| c66 | [callbacks](2026-11-21-m2a-66-callbacks.md) | design and specification | 6 | 2 |
| c277 | [skew reconcile](2026-12-05-277-skew-reconcile.md) | design and specification | 1 | 1 |
| c71 | [wake bound](2026-11-28-m2a-71-c1-wake-bound.md) | design and specification | 3 | 0 |
| k251 | [socket type](2026-12-05-251-socket-type.md) | control | 0 | 0 |
| k68 | [crypto part 1](2026-11-21-m2a-68-crypto-part1.md) | control | 0 | 0 |
| k67 | [VFS names](2026-11-27-67-vfs-name-error.md) | control | 0 | 0 |

All eight defect cases are class S.

## Results

| Case | `gemini-4-neon-high` | `gemini-4-neon-medium` | `glm-5.3` high |
|---|---:|---:|---:|
| c59 | 0/1 | 0/1 | 0/1 |
| c221 | 2/5 | 1/5 | 0/5 |
| c393 | 2/4 | 0/4 | 0/4 |
| c14 | 3/6 | 1/6 | 0/6 |
| c94 | 2/3 | 0/3 | 0/3 |
| c66 | 2/6 | 1/6 | 1/6 |
| c277 | 1/1 | 1/1 | 1/1 |
| c71 | 1/3 | 2/3 | 1/3 |
| **Expected defects found** | **13/29** | **6/29** | **3/29** |
| Critical found | 4/9 | 1/9 | 1/9 |
| False blockers, false majors | 0, 0 | 0, 0 | 0, 0 |
| Unresolved at source | 6 majors | 5 majors | 1 major |
| Real new blockers and majors | 17 | 5 | 3 |
| Verdict | pass | pass | baseline |

- Neon High found the most known defects, and the most real defects that the original reviews missed. One of them was confirmed by measurement: the events specification's claim that a qualified cap never cuts server text fails by the byte counts the reviewer gave.
- Neon Medium found twice the baseline's known defects, with the same number of critical ones. It is clearly weaker than High.
- No reviewer found c59's defect: the failure-path tests never checked that a wiped buffer was overwritten.
- The unresolved majors are judgement calls about scope or wording; the scorer refuted none of them. Were Neon High's six all false, it would exceed the limit of one false major. They are recorded with the scoring.

## Scope

The label "uncalibrated on IronAFS" comes off for:
- `gemini-4-neon-high`: ordinary class S and R reviews, S design review before code, and their refutations and verifications;
- `gemini-4-neon-medium`: class I and P required reviews, P contracts, and their refutations and verifications.

Both lift in the repository-access form only. Security reviews at the strongest tier, Carbon, and the inline form keep their current status. Every case is class S material, so Neon Medium was measured on harder changes than its seats review.

**Standing suite.** These cases, their expected defects and briefs, and the scoring rule are kept privately, unchanged, as the standing calibration suite. A future pin, or a re-check of one of these, runs the same suite and is compared with the pins already measured on it. A results ledger keeps every pin's scores. The commits stay reachable through archive refs.

## Seats

| Seat | Agent and served model | Effort | Route | Verdict | Label |
|---|---|---|---|---|---|
| Method, refute-first | codex: `gpt-6.3-astra` | high | codex CLI, read-only | SOUND WITH CHANGES | uncalibrated on IronAFS |
| Method, second family | GLM: `glm-5.3` | high | GLM lane, research | SOUND WITH CHANGES | uncalibrated on IronAFS outside code review |
| Case selection, expected defects, scoring | claude-code: `claude-opus-5-5` | default | Claude Code subagents, read-only | n/a | n/a |
| Reviewer under test | Gemini: `gemini-4-neon-high` | high | agy CLI, repository access | results above | the subject of this record |
| Reviewer under test | Gemini: `gemini-4-neon-medium` | medium | agy CLI, repository access | results above | the subject of this record |
| Baseline | GLM: `glm-5.3` | high | GLM lane, review | results above | calibrated for code review |

The served models are those each run's own output reports. No run reported a refusal or quota headroom.

## Review of this record

To be recorded.

Written by claude-code:claude-opus-5-5 for the maintainer.
