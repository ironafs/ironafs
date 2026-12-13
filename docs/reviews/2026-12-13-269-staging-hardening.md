<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #269 review record for test cell staging and package caches

Class S. The security review found one major and four minors. Gemini verified all five fixes at `918a225e` and DeepSeek found no new issue in the fix. Live builder qualification, aggregate update limits and full inherited APT configuration checks remain open under #269.

## Scope and seats

**INSPECTED.** This record covers `c91cac90..918a225e` on `m2a-269-cell-trust`, starting after the merge of `main` at `c91cac90`. The [design and measurements](2026-12-06-269-cell-trust.md) and [earlier hardening](2026-12-11-269-stdin-once-and-hardening.md) have separate records.

| Revision | Change |
|---|---|
| `35a219f2` | Add the cell's staging, verification and budget regression tests. |
| `0c19c030` | Refuse linked staging destinations and guard fetch ancestors. |
| `918a225e` | Fix round 1. Harden staging, path guards, mounts and package caches. |

OpenAI `codex:gpt-6.3-astra` wrote all three commits through the Codex CLI at xhigh effort. By the owner's direction of 2026-12-12, Codex ran with fast mode off on the default service tier and GLM used `glm-5.4`. [GLM 5.4 high](2026-11-24-glm54-pin.md) was calibrated for code review. Quota headroom for every dispatch was **not reported**.

| Seat and effort | Range | Verdict |
|---|---|---|
| Zhipu `glm:glm-5.4`, high, first code review | `c91cac90..0c19c030` | PASS, 0 findings, 1 uncertain |
| `deepseek:deepseek-flash`, max, second code family | `c91cac90..0c19c030` | PASS, 0 findings, 6 uncertain, uncalibrated on IronAFS |
| Google `gemini:gemini-4-neon-high`, high, security | `c91cac90..0c19c030` | FAIL, 1 major and 4 minors, uncalibrated on IronAFS |
| `gemini:gemini-4-neon-high`, high, security verification | `0c19c030..918a225e` | PASS, all five fixed, 0 new findings, uncalibrated on IronAFS |
| `deepseek:deepseek-flash`, max, independent fix review | `0c19c030..918a225e` | PASS, 0 findings, 3 uncertain, uncalibrated on IronAFS |

**INSPECTED, 2026-12-13.** The GLM run and both DeepSeek runs reported `GATE OK`. GLM's review was short at 13 turns and 597 output tokens. Its transcript shows five successful diff reads covering all six changed files under `crates/xtask/src/cell/`. GLM read `archive.rs`, `archive/tests.rs` and `install/tests.rs` separately, both `measurement/readback/tests.rs` and `measurement/tests.rs` together, then `tests.rs`. The returned text matched the entire range diff apart from trailing whitespace. Given the short review, the controller also sought reads from DeepSeek and Gemini. The GLM and DeepSeek runs overlapped.

Both Gemini runs completed on the first attempt with the artefacts inlined and no tools. The security brief included #269 and the full initial diff. The verification brief included the five findings, the implementer's report with the red and green totals, and the full fix diff. The individual test logs were linked but unavailable to the tool-free seat. DeepSeek had the report and logs.

**Class S seats met for this range** under [workflow §2](../workflow.md#seats-by-class). GLM and DeepSeek supplied two non-author code families and Gemini supplied a separate non-author security seat. OpenAI wrote the design. The owner accepted the [r5–r7 pre-code reviews](2026-12-06-269-cell-trust.md#the-review-gate-before-production-code) on 2026-12-06. GLM and Gemini reviewed that design. Gemini also corrected the issue's aggregate-budget wording, which GLM checked. This range tests failure handling and measurement replay. It does not implement that aggregate limit.

## Fix round 1

**INSPECTED.** A provider content filter stopped the first fix session before it produced a report. A fresh session with a neutral brief checked the edits and logs, finished the work and reported the results. The two sessions produced one set of fixes, committed as `918a225e`.

**EXECUTED by the implementer, 2026-12-13, macOS arm64.** The red run overlaid only the five final test files on an isolated copy of `0c19c030`. Of 37 selected tests, 21 failed and 16 controls passed (exit 100). With the fix, 37/37 passed (exit 0). The failures covered 18 added or edited tests and three more affected by shared helpers or fixtures. The recorded diff digest and all nine file digests match `918a225e`. The results below come from those two runs. The quotations are excerpts from Gemini's security verdict.

### S1 major, staging from an `_apt`-owned directory

> In STAGE, the guard-then-use window between check_entries "$from" and cp -P -- "$path" "$to"/ operates on a directory owned by the unprivileged _apt user (via chown _apt in fresh_download_dir!). cp -P suppresses symlink dereference only; it opens FIFOs for reading and creates new 1-link regular files in $to without O_NONBLOCK, file-type verification on the open descriptor, or a prlimit size cap.

**INSPECTED.** `origin: pre-existing`. `kind: correctness`. Both the ownership and the copy predated this range. An unprivileged writer could substitute an entry after the input check. **Fixed.** The Perl helper in `STAGE` opens with `O_NOFOLLOW` and `O_NONBLOCK`, requires a singly linked regular file on the open descriptor and reads at most its observed size from that descriptor. It creates the private copy exclusively with mode `0600`. The script rechecks the copies. Size and digest verification still follow. A process with builder root privileges can still change bytes after verification or before image commit.

**EXECUTED.** `stage_refuses_fifo_substituted_after_input_check_without_blocking` intercepted the old blocking copy before it could hang. `stage_refuses_hard_link_substituted_after_input_check` got no refusal on the baseline. Both then reported the substituted path, left the stage empty and copied the clean control. `stage_refuses_a_multiply_linked_private_copy` failed on group and other permissions, then passed with the linked copy refused and those permissions clear.

### S2 minor, invalid paths and traversal

> guard_dirs! does not reject non-absolute/empty paths or strip trailing slashes before testing [ -L "$dir" ]. […] Empty strings ("")—and "//" on strict POSIX dirname implementations that return "//"—also cause while [ "$dir" != / ] to loop forever.

**INSPECTED.** `origin: introduced by 0c19c030`. `kind: correctness`. The controller confirmed the relative-path loop in the new shared `guard_dirs!`. A trailing slash could also hide a linked leaf. **Fixed.** Before walking, the guard refuses empty or relative paths, the root itself, trailing or repeated slashes and `.` or `..` components. Each iteration now removes one component.

**EXECUTED.** `guard_dirs_refuses_invalid_paths_without_walking_them` tripped the bounded walk on the empty input. `stage_refuses_trailing_slash_at_a_linked_leaf` got success where it expected refusal. Both passed after the fix, including the relative and `//` cases and preservation of the old stage.

### S3 minor, mounts and non-directory destinations

> Neither guard_dirs! nor rm -rf in fresh_download_dir! and STAGE checks for mount points or passes --one-file-system. In addition, STAGE only refuses symlinks at $to (not a pre-existing non-directory such as a hard-linked regular file), unlinking it via rm -rf -- "$to".

**INSPECTED.** `origin: pre-existing`. `kind: correctness`. **Fixed.** The shared guard refuses non-directories and checks Linux mount information for mounts at or below each protected directory, including same-device binds. Empty or unreadable mount information causes refusal. Both removals also use GNU coreutils `rm --one-file-system`.

**EXECUTED.** `fresh_download_dir_refuses_nested_mounts_before_removal_or_fetch` reached the removal stub. `stage_refuses_mounts_at_or_below_either_directory_before_removal` missed the mount and `stage_refuses_a_non_directory_destination_without_unlinking_it` accepted the file. All three passed after the fix. The old contents survived refusal and a similarly named sibling mount allowed a clean copy. The macOS tests used synthetic mount records and checked the GNU option in the script text.

### S4 minor, download operands

> fresh_download_dir! interpolates $dir!() unquoted into for dir in, rm -rf, mkdir, and chown _apt without --, unlike STAGE which quotes "$to" and uses --.

**INSPECTED.** `origin: pre-existing` in the removal, creation and ownership commands, extended to the new guard in `0c19c030`. `kind: consistency between parts`. **Fixed.** Both fetch scripts bind the directory once, quote the operand through use and pass `--` to the directory commands.

**EXECUTED.** `fresh_download_dir_keeps_one_literal_operand_per_command` observed three words for a path containing spaces and glob characters, then one literal operand per command. `fetch_refuses_linked_ancestor_without_touching_target` and `download_refuses_linked_ancestor_without_touching_target` failed on the missing `--` in the clean control, then passed.

### S5 minor, package caches and the scope of the budget tests

> In the remaining-work scope, APT also writes top-level Dir::Cache::srcpkgcache alongside Dir::Cache::pkgcache. The newly added install_refuses_tool_scoped_cache_escape_before_fetch_or_commit only injects a mocked apt-config dump for Binary::apt-get::Dir::Cache::pkgcache (already refused at baseline), and install_update_out_of_space_stops_before_release_or_commit only mocks an exit-100 apt-get update failure rather than exercising aggregate update-budget enforcement.

**INSPECTED.** `origin: pre-existing` cache gap, with limited mock coverage added in `35a219f2`. `kind: contract`. **Fixed for both caches.** The APT check requires explicit empty values for `Dir::Cache::pkgcache` and `Dir::Cache::srcpkgcache`. Tool-specific overrides remain refused. Production byte and inode enforcement and full inherited configuration and hook confinement remain open under #269 criterion 4.

**EXECUTED.** `check_apt_config_requires_both_package_caches_disabled` accepted a missing key on the baseline. `check_apt_config_refuses_a_dump_that_weakens_a_check` accepted an enabled cache. `install_refuses_pkgcache_escape_before_fetch_or_commit` and `install_refuses_srcpkgcache_escape_before_fetch_or_commit` accepted the top-level overrides. `changed_effective_apt_selectors_stop_before_query_staging` accepted the changed source cache. All five passed after the fix. The install tests cover both scopes before fetch and after install, refusal before commit and a clean install control.

## Checks

**EXECUTED in the same paired runs.** Five tests of the generated script text also failed on `0c19c030` and passed with the fix. They account for the remaining five of the 21 baseline failures.

- `stage_script_refuses_a_linked_or_missing_directory` and `stage_script_copies_into_a_fresh_private_directory_and_checks_the_copies` checked staging.
- `fetch_is_capped_at_the_pinned_size_and_read_only_from_its_staged_copy` and `install_download_is_capped_at_the_largest_signed_size` checked the two download scripts.
- `builder_scripts_keep_their_reviewed_text_byte_for_byte` compared the scripts with the reviewed text. Its first mismatch was `ca::FETCH`.

**EXECUTED by the implementer, 2026-12-13, macOS arm64, fix tree matching `918a225e`.** All 636 cell tests passed. `cargo fmt --all --check` and `cargo clippy --all-targets --workspace` exited 0 with no warnings. Clippy also exited 0 for `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin` and `x86_64-pc-windows-msvc`.

**EXECUTED by the controller, 2026-12-13, local worktree at `918a225e`, with network access.** `cargo xtask check` exited 0. Nextest passed all 2,234 tests it ran across 22 binaries and skipped five others. All 80 doc-tests passed. REUSE and all four `cargo deny` categories passed.

Two passing tests delimit the budget evidence. `install_update_out_of_space_stops_before_release_or_commit` injected exit 100 and observed no Release verification, index read, installation or commit. `quota_replay_rejects_update_success_at_byte_or_inode_exhaustion` rejected simulated success at either exhausted limit and accepted the control.

## Uncertainties and dispositions

**INSPECTED.** Each line accounts for one substantive item in a seat's uncertainty list.

| Seat | Uncertainty and disposition |
|---|---|
| GLM, initial 1 | The read-only lane could not run Cargo. The controller's check establishes compilation and test results at `918a225e`. |
| DeepSeek, initial 1 | The lane could not observe the original red and green runs. **MISSING** for `c91cac90` in this evidence. The recorded red run starts at `0c19c030`. |
| DeepSeek, initial 2 | The per-file limit, mocked update failure and quota replay leave aggregate byte and inode enforcement open under #269 criterion 4. |
| DeepSeek, initial 3 | The initial range allowed a top-level `pkgcache` override. S5 closes both cache checks at `918a225e`. |
| DeepSeek, initial 4 | The controller confirmed the relative and empty path concern. S2 closes it even for callers outside today's absolute constants. |
| DeepSeek, initial 5 | The design admits a builder root writer between path checks and use or after final verification. S1 addresses the separate unprivileged writer. |
| DeepSeek, initial 6 | Existing ancestor, hidden-entry, later-write, pin, scoped-cache, export and handoff behaviour gained coverage. Those tests alone supply no before-fix failure for criterion 3. |
| Gemini, security | **NOT INSPECTED** beyond the inline diff were the staging output parser, remaining fetch bodies, other path writers and tar path normalization. The verdict stays scoped to the supplied material. |
| DeepSeek verification, item 1 | **MISSING** live confirmation that the pinned APT dump emits both empty keys. The fixture does. An absent key yields `AptUnset`. |
| DeepSeek verification, item 2 | **MISSING** live confirmation of Perl and its required modules, and tests removing Perl, awk or mount information. The manifest and inspected error paths support fail-closed behaviour. |
| DeepSeek verification, item 3 | The reviewer read the test evidence without reproducing it. The implementer's paired runs and the controller's final check supply execution evidence. |

## Consistency pass

**EXECUTED, 2026-12-13, local worktree at `918a225e`.** `cargo xtask reuse-report c91cac90 918a225e` exited 2 with `xtask: unknown command reuse-report`. It produced no report rows.

**INSPECTED.** The command parser in `crates/xtask/src/args.rs` has no `reuse-report` command at this revision, so `--require` cannot identify rows needing verdicts. Both initial code review briefs included the [§3a neighbour check](../workflow.md#3a-reuse-and-consistency).

**MISSING.** The supplied evidence includes no reconciliation of the controller's and reviewer's inventories by changed site. The consistency pass remains open.

**PROPOSED before landing.** The [§3 step 8](../workflow.md#3-how-a-change-runs) whole-change read remains pending. The reviews here cover the two stated ranges. The target base, PR head, candidate squash tree, files read and verdict for that separate read remain to be recorded.

Written by codex:gpt-6.3-astra.
