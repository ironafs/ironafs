<!-- SPDX-FileCopyrightText: 2026 IronAFS contributors -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record for #415, refreshing the pinned dump-test comments

Class S. Branch `issue-415`. Base
`697fbc12f71dcd31ee1b1806d8ed1d172964a318`, tree
`40aaf34efe9e56f1a115c29cccc150ccf4d3e91d`. The implementation is
`230db7508b2aa604417b4b9b94f7988378e9339f`, tree
`fe5a61d3c0766a988ad10208913db15249816cbb`.

## What the change does

The two live dump-test comments identify the exec-reset tests and the
per-attempt setter rule in ADR 0005 sheet 11. #282 carries the direct
setter-reset and exec-gap evidence. The policy pins the refreshed PR
workflow both with and without `ci-ok` and the refreshed main-push
workflow. The two previous PR pins rotate into the Base, Default and
Prior allowlist. The scoped implementation diff contains the two live
workflows, the policy and its unit test, and the shared self-test.
[ADR 0005, sheet 11](../adr/0005-ironafs-os.md#2-the-closed-list).

### Departures from neighbours

The live workflows each retain the same inline wording beside their own
root-test step. They are reviewed and pinned independently. The archived
mixed-CI fixture keeps its historical wording and exact bytes for the
accepted measurement destination.

The prior-base reconstruction uses the existing guarded replacement to
restore the old comment. The prior snapshot includes both length checks,
so the earlier repin's step-removal splice would produce different
bytes. The literal for the old comment belongs in the self-test because
the live include supplies the refreshed text. The PR and main-push
comment plants sit beside the PR-only cases because each independently
edits a different definition and keeps its sibling pristine.

## Seats and departures

`codex:gpt-6.2-sol` wrote both design versions and implemented the
change at high effort. OpenAI is the author family and is excluded from
the required review seats. Quota headroom was not reported by any lane.
The Gemini security seats used a tracked-only clone with repository
access, a departure from [workflow §2](../workflow.md#2-roles-and-lanes)
pending #397.

## Pre-code design and fix round 1

The pre-code pin was `697fbc12`. Design v2 has SHA-256 prefix
`02f5536eb678d123`.

| Scope | Seat and agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|---|
| v1 | Design, `glm` | `glm-5.3` | high | Void, incomplete at 60 turns | not reported |
| v1 | Design resume, `glm` | `glm-5.3` | high | PASS, one minor report (F2), uncalibrated on IronAFS | not reported |
| v1 | Design, `deepseek` | `deepseek-flash` | max | Void, incomplete at 80 turns | not reported |
| v1 | Design resume, `deepseek` | `deepseek-flash` | max | PASS, zero findings | not reported |
| v1 | Security, `gemini` | `gemini-4-neon-high` | high | PASS, one minor (F1), uncalibrated on IronAFS | not reported |
| v2 | Scoped F1 verification, `gemini` | `gemini-4-neon-high` | high | PASS, F1 fixed, zero findings, uncalibrated on IronAFS | not reported |

GLM resumed in the same session. DeepSeek completed on resume and
independently recomputed all five predicted pin entries and both
comment-plant IDs. Each matched.

| Finding | Origin and kind | Disposition and acceptance evidence |
|---|---|---|
| F1, Gemini minor. The design claimed a stale base pin would fail the positive. Only a one-off probe covered `PR_BASE_BLOBS[1]`, the prior PR without `ci-ok`. | `origin: pre-existing` (design v1), `kind: missing mechanism` (test coverage) | The controller confirmed the gap at `policy/tests.rs:15–20` and `self_test.rs:647–667` at pickup. V2 added the no-`ci-ok` Base/Default positive and Candidate refusal, and made the policy test iterate every base entry for Prior acceptance and Candidate and Merge refusal. The same Gemini pin verified the fix. The disposable stale-entry run below caught the missing second entry. |
| F2, GLM minor report. Its sandbox prevented independent recomputation of the predicted blob IDs. | `origin: pre-existing` (review environment), `kind: other` | Closed as a review-environment limitation. DeepSeek independently recomputed the IDs and obtained the predictions. The design required no change for this report. |

One design fix round closed F1. The scoped verification reported zero
findings.

## Implementation and code review

All code and security seats covered `697fbc12..230db750`.

| Seat and agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|
| Code, `glm` | `glm-5.3` | high | Void, DNS lookup failure (ENOTFOUND) after 74 turns | not reported |
| Code resume, `glm` | `glm-5.3` | high | PASS, zero findings | not reported |
| Code, second family, `deepseek` | `deepseek-flash` | max | PASS, zero findings | not reported |
| Security, `gemini` | `gemini-4-neon-high` | high | PASS, zero findings, uncalibrated on IronAFS | not reported |

GLM resumed in the same session, recomputed the full PR and main pins
and the PR prefix `6afcdbf5` from committed bytes, and checked the
tests by removing the rules they assert. Gemini ran inspection,
self-test, the workflow-filtered nextest suite and Clippy in its
clone. Its recorded tool calls read repository files and the CLI's
retained output from earlier steps of that same run.

## Acceptance evidence

### Criterion 1, comment-only edits and pinned snapshots

INSPECTED. #415 was filed and linked from #394 on 2026-12-14. The
owner accepted #394 on 2026-12-15. It landed via #416 as
`f26e7485e108e2d23e370ee2f3d861c13ce1c2fe`, an ancestor of pickup.
Its tree `5fc3191589801708f0c5ffaf0ebff83925f3f2e2` matches reviewed
head `3c6c7cf7`. [#394 sweep and owner ruling](2026-12-14-394-a6-amendment.md#supersession-sweep).

The identical live hunks start at `.github/workflows/ci.yml:256` and
`.github/workflows/ci-main.yml:247`. The workflow commands, jobs,
permissions and triggers retain their pickup bytes.

```diff
-        # another uid, through nextest's target runner. The direct id-change
-        # reset is not observed: no site changes an id. The set-id case's
+        # another uid, through nextest's target runner. The dump tests cover
+        # exec resets. ADR 0005, sheet 11, requires the dump controls after
+        # each attempted ID setter. Direct evidence for setter resets is
+        # due separately. The set-id case's
```

EXECUTED. `git hash-object` on the live files and fixture agreed with
their Git tree blobs at both revisions. The no-`ci-ok` ID uses the exact
prefix before `\n  # Remove this compatibility job`, hashed with
`git hash-object --stdin` and no added newline. Independent in-memory
predictions and recomputation from committed bytes agreed with the
policy.

| Pin | Pickup `697fbc12` | Reviewed `230db750` |
|---|---|---|
| `PR_BLOBS[0]` | `827321e54bd80efe1a0135297f20f2827b2f419f` | `03a1757f19f26a68fe45540eef60f99ab0e1bd45` |
| `PR_BLOBS[1]` | `b72503af2bc7068afda0b6ddd3a05462aaa62a74` | `6afcdbf51c63ac9d9fd4c670f302cca162aacbe0` |
| `PR_BASE_BLOBS[0]` | `42cce578ef0ffb5a4907930997ab0735381b5c9a` (retired) | `827321e54bd80efe1a0135297f20f2827b2f419f` |
| `PR_BASE_BLOBS[1]` | `d09fe19347e39fc38474f84f5e1e6dc0597f64a8` (retired) | `b72503af2bc7068afda0b6ddd3a05462aaa62a74` |
| `MAIN_BLOB` | `bf66946affe59048c0c3139b53742848b50a8156` | `a926e80edf3290a27a3dc2fa46f00e8857f15e09` |
| `MIXED_CI_BLOB` | `ad76a3f6596f91129b497cd783f472707a963b63` | `ad76a3f6596f91129b497cd783f472707a963b63` |

A temporary probe captured the actual bytes returned by
`approved_pr_base()`. `cmp` exited 0 against
`git cat-file blob 697fbc12:.github/workflows/ci.yml` both with and
without `ci-ok`. The captured hashes are the two rotated base pins.
Both length checks occur in the reconstructed bytes. Since manifest
admission has one main pin for all roles, the base tests supply the
refreshed main-push definition throughout to isolate the PR rotation.

The diff of `crates/xtask/tests/fixtures/workflows/mixed-ci.yml` is
empty. Its line 214, “no site changes an id,” is historical. The
fixture still matches the archived PR workflow at `572907fe`.
`MIXED_CI_BLOB` and its conditions continue to require the exact
two-file pair and an attested clean measurement destination with the
existing ref, role and trigger checks. [#394 sweep annotation and
2026-12-14 ruling](2026-12-14-394-a6-amendment.md#supersession-sweep).

### Criterion 2, workflow admission

EXECUTED by the implementer on macOS arm64 on 2026-12-15. With only
the live comments refreshed and the pickup pins in place, plain
inspection exited 1 with both filenames and the exact diagnostic
`unreviewed workflow definition: shell, action, data flow or syntax differs from the approved blob`.
The CLI self-test exited 1 and focused nextest exited 100 at
“the split PR workflow.”

On the reviewed implementation tree the following commands exited 0.

| Command | Result |
|---|---|
| `cargo --locked xtask check-workflows` | Classified both refreshed definitions. |
| `cargo --locked xtask check-workflows --self-test` | Passed the split workflows, the equivalent trigger and the PR without `ci-ok`. Both comment plants and “review of the merge commit” were refused as unreviewed definitions. The main-push terminal control passed structural checks and was refused at pin matching. |
| `cargo nextest run -p xtask --retries 0 --no-tests fail` | 1,221 passed, including the policy test covering Prior acceptance and Candidate and Merge refusal for both rotated pins. `review_mixed_ci_requires_the_clean_measurement_destination` retained its unverified-destination refusal and accepted the attested archive with “mixed CI, no route from this destination.” |
| `cargo fmt --all --check` and `cargo clippy --all-targets --workspace` | Passed. |
| `cargo nextest run --workspace --retries 0 --no-tests fail` | 2,270 passed and one skipped. |
| `cargo test --doc --workspace` | 80 passed. |

The self-test passed “approved PR base with the prior dump-test
comment” and “approved PR base with the prior dump-test comment and
without ci-ok” in Base and Default. It caught “approved PR base as a
candidate” and “approved PR base without ci-ok as a candidate” on
`ci.yml: unreviewed workflow definition`. With only
`PR_BASE_BLOBS[1]` stale, the full base still passed and the base
without `ci-ok` failed with that diagnostic in Base and Default
(exit 1). Restoring the rotated pin gave exit 0.

The comment-only plant OIDs were
`4036e37cd9142aa8b27a149b1bec8ee982422b8b` (PR) and
`b88977bcba4f9c6730ff1c18f28720402f9d3dbb` (main).
Each disposable build that admitted its planted ID exited 1 on
that plant's refusal assertion. The reviewed implementation refused
both with the exact diagnostic and filename.

EXECUTED by the controller at `230db750` on macOS arm64.
`cargo xtask check` exited 0, including Cargo Deny. The controller
recomputed the live and archived blob IDs and the no-`ci-ok` PR
prefix at that commit.

MISSING until CI. Hosted PR CI and landed main-push CI still owe their
run IDs, SHAs and workflow inspection and self-test results for
criterion 2.

### Criterion 3, review and landing

The pre-code, code, security and consistency reviews are recorded here.

The branch merged `main` after review (`5b033506`, keeping both review
index rows). The step 3 re-check on the merged tree found no changed
contract: `main` had added only #381's event-encoder tests and review
record, and the live workflow blobs still hash to the pinned values.

| Whole-change read | Value |
|---|---|
| Seat | `deepseek`, `deepseek-flash`, max, fresh session |
| Target base | `d33665df22c2b2b66f1555e7fd4cb1b290e18833` |
| PR head | `5b033506196d34e06d5e3523c453222a681b92d8` |
| Candidate squash tree | `1f29177d473de8fbd7460f13f948aeb064414257` |
| Files read | the full diff from the base; this record; the review index; `docs/workflow.md`; ADR 0002, 0004 and 0005 passages; the #394 and #365 records; both live workflows; the workflow policy, its tests and self-test; `workflows.rs`; the `reuse_report` require, diff and tree modules; the workflow fixtures' blob ids |
| Verdict | FAIL, one finding, fixed below |

**F3, consistency between parts.** `origin:` introduced by the merge
`5b033506`. `kind:` consistency between parts. The consistency pass named commit `230db750`. After the
merge, the scoped diff from that commit to the head includes the #381
test files, so `cargo xtask reuse-report --require` refused it as a
stale commit. EXECUTED by the controller:
`cargo xtask reuse-report --require d33665df 5b033506` exited 1 with
`stale commit 230db750…: crates/ironafs-events/src/journald/tests.rs
differs`. **Fixed** in this record: the report for `d33665df..5b033506`
has the same seven rows, two manual paths and one removed row as
`697fbc12..230db750`, byte for byte in status, identity and kind, so the
verdicts carry over and the pass now names `5b033506`. The fix changes
only this record; the substantive diff the read covered is unchanged.
DeepSeek verified the fix in the same session, with zero findings. The
landing candidate after this bookkeeping is the PR head that adds it;
the read carries forward because every later change is to this record.

MISSING. The owner's decision, the merged pin recomputation and the
landed CI evidence remain to be recorded.

## Consistency review

The report for `697fbc12..230db750`, and after the merge of `main` the
report for `d33665df..5b033506`, has seven verdicts, two manual
workflow paths and one removed row. It uses floor 40 and cap 5. The
cap cut 57 matches for `self_test::run` and three for
`check_admission`. The latter has the sole top score of 100, for
the terminal-coverage sibling `check_terminals`. The reasons below
record the candidate and neighbour comparisons. The implementer's
reports against HEAD and the merge base agreed.

| Seat and agent | Served model | Effort | Verdict | Quota headroom |
|---|---|---|---|---|
| Verdict writer, `glm` | `glm-5.3` | high | Void, DNS lookup failure (ENOTFOUND) | not reported |
| Verdict-writer resume, `glm` | `glm-5.3` | high | Seven verdicts, no reuse findings, uncalibrated on IronAFS | not reported |
| Second-family verifier, `deepseek` | `deepseek-flash` | max | PASS, all 10 rows checked, zero corrections | not reported |

The branch merged `main` again after #389 landed (`4f8658a6`), keeping both review index rows. `main` had added only #389's state-test change and record, which touch no contract this change relies on. The reuse rows for `d554e5c5..4f8658a6` are identical in status, identity and kind to those the read covered, the substantive diff is unchanged, and the read carries forward on that basis.

The branch merged `main` a third time after #397 landed (`395ae64d`), keeping
both review index rows. #397 changed `docs/workflow.md` and the
`review-lanes` skill: Gemini review seats read a tracked-only snapshot,
with their reads checked against the brief. This change's Gemini seats
already ran that way as recorded departures; the code security seat's
recorded reads were repository files and the CLI's own output from
earlier steps of the same run, which the new rule counts as in scope. No
contract this change relies on changed. The reuse rows for
`0652209b..395ae64d` are identical in status, identity and kind, the
substantive diff is unchanged, and the read carries forward.

## Consistency pass

Commit: 395ae64d90a8c9c4d8b35d0541103fa739381103

- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | Extends the approved candidate pin list by the established roll-forward to the fresh ci.yml blobs (03a1757f, the head ci.yml blob verified with rev-parse, and 6afcdbf5), necessary because the sheet-11 dump-test comment refresh changed the bytes the policy pins exactly.
- [extends] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	890..1022 | Extends the base-snapshot pin list with the previous PR_BLOBS pair (827321e5, the base ci.yml blob verified with rev-parse, and b72503af) as approved Base/Default/Prior snapshots with the prior dump-test comment, while the diff leaves reviewed_blob's role gating untouched.
- [extends] crates/xtask/src/workflows/policy.rs:28 - MAIN_BLOB	const	1023..1090 | Extends the single main pin to a926e80e, the head ci-main.yml blob verified with rev-parse, since the same comment refresh changed that pinned file's bytes.
- [reuses] crates/xtask/src/workflows/policy/tests.rs:15 - reviewed_blob_refuses_base_only_pr_blobs_for_candidate_and_merge	fn	460..838 | Calls the existing reviewed_blob reader (policy.rs:178) for each refreshed base-only blob, refusing Candidate and Merge, instead of copying its role gating; the listed sibling at tests.rs:25 covers a fake unapproved blob, so it does not fit.
- [extends] crates/xtask/src/workflows/self_test.rs:492 - run	fn	17091..19881 | Extends this run's case sequence with the two changed-dump-test-comment refusals built through the module's existing replace/inspect/check helpers; the sibling runs (seams/self_test.rs:1175, check.rs:20, census/self_test.rs:27, and check_admission itself) are other checks' self-tests, and none fits these planted cases.
- [reuses] crates/xtask/src/workflows/self_test.rs:627 - approved_pr_base	fn	21897..22618 | Calls the existing replace helper (self_test.rs:444) to revert the fresh four-line comment to the prior two-line one instead of the old hand-rolled split_once/format! glue; the floor candidates (abi.rs:1399 host_target, clauses.rs:418 impl_count, trailers.rs:111 head_message) are unrelated helpers.
- [extends] crates/xtask/src/workflows/self_test.rs:644 - check_admission	fn	22620..25938 | Extends the admission case sequence with the without-ci-ok base and its refusals by calling approved_pr_base, admission_inventories, inventory, evaluate, inspect and check; check_terminals (top score 100) is the terminal-coverage sibling rather than an admission path, so [new] is ruled out and no candidate fits.

Manual paths. Both live workflows edit the same root-test step with
the identical two-line to four-line comment change. Each step still
prints its log before checking the exit status and requires a PASS
marker per named test. The historical mixed fixture keeps its exact
reviewed blob and remains outside this diff.

Removed row. The prior-only policy test at
`crates/xtask/src/workflows/policy/tests.rs:15` is subsumed by
`reviewed_blob_refuses_base_only_pr_blobs_for_candidate_and_merge`.
The new test retains disjointness, Prior acceptance and Candidate
refusal for each refreshed entry, and asserts Merge refusal.

Both compatibility splits share one marker binding. The embedded
comment text is exact fixture data for the byte checks. The new cases
reuse existing helpers. The consistency seats reported no copies to
replace and required no verdict corrections.

Written by codex:gpt-6.2-sol.
