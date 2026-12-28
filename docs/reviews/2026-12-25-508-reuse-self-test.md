<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: the reuse report's self-test in CI (#508)

Class S, because it changes the workflows and the pins that admit them. Base
`5ee18e2f5639ee641488412b3938c17492aa3bde`. The reviews below read the change
before its commit; the commit holds the same content.

`cargo xtask check` ran `reuse-report --self-test`, but neither CI workflow
did, so a change of the scoring could lose a historical pair unseen. Both lint
jobs now run it. The pins of the approved workflows move by one generation:
the definitions on `main` become the base pins, which no candidate may use.

## Seats

All verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Repair plan | `gemini`, `gemini-4-neon-high`, high | used as a lead only; the implementer checked it in the code, and took over the two workflow lines and the three pins |
| Implementation | `claude-code`, `claude-opus-5-5`, high, through the Antigravity CLI, without a shell | the change |
| Checks, fix round 1 | `claude-code`, `claude-opus-5-6` | see below |
| Whole change with its security | `glm`, `glm-5.3`, max | PASS 0/0/1 |
| Whole change with its security, extra | `gemini`, `gemini-4-neon-high`, high | PASS 0/0/2; not independent, because it wrote the plan |
| Consistency pass, writer | `gemini`, `gemini-4-neon-high`, high | PASS 0/0/0 |
| Consistency pass, second family | `glm`, `glm-5.3`, max | PASS 0/0/0, all eight lines; read before one test was renamed |

## Findings

| Finding | Severity, origin, kind | Disposition |
|---|---|---|
| GLM and Gemini: the new test finds a self-test by its command, so a step in another job, or one with `if: false` or `continue-on-error`, passes it | minor, introduced by the change, correctness | The name claimed that CI runs them; it is now `both_ci_workflows_name_every_xtask_self_test`, and a comment says what binds the rest: the blob pins, which any edit of a workflow has to move under review |
| Gemini: the test takes its inventory from the usage text, so a command whose usage hides its self-test escapes it | minor, introduced by the change, correctness | Kept as a limit. All 17 commands with a self-test are in the text today, and the test names the one that CI does not run, `plant` (#73) |

## Evidence

EXECUTED on macOS Arm64, on the final content unless said otherwise:

- `cargo fmt --all --check` and `cargo clippy --all-targets --workspace`: clean.
- `cargo nextest run --workspace --retries 0 --no-tests fail`: 2,788 passed, two skipped.
- `cargo --locked xtask check-workflows`: both definitions accepted. Before fix round 1, which touches one test only, `check-workflows --self-test`, `lint-workflows actionlint shellcheck` with and without `--self-test`, and `reuse-report --self-test` passed.
- The old `ci.yml` with the new test: it failed and named `reuse-report`.
- One historical pair broken in `cases.tsv`: `reuse-report --self-test` exited 1 and named the pair. Restored: it passed.

Owed: the lint job's log on the pull request, and the first one on `main` after
the merge, with the time the new step takes.

## Consistency pass

Commit: 8bcceb6fe75fed90aa2335f2c2a4fd0e71c4bcba

The report cannot match YAML. Compared by hand: the new step in
`.github/workflows/ci.yml` and in `.github/workflows/ci-main.yml` is the same
two lines at the same place, after the self-test of `check-os`, and follows the
form of its neighbours.

- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | Updates the existing PR_BLOBS array in place to the head .github/workflows/ci.yml blob and its no-ci-ok variant, read by reviewed_blob (crates/xtask/src/workflows/policy.rs:179) and tested in crates/xtask/src/workflows/policy/tests.rs:15 and :46. No candidates were reported (floor=40, cap=5, cut=0); compared against sibling pin constants MEASUREMENT_BLOB (crates/xtask/src/workflows/policy.rs:32), MIXED_CI_BLOB (crates/xtask/src/workflows/policy.rs:34) and PARKED (crates/xtask/src/workflows/policy.rs:77).
- [extends] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	910..1042 | Updates the existing PR_BASE_BLOBS array in place to the prior PR_BLOBS pair for Base, Default and Prior roles in reviewed_blob (crates/xtask/src/workflows/policy.rs:179), tested in crates/xtask/src/workflows/policy/tests.rs:15 and :46. No candidates were reported (floor=40, cap=5, cut=0); compared against PR_BLOBS (crates/xtask/src/workflows/policy.rs:18) and MAIN_BASE_BLOB (crates/xtask/src/workflows/policy.rs:29).
- [extends] crates/xtask/src/workflows/policy.rs:28 - MAIN_BLOB	const	1043..1110 | Updates the existing MAIN_BLOB constant in place to the head .github/workflows/ci-main.yml blob, read by reviewed_blob (crates/xtask/src/workflows/policy.rs:179) and tested in crates/xtask/src/workflows/policy/tests.rs:25. No candidates were reported (floor=40, cap=5, cut=0); compared against PR_BLOBS (crates/xtask/src/workflows/policy.rs:18) and MAIN_BASE_BLOB (crates/xtask/src/workflows/policy.rs:29).
- [extends] crates/xtask/src/workflows/policy.rs:29 - MAIN_BASE_BLOB	const	1111..1183 | Updates the existing MAIN_BASE_BLOB constant in place to the prior MAIN_BLOB for Base, Default and Prior roles in reviewed_blob (crates/xtask/src/workflows/policy.rs:179), tested in crates/xtask/src/workflows/policy/tests.rs:25. No candidates were reported (floor=40, cap=5, cut=0); compared against MAIN_BLOB (crates/xtask/src/workflows/policy.rs:28) and PR_BASE_BLOBS (crates/xtask/src/workflows/policy.rs:24).
- [reuses] crates/xtask/src/workflows/self_test.rs:628 - approved_base	fn	22005..22383 | Calls replace (crates/xtask/src/workflows/self_test.rs:444) to strip the two-line reuse-report --self-test step, and is called by check_approved_bases (crates/xtask/src/workflows/self_test.rs:642, lines 644-645) and approved_base_removes_only_the_reuse_report_self_test (crates/xtask/src/workflows/tests.rs:39, lines 45 and 56). Candidate blob_id (crates/xtask/src/workflows.rs:371, score 40, cut=0) only shares the (&str) -> Result<String, Error> signature and hashes bytes via git hash-object.
- [reuses] crates/xtask/src/workflows/self_test.rs:642 - check_approved_bases	fn	22531..24265 | Updates two case labels while reusing approved_base (crates/xtask/src/workflows/self_test.rs:628), admission_inventories (crates/xtask/src/workflows/self_test.rs:405), inventory (crates/xtask/src/workflows/self_test.rs:381), inspect (crates/xtask/src/workflows/self_test.rs:397), check (crates/xtask/src/workflows/self_test.rs:469) and evaluate (crates/xtask/src/workflows.rs:138), called from check_admission (crates/xtask/src/workflows/self_test.rs:693, line 724). Candidate check_cross_ref (crates/xtask/src/workflows/self_test.rs:754, score 93, cut=0) shares the same helpers and signature but tests cross-ref workflow_run listener refusals rather than approved base admission and candidate refusal.
- [new] crates/xtask/src/workflows/tests.rs:39 - approved_base_removes_only_the_reuse_report_self_test	fn	1149..2301 | Replaces removed approved_base_refuses_a_step_between_the_two_it_removes (crates/xtask/src/workflows/tests.rs:39 at base) to test self_test::approved_base (crates/xtask/src/workflows/self_test.rs:628) on ci.yml and ci-main.yml for exact two-line removal, retained check-retries steps and intra-step injection refusal. Compared against candidate unit_tag_projection_matches_the_validated_file_byte_for_byte (crates/ironafs-crypto/tests/it/hmac_vectors.rs:148, score 44, cut=0, unrelated crypto vector check) and neighbours planted_workflow_cases_match_their_deciding_outcomes (crates/xtask/src/workflows/tests.rs:34) and check_approved_bases (crates/xtask/src/workflows/self_test.rs:642).
- [new] crates/xtask/src/workflows/tests.rs:66 - both_ci_workflows_name_every_xtask_self_test	fn	2303..3960 | Adds a new test reconciling --self-test commands in UsageError::MissingCommand (crates/xtask/src/args.rs:112, line 142) minus unwired plant (crates/xtask/src/plant.rs:91) against cargo --locked xtask ... --self-test lines in ci.yml and ci-main.yml. Compared against candidates doc_rule_keeps_reading_through_comment_delimiters (crates/xtask/src/deps/purpose/tests.rs:193, score 40) and doc_text_refuses_non_literal_docs_and_code_loading (crates/xtask/src/deps/purpose/tests.rs:419, score 40, cut=0; both unrelated doc-comment scanner tests) and neighbours usage_names_the_cell_command (crates/xtask/src/args/tests.rs:391), check::run (crates/xtask/src/check.rs:20) and yaml::parse (crates/xtask/src/workflows/yaml.rs:92).

Written by claude-code:claude-opus-5-6 for the maintainer.
