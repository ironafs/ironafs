<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the consistency rescan of eleven merges, and two batches of issue briefs

Class E: a record. It changes no code, contract or rule. Base `6c2388c0b43ea51af82c9650383737fcc77e9e37`.

It records three things:

- **The rescan.** Eleven merges landed before #216 widened the consistency pass (`docs/workflow.md` §3a), and their review records name no pass, or describe one without naming its seat (#216's record, "Recording"). Each got one retrospective consistency seat. The seats reported 44 findings, which were verified at `6c2388c`.
- **The briefs from #216's review.** Three issue briefs and one issue comment came out of the review that led to #216. Two briefs and the comment were filed; the third was dropped. Their reviews were kept outside the repository until this record.
- **The rescan's issue briefs.** The verified findings were grouped into issue briefs, which were reviewed before filing (§3, step 3). See "The rescan's issue briefs" below.

## The rescan seats

Each seat was `glm:glm-5.4` at High, on the Z.ai Coding Plan through headless Claude Code, with read-only repository tools (read, search, and `git diff`, `git log` and `git show`), 70 turns at most, in a clone holding tracked files only. GLM 5.4 High passed IronAFS's code-review benchmark for its pin (#182); it is **uncalibrated on IronAFS for this role**, a retrospective consistency pass.

Each brief opened with the two lines of `docs/workflow.md` §4 and gave one range, `<merge>^..<merge>`. It asked the seat to apply §3a and the `rust-review` skill's consistency pass as they stand at `6c2388c`: for each path in scope, list each added or changed site, name its nearest existing equivalent or sibling in any crate, `fuzz/` or the workflow, and give a verdict. It gave, as data, the changed paths and a report-only token-similarity listing of the range's added functions, with the warning that a partial copy scores low and that items other than functions are not in it.

Every run passed the lane's gate: the served model `glm-5.4` was read from the lane log, the turn completed, the result parsed and the check code was echoed. Quota headroom was not reported.

| Merge | PR | Subject | Turns | Verdict | Findings | Uncertain |
|---|---|---|---|---|---|---|
| `5148f75` | #194 | xtask: restrict pure library test-support uses | 64 | PASS | 5 | 7 |
| `86c78e4` | #105 | xtask: cell pinned definition, engine runner, teardown and verified install | 56 | PASS | 6 | 7 |
| `21f46b1` | #209 | Fail the seam self-test on unreadable fixtures | 41 | PASS | 0 | 4 |
| `b260ec7` | #196 | test-support: require property generator label minimums | 45 | PASS | 4 | 5 |
| `fad7ace` | #122 | ironafs-xdr: the codec with caps, and the fuzz crate with its decode target | 74 | PASS | 4 | 4 |
| `c83a5bc` | #118 | ironafs-os: clock, random and wipe sites, the target gate; check-os and check-abi | 65 | FAIL | 10 | 5 |
| `bd39ce3` | #129 | seams: the seam interface types in their crates, and check-seams | 97 | FAIL | 7 | 8 |
| `da138be` | #137 | ironafs-config part 1: the strict TOML subset parser and the canonical cell name | 89 | PASS | 1 | 9 |
| `98d0f24` | #109 | ironafs-crypto: the random source interface and the production rng | 63 | PASS | 0 | 5 |
| `a460cc4` | #204 | test: split xdr fixture and encoder trace coverage | 65 | FAIL | 2 | 7 |
| `c6c0bf9` | #193 | xdr: check sizing in wire order and refuse mismatched default arms | 67 | PASS | 5 | 6 |

Two findings were rated major (R20, R30) and 42 minor. A seat's PASS with findings means it found no blocker or major.

## Verification at `6c2388c`

A Claude verification agent (`claude-code:claude-opus-5-5`, read-only, in a clone holding tracked files only) checked every finding at `6c2388c`. The controller checked five of its decisions at source (R1, R2, R10, R28, R30); all five agreed.

- **Confirmed, still present:** 28 (R2-R7, R9-R15, R17-R19, R21-R24, R26, R28, R31, R32, R36, R38, R39, R44).
- **Partly:** 13 (R8, R16, R20, R25, R27, R29, R33, R34, R35, R37, R40, R42, R43). Notably:
  - R5 is wider than claimed: `docs/specs/testing.md` 10.6 is also stale for #45 and #38.
  - R20: only two of its steps (`ci.yml:326` and `:602`) lose their log; the xtask steps redirect stdout only. It is #218's scope.
  - R27: eleven copies of the helper, not thirteen.
  - R29: its stated consequence cannot happen; the duplicate lookup remains.
  - R34: a design gap for the future disk driver rather than a reuse defect.
  - R40: its layout was fixed by `a460cc4`; its residual is R38.
- **Fixed at main:** R30, `bd39ce3`'s major. `crates/xtask/src/bans.rs:892` (`config_files`) and `:929` (`check_tree`) now read every member's `clippy.toml` and lint each on its own fixture.
- **Refuted:** R1. check-seams' `renamed_dependencies` (`crates/xtask/src/seams.rs:465`, run at `:1709`) already refuses a renamed dependency of a pure crate.
- **Present, but no action:** R41, a legitimate white-box helper; R43, a removal the spec requires; R42 beyond its error kind (both guards are unreachable, and only the kind an unreachable arm would build disagrees with the spec).

## Every finding

The findings' full text is the seats' own; this table gives where each goes. `G1` to `G11` are the rescan issues below (`G10`, one nextest pin, became a comment on #218).

| Id | Merge | Seat's severity | Where, at the merge | Decision at 6c2388c | Goes to |
|---|---|---|---|---|---|
| R1 | `5148f75` | minor | `crates/xtask/src/pure.rs:713-718` | refuted | none |
| R2 | `5148f75` | minor | `crates/xtask/src/rust_source.rs:851-857` | confirmed, present | G1 |
| R3 | `5148f75` | minor | `crates/xtask/src/rust_source.rs:715-734` | confirmed, present | G1 |
| R4 | `5148f75` | minor | `crates/xtask/src/pure/tests.rs:182-186`; `crates/xtask/src/pure/self_test.rs:171-174` | confirmed, present | G5 |
| R5 | `5148f75` | minor | `docs/specs/testing.md:1241-1251` | confirmed, present | G5 |
| R6 | `86c78e4` | minor | `crates/xtask/src/cell.rs:196` | confirmed, present | G6 |
| R7 | `86c78e4` | minor | `crates/xtask/src/cell/definition.rs:651-664` | confirmed, present | G6 |
| R8 | `86c78e4` | minor | `crates/xtask/tests/fixtures/cell/pins-{duplicate,floating,no-arm64,other-version,query,real-cell,short-digest,trusted,two-errors,userinfo}.txt`; `crates/xtask/src/cell/definition/tests.rs:64-206` | partly | G6 |
| R9 | `86c78e4` | minor | `crates/xtask/src/cell/definition/tests.rs:312` | confirmed, present | G6; its `run_dir` part on #177 (comment) |
| R10 | `86c78e4` | minor | `crates/xtask/src/cell/state.rs:190-193` | confirmed, present | G6 |
| R11 | `86c78e4` | minor | `crates/xtask/src/cell/state.rs:251` | confirmed, present | G6 |
| R12 | `b260ec7` | minor | `crates/ironafs-test-support/src/property.rs:436-448`; `docs/reviews/2026-11-25-155-generator-labels.md:34-40` | confirmed, present | G7 |
| R13 | `b260ec7` | minor | `crates/ironafs-test-support/src/source.rs:164-168`; `docs/reviews/2026-11-25-155-generator-labels.md:34-40` | confirmed, present | G7 |
| R14 | `b260ec7` | minor | `crates/ironafs-test-support/src/property.rs:97-100` | confirmed, present | G7 |
| R15 | `b260ec7` | minor | `crates/ironafs-test-support/tests/it/property.rs`; `crates/ironafs-test-support/src/property/tests.rs:91-185` | confirmed, present | G7 |
| R16 | `fad7ace` | minor | `fuzz/fuzz_targets/ironafs-xdr_decode.rs:49-93`; `crates/ironafs-xdr/tests/it/decode_invariants.rs:33-77` | partly | G9 |
| R17 | `fad7ace` | minor | `crates/xtask/src/bans.rs:415` | confirmed, present | G2 |
| R18 | `fad7ace` | minor | `crates/ironafs-xdr/src/decode.rs:751` | confirmed, present | G8a |
| R19 | `fad7ace` | minor | `crates/ironafs-xdr/src/decode.rs:180` | confirmed, present | G8b |
| R20 | `c83a5bc` | major | `.github/workflows/ci.yml:231-233,` | partly | #218 |
| R21 | `c83a5bc` | minor | `crates/xtask/src/os/allowlist.rs:185`; `crates/xtask/src/os/inventory.rs:467` | confirmed, present | G3 |
| R22 | `c83a5bc` | minor | `crates/xtask/src/abi.rs:694` | confirmed, present | G3 |
| R23 | `c83a5bc` | minor | `crates/xtask/src/os/scan.rs:46`; `crates/xtask/src/abi.rs:137` | confirmed, present | G3 |
| R24 | `c83a5bc` | minor | `crates/xtask/src/os/scan.rs:500`; `crates/xtask/src/os/allowlist.rs:65` | confirmed, present | G3 |
| R25 | `c83a5bc` | minor | `crates/xtask/src/abi.rs:912`; `crates/xtask/src/os.rs:277` | partly | G3 |
| R26 | `c83a5bc` | minor | `crates/xtask/src/bans.rs:1313` | confirmed, present | G2 |
| R27 | `c83a5bc` | minor | `crates/xtask/src/abi/self_test.rs:328`; `crates/xtask/src/os/self_test.rs:1264` | partly | G4 |
| R28 | `c83a5bc` | minor | `.github/workflows/ci.yml:154-187` | confirmed, present | #218 (comment) |
| R29 | `c83a5bc` | minor | `crates/xtask/src/os.rs:1033` | partly | G3 |
| R30 | `bd39ce3` | major | `crates/xtask/src/bans.rs:307-330` | confirmed, fixed at main | none |
| R31 | `bd39ce3` | minor | `crates/xtask/src/bans.rs:219-230` | confirmed, present | G2 |
| R32 | `bd39ce3` | minor | `crates/xtask/src/seams.rs:523-547` | confirmed, present | G1 |
| R33 | `bd39ce3` | minor | `crates/xtask/src/seams.rs:595-608` | partly | G1 |
| R34 | `bd39ce3` | minor | `crates/ironafs-cache/src/disk.rs:65-70`; `crates/ironafs-os/src/linux_statvfs.rs:51` | partly | R34 comment |
| R35 | `bd39ce3` | minor | `crates/xtask/src/seams/tests.rs:17,`; `crates/xtask/src/seams/self_test.rs:73,` | partly | G4 |
| R36 | `bd39ce3` | minor | `crates/ironafs-cache/src/disk/tests.rs:12-23`; `crates/ironafs-rx/src/rpc/tests.rs:15-36` | confirmed, present | G11 |
| R37 | `da138be` | minor | `crates/ironafs-config/src/syntax/error.rs:140,144,149,241`; `crates/ironafs-config/src/cell_name.rs:218` | partly | G11 |
| R38 | `a460cc4` | minor | `crates/ironafs-xdr/tests/it/shaded.rs:4-7`; `crates/ironafs-xdr/tests/it/main.rs:13` | confirmed, present | G9 |
| R39 | `a460cc4` | minor | `docs/specs/xdr.md:1596` | confirmed, present | G9 |
| R40 | `c6c0bf9` | minor | `crates/ironafs-xdr/tests/it/types.rs:77-78,`; `crates/ironafs-xdr/src/encode/tests.rs:19,941-945,` | partly: layout fixed, residual is R38 | G9, as R38 |
| R41 | `c6c0bf9` | minor | `crates/ironafs-xdr/src/encode/tests.rs:242-246` | present, no action | none |
| R42 | `c6c0bf9` | minor | `crates/ironafs-xdr/src/encode.rs:592` | partly: error kind only | G8a |
| R43 | `c6c0bf9` | minor | `crates/ironafs-xdr/src/lib.rs:143`; `crates/ironafs-xdr/src/encode.rs` | partly; no action | none |
| R44 | `c6c0bf9` | minor | `crates/ironafs-xdr/tests/it/golden.rs:262-265`; `crates/ironafs-xdr/tests/it/roundtrip.rs:294-297` | confirmed, present | G9 |

## The briefs from #216's review

Three issue briefs and one comment on #149 came out of the review of the reuse and consistency system that led to #216. Every body opened with the two lines of `docs/workflow.md` §4 and a re-check, and ended with the disclosure line. All were written by `claude-code:claude-opus-5-5`.

- **Issue A:** cover every changed site in the consistency pass, and require a fresh whole-change read after review churn (class P). Not filed: the owner dropped it on 2026-11-28, because its change landed as #216 and #216's record holds its content.
- **Issue B:** check that every ignored workspace test has a reachable CI selection or a verified child role (class I). Filed as #217.
- **Issue C:** CI steps that check a log print it before failing, in one form (class I). Filed as #218.
- **The comment on #149:** amending its acceptance for cross-crate search, items other than functions, the §3a scope, bounded reading and historical cases. Posted as issuecomment-7244872106.

### Rounds

The review seat was `codex:gpt-6.2-sol` at High (codex CLI, read-only sandbox, a tracked-only snapshot of main). The focused pass was `gemini:gemini-4-carbon-medium` (Antigravity CLI, inlined, no tools). Both are uncalibrated on IronAFS for this role.

| Round, revision (SHA-256 prefix) | GPT `gpt-6.2-sol` High | Gemini `gemini-4-carbon-medium` |
|---|---|---|
| 1, v1 `44152bc3bc89` | FAIL: 2 blockers, 8 majors, 1 minor | FAIL: 9 findings |
| 2, fix round 1, v2 `aff33d5d0ee8` | FAIL: 5 fixed, 6 partly; 6 majors | FAIL: 5 majors, 1 minor |
| 3, fix round 2, v3 `299daba7c2cf` (diff only) | FAIL: 5 of 6 fixed; 2 majors, 1 minor | PASS, no findings |
| 4, fix round 3, v4 `0332a1de72b2` (diff only) | PASS, no findings (same session, resumed) | not run |

Every finding was checked at source and accepted. Fix round 2 used the reviewers' replacement text where they gave it.

### Convergence and the owner's permission

After round 3 (fix round 2):

- GPT majors fell 8, 6, 2; Gemini's findings 9, 6, 0; blockers 2, 0.
- The two remaining majors were one seat's tail. Issue C's zero-exit plants never required the step to fail. The #149 comment's completeness fixtures accepted a count-only check: the seat built such a comparator and showed it passed all three fixtures. Fix round 2's new text introduced both; the controller confirmed both at source. The minor was Issue C's "always printed" against "when readable".
- The kinds narrowed: from wrong facts and missing pins (round 1) to evidence that cannot fail (round 3).
- The stop rule applied. The tail went to the judgement seat, whose first eligible family was GLM: Claude wrote the briefs, and GPT and Gemini had taken positions.
- The controller asked for a third fix round, recommending it only if the judgement seat upheld the tail. Owner, 2026-11-28: "permit fix round 3 on the reuse-system briefs, if the judgement seat upholds". Scope: each upheld major fixed with the seat's replacement text verbatim, plus the minor, and GPT verifying that diff only; a major left after that would be recorded as a blocker and its issue left unfiled.
- Owner, 2026-11-28: "approve #216 at ecec925 with message 4833a445, and drop issue A". Fix round 3 then covered Issue C (finding 1 and the minor) and the #149 comment (finding 2) only.

### Judgement

`glm:glm-5.4` at High, research mode, a tracked-only snapshot of `6c2388c`, gate passed. Both majors hold (verdict A for each). The deciding facts were confirmed at `docs/workflow.md:319-320`, `:352-355` and `:537-551`. Fix round 3 applied the GPT seat's replacement texts verbatim, plus the consequential repointing of the #149 comment away from Issue A, as v4 `0332a1de72b2`. GPT's verification of the v3 to v4 diff, in the same session, passed with no findings.

### Filing

Owner, 2026-11-28: "approve issues B and C and the #149 comment at 0332a1de". Each was read back byte-identical, with its labels and milestone.

### Measures

- **Review runs per brief filed:** Issue B, six family runs (three GPT, three Gemini; round 4 did not touch it); Issue C and the #149 comment, seven each (round 4 added one GPT run) and a share of one judgement.
- **Acceptance defects found at pickup or in code review:** none yet; #217, #218 and the #149 amendment are measured when picked up.

## The rescan's issue briefs

RESCAN-BRIEFS-PENDING

This record was written by `claude-code:claude-opus-5-5` for the maintainer.
