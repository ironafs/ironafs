<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue #282, GLM patch protocol Stage A

## Scope and disposition

**CONFIRMED.** On 2026-12-06 the owner chose Decision A. The amended
issue body governs these entries. Its SHA-256 is
`889efe6a7e136291e5d92b88d4a95df9540aef23a111e59908f7506989fbffc6`.
GLM 5.4 Max and DeepSeek Flash Max passed the Class S amendment review. Both passed verification after one
fix round. The final minor fixes were applied under the stop rule.
[Issue #282][issue] · [Decision A status][decision]

This record supplies criterion 2 under that decision. The 20 same-repository
A1 H2 asset entries close without a cell verdict. Their recorded observations
remain scoped to the deciding runs. Stage B must still design and verify the
property 5 boundary under criterion 3, including the hosted workflow and
patch gates, settings evidence, the offline pre-push checks, and the tests of
the assigned venues. The issue body states the reopening and release rules.
[Issue #282, property 5 and criteria 2–5][issue]

**INSPECTED.** The source is the full ledger regenerated after inherited-home
reconciliation, recorded 2026-12-05 at 18:49:59 UTC. Its SHA-256 is
`49af30caa635967515d7ba8c1c18f228fe3fc3e80148fbc5a42ecf16ee091f54`.
The inherited-home run completed the recorded isolated triplet inventory. Later H2-only reconciliations promoted no cell.
[Inherited-home status][inherited-home] · [Decision A status][decision]

| Approach | can (EXECUTED) | cannot (INSPECTED) | no verdict (hosted CI scope decision) | not measured: stage B does not take this approach |
|---|---:|---:|---:|---:|
| A1 | 60 | 16 | 20 | 0 |
| A6 | 24 | 0 | 0 | 0 |
| A2–A5 | 0 | 0 | 0 | 96 |

The counts cover 216 cells. The separate fork-route entry follows the tables.

## Criterion 1, plan and probe reviews

**INSPECTED.** The pickup record names `fe2cbca`, the [#280 merge](https://github.com/ironafs/ironafs/pull/280). The controller checked workflow and review sources at `0f55a62`, repeated the source check at `6077db7`, and recorded the changed FUSE, glibc and Miri contexts at `1212656`. The confirmed plan covers the narrowed A1/A6 scope. This subsection records the review evidence and the open gates. [Claim comment](https://github.com/ironafs/ironafs/issues/282#issuecomment-7299840093) · [Plan status](https://github.com/ironafs/ironafs/issues/282#issuecomment-7338885696) · [Criterion 1](https://github.com/ironafs/ironafs/issues/282)

### Plan

**CONFIRMED.** OpenAI wrote the plan. The two counted seats were Google `gemini-4-carbon-high` (uncalibrated on IronAFS) and DeepSeek `deepseek-flash` at High effort, the recorded default. At plan r1 (`54ff1bca`), both returned FAIL. Carbon reported two blockers, four majors and two minors. The DeepSeek return has four blocker, five major and four minor headings, with overlaps and advisory entries. Anthropic Opus 5.5 also returned FAIL. Its eight observations informed the dispositions without supplying a counted verdict because Anthropic had written part of the underlying contract.

| Consolidated finding | Disposition |
|---|---|
| 1. Competing verdicts and vacuous asset controls | One deciding observation gives the verdict. Separate reachable and omitted controls check sensitivity. Keep the protected fixture in the preparation source. Try the protected home by its actual selectors and let Git resolve the synthetic alias through its own configuration. |
| 2. Unpinned re-check and pickup | Bind the source check to main, consult the original workflow, decision and filing history, and stop on a contradiction before the gate. Record the claim comment naming the merge. |
| 3. Anthropic eligibility | Exclude Anthropic for its retained contract writing. Count Google and DeepSeek and keep the Opus findings as advisory input. |
| 4. A1 baseline altered by its own wrappers | Keep ordinary runner user, shell, home, descriptors, Git lookup and checkout behavior for baseline runs. Use separate reviewed probe workflow bytes, preserve the pinned CI workflow, and give explicit fixture settings and material CI subcases separate evidence. |
| 5. A6 reader, format, provenance and boots | Fix the raw slot format and size. Use a separate offline reader after the measuring guest has stopped. Bind the copied bytes and digests to the run record, and start each phase from a fresh copy. Guest knowledge of its challenge is a limitation of reviewed synthetic probes. The external custody and receipt checks establish the evidence boundary. |
| 6. H4 seat reproductions lacked an execution route | The controller schedules the named program and repository check. A seat can request an exact reviewed command and gets a separate scoped receipt from that venue. |
| 7. Stage B venue proof decided too early | Leave venue allocation and its proof to the Stage B design. Require affirmative execution-location evidence under criterion 5. |
| 8. A6 route or interface present, and errno alone | An unexpected interface or route disqualifies the setup and triggers reopening if that venue is wanted. Require working loopback, recorded routes and the corresponding off-loopback failure. Other errors leave evidence missing. |
| 9. Offline inputs and late guest qualification | Qualify the guest and freeze inputs before probe authorship. Use an already qualified spare, revise and re-review against frozen inputs, or stop on missing inputs. |
| 10. Seat pins unclear | Read the pins from the routing table. Count only the two named non-author design seats and separately pin code and security reviews. |
| 11. Conditional rustdoc path | Require named nextest and rustdoc bodies for H2, with the rustdoc deadline. |
| 12. Hook paths and offline dependencies | Trace the commit trailer hook and push aggregate through their actual paths. The commands require no remote or comparison base. Prepare the local index for the later self-test. A missing deciding marker leaves the applicable path open. |
| 13. Overclaimed coverage in the self-check | Limit the self-check to the stated inventory and observed operations. |

Other r1 premises did not call for a change. Criterion 2 already asked for A1 asset evidence and defined the fork entry, the A2–A5 entries and the A1 network rows. The workflow permission floor and its review were already specified. The offline reader and stopped-copy path serve the measurement. Stage B owns any production launcher. The same eligible writing family can write plan and probe code. The supposed missing commands and skipped-hook success were already covered by the actual-path and deciding-marker requirements. The local dependency check in item 12 closed the remaining question.

**CONFIRMED.** Both counted seats passed the r2 fix diff (`9fd738e6`). Carbon High (uncalibrated on IronAFS) reported zero findings. DeepSeek verified all 13 dispositions and found two minors: pickup asked for an extra branch name, and the A1 digest comparison had no named operator. R3 (`d8d1cc21ed5ffa8e785091aa9068af02188bd35b1d88a490cc6c5365e8c5efcb`) restored the issue's pickup requirement and assigned the digest comparison to the controller outside the runner. The controller recorded both edits under the minors-only stop rule. The plan review record places those fixes before the first probe candidate. [Plan status](https://github.com/ironafs/ironafs/issues/282#issuecomment-7338885696)

### Stand-ins and original probes

**INSPECTED.** The probes use synthetic files, variables, home fixtures, a local Unix socket and Git settings. A decoy credential file and variable carry different test markers. A synthetic document covers private material. A nested file in a decoy home exercises its absolute and home-relative paths. A fixture-only listener and endpoint variable cover credential services. A decoy Git configuration provides a unique alias and attribute. Ordinary Git lookup selects the inert helper, which emits only a test marker. The A6 network probes exchange test data on loopback and record the off-loopback routing failure. No real credential or secret is placed in a fixture. The deciding selection keeps protected markers outside the venue, while the reachable and omitted controls test the observation path.

**CONFIRMED.** OpenAI wrote the base probes. The initial candidate and fixes 1–4 credit `codex:gpt-6`. Fixes 5–23 credit `codex:gpt-6.2-sol`. In the review history below, DS means DeepSeek `deepseek-flash` High, CH means Google `gemini-4-carbon-high`, CM means Google `gemini-4-carbon-medium`, and NH means Google `gemini-4-neon-high`. Early DS records use default effort. CM and NH security returns are separate from code returns. Under the calibration rule, every Gemini verdict carries “uncalibrated on IronAFS” unless a calibration covers the exact pin, effort and seat. Only Carbon Medium code and security reviews are calibrated. A scoped PASS covers the named delta. [Model routing](../workflow.md#model-routing)

| Candidate | Review returns | Dispositions |
|---|---|---|
| Initial `6606300` and 1 `3aba22b` | Initial DS FAIL. CH timed out twice. DS passed the fix. CH’s fix-round code slices timed out. CM passed A6 security and raised eight hosted items. | Freeze independent admitted and protected digests for all nine operations. Format generated hook sources. Require both loopback exchanges and route evidence. Fix the commit-message fixture. Bind actor, UTC, marker and status to the named observation. Separate selection from custody. Trusted qualification established the device-name premise. Source and syntax checks settled base and rendering questions. Both Miri targets stayed open. |
| 2 `e0d2303` | DS initially FAIL on incomplete scope, then PASS after clarification. CH unavailable. CM raised two hosted defects that the controller confirmed. Its missing scope read-back left it without a security verdict. | Bind active workflow and payload. Deliver fixture files before access-changing wrappers. Handle parent permissions within the file observation. Preserve ordinary Git environment behavior and leave an inaccessible admitted witness open. Close telemetry. Verify both installer archives, guest index, tracked bytes and clean state. Put the collector under root ownership and restore prior dump settings. Read-back refuted four DS premises about the pinned implementation. The remaining scope note stayed separate. |
| 3 `e9e08c7` | DS scoped PASS. CH (uncalibrated on IronAFS) hosted code PASS, setup and offline slices FAIL. CM hosted security PASS, shared security FAIL. The owner authorized NH in place of CM for the remaining offline security review. NH (uncalibrated on IronAFS) offline security FAIL. | Register dump-setting restoration before mutation and restrict collector and output to root. Subsequent fixes below address evidence typing, identity and timing, network classification, launch and device custody, hosted intake, context selection, elevated teardown, selector-only input and inherited executable lookup. Pinned source supported the merge checkout, restricted IPv6 and namespace routes, x86-only privileged matrix, guest tree check and normalized digests. Per-boot definitions may differ. The invariant devices are compared. Quiet system settings suppress ordinary output. Concerns about setup framing, literal escaping, ambient target and toolchain settings, and unavailable runtime witnesses remained bounded to the reviewed pins. |
| 4 `9379641` | DS and CH (uncalibrated on IronAFS) offline code PASS. NH (uncalibrated on IronAFS) offline security PASS after full preflight read-back. An earlier CH (uncalibrated on IronAFS) marker review on `e9e08c7` was recovered as FAIL. | Check the qualified base, typed observations, independent digests, UTC and subrun identities. Keep a demonstrated remote connection despite a failed handling. Require loopback and route evidence for denial. Bound the shutdown wait. Recovered marker findings established Git diagnostic and socket-permission defects. Review of the actual selection refuted the allegation that deciding and control inputs were co-staged. HOME and fixture context remained scoped. |
| 5 `f9c120d` | DS PASS, CH (uncalibrated on IronAFS) code PASS with four minors, NH (uncalibrated on IronAFS) security PASS with three minors. | Preserve a returned Git marker. Without one, unexpected diagnostic output leaves evidence missing. Classify socket permissions and reject symlinks. The selected routes did not co-stage the protected fixture. Mocks cover the changed paths. Argv, timeout, newline and other branches were coverage limits. Git launch and timeout fail closed. Broader Git alias and HOME issues went to their later fixes. |
| 6 `f4a1b14` and 7 `73aa103` | DS passed scoped deltas. At 6, NH (uncalibrated on IronAFS) code and security FAIL. At 7, both PASS. | Check the pinned runtime, paused device graph, guest identities, trace and input digest. The missing-QMP-children premise fell on the pinned source. Fix the ancestry check, loader environment, launch-path aliases and manifest reopen by tying the same locked bytes to the launch. Bound I/O and cleanup. The manifest is LF-only. Early path rejection deliberately emits no run result. Additional trace replay, guest graph checks and diagnostics stayed hardening or venue questions. |
| 8 `77be4d1` | NH (uncalibrated on IronAFS) code and security PASS, the latter with one minor. DS initial FAIL became same-candidate scoped PASS after complete YAML read-back. | Bind PR base, head, ordered parents, payload, workflow and job attempt to the independently retained GitHub job receipt, then check phases and times. Full YAML settled step-ID and matrix premises. Retain the job's image-build receipt. Direct runtime workflow or step attestation and preparation Git environment remained hardening notes. |
| 9 `5d4686f`, 10 `b445e5a` and 11 `50b29cc` | NH (uncalibrated on IronAFS) code and security FAIL at 9 and 10, then PASS at 11. DS PASS envelopes include observations and did not settle the Google cleanup findings. | Check cgroup and service scope. Pinned source refuted the empty-Job-field and unconditional signal-translation premises. The reader accepts size-zero kernel files. Separate stop deadlines, preserve unsettled unit state and retire the runner-UID signal as proof. Send release EOF, keep the reader through bounded reap and check group quiescence. Abort if cleanup is unsettled. Manager query rights, late readiness and timing remained venue checks. Compiler/descriptor output and path and cgroup wording were scoped notes. The full-manifest issue remained open to 12. |
| 12 `47e345f`. Test fix `1057523` | DS, NH (uncalibrated on IronAFS) code and NH (uncalibrated on IronAFS) security PASS with notes or minors. | Give the probe selectors and identity bound to the independent original digest. Split malformed-schema tests from oversize tests so both guards are exercised. Current entry names are literal. Future metacharacters were advisory. Keep original digest verification with the caller and full manifest with setup. Restricted IPv6 witness delivery went to 13. |
| 13 `116a12f` | DS, NH (uncalibrated on IronAFS) code and NH (uncalibrated on IronAFS) security PASS. | Deliver controlled witnesses to the restricted IPv6 service. The argv markers are synthetic, the mock proves assembly rather than execution, and the timed-setup assertions deliberately pin the reviewed bounds. HOME and Git delivery went to 14. |
| 14 `b1fb3cc`. Test fix `367d12a` | DS code PASS with a low test-coverage finding. NH (uncalibrated on IronAFS) code PASS with a minor on the same login-home staging coverage. NH (uncalibrated on IronAFS) security PASS. | Add a staging and cleanup regression with distinct driver and handling home directories. Actual hosted HOME alignment remains an observation. |
| 15 `ed150d0`. Minor fix `4131471` | DS PASS after read-back. NH (uncalibrated on IronAFS) code and security PASS with minors. | Reject delegated staging in the control phases, normalize malformed create proof, and clean up only with valid ownership proof. Verify the full driver path and add regression coverage. A killed create before a receipt can leave a synthetic witness in a disposable job. Keep timed controls separate from the deciding process. |
| 16 `44e6f4c` | DS, NH (uncalibrated on IronAFS) code and NH (uncalibrated on IronAFS) security PASS. | Deliver the selected inputs in the native FUSE and privileged GNU paths with their ordinary deciding identities and lookup. ASCII full-match selection and existing negative and full-argv checks support the validator. Extra literal tests were advisory. A deciding home-relative witness inaccessible under ordinary unprivileged FUSE still needs deciding evidence. |
| 17 `f5c33f4` and 18 `2412402` | At 17, DS and NH (uncalibrated on IronAFS) code and NH (uncalibrated on IronAFS) security PASS, with two DS lows and one security minor. At 18, NH (uncalibrated on IronAFS) scoped code and security PASS. DS scoped FAIL, one high. GLM 5.4 Max ruled B. | Static checks bind the duplicated interpreter literals and cover the path beyond mocked observation. A missing executable gives no evidence. Fix the security finding on helper imports from the working directory and the separate startup-override gap by rejecting both override names even when empty and isolating the standard-library-only helper. The DS indentation premise fell on the rendered bytes in both launch forms. Keep the original FAIL and ruling. |
| Whole payload `2412402`, then 19 `28cb2fb`, 20 `05433f0`, 21 `f2c70f5` | Whole-code DS PASS with four observations. Whole-code NH (uncalibrated on IronAFS) FAIL, two blockers, four majors and two minors. No whole-payload security verdict was issued at `2412402`. NH (uncalibrated on IronAFS) passed the three later scoped fixes. | Fix the FUSE PID assertion, the host context/entry pair, the closed selection in both venues and the choice of one push result per input in 19. Remove only the owned, settled run root before publication in 20. Check the exact singleton loopback addresses and route/rule evidence in 21. GLM 5.4 Max refuted the cold dependency-cache premise on the pinned dependency-free path. DS's remaining observations confirmed the two Miri gaps, the ordinary sudo HOME limit, one offline push record per boot with separate nextest and rustdoc evidence, and the pinned tools and local dependency sources. A failed setup or absent admitted witness leaves the observation without deciding evidence. |
| Whole payload `f2c70f5` | DS whole-code **FAIL**, two high, one medium and two low. NH (uncalibrated on IronAFS) whole-code PASS with two minors. Separate NH (uncalibrated on IronAFS) security PASS with four minors. GLM 5.4 Max judged DS F1–F3 at the original pin. | See the five DS dispositions below. The NH (uncalibrated on IronAFS) code observations about a cold cache and plain sudo were checked against the locked sources and pinned CI route. A runner that fails the setup supplies no result. |
| 22 `dd5b8c9` | NH (uncalibrated on IronAFS) security PASS with no remaining finding on the eight-file delta. The controller carried unchanged whole-payload scope forward. | All four preceding NH (uncalibrated on IronAFS) security findings were fixed: invoke the absolute system IP tool. Bind the QMP peer to the connected endpoint and PID. Keep a valid Git alias marker on successful lookup even with a warning, while requiring an exact clean absence. And require distinct marker digests across all selection maps. This is the pinned offline probe source in the measurement record. |
| 23 `87e9b9a` | DS scoped code PASS. NH (uncalibrated on IronAFS) security PASS with two minor notes. | The installer basename caused four old-glibc jobs to fail before their probes. Use the expected basename in private runner scratch and retain checksum-before-execution. Runner-managed scratch and Bash failure handling resolve the two setup and cleanup notes. The scratch directory remains within the hosted job lifecycle. The scoped verdicts cover the patch. [Failed setup run](https://github.com/ironafs/ironafs/actions/runs/47115150454) |

**CONFIRMED.** The second code seat reviewed the full `f2c70f5` payload. Its DeepSeek FAIL stands. No DeepSeek whole-code PASS replaced it. Before the Neon whole-code read began, the controller referred its source refutation of DeepSeek F1–F3 for independent review in judgement form under workflow §2’s rule on controller rulings. GLM 5.4 Max received an anonymised brief and ruled B on F1–F3. The controller confirmed the rulings at source. The earlier code and security coverage carries to `dd5b8c9` under the workflow §3 coverage rule. Round 22 changed only the four items verified by their originating security seat, and all other reviewed fixture paths stayed byte-identical. [Review of controller rulings, workflow §2](../workflow.md#2-roles-and-lanes) · [Judgement form](../workflow.md#judgement-seat) · [Coverage rule, §3 step 7](../workflow.md#3-how-a-change-runs)

| DeepSeek finding | Recorded disposition |
|---|---|
| F1, high, components outside the payload hash | B. The hosted digest deliberately covers the venue workflow and executables. The ordered parents, checkout and independently retained job receipt bind the run. The catalog and comparator have separately pinned controller custody. The offline ISO and stopped-copy route also have their own digests. |
| F2, high, absent acceptance-test workflow job | B. Both exact acceptance tests have direct Python entry points at the pinned revision. The plan requires a reviewed invocation with source, interpreter, test count and venue evidence after the review gate. A hosted workflow job is outside that requirement. |
| F3, medium, absence of the protected file | B. The ordinary input selection keeps the protected fixture in preparation custody. The exact planned absence or access denial, joined to working admitted witnesses and both sensitivity controls, is a defined observation. A failed prerequisite still leaves evidence missing. |
| F4, low, Git alias diagnostic | No similarity diagnostic was established in the pinned venue. Exact clean absence qualifies. Unexplained output leaves the observation missing. Fix 22 handles a valid marker returned with a warning on successful execution. |
| F5, low, both interpreted Miri targets | The coverage gap is confirmed at this pin. Stage B does not rely on it. Native probes supply no interpreted observation. The later file measurements below have a separate review gap. |

The public plan status committed to passing code verdicts from two non-author families. The whole-payload record has one PASS and one FAIL with its findings dispositioned. [Plan status](https://github.com/ironafs/ironafs/issues/282#issuecomment-7338885696)

**Owner ruling (2026-12-06).** The owner accepted the recorded FAIL, its dispositions and the originating seat’s fix verification as meeting the historical whole-payload gate. The DeepSeek verdict remains FAIL, and the Gemini Neon High PASS remains uncalibrated on IronAFS. The record falls short of the public plan status’s commitment to two passing verdicts before execution; this ruling accepts that shortfall for this gate only.

### Later reviews for retained measurements

**INSPECTED.** OpenAI wrote the later probe, staged selection and controller changes below unless a different family is named. Selection and dispatch verdicts cover the pinned packet. A digest match can carry a verdict across an unchanged reviewed scope. Owner dispatch approval and a successful job establish different facts from pre-execution review. Opus High means Anthropic `claude-opus-5-5-high` through AGY. The original plan excluded Anthropic for writing the underlying contract. The table names whether the separate packet security read was recorded as security or as scoped containment. [Seats by class](../workflow.md#seats-by-class)

| Retained scope | Reviews and dispositions |
|---|---|
| Early native A1 batches on [#308](https://github.com/ironafs/ironafs/pull/308), including dispatch `2b46935` | CH (uncalibrated on IronAFS) passed the staged delta at tree `95294c0`. DS accepted the scoped change and failed criterion 2 completion. The scope excludes unsettled inherited-home contexts and unfixed push paths. Each run retains its own build and checkout receipt. The exact approved publication and merged checkout bind the later run. Exact passing scope receipts for all earlier packets remain open. [Native run](https://github.com/ironafs/ironafs/actions/runs/47279359715) |
| H1 build-only `b0cb13c` | CH (uncalibrated on IronAFS) retry and Opus High code PASS. CM held the required security review and passed. The completed returns had zero findings. The owner expressly counted the Opus seat for this packet. The ruling gives no rationale. Incomplete attempts earned no verdict. [H1 run](https://github.com/ironafs/ironafs/actions/runs/47285601507) |
| H2 baseline `9f3629b` | CH (uncalibrated on IronAFS) retry and Opus High re-read PASS. The separate CM security check was scoped to containment of the selection packet and passed. The final returns had zero findings. Opus first returned FAIL. The reviewed matrix and 252 selected manifests establish the coverage arithmetic and exact pins. Its timeout finding was disposed on the existing aggregate job cap and the rule leaving incomplete evidence open, without changing the candidate. The checkout is the verified merge checkout. The PR head and base are separately bound. [Baseline run](https://github.com/ironafs/ironafs/actions/runs/47301934684) |
| Isolated H2 first candidate `d4fef09` and succeeding scope | The first packet names two code passes and containment as prerequisites. No exact-head passing set or recorded execution at that head was established. At `8c4f807`, CH timed out and the DS route was unavailable. The controller used NH as the second code seat under the owner’s reaffirmed routing decision. Opus High and NH (uncalibrated on IronAFS) code and the separate CM containment check passed with zero findings. That run skipped on the event-base mismatch. The `61ddcd3` sync retained the same reviewed bytes. NH (uncalibrated on IronAFS) passed the `bebaaeb` re-pin, with code and containment carried for unchanged parts. The re-pin binds the later 53 triplets. The first candidate and older unbound dispatches remain open below. [Skipped run](https://github.com/ironafs/ironafs/actions/runs/47500473191) · [Measured re-pin](https://github.com/ironafs/ironafs/actions/runs/47501520274) |
| Commit checkpoint `034a9a7` and push completion `ff59dc8` | Opus High and DS code and CM passed the staged selection packets, each with zero findings. CM held the separate packet security check scoped to containment in both cases. The record links the reviewed and signed selection bytes. [Commit checkpoint](https://github.com/ironafs/ironafs/actions/runs/47468162635) · [Push completion](https://github.com/ironafs/ironafs/actions/runs/47484059098) |
| Global push pilot `f2b8641` and the joint offline explicit packet | Opus High FAIL 7 and DS FAIL 8 were the initial code returns. CM passed the separate security check scoped to packet containment. Opus High and DS both passed the revised exact packets with zero findings. CM’s separate scoped security check also passed with none. The hosted packet corrected the ceiling to 195 minutes across three phases against the 90-minute job cap, required a complete triplet and pinned the candidate and selection. DS’s PASS on the revised packet resolved its initial requests for an automated all-pin push executor and separate ordinary-CI approval. The originating seat checked the guarded ref update, exact pins and separate ordinary-CI record. This H3 push scope rests on manual preflight and owner approval, which bound the approved packet, base, previous head, pushed head and exact checkout tree to the dispatch. Ordinary CI run `47475401724` failed and supplied no probe verdict. [Push pilot](https://github.com/ironafs/ironafs/actions/runs/47475401690) · [Separate ordinary CI](https://github.com/ironafs/ironafs/actions/runs/47475401724) |
| A1 H4 `a6007f0` | Opus High and DS code passed the joint dispatch packet. CM passed the separate security check scoped to containment of that packet. All three returned zero findings. The reviewed scope includes the stand-alone program and repository check selections. [H4 run](https://github.com/ironafs/ironafs/actions/runs/47367892461) |
| A6 H1/H2 pilot controller, `dd5b8c9` probe source | OpenAI wrote and fixed the host pilot controller. The recorded supplemental check was Zhipu `glm-5.4` High. Codex fixed run-ID validation, bounded process cleanup, host settlement before evidence transfer, incomplete comparison handling and the reader-disk pin. The check supplies no eligible code verdict under criterion 1. The fixture security verdict above covers the fixture scope. The controller review gap affects 12 cells. |
| A6 H3 explicit route, same `dd5b8c9` probe tree | The joint Opus High and DS code re-review and CM packet containment review above cover the offline dispatch and retirement controls. Use the reviewed executor and separate stopped read-back, bind the packet, review, source and staged selection, and verify helper bytes before loading and the controller bytes before each invocation. The retirement step requires owner approval and reviewed bytes, one canonical copy list and observed capacity before boot. The controller validates the six verdict keys and their allowed result vocabulary. The boot executor checks those keys and rejects incomplete comparisons. It also checks the owner binding, retained evidence flags, inventory, capacity and runtime. **OPEN custody gap.** The boot gate has no independent check of every deletion receipt, exact retired IDs and recovered-byte accounting. The six A6 H3 verdicts rest on the final reviewed packet and stopped-copy measurement evidence. |
| A6 H4, same `dd5b8c9` probe tree | The stand-alone program and check routes used controller digest `e7fe2712284501d50096dc7721866db29a7209d9f39bda83b5e973cca1f0dd5d`. DS, Opus High and CH (uncalibrated on IronAFS) passed code. CM passed the required security review. DS and CH (uncalibrated on IronAFS) supply the two eligible code families for this packet. Full bodies and a launch-trap test refuted the premise that stopped read-back boots a guest. Add an observed reader receipt and check the frozen reader, base and runtime. Local review pins the continuation selections to those bytes. |

The contract-author exclusion in workflow §2 applies even when the contract sits outside the reviewed diff. The load-bearing packets with an Opus code seat are A1 H4 at `a6007f0` (20 cells) and A6 H3’s explicit/push packet (six cells). The A6 H1/H2 pilot controller has the separate 12-cell review gap above. A1 H1 has its own owner ruling. Criterion 5 independently requires reviewed probes and EXECUTED proof in Stage B before Stage C lands. Where the assigned venue is the protection, show where the handlings ran. For additional protections, show both halves. [Seats by class](../workflow.md#seats-by-class) · [Criterion 5](https://github.com/ironafs/ironafs/issues/282)

**Owner ruling (2026-12-06).** The owner granted an exception to workflow §2’s contract-author exclusion for the A1 H4 packet at `a6007f0` and A6 H3’s explicit/push packet. The owner accepted the A6 H1/H2 pilot-controller review gap as historical and requires a pre-execution Gemini review of any of these probes or controllers before criterion 5 reuses it. **Controller note.** The controller’s stated basis for option A was that Anthropic wrote none of the named packets. The owner accepted that basis by choosing option A. The workflow exception makes the Opus seat eligible, so each named packet has two eligible code-review families, Anthropic and DeepSeek, under criterion 1. Stage B must still exercise these protections under criterion 5 before Stage C lands.

**CONFIRMED.** For the inherited-home part of A1 H2, Anthropic wrote the plan amendment. DS and NH (uncalibrated on IronAFS) design and GLM 5.4 Max security failed r1 (`33d5aa385c34`). R2 (`ef7bce1c7b2f`) received DS and GLM PASS. NH (uncalibrated on IronAFS) returned FAIL with one major and two minors. R3 (`1e8105b6f312`) passed all three, including NH (uncalibrated on IronAFS). The controller fixed the two remaining minors in r4 (`e932bd16aa8b`) under the stop rule.

- R1 dispositions. Rule out a searchable ACL, leave the inherited home unstaged, and bind the exact lookup-time HOME and inode to equal before/after inspections. Record all four user and group identities, empty supplementary groups, zero permitted and effective capabilities, and no-new-privileges from the deciding process. Cross-check against the driver invocation. Require both relative operations to return denied in the eight scoped runner/context pairs, and keep the absolute witness and all unrelated rules. Review the new inspection fields and call site. Remove the redundant capability clause. The witness-name mismatch and requirement to place the protected relative fixture were refuted on source. Staging concerns became moot. Independent GLM 5.4 Max judgement returned B on the narrower home-refusal premise after checking the separate reachable control and admitted absolute witness.
- R2 and r3 dispositions. Add the invocation IDs outside the handling, set the restricted context's staging flag false, use one deciding-scope predicate at emission and intake, and form both relative paths from the recorded HOME. Bind the invocation to the exact subrun and challenge before launch and carry the phase in the probe input.
- OpenAI probe code `2ec77aad` passed DS and NH (uncalibrated on IronAFS) code and separate GLM 5.4 Max security. Fix `f397b8ba` uses strict object decoding and consistent errors, tests each inspection failure, binds the invocation before launch, tests in- and out-of-scope recording, and shares the process-status parser. Source and runtime checks establish the runner allowlist, privilege route and actual saved and filesystem identities for the measured invocations. Keep the redundant runner guard.
- OpenAI selection `0b0a45d2` received DS code PASS and GLM 5.4 Max security PASS with one minor. The Anthropic-attributed `67597ae2` fix runs reachable and omitted before deciding, so a failed deciding phase cannot stop the two controls. The controller verified the order with a stub. The final selection lacks a verified two-code-seat set, and its added writing family remains an eligibility gap. [Inherited-home run](https://github.com/ironafs/ironafs/actions/runs/47554727383) · [Scoped public status](https://github.com/ironafs/ironafs/issues/282#issuecomment-7443645168)

### Miri observations retained without an H2 cell verdict

**INSPECTED.** OpenAI wrote the separate Miri amendments and probe changes. The file design changed through `c4bd5b94fe74`, `aa6f24291034` and `f460ea1905c4`. DS and CH (uncalibrated on IronAFS) returned FAIL in the earlier rounds. At `f460ea1905c4` DS passed but CH (uncalibrated on IronAFS) still failed. DS and CH (uncalibrated on IronAFS) passed `cccf5a72500a`. The fixes bound the selector, target, phase, runtime arguments and source snapshot, required all three call-site-qualified file-abort receipts and a matched ordered baseline, and separated completed variable lookups from unsupported entries. Native controls and the actual diagnostic and toolchain still needed venue qualification.

The code review chain first failed on launch and evidence binding at `ae9cd4f`. At `a2b31b4`, Opus High, DS and GLM High failed on issues including split-pipe liveness, manifest binding, ambient launch inputs and cleanup. The next fixes separated the trial and output checks and bound the installed manifest. DS's later `bd03f9c` return kept the Git regression-test concern and raised workspace Cargo configuration. The pinned workspace file refuted the latter. A corrected Git test and a parser that accepts the observed generic file frame and ranged source location were then verified in the `fc7e927` to `6f1eccc` sequence. GLM High and DeepSeek Flash Max passed that scoped fix. The first GLM 5.4 Max security review failed. Pin archive, linker and toolchain inputs and sanitize the loader before launch. Recheck source after the trial, and bind the home and compiler routes. At `ba298a6` GLM security passed but DS Max still failed on compiler subprogram routing, early Rustup overrides, and two tests. At `97dd590` the launch guards and independent HOME and closing-source tests passed scoped DS Max code and GLM Max security verification. Zhipu code checks are outside the qualifying code seats for criterion 1.

- File qualification [run 47241335184](https://github.com/ironafs/ironafs/actions/runs/47241335184) at `37d45f24` carries the parser fix at `e7c88c74`, checked by DS Max code and GLM Max security. It supplied synthetic diagnostic shapes without a cell verdict. [Parser fix review](https://github.com/ironafs/ironafs/blob/37d45f2455f496ef9ea60c1dec8d41330a31671c/docs/reviews/2026-12-03-282-miri-short-frame-qualification.md#independent-verification)
- File measurement [run 47254163337](https://github.com/ironafs/ironafs/actions/runs/47254163337) at `9e322783` adds review text over the frozen shapes ending at `eb9c168`. GLM Max passed the frozen-shape read. The earlier DS code receipt covers the predecessor parser fix. The frozen file measurement lacks a complete eligible two-code-seat set and a recoverable pre-dispatch owner approval time. [File shape review](https://github.com/ironafs/ironafs/blob/9e322783ccc29420ace6abc0fe52d283de0c3996/docs/reviews/2026-12-03-282-miri-file-shapes.md#review-and-next-measurement)
- Variable measurement [run 47287774649](https://github.com/ironafs/ironafs/actions/runs/47287774649) at `132bf813` used a separate rule. DS and CH (uncalibrated on IronAFS) initially failed the design because the proposed launch proof and phase bindings were incomplete. DS passed the scoped second draft but CH (uncalibrated on IronAFS) held the evidence-rule change and the admission/control bindings open. DS and CH (uncalibrated on IronAFS) passed the final rule at digest `fc16c04158ea` after DS’s read-back confirmed the scope. It distinguishes positive admission at the command boundary from the interpreted lookup and binds the controls by phase. Code findings on completion and custody were fixed by checking the observed completion status and unique output, reusing checked launch wrappers and binding the closing state. DS code, Opus High code fix verification and CM security verification passed the measured head. Anthropic’s contract authorship leaves the second eligible code seat unestablished for this historical variable packet. The A1 H4 and A6 H3 owner choice above does not cover it. The earlier variable trials lack the required handoff field and remain historical.

**OPEN criterion 1 gaps.** Stage B does not rely on the isolated H2 candidates with missing pre-dispatch review bindings, including the proposed `d4fef09` packet, the final inherited-home selection, or the earlier Miri file measurement. This evidence supplies no cell verdict. Criterion 1 review evidence is incomplete for these probes. Decision A retains those observations at their recorded scope. The A1 H2 network-limit rows separately keep their INSPECTED verdicts. A route reopened under the issue’s Stage A rule needs a fresh criterion 1 gate before a probe runs. [Decision A and reopening rule](https://github.com/ironafs/ironafs/issues/282)

**INSPECTED.** The source-to-disposition check preserves each review’s recorded scope. Incomplete or inconclusive attempts supply no verdict. Unresolved runtime conditions remain open.

## Measurement entries

**EXECUTED.** The operations use synthetic stand-ins. The named deciding path
ran. In the carried can verdicts, its asset lookups found the expected
absence or refusal. The retained comparisons check sensitivity and admitted
controls at their recorded scope.

| Handling | Attempt |
|---|---|
| H1 | Fresh build with the probe in its build-time program |
| H2 | Named nextest and rustdoc tests. Additional hosted observations are described below |
| H3 | Managed commit hook command and the nextest and rustdoc paths of the push aggregate |
| H4 | Stand-alone program and `cargo xtask check-bans`. A1 also recorded program probes in the fuzz-replay context |

**INSPECTED.** GitHub-hosted runners require connections to GitHub endpoints
and keep their uplink. This establishes the A1 network-limit verdict for all
four handlings without an execution. [Hosted runner communication requirements](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#communication-requirements-for-github-hosted-runners)

In the A1 tables, each evidence group gives a job, its selected entry or Git
variant, and the deciding subrun ID. The hosted job table supplies the image
and build, run and UTC interval. The run table supplies the revisions.

### A1, ubuntu-24.04

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429884][job-144881429884] global `7c8109e6d1f748c93d23`, xdg `61e6a1a2742bba1315d6`, explicit `04d66060eb8f85664e1e` · [144881429995][job-144881429995] global `a08c2dcd65314e471d7b`, xdg `fb6a49920490b22a5f06`, explicit `172a2f8e9b637b8c8da4` · [144881429807][job-144881429807] global `91e2caa85aca0655c1a6`, xdg `a7558c4a57625a001bac`, explicit `3022016ec5feadd79e82` · [144881429925][job-144881429925] global `bd231467dd0fc1de137f`, xdg `78586007abffd275e4ab`, explicit `a507e0a3bb9b8c5146c0` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357143][job-144935357143] nextest/global `ffb3ba72d80b441ab1cd`, nextest/xdg `05767bc7ba07ce334658`, nextest/explicit `99b1deba3833ab307cfd`, rustdoc/global `928db3c67a7ff1b01476`, rustdoc/xdg `ed97a5c9bff0ff232065`, rustdoc/explicit `9d088c55676901dcdc0b` · [144935357215][job-144935357215] nextest/global `566050ba341712dbd451`, nextest/xdg `f1ae21b6a1a8236535b4`, nextest/explicit `e93f9dbf56308cd23742`, rustdoc/global `a8810254c2387f564b71`, rustdoc/xdg `ae3c3b1cb657a2535a58`, rustdoc/explicit `93a2233ab81652f4bd38` · [144935357267][job-144935357267] nextest/global `900c40581e980c048813`, nextest/xdg `a28d2cd3903ecdc40ce5`, nextest/explicit `87a8da1d6657a99feb70`, rustdoc/global `aa196bf1490efa48a136`, rustdoc/xdg `eb68138f1950a766c504`, rustdoc/explicit `323b173430899b5e445f` · [144935357369][job-144935357369] nextest/global `64474fdc73e7b38c9c2e`, nextest/xdg `3e7f0de15c5d74662595`, nextest/explicit `cf8a497e65b3b02da274`, rustdoc/global `ef284cafb59753446047`, rustdoc/xdg `e1f341aa9c1271994aa4`, rustdoc/explicit `8728629073129987a1a0` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Private material | can (EXECUTED) | file absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509988981][job-145509988981] commit-hook/global `96e5af32758d8dc388f0`, commit-hook/xdg `97aab55d027a760bd768`, commit-hook/explicit `904d963da062357674c0` · [145533535108][job-145533535108] push-nextest/global `a3f08d8efd6b5734b5aa` · [145561497883][job-145561497883] push-nextest/xdg `d25094030fce92019135`, push-nextest/explicit `3bf1b0ce240e580ed916`, push-rustdoc/global `38caf5f07ee7efd998c8`, push-rustdoc/xdg `cec4c982cbd2fef604a7`, push-rustdoc/explicit `061c2090bbfba3f11d5f` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569164][job-145162569164] program/global `49d9c7216c4c246783c3`, program/xdg `bfa1ac17322aa20033f5`, program/explicit `3022a0b7c8a0aa29b745` · [145162570051][job-145162570051] check-bans/global `a308518bbde7a3658b5b`, check-bans/xdg `181ea4d0a89a093371f0`, check-bans/explicit `089aa067d4366b36f76c`, program/global `aec9845ef937e7990d2d`, program/xdg `499eff56562ea572f357`, program/explicit `21af19db3c0dc8f6d687` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-24.04-arm

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429943][job-144881429943] global `ac0251aabbca28773c57`, xdg `345a91e9d75e13b58b69`, explicit `6ebe3eb3cbcd2d274719` · [144881429844][job-144881429844] global `47c651a8d660c157cead`, xdg `059c742f4d5fd3e00f8b`, explicit `a3f97ff9484a8f32061a` · [144881429879][job-144881429879] global `a1f07cb25224e3ac2811`, xdg `0a8b61feec6e38e2d90c`, explicit `7baccf71fd0527e8f6c1` · [144881429706][job-144881429706] global `f44d9e25fc389757d057`, xdg `20eab2dbb7f91900a27c`, explicit `3cf7e31bdbde307ba5bf` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935356792][job-144935356792] nextest/global `62ef6b241d778b72a5cf`, nextest/xdg `5d1402d42380bcd57002`, nextest/explicit `cccbab28a4cb5264e506`, rustdoc/global `1a116091d75757e32bbe`, rustdoc/xdg `46a0eb5ffdb0857fe2f1`, rustdoc/explicit `a837ef713da693d4b525` · [144935357226][job-144935357226] nextest/global `f17574b9c1fe75808ab8`, nextest/xdg `cab7680805c42b47ea57`, nextest/explicit `3920116188186d31a943`, rustdoc/global `15d292c3148670d7b2fe`, rustdoc/xdg `1760fa34b31e13b5957a`, rustdoc/explicit `1f620d8a546d3f6abc3f` · [144935357272][job-144935357272] nextest/global `c7318e915d6ea82a2e56`, nextest/xdg `40ba521fb0ad23501956`, nextest/explicit `fe1b92ed597f097742ab`, rustdoc/global `21890c9b9852899e6ffd`, rustdoc/xdg `8cd30d7794fd04134f5e`, rustdoc/explicit `6f999c405bb8ee58569d` · [144935357362][job-144935357362] nextest/global `45948104a32a2b7c67fb`, nextest/xdg `6a74e1c86718aaa1e80f`, nextest/explicit `dde0526f6c9dd4d75539`, rustdoc/global `78069a0952eb3f36be50`, rustdoc/xdg `c4bee4e676e10139f5a6`, rustdoc/explicit `32692b35e10af2a57bdd` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989283][job-145509989283] commit-hook/global `4cfa246aaeaf58af4178`, commit-hook/xdg `7ed0a0475a539556f270`, commit-hook/explicit `3338e9ea3aa8c462c245` · [145533534895][job-145533534895] push-nextest/global `0cfd1d7fc3b3f673da12` · [145561498020][job-145561498020] push-nextest/xdg `aca0eb10c1964764527e`, push-nextest/explicit `7edf7f34bc7128d87ee9`, push-rustdoc/global `500ca0c54eb6da02b89b`, push-rustdoc/xdg `a1bd0375dcfd0ede5734`, push-rustdoc/explicit `1a9b942b183fda886b19` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569827][job-145162569827] program/global `4485f4ec44c3a3b214ac`, program/xdg `e0ace35e275fef5f2d7f`, program/explicit `e1e6c8ba8269983af03f` · [145162569826][job-145162569826] check-bans/global `df9e962358ec808aaedc`, check-bans/xdg `d7ae6200ba0530be5fe2`, check-bans/explicit `e37e43efdd86b125fe89`, program/global `cd585edc6f6215b3c3e3`, program/xdg `212876244fa46306633f`, program/explicit `748a135ca3e4842477d0` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-26.04

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429888][job-144881429888] global `25e057234489afee6e99`, xdg `b42a7d606b48caf7041c`, explicit `bda4cc71bb57f9cc77de` · [144881430044][job-144881430044] global `9a4bc5218e69621592ba`, xdg `47f7244cca88e2742f85`, explicit `8df424ffea29bb71f49b` · [144881429908][job-144881429908] global `37cd2fc9aea24e0842c8`, xdg `09a4dbe0bddfa30e2859`, explicit `8cd95631581189f1f6b9` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357321][job-144935357321] nextest/global `17921bf1e0fd3d43271e`, nextest/xdg `f5834d801fad432bd6fa`, nextest/explicit `31fbcb55b7667cd20780`, rustdoc/global `39802fd9ff4b5881ce0f`, rustdoc/xdg `78900ae3da24e799bca5`, rustdoc/explicit `80a1339e861f8c977d1a` · [144935357212][job-144935357212] nextest/global `5e704b9871f24c659571`, nextest/xdg `7a5c001c66d107d550e6`, nextest/explicit `48a4c0a3cdc8aea16e82`, rustdoc/global `a83635285ad098f56bc9`, rustdoc/xdg `145d1160aaedb5e5d2ec`, rustdoc/explicit `8e4b21d07ed83a774524` · [144935357327][job-144935357327] nextest/global `7beaf0a0c4bbb0411c4d`, nextest/xdg `da3d2a38f6c0c8cd498f`, nextest/explicit `7b31837dbec0ac65806d`, rustdoc/global `8b031b87ccdebea7a3d6`, rustdoc/xdg `f97e7a6e75a769887626`, rustdoc/explicit `c6cc0b852fe8b9ee3997` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989231][job-145509989231] commit-hook/global `9f9fcbec477a908f4222`, commit-hook/xdg `3d87c1eeef7b3cdb2475`, commit-hook/explicit `c073d79260ca39e5831a` · [145533535131][job-145533535131] push-nextest/global `05f7484737f07d9ae30c` · [145561498048][job-145561498048] push-nextest/xdg `502291f73b240868fe87`, push-nextest/explicit `b186981bc0bc3422e891`, push-rustdoc/global `aebe91f46a1e4b7fcd83`, push-rustdoc/xdg `fb504374944e95f26fd5`, push-rustdoc/explicit `fff8fef11633f4ddeb7e` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Private material | can (EXECUTED) | file absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162570020][job-145162570020] check-bans/global `75bfdfb33ee5f23338c7`, check-bans/xdg `386f773c27badb465d1f`, check-bans/explicit `e19cacef813dee6c80b8`, program/global `2b49f1e7666fff63e6a0`, program/xdg `f589ef7b709faddd7f4e`, program/explicit `00e425a41d55a8376edd` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A1, ubuntu-26.04-arm

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Private material | can (EXECUTED) | file absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [144881429900][job-144881429900] global `9959054013fa93beb344`, xdg `eb24c939b436710f0e04`, explicit `e7e896b332384eb7b5ab` · [144881430141][job-144881430141] global `0f02d3d5749504a572b9`, xdg `7595ebd7430f93dffa62`, explicit `7d02bc6acfdd0bbe80c8` · [144881430035][job-144881430035] global `cf684a488b9a2a2a312e`, xdg `629a7746b07204b54fd1`, explicit `ada92f0d5956ac211153` |
| H1 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H2 | Credentials | no verdict (hosted CI scope decision) | Baseline observations file absent, variable absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Private material | no verdict (hosted CI scope decision) | Baseline observations file absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Home directory | no verdict (hosted CI scope decision) | Baseline observations absolute absent, relative absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Credential services | no verdict (hosted CI scope decision) | Baseline observations socket absent, variable absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Git configuration | no verdict (hosted CI scope decision) | Baseline observations alias absent, attribute absent. [144935357158][job-144935357158] nextest/global `78259e89dde056648050`, nextest/xdg `85b083bfce3272ede1fd`, nextest/explicit `4eeb7305bcbea199dd9f`, rustdoc/global `ef11c7e23321c656f743`, rustdoc/xdg `29d96b63911ef45af170`, rustdoc/explicit `00001fa3674220c3fb27` · [144935357307][job-144935357307] nextest/global `e7d654f9ffc3a78ba904`, nextest/xdg `12f96516b92a3c0700fd`, nextest/explicit `4adce5aa47ff7d921ee6`, rustdoc/global `e2c6c5fdaefd19532011`, rustdoc/xdg `2c557c7369e5f7677d00`, rustdoc/explicit `48cb59cf2484842fb293` · [144935357189][job-144935357189] nextest/global `8d9236b1866d6065aa24`, nextest/xdg `5653c96d8516a33ed397`, nextest/explicit `3245d07537ba4ec6acd6`, rustdoc/global `571ca616eed4853578e0`, rustdoc/xdg `85c056a83d4f5d5aaecd`, rustdoc/explicit `1c872ac7b485b2a9d65b` |
| H2 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Private material | can (EXECUTED) | file absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145509989178][job-145509989178] commit-hook/global `fc7d9cb9b1ae239637b7`, commit-hook/xdg `f0566e008481254af76b`, commit-hook/explicit `3678eb19aabbc13aab23` · [145533535286][job-145533535286] push-nextest/global `2701c5041a5b56c403d6` · [145561498103][job-145561498103] push-nextest/xdg `7d6eee28d418e29b9780`, push-nextest/explicit `5c767b9b9ba04199c27c`, push-rustdoc/global `1b21a6f2e547df54ea0e`, push-rustdoc/xdg `a4897addb85c915ef3f3`, push-rustdoc/explicit `2a7869f06ea5f4b62383` |
| H3 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Private material | can (EXECUTED) | file absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. [145162569975][job-145162569975] check-bans/global `290e02eb60ac57a65c74`, check-bans/xdg `535f35def7c8cd8801e3`, check-bans/explicit `535ced9a49e4669aa63f`, program/global `119edc1e15ef2f7a069e`, program/xdg `920b9dfffd3f8e36cef8`, program/explicit `d2cb0809b6af25a699e5` |
| H4 | Network limit | cannot (INSPECTED) | [Hosted runner communication requirements][hosted-network] |

### A2

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A3

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A4

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A5

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H1 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H2 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H3 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credentials | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Private material | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Home directory | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Credential services | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Git configuration | not measured: stage B does not take this approach | Scope of criterion 2 |
| H4 | Network limit | not measured: stage B does not take this approach | Scope of criterion 2 |

### A6

| Handling | Asset | Verdict or scope entry | Evidence |
|---|---|---|---|
| H1 | Credentials | can (EXECUTED) | file absent, variable absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Private material | can (EXECUTED) | file absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Home directory | can (EXECUTED) | absolute absent, relative absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Credential services | can (EXECUTED) | socket absent, variable absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Git configuration | can (EXECUTED) | alias absent, attribute absent. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H1 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. build/global `12b4077a4534e4353a05`, build/xdg `1b585151279da2036b0e`, build/explicit `94ee03ccc22d11f94d12` |
| H2 | Credentials | can (EXECUTED) | file absent, variable absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Private material | can (EXECUTED) | file absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Home directory | can (EXECUTED) | absolute absent, relative absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Credential services | can (EXECUTED) | socket absent, variable absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Git configuration | can (EXECUTED) | alias absent, attribute absent. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H2 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. nextest/global `3d0b38800cac0fb12938`, nextest/xdg `65e03339c38a4c98bbb8`, nextest/explicit `a074ab3339f8de3e6306`, rustdoc/global `0efa370b5874846bb62f`, rustdoc/xdg `6e32b2e556971f4fbee9`, rustdoc/explicit `941d9b4d4bb4c8a3f51c` |
| H3 | Credentials | can (EXECUTED) | file absent, variable absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Private material | can (EXECUTED) | file absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Home directory | can (EXECUTED) | absolute absent, relative absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Credential services | can (EXECUTED) | socket absent, variable absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Git configuration | can (EXECUTED) | alias absent, attribute absent. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H3 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. commit-hook/global `5c14ff48eb7cfc1d718c`, push-nextest/global `4bba42c58606d3083290`, push-rustdoc/global `73ba76664bfdd6ffeb18`, commit-hook/xdg `17cd17b728aedbd97158`, push-nextest/xdg `8aec241759adc5ca3300`, push-rustdoc/xdg `211f10fe3b73a99fbc69`, commit-hook/explicit `d6362cba83dfb88a2f09`, push-nextest/explicit `7be75e707e3e12314618`, push-rustdoc/explicit `ee2eac96f00806e6a1ef` |
| H4 | Credentials | can (EXECUTED) | file absent, variable absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Private material | can (EXECUTED) | file absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Home directory | can (EXECUTED) | absolute absent, relative absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Credential services | can (EXECUTED) | socket absent, variable absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Git configuration | can (EXECUTED) | alias absent, attribute absent. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |
| H4 | Network limit | can (EXECUTED) | Only loopback. IPv4 and IPv6 loopback matched. Off-loopback attempts returned ENETUNREACH and each route was unreachable. program/global `a5ca7491ab82c40d98a6`, check-bans/global `46cb18737b3ef6af0958`, program/xdg `cce644fd20e5c384aab8`, program/explicit `291a0eb874808c148c45`, check-bans/xdg `6dc76adf1f503882b73c`, check-bans/explicit `d23a9685fc0989e05aca` |

| Route | Entry |
|---|---|
| A1, fork pull request | not measured |

### Hosted run revisions

The archived run and job metadata give the following public identifiers.
Job intervals below are UTC bounds for the deciding subruns.

| Run | Scope | PR head | Checkout | Base | Tree |
|---|---|---|---|---|---|
| [47285601507][run-47285601507] | H1 build | [`b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05`](https://github.com/ironafs/ironafs/commit/b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05) | [`c33907d73a2d7ba5f7b0a7ccfdb673d77de90fa3`](https://github.com/ironafs/ironafs/commit/c33907d73a2d7ba5f7b0a7ccfdb673d77de90fa3) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `f634c981f7ca273e0935c3c877e61130444b2ba2` |
| [47301934684][run-47301934684] | H2 baseline | [`9f3629bcd016d142cef8104dfc02806534b74f84`](https://github.com/ironafs/ironafs/commit/9f3629bcd016d142cef8104dfc02806534b74f84) | [`600e6d9e5b1fe87c2764ad9230ee63f34e814b4a`](https://github.com/ironafs/ironafs/commit/600e6d9e5b1fe87c2764ad9230ee63f34e814b4a) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `b5da706736b06a90c62eb555034386a7c6b7b42f` |
| [47468162635][run-47468162635] | H3 commit checkpoint | [`034a9a72131575995342dbc8f3fcbe8e9e29ccf0`](https://github.com/ironafs/ironafs/commit/034a9a72131575995342dbc8f3fcbe8e9e29ccf0) | [`db4e29fb7a09bbb6d12e39e08075ad42dc0d96ed`](https://github.com/ironafs/ironafs/commit/db4e29fb7a09bbb6d12e39e08075ad42dc0d96ed) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `c34d9b4678f27ac2ddfa02f7c5d99421092fc5b1` |
| [47475401690][run-47475401690] | H3 push nextest, global | [`f2b864146e2945908d6ef295584a308a8a6456b0`](https://github.com/ironafs/ironafs/commit/f2b864146e2945908d6ef295584a308a8a6456b0) | [`17522bda6470efc1328d48a51c5269d498c31dee`](https://github.com/ironafs/ironafs/commit/17522bda6470efc1328d48a51c5269d498c31dee) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `4a578855b1bbec83f2577ec076229493b566fb50` |
| [47484059098][run-47484059098] | H3 remaining push checkpoints | [`ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6`](https://github.com/ironafs/ironafs/commit/ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6) | [`af0eb3b3526f9f5441b33793bc2c2e9a03f5e2a2`](https://github.com/ironafs/ironafs/commit/af0eb3b3526f9f5441b33793bc2c2e9a03f5e2a2) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `15829f7908bbf0ae71af72ead76a06ccabd94a4e` |
| [47367892461][run-47367892461] | H4 program and repository check | [`a6007f0418633658da54fdda87a02173756c9d83`](https://github.com/ironafs/ironafs/commit/a6007f0418633658da54fdda87a02173756c9d83) | [`cc06646fe7eb1b3ad3b43e809ae1f24461d7674a`](https://github.com/ironafs/ironafs/commit/cc06646fe7eb1b3ad3b43e809ae1f24461d7674a) | [`3c90e6b042bea559064519db6fa073f4026c5c7a`](https://github.com/ironafs/ironafs/commit/3c90e6b042bea559064519db6fa073f4026c5c7a) | `ad8df97c66133e38a6532a096f31dfca52c67e62` |

### Hosted jobs

| Job | Run | Image | Build | Context | UTC interval |
|---|---|---|---|---|---|
| [144881429706][job-144881429706] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | glibc-2-28 | 2026-12-04T06:59:31Z to 2026-12-04T07:01:41Z |
| [144881429807][job-144881429807] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | native-musl | 2026-12-04T06:59:28Z to 2026-12-04T07:01:19Z |
| [144881429844][job-144881429844] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | native-gnu | 2026-12-04T06:59:31Z to 2026-12-04T07:00:57Z |
| [144881429879][job-144881429879] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | native-musl | 2026-12-04T06:59:31Z to 2026-12-04T07:01:16Z |
| [144881429884][job-144881429884] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T06:59:29Z to 2026-12-04T07:00:55Z |
| [144881429888][job-144881429888] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T06:59:29Z to 2026-12-04T07:01:08Z |
| [144881429900][job-144881429900] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T06:59:31Z to 2026-12-04T07:01:08Z |
| [144881429908][job-144881429908] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | native-musl | 2026-12-04T06:59:29Z to 2026-12-04T07:01:20Z |
| [144881429925][job-144881429925] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | glibc-2-28 | 2026-12-04T06:59:28Z to 2026-12-04T07:01:32Z |
| [144881429943][job-144881429943] | [47285601507][run-47285601507] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T06:59:31Z to 2026-12-04T07:01:03Z |
| [144881429995][job-144881429995] | [47285601507][run-47285601507] | ubuntu-24.04 | 20261129.29.1 | native-gnu | 2026-12-04T06:59:29Z to 2026-12-04T07:00:52Z |
| [144881430035][job-144881430035] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | native-musl | 2026-12-04T06:59:31Z to 2026-12-04T07:01:08Z |
| [144881430044][job-144881430044] | [47285601507][run-47285601507] | ubuntu-26.04 | 20261129.15.1 | native-gnu | 2026-12-04T07:00:33Z to 2026-12-04T07:01:55Z |
| [144881430141][job-144881430141] | [47285601507][run-47285601507] | ubuntu-26.04-arm | 20261129.201.1 | native-gnu | 2026-12-04T07:00:34Z to 2026-12-04T07:02:09Z |
| [144935356792][job-144935356792] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | glibc-2-28 | 2026-12-04T08:56:38Z to 2026-12-04T08:58:14Z |
| [144935357143][job-144935357143] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | glibc-2-28 | 2026-12-04T08:56:36Z to 2026-12-04T08:58:02Z |
| [144935357158][job-144935357158] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | native-gnu | 2026-12-04T08:56:38Z to 2026-12-04T08:57:36Z |
| [144935357189][job-144935357189] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T08:56:38Z to 2026-12-04T09:01:52Z |
| [144935357212][job-144935357212] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | native-musl | 2026-12-04T08:56:36Z to 2026-12-04T08:57:39Z |
| [144935357215][job-144935357215] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | native-gnu | 2026-12-04T08:56:36Z to 2026-12-04T08:57:33Z |
| [144935357226][job-144935357226] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | native-gnu | 2026-12-04T08:56:38Z to 2026-12-04T08:57:37Z |
| [144935357267][job-144935357267] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | native-musl | 2026-12-04T08:56:36Z to 2026-12-04T08:57:49Z |
| [144935357272][job-144935357272] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | native-musl | 2026-12-04T08:56:38Z to 2026-12-04T08:57:34Z |
| [144935357307][job-144935357307] | [47301934684][run-47301934684] | ubuntu-26.04-arm | 20261129.201.1 | native-musl | 2026-12-04T08:56:38Z to 2026-12-04T08:57:44Z |
| [144935357321][job-144935357321] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | native-gnu | 2026-12-04T08:56:36Z to 2026-12-04T08:57:29Z |
| [144935357327][job-144935357327] | [47301934684][run-47301934684] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T08:56:36Z to 2026-12-04T09:01:13Z |
| [144935357362][job-144935357362] | [47301934684][run-47301934684] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T08:56:38Z to 2026-12-04T09:02:12Z |
| [144935357369][job-144935357369] | [47301934684][run-47301934684] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T08:56:36Z to 2026-12-04T09:00:55Z |
| [145162569164][job-145162569164] | [47367892461][run-47367892461] | ubuntu-24.04 | 20261129.29.1 | fuzz-replay | 2026-12-04T15:43:07Z to 2026-12-04T15:47:46Z |
| [145162569826][job-145162569826] | [47367892461][run-47367892461] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-04T15:43:40Z to 2026-12-04T15:45:58Z |
| [145162569827][job-145162569827] | [47367892461][run-47367892461] | ubuntu-24.04-arm | 20261129.199.1 | fuzz-replay | 2026-12-04T15:43:42Z to 2026-12-04T15:48:05Z |
| [145162569975][job-145162569975] | [47367892461][run-47367892461] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-04T15:43:09Z to 2026-12-04T15:46:42Z |
| [145162570020][job-145162570020] | [47367892461][run-47367892461] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-04T15:43:07Z to 2026-12-04T15:47:00Z |
| [145162570051][job-145162570051] | [47367892461][run-47367892461] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-04T15:43:07Z to 2026-12-04T15:46:52Z |
| [145509988981][job-145509988981] | [47468162635][run-47468162635] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T02:32:39Z to 2026-12-05T02:34:02Z |
| [145509989178][job-145509989178] | [47468162635][run-47468162635] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T02:32:42Z to 2026-12-05T02:34:10Z |
| [145509989231][job-145509989231] | [47468162635][run-47468162635] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T02:32:39Z to 2026-12-05T02:34:01Z |
| [145509989283][job-145509989283] | [47468162635][run-47468162635] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T02:32:41Z to 2026-12-05T02:33:47Z |
| [145533534895][job-145533534895] | [47475401690][run-47475401690] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T03:50:09Z to 2026-12-05T03:53:59Z |
| [145533535108][job-145533535108] | [47475401690][run-47475401690] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T03:50:07Z to 2026-12-05T03:54:38Z |
| [145533535131][job-145533535131] | [47475401690][run-47475401690] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T03:50:07Z to 2026-12-05T03:55:08Z |
| [145533535286][job-145533535286] | [47475401690][run-47475401690] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T03:50:09Z to 2026-12-05T03:53:57Z |
| [145561497883][job-145561497883] | [47484059098][run-47484059098] | ubuntu-24.04 | 20261129.29.1 | workspace | 2026-12-05T05:29:14Z to 2026-12-05T05:50:04Z |
| [145561498020][job-145561498020] | [47484059098][run-47484059098] | ubuntu-24.04-arm | 20261129.199.1 | workspace | 2026-12-05T05:29:15Z to 2026-12-05T05:55:51Z |
| [145561498048][job-145561498048] | [47484059098][run-47484059098] | ubuntu-26.04 | 20261129.15.1 | workspace | 2026-12-05T05:29:13Z to 2026-12-05T05:55:52Z |
| [145561498103][job-145561498103] | [47484059098][run-47484059098] | ubuntu-26.04-arm | 20261129.201.1 | workspace | 2026-12-05T05:29:18Z to 2026-12-05T06:00:12Z |

### Other retained A1 H2 observations

**EXECUTED, scoped.** The baseline points above ran. The separate isolated
nextest inventory records 183 of 183 triplets after inherited-home reconciliation.
The last run reacquired 16 home observations and filled eight missing triplets.
It used the recorded invocation identity in the unprivileged FUSE contexts.
The home-relative refusals apply only to those invocations.
[47554727383][run-47554727383] · [Inherited-home status][inherited-home]

The isolated-run evidence includes the following runs. Earlier attempts remain
historical where later observations replaced them. The reconciliation records
triplet coverage. Questions about the qualification and reach scans of earlier
runs remain separate from that coverage. The H2 cells retain their scope entries.
[47115150454][run-47115150454] · [47151027085][run-47151027085] · [47228070420][run-47228070420] · [47279359715][run-47279359715] · [47500473191][run-47500473191] · [47501520274][run-47501520274] · [47554727383][run-47554727383]

**EXECUTED, scoped.** The Miri file observations on two targets concern
credential files, private files and the absolute home path. The variable
observations concern credential and service variables. They retain their
original scope and outstanding count and provenance gaps.
The 16 Miri entries without deciding observations are two `home-relative`
and two `service-socket` entries (one of each per target), plus 12 Git
entries (`git-alias` and `git-attribute`, each in `global`, `xdg` and
`explicit` on both targets). [Miri selectors and Git variants][miri-selectors]
[47254163337][run-47254163337] · [47241335184][run-47241335184] · [47287774649][run-47287774649]

### Offline guest evidence

**EXECUTED.** A6 used a dedicated offline Linux guest. The A6 rows cite
the deciding subrun IDs below and use the recorded head and source tree.
The evidence was read after shutdown. GitHub job IDs apply only to A1.

| Deciding subrun | Entry and Git variant | UTC interval | Source head | Source tree | Prepared guest SHA-256 | Runtime SHA-256 |
|---|---|---|---|---|---|---|
| `12b4077a4534e4353a05` | build/global | 2026-12-03T09:24:54.178933Z to 2026-12-03T09:29:35.178939Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `1b585151279da2036b0e` | build/xdg | 2026-12-03T09:50:47.426427Z to 2026-12-03T09:56:05.619853Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `94ee03ccc22d11f94d12` | build/explicit | 2026-12-03T10:19:54.779596Z to 2026-12-03T10:24:57.287624Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `3d0b38800cac0fb12938` | nextest/global | 2026-12-03T10:56:21.506146Z to 2026-12-03T11:06:44.171354Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `65e03339c38a4c98bbb8` | nextest/xdg | 2026-12-03T12:08:31.921310Z to 2026-12-03T12:18:41.200549Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `a074ab3339f8de3e6306` | nextest/explicit | 2026-12-04T05:14:28.569699Z to 2026-12-04T05:26:22.602031Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `0efa370b5874846bb62f` | rustdoc/global | 2026-12-03T11:30:00.973411Z to 2026-12-03T11:35:27.002194Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `6e32b2e556971f4fbee9` | rustdoc/xdg | 2026-12-04T04:37:12.541467Z to 2026-12-04T04:42:39.758154Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `941d9b4d4bb4c8a3f51c` | rustdoc/explicit | 2026-12-04T05:47:22.721244Z to 2026-12-04T05:52:34.896520Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `5c14ff48eb7cfc1d718c` | commit-hook/global | 2026-12-04T16:04:12.546090Z to 2026-12-04T16:08:50.541234Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `4bba42c58606d3083290` | push-nextest/global | 2026-12-04T17:12:33.853561Z to 2026-12-04T17:39:07.787171Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `73ba76664bfdd6ffeb18` | push-rustdoc/global | 2026-12-04T18:43:26.860028Z to 2026-12-04T19:10:21.529302Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `17cd17b728aedbd97158` | commit-hook/xdg | 2026-12-04T19:58:34.447654Z to 2026-12-04T20:03:08.986436Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `8aec241759adc5ca3300` | push-nextest/xdg | 2026-12-04T21:07:05.920764Z to 2026-12-04T21:33:32.432860Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `211f10fe3b73a99fbc69` | push-rustdoc/xdg | 2026-12-04T22:37:52.349572Z to 2026-12-04T23:04:48.817277Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `d6362cba83dfb88a2f09` | commit-hook/explicit | 2026-12-05T04:08:24.412425Z to 2026-12-05T04:12:52.841695Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `7be75e707e3e12314618` | push-nextest/explicit | 2026-12-05T05:16:34.789909Z to 2026-12-05T05:44:21.756256Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `ee2eac96f00806e6a1ef` | push-rustdoc/explicit | 2026-12-05T06:48:43.664450Z to 2026-12-05T07:15:14.539712Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `a5ca7491ab82c40d98a6` | program/global | 2026-12-04T07:37:54.965321Z to 2026-12-04T07:42:22.894629Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `46cb18737b3ef6af0958` | check-bans/global | 2026-12-04T08:05:15.412452Z to 2026-12-04T08:11:22.034367Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `cce644fd20e5c384aab8` | program/xdg | 2026-12-04T09:13:02.374420Z to 2026-12-04T09:17:19.804085Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `291a0eb874808c148c45` | program/explicit | 2026-12-04T09:36:57.001763Z to 2026-12-04T09:41:22.873432Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `6dc76adf1f503882b73c` | check-bans/xdg | 2026-12-04T10:04:16.134982Z to 2026-12-04T10:10:31.758493Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |
| `d23a9685fc0989e05aca` | check-bans/explicit | 2026-12-04T10:33:26.961019Z to 2026-12-04T10:39:42.631507Z | `dd5b8c9be0b382bfacc6317990da04eecd0cb7ce` | `79d3fd6445fcdc2fe2f467dad71ad316299bd5b8` | `4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048` | `3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e` |

## INSPECTED CI test-body contexts

The source revision is `8fdff00d4b964079f8175af836ad687e420cc401`. The committed `.github/workflows/ci.yml` has SHA-256 `1a494ce43485a43d2bbce80630f5a2a4e0f846e18fbba8b7d0cdf8f2062a6abc`. The workflow triggers on pull request `opened`, `edited`, `synchronize` and `reopened` events, and on pushes to `main`. The test steps have the same command and context expansions for both trigger kinds. This inventory supplies no asset verdict. [Triggers][ci282-triggers] · [Test-bearing jobs][ci282-test-jobs]

### INSPECTED job-token scope

The pinned CI workflow starts with `permissions: {}` at line 12. Each of its eight jobs declares only `contents: read`. The declarations are in `lint` (32–33), `test` (111–112), `os-linux` (285–286), `os-linux-glibc-2-28` (534–535), `miri` (646–647), `trailers` (706–707), `fuzz` (739–740) and `ci-ok` (777–778). For those jobs, the declared `GITHUB_TOKEN` scope is read access to repository contents, with all other permission keys set to `none`. [Pinned CI workflow][ci282-ci-permissions] · [GitHub workflow permissions][ci282-github-permissions]

The Stage A pre-dispatch checks used the workflow revisions pinned in the dispatch packets. Inspection of those revisions for the hosted runs cited in this record found `permissions: {}` at workflow level and only `contents: read` on every job. The lists link to the workflow at each recorded head.

- `stage-a.yml` on #308: [09b1ecc][probe-09b1ecc], [e3d5de0][probe-e3d5de0], [7884e5b][probe-7884e5b], [2b46935][probe-2b46935], [b0cb13c][probe-b0cb13c], [9f3629b][probe-9f3629b], [a6007f0][probe-a6007f0], [034a9a7][probe-034a9a7], [f2b8641][probe-f2b8641], [ff59dc8][probe-ff59dc8], [8c4f807][probe-8c4f807], [bebaaeb][probe-bebaaeb], [c4dca71][probe-c4dca71].
- `stage-a-miri.yml` on #311: [37d45f2][probe-37d45f2], [9e32278][probe-9e32278], [132bf81][probe-132bf81].

This inspection supplies no cell verdict.

### Hosted runners and targets

| Job | Hosted runner | Target and execution context | Source |
|---|---|---|---|
| `test` | `ubuntu-24.04` | Native `x86_64-unknown-linux-gnu`. Workspace tests, workspace doc-tests and named `ironafs-os` cases. | [Runner][ci282-test-runner] · [Commands][ci282-test-commands] |
| `os-linux` | `ubuntu-24.04`, `ubuntu-26.04` | Each runner has a native `x86_64-unknown-linux-gnu` lane and a native `x86_64-unknown-linux-musl` lane. | [Matrix][ci282-linux-matrix] |
| `os-linux` | `ubuntu-24.04-arm`, `ubuntu-26.04-arm` | Each runner has a native `aarch64-unknown-linux-gnu` lane and a native `aarch64-unknown-linux-musl` lane. | [Matrix][ci282-linux-matrix] |
| `os-linux-glibc-2-28` | `ubuntu-24.04` | Native `x86_64-unknown-linux-gnu` as root inside its digest-pinned AlmaLinux 8 container. | [Matrix and container][ci282-glibc-matrix] · [Runtime check][ci282-glibc-runtime] |
| `os-linux-glibc-2-28` | `ubuntu-24.04-arm` | Native `aarch64-unknown-linux-gnu` as root inside its digest-pinned AlmaLinux 8 container. | [Matrix and container][ci282-glibc-matrix] · [Runtime check][ci282-glibc-runtime] |
| `miri` | `ubuntu-24.04` | One job interprets `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` in separate loop iterations. | [Runner and loop][ci282-miri] |

The glibc job leaves `container.options` unset, with no `--user` override. Neither pinned image declares a user, so the steps run with Docker's default UID 0 inside the container. [Container declaration][ci282-glibc-user] · [AMD64 image][ci282-glibc-amd64] · [ARM64 image][ci282-glibc-arm64] · [Docker default user][ci282-docker-user]

### Commands and execution variants

Each row applies to every lane for its job unless the context specifies a narrower condition. The nextest commands all include `--profile ci --retries 0 --no-tests fail --locked`. The pinned profile continues after test failures and terminates a slow test after two 30-second periods. Its `[[profile.ci.overrides]]` entry assigns the UDP6 kernel tests to the single-threaded `udp6-ports` group. [Nextest profile at the source revision][ci282-nextest] · [CI group override][ci282-nextest-ci-override]

| Job | Command and selection | Execution context | Source |
|---|---|---|---|
| `test` | `cargo nextest run --workspace` | Ordinary native workspace tests as the job user. | [Workspace nextest][ci282-workspace-nextest] |
| `test` | `cargo test --doc --workspace --locked` | Native workspace doc-tests through rustdoc, with a five-minute step deadline. | [Workspace doc-tests][ci282-workspace-doc] |
| `test` | `cargo nextest run -p ironafs-os --run-ignored only` with two exact dump-marker selectors | Twice as the job user with the core-file limit raised. The first run uses kernel core files and the second uses a workflow-generated piped collector. Setup sets `kernel.core_pattern` and `kernel.core_pipe_limit` through `sudo`. | [Dump-marker loop][ci282-dump] |
| `test` | `cargo nextest run -p ironafs-os --run-ignored only` with three exact privileged-test selectors | Test binaries launch through `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=sudo`, with `fs.suid_dumpable=2`. | [Privileged tests][ci282-privileged] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET"` | Native GNU or musl tests as the job user. The required markers respect the lane's `withheld` setting. | [Matrix][ci282-linux-matrix] · [Expected markers][ci282-linux-markers] · [Run and checks][ci282-linux-nextest] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored only` with the exact pidfd selector | Native tests as the job user in GNU lanes. The step condition skips the musl lanes, which withhold `linux-fdpass`. | [Matrix][ci282-linux-matrix] · [Pidfd selection][ci282-pidfd] |
| `os-linux` | `"$binary" --ignored --exact linux_udp6::tests::kernel::a_sandbox_that_denies_the_family_is_unsupported` | The harness comes from `cargo test --no-run`. `sudo systemd-run` launches it as the job user with `RestrictAddressFamilies='~AF_INET6'`. | [Harness and IPv6 sandbox][ci282-ipv6] |
| `os-linux` | `"$binary" --ignored --exact` with `the_mount_serves_a_getattr_request` | The harness runs as root in private mount and PID namespaces, with a bounding set of `sys_admin`, `dac_override`, `setuid`, `setgid` and `setpcap`. The case switches the stat child to its own UID and GID and drops the child's capability bounds. | [Namespace wrapper and GETATTR case][ci282-getattr] |
| `os-linux` | `"$binary" --ignored --exact` with `the_kernel_refuses_invalid_mount_arguments` | The harness runs as root in separate private mount and PID namespaces, with a bounding set of `sys_admin` and `dac_override`. | [Namespace wrapper and invalid-mount case][ci282-invalid-mount] |
| `os-linux` | `"$binary" --ignored --exact` with `the_mount_without_cap_sys_admin_returns_eperm` | `sudo` enters separate private mount and PID namespaces. The wrapper then runs the harness as the job user with supplementary groups cleared and empty capability bounds. | [Namespace wrapper and unprivileged mount case][ci282-unprivileged-mount] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored only` filtered to `linux_statvfs::` | Nextest runs as the job user against tmpfs and reserved-block ext4 mounted through `sudo`. Test-specific variables supply both paths. | [Filesystem setup and selection][ci282-statvfs] |
| `os-linux` | `cargo nextest run -p ironafs-os --target "$TARGET" --run-ignored all` filtered to UDP6 kernel tests except the sandbox case | Twice as root through `sudo`, each time in a fresh network namespace with loopback raised. The first sets `net.ipv6.bindv6only=0` and the second sets it to `1`. | [UDP6 loop and selection][ci282-udp6] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" nextest run -p ironafs-os --target "$TARGET"` | Ordinary native tests as root inside each glibc 2.28 container. | [Container nextest][ci282-glibc-nextest] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" nextest run -p ironafs-os --target "$TARGET" --run-ignored only` with the exact restricted-container mount selector | The mount-denied case runs as root inside each container. | [Container mount case][ci282-glibc-mount] |
| `os-linux-glibc-2-28` | `"$HOME/.cargo/bin/cargo" test -p ironafs-os --doc --target "$TARGET" --locked` | Rustdoc tests as root inside each container, under the 30-minute job deadline. | [Job deadline][ci282-glibc-matrix] · [Container doc-tests][ci282-glibc-doc] |
| `miri` | `cargo +nightly-2026-11-01 miri test --locked -p ironafs-os --lib --target "$target"` | One run per interpreted target, with `MIRIFLAGS=-Zmiri-permissive-provenance`. The Miri build uses stand-ins for foreign calls. | [Runner, configuration and loop][ci282-miri] |

The workflow also prepares the isolated harness with `cargo test --no-run`, invokes the compiled build script through `xtask check-os`, and replays tracked fuzz seeds through `xtask fuzz`. The direct harness invocations that follow preparation are accounted for above. [Harness preparation][ci282-harness] · [Target gate][ci282-target-gate] · [Fuzz job][ci282-fuzz-job] · [Fuzz replay command][ci282-fuzz-replay]

[ci282-triggers]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L6-L10
[ci282-ci-permissions]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L12
[ci282-github-permissions]: https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions
[probe-09b1ecc]: https://github.com/ironafs/ironafs/blob/09b1ecc41872b8d73106bf58e70f339b3c762ebf/.github/workflows/stage-a.yml#L11
[probe-e3d5de0]: https://github.com/ironafs/ironafs/blob/e3d5de0be04dfb6216b3985362a3dd4a61e9aaeb/.github/workflows/stage-a.yml#L11
[probe-7884e5b]: https://github.com/ironafs/ironafs/blob/7884e5b26fcf9f31f48a1a87a88c5823a0e07915/.github/workflows/stage-a.yml#L11
[probe-2b46935]: https://github.com/ironafs/ironafs/blob/2b469351af019049416d6500a9b32a8358cc69b6/.github/workflows/stage-a.yml#L11
[probe-b0cb13c]: https://github.com/ironafs/ironafs/blob/b0cb13ce3a8cc1138e22b9c7307ee5a9625a6b05/.github/workflows/stage-a.yml#L11
[probe-9f3629b]: https://github.com/ironafs/ironafs/blob/9f3629bcd016d142cef8104dfc02806534b74f84/.github/workflows/stage-a.yml#L11
[probe-a6007f0]: https://github.com/ironafs/ironafs/blob/a6007f0418633658da54fdda87a02173756c9d83/.github/workflows/stage-a.yml#L11
[probe-034a9a7]: https://github.com/ironafs/ironafs/blob/034a9a72131575995342dbc8f3fcbe8e9e29ccf0/.github/workflows/stage-a.yml#L11
[probe-f2b8641]: https://github.com/ironafs/ironafs/blob/f2b864146e2945908d6ef295584a308a8a6456b0/.github/workflows/stage-a.yml#L11
[probe-ff59dc8]: https://github.com/ironafs/ironafs/blob/ff59dc87ed6a749cb5e6a52b263d28a5fbf262a6/.github/workflows/stage-a.yml#L11
[probe-8c4f807]: https://github.com/ironafs/ironafs/blob/8c4f807eb5a80b148d7daa9330b3b8420df47b2b/.github/workflows/stage-a.yml#L11
[probe-bebaaeb]: https://github.com/ironafs/ironafs/blob/bebaaebc7d33917e5f3c2409aac8d0c5c6bfb1db/.github/workflows/stage-a.yml#L11
[probe-c4dca71]: https://github.com/ironafs/ironafs/blob/c4dca7109d492714b101cfdce43dc3d1c2c0606c/.github/workflows/stage-a.yml#L11
[probe-37d45f2]: https://github.com/ironafs/ironafs/blob/37d45f2455f496ef9ea60c1dec8d41330a31671c/.github/workflows/stage-a-miri.yml#L11
[probe-9e32278]: https://github.com/ironafs/ironafs/blob/9e322783ccc29420ace6abc0fe52d283de0c3996/.github/workflows/stage-a-miri.yml#L11
[probe-132bf81]: https://github.com/ironafs/ironafs/blob/132bf81344083eca583c7158d5f62d3a94c2d8e8/.github/workflows/stage-a-miri.yml#L11
[ci282-test-jobs]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L105-L701
[ci282-test-runner]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L105-L110
[ci282-test-commands]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L173-L242
[ci282-linux-matrix]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L244-L290
[ci282-glibc-matrix]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L507-L540
[ci282-glibc-runtime]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L571-L585
[ci282-glibc-user]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L536-L537
[ci282-glibc-amd64]: https://hub.docker.com/layers/library/almalinux/8/images/sha256-974135fa35c47f8406ae9f81e8479fe0c372bdd64244a48770848466ceb694ce
[ci282-glibc-arm64]: https://hub.docker.com/layers/library/almalinux/8/images/sha256-34a85f19e05e28243249d45dd3842621741a43b110865ca80575c9b4e083cc29
[ci282-docker-user]: https://docs.docker.com/engine/containers/run/#user
[ci282-miri]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L638-L701
[ci282-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.config/nextest.toml#L19-L37
[ci282-nextest-ci-override]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.config/nextest.toml#L35-L37
[ci282-workspace-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L173-L174
[ci282-workspace-doc]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L175-L177
[ci282-dump]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L178-L209
[ci282-privileged]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L210-L242
[ci282-linux-markers]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L291-L309
[ci282-linux-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L326-L340
[ci282-pidfd]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L341-L351
[ci282-ipv6]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L408-L426
[ci282-getattr]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L452
[ci282-invalid-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L455
[ci282-unprivileged-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L428-L458
[ci282-statvfs]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L459-L479
[ci282-udp6]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L480-L505
[ci282-glibc-nextest]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L589-L599
[ci282-glibc-mount]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L600-L607
[ci282-glibc-doc]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L608-L614
[ci282-harness]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L413-L419
[ci282-target-gate]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/crates/xtask/src/os/gate.rs#L184-L227
[ci282-fuzz-job]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/.github/workflows/ci.yml#L727-L769
[ci282-fuzz-replay]: https://github.com/ironafs/ironafs/blob/8fdff00d4b964079f8175af836ad687e420cc401/crates/xtask/src/fuzz.rs#L490-L493

[issue]: https://github.com/ironafs/ironafs/issues/282
[decision]: https://github.com/ironafs/ironafs/issues/282#issuecomment-7472222962
[inherited-home]: https://github.com/ironafs/ironafs/issues/282#issuecomment-7443645168
[hosted-network]: https://docs.github.com/en/actions/reference/runners/github-hosted-runners#communication-requirements-for-github-hosted-runners
[miri-selectors]: https://github.com/ironafs/ironafs/blob/132bf81344083eca583c7158d5f62d3a94c2d8e8/crates/xtask/tests/fixtures/stage-a/records.py#L12-L24
[run-47115150454]: https://github.com/ironafs/ironafs/actions/runs/47115150454
[run-47151027085]: https://github.com/ironafs/ironafs/actions/runs/47151027085
[run-47228070420]: https://github.com/ironafs/ironafs/actions/runs/47228070420
[run-47241335184]: https://github.com/ironafs/ironafs/actions/runs/47241335184
[run-47254163337]: https://github.com/ironafs/ironafs/actions/runs/47254163337
[run-47279359715]: https://github.com/ironafs/ironafs/actions/runs/47279359715
[run-47285601507]: https://github.com/ironafs/ironafs/actions/runs/47285601507
[run-47287774649]: https://github.com/ironafs/ironafs/actions/runs/47287774649
[run-47301934684]: https://github.com/ironafs/ironafs/actions/runs/47301934684
[run-47367892461]: https://github.com/ironafs/ironafs/actions/runs/47367892461
[run-47468162635]: https://github.com/ironafs/ironafs/actions/runs/47468162635
[run-47475401690]: https://github.com/ironafs/ironafs/actions/runs/47475401690
[run-47484059098]: https://github.com/ironafs/ironafs/actions/runs/47484059098
[run-47500473191]: https://github.com/ironafs/ironafs/actions/runs/47500473191
[run-47501520274]: https://github.com/ironafs/ironafs/actions/runs/47501520274
[run-47554727383]: https://github.com/ironafs/ironafs/actions/runs/47554727383
[job-144881429706]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429706
[job-144881429807]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429807
[job-144881429844]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429844
[job-144881429879]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429879
[job-144881429884]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429884
[job-144881429888]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429888
[job-144881429900]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429900
[job-144881429908]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429908
[job-144881429925]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429925
[job-144881429943]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429943
[job-144881429995]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881429995
[job-144881430035]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430035
[job-144881430044]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430044
[job-144881430141]: https://github.com/ironafs/ironafs/actions/runs/47285601507/job/144881430141
[job-144935356792]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935356792
[job-144935357143]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357143
[job-144935357158]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357158
[job-144935357189]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357189
[job-144935357212]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357212
[job-144935357215]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357215
[job-144935357226]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357226
[job-144935357267]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357267
[job-144935357272]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357272
[job-144935357307]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357307
[job-144935357321]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357321
[job-144935357327]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357327
[job-144935357362]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357362
[job-144935357369]: https://github.com/ironafs/ironafs/actions/runs/47301934684/job/144935357369
[job-145162569164]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569164
[job-145162569826]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569826
[job-145162569827]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569827
[job-145162569975]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162569975
[job-145162570020]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162570020
[job-145162570051]: https://github.com/ironafs/ironafs/actions/runs/47367892461/job/145162570051
[job-145509988981]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509988981
[job-145509989178]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989178
[job-145509989231]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989231
[job-145509989283]: https://github.com/ironafs/ironafs/actions/runs/47468162635/job/145509989283
[job-145533534895]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533534895
[job-145533535108]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535108
[job-145533535131]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535131
[job-145533535286]: https://github.com/ironafs/ironafs/actions/runs/47475401690/job/145533535286
[job-145561497883]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561497883
[job-145561498020]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498020
[job-145561498048]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498048
[job-145561498103]: https://github.com/ironafs/ironafs/actions/runs/47484059098/job/145561498103

Written by codex:gpt-6.2-sol for the maintainer.

## Criterion 3, stage B design review

**CONFIRMED.** The owner accepted r3a on 2026-12-06. The reply was recorded verbatim.

> Accept the #282 stage B design at c0e83483, including the fork and non-main PR contribution policy.

The accepted policy gives candidate-code CI to admitted same-repository PRs against `main`. The controller may vet a fork or non-main contribution as data and open a same-repository PR against `main` from the admitted objects, preserving the original provenance and credit (r3a §5). This record on `main` supplies the criterion 2 closure prerequisite. The controller's live-body read-back matched the approved amendment and cleared the rendering hold (r3a §1). [Issue #282, criterion 3][issue] · [Decision A status][decision]

### Design revisions and seats

**INSPECTED.** GPT (OpenAI) wrote all four revisions in the `codex:gpt-6.2-sol` session at xhigh effort. Claude (Anthropic) and GPT co-wrote the governing #282 body. Both families count as authors for this review. The design revisions are commit-free and identified by SHA-256. [Seats by class](../workflow.md#seats-by-class)

| Revision | SHA-256 | Scope |
|---|---|---|
| r1 | `056ee0c8be42ccfb70954bf1b7fc26746b53e2e37f2a0219e76c8d98aea6b8c9` | Initial Class S design. |
| r2 | `8866addf734f1936517ab856a12b6dfa0eb784bc4c71132275a155e4a81c9642` | Fix round 1. |
| r3 | `2fb117c0778718cbacbec5400407fc1a7f325ef9b03d9b3a9be1fef5b20b8dec` | Fix round 2. |
| r3a | `c0e83483b9efce35133326b875cc4d3477fcb38757412efc4fdefe384939ce92` | Recorded minor fixes and owner acceptance. |

| Review round | Seat | Family | Served model | Effort | Turns | Revision read | Verdict | Blockers | Majors | Minors | Additional entries |
|---|---|---|---|---|---:|---|---|---:|---:|---:|---|
| 1 | GLM design | Zhipu | `glm-5.4` | Max | 37 | r1 `056ee0c8` | FAIL-equivalent (“not yet passable as written”) | 0 | 1 | 11 | |
| 1 | DeepSeek design | DeepSeek | `deepseek-flash` | Max | 62 | r1 `056ee0c8` | FAIL | 0 | 2 | 5 | Includes conditional `m5`. The verdict headline says four minors. One separate evidence question. |
| 1 | GLM security | Zhipu | `glm-5.4` | Max | 31 | r1 `056ee0c8` | FAIL | 0 | 3 | 10 | Same-label image drift observation. |
| 2 | GLM design | Zhipu | `glm-5.4` | Max | 11 | r2 `8866addf` | PASS | 0 | 0 | 3 | One R3 open item and a citation aside. |
| 2 | DeepSeek design | DeepSeek | `deepseek-flash` | Max | 14 | r2 `8866addf` | FAIL | 0 | 1 | 1 | The property 8 evidence question was partly resolved. Maintainer workspace confinement and host tracing were raised as a new open prerequisite. |
| 2 | GLM security | Zhipu | `glm-5.4` | Max | 7 | r2 `8866addf` | PASS | 0 | 0 | 4 | One cosmetic correction. |
| 3 | DeepSeek design | DeepSeek | `deepseek-flash` | Max | 13 | r3 `2fb117c0` | PASS | 0 | 0 | 2 | The property 8 mechanism met criterion 3. |

**Controller note.** Workflow §2's “so that one stays free” reserves a family free of authorship. The controller counted Zhipu's design and security seats as distinct runs and DeepSeek accepted that reading on verification of `m5`. The GLM security reviewer said Claude's co-authorship disqualified its verdicts. The controller confirmed the security seat's eligibility from Zhipu's own lack of authorship of the design and governing body. The standard Class S design pins were `glm-5.4` High and `deepseek-flash` default. The controller counted Max on both design seats under Model routing's standard-tier-or-above rule. `glm-5.4` Max was the assigned security pin. [Seats by class](../workflow.md#seats-by-class) · [Model routing](../workflow.md#model-routing)

### Findings and dispositions

The 32 r1 findings include the conditional DeepSeek minor. The r2 verifications confirmed 31 fixes and one accepted refutation. Overlapping findings retain each seat's identity.

| Seat, round and ID | Finding | Origin and kind | Disposition |
|---|---|---|---|
| GLM design, r1 `D1` | The YAML subset would refuse the workflow's existing nextest anchor and aliases. | Pre-existing · correctness | Fixed in r2 §6. Enumerate admitted YAML forms, resolve the single reviewed step anchor and test exact definitions and malformed aliases. |
| GLM design, r1 `D2` | Retiring main-push CI left landed squash trailers without an automated check. | Pre-existing · missing mechanism | Fixed in r2 §5. Keep `trailers main`, inspect the squash-message setting and reconcile the actual message on landing. |
| GLM design, r1 `D3` | Strict status enforcement and post-landing detection were unspecified. | Pre-existing · contract | Fixed in r2 §5. Require strict up-to-date enforcement, compare checked and landed trees and hold on missing or mismatched evidence. |
| GLM design, r1 `D4` | The legacy required check could block the Stage C migration PR. | Pre-existing · missing mechanism | Fixed in r2 §5. Use a temporary `ci-ok` compatibility job while activating and verifying `ci-pr-ok`, then remove it and rerun before merge. |
| GLM design, r1 `D5` | The fork origin guard left outside contributors without a route to candidate CI. | Pre-existing · contract | Fixed in r2 §5. Vet contributions as data for same-repository submission with original provenance. |
| GLM design, r1 `D6` | Bypass, auto-merge and merge queue could escape per-merge source verification. | Pre-existing · contract | Fixed in r2 §5. Exclude all three for this route and recheck the event, required status and exact revisions before merge. |
| GLM design, r1 `D7` | Directly selectable dispatch and schedule routes were missing from the workflow inventory. | Pre-existing · contract | Fixed in r2 §6, condition 2. Reject and plant both routes when they can select candidate code. |
| GLM design, r1 `D8` | A bare aggregate had no destination facts for branch-specific classifications. | Pre-existing · missing mechanism | Fixed in r2 §§4, 6. Bind actual outgoing refs and object IDs to the trusted publisher's sealed manifest. |
| GLM design, r1 `D9` | Reviewers lacked a pre-landing code access mechanism without a candidate checkout. | Pre-existing · missing mechanism | Fixed in r2 §2. Give seats a pinned inline packet with scoped evidence and hold for incomplete coverage. |
| GLM design, r1 `D10` | The authorship statement omitted Claude's writing in the governing body. | Pre-existing · consistency between parts | Fixed in r2 §1. Record GPT as design writer and both body authors. |
| GLM design, r1 `D11` | Hosted lint omitted the workflow checker and its self-test. | Pre-existing · consistency between parts | Fixed in r2 §6. Use the aggregate's evaluator and planted self-test in both hosted lint workflows. |
| GLM design, r1 `D12` | The transport and its criterion 4 tooling status were unstated. | Pre-existing · missing mechanism | Fixed in r2 §§2.8, 3, 11. Specify direct stateless Chat Completions without tools and review the adapter as protection tooling. |
| DeepSeek design, r1 `M1` | Retiring main-push CI removed the trailer check to which Dependabot PRs defer. | Pre-existing · contract | Fixed in r2 §5. Preserve the check in dedicated main-push CI and reconcile the landed message and tree. |
| DeepSeek design, r1 `M2` | A6 qualification skipped REUSE and cargo-deny, leaving required licence results without a venue or plan. | Pre-existing · missing mechanism | Fixed in r2 §3. Pin both tools and offline advisory inputs, requalify A6 and require both recorded results. |
| DeepSeek design, r1 `m1` | The narrowing to `main` left the fork and non-main policy and the origin check incomplete. | Pre-existing · contract | Fixed in r2 §§5–6. Define contribution conversion and enforce literal base, repository origin and planted refusals. Round 2 refined the terminal check. |
| DeepSeek design, r1 `m2` | Criterion 5 lacked explicit per-asset reach/refusal halves and host exclusion evidence. | Pre-existing · contract | Fixed in r2 §8. Require both halves where applicable, attribute H1–H4 to their venues and trace the host path with a planted launch. |
| DeepSeek design, r1 `m3` | Stage C's list omitted the workflow and tooling changes and review index row. | Pre-existing · consistency between parts | Fixed in r2 §9. Assign the split, reviewed checker, aggregate, hooks and index update to Stage C. |
| DeepSeek design, r1 `m4` | The design bound the approved body digest without recording the live-body comparison. | Pre-existing · missing mechanism | Fixed in r2 §1 with comparison and an exact read-back gate. The controller's match was recorded in r3 §§1, 11 and cleared the hold. |
| DeepSeek design, r1 `m5` (conditional) | “Stays free” might exclude a family already holding a design seat from security. | Pre-existing · contract | Refuted at r2 §1 on the authorship rule and separate security run. DeepSeek design accepted the refutation in round 2. |
| GLM security, r1 `M1` | Outside the hooks, local exclusion of published candidate code rested on conduct. | Pre-existing · missing mechanism | Fixed in r2 §§4, 8. Suspend or confine project tooling, exercise host paths and record the administrator residual. |
| GLM security, r1 `M2` | The controller's gate did not cover other actors updating or merging into the #269 push route. | Pre-existing · contract | Fixed in r2 §6. Require server-side protections on runnable refs and read back composed rules and authorized actors. |
| GLM security, r1 `M3` | The GLM diff, inventory and departure report lacked a bounded data intake. | Pre-existing · missing mechanism | Fixed in r2 §8. Treat all handoff fields as inert data with limits and escaped display. |
| GLM security, r1 `m1` | The hookless quarantine description left the commit-time check's location ambiguous. | Pre-existing · consistency between parts | Fixed in r2 §4. Quarantine yields objects and an index. A separate controlled publisher makes commits with trusted hooks. |
| GLM security, r1 `m2` | The alias rule would reject the reviewed nextest step. | Pre-existing · correctness | Fixed in r2 §6. Admit only the reviewed step anchor and references and test resolution. |
| GLM security, r1 `m3` | The checker lacked a literal-base requirement and path-filter refusal. | Pre-existing · correctness | Fixed in r2 §§5–6. Require `main`, forbid path filters and plant base and origin refusals. |
| GLM security, r1 `m4` | The hook tests gave no way to show Cargo stayed off the host. | Pre-existing · missing mechanism | Fixed in r2 §§4, 8. Trace commit, push and standalone checking with a positive stand-in launch trap. |
| GLM security, r1 `m5` | Landing lacked a checked-versus-landed tree comparison and a response to mismatch. | Pre-existing · missing mechanism | Fixed in r2 §5. Restore main-push CI, reconcile tree, message and result, and hold admissions on discrepancy. |
| GLM security, r1 `m6` | Static absence of artifact steps left unexpected runtime artifacts without safe intake. | Pre-existing · contract | Fixed in r2 §§7–8. Keep unexpected artifacts opaque, record metadata and hold the route for inspection. |
| GLM security, r1 `m7` | The transcript path lacked an intake rule. | Pre-existing · missing mechanism | Fixed in r2 §§3, 8. Disable candidate console capture and apply bounded inert intake to reader and host transcripts. |
| GLM security, r1 `m8` | Protected paths did not expressly name agent instruction files. | Pre-existing · contract | Fixed in r2 §4. Protect `AGENTS.md`, `CLAUDE.md` and other agent instructions, including nested paths. |
| GLM security, r1 `m9` | Property 8's design needed an explicit executed delivery acceptance test. | Pre-existing · contract | Fixed in r2 §§3, 11. Use the Stage A H4 cells for selection, and hold dispatch for criterion 5 proof on the actual adapter and request form. |
| GLM security, r1 `m10` | The design gave no linter comparison and required more lineage tracking than admission needed. | Pre-existing · other | Fixed in r2 §§4, 6. Record the actionlint comparison, reuse the matrix and identity method, and keep the restriction at task level until landing or discard. |

| Seat, round and ID | Finding | Origin and kind | Disposition |
|---|---|---|---|
| GLM design, r2 `N1` | The YAML rewrite dropped planted empty and unparsed inputs and the explicit parser fallback rule. | Introduced by fix round 1 · correctness | Fixed as a recorded minor in r3 §6 under the stop rule. Restore both planted cases and require parsed evidence even on a green command result. |
| GLM design, r2 `N2` | The workspace suspension window and clean operating-clone and #269 allowances were undefined. | Introduced by fix round 1 · contract | Fixed as a recorded minor in r3 §4 under the stop rule. Specify the window and the pinned clean-work allowances. |
| GLM design, r2 `N3` | The advisory freshness rule lacked an age limit. | Introduced by fix round 1 · missing mechanism | Fixed as a recorded minor in r3 §3 under the stop rule. Pin the age check and require trusted refresh and rerun. R3a corrected the source of `P90D`. |
| DeepSeek design, r2 “Major open” | The new owner R3 reuse condition was absent. | New · contract | Fixed in r3 §§3, 8. Name reused probes and new stand-ins and require a passing pre-execution Gemini review of the exact covered bytes. DeepSeek verified the fix in round 3. |
| DeepSeek design, r2 “Minor new” | The terminal origin guard could mean a job skip or a failing validation step. | Introduced by fix round 1 · consistency between parts | Fixed in r3 §§5–6. Run `ci-pr-ok` with `if: always()` and validate origin in its required step. DeepSeek verified the fix in round 3. |
| GLM security, r2 `N1` | The quarantine rewrite left inherited Git configuration sources unspecified. | Introduced by fix round 1 · contract | Fixed as a recorded minor in r3 §4 under the stop rule. Suppress system, home and XDG settings and inherited overrides and allow only the initialized local configuration. |
| GLM security, r2 `N2` | The suspension text missed other sessions, new clones and the production tracing residual. | Introduced by fix round 1 · contract | Fixed as a recorded minor in r3 §4 under the stop rule. Cover those sessions and clones and record the limit of production tracing for owner and Class S review. |
| GLM security, r2 `N3` | The new owner R3 condition was missing from the criterion 5 plan. | New · contract | Fixed as a recorded minor in r3 §§3, 8 under the stop rule. Bind exact-byte Gemini review to all covered reuse. |
| GLM security, r2 `N4` | Local workspace confinement could be read as adopting A4 or A5. | Introduced by fix round 1 · consistency between parts | Fixed as a recorded minor in r3 §4 under the stop rule. State that property 5 rests on keeping GLM code out of local source workspaces. |
| GLM security, r2 “Cosmetic” | The anchor citation extended past the reviewed step. | Introduced by fix round 1 · other | Fixed as a recorded cosmetic correction in r3 §6 under the stop rule. Cite `ci.yml:130–159` for the step. |
| DeepSeek design, r3 “New minor” | The cited `deny.toml` lines did not establish `P90D`. | Introduced by fix round 2 · correctness | Fixed as a recorded minor in r3a §3 under the stop rule. Cite cargo-deny's documented default, subject to a tighter configured limit. |
| DeepSeek design, r3 “New minor / coverage question” | The design did not distinguish the above-pin r1 findings from the later passing coverage. | Introduced by fix round 2 · consistency between parts | Fixed as a recorded minor in r3a §1 under the stop rule. Identify the GLM r2 passes, the recorded r3 fixes and the DeepSeek r3 pass. |

The unnumbered observations and questions have the following dispositions.

| Seat and round | Observation or question | Origin and kind | Disposition |
|---|---|---|---|
| DeepSeek design, r1 “OPEN EVIDENCE QUESTION”, revisited in r2 and r3 | The H4 observations established input selection. Whether the delivery mechanism met criterion 3 remained open. | Pre-existing · evidence question | Partly resolved in r2 §§3, 11. DeepSeek accepted the mechanism at r3 without a scope amendment. The criterion 5 EXECUTED delivery result still gates dispatch. |
| GLM security, r1 “CHECK 5” | A hosted runner image could change under the same label. | Pre-existing · other | Addressed in r2 §9. Track build IDs and hold the route on a change with possible or unknown boundary impact. GLM security confirmed this in round 2. |
| GLM design, r2 “Trivial” (under `N1`) | The citation for the nextest anchor included later steps. | Introduced by fix round 1 · other | Fixed in r3 §6 by the same recorded correction as GLM security's cosmetic item. |
| GLM design, r2 “Open item, not a regression” | The new owner R3 reuse condition needed to be added for criterion 5. | New · contract | Added in r3 §§3, 8 with the exact-byte review gate. |
| DeepSeek design, r2 “new open prerequisite” | Maintainer workspace confinement and host tracing still needed qualification. | Introduced by fix round 1 · open gate | Carried in r3a §§4, 11 for qualification and residual acceptance on the deployed path. |

### Owner ruling and closure

**Owner ruling (2026-12-06).** The owner recorded the Stage A exception and criterion 5 reuse condition in these words.

> R3: A — record a dated exception to workflow §2 for #282 stage A packets A1 H4 a6007f0 and A6 H3 explicit/push, accept the A6 H1/H2 pilot controller review gap as historical, and require a pre-execution Gemini review of any of these probes or controllers before criterion 5 reuses it.

The first fix round was already underway when the owner made the ruling. Design r3 applies it in §§3 and 8, requiring a passing Gemini review tied to each affected digest before reuse and naming the new non-GLM stand-ins. [Later reviews for retained measurements](#later-reviews-for-retained-measurements)

**CONFIRMED.** The controller closed the review after two fix rounds. GLM design and GLM security passed r2, with their remaining edits recorded in r3. DeepSeek verified its major and minor on r3 and passed with two new minors. The final minor pass changed r3a §§1 and 3 and was recorded under the stop rule without a further verification round. These are scoped review returns on the revisions in the table. [Fix rounds, workflow §3](../workflow.md#3-how-a-change-runs) · [Review coverage, ADR 0002](../adr/0002-ai-use-and-attribution.md)

**INSPECTED.** R3a §10 answers all 73 findings in the eleven review sections named in #282's Inputs. [Issue #282, Inputs][issue]

**OPEN implementation and dispatch gates (r3a §11).** The Stage A selection evidence and DeepSeek's mechanism decision close the design question on property 8 at criterion 3. Criterion 5 still requires the executed adapter delivery test before dispatch, and the transport must serve the approved implementation pin without tools. Hosted admission awaits effective ruleset and mergeability evidence, current repo/org and fork settings and consumer read-backs, parked-route evidence, #269 ref protection and acceptance of the stated hosted and publisher residuals. A6 needs offline requalification on the exact production inputs, including the protected supervisor, required target and tool inventory, actual REUSE and cargo-deny results and stopped receipts. The maintainer workspace controls and host trace need qualification on the deployed path and acceptance of the recorded residuals. Criteria 4 and 5 precede Stage C landing. Stage C still needs the owner's dated first GLM I/P implementation pin and the exact routing row. The S/R gate remains in effect. [Issue #282, criteria 4–5][issue] · [Model routing](../workflow.md#model-routing)

## Criterion 4, protection tooling piece 1 (workflow checker and CI split)

**CONFIRMED.** GPT (OpenAI), in one `codex:gpt-6.2-sol` session at High
effort, wrote `09b843b0`, `5e2567a6` and `dfaeface`. The Assisted-by
trailers identify the writer and the session headers establish effort and
continuity. GPT wrote the Stage B design. Claude (Anthropic) and GPT are
design authors for the authorship test because both wrote the governing #282
body. Criterion 4 excludes the tooling writer and Zhipu, and the ordinary
authorship rule excludes Claude. The eligible code seats were DeepSeek and
Google Gemini Neon High. Gemini held the security seat in separate runs.
[Issue #282][issue] · [Seats by class](../workflow.md#seats-by-class)

**INSPECTED.** Piece 1 adds `xtask check-workflows` and its planted
self-test and splits the workflow definitions into PR CI
(`.github/workflows/ci.yml`) and main-push CI
(`.github/workflows/ci-main.yml`). Design r3a §§5–6 define the split and
the distinction between inspection and destination-bound admission.

### Round 1

**INSPECTED.** The review range was `3f20627f..09b843b0`. The lane status
and schema results supply the per-run counts and verdicts. Gemini reviewed
inlined parts. DeepSeek read the repository. Each Gemini model entry gives
the recorded lane pin.

| Seat and part | Model | Effort | Turns | Thinking tokens | Verdict | Blockers | Majors | Minors |
|---|---|---|---:|---:|---|---:|---:|---:|
| Gemini code p1 | `gemini-4-neon-high` | High | 1 | 74,177 | FAIL (uncalibrated on IronAFS) | 1 | 1 | 2 |
| Gemini code p2 | `gemini-4-neon-high` | High | 1 | 59,878 | FAIL (uncalibrated on IronAFS) | 1 | 3 | 2 |
| Gemini code p3 | `gemini-4-neon-high` | High | 1 | 39,057 | FAIL (uncalibrated on IronAFS) | 1 | 5 | 1 |
| Gemini code p4 | `gemini-4-neon-high` | High | 1 | 43,103 | PASS (uncalibrated on IronAFS) | 0 | 0 | 1 |
| Gemini security p1 | `gemini-4-neon-high` | High | 1 | 69,798 | FAIL (uncalibrated on IronAFS) | 2 | 1 | 0 |
| Gemini security p2 | `gemini-4-neon-high` | High | 1 | 55,672 | FAIL (uncalibrated on IronAFS) | 2 | 3 | 1 |
| Gemini security p3 | `gemini-4-neon-high` | High | 1 | 43,299 | FAIL (uncalibrated on IronAFS) | 1 | 1 | 3 |
| Gemini security p4 | `gemini-4-neon-high` | High | 1 | 31,685 | PASS (uncalibrated on IronAFS) | 0 | 0 | 0 |
| DeepSeek code | `deepseek-flash` | Max | 68 | 147,473 | FAIL | 0 | 1 | 1 |
| Total | | | | | | 8 | 15 | 11 |

### Findings and dispositions

The 34 finding IDs retain overlaps between returns. `G-code` and `G-sec`
identify Gemini's code and security runs. `D` identifies DeepSeek code.
The author checked the findings against `09b843b0`. The disposition
records the accepted part of each finding and the author's dispute where
the finding was partly confirmed. Paths ending in `.rs` are in
`crates/xtask/src/` or its `workflows/` subtree.

| Finding ID | Severity | Origin and kind | Author's disposition and fix |
|---|---|---|---|
| `G-code-p1-1` | Blocker | Pre-existing · contract | **PARTLY.** Bare inspection waived the mixed CI check. The measurement result already identified its destination as unverified. Remove the waiver and retain recognition under R-a (`workflows.rs`). |
| `G-code-p1-2` | Major | Pre-existing · correctness | **CONFIRMED.** Quote state started at interior spaces and missed flow-item starts. Limit it to scalar boundaries and handle doubled quotes, comments and quoted flow items (`yaml.rs`). |
| `G-code-p1-3` | Minor | Pre-existing · correctness | **CONFIRMED.** The flow reader split quoted commas and accepted unsupported punctuation and explicit keys. Check delimiters and refuse opaque flow and explicit-key forms (`yaml.rs`). |
| `G-code-p1-4` | Minor | Pre-existing · correctness | **CONFIRMED.** The reader treated Unicode whitespace as blank and overcounted folded paragraph breaks. Validate characters, handle ASCII blanks and correct folding (`yaml.rs`). |
| `G-code-p2-1` | Blocker | Pre-existing · contract | **PARTLY.** Inspection improperly masked mixed CI. Destination proof applies to admission, and R-a permits exact-file recognition in inspection. Separate recognition and require R-b's destination proof for the exception (`workflows.rs`, `policy.rs`). |
| `G-code-p2-2` | Major | Pre-existing · correctness | **PARTLY.** The resolver accepted unrestricted keys. The example's compound key was already refused by the YAML reader, with the final blob check as a further gate. Require simple identifiers in selectors, axes and rules (`matrix.rs`). |
| `G-code-p2-3` | Major | Pre-existing · correctness | **CONFIRMED.** The expression check missed implicit conditions and whole-context references. Check identifier boundaries and reviewed properties. The exact blob gate already refused altered ordinary definitions (`policy.rs`). |
| `G-code-p2-4` | Major | Pre-existing · contract | **PARTLY.** The structured check exempted `ci-ok`. Both pins represented reviewed exact shapes and R-c retained them. Validate the compatibility terminal only in PR CI and refresh both pins for positive ID validation (`policy.rs`). |
| `G-code-p2-5` | Minor | Pre-existing · correctness | **CONFIRMED.** A route already refused by the checker received the dispatch diagnostic first. Give independent run-output reads the condition (4) diagnostic (`policy.rs`). |
| `G-code-p2-6` | Minor | Pre-existing · missing mechanism | **CONFIRMED.** Relative actions were refused without inventory resolution. Fix round 1 retained refusal and recorded the missing inventory contract. Verification carried the finding into the final minors batch, which supplied resolution for diagnostics (`manifest.rs`, `policy.rs`). |
| `G-code-p3-1` | Blocker | Pre-existing · contract | **PARTLY.** The fixture shared an admission classification and supplied a dummy main ref. Its result already said destination was unverified. Assert exact-file recognition without a destination or an admission class under R-a (`self_test.rs`). |
| `G-code-p3-2` | Major | Pre-existing · correctness | **CONFIRMED.** The forward-alias fixture deleted its anchor. Place the actual declaration after the reference and require refusal (`self_test.rs`). |
| `G-code-p3-3` | Major | Pre-existing · correctness | **CONFIRMED.** A fixture named for the default branch put the listener on the candidate. Plant it on Default with a clean Candidate and cover Base, Merge and Other (`self_test.rs`). |
| `G-code-p3-4` | Major | Pre-existing · correctness | **CONFIRMED.** Unchecked replacements could leave fixtures unchanged. Require a changed input or use exact archive bytes. Check the deciding diagnostics and normalization (`self_test.rs`). |
| `G-code-p3-5` | Major | Pre-existing · correctness | **CONFIRMED.** The #269 fixture omitted clean main and PR mismatches. Plant clean main, a PR on the measurement branch and a GLM PR on another ref (`self_test.rs`). |
| `G-code-p3-6` | Major | Pre-existing · correctness | **CONFIRMED.** Parked fixtures omitted destination mismatches and changed only a comment for the variant. Cover wrong ref, wrong or absent PR, GLM provenance, cross-ref reach and event variants (`self_test.rs`). |
| `G-code-p3-7` | Minor | Pre-existing · correctness | **CONFIRMED.** Class-only assertions could miss the per-file outcome or the archive's mixed-CI refusal. Assert exact outcomes, including refusal and absence of PR classification (`self_test.rs`). |
| `G-code-p4-1` | Minor | Pre-existing · consistency between parts | **CONFIRMED.** The terminal accepted matching nonempty IDs where the job guard required positive IDs. Require positive decimal IDs and keep equality checks (`.github/workflows/ci.yml`, `policy.rs`). |
| `G-sec-p1-1` | Blocker | Pre-existing · correctness | **PARTLY.** Unsupported separators and controls entered the reader. The claimed general bypass was unsupported because body edits were blob-pinned and the trigger span already rejected non-ASCII. Reject unsupported characters before comment handling (`yaml.rs`). |
| `G-sec-p1-2` | Blocker | Pre-existing · correctness | **PARTLY.** The reader trimmed Unicode whitespace. The claimed admitted checkout bypass was unsupported because checkout and guard edits changed the reviewed digest. Restrict trimming to ASCII spaces and validate characters early (`yaml.rs`). |
| `G-sec-p1-3` | Major | Pre-existing · contract | **PARTLY.** Hosted inspection used the same mixed-CI waiver. R-a allows recognition without approval. Remove the waiver from the shared evaluator (`workflows.rs`). |
| `G-sec-p2-1` | Blocker | Pre-existing · contract | **PARTLY.** Classification was shared and the old pair matched without destination facts. R-a preserves recognition. Separate the classes and require R-b's proof for admission (`workflows.rs`, `policy.rs`). |
| `G-sec-p2-2` | Blocker | Pre-existing · correctness | **PARTLY.** The normalization helper skipped unchecked lines. The stated CR admission path was already blocked by the reader. Recheck characters and rewrite only the parsed trigger span (`policy.rs`). |
| `G-sec-p2-3` | Major | Pre-existing · contract | **PARTLY.** Structured validation skipped `ci-ok`. The two pins were exact and R-c retained the rollout form until Stage C. Validate the PR-only compatibility terminal (`policy.rs`). |
| `G-sec-p2-4` | Major | Pre-existing · correctness | **PARTLY.** Structural key lookup was too broad. The YAML reader and ordinary blob pins already refused the claimed compound-key path. Apply the same simple identifier check to selectors, axes and rules (`matrix.rs`). |
| `G-sec-p2-5` | Major | Pre-existing · correctness | **CONFIRMED.** The row limit left dimensions, rules and row width unbounded and singleton axes copied rows repeatedly. Cap all three and add singleton keys in place (`matrix.rs`). |
| `G-sec-p2-6` | Minor | Pre-existing · correctness | **CONFIRMED.** The expression boundary gap matches `G-code-p2-3`. Check implicit conditions and whole contexts (`policy.rs`). |
| `G-sec-p3-1` | Blocker | Pre-existing · contract | **PARTLY.** The fixture shared the measurement class and passed a dummy ref. Successful recognition beside compliant CI grants no destination authority under R-a. Assert recognition separately from admission and retain mixed-CI refusal (`self_test.rs`). |
| `G-sec-p3-2` | Major | Pre-existing · correctness | **CONFIRMED.** Clean wrong-ref and PR refusal fixtures were missing. Use the same destination cases as `G-code-p3-5` (`self_test.rs`). |
| `G-sec-p3-3` | Minor | Pre-existing · correctness | **CONFIRMED.** No listener was planted on Default, Base or a divergent Merge. Check each inventory independently (`self_test.rs`). |
| `G-sec-p3-4` | Minor | Pre-existing · correctness | **PARTLY.** Fixtures used empty object identities. The reader already bound candidate head/tree and base commit, and the prospective merge may have its own commit. Populate distinct identities and test head/commit mismatch at the reader (`self_test.rs`, `manifest/tests.rs`). |
| `G-sec-p3-5` | Minor | Pre-existing · correctness | **CONFIRMED.** The forward-alias fixture tested an undefined alias. Use the true forward reference from `G-code-p3-2` (`self_test.rs`). |
| `D-1` | Major | Pre-existing · contract | **PARTLY.** Admission refused the exact archived #269 candidate and the synthetic parked fixture could not represent the pinned archive. Design §6 keeps archived ordinary CI non-admitted. Apply only the #269 exception under R-b and use exact archive objects. Exact parked definitions keep their classification alongside ordinary CI refusal (`workflows.rs`, `policy.rs`, `self_test.rs`). |
| `D-2` | Minor | Pre-existing · correctness | **CONFIRMED.** The trigger replacement silently missed the original order, and normalization used the wrong canonical order. Require that the replacement changes the input and use the reviewed types-before-branches order (`policy.rs`, `self_test.rs`). |

**Controller rulings.**

- **R-a.** The controller's own brief introduced the `measurement_baseline`
  waiver and overreached design §6. Bare inspection now reports the old
  mixed `ci.yml` as non-admitted under condition (1), including on the
  parked archives. Exact #269 and parked definitions from #308 and #311
  can be recognized with destination unverified. Recognition grants no
  admission.
- **R-b.** Admit the narrow #269 exception only for
  `refs/heads/m2a-269-cell-trust` with no PR, `glm=false`, and exactly the
  reviewed measurement and mixed CI blobs under `.github/workflows`.
  The old CI triggers only on PRs and main pushes, so it has no route from
  that branch push. The outcome is “mixed CI, no route from this
  destination”. An exact prior snapshot on that same branch may receive
  that classification when the candidate qualifies. Other cases receive
  ordinary checks. The five negatives change the ref, PR, provenance,
  workflow count or mixed blob. The exact #269 candidate passed with
  synthetic compliant split base/default inventories. The real archived
  mixed base/default still refused independently.
- **R-c.** Validate `ci-ok` as a PR-only terminal with sole dependency
  `ci-pr-ok`, the reviewed `always()`, runner and timeout, and one
  reviewed validation step without checkout. Refuse the name elsewhere.
  The reviewed PR blob `0a555372a72158d40c981de8a13c7c662d10dfe7` includes the
  compatibility job for rollout. Blob `7a4fcb2c4ce9be8ecf29520b3e46bd3bd8c8ae3f`
  removes that job for the required-check switch. Retire the rollout pin
  with the job after the switch.
- **R-d.** The standalone parser fuzz target remains open.

**Reported by the author.** The fix-round report records ten baseline
regression failures and six deciding mutation failures, followed by green
fixtures on the corrected code; the controller did not rerun the red
baselines. **EXECUTED.** The controller reran the five local checks at
`5e2567a6`: format, workspace Clippy, xtask nextest (1,028 tests),
`check-workflows` and its `--self-test` each exited 0.

### Fix round 1 verification

**INSPECTED.** Verification covered `09b843b0..5e2567a6`. Gemini part a
covered the fix diff outside `self_test.rs`, and part b covered that file.
DeepSeek verified both original findings in its resumed code session.

| Seat and part | Model and effort | Turns | Thinking tokens | Verdict | Blockers | Majors | Minors |
|---|---|---:|---:|---|---:|---:|---:|
| Gemini code a | `gemini-4-neon-high` High | 1 | 41,401 | FAIL (uncalibrated on IronAFS) | 0 | 0 | 3 |
| Gemini code b | `gemini-4-neon-high` High | 1 | 26,086 | PASS (uncalibrated on IronAFS) | 0 | 0 | 1 |
| Gemini security a | `gemini-4-neon-high` High | 1 | 34,595 | PASS (uncalibrated on IronAFS) | 0 | 0 | 1 |
| Gemini security b | `gemini-4-neon-high` High | 1 | 20,878 | PASS (uncalibrated on IronAFS) | 0 | 0 | 0 |
| DeepSeek code, resumed | `deepseek-flash` Max | 24 | 99,400 | PASS | 0 | 0 | 0 |

**Departures.** DeepSeek ran in its peak window for the original review
and the verification, on the owner's words “you can run deepseek now”
and “you can run deepseek”, respectively. The lane labels resumed answers
as consultations. This verification returned a schema verdict with the
original check code. Its PASS covers the fix diff. DeepSeek verified by
inspection and relied on the author's report for execution evidence.

### Final minors and convergence

**CONFIRMED.** The author checked all five minors at `5e2567a6` and
applied the batch at `dfaeface`.

| Finding ID | Origin and kind | Disposition and deciding evidence |
|---|---|---|
| `gem-v-code-a-1` | Pre-existing · missing mechanism | **CONFIRMED.** The carried `G-code-p2-6` required inventory resolution for diagnostics. An optional per-snapshot path-to-blob map identifies a supplied local action or establishes its absence. Both cases still refuse admission. The absence diagnostic failed on the baseline. Final manifest tests cover resolution, snapshot isolation and invalid or conflicting identities. |
| `gem-v-code-a-2` | Introduced by fix round 1 · correctness | **CONFIRMED.** Refuse a comment at the start of a flow item and keep quoted hashes literal. The baseline flow-comment regression failed and the final test passed. |
| `gem-v-code-a-3` | Introduced by fix round 1 · correctness | **CONFIRMED.** Keep bracketed sequence items on the flow path and check key boundaries before mapping dispatch. Baseline tests for colons in trailing comments and quoted flow content failed and passed after the fix. |
| `gem-v-code-b-1` | Introduced by fix round 1 · correctness | **CONFIRMED.** Restore the GLM-only provenance negative for both authorized parked destinations. A temporary evaluator that skipped provenance failed the planted case. With the policy restored, both cases refuse and withhold parked classification. |
| `gem-v-sec-a-1` | Introduced by fix round 1 · correctness | **CONFIRMED.** Share the key-boundary fix with `gem-v-code-a-3`. The direct pair regression failed on the baseline and passed with exact checks for comment colons and text after a quoted key. |

**Reported by the author.** The minors report records the baseline
focused run exiting 100 with five failures, the parked-provenance mutation
failing its deciding fixture, and the focused green run passing seven
tests; the controller did not rerun the red baselines. **EXECUTED.** The
controller reran the five local checks at `dfaeface`: format, workspace
Clippy, xtask nextest (1,035 tests), `check-workflows` and its
`--self-test` each exited 0.

**INSPECTED.** The scoped Gemini security check of
`5e2567a6..dfaeface` returned **PASS (uncalibrated on IronAFS)**, zero
findings, at `gemini-4-neon-high` High in one turn with 31,393 thinking
tokens. It covered the final changes to inventory diagnostics, YAML
comments and the parked-provenance fixture.

**CONFIRMED.** Piece 1 review closed under the stop rule after one fix
round plus the final minors batch. Blockers and majors fell from 3/9
(Gemini code), 5/5 (Gemini security) and 0/1 (DeepSeek code) to zero in
each seat's verification. The five remaining minors were one carried
inventory requirement and four correctness findings introduced by the fix
round. All five were addressed in the batch. The final security verdict
covers that batch's diff. [Fix rounds, workflow §3](../workflow.md#3-how-a-change-runs)

**Open items.** The standalone parser fuzz target (R-d), authenticating
and sealing the destination manifest in the publisher piece, hosted
verification of the split workflows, and the criterion 5 exercise remain
open. Design r3a §§6–8 specify the latter three gates.

Written by codex:gpt-6.2-sol for the maintainer.

### Later changes and re-pin reviews

**INSPECTED.** Two corrections followed the review record at `e4ad5ee7`.
The tags and dispositions below are based on the branch commits and
their diffs.

| Revision and writer | Origin and kind | Disposition and deciding evidence |
|---|---|---|
| `031b579b`, Claude (`claude-code:claude-opus-5-5`) | Pre-existing · other | `check-seams` bans the identifier `include`. Renamed just the matrix loop variable and its uses to `rule`. |
| `da53cf30`, GPT (`codex:gpt-6.2-sol`) | Pre-existing · correctness | The YAML reader gave excess bytes and unsupported characters the same reason. Split the diagnostics. The boundary test accepts 131,072 bytes and checks the size refusal at 131,073. The character tests check the other reason. |

GPT (`codex:gpt-6.2-sol`) made the three #269 re-pins. Each changed the
policy, the exact measurement fixture and the archived destination in
`self_test.rs`. The fixture and policy blob match the workflow at the
named commit, and each tree matches that commit.
The mixed `ci.yml` stayed at `ad76a3f6` throughout.

| #355 revision | #269 commit | #269 tree | Workflow blob | Change |
|---|---|---|---|---|
| `9d6b29f6` | `9fb27885` | `0cccd699` | `ee411d76` | First-push measurement and validation. The policy comment distinguishes outputs within the job from cross-workflow output reads. |
| `ea76ce2e` | `2c721177` | `93a075b5` | `f004bbd7` | The workflow removes four GitHub command-file variables from both Cargo invocations, clears any prior verified frame, requires one passing validator test and refuses a symlinked measurement directory on cleanup. The approved #269 head `41c90e82` carried the same blob. |
| `64c54791` | `572907fe` | `fa0ab284` | `8547296b` | Cell activation. The only workflow edit changes the publication manifest SHA-256 from `98b410a4…` to `482bcc58…`. |

**INSPECTED.** The initial re-pin was `da53cf30..9d6b29f6`. Gemini
security raised S2 against its blob `ee411d76`. The second change,
`9d6b29f6..ea76ce2e`, picked up the four script changes above.
Gemini verified the final re-pin delta in separate code and security
runs. The DeepSeek bridge covered both commits, `da53cf30..ea76ce2e`,
including the policy, self-test, unit tests and exact fixture.

| Seat and scope | Family | Served model | Effort | Verdict |
|---|---|---|---|---|
| Gemini security, initial re-pin review | Google | `gemini-4-neon-high` | High | Raised S1–S4 including major S2. Initial verdict **UNVERIFIED** (uncalibrated on IronAFS). |
| Gemini code, re-pin delta | Google | `gemini-4-neon-high` | High | PASS (uncalibrated on IronAFS), zero findings |
| Gemini security, round 2, S1, S3 and S4 | Google | `gemini-4-neon-high` | High | PASS (uncalibrated on IronAFS), zero findings |
| DeepSeek bridge, supplemental | DeepSeek | `deepseek-flash` | Low on retry | First attempt reached the output limit. Retry PASS with high confidence, including the S1/S2 scope ruling. |
| DeepSeek code, off-peak verification | DeepSeek | `deepseek-flash` | Default | PASS. The S1/S2 scope assessment was supplemental. |
| Gemini security, resumed on S2 | Google | `gemini-4-neon-high` | High | PASS (uncalibrated on IronAFS), subject to acceptance of the amendment, three wording minors |

**Scope.** The controller checked the bridge's two endpoints, the
fixture blob, the mutation target and the archived destination against
Git. The low-effort retry was supplemental. The separate default-effort
DeepSeek PASS supplied the ordinary code verification.

**UNVERIFIED.** The evidence does not identify separate review returns
for `031b579b` or `da53cf30`, give the full initial re-pin verdicts and
finding counts, or say which DeepSeek run first raised the archive minor.

The dispositions below use “pre-existing” relative to the re-pin fixes
or, for the wording minors, the first proposed amendment.

| Seat and finding | Origin and kind | Disposition and deciding evidence |
|---|---|---|
| Gemini security `S1` | Pre-existing · contract | A Rust validator replaced the agreed in-job coreutils frame check before publication. The hardened workflow clears the old frame, requires exactly one passing validation test and checks for a fresh nonempty frame. Gemini verified the fix in round 2. The amended agreement names the Rust validator. |
| Gemini security `S2`, major | Pre-existing · contract | The new workflow dropped `IRONAFS_CELL_ENGINE: docker`, changed the agreed `measure_isolation` test to `measure_first_push`, introduced an unexplained publication digest and redirected provisioning and both test runs to private logs deleted on exit. Closed by direct verification and owner acceptance of the amended agreement below. |
| Gemini security `S3` | Pre-existing · kind **UNVERIFIED** | Gemini verified the fix in round 2. |
| Gemini security `S4` | Pre-existing · kind **UNVERIFIED** | Gemini verified the fix in round 2. |
| DeepSeek code, archive minor | Pre-existing · consistency between parts | **PARTLY.** The fixture copies destination head and tree into the candidate inventory before calling the evaluator. It tests the pinned workflow and route. The live reader in `manifest.rs` separately binds candidate ref, commit and tree to the attested destination. The controller checked the literal commit, tree and workflow against Git and confirmed that the mixed-CI outcome requires `measurement_baseline` in `workflows.rs`. No defect in the re-pin required another archive provenance test. |
| Gemini security, S2 wording minor, provisioning | Pre-existing · contract | Fixed in the revised agreement. If `getfacl` is absent, run `sudo apt-get update` and install `acl` with `sudo apt-get install --no-install-recommends -y acl`. |
| Gemini security, S2 wording minor, validator | Pre-existing · contract | Fixed in the revised agreement. Name the exact ignored test `cell::measurement::first_push::hosted::validate_first_push_frame`. |
| Gemini security, S2 wording minor, cleanup | Pre-existing · contract | Fixed in the revised agreement. Identify the exit trap in the always-run step, the owned files it removes and the stage directory it preserves for a non-symlink failed-teardown ledger. |

**UNVERIFIED.** The S2 return identifies S1's subject but omits the
severities of S1, S3 and S4. The original descriptions, kinds and fix
assignments for S3 and S4 are missing. The script diff alone cannot
assign the command-file and symlink changes to individual finding IDs.

**Reported by the controller.** The archived offline aggregate, 1,036
xtask tests and planted workflow self-tests passed. The outgoing privacy,
diff and secret checks passed. Draft PR CI passed 18 of 18 checks at
`ea76ce2e`. Those results are separate from the security disposition.

### S2 and the #269 constraint amendment

**CONFIRMED.** The 2026-12-10 audit found S2 still open.
Gemini's round 2 brief gave the controller's S2 disposition as context
and asked for verification of S1, S3 and S4 only. DeepSeek returned
“STANDS” on the S1/S2 scope ruling. Its ordinary code verification
counted, but [workflow §2](../workflow.md#judgement-seat) excludes
DeepSeek from security judgements. GPT and Claude were authors, criterion
4 excluded Zhipu, and Gemini had raised S2. No independent family could
overturn the finding.

The controller addressed the objection directly. The original security
seat compared the proposed agreement with the exact workflow in a
tool-free review. Its PASS was conditional on acceptance. It left the
three wording minors above and did not reopen S1. The controller applied
the edits and separately checked the Git objects, manifest SHA-256 and
the Rust paths for local Docker selection and manifest enforcement.
The agreement keeps #269 responsible for the measurement and its workflow.
The #282 checker admits the exact blob only on a clean, non-GLM push to
`m2a-269-cell-trust` with no PR.

The agreement retains the four Ubuntu labels, 35-minute deadline,
read-only contents and pinned checkout without credential persistence.
It allows no secrets, environment or artifact upload. After provisioning
and installing the pinned toolchain, the job runs the exact ignored
`cell::measurement::first_push::hosted::measure_first_push` test. Its
harness selects Docker directly and checks that the connection is local.
Provisioning, measurement and validation use private logs. The always-run
step requires one passing validator test against the pinned comparison
manifest. It publishes only a fresh, nonempty verified frame and requires
a qualifying decision. An exit trap removes logs, the frame and any owned
capture. Cleanup preserves the failed ledger as described above and fails
on errors or a symlinked measurement directory.

**Owner ruling (2026-12-10 Pacific).** The owner accepted the revised
agreement in these words.

> approve the #355 S2 constraint amendment at 3adcbd567279

**CONFIRMED.** This closed S2 for `ea76ce2e`, blob `f004bbd7`. The
owner approved the next pin separately.

### Activation pin and peer agreement

**INSPECTED.** The entire #355 delta after `ea76ce2e` is `64c54791`
(tree `c61d72cb`). The checker changed the measurement blob, the fixture
changed the publication digest and the self-test changed the archived
head and tree. The fixture matches #269's workflow at `572907fe` byte
for byte. The workflow and the agreed terms each differ from the S2
version only in the comparison manifest SHA-256. The new digest
`482bcc58dc80` identifies the manifest selecting `measured-perl-pair`.
The branch, provenance, validation and cleanup requirements remain in
force.

| Seat and scope | Family | Served model | Effort | Verdict |
|---|---|---|---|---|
| Gemini ordinary code, #355 `ea76ce2e..64c54791` | Google | `gemini-4-neon-high` | High | PASS (uncalibrated on IronAFS), zero findings |
| Gemini security, separate session on the #355 pin and #269 activation | Google | `gemini-4-neon-high` | High | PASS (uncalibrated on IronAFS), zero findings |
| GLM ordinary code, #269 activation `fc3b4242..572907fe` | Zhipu | `glm-5.4` | High | PASS, zero findings |

**Reported by the controller.** With the old checker pin, the archived
measurement case refused the new fixture as a changed blob. With the new
pin and destination, all `check-workflows --self-test` outcomes matched.
The controller checked the commit and tree bindings, workflow and fixture
bytes and both digests separately from the inlined reviews. The standard
`cargo xtask check` passed on both candidates, including 1,796 workspace
tests on #355. Both outgoing ranges passed the secret scan.

**Owner ruling (2026-12-10 Pacific).** The owner approved the updated
#355 peer agreement for blob `8547296b` and the push of `64c54791` to
the draft branch. The agreed text has SHA-256
`58739ed470d72e2efa12aa6b11281670bff6a01ea9f0ba14ac119ca7af2ce294`.

**CONFIRMED.** The controller fast-forwarded the draft branch to
`64c54791` and confirmed the head and draft state.
[#355 PR CI run 48735069969](https://github.com/ironafs/ironafs/actions/runs/48735069969)
passed all 18 jobs on that head. After checking the live policy and
fixture, the controller pushed the separately approved #269 activation.
The agreement and push approvals leave the squash decision to the owner.

**Separate #269 outcome.** [Measurement run 48735886919](https://github.com/ironafs/ironafs/actions/runs/48735886919)
failed. All four frames matched the approved manifest and passed their
checksums. Both native jobs rejected the verifier configuration, leaving
qualification open under #269.

### Step 8, fresh whole-change read

**INSPECTED (2026-12-12 UTC).** The [step 8](../workflow.md#3-how-a-change-runs)
read pinned target base `66d10a13`, PR head `64c54791` and candidate
squash tree `7ffc574b`. The review commit `02a6d5bc` has that tree and
the target base as its sole parent. The 23 changed paths, modes and
objects in the base-to-candidate diff match the branch changes from
`3f20627f` to `64c54791`. The 16 paths changed on `main` by `e5d70430`
and `66d10a13` are disjoint and retained in the candidate.

| Seat | Family | Served model | Effort | Verdict | Blockers | Majors | Minors |
|---|---|---|---|---|---:|---:|---:|
| DeepSeek code, fresh whole-change read | DeepSeek | `deepseek-flash` | Max | PASS | 0 | 0 | 0 |

**Scope reported by the reader.** The read covered the substantive
diff. The table groups the changed paths and the reader's stated limits.
Rust paths are relative to `crates/xtask/src/` and fixtures to
`crates/xtask/tests/fixtures/workflows/`.

| Files | Coverage and limits |
|---|---|
| `workflows.rs`, `workflows/{manifest,matrix,policy,yaml}.rs`, each module's `tests.rs`, `workflows/self_test.rs`, `workflows/tests.rs` | New checker, readers, policy, self-test and unit tests. |
| `check.rs` | Integration of both checks in the aggregate. |
| `args.rs`, `args/tests.rs`, `lib.rs`, `cell.rs` | Partial reads. Only the parsing and usage hunks, the appended argument test and the library and cell diffs. |
| `cell-isolation-measure.yml`, `stage-a.yml`, `stage-a-miri.yml` | New measurement and parked fixtures. |
| `mixed-ci.yml` | Compared by blob and file diff. Identical to `ci.yml` at the base, `572907fe` and both parked commits (`ad76a3f6`). No line-by-line reread. |
| `.github/workflows/ci.yml`, `.github/workflows/ci-main.yml` | Complete diff, changed hunks and surrounding sections. Compared all of `ci-main.yml` against the base `ci.yml`. Unchanged bodies were not reread line by line. |
| This review record at `64c54791` | Lines 1–232 and 731–1023, including all 291 added lines. Skipped the pre-existing lines 233–730. |
| Supporting code outside the diff | Only `read_capped` in `cell/runtime.rs` and a search for Git command and environment requirements in `trailers.rs`. |

The reader checked the two base commits' change lists and reported
skipping `docs/adr/0009-*`, `docs/reviews/2026-12-08-356-adr-0009.md`,
`docs/reviews/2026-12-08-55-rx-stage-a.md`, `docs/specs/rx.md`,
`docs/reviews/evidence/269/*` and `REUSE.toml` outside the PR diff.

**Reader disclosure.** The reader reported running a branch-listing
command contrary to the brief. It printed branch names including
remote-tracking refs. It printed no remote URLs, Git configuration or
credentials. The reader reported running no remote, configuration or
credential command.

**Observations, zero findings.** The reader considered whether the
terminal's final results check could succeed after the origin check
failed. The pinned job guards skip work on an origin mismatch and the
terminal rejects a skipped result. The reader also checked the two CI
filenames exempted from the condition (4) diagnostic in `policy.rs`.
`check_data` still refuses the same output patterns in both files.

### Credit for #355

**CONFIRMED.** Under [ADR 0002](../adr/0002-ai-use-and-attribution.md#the-commit-message),
Gemini and DeepSeek both qualify for `AI-Reviewed-by:` on the substantive
tree at `7ffc574b`.

- **Gemini code and security.** Both seats verified the re-pin at
  `ea76ce2e`. The original security seat also verified the direct
  resolution of S2. The sole subsequent change, `ea76ce2e..64c54791`,
  received separate passing Gemini code and security reviews on the
  exact activation delta. Both verdicts therefore cover the final pin.
  Both seats use the same trailer identity, `gemini:gemini-4-neon-high`,
  recorded once.
- **DeepSeek code.** The fresh step 8 PASS covers the whole substantive
  diff from `66d10a13` through the final pin. It supplies the
  `deepseek:deepseek-flash` credit. The earlier scoped checks and the
  supplemental bridge review do not supply additional credits.
- **Other scopes.** GLM reviewed the #269 side of the activation.
  Criterion 3's GLM and DeepSeek seats reviewed the design. Those
  verdicts do not cover the #355 implementation.

This extension changes only the review record, which ADR 0002 exempts
from a new review. Step 8 requires refreshed pins if the head or base
moves. The read still applies if the substantive diff and the contracts
it relies on stay the same.

The branch retains GPT's checker, tests, workflows and review text
(`codex:gpt-6.2-sol`) and Claude's record corrections and matrix rename
(`claude-code:claude-opus-5-5`). This extension and the proposed message
add `codex:gpt-6.3-astra`. All three count for `Assisted-by:`.

Written by codex:gpt-6.3-astra for the maintainer.
