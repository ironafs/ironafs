<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Issue brief reviews for #373, #374, #375 and the #149 body edit

**INSPECTED.** The December 12, 2026 Pacific filing record lists three Class I issues and the edit to #149. The drafts, review reports, fix diffs, permissions and pickup report are kept privately by the maintainer. Revision IDs below are SHA-256 prefixes of the drafts. The source references for #373 and #374 use `4442a47f`. The backfill in #375 and #149 uses `7646d16c`.

Each run counts one completed review answer or implementer read. The verdicts describe brief readiness. The resumed consultations supplied findings and fix checks. Counts follow the numbered findings. Only explicit severity grades are reported. Correctness and contract describe the kind of defect. GLM’s [document calibration](2026-11-27-48-glm54-document-calibration.md) covers `glm-5.4` high for ordinary pre-code design review. Quota headroom was unavailable.

**PROPOSED.** The acceptance checks and checker behaviour below describe what the revised briefs require. The permissions cover the briefs alone.

**EXECUTED.** On December 12 Pacific in the local checkout at `077a60eb81da`, `shasum -a 256` and an in-memory Python comparison checked the retained drafts and final texts. Replaying the four fix diffs for #373 and #374 reproduced the review pins. Replaying the #149 body diff reproduced the final text. The #375 rules have the same digest in the last draft and final text. **NOT INSPECTED.** Live tracker bodies and subsequent code reviews.

## #373 · Trim replay choices in one place (issue A)

Claude Code `claude-opus-5-5` wrote this brief and #374. DeepSeek and GLM read both through headless Claude Code. Codex read both as the prospective implementer through the Codex CLI. The first full and focused reads covered different revisions on both issues. The evidence does not establish a same-revision pair for those reads under [workflow §3 step 3](../workflow.md).

| Revision | Seat and scope | Verdict and findings |
| --- | --- | --- |
| Original `4239c0ffa1b5` | `deepseek:deepseek-flash` max, full | READY WITH CHANGES, 4 ungraded (uncalibrated on IronAFS) |
| Fix 1 `f2cd2bbf8bdf` | `glm:glm-5.4` high, focused | READY WITH CHANGES, 3 ungraded groups, including a minor import correction |
| Fix 2 `0777e6cf04e8` | `glm:glm-5.4` high, verification | READY, 3 fixed, 0 new |
| Fix 2 `0777e6cf04e8` | `codex:gpt-6.3-astra` xhigh, implementer | READY WITH CHANGES, 3 ungraded, including 1 correctness error (uncalibrated on IronAFS) |
| Fix 3 `37147acd19e4` | `codex:gpt-6.3-astra` xhigh, verification | READY, 3 fixed, 0 new (uncalibrated on IronAFS) |

- **Pre-existing evidence and contract gaps.** Fix 1 moved the future grep result to the pull request, searched the symbol to show the definition and callers, named `source.rs` and cited §3a for visibility. It kept the path tests and specified one direct test of trimming.
- **Regression and visibility.** Fix 2 replaced the impossible sweep replay with a shared generator and predicate, required exact results with an interior zero and trailing zeros in the input, and required `pub(crate)` without a `lib.rs` re-export. It named `source/tests.rs` and corrected fix 1’s claim that both callers import directly from `source`.
- **Correctness and test sensitivity.** A sweep’s first failure and a shrinker’s local minimum can differ. Fix 3 gave five binary draws one failing input, `[1, 0, 1, 0, 0]`, within a sweep bound of 32. Both paths must return `[1, 0, 1]`. A separate recording, asserted raw before shrinking with zero budget, isolates the initial trim. The structural check distinguishes four production calls from imports and tests and requires inspection for renamed copies.

**Convergence and permission for #373 and #374.** The December 12 note records four findings each, then three each, then zero for A and one minor for B at GLM verification. The #374 table also shows the error within the partially fixed finding. The implementer found three and four further points, including the failure-selection error above. The owner replied “Approve fix round 3 for issues A and B.”

**Filed as #373**, final draft `37147acd19e4`. On December 12 Pacific (2026-12-13 04:48Z), the owner replied “Approve filing issues A and B as shown.” **5 review runs** including two implementer reads. **0 acceptance defects at pickup.** The implementer confirmed identical bodies, checked all four callers and reported no contradiction.

## #374 · Test the workflow policy for `Role::Prior` (issue B)

| Revision | Seat and scope | Verdict and findings |
| --- | --- | --- |
| Original `863140daf34f` | `deepseek:deepseek-flash` max, full | READY WITH CHANGES, 4 ungraded (uncalibrated on IronAFS) |
| Fix 1 `36fe73da0455` | `glm:glm-5.4` high, focused | READY WITH CHANGES, 3 ungraded |
| Fix 2 `b0024dcc0327` | `glm:glm-5.4` high, verification | READY WITH CHANGES, 2 fixed, 1 partial with an ungraded refusal error, plus 1 minor wording note |
| Corrected fix 2 `4240e4f7c0ac` | `codex:gpt-6.3-astra` xhigh, implementer | READY WITH CHANGES, 4 ungraded (uncalibrated on IronAFS) |
| Fix 3 `dc20b1b91671` | `codex:gpt-6.3-astra` xhigh, verification | READY WITH CHANGES, 3 fixed, 1 partial and 1 new ambiguity, both ungraded (uncalibrated on IronAFS) |

- **Pre-existing accuracy and coverage.** Fix 1 corrected both source locations, distinguished the four manifest tests from their shared `MINIMAL` fixture, required a separate populated fixture and made the measurement self-test mandatory. Only the manifest test must obtain Prior by parsing. Policy tests may pass the role directly. Both briefs now cite §3a for reuse.
- **Binding and false passes.** Fix 2 corrected the number of `MINIMAL` users, isolated Prior from shared admission inventories, required a prior distinct from the head and checked its bound reference and commit. It required the two-file archive with Candidate and destination on the measurement reference. GLM caught a new error in the refusal case. The corrected draft requires Prior outcomes on success and both Prior violations with no Prior outcome on refusal.
- **Fix 3 under the A and B permission.** Separate valid commit-only and reference-only mutations exercise both binding checks. The direct evaluator appends Prior to the existing fixture and checks exact role-qualified results. A valid-reference change from Prior to Other exercises the two role guards skipped by a bad reference. The rationale now describes contamination of the parked case, which can tolerate extra violations.
- **Final text, inspected.** The last revision requires Candidate success even after the Prior reference changes, restores the exact `(1) sole pull_request trigger required` diagnostic and resets the successful fixture before changing only the role. This leaves Base and Default alone. **MISSING.** A further reviewer verdict on that wording.

**Filed as #374**, final draft `8ffcbc634deb`. On December 12 Pacific (2026-12-13 04:48Z), the owner replied “Approve filing issues A and B as shown.” **5 review runs** including two implementer reads. **Acceptance defects** — not yet picked up. The count will be completed in #374’s own pull request.

## #375 · Have `xtask` reproduce and check the #149 backfill record

Codex `gpt-6.3-astra` wrote the checker brief and revised the slim #149 edit through the Codex CLI at xhigh. Claude Code `claude-opus-5-5` also wrote the #149 text. GLM and DeepSeek reviewed through headless Claude Code. Their first reads paired a full and a focused review at the same pin for each brief.

The checker and slim revision tables list the 17 completed reports once each. Each fix 1–3 report covered the corresponding revision in both tables. We count it under the brief the reviewer started with. Both final checks covered #375 alone, including GLM’s continuation from the slim review. A timeout on GLM’s first checker read and a turn limit on DeepSeek’s first slim verification each led to a continuation that completed the same report.

| Checker revision | Seat and scope | Verdict and findings |
| --- | --- | --- |
| Original `535bb89c23fb` | `glm:glm-5.4` high, full | NOT READY, 9 ungraded, including a minor packing detail |
| Original `535bb89c23fb` | `deepseek:deepseek-flash` max, focused | READY WITH CHANGES, 8 ungraded (uncalibrated on IronAFS) |
| Fix 1 `a7b402e7a047` | `glm:glm-5.4` high, verification | READY WITH CHANGES, 9 fixed, 4 new ungraded checker findings. Slim ready with 1 carryover minor |
| Fix 1 `a7b402e7a047` | `deepseek:deepseek-flash` max, verification | READY WITH CHANGES, 7 fixed, 1 partial, 4 ungraded findings (2 checker, 2 slim), uncalibrated on IronAFS |
| Fix 2 `4e433fbc1d7f` | `glm:glm-5.4` high, verification | READY on both, 4 fixed and slim minor closed, 0 new |
| Fix 2 `4e433fbc1d7f` | `deepseek:deepseek-flash` max, verification | READY WITH CHANGES, 3 ungraded (1 slim, 1 checker, 1 remaining Windows concern), uncalibrated on IronAFS |
| Fix 3 `0db991cf578f` | `deepseek:deepseek-flash` max, changed lines | READY WITH CHANGES, 1 partial checker fix, the manual template minor (uncalibrated on IronAFS) |
| Final minors `7753a19b1419` | `glm:glm-5.4` high, changed lines | READY, template fixed, Windows clarification checked, 0 new |
| Final minors `7753a19b1419` | `deepseek:deepseek-flash` max, changed lines | READY, template fixed, Windows clarification checked, 0 new (uncalibrated on IronAFS) |

- **Original contracts and missing checks.** On December 12 Pacific (2026-12-13 03:58Z), the owner replied “Agreed: one fix round on both briefs as recommended, then the three cheap wins.” Fix 1 specified tuple ordering and target unions for packing, file and Git inputs, the inventory stream and search names, closed field values and references, and ordered unique inspections followed by keyed evidence. It separated fixture acceptance from #149’s operational work, named the landed suppliers and aligned the pull request scope with #149. It allowed the restored root as a terminal, checked deletion and reintroduction gaps, specified checksum fallback and derived author exclusions from touched commits and their trailers.
- **Original audit and calibration gaps.** Fix 1 linked each read and failure to an attempt and return, derived clean status from all logged attempts, and tied pattern, sheet, actual decisions and removal to the fixture. It specified a committed placement draw, reveal bytes and publication order, bound the plan to manifests, deliveries and receipts, and extended holds to manual, root and history work. Deletions and declarations end with evidence. Plants and controls appear as ordinary assignments. A failed pair invalidates the whole return.
- **Fix 1 defects, including those found on the slim reads.** On December 12 Pacific (2026-12-13 04:48Z), the owner replied “Approve round 2 on the slim #149 edit and the checker issue as scoped.” Fix 2 specified pilot bundle filenames and pair checks, embedded the reviewed rules at compile time, disabled inferred renames and named the move links. It reserved `route=0` for non-batch work, restored #149 as supplier of the decision and removed the private note requirement. A read is an attestation linked to a return. The checker cannot prove human judgment. Host-specific hash tests replaced an impossible two-platform execution requirement. DeepSeek kept the untested Windows branch open.
- **Fix 2 gaps and round 3.** The four checker changes required a pilot for every dispatched combination, replaced Windows hashing with a tested refusal, limited `step=` expansion to the history unit owning the trace, and specified manual bundle files and template approval. Other units expand only through `from=`.
- **Final two minors.** Both readers found that the batch exercises could not approve a distinct manual template. All units now share the piloted template digest before task substitution. DeepSeek also flagged Windows self-test behaviour as an uncertainty. The internal `cargo xtask check` runs the refusal case everywhere and announces the Unix hashing cases it skips on Windows. Direct calls still refuse there. Both final reads covered these changed lines.

**Convergence and permission for #375 and the slim #149 edit.** The December 12 note records a drop from about eight checker concerns to one contract gap and three precision fixes, and from about six slim concerns, including weakened landed duties, to four wording fixes. The owner replied “Approve round 3 on both briefs, limited to the eight edits.” Four edits applied to each brief. The final checker changes above were recorded separately as two minors.

**Filed as #375**. On December 12 Pacific (2026-12-13 05:30Z), the owner replied “Approve the #149 body edit (sha256 d6e39280) and filing the checker issue (sha256 60a0f067).” The final text `60a0f067c6ca` omits the separate title and the draft’s disposition table. The reviewed rules digest is `06bdbc623e856caae22500561db88802db32091ce2d835517238072d809fb225`. **9 review runs** assigned to the checker, including the two final checks. There were 15 reports covering it including the six joint checks listed under #149. **Acceptance defects** — not yet picked up. The count will be completed in #375’s own pull request.

## #149 · Edit the stage C backfill decision (slim)

**Earlier proposal, inspected separately.** Two reports on the combined proposal informed the split. Neither reviewed the slim revision.

| Revision | Seat and scope | Verdict and findings |
| --- | --- | --- |
| Combined body `0af2b3c49caa` | `gemini:gemini-4-neon-high` high, cold read | FAIL, 3 blockers, 6 majors, 3 minors (uncalibrated on IronAFS) |
| Calibration diff `93e5eddb9338` | `glm:glm-5.4` high, focused | SOUND WITH CHANGES, 4 ungraded |

- **Blockers.** The split requires full reads of non-clean batches, bounded single-stratum batches, verifiable draws and holds through closure. #375 defines history block boundaries, steps, terminals, pending destinations and manual checks.
- **Majors.** The briefs align pull request scope and identities, retain scored blind controls, check authorship and batch IDs, limit empty inspection lists to justified `new` decisions, define peer and class membership at the snapshot and require manual and unchanged-root coverage.
- **Minors and calibration findings.** The checker specifies pilot triggers, measured funding, hot-spot paths and directed counts, corrected verdicts and surviving issue links, pinned replay digests, restored roots and the PR ledger. It requires isolated fixtures, distinct patterns, unchanged real reports after stripping, replacement on recognition or control failure and measured preparation and scoring time.

| Slim revision | Seat and scope | Verdict and findings |
| --- | --- | --- |
| Original `170f9cc0b072` | `deepseek:deepseek-flash` max, full | READY WITH CHANGES, 6 ungraded (uncalibrated on IronAFS) |
| Original `170f9cc0b072` | `glm:glm-5.4` high, focused | READY WITH CHANGES, 2 ungraded and 1 minor |
| Fix 1 `9c57c7cd0166` | `deepseek:deepseek-flash` max, verification | READY WITH CHANGES, 5 fixed, 1 partial, 3 ungraded findings (2 slim, 1 checker), uncalibrated on IronAFS |
| Fix 1 `9c57c7cd0166` | `glm:glm-5.4` high, verification | READY WITH CHANGES, 3 fixed, 5 new ungraded (3 slim, 2 checker) |
| Fix 2 `f1b3fb3d4ba0` | `deepseek:deepseek-flash` max, verification | READY WITH CHANGES, prior findings fixed, 2 new ungraded on slim (uncalibrated on IronAFS) |
| Fix 2 `f1b3fb3d4ba0` | `glm:glm-5.4` high, verification | READY WITH CHANGES, 4 fixed, 1 partial, 1 slim minor and 2 ungraded checker findings |
| Fix 3 `1c6eb2bb41af` | `deepseek:deepseek-flash` max, changed lines | READY, 0 new, Windows question recorded separately (uncalibrated on IronAFS) |
| Fix 3 `1c6eb2bb41af` | `glm:glm-5.4` high, changed lines | READY WITH CHANGES, 0 slim findings, 1 remaining checker template minor closed in the final checks above |

- **Original contract gaps.** Fix 1 defined the tranche boundary, clean batches, full reads and expansion. It split acceptance into evidence with named suppliers, required measured calibration overhead before funding both tranches, spelled out manual coverage, bound the blocker and reviewed rules digest, and included the checker self-test. It explicitly excludes plants and controls from coverage and yield. It also corrected the stale pull request scope flagged by the checker review.
- **Fix 1 regressions and remaining ambiguities.** Fix 2 restored unchanged-only moves, score constants, tie-breaking and output order, the real pull request head and independent checks of paths, hunks and candidate identities. The zero-definition rule now has a configuration-only fixture. Manifest discovery includes `fuzz/`. Marked tests match at the start with no path filter and type classes retain attributes and visibility. The owner supplies randomness, the checker replays the draw and plants go in ordinary callable batches.
- **Four changes under the joint permission.** Fix 3 accepts the head or an ancestor passing both §3a tree comparisons, includes the separate `fuzz/` crate in the repository search, separates scoring from change and move detection by definition kind, and restores `context` to the entries needing no verdict. For constants and statics the declared type affects changes and moves only. The checker’s remaining template point did not change the slim text.

**#149 body edited**, final text `d6e39280cfca`. On December 12 Pacific (2026-12-13 05:30Z), the owner replied “Approve the #149 body edit (sha256 d6e39280) and filing the checker issue (sha256 60a0f067).” **8 review runs** assigned to the slim edit. There were 13 reports covering it including the five joint checks listed under #375. Stage C remains parked and blocked by #375. Both tranches remain mandatory regardless of yield. The edit has no separate implementation pickup or later acceptance count yet.

Written by codex:gpt-6.3-astra for the maintainer.
