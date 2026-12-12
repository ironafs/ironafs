<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #269 review record for `StdinOnce`, native qualification and first-push hardening

Class S. Hosted runs `48934743413` at `54a370ca` and `48947208967` at `4023f0d6` both qualified the stopped-base comparison on Docker 29.4.2 on amd64 and arm64. Both Docker 28.0.4 venues were save-only and returned `Inconclusive` by design. The hardened validator also reproduced all four earlier decisions from the original frame bytes. The three independent hardening code seats passed their scoped verifications. The pre-PR follow-up below addresses the remaining minor in the test-only replay entry.

This record covers `56215c10` through `4023f0d6` on `m2a-269-cell-trust` and the subsequent replay fix at `5e6c9b97`. The earlier isolation measurements and their qualification criteria have their own [review record](2026-12-06-269-cell-trust.md) and [evidence index](evidence/269/README.md).

## Native measurements

**EXECUTED.** The first three runs took place on 2026-12-11. Each run had one Ubuntu 24.04 job per architecture on Docker 28.0.4 and one Ubuntu 26.04 job per architecture on Docker 29.4.2.

| Hosted run and revision | Ubuntu 24.04, amd64 and arm64 | Ubuntu 26.04, amd64 and arm64 |
|---|---|---|
| `48801621890` at `56215c10` | Both `Inconclusive`, save-only | Both rejected at stopped inspection. The sole failed predicate was `StdinOnce`. |
| `48924007389` at `e8a4c311` | Both `Inconclusive`, save-only | Both rejected with exactly `stopped StdinOnce` and `base_verifier_stdin_once=true`. Classification complete on each venue, with agreement. |
| `48934743413`, attempt 1, at `54a370ca` | Both `Inconclusive`, save-only | Both `Qualify`. The workflow validated the published identities against the pinned image selected for each venue. |
| `48947208967`, attempt 1, at `4023f0d6` | Both `Inconclusive`, save-only | Both `Qualify` with the hardened producer. |

At `56215c10` the verifier reported the phase and bounded names of failed predicates. It still required `Config.StdinOnce` to equal boolean false. The amd64 and arm64 jobs verified stopped exports of 124,128,768 and 146,007,552 bytes respectively, created the verifier, inspected it and refused before start. The controller checked the revision, venue, manifest pin, engine/store tuple, frame footer and both cleanup results on all four jobs. The field-name diagnostic disclosed no value or type. The independent seats, efforts and verdicts for the field-name diagnostic at `56215c10` alone are **UNVERIFIED**.

At `e8a4c311` both Docker 29 frames had a verified input manifest, `decision=reject`, the verifier-configuration refusal, passing identity and scratch cleanup, and no verifier start. All four workflow jobs in each of the first two runs concluded `failure`, as the workflow requires a qualifying decision for success. The reader used the decision inside each frame. The probe run's attempt number is **UNVERIFIED**.

At `54a370ca` all four frames were bound to the same run and attempt. Both Docker 29 jobs succeeded. Each frame recorded a verified stopped launch and export, the measured hard-link pair, a verifier checked stopped and then running, six verified pending paths, 17 tool rows, 35 keyring rows and 78 package rows. The status file was 69,810 bytes on amd64 and 69,883 bytes on arm64. The workflow checked the respective status digests and exact inventories. The input manifest and both cleanups verified. Neither frame carried a mismatch, classification or refusal. The two Docker 28 jobs exited at the workflow's non-qualifying gate.

At `4023f0d6` the reviewed reader exited 0 and verified the capture binding on all four venues. The frames showed fixed role labels in command arguments and fixed stderr classes.

## Seats and evidence conventions

OpenAI wrote the designs and implementation in this range. Its agent was `codex`, via the Codex CLI. The controller was Anthropic `claude-code`, `claude-opus-5-5`. The review tables use `glm` for Zhipu, `claude-code` for Anthropic, `gemini` for Google and `deepseek` for DeepSeek. Effort is the recorded dispatch effort. For Claude CLI reviews, the controller accepted the invocation as the effort record because the CLI did not echo it. Quota headroom for every dispatch and resume below was **not reported**.

`EXECUTED` identifies historical executions at the stated revisions. `INSPECTED` identifies source, frame or review findings. A seat's PASS applies to its stated scope. Finding identifiers are local to their design or code round. The `origin:` and `kind:` columns record where the defect arose and what it affected.

## The bounded `StdinOnce` probe

The probe design kept the refusal in place. It classified the decoded JSON member with one of four fixed tokens, `true`, `absent`, `null` or `other-type`, only for a stopped `StdinOnce` mismatch. OpenAI wrote v1. Its exact author model and effort are **UNVERIFIED**. `codex:gpt-6.2-sol`, xhigh, wrote v2. The same model at high effort wrote the v3 test amendment and implemented the probe.

| Seat | Revision | Verdict |
|---|---|---|
| `glm:glm-5.4`, high, design | v1 | FAIL, one blocker, three majors and one minor |
| `claude-code:claude-mythos-5-2`, xhigh, security | v1 | FAIL, one major and four minors. Initially recorded as inconclusive on effort provenance, then accepted as conclusive under the invocation ruling. |
| `glm:glm-5.4`, high, design verification | v2 | First attempt reached its turn limit without a verdict. Resumed PASS, all ten initial findings fixed, none new. |
| `claude-code:claude-mythos-5-2`, xhigh, security verification | v2 | PASS, all ten fixed, one new minor C6 |
| `gemini:gemini-4-neon-high`, high, extra independent design read | v2 | PASS, zero findings, uncalibrated on IronAFS |
| `glm:glm-5.4`, high, first code review and consistency | `56215c10..a4ed7b18` | PASS, zero findings |
| `claude-code:claude-mythos-5-2`, xhigh, code security | Same range | PASS, three test minors |
| `gemini:gemini-4-neon-high`, high, second code family | Same range | PASS, zero findings, uncalibrated on IronAFS |
| `claude-code:claude-mythos-5-2`, xhigh, scoped verification | `a4ed7b18..e8a4c311` | PASS, all three test minors fixed |
| `claude-code:claude-opus-5-5`, high, offline-reader review | Probe reader | PASS, three minors |
| `codex:gpt-6.2-astra`, xhigh, extra self-check | `56215c10..e8a4c311` | FAIL, two majors as written, **same family, no credit** |
| `claude-code:claude-mythos-5-2`, xhigh, independent A1 verification | `e8a4c311..48457c75` | PASS, A1 fixed |

### Probe design findings

| Finding | origin: | kind: | Disposition and acceptance evidence |
|---|---|---|---|
| Claude C1 major, GLM G1 blocker. A “validated” frame could carry an unrelated classification. The historical zero-row case was unspecified. | Pre-existing validator gap relied on by v1, omitted v1 contract | Contract | V2 specified the singleton classification, exact refused decision and reason, one stopped mismatch containing the exact label, and absence of a completed-verifier row. It excluded both diagnostics from base and save-only results and specified historical zero-row handling. Both seats verified the text. |
| Claude C2 minor, GLM G2 major. The one-call reporting interface left row order, write failures and the resulting refusal unclear. | Probe design v1 | Contract | V2 specified a repeatable reporter, mismatch before classification, and propagation of either write failure. The implementation tests each failure point. |
| Claude C3 minor, GLM G5 minor. The label and token could come from separate interpretations of the member. | Probe design v1 | Correctness and consistency between parts | V2 required one total classification of the same decoded member. The controller inspected the single match in the implementation. |
| Claude C4 minor, GLM G3 major. Negative fixtures omitted combinations that could leak values or classify the wrong refusal. | Probe design v1 | Missing mechanism, tests | V2 specified coexisting labels, earlier refusals, absent or null `Config`, duplicate keys and wrongly typed members, including marker-bearing strings, arrays and objects, through the hosted path. Both seats accepted the revision. |
| Claude C5 minor. Native completeness could be claimed from a partial result. | Probe design v1 | Contract | V2 required the exact `stopped StdinOnce` mismatch and a token per Docker 29 venue, with agreement or disagreement reported. Run `48924007389` supplied both observations. |
| GLM G4 major. The reader's contradictory-frame and historical zero-row rules were undefined. | Probe design v1 | Contract | V2 distinguished a valid historical diagnostic lacking a classification from a complete new observation. Replaying `48801621890` remained incomplete. |
| Claude C6 minor. Negative fixtures could all pass in a validator that rejected every frame. | Introduced by design fix round 1 | Missing mechanism, tests | The author's v3 amendment required `Reject` from hosted finish and validation for a classified stopped mismatch with `StdinOnce` between other labels, and for a running `StdinOnce` mismatch without a classification. Both controls entered `a4ed7b18`. |

**EXECUTED.** At `a4ed7b18` the controller reproduced three intended failures with the tests on the old code. With the implementation, 140/140 focused tests passed, formatting passed and workspace Clippy was clean. The author's full check reached the read-only advisory lock. The controller's later full check at `e8a4c311` passed, with 1,974 workspace tests passed, four skipped, doc-tests passed and all `cargo deny` categories OK. The controller also inspected Gemini's cleanup question. A verifier `Reject` survived teardown failure through hosted finish.

### Probe code, reader and manifest binding

| Finding | origin: | kind: | Disposition and acceptance evidence |
|---|---|---|---|
| Claude K1 minor. Searching for `exec` in published arguments could never detect execution of a step whose arguments were withheld. | Introduced in the hosted test, pre-existing in the fresh-verifier test | Missing mechanism, tests | `e8a4c311` checked the published APT-selector step name and included a qualifying positive control. |
| Claude K2 minor. A stopped multi-label mismatch without its classification lacked a rejection test. | Probe implementation | Missing mechanism, tests | `e8a4c311` exercised `stopped User,StdinOnce,Tty` without a token and required the diagnostic error. |
| Claude K3 minor. Broad error assertions concealed failures at an earlier singleton check. | Probe implementation | Missing mechanism, tests | `e8a4c311` distinguished `frame singleton` from `base verifier diagnostic`. The controller reran 140/140 tests. Mythos verified K1–K3, extending the three probe verdicts through the tests-only fix. |
| Opus R1 minor. Reader diagnosis order. | Probe reader | Correctness | Sol corrected the order. |
| Opus R2 minor. Existing refusal checks lacked tests. | Pre-existing reader checks | Missing mechanism, tests | Sol added the refusal controls. |
| Opus R3 minor. A near-match label without a classification lacked coverage. | Probe reader | Missing mechanism, tests | Sol added the case. The controller reran the reader suite, 17/17 passed after R1–R3. |
| Astra A1 major. Validation admitted a classification after a failed or unchecked input manifest, although the producer would already have returned. All three initial code families missed it. | Probe implementation relying on the pre-existing refused-frame path | Contract | `48457c75`, by `codex:gpt-6.2-sol`, required `input_manifest_check=verified`. The author reported red on `e8a4c311`. The regression accepted the verified control and refused `mismatch`, `unavailable`, `invalid` and `not_checked` with the exact diagnostic error. The controller ran 141/141 tests. Mythos verified the fix without over-rejection. |
| Astra A2 major as written. A failed engine inspection could publish its bounded, redacted first stderr line. | Pre-existing engine diagnostics | Contract | Initially proposed for deferral, then taken into hardening as B2. The hardened producer emits fixed classifications and counts. |

The reader acquired the same A1 rule. Both probe frames already had verified manifests, and readback again returned `true` on both venues. Mythos also identified the older bare-mismatch case without a verified manifest. The verifier-stage checks in hardening fix round 1 cover it.

## Option A and exact identity comparison

**INSPECTED.** `codex:gpt-6.2-sol`, high, gathered the Docker evidence. The controller checked the tagged Docker 28 and 29 CLI logic and the Docker 29 engine attachment path. Interactive create sets `StdinOnce=true` for this invocation. Closing the non-TTY container input depends on an actual stdin attachment ending. The verifier uses plain start without attaching to PID 1, and its later exec operations have their own stdin. The Docker 28 conclusion about the CLI came from source inspection. Both Docker 28 jobs measured only the save path.

`codex:gpt-6.2-sol`, xhigh, designed option A and the alternative stdin-independent idle process. Option A retained the existing lifecycle, required boolean `true`, and left the `AttachStd*` fields unpinned. False, absent, null and other types remained distinct refusal tokens. `codex:gpt-6.2-astra`, xhigh, wrote the design amendment and `9d839ff0`. `codex:gpt-6.3-astra` wrote the minor fixes at `54a370ca` in fast mode.

| Seat | Scope | Verdict |
|---|---|---|
| `glm:glm-5.4`, high, design | Option A v1 | Provider errors exhausted retries. Incomplete, no verdict. |
| `glm:glm-5.3`, high, replacement design seat | Same frozen v1 | PASS, zero findings, uncalibrated on IronAFS for design |
| `claude-code:claude-mythos-5-2`, xhigh, security | Option A v1 | PASS, three minors |
| `glm:glm-5.3`, high, first code review and consistency | `48457c75..9d839ff0` | PASS, zero findings. This pin and effort were calibrated for code review. |
| `deepseek:deepseek-flash`, high, second code family | Same range | PASS, zero findings, uncalibrated on IronAFS |
| `claude-code:claude-mythos-5-2`, xhigh, code security | Same range | PASS, four minors |
| `claude-code:claude-mythos-5-2`, xhigh, scoped verification | `9d839ff0..54a370ca` | PASS, K2–K4 fixed and K1 partly fixed |
| `deepseek:deepseek-flash`, high, independent refutation seat | K1 remainder | Initial attempt capped without a verdict. Resumed **DEFER-OK**, uncalibrated on IronAFS. |
| `codex:gpt-6.3-astra`, xhigh, priority, extra self-check | `48457c75..54a370ca` | FAIL, two high and three medium findings as written, **same family, no credit** |

| Finding | origin: | kind: | Disposition and acceptance evidence |
|---|---|---|---|
| Design S1 minor. `complete_base` counted rows by prefix without establishing their identities. | Pre-existing publication check and v1 design omission | Contract | The amendment required comparison with the selected pinned image. `9d839ff0` checked status byte count and digest, pending-path count and exact tool, keyring and package rows. Controls changed identities while preserving counts. |
| Design S2 minor. Re-run frames could contradict each other without run and attempt binding. | Option A design v1 | Contract | The reader bound run ID and attempt to run metadata, and each frame to revision, venue and footer digest. The controller caught an interim reader requiring run and attempt rows that the harness never wrote (`origin:` reader revision, `kind:` consistency between parts). `gpt-6.2-astra` wrote the first reader update and `gpt-6.3-astra` corrected it, both in fast mode. The controller reran 33/33 reader tests. Historical probe interpretation retained its unrecorded attempt. |
| Design S3 minor. The no-attach lifecycle lacked a guard. | Option A design v1 | Missing mechanism, tests | The amendment required the command-sequence guard, an invariant comment at start and CLI-shaped `AttachStd*` fields in replay. The implementation exercised plain start and the subsequent separate queries. |
| Code K1 minor. The producer sanitized published text while validation compared raw inventory spelling. | Option A implementation | Consistency between parts | `54a370ca` required ASCII for published base paths and tested refusal of non-ASCII paths. The pinned manifest still loaded. Mythos found a remaining host-prefix redaction case. DeepSeek agreed to deferral because the pinned relative paths and targets could not trigger it and a mismatch failed closed. Hardening then fixed it with comparison after publication sanitization and a collision test. |
| Code K2 minor. A classification without a mismatch lacked a negative control. | Option A implementation | Missing mechanism, tests | `54a370ca` exercised a classification on an isolation refusal with no mismatch row. |
| Code K3 minor. An incomplete base could escape the test coverage. | Option A implementation | Missing mechanism, tests | A fixture with complete inventories but missing APT inputs had to return `base evidence`. |
| Code K4 minor. Newly reachable post-start refusals lacked a hosted round trip. | Option A implementation | Missing mechanism, tests | Hosted replay covered a failed APT-selector exec and invalid package-query rows, checked their exact refusals and verified withheld output. Mythos verified K2–K4. |

**EXECUTED.** At `9d839ff0` the controller ran 144/144 focused tests, formatting and Clippy. The author recorded a behavioural red. The controller's independent tests-only transplant failed to compile because it referenced new helpers, so it supplied no independent behavioural red. At `54a370ca` the author reported mutation checks and the controller ran 146/146 focused tests and a full `cargo xtask check` with 1,980/1,980 workspace tests and `cargo deny` OK. The three code verdicts covered the verified fixes at `54a370ca`. Hosted run `48934743413` then supplied the native acceptance evidence.

## Hardening design

The option A self-check raised the following findings. Each entered the Class S hardening design before implementation.

| Finding | origin: | kind: | Disposition and acceptance evidence |
|---|---|---|---|
| B1 high. An absence substring in a failed removal could discharge the wrong journaled object. | Pre-existing teardown on the #269 branch | Correctness | Require the exact absence response for the recorded object, exit 1 and empty removal stdout. Ambiguous failures retain ownership. The controller retained the earlier Docker qualification with the caveat that its cleanup used the older predicate. It found no evidence that the qualifying jobs had mistaken an existing-container removal failure for absence. |
| B2 high. Refusal frames could publish engine stderr text. | Pre-existing, same as A2 | Contract | Replace free text with fixed stderr classes and counts. Hosted failure tests cover inspection, start and removal. |
| B3 medium. A completed frame could contain a failed engine step. | Pre-existing validator gap | Consistency between parts | Completed base and save-only frames reject numbered engine diagnostics. Tests also require the exact cold-probe rows and consistent values. |
| B4 medium. A syntactically valid closure status and digest could differ from the packet. | Pre-existing validator gap | Contract | Load the verified, pinned packet and compare both closure fields, including on verified refusals. Tests vary the status, digest, loader result and pin. |
| B5 medium. Validation admitted a verifier-configuration refusal for a save-only venue. | Pre-existing refused-frame path | Contract | Require verified inputs and a selected base-capable venue. The initial implementation covered mismatch diagnostics. Fix round 1 completed coverage of the other verifier-stage refusals. |

`codex:gpt-6.3-astra`, xhigh, priority, wrote both hardening design revisions and implemented v2 from `54a370ca`.

| Seat | Hardening design v1 | Hardening design v2, fix round 1 |
|---|---|---|
| `glm:glm-5.3`, high, design | PASS, five minors, uncalibrated on IronAFS for design | PASS, H1–H5 fixed, none new, uncalibrated on IronAFS for design |
| `claude-code:claude-mythos-5-2`, xhigh, security | FAIL, two majors and three minors | PASS, all five fixed, none new |

| V1 finding | origin: | kind: | V2 disposition verified by the raising seat |
|---|---|---|---|
| GLM H1 minor. The absence table omitted named image removal and byte/case negatives. | Design v1 | Contract | Listed object-specific templates and required non-UTF-8 and case near-miss controls. |
| GLM H2 minor. Loading inputs on refusal lacked error mapping and scope. | Design v1 | Contract | Specified which frames load, how loader and pin errors propagate, and the early input-failure cases. |
| GLM H3 minor. Compatibility wording covered too many legacy frames and assumed old previews fit. | Design v1 | Contract | Limited the archival claim to the completed results being replayed and required a check that the accepted spellings fit the old 256-byte bound. |
| GLM H4 minor. Sanitizing both sides could give a vacuous K1 test. | Design v1 | Missing mechanism, tests | Required a real redaction case, multiplicity checks and rejection when distinct identities collapse to one published spelling. |
| GLM H5 minor. The B3 refusal had no exact reason. | Design v1 | Contract | Named `engine diagnostic` and required the corresponding negative assertion. |
| Mythos M1 major. Removal grammar diverged from cold inspection and omitted familiar image spelling. The templates lacked venue measurements. | Design v1 | Consistency between parts | Distinguished removal from inspection, shared applicable spellings, specified familiar references and marked removal templates as assumptions. Unrecognised responses retain the journal entry. |
| Mythos M2 major. The `engine_` and `cold_presence_` namespaces admitted unlisted or alternate keys carrying text. | Design v1 | Contract | Specified reserved diagnostic namespaces, allowed fields and fixed value classes, including checks for alternate numeric spellings. |
| Mythos m3 minor. The cold-probe row set was unspecified. | Design v1 | Contract | Required each cold exit, stdout-byte, stderr-byte, stderr-line and stderr-class row exactly once on completion, with mutually consistent values. |
| Mythos m4 minor. The store discriminator was compared in raw form. | Design v1 | Consistency between parts | Required comparison of the complete published discriminator with the selected venue's published spelling. |
| Mythos m5 minor. Replay omitted sanitizer definitions and two venues. | Design v1 | Missing mechanism, tests | Required all four original frames under both empty and hosted sanitizer settings, preserving their original footers. |

The v2 security verification also carried three implementation conditions forward. Unknown Docker network-removal responses retain ownership. Cold-absence spellings have one shared definition. Reference-normalization helpers must remain panic-free on engine input.

## Hardening code and fix rounds

| Seat | Initial `54a370ca..9d44bab6` | Fix round 1 `9d44bab6..33b58843` | Fix round 2 `33b58843..4023f0d6` |
|---|---|---|---|
| `glm:glm-5.3`, high, first code reviewer and consistency | PASS, one minor G1 | PASS, G1 fixed | Prior scoped PASS carried forward |
| `claude-code:claude-mythos-5-2`, xhigh, security | PASS, two minors K5 and K6 | K5, K6 and independently assigned X1–X3 fixed. FAIL on one new major, NEW-1. | PASS, NEW-1 fixed |
| `deepseek:deepseek-flash`, high, second code family | FAIL, one major D1 and one minor D2, uncalibrated on IronAFS | PASS, D1 and D2 fixed, uncalibrated on IronAFS | Prior scoped PASS carried forward |
| `codex:gpt-6.3-astra`, xhigh, priority, extra self-check | FAIL, two majors X1–X2 and two minors X3–X4, **same family, no credit** | — | The extra self-check over `9d44bab6..4023f0d6` returned FAIL with one minor. X1–X3 fixed, X4 partial, **same family, no credit**. |

**EXECUTED at `9d44bab6`.** The author recorded 25 failing and 163 passing tests before the change, then 188 passing, 600 passing cell tests, two sets of mutation checks, clean formatting and cross-target Clippy, and an offline full check with 1,998 workspace tests. The controller independently ran formatting, Clippy and 600/600 cell tests. It replayed the four byte-exact frames from `48934743413` under both sanitizer settings. Each setting produced two `Qualify` and two `Inconclusive` results. A one-byte change to a package row with the original footer produced `digest-mismatch`. At this revision the replay entry printed the outcome and could still exit successfully on error. The controller checked the printed outcomes.

### Fix round 1

The controller confirmed the findings on `9d44bab6`. `codex:gpt-6.3-astra`, xhigh, priority, implemented the fixes in `33b58843`.

| Finding | origin: | kind: | Fix and acceptance evidence |
|---|---|---|---|
| DeepSeek D1 major. The exact-removal table dropped Podman's named container-absence response, stranding teardown. | Hardening design omission carried into the initial implementation | Correctness | Restored the exact Podman spelling with the recorded container name. Tests discharged the matching named absence and retained ambiguous or misnamed cases. DeepSeek verified D1. |
| Astra X1 major. B5 still admitted verifier identity and isolation refusals on save-only venues. | Initial hardening implementation | Contract | Applied verified-input and selected-base checks to the full set of verifier-stage reasons. Tests exercised each reason on base, save-only and unverified inputs. Mythos verified X1. |
| Astra X2 major. Command records published engine-supplied container IDs in later inspect and export arguments. | Pre-existing command recording, confirmed in an archived frame | Contract | The producer publishes fixed role labels. Hosted tests cover the success and identity-refusal paths. Archived command rows remain replayable. Mythos verified X2. |
| GLM G1 minor. Malformed `engine_` keys escaped the numbered-step grammar. | Initial hardening implementation | Contract | Closed the namespace while allowing `engine_driver`, `engine_driver_status_shape` and `engine_store_discriminator`, the three named identity fields in the archived frames. The namespace test and original-frame replay exercised both sides. GLM verified G1. |
| Mythos K5 minor. Archive acquisition could claim ownership from a substring in failed image-inspection stderr. | Pre-existing archive inspection | Correctness | Required an exact named absence. Tests covered the full and familiar reference, other names, unnamed and ambiguous responses, and exit status. Mythos verified the exact-match fix and found NEW-1 in its stdout rule. |
| Astra X3 minor. Image-reference validation used the raw spelling while the producer sanitized it. | Pre-existing image-identity comparison | Consistency between parts | Compared `input_manifest` using the published spelling. A redaction-sensitive positive and altered-reference negative exercised the check. Mythos verified X3. |
| Astra X4, DeepSeek D2 and Mythos K6, minor. The replay test could report success whatever validation returned. | Test entry introduced in the hardening slice | Correctness | Required an explicit expected decision or error. The controller checked good frames, a tampered frame, a wrong expectation and an expected digest error. DeepSeek and Mythos verified their findings. The final extra self-check identified the setup-error remainder below. |

**EXECUTED at `33b58843`.** The author recorded eight intended failures with 600 tests passing before the fix, then 608 passing, clean formatting and host/Linux Clippy, and an offline full check. The controller's nextest run passed 606/608. Two teardown fixture tests exceeded the 60-second deadline under load. An isolated run took 51 seconds and sampling placed the delay in fixture filesystem metadata calls. The controller's formatting and Clippy checks passed. Its replay with explicit expectations passed 8/8 legitimate outcomes. The tampered-frame and wrong-expectation controls failed as required, and `error:digest-mismatch` passed when explicitly expected.

### Fix round 2 and convergence

**Mythos NEW-1, major** — `origin:` introduced by hardening fix round 1. `kind:` correctness. Archive acquisition had reused removal's empty-stdout rule for a formatted image inspection. All four original frames recorded exit 1 and one stdout byte for cold absence. The recorded Docker response named the inspected reference. Applying the removal rule to inspection would reject this measured response.

`codex:gpt-6.3-astra`, xhigh, priority, fixed NEW-1 alone in `4023f0d6`. Acquisition and the cold probe now share the inspection predicate permitting empty stdout or exactly one LF. Removal still requires empty stdout. Acquisition still requires the exact named response. The tests exercised both accepted stdout forms and refused unexpected bytes and two LFs.

**EXECUTED at `4023f0d6`.** The author's focused probe run went from two passed and one failed to 3/3 passed. All 608 cell tests passed, as did formatting and host/Linux Clippy. The controller passed formatting, Clippy and 102 archive, cold and probe tests. The controller checked the replay exit statuses and confirmed that 8/8 legitimate outcomes passed, both negative controls failed and the explicit digest-error control passed. Mythos verified NEW-1 and checked the cold-probe, removal and K5 exact-match rules. The final outcome of the controller's full `cargo xtask check` at this head is **UNVERIFIED**. The available report records the start of that check only.

**Convergence under workflow §3 step 7.** No counted code seat raised a blocker. DeepSeek's major count went from one to zero in fix round 1. GLM stayed at zero and closed its namespace minor. Mythos went from zero majors to one introduced by fix round 1, then to zero in fix round 2. All findings assigned to the counted seats were closed at their verification pins. The last fix narrowed the issue to the measured inspection stdout rule and introduced no reported finding. Two hardening fix rounds were used.

**Replay setup errors, minor, open at `4023f0d6`** — `origin:` partial fix of X4 in hardening fix round 1. `kind:` correctness of the test-only replay entry. The final Astra self-check found that a setup error could satisfy an `error:` expectation before a frame reached validation. The controller confirmed the finding. The recorded replay used only decision names and `error:digest-mismatch`, so all eight legitimate comparisons and their negative controls retain their evidence. The controller carried the remainder into the pre-PR work separately from the two hardening fix rounds.

**EXECUTED, 2026-12-12, macOS arm64.** In the pre-PR follow-up, `codex:gpt-6.3-astra` separated replay setup and file acquisition from validation at `5e6c9b97`. The regression `replay_missing_frame_cannot_satisfy_an_error_expectation` first failed because replay returned success with no frame. It then passed with the other 19 hosted tests. With `error:frame file` expected, the replay entry exited 101 for an unset path, a missing file and an oversized file. A synthetic frame with an incorrect digest exited 0 with `error:digest-mismatch` expected and 101 with `Qualify` expected. This follow-up has no independent review verdict here.

**Measurement limits.** The archived Docker inspection establishes the named response and one-byte stdout on these venues. Native removal-template coverage and the Podman image-inspection exit and spelling are **UNVERIFIED**. Other responses retain ownership or stop acquisition. The native runs qualify `54a370ca` and `4023f0d6` on the two Docker 29.4.2 venues.

**PROPOSED, before landing.** After two fix rounds, workflow §3 step 8 requires a fresh required seat to read the full change against the target base, PR head and candidate squash tree. Those pins, the files read and the verdict remain pending. The scoped fix verifications establish no whole-change or merge verdict.

Written by codex:gpt-6.2-astra and codex:gpt-6.3-astra.
