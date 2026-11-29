<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the consistency rescan of eleven merges, and two batches of issue briefs

Class E: a record. It changes no code, contract or rule. Base `6c2388c0b43ea51af82c9650383737fcc77e9e37`.

It records three things:

- **The rescan.** Eleven merges landed before #216 widened the consistency pass (`docs/workflow.md` §3a), and their review records name no pass, or describe one without naming its seat (#216's record, "Recording"). Each got one retrospective consistency seat. The seats reported 44 findings, which were verified at `6c2388c`.
- **The briefs from #216's review.** Three issue briefs and one issue comment came out of the review that led to #216. Two briefs and the comment were filed; the third was dropped. Their reviews were kept outside the repository until this record.
- **The rescan's issue briefs.** The verified findings were grouped into issue briefs, reviewed before filing (§3, step 3), and filed as #220 to #234. See "The rescan's issue briefs" below.

## The rescan seats

Each seat was `glm:glm-5.4` at High, on the Z.ai Coding Plan through headless Claude Code, with read-only repository tools (read, search, and `git diff`, `git log` and `git show`), a cap of 70 turns per dispatch, in a clone holding tracked files only. GLM 5.4 High passed IronAFS's code-review benchmark for its pin (#48, landed by #182); it is **uncalibrated on IronAFS for this role**, a retrospective consistency pass.

Each brief opened with the two lines of `docs/workflow.md` §4 and gave one range, `<merge>^..<merge>`. It asked the seat to apply §3a and the `rust-review` skill's consistency pass as they stand at `6c2388c`: for each path in scope, list each added or changed site, name its nearest existing equivalent or sibling in any crate, `fuzz/` or the workflow, and give a verdict. It gave, as data, the changed paths and a report-only token-similarity listing of the range's added functions, with the warning that a partial copy scores low and that items other than functions are not in it.

Every run passed the lane's gate: the served model `glm-5.4` was read from the lane log, the turn completed, the result parsed against the review schema, and the seat's sentinel equalled the run's check code. No run was capped or resumed; the turn counts below are the lane's own count, which exceeded the dispatch cap in three runs without stopping them. Quota headroom was not reported.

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

A Claude verification agent (`claude-code:claude-opus-5-5` at default effort, read-only, in a clone holding tracked files only) checked every finding at `6c2388c`. The controller checked five of its decisions at source (R1, R2, R10, R28, R30); all five agreed.

- **Confirmed, still present:** 28 (R2-R7, R9-R15, R17-R19, R21-R24, R26, R28, R31, R32, R36, R38, R39, R44).
- **Partly:** 13 (R8, R16, R20, R25, R27, R29, R33, R34, R35, R37, R40, R42, R43). Notably:
  - R5 is wider than claimed: `docs/specs/testing.md` 10.6 is also stale for #45 (the fuzz crate and its manifest check exist). Its #38 entry, the timed-benchmark harness, is still unwritten and stands.
  - R20: only two of its steps (`ci.yml:326` and `:602`) lose their log; the xtask steps redirect stdout only. It is #218's scope.
  - R27: eleven copies of the helper, not thirteen.
  - R29: its stated consequence cannot happen; the duplicate lookup remains.
  - R34: a design gap for the future disk driver rather than a reuse defect.
  - R40: its layout was fixed by `a460cc4`; its residual is R38.
- **Fixed at main:** R30, `bd39ce3`'s major. `crates/xtask/src/bans.rs:892` (`config_files`) and `:928` (`check_tree`) now read every member's `clippy.toml` and lint each on its own fixture.
- **Refuted:** R1. check-seams' `renamed_dependencies` (`crates/xtask/src/seams.rs:465`, run at `:1709`) already refuses a renamed dependency of a pure crate.
- **Present, but no action:** R41, a legitimate white-box helper; R43, a removal the spec requires; R42 beyond its error kind (both guards are unreachable, and only the kind an unreachable arm would build disagrees with the spec).

## Every finding

The findings' full text is the seats' own; this table gives where each goes. `G1` to `G12` are the rescan issues below; the verification's group 8 is split into `G8a` (class I) and `G8b` (class S), R10 has its own class S brief `G6b`, and `N1` is a finding the controller made while checking the R37 ruling, before drafting. Every finding is `origin: pre-existing`: each is a retrospective finding on a landed merge. Kinds follow `docs/workflow.md` §3, step 7.

| Id | Merge | Seat's severity | Kind | Where, at the merge | Decision at 6c2388c | Goes to |
|---|---|---|---|---|---|---|
| R1 | `5148f75` | minor | correctness | `crates/xtask/src/pure.rs:713-718` | refuted | none |
| R2 | `5148f75` | minor | correctness | `crates/xtask/src/rust_source.rs:851-857` | confirmed, present | G1 |
| R3 | `5148f75` | minor | consistency between parts | `crates/xtask/src/rust_source.rs:715-734` | confirmed, present | G1 |
| R4 | `5148f75` | minor | missing mechanism | `crates/xtask/src/pure/tests.rs:182-186`; `crates/xtask/src/pure/self_test.rs:171-174` | confirmed, present | G5 |
| R5 | `5148f75` | minor | contract | `docs/specs/testing.md:1241-1251` | confirmed, present | G5 |
| R6 | `86c78e4` | minor | consistency between parts | `crates/xtask/src/cell.rs:196` | confirmed, present | G6 |
| R7 | `86c78e4` | minor | correctness | `crates/xtask/src/cell/definition.rs:651-664` | confirmed, present | G6 |
| R8 | `86c78e4` | minor | consistency between parts | `crates/xtask/tests/fixtures/cell/pins-{duplicate,floating,no-arm64,other-version,query,real-cell,short-digest,trusted,two-errors,userinfo}.txt`; `crates/xtask/src/cell/definition/tests.rs:64-206` | partly | G6 |
| R9 | `86c78e4` | minor | consistency between parts | `crates/xtask/src/cell/definition/tests.rs:312` | confirmed, present | G6; its `run_dir` part on #177 (comment) |
| R10 | `86c78e4` | minor | correctness | `crates/xtask/src/cell/state.rs:190-193` | confirmed, present | G6b (class S) |
| R11 | `86c78e4` | minor | consistency between parts | `crates/xtask/src/cell/state.rs:251` | confirmed, present | G6 |
| R12 | `b260ec7` | minor | other | `crates/ironafs-test-support/src/property.rs:436-448`; `docs/reviews/2026-11-25-155-generator-labels.md:34-40` | confirmed, present | G7 |
| R13 | `b260ec7` | minor | other | `crates/ironafs-test-support/src/source.rs:164-168`; `docs/reviews/2026-11-25-155-generator-labels.md:34-40` | confirmed, present | G7 |
| R14 | `b260ec7` | minor | missing mechanism | `crates/ironafs-test-support/src/property.rs:97-100` | confirmed, present | G7 |
| R15 | `b260ec7` | minor | missing mechanism | `crates/ironafs-test-support/tests/it/property.rs`; `crates/ironafs-test-support/src/property/tests.rs:91-185` | confirmed, present | G7 |
| R16 | `fad7ace` | minor | missing mechanism | `fuzz/fuzz_targets/ironafs-xdr_decode.rs:49-93`; `crates/ironafs-xdr/tests/it/decode_invariants.rs:33-77` | partly | G9 |
| R17 | `fad7ace` | minor | consistency between parts | `crates/xtask/src/bans.rs:415` | confirmed, present | #145 (already in its acceptance) |
| R18 | `fad7ace` | minor | consistency between parts | `crates/ironafs-xdr/src/decode.rs:751` | confirmed, present | G8a |
| R19 | `fad7ace` | minor | consistency between parts | `crates/ironafs-xdr/src/decode.rs:180` | confirmed, present | G8b |
| R20 | `c83a5bc` | major | correctness | `.github/workflows/ci.yml:231-233, 240-242, 257-262, 328-330, 362-364` | partly | #218 |
| R21 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/os/allowlist.rs:185`; `crates/xtask/src/os/inventory.rs:467` | confirmed, present | G3 |
| R22 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/abi.rs:694` | confirmed, present | G3 |
| R23 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/os/scan.rs:46`; `crates/xtask/src/abi.rs:137` | confirmed, present | G3 |
| R24 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/os/scan.rs:500`; `crates/xtask/src/os/allowlist.rs:65` | confirmed, present | G3 |
| R25 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/abi.rs:912`; `crates/xtask/src/os.rs:277` | partly | G3 |
| R26 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/bans.rs:1313` | confirmed, present | G2 |
| R27 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/abi/self_test.rs:328`; `crates/xtask/src/os/self_test.rs:1264` | partly | G4 |
| R28 | `c83a5bc` | minor | consistency between parts | `.github/workflows/ci.yml:154-187, 216-229` | confirmed, present | G10 (linked from #218 by comment) |
| R29 | `c83a5bc` | minor | consistency between parts | `crates/xtask/src/os.rs:1033` | partly | G3 |
| R30 | `bd39ce3` | major | correctness | `crates/xtask/src/bans.rs:307-330` | confirmed, fixed at main | none |
| R31 | `bd39ce3` | minor | correctness | `crates/xtask/src/bans.rs:219-230` | confirmed, present | G2 |
| R32 | `bd39ce3` | minor | consistency between parts | `crates/xtask/src/seams.rs:523-547` | confirmed, present | G1 |
| R33 | `bd39ce3` | minor | consistency between parts | `crates/xtask/src/seams.rs:595-608` | partly | G1 |
| R34 | `bd39ce3` | minor | missing mechanism | `crates/ironafs-cache/src/disk.rs:65-70`; `crates/ironafs-os/src/linux_statvfs.rs:51` | partly | #99 (comment) |
| R35 | `bd39ce3` | minor | consistency between parts | `crates/xtask/src/seams/tests.rs:17, 95, 331`; `crates/xtask/src/seams/self_test.rs:73, 92, 138` | partly | G4 |
| R36 | `bd39ce3` | minor | missing mechanism | `crates/ironafs-cache/src/disk/tests.rs:12-23`; `crates/ironafs-rx/src/rpc/tests.rs:15-36` | confirmed, present | G11 |
| R37 | `da138be` | minor | contract | `crates/ironafs-config/src/syntax/error.rs:140,144,149,241`; `crates/ironafs-config/src/cell_name.rs:218` | partly | G11 |
| R38 | `a460cc4` | minor | consistency between parts | `crates/ironafs-xdr/tests/it/shaded.rs:4-7`; `crates/ironafs-xdr/tests/it/main.rs:13` | confirmed, present | G9 |
| R39 | `a460cc4` | minor | contract | `docs/specs/xdr.md:1596` | confirmed, present | G9 |
| R40 | `c6c0bf9` | minor | consistency between parts | `crates/ironafs-xdr/tests/it/types.rs:77-78`; `crates/ironafs-xdr/src/encode/tests.rs:19, 941-945`; `crates/ironafs-xdr/src/encode/tests/shaded.rs:7` | partly: layout fixed, residual is R38 | G9, as R38 |
| R41 | `c6c0bf9` | minor | consistency between parts | `crates/ironafs-xdr/src/encode/tests.rs:242-246` | present, no action | none |
| R42 | `c6c0bf9` | minor | correctness | `crates/ironafs-xdr/src/encode.rs:592` | partly: error kind only | G8a |
| R43 | `c6c0bf9` | minor | other | `crates/ironafs-xdr/src/lib.rs:143`; `crates/ironafs-xdr/src/encode.rs` | partly; no action | none |
| R44 | `c6c0bf9` | minor | consistency between parts | `crates/ironafs-xdr/tests/it/golden.rs:262-265`; `crates/ironafs-xdr/tests/it/roundtrip.rs:294-297` | confirmed, present | G9 |
| N1 | (controller) | minor | contract | `crates/ironafs-config/src/syntax/error.rs:250, 252`; `docs/specs/config-syntax.md:291, 293` | found while checking the R37 ruling, before drafting: two hints differ from the specification's table 5.5 (mixed or nested array, and the leading `+`; the second found when the drafts compared all thirteen rows) | G12 |

## The briefs from #216's review

Three issue briefs and one comment on #149 came out of the review of the reuse and consistency system that led to #216. Every body opened with the two lines of `docs/workflow.md` §4 and a re-check, and ended with the disclosure line. All were written by `claude-code:claude-opus-5-5`.

- **Issue A:** cover every changed site in the consistency pass, and require a fresh whole-change read after review churn (class P). Not filed: the owner dropped it on 2026-11-28, because its change landed as #216 and #216's record holds its content.
- **Issue B:** check that every ignored workspace test has a reachable CI selection or a verified child role (class I). Filed as #217.
- **Issue C:** CI steps that check a log print it before failing, in one form (class I). Filed as #218.
- **The comment on #149:** amending its acceptance for cross-crate search, items other than functions, the §3a scope, bounded reading and historical cases. Posted as issuecomment-7244872106.

### Rounds

The review seat was `codex:gpt-6.2-sol` at High (codex CLI, read-only sandbox, a tracked-only snapshot of main). The focused pass was `gemini:gemini-4-carbon-medium` (Antigravity CLI, inlined, no tools). Both are uncalibrated on IronAFS for this role. Quota headroom was not reported by either lane.

| Round, revision (SHA-256 prefix) | GPT `gpt-6.2-sol` High, uncalibrated on IronAFS | Gemini `gemini-4-carbon-medium`, uncalibrated on IronAFS |
|---|---|---|
| 1, v1 `44152bc3bc89` | FAIL: 2 blockers, 8 majors, 1 minor | FAIL: 9 findings |
| 2, fix round 1, v2 `aff33d5d0ee8` | FAIL: 5 fixed, 6 partly; 6 majors | FAIL: 5 majors, 1 minor |
| 3, fix round 2, v3 `299daba7c2cf` (diff only) | FAIL: 5 of 6 fixed; 2 majors, 1 minor | PASS, no findings |
| 4, fix round 3, v4 `0332a1de72b2` (diff only) | PASS, no findings (same session, resumed) | not run |

Each finding of these rounds is listed, with its origin and kind, in the appendix. Every finding was checked at source and accepted (the draft's own round notes record this for rounds 1 and 2; the round-3 majors are below). Fix round 2 used the reviewers' replacement text where they gave it.

### Convergence and the owner's permission

After round 3 (fix round 2):

- GPT blockers fell 2, 0, 0 and majors 8, 6, 2; Gemini blockers 1, 0, 0 and majors 8, 5, 0 (findings 9, 6, 0).
- The two remaining majors were one seat's tail. Issue C's zero-exit plants never required the step to fail. The #149 comment's completeness fixtures accepted a count-only check: the seat built such a comparator and showed it passed all three fixtures. Fix round 2's new text introduced both; the controller confirmed both at source. The minor was Issue C's "always printed" against "when readable".
- The kinds narrowed: from wrong facts and missing pins (round 1) to evidence that cannot fail (round 3).
- Open confirmed correctness or contract findings per seat were not counted by kind at the time; by severity, GPT's open findings after rounds 1, 2 and 3 were 11, 6 and 3, and Gemini's 9, 6 and 0. After round 4 (fix round 3): GPT PASS with no findings, so none open; Gemini was not rerun, its last round having passed.
- The stop rule applied. The tail went to the judgement seat, whose first eligible family was GLM: Claude wrote the briefs, and GPT and Gemini had taken positions.
- The controller asked for a third fix round, recommending it only if the judgement seat upheld the tail. Owner, 2026-11-28: "permit fix round 3 on the reuse-system briefs, if the judgement seat upholds". Scope: each upheld major fixed with the seat's replacement text verbatim, plus the minor, and GPT verifying that diff only; a major left after that would be recorded as a blocker and its issue left unfiled.
- Owner, 2026-11-28: "approve #216 at ecec925 with message 4833a445, and drop issue A". Fix round 3 then covered Issue C (finding 1 and the minor) and the #149 comment (finding 2) only.

### Judgement

The two positions, as the seat received them (anonymised; neither family named):

- **Finding 1.** A: "Issue C can accept green log-assertion plants. The first bullet explicitly requires the nonzero plant to fail. For the zero-exit omission and forbidden-result plants, it specifies the inputs and asks for run links, but never requires failure at the intended assertion. A deleted assertion could therefore leave a green run that satisfies the literal evidence requirement." B, Issue C's v3 acceptance bullet:

  > For each changed capture, isolated plants in PR CI: a command that emits a unique marker and returns nonzero must show the marker in the CI output and fail. For the log assertions, the command returns zero and one required result at a time is removed while the others stay present; each absence assertion gets a planted forbidden result. Later loop iterations and the second musl capture are exercised independently, so an earlier failure cannot mask them. The run links are recorded and the plants removed. Prerequisite: the rewritten captures, supplied by this issue.
- **Finding 2.** A: "#149's new fixtures allow a count-only completeness check. I checked the three cases against a comparator that verifies the range and count only. It rejects the omission and wrong range and accepts the excluded-only diff, exactly as v3 requires. It also accepts a report where one expected site is replaced by an unrelated site. The workflow requires completeness by identity." B, point 3 of the #149 comment's v3 text:

  > 3. **Scope.** Account for every changed path and site in the consistency-pass scope that issue A sets. Workflow steps and other unsupported kinds are listed as entries that need manual comparison. CI compares an independent expected inventory with the report's entry identities and fails for missing inputs, entries or parse results; a complete report can have zero candidates. Self-test cases show a changed workflow step and configuration file listed, and excluded paths (`LICENSE`, `LICENSES/`, lockfiles, `fuzz/seeds/`, `fuzz/corpus/`, prose) omitted. The expected inventory and the report are bound to the same pinned base and head. The completeness check runs against a report with one eligible site omitted while another remains, a report for the wrong range, and a fully inspected diff containing only excluded paths; the first two fail and the third passes. Issue A supplies the scope and blocks #149 in GitHub; #149 supplies the gate and fixtures.

| Run | Seat | Verdict |
|---|---|---|
| 1 | `glm:glm-5.4` at **High**, research mode, read-only, a tracked-only snapshot of `6c2388c`; gate passed | A for each, deciding facts at `docs/workflow.md:319-320`, `:352-355` and `:537-551` |
| 2 | `glm:glm-5.4` at **max**, the same brief and snapshot; gate passed, sentinel equal to the run's check code; uncalibrated on IronAFS for this role | A for each. Deciding facts: `docs/workflow.md:172`, `:300-306`, `:316-322`, `:378-390`, `:537-551` (completeness by identity at `:544-545`); `docs/coding-standards.md:180-186`, `:236-239`, `:243`; for finding 1, the capture steps of `.github/workflows/ci.yml`. Its fixes match the texts applied in fix round 3 |

Quota headroom was not reported for either judgement run.

- **Controller error, run 1.** The judgement seat is in the strongest row of `docs/workflow.md` §2, "Model routing", whose GLM pin is `glm-5.4` max, and "a seat in the strongest row never runs on a lower tier". Run 1 was dispatched at High; this record's review found it. Run 2 repeated the judgement at max on the same anonymised brief after #217, #218 and the #149 comment were filed. It upholds both findings, so the filed texts stand as ruled; nothing filed changes.
- **Controller's check of run 2's premises:** `docs/workflow.md:172` ("Disagreements are settled on evidence, never by counting") and `:544-545` ("check completeness by identity (these files, these tests), not by count") read at `6c2388c`, both as the ruling states. The round-3 majors themselves were confirmed at source before the first run.

Fix round 3 applied the GPT seat's replacement texts verbatim, plus the consequential repointing of the #149 comment away from Issue A, as v4 `0332a1de72b2`. GPT's verification of the v3 to v4 diff, in the same session, passed with no findings.

### Filing

Owner, 2026-11-28: "approve issues B and C and the #149 comment at 0332a1de". Each was read back byte-identical, with its labels and milestone.

### Measures

- **Review runs per brief filed:** Issue B, six family runs (three GPT, three Gemini; round 4 did not touch it); Issue C and the #149 comment, seven each (round 4 added one GPT run) and a share of one judgement, run twice (run 1 at the wrong tier, run 2 at max; run 2 is the ruling).
- **Acceptance defects found at pickup or in code review:** none yet; #217, #218 and the #149 amendment are measured when picked up.

## The rescan's issue briefs

The verified findings were grouped into a parent issue and sub-issues, each a four-part brief, written by `claude-code:claude-opus-5-5`. Before drafting, the controller settled three points by research and a refute-first read (`codex:gpt-6.2-sol` at High, codex CLI, read-only, tracked-only snapshot of `6c2388c`, uncalibrated on IronAFS for this role; quota headroom not reported; it agreed with each class decision and sharpened the acceptance texts of rulings 1 and 2, all accepted):

- **R37(a).** Coding standards rule 4 ("Display messages are lowercase, with no trailing period") is read as sentence-style lowercase: established acronyms and the `U+XXXX` notation keep their spelling. Evidence: the reviewed config-syntax specification prescribes the hint "save the file as UTF-8 without a byte order mark" (`docs/specs/config-syntax.md:295`); the Rust API Guidelines' C-GOOD-ERR and the standard library's own messages ("invalid IPv4 address syntax", "invalid utf-8 sequence ..."). R37(a) is not a defect; R37(b), the missing sweep, stands.
- **Group 8's class.** Split: G8a, the error constructors and R42's error kind, class I; G8b, the profile-limit predicate that keeps a decoded type within the depth and inline limits, class S.
- **R39.** The specification row stays as written; the observer-driven unit case it names is added (class I), using the one `shaded` fixture through its parent alias. So R38's suggested direct import is not applied; only R38's module-doc fix stands (G9).

While checking the R37 ruling, the controller found N1: the hint for mixed and nested arrays differs from table 5.5, and comparing all thirteen rows found a second, the leading `+` (class P, G12). Two further class decisions were taken before review: G1 is class S, as #170 is for the same kind of defect in check-seams; R28 is its own issue (G10).

The briefs, as filed (see "Filing" below):

| Id | Issue | Title | Class |
|---|---|---|---|
| Parent | #220 | Consistency rescan of merges with no recorded pass | S, the highest of its children |
| G1 | #221 | xtask's Rust token readers agree on arrows, bracket matching and the `cfg(test)` gate | S |
| G2 | #222 | check-bans reads clippy.toml lines through one reader and tests `{`/`}` build paths through one predicate | I |
| G3 | #223 | check-abi and check-os share their target pairs, compiler setup, messages and row-file rules | I |
| G4 | #224 | xtask self-tests share one failure constructor, and check-seams' tests share its fixture builders | I |
| G5 | #225 | check-pure's test-support rule: assert its reason and citation, one allowed-name list, and testing.md 10.6 | I |
| G6 | #226 | xtask cell: shared directory removal, a workspace-rooted pin file, kinds read once, derived fixtures and shared test helpers | I |
| G6b | #227 | xtask cell: after a state write fails, memory, the saved state, creation and teardown agree with what was published | S |
| G7 | #228 | generator label minimums: name the departures, test the duplicate guard and the public failure path | I |
| G8a | #229 | ironafs-xdr: the cap, bound and message-size errors are built once, in error.rs | I |
| G8b | #230 | ironafs-xdr: one profile-limit predicate for `decode` and `proven`, proved by cases that fail when it is weakened | S |
| G9 | #231 | ironafs-xdr tests: the `test.sizing.shades` unit case, one byte-bound reader of the ledger, one caller-buffer postcondition, and the fixture's doc | I |
| G10 | #232 | CI installs nextest from one pin | I |
| G11 | #233 | error-message sweeps for ironafs-cache, ironafs-rx and ironafs-config | I |
| G12 | #234 | Two configuration hint texts (mixed or nested array, and leading `+`) differ from config-syntax table 5.5 | P |

Finding ids in the rounds below: GPT 1-25 are round 1's, V1-V13 round 2's and W1-W6 round 3's; Gemini 1-16 are round 1's, and v2-P*.* and v3-P*.* are rounds 2 and 3's, numbered by inlined part and finding.

| Round, revision (SHA-256 prefix) | Review: `codex:gpt-6.2-sol` High, codex CLI, read-only; uncalibrated on IronAFS | Focused pass: `gemini:gemini-4-carbon-medium`, inlined, no tools; uncalibrated on IronAFS |
|---|---|---|
| 1, v1 `a282573f561c` | FAIL: 1 blocker, 22 majors, 2 minors | first attempt void (quota refusal, HTTP 429, no tokens); rerun after the reset on the same input: FAIL, 13 majors, 3 minors |
| 2, fix round 1, v2 `0a40131e1e74` | FAIL: 0 blockers, 9 majors, 4 minors (V1-V13); of round 1's 25, 13 fixed and 12 partly; upheld all five partial refutations of Gemini findings at source | FAIL: 4 majors, 4 minors; the v2 fix diff split by draft into four inlined parts under the size cap, each with the round-1 findings and the author's dispositions |
| 3, fix round 2, v3 `51527eb9dd5f` | FAIL: 0 blockers, 4 majors (W1 on G5, W2 on G6, W3 on G6b, W4 on G10), 2 minors (W5 on G11, W6 on the parent) | FAIL: 1 major (G6b, the same brief as W3), 1 minor (G8b); its second part passed |
| 4, fix round 3 (owner-permitted, seven briefs), v4 `fce65a82b0fa` | FAIL: W1, W2, W4, W5 and W6 fixed, W3 partly; 2 new majors on G6b, 1 new minor on G11; only the seven permitted briefs had changed | FAIL: 1 major (G6b), 2 minors (G6, G11) |
| 5, fix round 4 (owner-permitted, G6 only), v5 `a4ba3559184f` | not run: G6's one finding was Gemini's | PASS: G6, no findings |

Quota headroom was not reported by either lane; Gemini's refusal reported a reset time only.

- **Round 1.** Every finding was checked at source by the author before fixing; all 25 GPT findings were accepted. The blocker (GPT 11, origin: pre-existing in the draft, kind: correctness) was confirmed by the controller at `crates/xtask/src/files.rs:56-63`: `write_staged` can publish and then return a cleanup error, so after a failed state write the caller cannot know which file is on disk. R10 was split out of G6 into its own class S brief, G6b. Gemini's findings were accepted: eleven in full, five in part, each partial with its source evidence (Gemini 2: `Sizer::charge`'s defensive arm is unreachable, `crates/ironafs-xdr/src/encode.rs:584-595`; 3(b): setting `CC` in a unit test needs `unsafe` `set_var`, forbidden by `Cargo.toml:13`, `:28`; 5: a raw `r#cfg` is accepted today, `crates/xtask/src/seams.rs:527-528`, so its result is pinned until the design review decides; 12: the lossy path check keeps ASCII braces, `crates/xtask/src/bans.rs:1234`; 13: `Property::run`'s documented contract is kept).

- **Rounds 2 and 3.** GPT ran in its round-1 session, resumed with each fix diff; Gemini ran fresh, inlined, each time with its own earlier findings and the author's dispositions. Every GPT and Gemini finding of rounds 2 and 3 was checked at source by the author and accepted; none was refuted.
- **Convergence note, after round 3.** GPT: blockers 1, 0, 0; majors 22, 9, 4. Gemini: majors 13, 4, 1; minors 3, 4, 1. Open confirmed contract findings after round 3: GPT 6 (4 majors, 2 minors), Gemini 2. Introduced by the last fix: all eight round-3 findings (GPT W1-W6, Gemini v3-P1.1 and v3-P1.2) concern acceptance text added in fix round 2 (origin: introduced by fix round 2; kind: contract); none is a regression of an earlier fix. The kinds narrowed to one: acceptance evidence that could pass without exercising the changed path.
- **Stop rule.** After round 3, two fix rounds were done. Seven briefs had a confirmed contract finding open: G5, G6, G6b and G10 a major each; G8b, G11 and the parent a minor each. The minors change acceptance meaning (not editorial), so fixing them was a fix round past the second too.
- **Converged with nothing open after round 3:** G1, G2, G3, G4, G7, G8a, G9, G12 and the three comments.
- **Origin and kind.** Round 1's findings are origin: pre-existing in v1; rounds 2 and 3's findings are origin: introduced by the preceding fix round. All are kind: contract except GPT 11 (correctness).

### Fix rounds 3 and 4, and the G6b redesign

- **Fix round 3.** The controller asked the owner to permit one round for the seven briefs, each applying only its seat's replacement text, the two seats verifying only that diff. Owner, 2026-11-28: "permit fix round 3 on rescan briefs G5, G6, G6b, G10, G8b, G11 and the parent". Applied as v4; the other briefs and the comments stayed byte-identical.
- **Round 4.** G5, G8b, G10, G11 and the parent converged. Both seats flagged the same duplicated sentence in G11; it was merged with GPT's text as an editorial fix, meaning unchanged (v4 `58b11c5c3354`). Open: G6, one contract minor introduced by fix round 3 (the round-3 replacement dropped the unique comment that lets the exact-text assertion fail); G6b, two to three majors, partly introduced by fix round 3.
- **The owner's decisions after round 4.** The controller recommended one round for G6 restoring only the dropped requirement, and a redesign of G6b as a properties-only class S brief, its injection and observation points left to its design review. Owner, 2026-11-28: "permit fix round 4 on rescan brief G6" and "redesign rescan brief G6b as recommended". Both were applied as v5 `a4ba3559184f`; nothing else changed.
- **Round 5.** Gemini verified G6's fix: PASS, no findings. G6 converged.
- **The G6b redesign, a new count.** G6b states the defect, five properties and the evidence that proves them, and makes the reviewed design its first criterion. The earlier findings on G6b (GPT 11, W3, round-4 findings 1 and 2; Gemini v3-P1.1 and v4-1) are carried as properties the design must meet, not as test steps.

| G6b round, revision | `codex:gpt-6.2-sol` High, codex CLI, read-only, a fresh session from round 1, resumed after | `gemini:gemini-4-carbon-medium`, inlined with the cited source, no tools |
|---|---|---|
| 1, v5 `a4ba3559184f` | FAIL: 1 blocker (an abandoned intent could still authorize removing an image cached by digest), 4 majors, 2 minors | FAIL: 2 majors, 1 minor |
| 2, fix round 1, v6 `f6fc7888beb9` | FAIL: 0 blockers, 2 majors (recovery from retained state not exercised; the caller's distinction of the two outcomes lost), 2 minors | PASS, no findings |
| 3, fix round 2, v7 `ad8f4afc0d11` | PASS, no findings; every earlier finding fixed | PASS, no findings (a check of the round-2 diff) |

Every G6b finding was checked at source by the controller and accepted; none was refuted. G6b converged after two fix rounds of its new count. Convergence: GPT blockers 1, 0, 0; majors 4, 2, 0. Gemini majors 2, 0, 0.

The whole batch converged at v7. Quota headroom was not reported by either lane in rounds 4 and 5 or in G6b's count.

### Filing

Owner, 2026-11-28: "file the rescan batch at manifest 63c0c0f2ae19" (the SHA-256 prefix of the manifest of the 18 exact texts). The parent is #220 and its fourteen sub-issues are #221 to #234, filed in the order of the table above, each linked as a GitHub sub-issue of #220. The comments are on #218 (R28), #177 (R9's `run_dir`) and #99 (R34). The only change from the approved texts was the placeholders, filled with these numbers. Each issue was read back byte-identical, with its title, labels and milestone, and each comment byte-identical.

### Measures

- **Review runs per brief filed:** G1, G2, G3, G4, G7, G8a, G9, G12 and the three comments, six family runs each (three per family). G5, G8b, G10, G11 and the parent, eight each (round 4 added one run per family). G6, nine (round 5 added one Gemini run). G6b, eight before the redesign and six in its new count, fourteen in all. One void Gemini attempt (a quota refusal, no tokens) is not counted.
- **Acceptance defects found at pickup or in code review:** none yet; each issue is measured when it is picked up.

## Record review

| Round, record commit | Seat | Verdict |
|---|---|---|
| 1, `a44b1da` | `glm:glm-5.4` High, review of `6c2388c..a44b1da` with read-only repository tools in a tracked-only clone, given the seats' gate lines, the verification, the 44 findings and the #216 rounds as evidence; uncalibrated on IronAFS for this role; gate passed | FAIL: 2 majors (the judgement seat's tier; no origin or kind tags), 12 minors |
| 2, `92c4013` (fixes `53a7784` and the briefs section `92c4013`) | the same seat, its session resumed, the same lane sentinel | PASS: 12 of the 14 findings fixed; Rec 1-2 and Rec 1-10 partly (completed after Rec 2-1, and by WC 1); 9 minors on the new text |
| Whole-change read (`docs/workflow.md` §3, step 8), `861a8c6` | `glm:glm-5.4` High, a fresh session, review of `6c2388c..861a8c6`: target base `6c2388c`, head `861a8c6`, candidate squash tree `fc66357c38a2cd455583760c93a6020d5c33b59b`; files read `docs/reviews/2026-11-28-consistency-rescan.md` and `docs/reviews/README.md` with read-only repository tools in a tracked-only clone; uncalibrated on IronAFS for this role; gate passed | FAIL: 1 major (no per-finding tags for the #216 briefs' rounds and this record's review), 3 minors |
| Whole-change read, verification, `4f55490` | the same seat, its session resumed, the same lane sentinel; it read the fix diff `861a8c6..4f55490` | PASS: all four findings fixed; 5 minors (WC v-1 to WC v-5: the convergence note's blocker counts, round 2's count of fixed findings, N1's scope against G12's title, this row's pins, WC 3's origin), fixed in the commit after `4f55490` under the stop rule. The read carries forward to the landed tree because every substantive change after `861a8c6` is a fix verified at the finding seat's pin in the same session (`docs/workflow.md` §3, step 8); the record-only commits after it (`5d9ef61`, its minor fixes, and the later rounds and filing section, verified in the row below) add review bookkeeping, which ADR 0002 lets a record carry without a new read |
| Later rounds and filing, `b1bc75a` | `glm:glm-5.4` High, a fresh session, review of `5d9ef61..b1bc75a` with read-only repository tools in a tracked-only clone, given the seats' verdicts for those rounds and the filed issues' numbers, labels and titles as evidence; uncalibrated on IronAFS for this role; gate passed | FAIL: 4 minors (a kind outside step 7's list; one row's criteria numbers; one row's disposition; the carry-forward sentence above, which did not cover record-only commits), all fixed in `07f32a4` under the stop rule; the same seat, its session resumed, verified all four fixed and found one break (a blank line splitting this table), fixed in the commit after `07f32a4` |

Quota headroom was not reported. Round 2's nine minors (both positions of the judgement quoted in full; the judgement counted as run twice; a stale forward reference; origin and kind tags for the briefs' rounds; the count of findings the last fix introduced; one provenance for N1; R38's import against the R39 ruling; the round-3 minors classed as contract fixes needing the owner's permission; the uncalibrated note on the rulings read) were fixed in the commit after `92c4013`, under the stop rule, with no further round. The eighth corrected the controller: the briefs' round-3 minors change acceptance meaning, so applying them is a fix round past the second. The whole-change read's four findings were fixed in the commit after `861a8c6`. Every finding of these three reads is listed, with its origin and kind, in the appendix.

## Appendix: findings of the #216 briefs' rounds, of the rescan briefs' later rounds and of this record's review

One row per finding. Kinds follow `docs/workflow.md` §3, step 7. Origin is "pre-existing in v1" or "introduced by fix round N" of the batch the finding belongs to. "FR" is a fix round.

### The briefs from #216's review

Ids: `GPT n` and `Gem n` are round 1's findings, `GPT v2-n` and `Gem v2-n` round 2's, and `GPT v3-n` round 3's, numbered as each seat numbered them. Gemini's round 3 and GPT's round 4 had no findings.

| Id | Round | Seat | Severity | Kind | Origin | Concerns | Summary | Disposition |
|---|---|---|---|---|---|---|---|---|
| GPT 1 | 1 | GPT | major | contract | pre-existing in v1 | all three briefs | The bodies lacked the opening lines, a source re-check, per-criterion prerequisites, and Issue A's handling of a contradiction found at re-check. | fixed in FR1; round 2: fixed |
| GPT 2 | 1 | GPT | minor | correctness | pre-existing in v1 | Issue C | Issue C was labelled `area:ops`; CI belongs to `area:process`. | fixed in FR1; round 2: fixed |
| GPT 3 | 1 | GPT | major | correctness | pre-existing in v1 | Issue A | Issue A misdescribed the current skills and step 8, and cited a historical count the repository does not support. | fixed in FR1; round 2: fixed |
| GPT 4 | 1 | GPT | blocker | contract | pre-existing in v1 | Issue A | Issue A's acceptance compared the change with a record that did not exist yet, by hashes that change on rewrapping. | fixed in FR1; round 2: fixed |
| GPT 5 | 1 | GPT | major | contract | pre-existing in v1 | Issue A | Issue A left round counting, the fresh read's seat and revision, and the stop rule to the implementer. | partly fixed in FR1 (round 2: partly, GPT v2-1); fixed in FR2 |
| GPT 6 | 1 | GPT | major | missing mechanism | pre-existing in v1 | Issue B | Issue B's selection contract omitted the selector forms and facts the checker needs to route the 13 ignored tests. | partly fixed in FR1 (round 2: partly, GPT v2-3); fixed in FR2 |
| GPT 7 | 1 | GPT | blocker | contract | pre-existing in v1 | Issue B | Issue B's self-test could pass on an empty census, and missed the unreachable-guard and stale-name cases. | partly fixed in FR1 (round 2: partly, GPT v2-3); fixed in FR2 |
| GPT 8 | 1 | GPT | major | correctness | pre-existing in v1 | Issue C | Issue C miscounted the log-capture steps and misjudged the `tee` risk under the workflow's Bash. | fixed in FR1; round 2: fixed |
| GPT 9 | 1 | GPT | major | correctness | pre-existing in v1 | Issue C | Issue C miscounted the differences between the two native test lists, and its nonzero plant could not show a lost log assertion. | partly fixed in FR1 (round 2: partly, GPT v2-4); fixed in FR2 and FR3 |
| GPT 10 | 1 | GPT | major | contract | pre-existing in v1 | #149 comment | The scope and completeness rules risked changing #149's report-only contract and left out the separate fuzz crate. | partly fixed in FR1 (round 2: partly, GPT v2-5); fixed in FR2 |
| GPT 11 | 1 | GPT | major | correctness | pre-existing in v1 | #149 comment | The baseline cases had no stated identities or denominator, and the matching rules could not find some of them. | partly fixed in FR1 (round 2: partly, GPT v2-6); fixed in FR2 |
| Gem 1 | 1 | Gemini | major | correctness | pre-existing in v1 | Issue C | Issue C's title and counts covered too few of the log-checked steps and forms. | fixed in FR1 |
| Gem 2 | 1 | Gemini | major | correctness | pre-existing in v1 | Issue C | The two native test lists differ in five entries, not four. | fixed in FR1 |
| Gem 3 | 1 | Gemini | major | contract | pre-existing in v1 | Issue C | The acceptance missed steps left unrewritten, lost log checks, and tests deleted to align the lists. | fixed in FR1 |
| Gem 4 | 1 | Gemini | blocker | missing mechanism | pre-existing in v1 | Issue B | The child-role reasons on main name no parent test, and the brief kept the files holding them out of scope. | fixed in FR1 |
| Gem 5 | 1 | Gemini | major | contract | pre-existing in v1 | Issue B | The self-test had no plants for never-true guards, loose child reasons or filter subtraction. | fixed in FR1 |
| Gem 6 | 1 | Gemini | major | contract | pre-existing in v1 | Issue B | The check could pass while verifying nothing: unrestricted selector values, other attribute forms, an empty census. | fixed in FR1 |
| Gem 7 | 1 | Gemini | major | contract | pre-existing in v1 | Issue A | The comparison referred to an absent record and raw hashes, and the search and verdict criteria were too weak. | fixed in FR1 |
| Gem 8 | 1 | Gemini | major | contract | pre-existing in v1 | #149 comment | Scope, floor and cap, and the fuzz crate had no acceptance evidence. | fixed in FR1 |
| Gem 9 | 1 | Gemini | major | correctness | pre-existing in v1 | #149 comment | Five function cases were called six, and reduced fixtures could bypass the cap. | fixed in FR1; its reduced-fixture part re-raised as Gem v2-5 |
| GPT v2-1 | 2 | GPT | major | contract | introduced by FR1 | Issue A | The stop rule read "no open blocker or major", which differs from "a round produces none". | fixed in FR2; round 3: fixed |
| GPT v2-2 | 2 | GPT | major | contract | introduced by FR1 | Issue B | The baseline run could not pass on the unannotated baseline under the new contract. | fixed in FR2; round 3: fixed |
| GPT v2-3 | 2 | GPT | major | missing mechanism | introduced by FR1 | Issue B | A child whose launch was removed could still be credited, and a stale exact name could hide in a live union. | fixed in FR2; round 3: fixed |
| GPT v2-4 | 2 | GPT | major | contract | introduced by FR1 | Issue C | The outcome misstated how the native test list is used, and one plant removing all evidence could miss a single dropped assertion. | partly fixed in FR2 (round 3: partly, GPT v3-1 and v3-3); fixed in FR3 |
| GPT v2-5 | 2 | GPT | major | contract | introduced by FR1 | #149 comment | The fixtures could pass without exercising the completeness gate, and the blocker was set per criterion. | fixed in FR2; round 3: fixed, with a new gap (GPT v3-2) |
| GPT v2-6 | 2 | GPT | major | consistency between parts | introduced by FR1 | #149 comment | The renamed-type fixture needed a match rule item 2 did not give, and one commit of the `BIDI_CONTROLS` fix was missing. | fixed in FR2; round 3: fixed |
| Gem v2-1 | 2 | Gemini | major | contract | introduced by FR1 | Issue B | The baseline run could not pass on the three prose child reasons. | fixed in FR2; round 3: PASS |
| Gem v2-2 | 2 | Gemini | major | contract | introduced by FR1 | Issue B | The summary-line assertion and the record of each child's launch had no acceptance evidence. | fixed in FR2; round 3: PASS |
| Gem v2-3 | 2 | Gemini | major | contract | introduced by FR1 | Issue C | The named statvfs and UDP6 assertions and both jobs' lists were unchecked, and "every earlier assertion kept" conflicted with replacing the count checks. | fixed in FR2; round 3: PASS |
| Gem v2-4 | 2 | Gemini | major | consistency between parts | introduced by FR1 | #149 comment | The renamed-type fixture required a match the stated matchers do not make. | fixed in FR2; round 3: PASS |
| Gem v2-5 | 2 | Gemini | major | contract | introduced by FR1; its reduced-fixture part pre-existing in v1 | #149 comment | No fixture required a crate outside the workspace members, and reduced fixtures could trim the bodies that set similarity. | fixed in FR2; round 3: PASS |
| Gem v2-6 | 2 | Gemini | minor | contract | introduced by FR1 | Issue A | The review criterion asked for no open blocker or major, not the full stop rule. | fixed in FR2; round 3: PASS |
| GPT v3-1 | 3 | GPT | major | contract | introduced by FR2 | Issue C | The zero-exit plants never required the step to fail. | upheld by the judgement seat; fixed in FR3 with the seat's text; round 4: fixed |
| GPT v3-2 | 3 | GPT | major | contract | introduced by FR2 | #149 comment | The completeness fixtures accepted a count-only check. | upheld by the judgement seat; fixed in FR3 with the seat's text; round 4: fixed |
| GPT v3-3 | 3 | GPT | minor | consistency between parts | introduced by FR2 | Issue C | The outcome promised both "always printed" and "when readable". | fixed in FR3; round 4: fixed |

### The rescan's briefs, round 4 and G6b's new count

Rounds 1 to 3 are tagged as a group in "The rescan's issue briefs". Ids: `GPT r4-n` and `Gemini v4-n` are round 4's, on v4; `GPT G6b r1-n` and `Gemini G6b-n` are G6b's new round 1, on v5; `GPT G6b r2-n` its round 2, on v6. Origin counts the batch's fix rounds for round 4, and G6b's new count for G6b's rounds (v5 is that count's v1).

| Id | Round | Seat | Severity | Kind | Origin | Concerns | Summary | Disposition |
|---|---|---|---|---|---|---|---|---|
| GPT r4-1 | 4 | GPT | major | contract | introduced by FR3 | G6b | The merged criterion checked the attempted object's engine calls only for a failure before publication. | carried into the redesign as a property |
| GPT r4-2 | 4 | GPT | major | consistency between parts | introduced by FR3 | G6b | There are three record sites; install's own site was not reached, and the pin command's teardown cannot show install's state. | carried into the redesign as a property |
| GPT r4-3 | 4 | GPT | minor | consistency between parts | introduced by FR3 | G11 | Two sentences required the same four plants. | fixed (editorial, GPT's text) |
| Gemini v4-1 | 4 | Gemini | major | contract | introduced by FR3 | G6b | The split criteria lost per-caller no-creation checks and the post-publication engine calls. | carried into the redesign as a property |
| Gemini v4-2 | 4 | Gemini | minor | contract | introduced by FR3 | G6 | The round-3 replacement dropped the synthetic pin text's unique comment. | fixed in FR4 (Gemini's text); round 5: fixed |
| Gemini v4-3 | 4 | Gemini | minor | consistency between parts | introduced by FR3 | G11 | The same duplicated sentence as GPT r4-3. | fixed (editorial) |
| GPT G6b r1-1 | G6b 1 | GPT | blocker | contract | pre-existing in the redesign | Outcome 3 | An abandoned intent could still authorize removing an image cached by digest. | partly fixed in G6b FR1; fixed in G6b FR2 |
| GPT G6b r1-2 | G6b 1 | GPT | major | contract | pre-existing in the redesign | Outcome 3, criterion 3 | No nonempty prior state and no witness of where the write failed. | fixed in G6b FR1 |
| GPT G6b r1-3 | G6b 1 | GPT | major | contract | pre-existing in the redesign | Outcome 1 | The read-back of a successful record at the engine boundary was dropped. | fixed in G6b FR1 |
| GPT G6b r1-4 | G6b 1 | GPT | major | consistency between parts | pre-existing in the redesign | Contracts, criterion 2 | Evidence could skip the pin command's teardown; red-first covered only the sites the design names. | fixed in G6b FR1 |
| GPT G6b r1-5 | G6b 1 | GPT | major | contract | pre-existing in the redesign | Outcome 5 | "Or meet the same properties" left the other writers' contracts open. | fixed in G6b FR1 |
| GPT G6b r1-6 | G6b 1 | GPT | minor | correctness | pre-existing in the redesign | Defect, Re-check | The rename's location and the cleanup error's branch were stated loosely. | fixed in G6b FR1 |
| GPT G6b r1-7 | G6b 1 | GPT | minor | consistency between parts | pre-existing in the redesign | Criteria 5, 6 | "CI green" named no job or revision; the consistency passes were incomplete. | fixed in G6b FR1 |
| Gemini G6b-1 | G6b 1 | Gemini | major | contract | pre-existing in the redesign | Outcome 3, criterion 3 | The success boundary, prior-object teardown and a nonempty prior state were lost. | fixed in G6b FR1 |
| Gemini G6b-2 | G6b 1 | Gemini | major | contract | pre-existing in the redesign | Outcome 2, Files | Property 2 and the file list forced a distinct error and a layer. | fixed in G6b FR1 |
| Gemini G6b-3 | G6b 1 | Gemini | minor | contract | pre-existing in the redesign | Criterion 2 | Red-first was scoped to the design's sites, and its prerequisites omitted the implementation. | fixed in G6b FR1 |
| GPT G6b r2-1 | G6b 2 | GPT | major | contract | introduced by G6b FR1 | Criteria 1, 3 | Recovery from retained state was not exercised. | fixed in G6b FR2 |
| GPT G6b r2-2 | G6b 2 | GPT | major | contract | introduced by G6b FR1 | Outcome 2, criterion 3 | The reworded property 2 no longer said the caller can tell the outcomes apart. | fixed in G6b FR2 |
| GPT G6b r2-3 | G6b 2 | GPT | minor | contract | introduced by G6b FR1 | Outcome 3 | Prior removals read as guaranteed, not attempted and retained for retry. | fixed in G6b FR2 |
| GPT G6b r2-4 | G6b 2 | GPT | minor | other (editorial) | introduced by G6b FR1 | Revision header | The header named v6 but its history started at v5. | fixed in G6b FR2 |

### This record's review

Ids: `Rec 1-n` are round 1's findings, on `a44b1da`, and `Rec 2-n` round 2's, on `53a7784` and `92c4013`; `WC n` are the whole-change read's, on `6c2388c..861a8c6`. Origin counts this record's own fix rounds: v1 is `a44b1da`; fix round 1 is `53a7784` with `92c4013`, which also added the section on the rescan's issue briefs; fix round 2 is `861a8c6`. Findings on that new section are tagged as introduced by fix round 1, the round in which it was first reviewed.

| Id | Round | Seat | Severity | Kind | Origin | Concerns | Summary | Disposition |
|---|---|---|---|---|---|---|---|---|
| Rec 1-1 | 1 | GLM | major | contract | pre-existing in v1 | Judgement | The judgement seat ran at High, below its strongest-row pin. | fixed in `53a7784`: run 2 at max, and the error recorded |
| Rec 1-2 | 1 | GLM | major | contract | pre-existing in v1 | Every finding | No finding carried an origin or kind tag. | fixed in `53a7784` for the 44 findings; completed for the other batches by WC 1 |
| Rec 1-3 | 1 | GLM | minor | contract | pre-existing in v1 | #216 briefs, Rounds | No quota headroom note. | fixed in `53a7784` |
| Rec 1-4 | 1 | GLM | minor | correctness | pre-existing in v1 | The rescan seats | The stated turn cap contradicted three runs' turn counts. | fixed in `53a7784` |
| Rec 1-5 | 1 | GLM | minor | correctness | pre-existing in v1 | Verification | One line reference for the R30 fix was off by one. | fixed in `53a7784` |
| Rec 1-6 | 1 | GLM | minor | correctness | pre-existing in v1 | Every finding | The locations of R20, R35 and R40 were cut off. | fixed in `53a7784` |
| Rec 1-7 | 1 | GLM | minor | consistency between parts | pre-existing in v1 | Every finding | R34's destination named no issue. | fixed in `53a7784` |
| Rec 1-8 | 1 | GLM | minor | contract | pre-existing in v1 | #216 briefs, convergence | The note gave no open correctness or contract counts, and no update after round 4. | fixed in `53a7784` |
| Rec 1-9 | 1 | GLM | minor | contract | pre-existing in v1 | #216 briefs, Rounds and Judgement | The verdicts carried no "uncalibrated on IronAFS" note. | fixed in `53a7784` |
| Rec 1-10 | 1 | GLM | minor | contract | pre-existing in v1 | Judgement | Neither position nor the controller's check of the premises was given. | partly fixed in `53a7784`; position B quoted after Rec 2-1 |
| Rec 1-11 | 1 | GLM | minor | correctness | pre-existing in v1 | #216 briefs, Rounds | "Every finding was checked at source" was stronger than the evidence shown. | fixed in `53a7784` |
| Rec 1-12 | 1 | GLM | minor | correctness | pre-existing in v1 | Verification | R5 was said to be stale for #38 too, but the benchmark harness is still unwritten. | fixed in `53a7784` |
| Rec 1-13 | 1 | GLM | minor | consistency between parts | pre-existing in v1 | Introduction and index | A placeholder stood for the unwritten section on the rescan's briefs. | fixed: the section was written in `92c4013` |
| Rec 1-14 | 1 | GLM | minor | consistency between parts | pre-existing in v1 | Every finding | G8a and G8b fell outside the stated range G1 to G11. | fixed in `53a7784` |
| Rec 2-1 | 2 | GLM | minor | contract | introduced by fix round 1 | Judgement | Position B was described but not quoted. | fixed in `861a8c6` |
| Rec 2-2 | 2 | GLM | minor | correctness | introduced by fix round 1 | #216 briefs, Measures | The judgement was counted once, though it ran twice. | fixed in `861a8c6` |
| Rec 2-3 | 2 | GLM | minor | correctness | introduced by fix round 1 | Introduction | A stale forward reference to a section already written. | fixed in `861a8c6` |
| Rec 2-4 | 2 | GLM | minor | contract | introduced by fix round 1 | Rescan briefs, rounds | The round-2 and round-3 findings carried no origin or kind tags. | fixed in `861a8c6` |
| Rec 2-5 | 2 | GLM | minor | contract | introduced by fix round 1 | Rescan briefs, convergence | "Few" stood where the count of findings the last fix introduced was required. | fixed in `861a8c6` |
| Rec 2-6 | 2 | GLM | minor | consistency between parts | introduced by fix round 1 | N1 | N1 had two different provenances. | fixed in `861a8c6` |
| Rec 2-7 | 2 | GLM | minor | consistency between parts | introduced by fix round 1 | G9 | R38's direct import and the R39 ruling pulled opposite ways on the fixture's alias. | fixed in `861a8c6` |
| Rec 2-8 | 2 | GLM | minor | contract | introduced by fix round 1 | Rescan briefs, stop rule | The round-3 minors were applied without saying whether they change acceptance meaning. | fixed in `861a8c6`: they do, so they wait for the owner's permission |
| Rec 2-9 | 2 | GLM | minor | contract | introduced by fix round 1 | Rescan briefs, rulings read | The rulings read's verdict carried no "uncalibrated on IronAFS" note. | fixed in `861a8c6` |
| WC 1 | whole-change read | GLM | major | contract | pre-existing in v1 (Rec 1-2 fixed only the 44 findings) | #216 briefs and Record review | These rounds' findings appeared only as counts, with no origin or kind tags. | fixed in the commit after `861a8c6`: this appendix |
| WC 2 | whole-change read | GLM | minor | consistency between parts | introduced by fix round 1 | Rescan briefs | The briefs were never listed, and the round finding ids had no legend. | fixed in the commit after `861a8c6` |
| WC 3 | whole-change read | GLM | minor | contract | pre-existing in v1 (judgement); introduced by fix round 1 (rulings read) | Judgement and rulings read | No quota headroom note for the two judgement runs or the rulings read. | fixed in the commit after `861a8c6` |
| WC 4 | whole-change read | GLM | minor | contract | pre-existing in v1 | Verification | The verification agent's effort was not given. | fixed in the commit after `861a8c6` |

This record was written by `claude-code:claude-opus-5-5` for the maintainer.
