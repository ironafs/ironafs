<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review records

IronAFS is built with AI models from five families ([AI.md](../../AI.md)).
These records are the evidence of how each change was reviewed: which models
reviewed it, what they found, and what was done about the findings. Records
are redacted summaries: findings are listed one by one where it matters, and
some rounds group small fixes together. A refuted finding is recorded with
the evidence that refutes it.

## Records

| Record | What was reviewed |
|---|---|
| [2026-11-18-first-public-tree](2026-11-18-first-public-tree.md) | The first commit of the public history: mechanical checks, an independent pre-publication audit, and every review round |
| [2026-11-19-workflow-pr-limits](2026-11-19-workflow-pr-limits.md) | Issue #4: the limit on open pull requests, and settling and closing issues |
| [2026-11-19-ci-and-xtask](2026-11-19-ci-and-xtask.md) | Issue #1: the CI workflow and the `xtask` checks |
| [2026-11-19-trailer-checks](2026-11-19-trailer-checks.md) | Issue #2: commit trailer checks in CI and the `commit-msg` hook |
| [2026-11-19-research-refute-check](2026-11-19-research-refute-check.md) | Issue #16: the refute check of the driverless-clients research note (three families and an adjudicator), the macOS options note, and the reviews of the Windows Cloud Files and UNC notes |
| [2026-11-19-judgement-seat](2026-11-19-judgement-seat.md) | Issue #14: the judgement seat and the strongest tiers |
| [2026-11-19-model-routing](2026-11-19-model-routing.md) | Issue #17: model routing by seat, class and role |
| [2026-11-20-pre-public-tidy](2026-11-20-pre-public-tidy.md) | Issue #3: wording tidy before going public |
| [2026-11-20-adr-0004-claims](2026-11-20-adr-0004-claims.md) | Issue #20: the factual claims behind ADR 0004, each re-checked at its source |
| [2026-11-20-windows-smb-first-docs](2026-11-20-windows-smb-first-docs.md) | Issue #21: the public description of Windows as SMB first |
| [2026-11-20-review-authorship](2026-11-20-review-authorship.md) | Issue #26: who counts as an author for review seats |
| [2026-11-20-adr-amendments](2026-11-20-adr-amendments.md) | Issue #28: firm and working ADR decisions, and amendments |
| [2026-11-20-kernel-code-research](2026-11-20-kernel-code-research.md) | The research note on kernel code against user space, and README corrections |
| [2026-11-20-readme-adr-0004](2026-11-20-readme-adr-0004.md) | The README follows ADR 0004: goals, sources for the Why section, planned platforms and order of work |
| [2026-11-20-workflow-milestones](2026-11-20-workflow-milestones.md) | Milestones follow ADR 0004, O50 |
| [2026-11-20-workflow-implementer](2026-11-20-workflow-implementer.md) | Issue #40: Claude implements from M2a; label rules and triage |
| [2026-11-21-adr-0005-review](2026-11-21-adr-0005-review.md) | Issues #43 and #49: ADR 0005 (`ironafs-os`) and the ADR 0004 C5 amendment |
| [2026-11-21-m2a-10-clock-seam](2026-11-21-m2a-10-clock-seam.md) | Issue #58: the clock and randomness seam, `ironafs-time`, and the bans that keep rule 7 |
| [2026-11-21-m2a-11-test-support](2026-11-21-m2a-11-test-support.md) | Issue #44: `ironafs-test-support`, the seeded generator and shrinker |
| [2026-11-21-m2a-13-check-deps](2026-11-21-m2a-13-check-deps.md) | Issue #46: the `xtask` dependency, pure-crate and grant checks |
| [2026-11-21-m2-plus-plan](2026-11-21-m2-plus-plan.md) | Issue #41: the M2+ plan and wave one's issue texts |
| [2026-11-21-m1-close-sweep](2026-11-21-m1-close-sweep.md) | The documentation sweep against ADR 0004 at M1's exit |
| [2026-11-21-m2a-90-convergence](2026-11-21-m2a-90-convergence.md) | Issue #54: convergence rules for review rounds |
| [2026-11-21-m2a-13-remainder](2026-11-21-m2a-13-remainder.md) | Issue #46: `check-pure`'s exact matrix of compiled crates, targets and profiles, and the crate root's form |
| [2026-11-21-m2a-92-fuse-codec](2026-11-21-m2a-92-fuse-codec.md) | Issue #92: Class S integration of the read-only FUSE codec and VFS errno mappings |
| [2026-11-21-lane-calibration](2026-11-21-lane-calibration.md) | Issue #48: the review lanes calibrated on IronAFS ranges with planted defects (GLM 5.3 high and Gemini Carbon medium, first suite) |
| [2026-11-21-m2a-01-xdr-spec](2026-11-21-m2a-01-xdr-spec.md) | Issue #42: `docs/specs/`, its template and the XDR profile with caps |
| [2026-11-21-m2a-11-remainder](2026-11-21-m2a-11-remainder.md) | Issue #44: the exhaustive sweep and wire-message variants |
| [2026-11-21-commit-message-errata](2026-11-21-commit-message-errata.md) | Errata: squash messages on `main` that lack the disclosure line, and the wrapping style |
| [2026-11-21-m2a-68-crypto-part1](2026-11-21-m2a-68-crypto-part1.md) | Issue #68, part one: `ironafs-crypto`, the random source interface and the production `Rng` |
| [2026-11-21-m2a-47-cell-part1](2026-11-21-m2a-47-cell-part1.md) | Issue #47, first part: `cargo xtask cell`'s pinned definition, engine runner, teardown and verified install |
| [2026-11-21-m2a-64-corpora](2026-11-21-m2a-64-corpora.md) | Issue #64: rules for published conformance corpora in `docs/specs/README.md` |
| [2026-11-21-m2a-56-directory-format](2026-11-21-m2a-56-directory-format.md) | Issue #56: the AFS directory format, the version from documents only |
| [2026-11-21-m2a-71-seams](2026-11-21-m2a-71-seams.md) | Issue #71: the `Rpc` and `Disk` seams and the scheduling model |
| [2026-11-21-m2a-67-contract](2026-11-21-m2a-67-contract.md) | Issue #67: the contract between the core and the layers |
| [2026-11-21-adr-0006-review](2026-11-21-adr-0006-review.md) | Issue #52: ADR 0006, what an unprotected Rx packet may change |
| [2026-11-21-m2a-55-rx](2026-11-21-m2a-55-rx.md) | Issue #55: the Rx transport and null class specification, first version from documents only |
| [2026-11-21-m2a-65-vl-fs-read](2026-11-21-m2a-65-vl-fs-read.md) | Issue #65: volume location and file-service reads and operation grants, the version from documents only |
| [2026-11-21-m2a-60-dns-client](2026-11-21-m2a-60-dns-client.md) | Issue #60: the first-party DNS client for Linux and Unix builds |
| [2026-11-21-m2a-63-testing](2026-11-21-m2a-63-testing.md) | Issue #63: the test strategy |
| [2026-11-21-m2a-07-wire-time](2026-11-21-m2a-07-wire-time.md) | Issue #82: the wire time-field table, first version from the participating specifications |
| [2026-11-21-m2a-62-local-ipc](2026-11-21-m2a-62-local-ipc.md) | Issue #62: the local IPC framework specification, in three parts; stopped with five blockers recorded |
| [2026-11-21-m2a-71-types](2026-11-21-m2a-71-types.md) | Issue #71: the seam interface types in their crates, and `check-seams` |
| [2026-11-21-m2a-66-callbacks](2026-11-21-m2a-66-callbacks.md) | Issue #66: the callback service specification, procedures and allowlist, first version from documents only |
| [2026-11-21-m2a-78-incarnation](2026-11-21-m2a-78-incarnation.md) | Issue #78: volume incarnation evidence and the restore discriminator, the version from documents only |
| [2026-11-21-m2a-14-xdr](2026-11-21-m2a-14-xdr.md) | Issue #59: `ironafs-xdr`, the XDR codec with caps, and `check-bans`' configuration checks |
| [2026-11-21-m2a-45-fuzz](2026-11-21-m2a-45-fuzz.md) | Issue #45: the excluded `fuzz/` crate, its pinned tooling, the deny-file and replay checks, and the XDR decode target |
| [2026-11-21-m2a-81-keepalive](2026-11-21-m2a-81-keepalive.md) | Issue #81: the keepalive, callback trust and server time specification, first version from documents only, with the callback specification's lowering count |
| [2026-11-22-gemini-security-seat](2026-11-22-gemini-security-seat.md) | The owner's decision: Gemini Carbon may hold the security seat, at `gemini-4-carbon-medium` |
| [2026-11-21-m2a-57-os-part-a](2026-11-21-m2a-57-os-part-a.md) | Issue #57, part A: `ironafs-os`'s first sites (clocks, random source, wipe), `check-os` and `check-abi` |
| [2026-11-21-m2a-93-config-syntax](2026-11-21-m2a-93-config-syntax.md) | Issue #93, part (a) and the cell name: `ironafs-config`'s strict TOML subset and the canonical cell name |
| [2026-11-21-m2a-93-config-schema](2026-11-21-m2a-93-config-schema.md) | Issue #93, part (b): the configuration schema, its unknown-key rules and layering (draft; four recorded blockers) |
| [2026-11-21-m2a-57-os-parts-bc](2026-11-21-m2a-57-os-parts-bc.md) | Issue #57, parts B and C: `ironafs-os`'s dump controls, secret buffer, peer credentials and descriptor passing, and their checks |
| [2026-11-21-m2a-57-os-part-e](2026-11-21-m2a-57-os-part-e.md) | Issue #57, part E: `ironafs-os`'s IPv6-only UDP socket and free-space query, and their checks |
| [2026-11-23-gpt-api-route](2026-11-23-gpt-api-route.md) | The owner's decision: GPT read-only seats may also run on the OpenAI API, the same models by another route |
| [2026-11-24-glm54-pin](2026-11-24-glm54-pin.md) | Issue #48: calibrating GLM 5.4 for the high-effort seats |
| [2026-11-24-glm54-max-pin](2026-11-24-glm54-max-pin.md) | Issue #48: calibrating GLM 5.4 for the strongest seats at max |
| [2026-11-24-146-os-guards](2026-11-24-146-os-guards.md) | Issue #146: strengthen the operating-system ABI and wipe checks |
| [2026-11-24-166-wait-order](2026-11-24-166-wait-order.md) | Issue #166: take the wait signal snapshot before the deadline clock reading |
| [2026-11-25-167-xdr-default](2026-11-25-167-xdr-default.md) | Issue #167: specify a closed-enum fixture with a default arm |
| [2026-11-25-53-m2a-working-amendments](2026-11-25-53-m2a-working-amendments.md) | Issue #53: the M2a Working amendments to ADR 0004 |
| [2026-11-26-59-d9-boundary-seeds](2026-11-26-59-d9-boundary-seeds.md) | Issue #59: the shared XDR fuzz target at its message cap and one byte over |
| [2026-11-26-48-historical-lane-calibration](2026-11-26-48-historical-lane-calibration.md) | Issue #48: integration review for the first lane-calibration record |
| [2026-11-26-45-fuzz-input-bounds](2026-11-26-45-fuzz-input-bounds.md) | Issue #45: engine input bounds for tracked XDR and configuration seed replay |
| [2026-11-26-71-q12-issue-brief](2026-11-26-71-q12-issue-brief.md) | Issue #71 Q12 issue brief review and filing decision |
| [2026-11-26-45-stable-seed-replay](2026-11-26-45-stable-seed-replay.md) | Issue #45: ordinary stable replay of the existing fuzz seed corpus |
| [2026-11-26-200-blocking-standards](2026-11-26-200-blocking-standards.md) | Issue #200: align coding standards rules 14 and 18 with the blocking model |
| [2026-11-26-xdr-fixture-coverage-split](2026-11-26-xdr-fixture-coverage-split.md) | Class I: split XDR unit and golden test coverage around one shared Shaded fixture |
| [2026-11-27-156-early-seam-census](2026-11-27-156-early-seam-census.md) | Issue #156: the early written-source seam census and its import resolution checks |
| [2026-11-27-67-vfs-name-error](2026-11-27-67-vfs-name-error.md) | Issue #67: VFS name and error vocabulary split |
| [2026-11-27-48-glm54-document-calibration](2026-11-27-48-glm54-document-calibration.md) | [#48](https://github.com/ironafs/ironafs/issues/48): GLM-5.4 High document-review calibration: 6/6 complete, 11/12 planted, 6/6 critical, 0 false blockers, 0 false majors; hold-out sealed |
| [2026-11-27-173-seam-fixture-errors](2026-11-27-173-seam-fixture-errors.md) | Issue #173: fail the seam self-test on unreadable fixtures |
| [2026-11-27-156-testing-cross-reference](2026-11-27-156-testing-cross-reference.md) | Issue #156: testing.md 10.6 names #156 for the seam conformance bodies |
| [2026-11-27-48-sol-xhigh-code-calibration](2026-11-27-48-sol-xhigh-code-calibration.md) | [#48](https://github.com/ironafs/ironafs/issues/48): GPT-6.2 Sol xhigh code-review calibration: 6/6 finished, 12/12 planted, 6/6 critical, 0 false blockers, 0 false majors; hold-out sealed |
| [2026-11-27-156-c4-disk-precursor-issue-brief](2026-11-27-156-c4-disk-precursor-issue-brief.md) | Issue #156: review of the brief for a phased `ironafs-disk` row in ADR 0004 C4 |
| [2026-11-27-213-c4-disk-amendment](2026-11-27-213-c4-disk-amendment.md) | Issue #213: the phased `ironafs-disk` row and name identity in ADR 0004 C4, and its `check-deps` rules |
| [2026-11-28-spec-status-issue-briefs](2026-11-28-spec-status-issue-briefs.md) | Review of the two issue briefs for the specification status rule and the status correction |
| [2026-11-28-reuse-consistency-scope](2026-11-28-reuse-consistency-scope.md) | The consistency pass's scope, sibling readers, fix-round evidence and the whole-change read before landing |
| [2026-11-28-consistency-rescan](2026-11-28-consistency-rescan.md) | The consistency rescan of eleven merges, its 44 findings, and the issue briefs from it and from #216's review |
| [2026-11-28-47-cell-image-ownership](2026-11-28-47-cell-image-ownership.md) | Issue #47: the test cell removes only base images the run pulled |
| [2026-11-28-m2a-71-c1-wake-bound](2026-11-28-m2a-71-c1-wake-bound.md) | Issue #71: seams Q12 settled by rule 18, the production `rx` loop's wake bound (5.4, point 9; its measurement to Q19), and the Q11 baton replay spike |
| [2026-11-29-229-xdr-shared-errors](2026-11-29-229-xdr-shared-errors.md) | Issue #229: the XDR cap, bound and message-size errors built once, in `error.rs` |
| [2026-11-29-232-nextest-pin](2026-11-29-232-nextest-pin.md) | Issue #232: CI installs nextest from one pin through one shared step |
| [2026-11-29-233-error-message-sweeps](2026-11-29-233-error-message-sweeps.md) | Issue #233: error-message sweeps for `ironafs-cache`, `ironafs-rx` and `ironafs-config` |
| [2026-11-29-234-config-hints](2026-11-29-234-config-hints.md) | Issue #234: two configuration hints read as config-syntax table 5.5 states them |
| [2026-11-29-220-rescan-followups-1](2026-11-29-220-rescan-followups-1.md) | Issues #222, #225 and #228: the first batch of #220's consistency rescan follow-ups |
| [2026-11-29-220-rescan-followups-2](2026-11-29-220-rescan-followups-2.md) | Issues #223, #224, #218, #160 and part of #231: the second batch of #220's consistency rescan follow-ups |
| [2026-11-29-47-apt-trust](2026-11-29-47-apt-trust.md) | Issue #47: the test cell verifies the snapshot's signed index and bootstraps APT trust from a pinned CA package |
| [2026-11-29-per-account-identities-briefs](2026-11-29-per-account-identities-briefs.md) | Issue briefs: separate AFS identities for one local account on Linux (the tracking issue and its stage A) |
| [2026-11-29-workflow-glm-implementer](2026-11-29-workflow-glm-implementer.md) | Class P workflow change: seat and role rules for GLM-written code; GLM implements nothing until its patch protocol lands |
| [2026-11-30-265-readme-refresh](2026-11-30-265-readme-refresh.md) | PR #265: the README describes what is on `main` (part of #174) |
| [2026-11-30-283-cell-consistency](2026-11-30-283-cell-consistency.md) | Issue #283: the test cell's four consistency gaps share one source; an unreadable package listing names its step |
| [2026-11-30-284-cell-copies](2026-11-30-284-cell-copies.md) | Issue #284: the test cell's paths, steps, keys, output limit and test sequences share one source, held by a byte-identity test of its scripts |
| [2026-11-30-285-package-limit](2026-11-30-285-package-limit.md) | Issue #285: `cell pin` refuses a package over the installer's limit, with one shared comparison |
| [2026-11-30-adr-0007-n31-sweep-hits](2026-11-30-adr-0007-n31-sweep-hits.md) | Issue #279: every hit of ADR 0007's ADR 0004 number searches, by path, line and group |
| [2026-12-01-48-deepseek-calibration](2026-12-01-48-deepseek-calibration.md) | [#48](https://github.com/ironafs/ironafs/issues/48): 24 verified DeepSeek runs; both comparisons inconclusive following confirmed control defects |
| [2026-12-05-177-test-scratch-dirs](2026-12-05-177-test-scratch-dirs.md) | Issue #177: xtask's test scratch directories under the build's target directory, from one test-only helper beside `fresh_dir` |
| [2026-12-05-221-170-rust-readers](2026-12-05-221-170-rust-readers.md) | Issues #221 and #170: one arrow test, checked bracket matchers and one `cfg(test)` predicate for xtask's token readers; check-seams splits a sampling function's lists as the compiler does, or refuses them |
| [2026-12-05-226-cell-helpers](2026-12-05-226-cell-helpers.md) | Issue #226: `cell pin` reads the workspace's pin file and removes its run directory with the shared step; the state file's kinds from one list; derived pin cases and shared cell test helpers |
| [2026-12-05-227-state-publication](2026-12-05-227-state-publication.md) | Issue #227: a test cell state record is published, and readable, before its engine step, and an error means it was not |
| [2026-12-05-230-xdr-profile-predicate](2026-12-05-230-xdr-profile-predicate.md) | Issue #230: one profile-limit predicate for `decode`, `decode_traced` and `proven`, with a case at and over each limit through each entry point
| [2026-12-05-231-shades-unit-case](2026-12-05-231-shades-unit-case.md) | Issue #231: the nested `test.sizing.shades` encoder unit case on the one `shaded` fixture, now under `src/encode/tests/`, and the revised fixture ruling |
| [2026-12-05-245-testing-alignment](2026-12-05-245-testing-alignment.md) | Issue #245: the testing guide and four fuzz contracts agree on D9's per-target bounds, the two pull-request replay paths, and what #45 and #75 each supply |
| [2026-12-05-247-fuse-codec-fuzz](2026-12-05-247-fuse-codec-fuzz.md) | Issue #247: the FUSE codec fuzz target, its shared assertions, same-result check and boundary seeds |
| [2026-12-05-248-vfs-name-fuzz](2026-12-05-248-vfs-name-fuzz.md) | Issue #248: the Linux VFS name fuzz target, its shared assertions and boundary seeds |
| [2026-12-05-249-cell-name-fuzz](2026-12-05-249-cell-name-fuzz.md) | Issue #249: the cell-name fuzz target and the configuration file-cap seeds |
| [2026-12-05-250-fdpass-boundary](2026-12-05-250-fdpass-boundary.md) | Issue #250: the fdpass 63/64-byte fixture boundary |
| [2026-12-05-251-socket-type](2026-12-05-251-socket-type.md) | Issue #251: the socket-type checks of `linux-peercred` as a safe validator over owned results |
| [2026-12-05-252-peercred-fuzz](2026-12-05-252-peercred-fuzz.md) | Issue #252: the peer credential fuzz target over both `linux-peercred` validators, its shared assertions and seeds |
| [2026-12-05-253-clock-fuzz](2026-12-05-253-clock-fuzz.md) | Issue #253: the Linux clock conversion fuzz target, its shared assertions and seeds |
| [2026-12-05-254-statvfs-fuzz](2026-12-05-254-statvfs-fuzz.md) | Issue #254: the statvfs free-space fuzz target, its shared assertions and seeds |
| [2026-12-05-277-skew-reconcile](2026-12-05-277-skew-reconcile.md) | Issue #277: the keepalive and wire-time drafts reconciled with ADR 0004's landed skew rule (O12, O40, O50 as amended on 2026-11-21) |
| [2026-12-05-45-fuzz-registry](2026-12-05-45-fuzz-registry.md) | Issue #45: the fuzz registry `fuzz/decoders.tsv`, `check-fuzz-manifest` and registry-driven replay bounds |
| [2026-12-06-180-check-os-closed-grammar](2026-12-06-180-check-os-closed-grammar.md) | Issue #180: check-os compares each implemented row with ADR 0005 both ways under a closed grammar; operand predicates listed as not yet checked until #348 |
| [2026-12-06-282-glm-patch-protocol-stage-a](2026-12-06-282-glm-patch-protocol-stage-a.md) | Issue #282: Stage A plan and probe review evidence, measurement entries and the inspected hosted CI test contexts under Decision A |
| [2026-12-06-348-check-os-operand-predicates](2026-12-06-348-check-os-operand-predicates.md) | Issue #348: check-os proves ADR 0005 operand predicates, roles and origins, leaving 11 pinned clauses for #343 (nine evidence clauses and two source rules) and #348's row 14 `role(received_fd)` until #343's evidence is current on both GNU targets |
| [2026-12-06-workflow-gemini-neon](2026-12-06-workflow-gemini-neon.md) | Gemini seats on Neon, with Carbon at the same effort as a recorded fallback, and which Gemini pins are calibrated |
| [2026-12-08-55-rx-stage-a](2026-12-08-55-rx-stage-a.md) | Issue #55: stage A observations and review of the capture-backed Rx specification revision |
| [2026-12-08-356-adr-0009](2026-12-08-356-adr-0009.md) | Issue #356: ADR 0009 design and security reviews, macOS probe and public evidence |
| [2026-12-11-workflow-codex-implementer](2026-12-11-workflow-codex-implementer.md) | PR #363 makes codex the default implementer, updates the GPT and GLM pins, records the Mythos preference and aligns ADR 0002 |
| [2026-12-12-365-workflow-lint](2026-12-12-365-workflow-lint.md) | Issue #365: actionlint and ShellCheck in both workflows and aggregate checks derived from each workflow's jobs, reviewed by GLM and DeepSeek at `6f0f6d00` |
| [2026-11-21-m2a-33-events](2026-11-21-m2a-33-events.md) | PR #142 (issue #94, part 1) covers `ironafs-events`, its specification, the journald and syslog encoders and the server-text ruling through `c7f246d5` |
| [2026-12-12-367-check-length](2026-12-12-367-check-length.md) | Issue #367: `cargo xtask check-length` enforces rule 10's note on Rust files over 3,000 lines, reviewed by GLM and DeepSeek at `67e79ae1` with the block-style SPDX header ordering fixed in `1b4af6db` |
| [2026-11-21-m2a-79-sim](2026-11-21-m2a-79-sim.md) | Issue #79, part (a): the simulator's baton scheduler, trace, replay and interleaving witness |
| [2026-11-21-m2a-96-simmodels](2026-11-21-m2a-96-simmodels.md) | Issue #96, part 1: the simulator's VL and fileserver models, read side |
| [2026-11-21-m2a-96-simmodels-part2](2026-11-21-m2a-96-simmodels-part2.md) | Issue #96, part 2: callback calls from the fileserver model, A14 continuity and the model front end |
| [2026-12-12-149-reuse-report-b](2026-12-12-149-reuse-report-b.md) | Issue #149, stage B: `cargo xtask reuse-report --require`, the independent completeness check, the CI step and the review instructions, reviewed by GLM and DeepSeek at `bd123ae1` |
| [2026-12-12-149-reuse-report-a](2026-12-12-149-reuse-report-a.md) | Issue #149, stage A: `cargo xtask reuse-report`, its self-test and historical fixtures, reviewed by GLM and DeepSeek through fix round 5 (`08f3bba0`), with the whole-change read repeated at the round 5 head |
| [2026-12-12-366-check-rollup](2026-12-12-366-check-rollup.md) | Issue #366: the `land-change` skill reads GitHub's check rollup for the candidate and approved PR head, reviewed by GLM and DeepSeek at `e5e2f700` |
| [2026-12-12-335-forced-hook-install-cleanup](2026-12-12-335-forced-hook-install-cleanup.md) | PR #361 closes #335. A forced hook install leaves the staged name alone after a successful rename, even when reporting the backup fails. |
| [2026-12-12-149c-issue-briefs](2026-12-12-149c-issue-briefs.md) | Issue briefs for #373 (replay choices), #374 (`Role::Prior`) and #375 (backfill checker), and the #149 body edit |
| [2026-12-12-373-trailing-zeros](2026-12-12-373-trailing-zeros.md) | Issue #373. The shrinker and exhaustive sweep share one helper for trimming replay choices, reviewed by GLM at `077a60eb`. |
| [2026-12-12-374-role-prior](2026-12-12-374-role-prior.md) | Issue #374: tests for the prior workflow role, reviewed by GLM at `0a852fdf` and extended to a non-main branch in `ffc60ff7` |
| [2026-12-13-379-382-os-test-sharing](2026-12-13-379-382-os-test-sharing.md) | Issues #379 and #382: seven Linux Miri stand-ins share errno per thread and four OS validators share a determinism check, reviewed by GLM at `d3bcc26c` |
| [2026-12-13-383-384-finding-lines](2026-12-13-383-384-finding-lines.md) | Issues #383 and #384: `xtask` shares the conversion of self-test findings and rule violations to diagnostic lines, reviewed by GLM at `6e00cb86` with an extra read by Gemini |
| [2026-12-13-393-inventory-reader](2026-12-13-393-inventory-reader.md) | Issue #393. The ADR 0005 reader reports malformed rows and the tests check the full ordered inventory. Class S review through `4df2b7c1`. |
| [2026-12-13-394-brief](2026-12-13-394-brief.md) | Issue #394's filing reviews, prerequisite approval and filing chronology. |
| [2026-12-14-394-a6-amendment](2026-12-14-394-a6-amendment.md) | Issue #394's proposed class S amendment, interface comparison, holds, sweep and evidence plan. |
| [2026-12-14-401-header-mirror-adr](2026-12-14-401-header-mirror-adr.md) | Issue #401, ADR 0011. Class S pre-code review of the Linux ABI header mirror, two design fix rounds and three deferral rulings, plus ADR change review and fix rounds 1–4, whole-change reads, the security delta and the record redesign. |
| [2026-12-14-402-header-mirror-check](2026-12-14-402-header-mirror-check.md) | Issue #402. Class S review of Linux ABI header mirror enforcement, one design fix round, code and security reviews, and the consistency pass through `fc4df348`. |
| [2026-12-14-403-validator-adr](2026-12-14-403-validator-adr.md) | Issue #403. Pre-code design, parser deferral and first change review of ADR 0010's Linux role ID and capability validators. |
| [2026-12-14-group3-shared-helpers](2026-12-14-group3-shared-helpers.md) | Issues #380, #387 and #388. Class I review at `b19fb485` for fixture cleanup, token source lines and ABI and OS self-test command names. |
| [2026-12-15-381-volume-fixture](2026-12-15-381-volume-fixture.md) | Issue #381. Class I review at `5f337f76` for the shared volume-offline fixture in the encoder tests. |
| [2026-12-15-389-state-os-helper](2026-12-15-389-state-os-helper.md) | Issue #389. Class I review at `c0fec5af` for sharing the cell runtime argument helper in state tests. |
| [2026-12-15-397-gemini-repo-access](2026-12-15-397-gemini-repo-access.md) | Issue #397. Class P review of Gemini seats reading the repository, two fix rounds, the whole-change read, and the first recorded run's read, input and turn checks. |
| [2026-12-15-415-workflow-comment-repin](2026-12-15-415-workflow-comment-repin.md) | Issue #415. Class S review of the live dump-test comment refresh and workflow blob repin, including one design fix round, code and security reviews, and the consistency pass at `230db750`. |
| [2026-12-15-395-closed-list-rendering](2026-12-15-395-closed-list-rendering.md) | Issue #395. Class S review of ADR 0005 closed-list rendering agreement, the link-reference design addendum and the consistency pass through `afe26dd2`. |
| [2026-12-15-423-substituted-origin-plant](2026-12-15-423-substituted-origin-plant.md) | Issue #423. Class I review at `c83ccfbe` for restricting the substituted-origin plant to its report row. |

ADRs record their rounds in their own Review sections
([docs/adr/](../adr/README.md)). Companion reviews of probes or
evidence can also have a record indexed here.

## The format

Use `YYYY-MM-DD-<slug>.md` for a review record. It lands in the same squash
commit as the change ([ADR 0002](../adr/0002-ai-use-and-attribution.md)). Each
record lists:

- **every seat:** agent id, served model, effort and verdict, and for a
  GPT seat its route (the codex CLI or the API, `docs/workflow.md` §2);
- **every finding:** what it was, its `origin:` (pre-existing, or
  introduced by fix round N) and `kind:` (correctness, contract,
  consistency between parts, missing mechanism, or other), and whether it
  was fixed, refuted (with the evidence) or deferred (with where it is
  tracked);
- **every round:** each dispatch's quota headroom where the lane reports
  it (no cost figures), and "uncalibrated on IronAFS" beside each verdict
  from an uncalibrated pin ([workflow](../workflow.md) §2, "Model routing");
- **from round 3 on:** the convergence note ([workflow](../workflow.md) §3,
  step 7), and for each fix round past the second, the controller's
  request, its recommendation, the owner's answer with its date, and the
  controller's check of the updated note before that round;
- **every fix round:** each fix's acceptance evidence ([workflow](../workflow.md)
  §3, step 7);
- **a whole-change read** ([workflow](../workflow.md) §3, step 8): its pins
  (target base, pull request head, candidate squash tree), the files read,
  the verdict, and any basis for carrying it forward to a later candidate.

Records are written from the lanes' output and redacted: no paths outside the
repository, hostnames, cell names, keys or other projects. Raw transcripts are
not published, because they can contain secrets and personal data.

## Recording the consistency pass

Use a level 2 or 3 heading with the exact title `Consistency pass`. The
section ends at the next heading of the same or a higher level.
`Consistency pass backfill` is a separate title. Write the lines outside
code fences, as in this example.

```text
## Consistency pass

Commit: 0123456789abcdef0123456789abcdef01234567

- [reuses] crates/example/src/lib.rs:7 - read	fn	90..135 | Calls the existing decode helper.
```

Give exactly one `Commit:` line per section, with the reviewed commit's
40 lowercase hex digits. Use the pull request head or an ancestor.
The paths in [scope](../workflow.md#3a-reuse-and-consistency) must agree
at that commit and the head, and at their respective merge bases with
the pull request base. Record edits alone leave the pass current.

For each `added` or `changed` row, copy the three fields after the status
from `cargo xtask reuse-report <merge-base>..<commit>`. Keep both tabs in
`path:line owner name<TAB>kind<TAB>start..end`. Write one list item on
one line, with one of these labels and text after ` | `.

- `[reuses]` names the item reused and where it is used.
- `[extends]` names the item extended.
- `[new]` names the sites compared when no equivalent was found.
- `[departure]` names the difference and gives the reason.
- `[finding]` names the item to reuse or extend and gives the disposition.

Cover functions, constants, statics, types and named closures, even
when there are no candidates. You may split the pass across records.
Give each identity exactly one verdict across all sections in records
the pull request adds or modifies. CI refuses missing, duplicate or
unrelated verdicts. With no added or changed definitions CI requires
no record.

CI refuses `[new]` when that identity's highest score is **100 or more**.
Name and types alone reach 80. An equal name and initializer reach 100.
The threshold includes tests, doubles, simulators, fuzz targets and
sibling trait methods. Use `[departure]` to explain why separate
implementations are necessary. Below 100 or without hits, `[new]` still
needs a comparison. A low score can hide a partial copy.

Name the verdict writer and the verifier from a second non-author family.
Give both consistency pass pins from workflow §2. Refer to the single
list above for the identities each covered. The verifier checks each
label and reason against the pinned diff, code and full candidate report,
including rows without hits. A relabelled copy fails the actual-use check.
Record findings and corrections. Regenerate after scoped changes and
verify the final set including revised reasons. Missing coverage, an
unavailable seat or an open finding blocks finalisation. Apply §3 step 5's
exclusions and §2's embargo rule.

State which candidates each seat inspected. Give the report's floor and
cap and note any cut count by item. Account for the manual comparisons
in [§3a](../workflow.md#3a-reuse-and-consistency), including the sites
compared and the result. Use ordinary prose for manual, moved, removed,
declaration and context rows. Scores and counts guide the search.
