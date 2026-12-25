<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The flaky-test rule and the retries check (#76)

Class P: contributors see a new command, its messages and a changed rule. [Issue #76](https://github.com/ironafs/ironafs/issues/76) has the same class. The earlier draft is [#114](https://github.com/ironafs/ironafs/pull/114).

- Base of rounds 1 to 8: `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Reviewed head: `1aaa1e44c8b87d0cf63b3385b2a7d56e98a4f650`, tree `701c672f41316abc8818d9a091a7daef1b3e89e6`. This record was first added on top of it, in `f7051904`.
- Both seats passed `1aaa1e44`. The last passing read of the whole change before the joins was on `98244573e1ad91f73ef626f067bc9e6386885779`. A fresh read on `708a2b0d` failed, 0/4/3, and led to the first join and fix round 9. The read of the joined change is on `76e19a52df06bb6c758da201864738f2ae4227e9`: PASS 0/0/3. The last read of the whole change is on `2adb746d9c534eb8e32bf658ef622479f57f1130`: PASS 0/0/1. After it come the third join, which leaves the change as it was, and this record. See "Whole-change read".
- After the reviewed head: three joins with `main`, fix rounds 9 to 15, and this record. Round 9 came between the first two joins, rounds 10 to 14 between the second and the third, and round 15 after the third.
  - `e17993af1326dc3324b3a57c5f1f93e3715e2264` joins `main` at `5d946ba84227f6d962fbcec62e95ddcb3fd88b75`. `args.rs` and `cell.rs` conflicted, on the usage line and on neighbouring declarations; both sides are kept.
  - `bf937f095ac63e7a1457d50f99347bbece0f2e13`, tree `573c7b7258ee730b3deefe708cd0416f88fa1186`, joins `main` at `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`. The two sides have no file in common, and the change has the same `git patch-id` before and after.
  - `0a8ea7fb4e8f0ca6cfdf9483283a5aa118518756`, tree `faee811db5a1370abd4e5dec849f19c9cb69085d`, joins `main` at `96f9cf8aede1902f33ba05e7954d511898602ec8`, the target base. It brings the four files of #477, none of which this change touches, and the change again has the same `git patch-id` before and after.
  - Contract re-check (workflow §3, step 8): `docs/coding-standards.md`, `docs/specs/testing.md` and `docs/workflow.md` are the same at `93150b39`, at `6f362e30` and at `96f9cf8a`, so no rule that this change relies on moved with the base.
- The pull request head and squash tree are the third join and, after it, only this record. The merge packet names them.

`claude-code:claude-opus-5-6` wrote the code, the tests, the changed documents and this record. Text by `claude-code:claude-opus-5-5` from the earlier draft remains: the four workflow step lines, the command's routing, parts of the entry function and of the self-test's frame, a test name, and most sentences of rule 15's flaky-test part and of the timeout comment in `.config/nextest.toml`. The draft's commits name no other model. Its own TOML reader and most of its 26 planted cases are not used. GPT and Gemini wrote no part of the change. Two short phrases of fix round 4 had stayed close to words that Sol proposed. `1aaa1e44` reworded both. GPT and Gemini contributed verdict lines to this record. GPT also supplied wording for the record and the squash message.

The contract came first: `docs/specs/testing.md`, 5.4, point 6, and 5.5, point 2. It was reviewed before this code, in [its own record](2026-11-21-m2a-63-testing.md).

## What changes

- **Rule 15 of the coding standards** says what a flaky test is and what to do about it, when a timeout may be raised, and what quarantine needs. It says that no check enforces the quarantine mark yet.
- **`cargo xtask check-retries`** refuses a retry setting other than 0.
  - It opens `.config/nextest.toml` by its name. A `retries` key there may only say `retries = 0`, on its own line.
  - From git's inventory, it searches tracked files still present and unignored untracked files under `.github/` and `crates/xtask/`, plus `config` and `config.toml` directly under any `.cargo` directory. These paths are matched without regard to ASCII case.
  - In that text, `--retries` passes in three forms of zero. Any ASCII case of `NEXTEST_RETRIES`, `NEXTEST_CONFIG_FILE`, `--config-file` or `--tool-config-file` is refused.
  - The check also refuses Cargo includes and inputs beginning with a UTF-16 byte order mark. It refuses symlinks at the fixed profile path, at selected file paths, and at entries in git's inventory that stand in for `.github`, `crates/xtask` or a `.cargo` directory.
- **Exit statuses** follow `testing.md`, section 7, point 1. 0 is a pass. 1 is a failure, including a policy violation, self-test mismatch or report-write failure. `Error::Unverified` carries status 2 when the check could not run or lacked required input. If the ordinary scan finds a violation and unread input, it prints the violation first and exits 1. `check-retries` is the only check that uses `Error::Unverified`.
- **`--self-test`** passes a clean tree, catches 12 planted cases, and runs the real command for its exit statuses, a run outside a repository included. If a planted file could not be read, it ends with 2, also beside the expected finding.
- `cargo xtask check` and the lint job of both CI workflows run the check and its self-test.

### Shared helpers

The consistency pass and the redesign of fix round 5 moved code that existed into one place each. The output of the existing users is meant to be the same. That rests on the tests and on reading each caller, by the author and by both seats; the old and new outputs were not compared by a run.

| Item | Users besides `check-retries` |
|---|---|
| `repository::working_paths`, `repository::paths` | `reuse-report`, whose worktree listing they were |
| `repository::root`, taken out of `with_scratch` | the users of `with_scratch`, such as `check-length` |
| `fuzz::git_ls_files_text` | `check-length`, `check-deps`, and `reuse-report` through the listing |
| `bans::numbered_lines` | both configuration readers of `check-bans` |
| `cell::line_at`, before `utf8_error_line` | the `cell` commands |
| `cell::write_each`, now for any printable value | the lists in every `xtask` error message, and the `cell` commands |

`pure::read` and three items of `bans::cargo_env` are only more widely visible.

## For the maintainer: the workflow pins

1. **One more workflow file is accepted.** `check-workflows --manifest` now takes the `ci-main.yml` that `main` has at `93150b39` (blob `a926e80edf3290a27a3dc2fa46f00e8857f15e09`) in the base, default and prior roles. It is still refused as a candidate or merge. `ci.yml` already had such a list for those roles. Without this the mode refused the base of this very change. The gap is older: [the record of #365](2026-12-12-365-workflow-lint.md) names it as a known limitation. No CI job and no step of `cargo xtask check` runs this mode.
2. **The pins move.** Both workflows gain two steps, so their reviewed blob ids change. The base ids of `ci.yml` below replace the two older ones in its base list.

| Workflow | Base | This change |
|---|---|---|
| `ci.yml` | `03a1757f19f26a68fe45540eef60f99ab0e1bd45` | `59106ec0a4deae4b31d301528e9540bf7644fb3e` |
| `ci.yml` without `ci-ok` | `6afcdbf51c63ac9d9fd4c670f302cca162aacbe0` | `7e5f65203b222088f95283f5875b214867c56588` |
| `ci-main.yml` | `a926e80edf3290a27a3dc2fa46f00e8857f15e09` | `9d1d0818135bd11b1d8ca4cbd9344884dc22d3e0` |

The ids have not moved since the first commit. Only one change that moves these pins can be open at a time. A second one must compute them again after the first lands. The next change to `ci-main.yml` must also move its base pin.

## Stated limits

The check matches text and runs none of the commands it reads. The module comment and rule 15 say that it does not see:

- in the scan of command text, a name put together from parts, spelled with escapes, or held in a UTF-16 file without a byte order mark;
- code that changes or drops an accepted 0 before nextest gets it, such as `$(echo --retries 0 )1`;
- anything that runs nextest again after a failure, such as a loop or a workflow action;
- an untracked file that git ignores (`.config/nextest.toml` is always read), a repository nested in this one, or settings outside the repository;
- the nextest configuration of another workspace in this repository. `fuzz/` is one. It has no such file, and neither CI nor `cargo xtask check` runs nextest there;
- a cargo configuration that only `CARGO_HOME` or cargo's `--config <file>` names: the check does not follow either to find more input. A file they name still gets the ordinary text scan if it is one of the files selected for that scan;
- a script elsewhere that a command runs, or Rust code from outside the `xtask` package that is built into it.

It refuses some harmless spellings, such as `retries = +0`, `"--retries=0"` in quotes, and `.arg("--retries").arg("0")`. The message says what to write.

These limits are only here:

- A command without the option passes, because the profiles cover it.
- Names are folded for ASCII only. A file system that folds other letters could match a name that the check does not.
- The self-test expects that no other process changes its scratch directory. The scratch path includes the process ID and uses ordinary filesystem permissions. Git can omit a file deleted between staging and listing. The self-test can then report a mismatch and exit 1, or pass without reading the file. A missing fixed profile or an empty required directory can still yield status 2. Sol found the first case in round 8; the judgement seat found the second and closed the point (see "Rulings").
- When the self-test fails and its scratch directory cannot be removed either, only the first error is shown.
- No test shows git missing, or a real scratch directory that cannot be removed. The rule for the second is tested with made-up errors.

## Evidence

All on 2026-12-24, on macOS arm64, by the author's or the controller's runs, but for the hosted run in the first row. No review seat ran the code.

| Commit | EXECUTED |
|---|---|
| `0a8ea7fb` | The full `cargo xtask check` passed on macOS arm64, exit status 0: 2709 tests passed, 1 skipped, none marked as leaky. actionlint 1.7.12, ShellCheck 0.12.0, `reuse` and `cargo-deny` ran in it. `reuse_report_plants_enforce_verdicts` took 10 seconds. `check-retries` read 263 files; its self-test, 12 planted cases |
| `2adb746d` | The hosted checks of the pull request, [run 51715683008](https://github.com/ironafs/ironafs/actions/runs/51715683008), all green. They run the tests on Linux, and lint for macOS and Windows |
| `a5ae9b3c` | After the full check below, for a change of comment and rule text only: 27 tests of the `retries` module passed; `check-retries`, 263 files read; its self-test, 12 planted cases; `check-length`; `check-deps`; `cargo fmt --all --check`. On `2adb746d`, the commit of this record after it: `reuse-report --require` from `6f362e30`, 122 verdicts, passed |
| `76e866a2` | The full `cargo xtask check` passed, exit status 0: 2704 tests passed, 1 skipped. `reuse_report_plants_enforce_verdicts` took 46 seconds. `reuse-report --require` from `6f362e30`: 122 verdicts, passed |
| `76e19a52` | The full `cargo xtask check` FAILED, exit status 100: 2703 tests passed, 1 was skipped, and `reuse_report_plants_enforce_verdicts` alone reached its limit of 60 seconds. The steps after the tests did not run. By itself, on a loaded machine, it passed there in 51 and 59 seconds; on `main` at `6f362e30` it passed once in 53 seconds and reached the limit once |
| `76e19a52` | `reuse-report --require` from `6f362e30`: 122 verdicts, passed |
| `1aaa1e44` | The full `cargo xtask check` passed: 2532 tests passed, 1 skipped. `clippy` for macOS, Linux and Windows; 1368 `xtask` tests; the self-test, 12 planted cases |
| `b47b6cc9` | The full `cargo xtask check` passed: 2532 tests passed, 1 skipped |
| `98244573` | The full `cargo xtask check` FAILED: 2532 tests passed and 1 skipped, the doc-tests and `check-bans` passed, then `check-deps` refused one sentence of the module comment and the run stopped. `b47b6cc9` rewords it |
| `98244573` | By themselves: 1368 `xtask` tests passed, 0 skipped; format; `clippy` for macOS, Linux and Windows; `check-retries`, 256 files read; its self-test, 12 planted cases; `check-length`; both forms of the command give 2 outside a checkout |
| `16023e1a` | `check-workflows` with its self-test, and with a manifest of the real commits. The workflows, their pins and the code of `check-workflows` have not changed since |
| `a4ea391b` | the manifest of the real commits passed with the new base pin; without it, two violations, for `ci-main.yml` in the base and default roles |

The last full check ran at `0a8ea7fb`, the third join. The commits after it change only this record. The pushed head gets a hosted run of its own.

The issue asks for a planted `retries = 1`. The self-test has it. On the first version, `retries = 1` planted in the repository's own `[profile.ci]` made the check exit 1 and name the line.

`nextest` marked a passing test of this module as leaky in some runs: a child process still held the output when the test ended. The last run at `98244573` shows none. The run at `76e19a52` marked two tests outside this module, `catch_quietly_reads_formatted_message` and `pin_print_warning_on_stderr_with_a_zero_exit_is_refused`. The cause was not looked into.

NOT EXECUTED: the tests of this change on Windows; nextest itself with each refused spelling.

## Seats

Claude wrote the change, so the first reviewer is GPT, and Gemini read it as a second family. The GPT seats ran through the codex CLI, read-only, at xhigh effort, except for the rewordings on `1aaa1e44`, round 10 on `76e866a2` and the check of the message on `2adb746d`, which ran at high, the pin of class P. "Sol" is `codex:gpt-6.2-sol` and "Astra" is `codex:gpt-6.3-astra`. "Neon" is `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository; each round was a new conversation. The xhigh GPT seats and Neon at high are above the effort that class P asks for. Every verdict is uncalibrated on IronAFS for this pin and kind of seat.

| Round | Commit | GPT (blocker/major/minor) | Neon (blocker/major/minor) |
|---|---|---|---|
| 1, code review | `00a7a709` | Sol FAIL 1/4/5 | FAIL 0/4/6 |
| 2, fix round 1 verified | `a4ea391b` | Sol FAIL 0/2/4 | FAIL 0/1/2 |
| 3, fix round 2 verified | `16023e1a` | Sol FAIL 0/1/2 | PASS 0/0/2 |
| 4, fix round 3 verified | `11828744` | Sol PASS 0/0/2 | PASS 0/0/2 |
| Whole-change read, fresh session | `0439f127` | Astra FAIL 3/2/2 | not asked |
| 5, fix round 5 verified | `1971d5a1` | Astra FAIL 0/2/0 | PASS 0/0/1 |
| 6, fix round 6 verified | `18a9084d` | Sol FAIL 0/3/0 | FAIL 0/1/2 |
| 7, fix round 7 verified | `63fa6712` | Sol FAIL 0/1/0 | PASS 0/0/2 |
| 8, fix round 8 verified | `98244573` | Sol PASS 0/0/1 | PASS 0/0/0 |
| The two rewordings | `1aaa1e44` | Sol PASS 0/0/0 | PASS 0/0/0 |
| Whole-change read, fresh session | `708a2b0d` | not asked | FAIL 0/4/3 |
| Whole-change read after the joins and fix round 9 | `76e19a52` | not asked | PASS 0/0/3 |
| The changes since `1aaa1e44` | `76e19a52` | Sol FAIL 0/1/3 | see the row above |
| 10, fix round 10 verified, with eight verdict lines checked directly in the source | `76e866a2` | Sol PASS 0/0/4 | not asked |
| The squash message, checked against the change and this record | `2adb746d` | Sol FAIL 4/1/4 | FAIL 0/2/4 |
| Whole-change read, fresh session | `2adb746d` | not asked | PASS 0/0/1 |
| Judgement seat, on the point of round 8 | `2adb746d` | not asked | not a defect of the change; see "Rulings" |
| Eight new verdict lines, the message and this record | `c1768338` | Sol FAIL 1/1/4 | not asked |
| All 122 verdict lines, written anew | `a5ae9b3c` | Sol FAIL 0/0/10, as the verifier | PASS 0/0/0, as the writer |
| This record and the squash message | `f7d788bc` | Sol FAIL 1/0/5 | not asked |
| The ten corrected lines, this record and the message | `5c784790` | the ten corrections are in its words | FAIL 0/2/6; all ten reasons are true, the findings are about this record |
| 14, fix round 14 verified | `13e4337b` | not asked | PASS 0/0/3 |
| What the third join brings, and the two verdict lines it touches | `0a8ea7fb` | Sol PASS 0/0/0, as the verifier | PASS 0/0/0, as the writer |

Sol's rounds 1 to 4 were one session. Astra's whole-change read opened a second one, which Astra continued in round 5 and Sol in rounds 6 to 8 and for the rewordings.

Quota headroom was not reported.

## Findings

Equal points of the two seats are one row. S is the GPT seat, N is Neon. "Before" means that the defect was in the first version or older.

### Round 1, on `00a7a709`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| Manifest admission refused the parent's `ci-main.yml`, and the self-test hid it (S) | blocker | before; correctness | fixed: a base pin, and the self-test uses the parent's pair of files |
| A UTF-8 byte order mark hid a retry table (S major, N minor) | major | before; correctness | fixed: the mark is skipped |
| `--retries 0"1"` passed (S) | major | before; correctness | fixed: exact forms only |
| `.arg("--retries").arg("0")`, a line continuation, and a comment before the 0 were refused (S, in one finding with the row above; N) | major | before; correctness | the first was accepted in fix round 1 and refused again in round 2; the others stay refused. See "Rulings" |
| Another nextest configuration could set retries (S, N) | major | before; correctness | fixed: three names refused |
| A cargo configuration could include a file with an alias (N) | major | before; correctness | fixed: `include` refused |
| A linked `.cargo` directory hid an alias (S) | major | before; correctness | fixed by reading through the link; since fix round 5 the link is refused, and `check-pure` is as on `main` |
| Paths printed with `\` on Windows would fail the self-test there (N) | major | before; correctness | fixed; since fix round 5 the paths are git's own; not executed on Windows |
| Lower-case variable names passed, though Windows ignores case (N) | minor | before; correctness | fixed |
| `profile.default.retries = 0`, `+0` and a test group named `retries` are refused (S, N) | minor | before; correctness | kept, and now said. See "Rulings" |
| A binary file under `.github/` failed the check (S) | minor | before; correctness | fixed: searched as bytes |
| No test of links (N) | minor | before; missing mechanism (a test) | fixed: links under `.github/` are refused, with a test |
| The base fixture could remove a third step unseen (S, N) | minor | before; correctness | fixed: it removes four exact lines |
| Tests took their spellings from the program (S) | minor | before; missing mechanism (a test) | fixed: written again in the tests |
| Rule 15, `testing.md` and the messages claimed too much (S, N) | minor | before; consistency between parts | fixed |

### Round 2, on `a4ea391b`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| One shared ending for all accepted forms let `$(echo --retries 0)1`, `0,1` and `"0" .replace("0", "1")` pass (S, N) | major | before; correctness | fixed: three forms, each with its own end |
| A UTF-16 script hid the option (S) | major | fix round 1; correctness | fixed: a file with the mark is an error |
| An unreadable linked `.cargo` was skipped in silence (S) | minor | fix round 1; correctness | fixed |
| `retries = "0"`, a string, passed in the profiles (S) | minor | before; correctness | fixed |
| The limits did not name cargo's `--config <file>` and settings outside the repository (S, N) | minor | before; consistency between parts | fixed |
| Two behaviours had no test that could fail (S) | minor | fix round 1; missing mechanism (a test) | fixed: both tests added |
| No test covers the path separator (N) | minor | fix round 1; missing mechanism (a test) | the copy was replaced by the existing `display_path`; fix round 5 removed the conversion, since git prints `/` |

### Round 3, on `16023e1a`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| Code can still change an accepted 0 (S major, N minor, for the wording of the limits) | major | before; correctness | a stated limit. See "Rulings" |
| A plain file named `.cargo` failed `check-pure` and `check-retries` (S, N) | minor | fix round 2; correctness | fixed |
| `"retries" = 0`, a quoted key, passed (S) | minor | before; correctness | fixed: the line is compared as written |

### Round 4, on `11828744`

All are wording; kind: consistency between parts. All are fixed in `0439f127`.

- "It runs nothing" was untrue, since the command runs `cargo metadata` (S). Introduced by fix round 3. `0439f127` said that it does not execute the commands it reads; since `1aaa1e44`, "None of those commands is run".
- The success message said that every setting found is 0 (S, N). Introduced by fix round 1. `0439f127` said that no violation of the retry rule was found; since `1aaa1e44` the line gives the number of files passed.
- `testing.md`, 10.6, did not name the limits (N). Introduced by fix round 1. The new sentence was close to Neon's wording; fix round 5 wrote it anew from the code, so none of Neon's text stays there.

### Whole-change read, on `0439f127`

All by S, and all fixed in fix round 5.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| Only `.rs` files below `src` of `xtask` were read; a module can lie elsewhere in the package | blocker | before; correctness | every file of the package is read |
| Cargo's target directory was left out, and a setting can move it over `.cargo` or `.github` | blocker | before; correctness | no directory is left out; the files come from git's list |
| On a file system that ignores case, `Config.toml` is a cargo configuration, and the check passed over it | blocker | before; correctness | names are compared without regard to ASCII case |
| A check that could not run ended with 1, or with the status of the failed command | major | before; contract | `Error::Unverified`, status 2 |
| No planted case for `.cargo/config` without an extension, or for an option in a comment | major | before; missing mechanism (a test) | both cases added |
| `--retries", "0"]` passed without its opening quote | minor | before; correctness | the quote is required |
| A link below `.github/.cargo` was refused and then read all the same | minor | fix round 1; correctness | a link is refused once and not read |

### Round 5, on `1971d5a1`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| A plain file named `.github` counted as the directory (S) | major | fix round 5; correctness | fixed: only a file below the directory counts |
| The self-test's own setup failures did not end with 2 (S) | major | before; contract | fixed |
| No test held the path comparison, its case rule and its `/` boundary (N) | minor | fix round 5; missing mechanism (a test) | fixed: a direct test |

### Round 6, on `18a9084d`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| A plain file in place of a directory was searched, so its text could turn 2 into 1 (S) | major | fix round 5; contract | fixed: it is not read |
| A failed removal of the scratch directory replaced the self-test's own error and status (S, N) | major | before; contract | fixed: the first error stays. Sol also asked for the removal's error beside it; a stated limit |
| A planted file that could not be read counted as a wrong case, status 1 (S) | major | fix round 5; contract | fixed: status 2 |
| The module comment said that comments count in `.config/nextest.toml` too (N) | minor | fix round 5; consistency between parts | fixed |
| Rule 15 and the link test did not name `crates/xtask` (N) | minor | fix round 5; consistency between parts | fixed |

### Round 7, on `63fa6712`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| An unread planted file beside the expected finding still gave 1 (S) | major | fix round 5; contract | fixed: reading is apart from reporting, and any unread file gives 2 |
| Two path helpers did not do what their comments say for a name with `/` at its end; no wrong result came of it (N) | minor | fix rounds 6 and 7; consistency between parts | fixed |
| The link test left out `.config/nextest.toml` (N) | minor | fix round 5; missing mechanism (a test) | fixed |

### Round 8, on `98244573`

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| A planted file that another process deletes between staging and listing gives 1 (S) | minor | fix round 5; correctness | closed by the judgement seat: not a defect of the change. The finding named status 1 only, and 0 is possible too. See "Rulings" and "Stated limits" |

### Full check, on `98244573`

`check-deps` reads documentation for source inclusion, and refused the words "include another file" in the module comment. The words came with fix round 1; kind: other. The rounds before had run `xtask` checks one by one, and `check-deps` was not among them. Reworded in `b47b6cc9`.

### Fresh whole-change read, on `708a2b0d`

By Neon in a new conversation, without running code: FAIL 0/4/3. It read the change beside `main` at `5d946ba84227f6d962fbcec62e95ddcb3fd88b75`. "The join" is `e17993af1326dc3324b3a57c5f1f93e3715e2264`, which brings that `main` into the branch.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The nextest configuration of another workspace, `fuzz/`, is not read. The module comment and rule 15 did not say so, and this record said that the repository has no other workspace | major | before, and this record; consistency between parts | the limit is stated in both, and this record is corrected. Nothing runs nextest in `fuzz/` |
| A cargo configuration in a directory that `CARGO_HOME` names, and that is not called `.cargo`, is not read | major | before; consistency between parts | stated as a limit |
| Rust code outside the `xtask` package that is built into it is not read | major | before; consistency between parts | stated as a limit |
| The change conflicts with `main` in `args.rs` and `cell.rs`, and `main` moved a call into a new function, `checked` | major | `main` moved; consistency between parts | the join keeps both sides. The verdict lines are set to the new report |
| A loop, or a workflow action, that runs nextest again passes the check | minor | before; consistency between parts | stated as a limit |
| Two "Now" sentences under round 4 gave wording that `1aaa1e44` had replaced | minor | the rewordings; consistency between parts | corrected |
| Beside `main`, an error list in `cell.rs` and two parse tests repeat what `write_each` and `parses` do | minor | `main` moved; consistency between parts | all three use the helpers |

### Reads after the joins, on `76e19a52`

Neon read the whole change, PASS 0/0/3. Sol read what had changed since `1aaa1e44`, FAIL 0/1/3. Neither found a defect in the program.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The author wrote four verdict lines, and `main` changed candidates, with no check by a second family (S major, N minor) | major | the joins and fix round 9; consistency between parts | the departure is stated under "Consistency pass". Neon checked the four lines on `76e19a52`; Sol checked them, and the four lines with new candidates, on `76e866a2` |
| The header, "Seats" and "Whole-change read" named `98244573` as the last read, and left out the failed one (S, N) | minor | fix round 9; consistency between parts | corrected |
| "The last commit", and a present tense, no longer fitted (N) | minor | the joins; consistency between parts | corrected |
| The limits said that a cargo configuration outside `.cargo` is not read; a listed one still gets the text scan (S) | minor | fix round 9; consistency between parts | reworded in the module comment, rule 15 and this record |
| Two verdict lines left out a caller each, `Failure::Teardown` and `cell::probe` (S) | minor | the joins and fix round 9; consistency between parts | both named, with what stays the same |

### Fix round 10, on `76e866a2`

Sol verified the round: PASS 0/0/4. All four are minor; kind: consistency between parts. All are fixed in fix round 11.

- The record said that a timeout was not from this change, though the test runs code that this change touches. Introduced by fix round 10. The times stay, and the conclusion is taken out.
- The row for Sol's check named four verdict lines, and it covers eight. Introduced by fix round 10. Corrected.
- The verdict line of `checked` listed other functions of that name and left out two. Introduced by the joins. The sentence is taken out.
- The sentence on a file that `CARGO_HOME` or `--config` names did not fit `.config/nextest.toml`, whose keys alone are read. Introduced by fix round 10. All three passages now speak of the files selected for the text scan.

### Check of the squash message, on `2adb746d`

Sol and Neon each compared the proposed squash message with the change and this record: FAIL 4/1/4 and FAIL 0/2/4. Neither found a new defect in the program. Neon could not open the last commits one by one; it checked their four points in the files. Fix round 12 answers it.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The self-test's wrong status after a deletion by a second process is a confirmed correctness finding, and it is open (S) | blocker | fix round 5; correctness | closed by the judgement seat; see "Rulings" |
| Neon's read is older than the two last changes of wording, so the record does not show that it covers the landed tree (S blocker, N major) | blocker | fix rounds 10 and 11; other | closed: Neon read the whole change again on `2adb746d`, PASS 0/0/1 |
| An author as writer, a writer below its pin, and no check of the last reason of `checked` (S). The message left out the writer's effort (N, minor) | blocker | the joins and fix rounds 9 to 11; other | Neon wrote the eight lines anew, and later all 122. See "Consistency pass" |
| The owner's permission for fix rounds 9 to 11 does not name this change (S) | blocker | fix rounds 9 to 11; other | the owner's words are quoted under "Fix rounds", and the merge request names rounds 9 to 15 |
| The message did not say exactly which files are read and which names are refused (S) | major | the message; consistency between parts | the message names them, and "What changes" names the three configurations |
| The message left out that a violation wins over unread files, and that 2 also covers a required input that could not be read (S) | minor | the message; consistency between parts | corrected in the message; this record had both |
| The message left out until when a pull request waits for a flaky test (S) | minor | the message; consistency between parts | corrected; rule 15 had it |
| The message counted eleven fix rounds without their numbering, and put round 9 after both joins (S) | minor | the message; consistency between parts | corrected, and the order is in the header |
| The message could be read as if CI ran the tests on Windows, and left out that nextest was not run with each refused spelling (N major, S minor for the second) | major | the message; consistency between parts | corrected: CI only lints for Windows |
| The message named two findings kept as stated limits, and there are more (N) | minor | the message; consistency between parts | corrected: it names the harmless spellings and the hidden second error too |
| The message left out Sol's FAIL 0/1/3 on `76e19a52`, and called all findings of the last reads points of text (N) | minor | the message; consistency between parts | corrected |
| The message left out the tests that nextest marked as leaky (N) | minor | the message; consistency between parts | one sentence added |
| The message left out other limits of the evidence: the failed run's status and the steps it did not reach, and the revision of the 122 verdicts (S, in one finding with nextest not run, above) | minor | the message; consistency between parts | corrected in both |

### Check of the eight new verdict lines, on `c1768338`

Sol, at xhigh, also checked the message and this record: FAIL 1/1/4. No finding is about the program.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| Lines still credited to a writer at high effort | blocker | the first list; other | Neon wrote all 122 lines anew, and Sol checked them at xhigh |
| The message and "What changes" were loose on which files are searched, on letter case and on links | major | fix round 12; consistency between parts | corrected in its words, in both |
| The reason of the cell's `Failure::fmt` claimed a test that does not exist | minor | the rewritten line; consistency between parts | replaced with the new list |
| The reason of `check_refuses_a_link_in_each_place_it_reads` said every file and directory | minor | the rewritten line; consistency between parts | replaced with the new list |
| The limit of the self-test left out status 2 | minor | fix round 12; consistency between parts | corrected in its words |
| The message read as if status 1 meant a violation only | minor | fix round 12; consistency between parts | corrected in its words |

### Check of all 122 verdict lines, on `a5ae9b3c`, and of the texts, on `f7d788bc`

Sol, at xhigh: FAIL 0/0/10 on the lines and FAIL 1/0/5 on the texts. No finding is about the program.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The new list had no recorded verifier | blocker | the rewrite of the list; other | this check is the verifier's, and Neon checked the ten corrections |
| Ten reasons: two old line numbers, eight loose phrases | minor, ten times | the rewrite of the list; consistency between parts | corrected in its words, fix round 13 |
| Exit statuses in this record | minor | before; consistency between parts | corrected, fix round 13 |
| Where a link is refused | minor | fix round 12; consistency between parts | corrected in both, fix round 13 |
| The limits read as if they held for the settings files too | minor | the message; consistency between parts | corrected in the message, fix round 13, and here, fix round 14 |
| What the self-test spells itself | minor | the message; consistency between parts | corrected, fix round 13 |
| Who wrote which text | minor | fix round 12; consistency between parts | corrected in both, fix round 13 |

### Check of fix round 13, on `5c784790`

Neon, in a new conversation: FAIL 0/2/6. It found all ten corrected reasons true and nothing against the program or the message. All eight findings are about this record, and fix round 14 fixed them.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The findings of the check on `c1768338` were not listed | major | fix round 12; other | listed above |
| The contract re-check after the joins was not written down | major | the joins; other | done and written in the header |
| Three places still counted twelve rounds | minor | fix round 13; consistency between parts | corrected |
| One limit in "Stated limits" was too broad: it holds for the command text only | minor | before; consistency between parts | corrected |
| Two tables seemed to disagree with Sol's counts | minor | before, and fix round 12; consistency between parts | explained there: one finding fills two rows in each |
| The checks of the 122 lines and of the texts had no origin and kind, and the convergence note stopped before them | minor | fix round 13; other | tagged above, and the note goes on |
| The manual files had no comparison, and the list of findings of the first writer did not add up | minor | before; other for the first, consistency between parts for the second | added, and the counts are gone |
| The effort of one check of the message was unclear | minor | fix round 12; other | the commit is named |

### Check of fix round 14, on `13e4337b`

Neon, in a new conversation: PASS 0/0/3. All three are about this record, and fix round 15 fixed them.

| Finding | Severity | Origin; kind | Disposition |
|---|---|---|---|
| The eight findings on `5c784790` stood in one paragraph, without severity and origin | minor | fix round 14; other | the table above |
| Fix round 13 gave one kind for all its findings, against the table | minor | fix round 13; consistency between parts | corrected |
| The convergence note did not say how many findings the last fix introduced | minor | fix round 14; other | added |

### Whole-change read, on `2adb746d`

By Neon in a new conversation: PASS 0/0/1. Its one finding, minor, this record, consistency between parts: "Seats" said that only the last look of GPT ran at high effort and that all pins are above class P's. Corrected.

## Rulings

No finding of a review seat was refuted as false. The controller made the first two rulings in the early rounds, and each was put to both seats. The third is the judgement seat's.

1. **Harmless spellings may be refused.** The check compares text with a short list of forms and says what to write. Reading each syntax in full would need a shell, TOML and Rust reader for spellings that the repository does not use. So `.arg("--retries").arg("0")`, accepted for one round, was dropped again: each accepted form needs its own ending, and nothing uses this one. The briefs told the seats of this ruling, and neither objected.
2. **Code that changes an accepted 0 is a stated limit.** Sol called it a major in round 3. Neon, in the same round and without Sol's text, called it an inherent limit of matching text and asked only for the limit to be stated: the text around `--retries` is the same as in the repository's right commands. An alias item `"--retries=0 1"` is no retry either, because nextest refuses that number (INSPECTED, not run). Rule 15 and the module comment now state the limit. Sol then wrote "The ruling is acceptable", and Neon that it is sound.
3. **Another process in the self-test's scratch directory is outside the contract.** Sol, in round 8, called the wrong status after such a deletion a defect; this record had called it a limit. `gemini:gemini-4-neon-high`, in a new conversation on `2adb746d`, got both positions without names and without this record. It ruled that the point is not a defect of the change: `testing.md`, section 7, point 1, does not cover interference from outside with the self-test's own directory. It also refuted this record's wording, that the self-test then ends with 1 and that the directory is private: it can end with 0 too, and the name only keeps processes apart. The author confirmed both in the code, and "Stated limits" is corrected. The ruling proposes two sentences for the comments of `self_test.rs` and calls them not blocking; they are not taken in this change.

## Fix rounds

- **Fix round 1**, `a4ea391b`. EXECUTED: 1351 `xtask` tests; the new tests for behaviour that had been wrong failed on the old code, but for the exact forms (red on the message only) and the Windows path (no test); the test for `include` failed against a stub; every planted fault was caught.
- **Fix round 2**, `16023e1a`. EXECUTED: 1353 `xtask` tests; the tests of the first four round 2 findings failed on the old code; 11 planted faults, each caught. The two tests added for missing coverage pass on the old code, which was right there; planted faults show that they can fail.
- **Fix round 3**, `11828744`. EXECUTED: 1353 `xtask` tests; the two changed tests failed on the old code.
- **Fix round 4**, `0439f127`: a module comment, one message and one table row, for the four minor points of round 4, in three places. It has no verification round, because it only fixes the seats' own minor findings (ADR 0002). The whole-change read that followed covered it.
- **Fix round 5**, `f3f78e23` and `1971d5a1`, after the whole-change read: the check takes git's list in place of its own walk, and `Error::Unverified` is new. EXECUTED: 1361 `xtask` tests. Of the new tests, 8 of 18 failed on the old check. The two missing planted cases were already caught by the old code; each was shown to fail on a planted defect. Each exit status failed its own step of the self-test when its guard was broken.
- **Fix round 6**, `18a9084d`. EXECUTED: 1365 `xtask` tests; six planted defects, each caught.
- **Fix round 7**, `63fa6712`. EXECUTED: 1367 `xtask` tests; each code fix failed its test with its guard broken.
- **Fix round 8**, `98244573`: the three points of round 7, and four reuse findings of the consistency pass. EXECUTED: 1368 `xtask` tests; the planted defects for the three points each failed the test named for it. They were planted before a last edit that changed one parameter's name and one comment, both outside this module.
- **The rewordings**, `b47b6cc9` and `1aaa1e44`: two sentences of the module comment, the line printed on success, and the self-test's expected text for it. EXECUTED: the full check on each.
- **Fix round 9**, on the join, `95a9f260`, for the fresh read above: the stated limits, and the use of two helpers that `main` now has. The corrections of this record are in the commits after it. What the check reads, accepts and refuses is unchanged. EXECUTED on macOS arm64: format; `clippy` for macOS, Linux and Windows; 205 selected `xtask` tests (`retries`, `args`, `workflows`, `length`, the crate root, `cell::tests` and `cell::runtime`), 205 passed; `check-retries`, 263 files read, its self-test, 12 planted cases; `check-workflows`, so the pins hold after the join, and its self-test; `check-deps`; `check-length`. Each of the two changed parse tests failed on a defect planted in the parser: `check-retries` routed to `check-pure`, and an extra argument accepted. With the error list in `cell.rs` left out, no test of `cell` failed: no test covers that text, before or after this round. The new code is the call of `write_each`, whose loop is the one it replaces.
- **Fix round 10**, `2f8b0d98` and the commit of this record after it, for the reads after the joins: wording of one limit in two places, and this record. No code changed. EXECUTED on macOS arm64: format; `check-retries` and its self-test; `check-deps`, which reads the module comment; `check-length`.
- **Fix round 11**, `a5ae9b3c` and the commit of this record after it: the four minors above. No code changed. It has no verification round, because it only fixes the seat's own minor findings (ADR 0002). EXECUTED: the row of `a5ae9b3c` under "Evidence".
- **Fix round 12**, this record and the squash message only, for the check of the message and the whole-change read above. No code, comment or rule changed. Its verifiers are the check of the eight verdict lines, the later check of all 122 under "Consistency pass", and the checks of the message. Codex's exact words for the scope of the check, the exit statuses and the limit of the self-test were taken in it.
- **Fix round 13**, this record and the squash message only, for Sol's check of the 122 lines and of both texts on `f7d788bc`. Kinds: other, for the blocker, and consistency between parts. The blocker was that the lines still had no verifier; that check is now recorded. The minors were ten verdict reasons, the exit statuses, the places where a symlink is refused, the limits, what the self-test spells itself, and who wrote what. No code, comment or rule changed. The owner allowed wording rounds in general on 2026-12-24: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones..." The approval of the merge confirms this round too.
- **Fix round 14**, this record and the round count in the squash message only, for Neon's check of fix round 13. No code, comment or rule changed. It rests on the same words of the owner as round 13, and the approval of the merge confirms it too.
- **Fix round 15**, this record and the round count and evidence in the squash message only, after the third join, for Neon's three minors on fix round 14. No code, comment or rule changed. It has no verification round of its own, because it only fixes the seat's own minor findings (ADR 0002). It rests on the same words of the owner, and the approval of the merge confirms it too.

The owner's permission of 2026-12-24 for rounds past the second is general: "you can run fixes more then twice, you can do it as many times as you think it's needed". The maintainer's session read it as covering this change. Rounds 3 to 8 rest on it. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 114 is the pull request of the earlier draft of this change. Fix rounds 9 to 15 came later. They rest on the same general words and on the owner's standing permission for small fix rounds, of the same day: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones...". Rounds 9 to 15 are of that kind: wording and this record, and in round 9 three places that now call helpers which exist, with the same behaviour. Neither sentence names this change. The merge request therefore names these rounds, so that the owner's approval of it confirms them.

The rounds are numbered 1 to 15 without a gap. Rounds 4, 11 and 15 only fixed a seat's own minor findings and had no verification round of their own.

**Convergence note, after round 8.** Eight fix rounds are many for this change, and the counts did not fall steadily. Blockers and majors:

| Round | 1 | 2 | 3 | 4 | Whole read | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| GPT | 5 | 2 | 1 | 0 | 5 | 2 | 3 | 1 | 0 |
| Neon | 4 | 1 | 0 | 0 | - | 0 | 1 | 0 | 0 |

There were two causes.

1. **Rounds 1 to 4 looked at how a retry can be spelled, and too little at which files are read.** Those rounds had come to no blocker or major when a fresh session read the whole change and found three blockers in the choice of files. All three were in the first version.
2. **Fix round 5 was a redesign.** It replaced the walk of directories with git's list and brought in status 2. Nine of the twelve findings of rounds 5 to 8 came with it. One more came with fix rounds 6 and 7, and two were older. They are about a missing directory, the self-test's exit statuses, tests and wording. After fix round 5 no finding showed a retry that passes in ordinary use.

The kind narrowed from settings that pass, to the status of a run that could not check, to a case that needs a second process. The last fix introduced none of the last round's findings. One minor correctness finding stayed open as a stated limit then, and no other correctness or contract finding; the judgement seat has since closed it. This note was brought up to date for rounds 5 to 8 with this record, after the last of them.

**After round 10.** Blockers and majors: the fresh read on `708a2b0d`, Neon 4; the reads after fix round 9, GPT 1 and Neon 0; after fix round 10, GPT 0. Three of the four were limits that the text did not state, and one was the join with `main`. The major after round 9 was about this record. No finding of these rounds is a defect in the program. Fix round 10 introduced three of the last four, all wording. No correctness or contract finding was open but that one.

**After the message check.** Blockers and majors: GPT 4 and 1, Neon 0 and 2, on the message, this record and the workflow's gates, none on a new defect in the program. One of the four is the point of round 8, which the judgement seat closed. The whole-change read that followed has no blocker or major. No correctness or contract finding is open.

**After fix round 13.** Blockers and majors: GPT 1 and 1 on `c1768338`, then 0 on the 122 lines and 1 and 0 on the texts; Neon 0 and 2 on fix round 13. None is about the program. The kinds are the seats of the consistency pass, wording, and what this record has to list. Fix round 13 introduced two of the eight findings on `5c784790`: the old round counts, and the missing tags with the old convergence note. No correctness or contract finding is open.

**After fix round 14.** Neon 0 and 0, with three minors on this record. Fix round 14 introduced two of them. No correctness or contract finding is open.

## Whole-change read

Required, because more than two fix rounds are complete (workflow §3, step 8).

- **First read**, by Astra in a fresh session: target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `0439f1274c5cfa350b131d02bd0b556df5d346cb`, squash tree `083e23521c1548275b139cc5a77b2e1b8f350d8a`. FAIL 3/2/2; its findings are above. The change has changed much since, so this read does not cover the candidate.
- **Last passing read before the joins**, by Neon in a new conversation: the same base, head `98244573e1ad91f73ef626f067bc9e6386885779`, tree `25affd68b754fca103f3bf2a5457ff276f953ef1`. PASS 0/0/0. Its brief asked for the last fixes to be verified. Its log shows that it read the full diff from the base, from the first line to the last. It also read `cargo_env.rs` and `repository.rs` in full, and parts of `bans.rs`, `cell.rs`, `cell/runtime.rs`, `cell/index.rs`, `lib.rs`, `fuzz.rs`, `deps/purpose/walk.rs`, `length.rs`, the coding standards and `testing.md`.
- **Carried to** `1aaa1e44c8b87d0cf63b3385b2a7d56e98a4f650`, tree `701c672f41316abc8818d9a091a7daef1b3e89e6`, same base. The difference is two comment sentences, one printed line and its expected text. Both seats read that whole difference and passed it, found no other place that expects the old line, and found no other change of behaviour. No check, file choice or exit status changed, so the read covered that head too. It does not cover the joins.
- **Fresh read**, by Neon in a new conversation, on `708a2b0d`, beside `main` at `5d946ba8`: FAIL 0/4/3. Its findings led to the first join and fix round 9.
- **Read of the joined change**, by Neon in a new conversation: target base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`, head `76e19a52df06bb6c758da201864738f2ae4227e9`, tree `5f43fef4fdcc96b90f6cdc74614c720009a01ada`. PASS 0/0/3. Fix rounds 10 and 11 follow it: one limit reworded in the module comment and rule 15, and this record. Sol read the first of them. Fix rounds 12 to 15 change only this record and the squash message.
- **Fresh read of the final text**, by Neon in a new conversation: the same base, head `2adb746d9c534eb8e32bf658ef622479f57f1130`, tree `0f64d950b2566812e2e34196c391a9fea4bc1bab`. PASS 0/0/1; the minor is about this record. It read the whole diff from base to head. It also read in full `.config/nextest.toml`, `.cargo/config.toml`, both workflows, the two manifests, `args.rs`, `bans/cargo_env.rs`, `check.rs`, `fixture.rs`, `lib.rs`, `repository.rs`, `retries.rs` with its self-test and tests, `tests.rs`, `workflows/tests.rs`, `workflows/policy/tests.rs`, the coding standards, `testing.md` and this record, and parts of the other changed files and of `workflow.md`. It checked the head id and the workflow pins, and could not check the ids of the base and squash trees. After it this branch changes only this record.
- **Carried to the candidate**, target base `96f9cf8aede1902f33ba05e7954d511898602ec8`. The basis: the third join brings only the four files of #477, `lint.rs` with its tests and self-test and one record. This change touches none of them, and its diff from the base is the same, by `git patch-id`. The rules it relies on did not change. Neon read what the join brings against this change, on `0a8ea7fb`: PASS 0/0/0.

## Consistency pass

Commit: 0a8ea7fb4e8f0ca6cfdf9483283a5aa118518756

The commit is the third join with `main`. After it only this record changes. The list was written on `a5ae9b3c`, fix round 11. Between the two, the report differs in two candidate rows, and Neon wrote the two lines they touch anew, `WORKFLOW` and `clean` of the self-test, on this commit. It found no other line made false by the join. Sol, `codex:gpt-6.2-sol` at xhigh, checked both there, and that the join makes no other line false: PASS 0/0/0.

- **Writer:** `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository, in four new conversations of 31, 31, 31 and 29 definitions, on the code of `a5ae9b3c`. It wrote all 122 lines below anew, from the code, the diff and the report's candidates, and then compared them with the lines that stood here. It found no reuse or consistency defect in the code: PASS 0/0/0 in each part. The author copied the lines; ten were then corrected in the verifier's words.
- **Verifier:** Sol, `codex:gpt-6.2-sol`, at xhigh through the codex CLI, in a new session. It checked all 122 verdicts and all 275 displayed candidate rows at `a5ae9b3c`: FAIL 0/0/10. No label was wrong. Ten reasons were: two stale line numbers and eight imprecise phrases. All ten now have its words. Neon then checked the ten new reasons at `5c784790` against the definitions and the sites they name: all ten are true.
- **What the new list replaces, and why.** Two seats of the first list were departures. Sol, `codex:gpt-6.2-sol`, wrote most of its lines at high effort, though the workflow (§2, "Model routing") asks for xhigh. The author, `claude-code:claude-opus-5-6`, wrote four lines after the joins, though the workflow keeps the author's family out of both seats. Neon verified the first list, and wrote eight of its lines anew on `2adb746d`. No line of the first list stands now.
- **What Neon found in the first list:** kind, consistency between parts; no line was about a defect of the code. About thirty tests and constants were `[departure]` with no repeated item or no reason for repeating it. Several lines named no candidate, or left out candidates with a score of 100 or more. Three lines claimed more than the code shows: that tests cover the text of the cell's `Failure`, that one test plants a link in every place the check reads, and that another covers every directory. All are answered by the new lines.
- **Report:** `cargo xtask reuse-report` from `96f9cf8a` to that commit, floor 40, cap 5: 92 added and 30 changed definitions. 40 have no candidate. The highest score is 120, for `run` of the self-test. The two `PROFILES` constants, `check_admission` and the `fmt` of `UsageError`, of `Error` and of the cell's `Failure` score 100.
- **Cut by the cap:** 127 for `fmt` of `UsageError`, of `Error` and of the cell's `Failure`; 88 for `run` of the self-test; 64 for `check::run`; 59 for `retries::run`; 54 for `is_cargo_config`, `is_cargo_dir`, `is_searched` and `is_directory_name`; 49 for `pure::read`; 39 for `retries::read`; 34 for `cargo_env::violations`; 31 for `retries::check`; 29 for `release_entry`; 20 for `parse` and `run_at`; 11 for `CHECK`; 9 for the closure `report`; 6 for `refused` of the self-test; 5 for `retries::scan` and `check_refuses_a_link_in_each_place_it_reads`; 4 for `check_admission`; 3 for `cargo_env::keys`, `length::scan`, `zero_follows`, `below` and `plant`; 2 for `cell::runtime::checked`; 1 for `profile_violations` and `check_lists_an_unread_file_after_the_violations_of_the_others`; none for the rest.
- **Rows without a verdict:** three removed definitions, `utf8_error_line`, the closure `list` of `worktree`, and `approved_pr_base`; and three manual files, `.config/nextest.toml` and the two workflows.
- **Manual files:** in `.config/nextest.toml` only two comments change, and no setting. Both workflows gain the same two steps, `check-retries` and its `--self-test`. Compared with the neighbouring steps of the other checks, they have the same form, `cargo --locked xtask <check>`, and like them fail the job by their exit status.
- **Manual comparisons by the first writer:** `crates/` and `fuzz/` by what the code does, by type and by impl block: file readers and walkers, fixture setup and replacement, the repository inventory, command capture, line numbering, TOML and JSON readers, error formatting, and the neighbouring tests.
- **Findings:** kind, consistency between parts. The first writer's two lists named these.
  - Fixed: the cargo file names (`cargo_env::NAMES`), the numbered TOML lines, the path-aware read (`pure::read`), the line of an offset, the numbered text lines, the list writer of the error messages, and git's listing as text. The link check on `.github`, the double reading of a cargo configuration and a copied path calculation went away with the walk.
  - Closed as departures, three, all in the self-test: joining a command's two outputs, two statements; replacing a planted text, one statement; and writing one report line. A shared function would be longer than what it saves. A planted text that is missing fails its case, because the expected finding is then absent. The first writer accepted the three reasons in its last lines.
- **Order:** the pass came after the first review seats and not before them, a departure from the workflow's step 5.

- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1370 | Adds `CheckRetries { self_test: bool }` to `args::Task`, matching sibling check variants such as `CheckPure`.
- [extends] crates/xtask/src/args.rs:108 impl(fmt,::,Display,for,UsageError) fmt	fn	2171..4655 | Adds `check-retries [--self-test]` to the usage string formatted by `args::UsageError::fmt`. The 100-scoring candidate `cell::definition::Digest` (`Debug::fmt`) and the other displayed `fmt` candidates (`ironafs_events::fit::CapError`, `EncodeError`, `ironafs_time::wait::DeadlineError`, `fuzz::registry::Bound`, cut=127) format unrelated types.
- [extends] crates/xtask/src/args.rs:147 - parse	fn	4811..7636 | Adds the `"check-retries"` arm to `args::parse`, calling `args::parse_self_test` like sibling `check-*` arms, with `lib::run_task` updated to dispatch `Task::CheckRetries`. Opened candidates `xtask::json::parse` and `cell::machine::BootId::parse` (cut=20) parse non-CLI inputs.
- [reuses] crates/xtask/src/args/tests.rs:105 - parse_routes_rule_checks_with_and_without_self_test	fn	2885..5225 | Calls `args::tests::parses` in place of its former inline loop (matching `parse_cell_smoke_takes_no_option` and `parse_routes_workflow_modes_and_rejects_mixed_options`) and adds `check-retries` with and without `--self-test`.
- [reuses] crates/xtask/src/args/tests.rs:178 - parse_rejects_extra_rule_check_arguments	fn	5227..6603 | Calls `args::tests::parses` in place of its former inline loop (matching `parse_routes_rule_checks_with_and_without_self_test`) and adds the `check-retries --all` rejection case.
- [new] crates/xtask/src/bans.rs:373 - numbered_lines	fn	17132..17294 | Factors leading UTF-8 BOM stripping and 1-based line numbering out of `bans::config_lines` and `bans::cargo_env::violations` so `bans::config_lines`, `bans::cargo_env::violations` and `retries::profile_violations` (via `cargo_env::numbered`) share them. Compared candidate `bans::config_lines` (which now delegates to it) and `fuzz::paths` (which numbers lines without stripping a BOM).
- [reuses] crates/xtask/src/bans.rs:379 - config_lines	fn	17356..17571 | Calls `bans::numbered_lines` for BOM removal and 1-based line numbers, keeping its blank-line and `#`-comment filter for `crate_config_drift` and `bans::read`. Candidate `workflows::yaml::plain_block_line` tests YAML block indentation instead.
- [extends] crates/xtask/src/bans/cargo_env.rs:27 - Token	enum	982..1074 | Widens `bans::cargo_env::Token` from private to `pub(crate)` with no variant change so `cargo_env::numbered` and `cargo_env::keys` can expose it to `retries::profile_violations`.
- [reuses] crates/xtask/src/bans/cargo_env.rs:72 - numbered	fn	2649..2829 | Calls `bans::numbered_lines` and `bans::cargo_env::tokens` to supply `(line_number, line, tokens)` to both `bans::cargo_env::violations` and `retries::profile_violations`.
- [extends] crates/xtask/src/bans/cargo_env.rs:79 - keys	fn	3014..3963 | Widens `bans::cargo_env::keys` from private to `pub(crate)` with no body change so `retries::profile_violations` shares decoded TOML key extraction with `bans::cargo_env::violations`.
- [reuses] crates/xtask/src/bans/cargo_env.rs:128 - violations	fn	4827..6110 | Calls `bans::cargo_env::numbered` in place of its former BOM-stripping and tokenization loop while keeping `bans::cargo_env::keys`, serving both `bans::cargo_env::check` and `retries::include_violations`. Opened candidates `bans::build_overrides`, `bans::fired_violations`, `retries::profile_violations` and `bans::uncovered` (cut=34) check different inputs.
- [extends] crates/xtask/src/bans/cargo_env.rs:173 - NAMES	const	6233..6295 | Widens `bans::cargo_env::NAMES` from private to `pub(crate)` with no value change so `retries::is_cargo_config` shares the Cargo config filenames with `cargo_env::candidates`. Candidate `ironafs_xdr::decode::tests::NAMES` is an unrelated XDR test cap.
- [reuses] crates/xtask/src/cell.rs:232 impl(fmt,::,Display,for,Failure) fmt	fn	8772..15842 | Calls `cell::write_each` in `Failure::Definition` (matching `Failure::Teardown` and `Failure::CleanUp`), keeping identical indented output while `Failure::Step` and `Failure::Install` stay distinct for `EngineText` escaping and the 20-item `LISTED` cap. The 100-scoring candidate `cell::definition::Digest` (`Debug::fmt`) and the other `fmt` candidates (`CapError`, `Digest` `Display`, `Udp6Error`, `EncodeError`, cut=127) format unrelated types.
- [extends] crates/xtask/src/cell.rs:396 - write_each	fn	15903..16123 | Widens `cell::write_each` to `pub(crate)` and generalizes its slice element type from `Failure` to `T: fmt::Display` so `Failure::Definition` and `xtask::Error::fmt` share it alongside `Failure::Teardown` and `Failure::CleanUp`.
- [reuses] crates/xtask/src/cell/index.rs:241 - release_entry	fn	8960..11129 | Calls `cell::runtime::line_at(text, error.valid_up_to())` in place of the removed `utf8_error_line`, keeping the same 1-based line lookup for UTF-8 errors.
- [reuses] crates/xtask/src/cell/runtime.rs:549 - checked	fn	18835..19487 | Calls `cell::runtime::line_at` with `error.utf8_error().valid_up_to()` (replacing removed `utf8_error_line`) alongside its existing call to `cell::runtime::require_success`, preserving output for callers `cell::runtime::checked_output` and `cell::probe::wait`. Opened candidates `ironafs_os::peer::checked`, `cell::machine::tests::checked`, `os::binding::checked` and `os::self_test::mirrors::checked` (cut=2) validate unrelated domains.
- [extends] crates/xtask/src/cell/runtime.rs:570 - line_at	fn	19549..19710 | Generalizes the removed `cell::runtime::utf8_error_line` from `Utf8Error` to any byte offset `at: usize`. `checked` and `release_entry` call `runtime::line_at` directly. `command_violations` uses the `cell::line_at` re-export. Candidate `os::inventory::tests::line_at` is a test helper that finds a unique string marker in `&str`.
- [extends] crates/xtask/src/check.rs:20 - run	fn	500..3340 | Adds `crate::retries::run(self_test, output)?` to `check::run`'s `self_test` loop alongside sibling rule checks (`bans`, `deps`, `pure`, `seams`, `os`). Opened candidates `seams::self_test::run`, `workflows::self_test::run` and `fuzz_deny::run` (cut=64) run single checks or self-tests rather than the local check aggregate.
- [reuses] crates/xtask/src/deps/purpose/walk.rs:419 - package_rules	fn	12910..17436 | Replaces its inline `fuzz::git_ls_files` and UTF-8 check with a call to `fuzz::git_ls_files_text` to list cached repository paths.
- [reuses] crates/xtask/src/fuzz.rs:440 - git_ls_files_text	fn	16615..16860 | Calls `fuzz::git_ls_files` and decodes stdout as UTF-8, consolidating the conversion shared by `deps::purpose::walk::package_rules`, `length::scan` and `repository::working_paths`.
- [reuses] crates/xtask/src/length.rs:67 - scan	fn	2150..3369 | Replaces its inline `fuzz::git_ls_files` and UTF-8 check with a call to `fuzz::git_ls_files_text` before passing the listing to `length::staged`. Opened candidates `deps::pure_source::scan`, `retries::scan` and `os::scan::scan` (cut=3) inspect different inputs and rules.
- [extends] crates/xtask/src/lib.rs:54 - Error	enum	1220..2146 | Adds the `Unverified { check, reasons }` variant to `Error`, matching the shape of `Error::Rules`.
- [reuses] crates/xtask/src/lib.rs:119 impl(Error) unverified	fn	3083..3266 | Calls `finding_lines` to build `Error::Unverified`, mirroring sibling constructor `Error::rules`. Candidate `retries::tests::unverified` is a test helper that extracts `reasons` from `retries::check`.
- [extends] crates/xtask/src/lib.rs:158 impl(Error) exit_code	fn	4191..4693 | Adds `Self::Unverified { .. }` to `Error::exit_code`'s exit-status-2 arm alongside `Self::Usage(_)`. Candidates `ironafs_os::peer::PeerCredentials::pid` and `ironafs_xdr::borrowed::BorrowedWord::reveal_i32` return a stored PID and decode a signed XDR word, respectively.
- [reuses] crates/xtask/src/lib.rs:178 impl(fmt,::,Display,for,Error) fmt	fn	4731..6627 | Calls `cell::write_each` in the new `Error::Unverified` arm and replaces the former inline loops in `Error::Rules` and `Error::SelfTest` with it. The 100-scoring candidate `cell::definition::Digest` (`Debug::fmt`) and the other `fmt` candidates (`CapError`, `EncodeError`, `RandomError`, `Bound`, cut=127) format unrelated types.
- [extends] crates/xtask/src/lib.rs:226 - run_task	fn	6631..8578 | Adds the `args::Task::CheckRetries` arm to `run_task`, dispatching `self_test` and `output` to `retries::run` like sibling `Check*` arms.
- [extends] crates/xtask/src/pure.rs:733 - read	fn	28766..28889 | Widens `pure::read` from private to `pub(crate)` with no body change so `retries::read` shares its path-tagged `fs::read` error mapping. Opened candidates `walk::read_trees`, `capture::read_record`, `shards::read_assembly`, `workflows::read_text` and `reuse_report::items::read` (cut=49) walk trees, cap/decode UTF-8 or lex Rust instead of returning raw bytes.
- [reuses] crates/xtask/src/repository.rs:23 - root	fn	716..989 | Calls `repository::git_text` and `Error::path_io` (extracted from `repository::with_scratch`) to return the canonical repository root for both `repository::with_scratch` and `retries::run`. Opened candidates `hooks::hooks_directory` (queries `--git-path hooks` as raw bytes without canonicalizing), `os::tests::rtnetlink::root` and `pure::tests::root` serve different purposes.
- [reuses] crates/xtask/src/repository.rs:33 - with_scratch	fn	1120..1482 | Calls the extracted `repository::root` in place of its former inline `rev-parse` and `canonicalize` steps while keeping `fixture::with_fresh_dir` unchanged for `length`, `reuse_report` and `retries`. Opened candidates `cell::archive::tests::scratch_with`, `retries::self_test::ends` and `workflows::lint::run` do not resolve a canonical repository root beside scratch creation.
- [reuses] crates/xtask/src/repository.rs:72 - paths	fn	2479..2748 | Calls `repository::records` and `repository::checked` (generalized from `reuse_report::tree::paths`, which now delegates to it) so `repository::working_paths` and `reuse_report::tree` share NUL-delimited path filtering. Opened candidates `rust_source::paths`, `rust_source::tests::paths`, `fuzz::paths` and `reuse_report::diff::paths` parse Rust tokens, Cargo `[[bin]]` tables or `git diff --name-status` pairs instead.
- [reuses] crates/xtask/src/repository.rs:86 - working_paths	fn	2939..3518 | Calls `fuzz::git_ls_files_text` and `repository::paths` (via its local `list` closure, extracted from `reuse_report::tree::worktree`, which now delegates to it) so `reuse_report::tree::worktree` and `retries::scan` share tracked-minus-deleted and untracked-unignored path enumeration.
- [reuses] crates/xtask/src/repository.rs:91 working_paths list	closure	3106..3249 | Calls fuzz::git_ls_files_text and repository::paths for each git ls-files listing in repository::working_paths. Unrelated to the release-entry formatting closure list in cell/index/tests.rs:571.
- [new] crates/xtask/src/retries.rs:60 - CHECK	const	2734..2770 | Names "check-retries" for rule and unverified errors, scratch directories, pass output, and retries::self_test. Compared with abi.rs:98, bans.rs:103, deps/self_test.rs:27, and fuzz.rs:32 (other command names) plus cell/owned/tests.rs:22 (a container id fixture).
- [departure] crates/xtask/src/retries.rs:64 - PROFILES	const	2880..2926 | Names ".config/nextest.toml" for the production check, kept separate from retries/self_test.rs:25 PROFILES (score 100) so a misspelled production path fails the self-test instead of matching the fixture. Unrelated to pure.rs:163 PROFILES, which lists Cargo build profiles.
- [new] crates/xtask/src/retries.rs:65 - GITHUB	const	2927..2958 | Names ".github" as the scan root for retries::below, retries::is_directory_name, and retries::scan. Compared with workflows.rs:25 (DIRECTORY = ".github/workflows") and workflows.rs:294 (inline root.join(".github")); no shared ".github" constant exists.
- [new] crates/xtask/src/retries.rs:66 - XTASK	const	2959..2994 | Names "crates/xtask" as the package subtree for retries::below, retries::is_directory_name, and retries::scan. Compared with cell/definition.rs:933 (pins_path) and retries/self_test.rs:29-30 (SOURCE, SHARED); no shared "crates/xtask" constant exists.
- [departure] crates/xtask/src/retries.rs:71 - OPTION	const	3167..3213 | Assembles "--retries" with concat!("--", "retries") so retries.rs does not trip its own text scan, kept separate from retries/self_test.rs:21 OPTION (concat!("--ret", "ries")) so a misspelled flag fails the self-test and from check.rs:34 (literal "--retries", "0" for nextest). Unrelated to os/operand/array_output.rs:23 OPTION ("core::option::Option").
- [new] crates/xtask/src/retries.rs:72 - REFUSED	const	3214..3394 | Lists the four refused nextest environment variables and config-file flags (each split via concat! to avoid self-matching) for command_violations. Compared with retries/self_test.rs:22-23 (VARIABLE, CONFIG_OPTION, which independently spell two individual entries for planted cases) and pure.rs:149 CLEARED_ENVIRONMENT (compiler and cargo environment variables cleared from child processes).
- [reuses] crates/xtask/src/retries.rs:83 - profile_violations	fn	3651..4578 | Calls bans::cargo_env::numbered and bans::cargo_env::keys for BOM stripping, 1-based line numbers, and decoded TOML key names, then checks the line text for plain retries = 0. Compared with bans/cargo_env.rs:128 violations (Cargo include/env checks), os/inventory.rs:1256 split_cells, cell/ca.rs:215 listed_members, os/binding/tests.rs:69 udp6, and os/inventory/tests.rs:26 problems_of.
- [new] crates/xtask/src/retries.rs:113 - zero_follows	fn	4829..5355 | Checks whether an OPTION match has " 0" or "=0" followed by ASCII whitespace or EOF, or is immediately preceded by `"` and followed by `",`, optional ASCII whitespace, `"0"`, optional ASCII whitespace, and `,` or `]`. Compared with wipe.rs:161 names, retries.rs:177 below, abi/qualified.rs:157 gcc_undeclared_name, fuzz/manifest.rs:317 has_anchor, unix_nodump/tests/kernel.rs:198 status_holds, and pure.rs:480 word_at; none checks nextest retry flag forms.
- [reuses] crates/xtask/src/retries.rs:130 - command_violations	fn	5566..6533 | Calls cell::line_at (shared with cell::runtime and cell::index) for 1-based line numbers on invalid OPTION matches (via zero_follows) and ASCII case-folded REFUSED matches. Distinct from retries.rs:158 include_violations, deps.rs:1030 own_lints_differences, and reuse_report/tests.rs:8 rows.
- [reuses] crates/xtask/src/retries.rs:158 - include_violations	fn	6643..7240 | Calls bans::cargo_env::violations and formats its Violation::CargoInclude and Violation::Unreadable results as check-retries diagnostics. Distinct from retries.rs:130 command_violations, deps.rs:1030 own_lints_differences, and reuse_report/tests.rs:8 rows.
- [new] crates/xtask/src/retries.rs:177 - below	fn	7406..7620 | Tests whether a slash-separated Git path lies strictly beneath dir with ASCII case folding, rejecting dir and dir/ itself. Compared with reuse_report/tree.rs:39 scoped (case-sensitive prefix filters), wipe.rs:161 names, retries.rs:113 zero_follows, unix_nodump/tests/kernel.rs:198 status_holds, abi/qualified.rs:157 gcc_undeclared_name, and fuzz/manifest.rs:317 has_anchor.
- [reuses] crates/xtask/src/retries.rs:185 - is_cargo_config	fn	7698..7946 | Uses bans::cargo_env::NAMES with retries::is_cargo_dir to match Cargo configuration paths ASCII case-insensitively on slash-separated Git listings. Unlike pure.rs:445 config_files, which walks filesystem paths case-sensitively, and unrelated to cell/archive.rs:573 is_hook, cell/definition.rs:922 is_timestamp, and catalogue.rs:266 is_known.
- [new] crates/xtask/src/retries.rs:195 - is_cargo_dir	fn	7997..8138 | Checks whether the final "/"-separated component of a Git path equals ".cargo" ASCII case-insensitively. Compared with pure.rs:445 config_files (case-sensitive on-disk parent check), bans/cargo_env.rs:177 candidates (joins ".cargo"), reuse_report/tree.rs:39 scoped, ironafs-events/tests/it/support.rs:73 is_journald_name, catalogue.rs:266 is_known, and trace.rs:295 is_word.
- [new] crates/xtask/src/retries.rs:202 - is_searched	fn	8190..8299 | Selects check-retries input paths by combining retries::below for GITHUB and XTASK with retries::is_cargo_config. Compared with reuse_report/tree.rs:39 scoped, catalogue.rs:266 is_known, trace.rs:295 is_word, cell.rs:416 is_set, cell/archive.rs:573 is_hook, and cell/definition.rs:922 is_timestamp.
- [new] crates/xtask/src/retries.rs:209 - is_directory_name	fn	8490..8702 | Checks whether a Git path (after stripping trailing "/") is GITHUB, XTASK, or a ".cargo" directory entry (via retries::is_cargo_dir) with ASCII case folding. Compared with ironafs-events/tests/it/support.rs:73 is_journald_name, cell/definition.rs:898 is_package_name, cell/definition.rs:922 is_timestamp, cell/archive.rs:573 is_hook, and retries.rs:185 is_cargo_config.
- [reuses] crates/xtask/src/retries.rs:225 - read	fn	9070..9606 | Calls `repository::working_file` to validate the path, skips regular files standing in for watched directories, then calls `pure::read`, refuses UTF-16 BOMs and decodes the remaining bytes lossily. Distinct from trace.rs:43 read, workflows/yaml.rs:98 read, os/allowlist.rs:243 read, and os/operand.rs:1541,2430 read.
- [new] crates/xtask/src/retries.rs:241 - Scan	struct	9649..9876 | Holds the count of read files alongside separate violations and unread vectors for retries::check and retries::self_test::check_planted. Compared with deps/purpose/walk.rs:858 Scan and os/scan.rs:153 Scan, which hold Rust source-walk facts.
- [reuses] crates/xtask/src/retries.rs:256 - scan	fn	10040..11325 | Calls repository::working_paths (shared with reuse_report::tree::worktree) and retries::read to inspect PROFILES and selected working files, recording missing GITHUB/XTASK files and read failures separately from rule violations. Compared with length.rs:67 scan, os/scan.rs:555 scan, bans/cargo_env.rs:205 check, InitReply::new, Mint::caller, Mint::handle, and os/self_test.rs:60 replace_compiled.
- [new] crates/xtask/src/retries.rs:301 - check	fn	11552..11964 | Maps retries::scan results to check-retries's status precedence: rule violations (with unread appended) return Error::Rules, unread items alone return Error::unverified, and a clean scan returns the file count. Compared with fuzz/manifest.rs:437 check, cell/machine.rs:270 check, reuse_report/require.rs:114 check, deps/self_test/purpose_grants.rs:112 check, and os/self_test.rs:1613 outside_in.
- [reuses] crates/xtask/src/retries.rs:327 - run	fn	12228..12610 | Calls repository::root for normal runs and repository::with_scratch for --self-test, routing through could_not_run and settle to preserve exit-status-2 startup failures and inner self-test results over scratch cleanup. Compared with length.rs:35 run (which always uses with_scratch) and seams.rs:2118, fuzz.rs:612, deps.rs:1335, and fuzz/manifest.rs:870 run (which load Cargo metadata).
- [new] crates/xtask/src/retries.rs:347 - settle	fn	12927..13256 | Combines the captured self-test result with repository::with_scratch's outcome so an inner self-test error wins over scratch cleanup and a failure before the closure ran becomes Error::Unverified via could_not_run. Compared with ironafs-fuse/tests/it/decode_invariants.rs:196 settle (FUSE INIT fixture), fixture.rs:404 with_fresh_dir (prefers cleanup errors), seams/census/self_test.rs:27 run (inline two-step cleanup without Unverified), and cell.rs:407 finish (merges cell::Failure values).
- [new] crates/xtask/src/retries.rs:361 - run_at	fn	13492..13714 | Runs retries::check with non-rule errors mapped through could_not_run, then writes the pass line while leaving output I/O failures as Error::Io (exit status 1). Compared with retries/self_test.rs:261 run, seams/census/self_test.rs:27 run, length/self_test.rs:92 run, fuzz/manifest/self_test.rs:1047 run_cases, and grants/self_test.rs:299 run_in, which use the same signature and the same pattern for reporting write errors. Those functions run planted self-tests. `run_at` reports a single repository scan.
- [new] crates/xtask/src/retries.rs:368 - could_not_run	fn	13836..14046 | Preserves Error::Rules, Error::SelfTest, and Error::Unverified while wrapping other Error variants via Error::unverified so startup and execution failures exit with status 2. Compared with lib.rs Error constructors and length.rs, deps.rs, fuzz.rs, and seams.rs, none of which maps operational errors to Error::Unverified.
- [departure] crates/xtask/src/retries/self_test.rs:21 - OPTION	const	743..800 | Repeats "--retries" independently from retries.rs:71 OPTION (using concat!("--ret", "ries") so this file passes its own scan) so a misspelling in retries.rs fails the self-test instead of matching the fixture. Unrelated to os/operand/array_output.rs:23 OPTION ("core::option::Option").
- [departure] crates/xtask/src/retries/self_test.rs:22 - VARIABLE	const	801..866 | Repeats "NEXTEST_RETRIES" independently from retries.rs:72 REFUSED (split as concat!("NEXTEST_RET", "RIES") to avoid self-matching) so a misspelling in REFUSED fails the self-test.
- [departure] crates/xtask/src/retries/self_test.rs:23 - CONFIG_OPTION	const	867..935 | Repeats "--config-file" independently from retries.rs:72 REFUSED (split as concat!("--config", "-file") to avoid self-matching) so a misspelling in REFUSED fails the self-test.
- [departure] crates/xtask/src/retries/self_test.rs:25 - PROFILES	const	937..983 | Repeats ".config/nextest.toml" independently from retries.rs:64 PROFILES (score 100) so a wrong production lookup path fails the self-test instead of matching the planted file. Unrelated to pure.rs:163 PROFILES (&["dev", "release"]).
- [departure] crates/xtask/src/retries/self_test.rs:26 - WORKFLOW	const	984..1034 | Repeats ".github/workflows/ci.yml" from crates/xtask/src/workflows/lint/tests.rs:11 FILE (score 60), which is private to a #[cfg(test)] unit-test module and cannot be imported by runtime --self-test code. Supplies an independent planted workflow path and expected diagnostic path for check-retries --self-test.
- [new] crates/xtask/src/retries/self_test.rs:27 - CARGO	const	1035..1076 | Names ".cargo/config.toml" for planted self-test cases, kept independent of bans/cargo_env.rs:173 NAMES so the self-test verifies retries::is_cargo_config. Compared with pure/self_test.rs:147, which embeds ".cargo/config.toml" as an inline fixture literal rather than a shared constant.
- [new] crates/xtask/src/retries/self_test.rs:28 - OLD_CARGO	const	1077..1123 | Names "tools/.cargo/config" for the extensionless Cargo configuration self-test case, kept independent of bans/cargo_env.rs:173 NAMES. Compared with pure/self_test.rs:695, which embeds "tools/.cargo/config" as an inline fixture literal rather than a shared constant.
- [new] crates/xtask/src/retries/self_test.rs:29 - SOURCE	const	1124..1173 | Defines the planted xtask source path ("crates/xtask/src/check.rs") used by clean and cases. Compared with SOURCE in crates/xtask/src/fuzz/manifest/self_test.rs (a decoder path), crates/xtask/src/os/self_test/clauses.rs (inline Rust source in impl_count), and crates/ironafs-xdr/src/encode/tests.rs (an Error value), none of which names this path.
- [new] crates/xtask/src/retries/self_test.rs:30 - SHARED	const	1174..1220 | Defines the planted xtask path outside src/ ("crates/xtask/shared.rs") used by clean and cases. Compared with SHARED in crates/xtask/src/os/self_test/mirrors.rs, which embeds an OS inventory fixture file rather than a relative path literal.
- [departure] crates/xtask/src/retries/self_test.rs:33 - refused	fn	1289..1517 | Independently formats the command refusal string using self_test::OPTION rather than sharing the format template in retries::command_violations, so the self-test and retries/tests.rs catch a misspelled OPTION or message drift in production. Compared with the name-only refused helpers in crates/ironafs-config/src/cell_name/tests.rs, crates/ironafs-config/src/syntax/tests.rs, crates/ironafs-config/tests/it/syntax.rs, crates/ironafs-fuse/src/session/tests.rs, and crates/ironafs-os/src/stand_in_errno.rs (cut=6), which extract errors or return an errno stand-in.
- [new] crates/xtask/src/retries/self_test.rs:41 - clean	fn	1587..2225 | Builds the six-file retry-free git-tree baseline for check-retries --self-test. Compared with clean in crates/xtask/src/deps/self_test.rs:1414 and crates/xtask/src/pure/self_test.rs:79, which build Cargo workspace Fixture values from crates/xtask/src/fixture.rs, and clean in crates/xtask/src/workflows/lint/tests.rs:84, which builds a single-file Answer struct for the actionlint/ShellCheck stand-in in #[cfg(test)] unit tests.
- [new] crates/xtask/src/retries/self_test.rs:64 - Case	type	2356..2427 | Tuple alias for one planted retry case (name, target file, substring replaced, replacement text, and single expected violation). Compared with Case in crates/ironafs-xdr/src/encode/tests.rs and local Case/NoteCase types in crates/xtask/src/length/self_test.rs, crates/xtask/src/bans/self_test.rs, and crates/xtask/src/grants/self_test.rs, each tailored to its own check's inputs and assertions.
- [departure] crates/xtask/src/retries/self_test.rs:66 - cases	fn	2429..5355 | Builds 12 planted check-retries cases, calling self_test::refused for six option cases and independently spelling the expected diagnostics from retries::{profile_violations, command_violations, include_violations} for the other six so the self-test catches production message drift. Compared with Property::cases in crates/ironafs-test-support/src/property.rs and cases in crates/xtask/src/os/inventory/fixtures.rs, crates/xtask/src/os/inventory/fixtures/snapshot.rs, crates/xtask/src/os/self_test/mirrors.rs, and crates/xtask/src/wipe/self_test.rs, which cover unrelated domains.
- [new] crates/xtask/src/retries/self_test.rs:160 - Exit	type	5531..5630 | Tuple alias for one sequential CLI exit-status step (name, file path, optional replacement text or deletion, expected status code, and output substring). Compared with Case in crates/xtask/src/retries/self_test.rs and NoteCase in crates/xtask/src/length/self_test.rs, neither of which models file deletion and subprocess exit codes.
- [departure] crates/xtask/src/retries/self_test.rs:169 - exits	fn	5688..6816 | Defines five sequential CLI exit-status steps (statuses 0, 1, 1, 2, 2) with independently written expected exit codes and output fragments (including "check-retries: 6 files passed") rather than deriving them from retries::run_at, Error::exit_code, or Error::fmt, so CLI status and output regressions are caught. Compared with cases in crates/xtask/src/retries/self_test.rs, which supplies single-file edits and expected findings to the in-process `check_planted` loop in `run`.
- [reuses] crates/xtask/src/retries/self_test.rs:216 - exit_status	fn	6978..7315 | Calls crate::fixture::write_file to update a planted file (or fs::remove_file mapped with Error::path_io, since fixture.rs has no remove_file helper) and then calls ends to run check-retries and verify its exit status and output.
- [departure] crates/xtask/src/retries/self_test.rs:231 - ends	fn	7553..8303 | Repeats the two-statement lossy stdout-and-stderr join of crates/xtask/src/fuzz.rs (replay) and the one-line current_exe lookup of crates/xtask/src/repository.rs (with_scratch), crates/xtask/src/wipe/capture.rs (Tools::resolve), and crates/xtask/src/workflows/lint.rs (run), because extracting a helper for two statements would save little and unlike crate::output_text it must check non-zero exit codes and combined output. Assumes std::env::current_exe() is the xtask CLI binary, so it verifies CLI exit codes under --self-test rather than inside unit-test binaries.
- [departure] crates/xtask/src/retries/self_test.rs:261 - run	fn	8545..10549 | Cannot share a generic runner with crates/xtask/src/length/self_test.rs (run), crates/xtask/src/fuzz/manifest/self_test.rs (run_cases), crates/xtask/src/grants/self_test.rs (run_in), or crates/xtask/src/seams/census/self_test.rs (run) (cut=88, plus retries::run_at) because check-retries --self-test sequences a clean check, 12 single-replacement cases, five CLI exit-status transitions, and an outside-repository CLI run, mapping setup and scan failures through could_not_run to Error::Unverified while keeping report-write I/O errors at status 1. Uses inline str::replacen rather than a checked replacer like crates/xtask/src/fuzz/manifest/self_test.rs (edit) or crates/xtask/src/abi/self_test.rs (plant) because an unmatched edit leaves the tree clean and fails the expected single-violation check.
- [departure] crates/xtask/src/retries/self_test.rs:262 run report	closure	8627..8755 | Repeats the one-line writeln!/Error::io report closure pattern in crates/xtask/src/abi.rs (check_target), crates/xtask/src/bans/self_test.rs (run_in), crates/xtask/src/fuzz/self_test.rs (run), crates/xtask/src/wipe.rs (check_targets), and crates/xtask/src/fuzz/manifest/self_test.rs (run_cases) (cut=9) with the check-specific operation string "report check-retries self-test". A shared wrapper for one statement would add indirection without reducing code.
- [reuses] crates/xtask/src/retries/self_test.rs:311 - plant	fn	10609..10829 | Calls crate::fixture::write_file for each planted file and crate::fixture::git to initialize and force-stage the temporary git repository. Compared with plant in crates/xtask/src/fuzz/manifest/self_test.rs, crates/xtask/src/abi/self_test.rs, crates/xtask/src/deps/self_test/purpose_grants.rs, crates/xtask/src/cell/machine/tests.rs, and crates/ironafs-os/src/dump/harness.rs (cut=3), none of which writes an arbitrary file slice and stages it in git.
- [reuses] crates/xtask/src/retries/self_test.rs:325 - check_planted	fn	11054..11453 | Calls self_test::plant, retries::scan, Error::path_io, and Error::unverified to plant a repository, scan it, and return Error::Unverified whenever any input is unread even alongside policy violations. Compared with check_planted in crates/xtask/src/bans/self_test.rs and crates/xtask/src/fuzz_deny/self_test.rs, which invoke their own check modules.
- [new] crates/xtask/src/retries/tests.rs:20 - retries_check_fails_on_nonzero_retries	fn	644..1413 | Unit test exercising retries::profile_violations on 13 disallowed retries key and value spellings in nextest.toml text with independent expected diagnostics. Compared with violations_refuse_every_spelling_of_the_key in crates/xtask/src/bans/cargo_env/tests.rs and the sibling profile_violations_* tests in crates/xtask/src/retries/tests.rs. The Cargo test exercises Clippy environment keys. The sibling tests cover accepted zero, unreadable text and refusal of a retry table after a leading BOM.
- [new] crates/xtask/src/retries/tests.rs:47 - profile_violations_pass_zero_and_retries_outside_a_key	fn	1415..1635 | Unit test verifying retries::profile_violations accepts plain retries = 0 with a trailing comment and ignores retries inside comments and a quoted filter value. Compared with profile_violations_skip_a_leading_byte_order_mark in crates/xtask/src/retries/tests.rs (which tests leading UTF-8 BOM handling) and violations_accept_other_configuration in crates/xtask/src/bans/cargo_env/tests.rs.
- [new] crates/xtask/src/retries/tests.rs:53 - profile_violations_skip_a_leading_byte_order_mark	fn	1637..2026 | Unit test verifying retries::profile_violations strips a leading UTF-8 BOM for both a refused [profile.default.retries] header and an accepted retries = 0 line. Compared with profile_violations_pass_zero_and_retries_outside_a_key in crates/xtask/src/retries/tests.rs and violations_read_past_a_byte_order_mark in crates/xtask/src/bans/cargo_env/tests.rs (which tests cargo_env::violations).
- [new] crates/xtask/src/retries/tests.rs:65 - profile_violations_refuse_a_line_they_cannot_read	fn	2028..2246 | Unit test verifying retries::profile_violations refuses an unreadable TOML line ("filter = '''"). Compared with violations_refuse_a_line_they_cannot_read in crates/xtask/src/bans/cargo_env/tests.rs and include_violations_catch_an_include_and_an_unreadable_line in crates/xtask/src/retries/tests.rs, which test cargo_env::violations and include_violations.
- [new] crates/xtask/src/retries/tests.rs:73 - command_violations_pass_only_the_accepted_forms_of_zero	fn	2248..2724 | Unit test verifying retries::command_violations accepts seven valid zero forms of self_test::OPTION (space, equals, and list-string layouts). Compared with command_violations_refuse_every_other_value and command_violations_refuse_a_list_string_that_does_not_open_at_the_option in crates/xtask/src/retries/tests.rs, which test rejected spellings.
- [reuses] crates/xtask/src/retries/tests.rs:92 - command_violations_refuse_every_other_value	fn	2726..3904 | Calls self_test::refused (with self_test::OPTION) to assert the expected line-2 diagnostic from retries::command_violations across 39 disallowed option suffixes and argument forms. Compared with command_violations_refuse_a_list_string_that_does_not_open_at_the_option in crates/xtask/src/retries/tests.rs, which varies the text before the option.
- [reuses] crates/xtask/src/retries/tests.rs:144 - command_violations_refuse_a_list_string_that_does_not_open_at_the_option	fn	3906..4232 | Calls self_test::refused (with self_test::OPTION) to assert retries::command_violations refuses a list-style "\", \"0\"]" suffix when the option is not immediately preceded by an opening quote. Compared with command_violations_refuse_every_other_value in crates/xtask/src/retries/tests.rs, which tests disallowed suffixes.
- [new] crates/xtask/src/retries/tests.rs:156 - command_violations_catch_every_name_that_can_set_retries	fn	4234..4769 | Unit test exercising retries::command_violations on the four names in retries::REFUSED plus lowercase and mixed-case variants of the two environment variables (using self_test::VARIABLE, self_test::CONFIG_OPTION, and four inline concat! literals; it does not test mixed case for the two --* flags). Compared with check_lists_an_unread_file_after_the_violations_of_the_others in crates/xtask/src/retries/tests.rs, which shares only a single-element slice prefix assertion.
- [new] crates/xtask/src/retries/tests.rs:174 - command_violations_count_lines_past_a_letter_whose_upper_case_is_shorter	fn	4771..5098 | Unit test verifying retries::command_violations reports line 2 for a lowercase retry variable following U+0131 (dotless i, whose Unicode uppercase is shorter in UTF-8), confirming ASCII-only case folding preserves byte offsets for cell::line_at. Compared with command_violations_catch_every_name_that_can_set_retries in crates/xtask/src/retries/tests.rs.
- [new] crates/xtask/src/retries/tests.rs:185 - include_violations_catch_an_include_and_an_unreadable_line	fn	5100..5544 | Unit test verifying retries::include_violations formats escaped-include and unreadable-line diagnostics after a leading UTF-8 BOM while ignoring [env] entries. Compared with violations_refuse_an_include and violations_refuse_a_line_they_cannot_read in crates/xtask/src/bans/cargo_env/tests.rs, which test the underlying cargo_env::Violation variants.
- [new] crates/xtask/src/retries/tests.rs:199 - below_holds_for_what_a_directory_contains_in_any_case_and_for_nothing_else	fn	5546..6615 | Unit test verifying retries::below matches strict descendants of .github and crates/xtask under ASCII case variations and rejects the directories themselves, trailing slashes, and sibling prefixes (covers ASCII case folding and "/" separators only, not non-ASCII folding or "\\"). Compared with is_directory_name_holds_with_and_without_a_slash_at_the_end in crates/xtask/src/retries/tests.rs.
- [new] crates/xtask/src/retries/tests.rs:242 - is_directory_name_holds_with_and_without_a_slash_at_the_end	fn	6617..6988 | Unit test verifying retries::is_directory_name accepts .github, crates/xtask, .cargo, and tools/.cargo bare, with a trailing "/", or in ASCII uppercase, and rejects descendants (covers ASCII case folding and "/" separators only). Compared with below_holds_for_what_a_directory_contains_in_any_case_and_for_nothing_else in crates/xtask/src/retries/tests.rs.
- [reuses] crates/xtask/src/retries/tests.rs:254 - repository	fn	7186..7597 | Calls crate::fixture::test_dir, crate::fixture::write_file, and crate::fixture::git (requiring git on PATH) to create a canonical temporary git repository with unstaged baseline files and empty core.excludesFile/template so user git excludes do not affect untracked-file tests. Differs from self_test::plant (which force-stages files) and the candidates sealed_bytes in crates/ironafs-xdr/tests/it/support.rs, target in crates/xtask/src/cell/state/tests.rs, fresh in crates/xtask/src/files/tests.rs, repository in crates/xtask/src/os/tests/rtnetlink.rs, and check_verifies_nothing_without_a_place_it_must_read in crates/xtask/src/retries/tests.rs.
- [new] crates/xtask/src/retries/tests.rs:270 - found	fn	7645..7861 | Test helper wrapping retries::check to return an empty vector on Ok, extract Error::Rules violations, and panic on other errors. Compared with unverified in crates/xtask/src/retries/tests.rs (which requires Error::Unverified), entries in crates/xtask/src/files/tests.rs, and refusals in crates/xtask/src/fuzz/registry/tests.rs, each extracting a different result type.
- [reuses] crates/xtask/src/retries/tests.rs:279 - check_searches_a_file_that_is_not_utf8_and_refuses_utf16	fn	7863..8622 | Calls repository, found, self_test::refused, and crate::fixture::remove_dir to verify retries::check scans non-UTF-8 bytes under .github and refuses both UTF-16 BOMs (does not test BOM-less UTF-16). Compared with the sibling check_* tests in crates/xtask/src/retries/tests.rs and unrelated boot_in in crates/ironafs-sim/src/sched/tests.rs.
- [reuses] crates/xtask/src/retries/tests.rs:302 - check_reads_a_cargo_configuration_named_in_any_case	fn	8624..9001 | Calls repository, crate::fixture::write_file, found, self_test::refused, and crate::fixture::remove_dir to verify mixed-ASCII-case tools/.Cargo/Config.toml is scanned (tests ASCII case folding only, not non-ASCII folding). Compared with the sibling check_* tests in crates/xtask/src/retries/tests.rs, including #[cfg(unix)] check_refuses_a_link_in_each_place_it_reads.
- [reuses] crates/xtask/src/retries/tests.rs:314 - check_reads_files_in_a_directory_cargo_builds_into	fn	9003..9744 | Calls repository, crate::fixture::write_file, found, self_test::refused, and crate::fixture::remove_dir to verify retries::check still scans .cargo/config.toml and .github/out/ci.yml when build.target-dir points at those directories (plants the config text without invoking cargo). Compared with the sibling check_* tests in crates/xtask/src/retries/tests.rs.
- [new] crates/xtask/src/retries/tests.rs:334 - check_reads_an_ignored_file_only_if_it_is_tracked	fn	9746..10226 | Tests that an ignored `.github/local.yml` is skipped until force-staged with `git add -f`, calling `repository`, `found`, `self_test::refused` and `fixture::{git, write_file, remove_dir}`. Compared candidates `check_searches_a_file_that_is_not_utf8_and_refuses_utf16`, `check_reads_a_cargo_configuration_named_in_any_case`, `check_reads_files_in_a_directory_cargo_builds_into` and `check_passes_over_a_plain_file_named_cargo`, none of which tests `.gitignore` handling.
- [new] crates/xtask/src/retries/tests.rs:345 - check_passes_over_a_plain_file_named_cargo	fn	10228..10538 | Tests that a regular file named `.cargo` containing a retry option is skipped by `retries::check`, calling `repository`, `found` and `fixture::{write_file, remove_dir}`. Compared candidates `check_searches_a_file_that_is_not_utf8_and_refuses_utf16`, `check_reads_an_ignored_file_only_if_it_is_tracked`, `check_reads_a_cargo_configuration_named_in_any_case` and `check_reads_files_in_a_directory_cargo_builds_into`, plus `check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read` (which tests required directories `.github` and `crates/xtask`).
- [new] crates/xtask/src/retries/tests.rs:358 - check_refuses_a_link_in_each_place_it_reads	fn	10540..12258 | Unix-only test (`#[cfg(unix)]`, `std::os::unix::fs::symlink`; does not run on Windows) checking symlink refusal at `.cargo`, `tools/.cargo`, `.github/dir`, `.github/.cargo/config.toml`, `crates/xtask/shared.rs`, `.github`, `crates/xtask` and `.config/nextest.toml` using `repository`, `found` and `fixture::{write_file, remove_dir}`. Compared candidates `check_refuses_a_nested_repository_in_place_of_a_directory`, `check_reads_a_cargo_configuration_named_in_any_case`, `bans::canary::tests::{files_does_not_follow_a_link_and_tampered_refuses_it, files_does_not_follow_a_linked_directory_above_the_canary}` and `cell::record::tests::source_revision_reports_a_file_it_cannot_read_and_uses_nothing_in_its_place` (cut=5), plus `pure::tests::package_files_list_every_file_and_follow_no_link`, none of which tests `retries::check` symlinks.
- [new] crates/xtask/src/retries/tests.rs:405 - check_refuses_a_nested_repository_in_place_of_a_directory	fn	12260..12771 | Tests that a nested git repository initialized in `.cargo`, `.github` or `crates/xtask` is refused as an unsupported repository path, calling `repository`, `found` and `fixture::{git, write_file, remove_dir}`. Compared candidate `check_refuses_a_link_in_each_place_it_reads`, which tests Unix symlinks rather than nested `.git` repositories.
- [new] crates/xtask/src/retries/tests.rs:421 - unverified	fn	12827..13015 | Test helper calling `retries::check` and extracting `Error::Unverified { reasons, .. }` (panicking on other results) for `retries/tests.rs`. Compared candidates `retries::tests::found` (extracts `Error::Rules` violations and returns an empty `Vec` on `Ok`), `files::tests::entries` (lists sorted directory entries) and `Error::unverified` in `lib.rs` (constructs `Error::Unverified`).
- [new] crates/xtask/src/retries/tests.rs:429 - check_verifies_nothing_without_a_place_it_must_read	fn	13017..13567 | Tests that `retries::check` reads 3 files on the base fixture and returns `Error::Unverified` when `crates/xtask/src/check.rs` or `.github/ci.yml` is removed, calling `repository`, `check`, `unverified` and `fixture::{write_file, remove_dir}`. Compared candidates `check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read` (replaces each directory with a regular file) and `repository` (fixture builder called here).
- [new] crates/xtask/src/retries/tests.rs:447 - check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read	fn	13569..14270 | Tests that replacing `.github` or `crates/xtask` with a regular file (empty or containing a retry option) yields `Error::Unverified` rather than scanning that file, calling `repository`, `unverified` and `fixture::{write_file, remove_dir}`. Compared candidate `check_verifies_nothing_without_a_place_it_must_read` (deletes a file inside the directory) and neighbour `check_passes_over_a_plain_file_named_cargo` (optional `.cargo` file passes).
- [new] crates/xtask/src/retries/tests.rs:467 - check_lists_an_unread_file_after_the_violations_of_the_others	fn	14272..15040 | Tests that removing `.config/nextest.toml` alone yields `Error::Unverified` and that adding a `.github/ci.yml` retry yields `Error::Rules` with the violation before the unread error, calling `repository`, `unverified`, `found`, `self_test::refused` and `fixture::{write_file, remove_dir}`. Compared candidates `retries::tests::command_violations_catch_every_name_that_can_set_retries` and `bans::tests::{build_overrides_needs_cargo_to_say_the_build_finished, build_overrides_refuses_a_report_it_cannot_read_whole, build_overrides_needs_a_report_from_every_build_script_built, build_overrides_needs_build_finished_last}` (cut=1). The retries candidate checks the command scanner directly with a one-element `matches!` assertion. The four `build_overrides` candidates use slice assertions for Cargo build diagnostics.
- [new] crates/xtask/src/retries/tests.rs:489 - run_at_fails_with_status_1_if_only_the_report_cannot_be_written	fn	15042..15528 | Tests that a write failure in `retries::run_at` on a fixture repository returns `Error::Io` with operation `"report check-retries"` and exit code 1 rather than `Error::Unverified`, calling `repository`, `run_at` and `fixture::remove_dir`. Compared candidates `self_test_fails_with_status_1_if_only_its_report_cannot_be_written` (exercises `run(true, ...)` and `"report check-retries self-test"`) and `check_planted_tells_a_file_it_cannot_read_from_a_finding`, plus `deps::self_test::tests::report_fails_when_only_the_newline_does_not_fit`.
- [new] crates/xtask/src/retries/tests.rs:508 - self_test_verifies_nothing_if_it_cannot_plant_a_case	fn	15530..16068 | Tests that `self_test::run` returns `Error::Unverified` (exit code 2) with a fixture-directory creation reason when given a regular file as its scratch path, calling `fixture::{test_dir, remove_dir}`. Compared candidates `check_planted_tells_a_file_it_cannot_read_from_a_finding` (tests `check_planted` and `could_not_run`) and `cell::machine::tests::this_machine_takes_the_facts_from_the_open_file_not_from_its_path` (macOS-only `/dev/fd` test).
- [new] crates/xtask/src/retries/tests.rs:523 - self_test_fails_with_status_1_if_only_its_report_cannot_be_written	fn	16070..16488 | Tests that a write failure in `retries::run(true, ...)` returns `Error::Io` with operation `"report check-retries self-test"` and exit code 1 rather than `Error::Unverified`. Compared candidate `run_at_fails_with_status_1_if_only_the_report_cannot_be_written` (tests `run_at` on a fixture repository with `"report check-retries"`) and `deps::self_test::tests::report_fails_when_only_the_newline_does_not_fit`.
- [new] crates/xtask/src/retries/tests.rs:540 - check_planted_tells_a_file_it_cannot_read_from_a_finding	fn	16490..17525 | Tests `self_test::check_planted` on a complete fixture with a retry and with `.config/nextest.toml` omitted (yielding `Error::Unverified` even beside the retry), plus `could_not_run` exit codes for `Error::Unverified` (2) and `Error::SelfTest` (1), calling `fixture::{test_dir, remove_dir}`, `self_test::refused` and `Error::self_test`. Compared candidates `self_test_verifies_nothing_if_it_cannot_plant_a_case`, `run_at_fails_with_status_1_if_only_the_report_cannot_be_written` and `settle_keeps_what_the_self_test_says_if_its_directory_stays`, which test `self_test::run`, `run_at` and `settle`.
- [new] crates/xtask/src/retries/tests.rs:565 - settle_keeps_what_the_self_test_says_if_its_directory_stays	fn	17527..18788 | Tests `retries::settle` with synthetic `Error` values across pass, `Error::Unverified`, `Error::SelfTest`, failed cleanup after success and unstarted-run cases (no real filesystem removal failure is induced). Compared candidate `check_planted_tells_a_file_it_cannot_read_from_a_finding`, which tests `self_test::check_planted` and `could_not_run` rather than `settle`.
- [reuses] crates/xtask/src/retries/tests.rs:566 settle_keeps_what_the_self_test_says_if_its_directory_stays stays	closure	17606..17729 | Calls `Error::io` with `"remove scratch"` and `ErrorKind::PermissionDenied` to supply repeated synthetic cleanup errors in `settle_keeps_what_the_self_test_says_if_its_directory_stays`. No report candidates appeared; compared sibling local closure `shown` and `Error::io` in `lib.rs`.
- [new] crates/xtask/src/retries/tests.rs:571 settle_keeps_what_the_self_test_says_if_its_directory_stays shown	closure	17734..17875 | Local test closure inside `settle_keeps_what_the_self_test_says_if_its_directory_stays` calling `retries::settle`, `Error::exit_code` and `ToString::to_string` to assert error exit code and formatted text. Compared name-only candidates `cell::tests::install_failure_lists_20_violations_and_says_how_many_there_were::shown`, `cell::tests::smoke::records_every_answer::shown` and `seams::check_sampling_body::shown`, which format cell failures, smoke streams and source paths.
- [reuses] crates/xtask/src/reuse_report/tree.rs:60 - paths	fn	1693..1795 | Calls `repository::paths` with `CHECK` and `scoped` in place of its previous inline `records`/`scoped`/`checked` pipeline, keeping the same result at its caller `reuse_report::tree::load`. Compared other `paths` candidates `fuzz::paths`, `reuse_report::diff::paths`, `rust_source::paths` and `rust_source::tests::paths`, which parse unrelated inputs.
- [reuses] crates/xtask/src/reuse_report/tree.rs:127 - worktree	fn	3867..4408 | Calls `repository::working_paths` (replacing the removed `list` closure and cached/deleted/untracked merge) alongside existing `repository::working_file`, preserving the path set, `changed` additions and error behaviour for its caller `reuse_report::tree::load`. No report candidates appeared; compared `retries::scan`, the other caller of `repository::working_paths`.
- [new] crates/xtask/src/tests.rs:86 - unverified_keeps_its_reasons_and_exits_with_status_2	fn	2901..3412 | Tests `Error::unverified` field preservation, embedded-newline formatting and exit code 2 in `crates/xtask/src/tests.rs`. No report candidates appeared; compared neighbouring tests `self_test_failure_keeps_fields_and_renders_found_lines`, `self_test_findings_preserve_display_order` and `rules_preserve_display_order`, which cover `Error::SelfTest` and `Error::Rules` with exit code 1.
- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | Updates existing `workflows::policy::PR_BLOBS` to the new reviewed `.github/workflows/ci.yml` blob IDs (with and without `ci-ok`) after adding the `check-retries` steps. No report candidates appeared; compared sibling pins `PR_BASE_BLOBS`, `MAIN_BLOB` and `MAIN_BASE_BLOB`.
- [extends] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	902..1034 | Updates existing `workflows::policy::PR_BASE_BLOBS` to the prior `PR_BLOBS` values (for `.github/workflows/ci.yml` without the retries steps in `Base`, `Default` and `Prior` roles). No report candidates appeared; compared sibling pins `PR_BLOBS`, `MAIN_BLOB` and `MAIN_BASE_BLOB`.
- [extends] crates/xtask/src/workflows/policy.rs:28 - MAIN_BLOB	const	1035..1102 | Updates existing `workflows::policy::MAIN_BLOB` to the new reviewed `.github/workflows/ci-main.yml` blob ID containing the `check-retries` steps. No report candidates appeared; compared sibling pins `MAIN_BASE_BLOB`, `PR_BLOBS` and `PR_BASE_BLOBS`.
- [new] crates/xtask/src/workflows/policy.rs:29 - MAIN_BASE_BLOB	const	1103..1175 | Adds the prior `.github/workflows/ci-main.yml` blob ID for `Base`, `Default` and `Prior` roles in `workflows::policy::reviewed_blob`. No report candidates appeared; compared sibling constants `MAIN_BLOB`, `PR_BASE_BLOBS`, `PR_BLOBS`, `MEASUREMENT_BLOB` and `MIXED_CI_BLOB` in `workflows/policy.rs`, none of which holds this base-role main workflow OID.
- [extends] crates/xtask/src/workflows/policy.rs:179 - reviewed_blob	fn	6905..7278 | Extends existing `workflows::policy::reviewed_blob` by sharing the `Role::Base | Role::Default | Role::Prior` check across `Classification::Pr` and `Classification::Main` and admitting `MAIN_BASE_BLOB` for `Classification::Main` in those roles. Compared candidate `os::grammar::reserved`, which only tests `RESERVED_NAMES` membership.
- [new] crates/xtask/src/workflows/policy/tests.rs:25 - reviewed_blob_refuses_the_base_only_main_blob_for_candidate_and_merge	fn	867..1463 | Tests `reviewed_blob` on `MAIN_BASE_BLOB` across the six `Role` variants (`Prior`, `Base`, `Default`, `Candidate`, `Merge`, `Other`) under `Classification::Main` and `Classification::Pr`. Compared candidate `reviewed_blob_refuses_base_only_pr_blobs_for_candidate_and_merge` (checks `PR_BASE_BLOBS` for `Prior`, `Candidate`, `Merge`) and neighbour `reviewed_blob_refuses_an_unapproved_pr_blob_as_prior`.
- [new] crates/xtask/src/workflows/self_test.rs:624 - COMPATIBILITY	const	21794..21860 | Lifts the compatibility-job split marker previously local to `check_admission` into a module constant shared by `check_approved_bases` and `check_admission`. No report candidates appeared; compared sibling constants in `workflows/self_test.rs` (`STAND_IN`, `ARCHIVE_BASE`, `STAND_IN_BASE`, `LISTENER`) and `workflows/policy/tests.rs::review_compatibility_job_validates_dependency_and_is_pr_only` (which splits on `"  ci-ok:\n"`).
- [reuses] crates/xtask/src/workflows/self_test.rs:628 - approved_base	fn	22001..22480 | Calls `workflows::self_test::replace` to strip the contiguous two-step `check-retries` block from either `PR` or `MAIN`, replacing the removed PR-only `approved_pr_base`. Compared candidate `workflows::blob_id`, which hashes workflow text with `git hash-object`.
- [reuses] crates/xtask/src/workflows/self_test.rs:644 - check_approved_bases	fn	22628..24346 | Extracted from `check_admission` and calls `approved_base`, `admission_inventories`, `inventory`, `evaluate`, `inspect` and `check` to verify the prior PR and main-push workflow pins in `Base`/`Default` roles and their refusal as candidates. Compared candidate `workflows::self_test::check_cross_ref`, which shares the helper signature and `admission_inventories` setup to plant `workflow_run` listeners across roles.
- [reuses] crates/xtask/src/workflows/self_test.rs:695 - check_admission	fn	24348..26318 | Delegates the prior-base checks to `check_approved_bases` and splits the PR fixture with `COMPATIBILITY` while continuing to call `admitted`, `replace`, `inspect`, `check` and `check_cross_ref`. Compared candidates `check_terminals` (score 100), `run`, `check_measurement`, `check_parked` and `check_parked_cross_ref` (cut=4), which are sibling self-test sections in `workflows/self_test.rs` covering other workflow rules.
- [new] crates/xtask/src/workflows/tests.rs:39 - approved_base_refuses_a_step_between_the_two_it_removes	fn	1149..1889 | Tests `self_test::approved_base` on `.github/workflows/ci.yml` and `.github/workflows/ci-main.yml`, confirming it succeeds on both and fails with `"fixture replacement did not change the input"` when a step is inserted between the two `check-retries` steps. No report candidates appeared; compared neighbouring tests `empty_definition_is_refused_as_empty`, `planted_workflow_cases_match_their_deciding_outcomes`, `hosted_inspection_reconciles_only_the_two_pinned_events` and `review_mixed_ci_requires_the_clean_measurement_destination` in `workflows/tests.rs`.

Written by claude-code:claude-opus-5-6 for the maintainer.
