<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# The flaky-test rule and the retries check (#76)

Class P: contributors see a new command, its messages and a changed rule. [Issue #76](https://github.com/ironafs/ironafs/issues/76) has the same class. The earlier draft is [#114](https://github.com/ironafs/ironafs/pull/114).

- Base of rounds 1 to 8: `93150b39e2ae51599949e40b2acb39ce291c0f87`.
- Reviewed head: `1aaa1e44c8b87d0cf63b3385b2a7d56e98a4f650`, tree `701c672f41316abc8818d9a091a7daef1b3e89e6`. This record was first added on top of it, in `f7051904`.
- Both seats passed `1aaa1e44`. The last passing read of the whole change before the joins was on `98244573e1ad91f73ef626f067bc9e6386885779`. A fresh read on `708a2b0d` failed, 0/4/3, and led to the first join and fix round 9. The read of the joined change is on `76e19a52df06bb6c758da201864738f2ae4227e9`: PASS 0/0/3. The last read of the whole change is on `2adb746d9c534eb8e32bf658ef622479f57f1130`: PASS 0/0/1. After it only this record changes. See "Whole-change read".
- After the reviewed head: two joins with `main`, fix rounds 9 to 12, and this record. Round 9 came between the two joins, and rounds 10 to 12 after both.
  - `e17993af1326dc3324b3a57c5f1f93e3715e2264` joins `main` at `5d946ba84227f6d962fbcec62e95ddcb3fd88b75`. `args.rs` and `cell.rs` conflicted, on the usage line and on neighbouring declarations; both sides are kept.
  - `bf937f095ac63e7a1457d50f99347bbece0f2e13`, tree `573c7b7258ee730b3deefe708cd0416f88fa1186`, joins `main` at `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`, the target base. The two sides have no file in common, and the change has the same `git patch-id` before and after.
- The pull request head and squash tree are the second join, fix rounds 10 (`2f8b0d98`), 11 (`a5ae9b3c`) and 12 (texts only), and this record, and are named in the merge packet.

`claude-code:claude-opus-5-6` wrote the code, the tests, the changed documents and this record. Text by `claude-code:claude-opus-5-5` from the earlier draft remains: the four workflow step lines, the command's routing, parts of the entry function and of the self-test's frame, a test name, and most sentences of rule 15's flaky-test part and of the timeout comment in `.config/nextest.toml`. The draft's commits name no other model. Its own TOML reader and most of its 26 planted cases are not used. GPT and Gemini wrote no part of the change. Two short phrases of fix round 4 had stayed close to words that Sol proposed. `1aaa1e44` reworded both. In this record the two families wrote only verdict lines.

The contract came first: `docs/specs/testing.md`, 5.4, point 6, and 5.5, point 2. It was reviewed before this code, in [its own record](2026-11-21-m2a-63-testing.md).

## What changes

- **Rule 15 of the coding standards** says what a flaky test is and what to do about it, when a timeout may be raised, and what quarantine needs. It says that no check enforces the quarantine mark yet.
- **`cargo xtask check-retries`** refuses a retry setting other than 0.
  - It opens `.config/nextest.toml` by its name. A `retries` key there may only say `retries = 0`, on its own line.
  - It takes the other files from git: the tracked ones, and the untracked ones that git does not ignore. It reads every file under `.github/`, every `.cargo/config` and `.cargo/config.toml`, and every file of the `xtask` package. Names are compared without regard to ASCII case.
  - In those files `--retries` passes in three exact forms. `NEXTEST_RETRIES` is refused, and so are three names of other nextest configurations: `NEXTEST_CONFIG_FILE`, `--config-file` and `--tool-config-file`.
  - A cargo configuration that includes another, a file with a UTF-16 byte order mark, and a symbolic link are refused. The link rule covers each of these files, `.github`, `crates/xtask` and any `.cargo`.
- **Exit statuses** follow `testing.md`, section 7, point 1: 0 for a pass, 1 for a violation, 2 for "verified nothing". A new error, `Error::Unverified`, carries status 2. It stands for a file that cannot be read, nothing below `.github/` or `crates/xtask/`, or git failing. If another file shows a violation, the status is 1 and the unread files are listed after it. No other check uses the new error yet.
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

- a name put together from parts, spelled with escapes, or held in a UTF-16 file without a byte order mark;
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
- The self-test expects that no other process changes its scratch directory. The directory is named for the process and lies beside the executable; nothing in the system keeps others out. If another process deletes a planted file after it is staged and before the files are listed, the file can count as deleted and not as unread. The self-test then ends with 1 if that file held the planted retry. If it was an unchanged file, the self-test can also pass, status 0, without having read it. Sol found the first case in round 8; the judgement seat found the second and closed the point (see "Rulings").
- When the self-test fails and its scratch directory cannot be removed either, only the first error is shown.
- No test shows git missing, or a real scratch directory that cannot be removed. The rule for the second is tested with made-up errors.

## Evidence

All on 2026-12-24, on macOS arm64, by the author's or the controller's runs, but for the hosted run in the first row. No review seat ran the code.

| Commit | EXECUTED |
|---|---|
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

The last full check ran at `76e866a2`, before the comment change of fix round 11. The hosted checks ran after it, on `2adb746d`. The commits after that change only this record, and get a hosted run of their own.

The issue asks for a planted `retries = 1`. The self-test has it. On the first version, `retries = 1` planted in the repository's own `[profile.ci]` made the check exit 1 and name the line.

`nextest` marked a passing test of this module as leaky in some runs: a child process still held the output when the test ended. The last run at `98244573` shows none. The run at `76e19a52` marked two tests outside this module, `catch_quietly_reads_formatted_message` and `pin_print_warning_on_stderr_with_a_zero_exit_is_refused`. The cause was not looked into.

NOT EXECUTED: the tests of this change on Windows; nextest itself with each refused spelling.

## Seats

Claude wrote the change, so the first reviewer is GPT, and Gemini read it as a second family. The GPT seats ran through the codex CLI, read-only, at xhigh effort, except for the rewordings on `1aaa1e44`, round 10 on `76e866a2` and the check of the message, which ran at high, the pin of class P. "Sol" is `codex:gpt-6.2-sol` and "Astra" is `codex:gpt-6.3-astra`. "Neon" is `gemini:gemini-4-neon-high`, through the Antigravity CLI, with the repository; each round was a new conversation. The xhigh GPT seats and Neon at high are above the effort that class P asks for. Every verdict is uncalibrated on IronAFS for this pin and kind of seat.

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
| `.arg("--retries").arg("0")`, a line continuation, and a comment before the 0 were refused (S, N) | major | before; correctness | the first was accepted in fix round 1 and refused again in round 2; the others stay refused. See "Rulings" |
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
| An author as writer, a writer below its pin, and no check of the last reason of `checked` (S). The message left out the writer's effort (N, minor) | blocker | the joins and fix rounds 9 to 11; other | Neon wrote the eight lines anew. @@LINESCHECK@@ |
| The owner's permission for fix rounds 9 to 11 does not name this change (S) | blocker | fix rounds 9 to 11; other | the owner's words are quoted under "Fix rounds", and the merge request names rounds 9 to 12 |
| The message did not say exactly which files are read and which names are refused (S) | major | the message; consistency between parts | the message names them, and "What changes" names the three configurations |
| The message left out that a violation wins over unread files, and that 2 also covers a required input that could not be read (S) | minor | the message; consistency between parts | corrected in the message; this record had both |
| The message left out until when a pull request waits for a flaky test (S) | minor | the message; consistency between parts | corrected; rule 15 had it |
| The message counted eleven fix rounds without their numbering, and put round 9 after both joins (S) | minor | the message; consistency between parts | corrected, and the order is in the header |
| The message could be read as if CI ran the tests on Windows, and left out that nextest was not run with each refused spelling (N major, S minor for the second) | major | the message; consistency between parts | corrected: CI only lints for Windows |
| The message named two findings kept as stated limits, and there are more (N) | minor | the message; consistency between parts | corrected: it names the harmless spellings and the hidden second error too |
| The message left out Sol's FAIL 0/1/3 on `76e19a52`, and called all findings of the last reads points of text (N) | minor | the message; consistency between parts | corrected |
| The message left out the tests that nextest marked as leaky (N) | minor | the message; consistency between parts | one sentence added |
| The message left out other limits of the evidence: the failed run's status and the steps it did not reach, and the revision of the 122 verdicts (S) | minor | the message; consistency between parts | corrected in both |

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
- **Fix round 12**, this record and the squash message only, for the check of the message and the whole-change read above. No code, comment or rule changed. Its verifiers are the check of the eight verdict lines under "Consistency pass" and the two checks of the message.

The owner's permission of 2026-12-24 for rounds past the second is general: "you can run fixes more then twice, you can do it as many times as you think it's needed". The maintainer's session read it as covering this change. Rounds 3 to 8 rest on it. Asked to name the changes, the owner confirmed on the same day: "Fix rounds: my permission of 2026-12-24 covers 353, 130, 131, 111, 114, 124 and 133, all rounds made so far". 114 is the pull request of the earlier draft of this change. Fix rounds 9 to 12 came later. They rest on the same general words and on the owner's standing permission for small fix rounds, of the same day: "And I believe I said that if it's wording and other stuff like that, you have my permission to do it? and smaller ones...". Rounds 9 to 12 are of that kind: wording and this record, and in round 9 three places that now call helpers which exist, with the same behaviour. Neither sentence names this change. The merge request therefore names these rounds, so that the owner's approval of it confirms them.

The rounds are numbered 1 to 12 without a gap. Rounds 4 and 11 only fixed a seat's own minor findings and had no verification round of their own.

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

## Whole-change read

Required, because more than two fix rounds are complete (workflow §3, step 8).

- **First read**, by Astra in a fresh session: target base `93150b39e2ae51599949e40b2acb39ce291c0f87`, head `0439f1274c5cfa350b131d02bd0b556df5d346cb`, squash tree `083e23521c1548275b139cc5a77b2e1b8f350d8a`. FAIL 3/2/2; its findings are above. The change has changed much since, so this read does not cover the candidate.
- **Last passing read before the joins**, by Neon in a new conversation: the same base, head `98244573e1ad91f73ef626f067bc9e6386885779`, tree `25affd68b754fca103f3bf2a5457ff276f953ef1`. PASS 0/0/0. Its brief asked for the last fixes to be verified. Its log shows that it read the full diff from the base, from the first line to the last. It also read `cargo_env.rs` and `repository.rs` in full, and parts of `bans.rs`, `cell.rs`, `cell/runtime.rs`, `cell/index.rs`, `lib.rs`, `fuzz.rs`, `deps/purpose/walk.rs`, `length.rs`, the coding standards and `testing.md`.
- **Carried to** `1aaa1e44c8b87d0cf63b3385b2a7d56e98a4f650`, tree `701c672f41316abc8818d9a091a7daef1b3e89e6`, same base. The difference is two comment sentences, one printed line and its expected text. Both seats read that whole difference and passed it, found no other place that expects the old line, and found no other change of behaviour. No check, file choice or exit status changed, so the read covered that head too. It does not cover the joins.
- **Fresh read**, by Neon in a new conversation, on `708a2b0d`, beside `main` at `5d946ba8`: FAIL 0/4/3. Its findings led to the first join and fix round 9.
- **Read of the joined change**, by Neon in a new conversation: target base `6f362e30bdca93b3e8cd56534dd3977ce5a7d9e4`, head `76e19a52df06bb6c758da201864738f2ae4227e9`, tree `5f43fef4fdcc96b90f6cdc74614c720009a01ada`. PASS 0/0/3. Fix rounds 10 and 11 follow it: one limit reworded in the module comment and rule 15, and this record. Sol read the first of them. Fix round 12 changes this record only.
- **Fresh read of the final text**, by Neon in a new conversation: the same base, head `2adb746d9c534eb8e32bf658ef622479f57f1130`, tree `0f64d950b2566812e2e34196c391a9fea4bc1bab`. PASS 0/0/1; the minor is about this record. It read the whole diff from base to head. It also read in full `.config/nextest.toml`, `.cargo/config.toml`, both workflows, the two manifests, `args.rs`, `bans/cargo_env.rs`, `check.rs`, `fixture.rs`, `lib.rs`, `repository.rs`, `retries.rs` with its self-test and tests, `tests.rs`, `workflows/tests.rs`, `workflows/policy/tests.rs`, the coding standards, `testing.md` and this record, and parts of the other changed files and of `workflow.md`. It checked the head id and the workflow pins, and could not check the ids of the base and squash trees. After it only this record changes, so it covers the candidate.

## Consistency pass

Commit: a5ae9b3c2331495b5969c68ac58b336313376ea9

The commit is fix round 11, after the second join with `main`. The seats below wrote and checked the lines on the commits they name. The report was then made again, and every line was set to it by file, name and kind. `main` also changed the candidates of `parse`, `scan`, `check_refuses_a_link_in_each_place_it_reads` and the closure `shown`; none of the new candidates scores above 53, and Neon has written their four lines anew.

- **Two departures, and what repaired them.** The author wrote four verdict lines, though the workflow keeps the author's family out of both seats. Sol made its first two lists and 28 later lines, and checked eight lines on `76e866a2`, at high effort, though the workflow asks for xhigh. To repair the first, Neon wrote these eight lines anew in a new conversation on `2adb746d`, from the report and the code: the author's four, and the four whose candidates `main` changed. They stand below as Neon wrote them; the author compared their facts with the report and the code, and changed nothing. Neon found the old lines to leave out candidates and callers, two minor findings. For the second departure: Neon at its pin checked every line of Sol's lists, and Sol checked the 17 corrected lines at xhigh. @@LINESCHECK@@
- **The author as writer:** the workflow's step 5 excludes the controller's family from both seats. After the joins the author, `claude-code:claude-opus-5-6`, wrote four lines all the same: `checked`, which holds the call that was in `checked_output`; the `fmt` of the cell's `Failure`; and the two rule-check tests of `args`. Neon checked all four on `76e19a52` and found their labels and reasons right. Two of them have since gained a caller each. Sol checked these four and the four lines whose candidates `main` changed, directly in the source, on `76e866a2`. All eight held, but for one sentence of `checked`, since taken out. Neon's new lines replace all eight.
- **Writer:** `codex:gpt-6.2-sol`, high effort, codex CLI, read-only. The workflow (§2, "Model routing") pins this seat at xhigh, so this is the second departure. It wrote a first list on `0439f127`, a second on `63fa6712`, the lines of 28 definitions on `98244573`, and two at the reviewed head, these at xhigh. Lines of definitions that had not changed were kept.
- **Verifier:** `gemini:gemini-4-neon-high`, Antigravity CLI, with the repository, in two parts, lines 1 to 61 and 62 to 121. Lines 1 to 61, all checked at the code: FAIL 0/4/3. It refused two labels and two reasons, called three reasons imprecise, and gave the corrected line for each of the seven. Lines 62 to 121, all checked at the code: FAIL 0/10/0, ten labels or reasons, each with its corrected line. The writer then checked the 17 corrected lines at xhigh. It accepted nine. For eight tests it kept the label `[departure]`, and now names the neighbouring test and the difference. The verifier then read these eight lines and the two new ones at the code: PASS 0/0/1. Its one minor point, a fuller reason for `exits`, is taken as it wrote it, after the controller checked the names in it.
- **Report:** `cargo xtask reuse-report` from `6f362e30` to that commit, floor 40, cap 5: 92 added and 30 changed definitions. 40 have no candidate. The highest score is 120, for `run` of the self-test. The two `PROFILES` constants, `check_admission` and the `fmt` of `UsageError`, of `Error` and of the cell's `Failure` score 100.
- **Cut by the cap:** 127 for `fmt` of `UsageError`, of `Error` and of the cell's `Failure`; 88 for `run` of the self-test; 64 for `check::run`; 59 for `retries::run`; 54 for `is_cargo_config`, `is_cargo_dir`, `is_searched` and `is_directory_name`; 49 for `pure::read`; 39 for `retries::read`; 34 for `cargo_env::violations`; 31 for `retries::check`; 29 for `release_entry`; 20 for `parse` and `run_at`; 11 for `CHECK`; 9 for the closure `report`; 6 for `refused` of the self-test; 5 for `retries::scan` and `check_refuses_a_link_in_each_place_it_reads`; 4 for `check_admission`; 3 for `cargo_env::keys`, `length::scan`, `zero_follows`, `below` and `plant`; 2 for `cell::runtime::checked`; 1 for `profile_violations` and `check_lists_an_unread_file_after_the_violations_of_the_others`; none for the rest.
- **Rows without a verdict:** three removed definitions, `utf8_error_line`, the closure `list` of `worktree`, and `approved_pr_base`; and three manual files, `.config/nextest.toml` and the two workflows.
- **Manual comparisons by the writer:** `crates/` and `fuzz/` by what the code does, by type and by impl block: file readers and walkers, fixture setup and replacement, the repository inventory, command capture, line numbering, TOML and JSON readers, error formatting, and the neighbouring tests.
- **Findings:** kind, consistency between parts. The first list named eight, the second seven; three were in both.
  - Fixed: the cargo file names (`cargo_env::NAMES`), the numbered TOML lines, the path-aware read (`pure::read`), the line of an offset, the numbered text lines, the list writer of the error messages, and git's listing as text. The link check on `.github`, the double reading of a cargo configuration and a copied path calculation went away with the walk.
  - Closed as departures, three, all in the self-test: joining a command's two outputs, two statements; replacing a planted text, one statement; and writing one report line. A shared function would be longer than what it saves. A planted text that is missing fails its case, because the expected finding is then absent. The writer accepted the three reasons in its last lines.
- **Order:** the pass came after the first review seats and not before them, a departure from the workflow's step 5.

- [extends] crates/xtask/src/args.rs:16 - Task	enum	302..1370 | Adds `CheckRetries` with a `self_test` flag to `Task`.
- [extends] crates/xtask/src/args.rs:108 impl(fmt,::,Display,for,UsageError) fmt	fn	2171..4655 | Adds `check-retries [--self-test]` to the usage text emitted by `UsageError::fmt`.
- [extends] crates/xtask/src/args.rs:147 - parse	fn	4811..7636 | Extends `args::parse` with a `check-retries` arm calling `parse_self_test` like sibling `check-*` arms (`check-pure`, `check-seams`), with sole non-test caller `lib::run_task` updated to route `Task::CheckRetries`. Compared candidates `ironafs_sim::trace::Op::parse`, `xtask::json::parse`, `ironafs_sim::trace::Decision::parse`, `ironafs_crypto` `wycheproof::parse` and `cell::machine::BootId::parse` (cut=20), all parsing non-CLI formats.
- [reuses] crates/xtask/src/args/tests.rs:105 - parse_routes_rule_checks_with_and_without_self_test	fn	2885..5225 | Replaces its inline assertion loop with `args::tests::parses` (matching `parse_cell_smoke_takes_no_option` and `parse_routes_workflow_modes_and_rejects_mixed_options`) and adds both `check-retries` forms to the routing table. No report candidates appeared (cut=0); compared with companion `parse_rejects_extra_rule_check_arguments`.
- [reuses] crates/xtask/src/args/tests.rs:178 - parse_rejects_extra_rule_check_arguments	fn	5227..6603 | Replaces its inline assertion loop with `args::tests::parses` (matching `parse_routes_rule_checks_with_and_without_self_test` and `parse_routes_workflow_modes_and_rejects_mixed_options`) and adds the `check-retries --all` rejection case. No report candidates appeared (cut=0).
- [extends] crates/xtask/src/bans.rs:373 - numbered_lines	fn	17132..17294 | Extracts BOM removal and physical line numbering from `bans::config_lines` so the Clippy and Cargo TOML readers share those steps.
- [reuses] crates/xtask/src/bans.rs:379 - config_lines	fn	17356..17571 | Calls `bans::numbered_lines` and filters out blank lines and comments for the Clippy configuration checks.
- [extends] crates/xtask/src/bans/cargo_env.rs:27 - Token	enum	982..1074 | Widens `cargo_env::Token` visibility so the retries checker can use the existing TOML token type.
- [reuses] crates/xtask/src/bans/cargo_env.rs:72 - numbered	fn	2649..2829 | Calls `bans::numbered_lines` and `cargo_env::tokens` to supply the physical line number, original text and tokenization result to both TOML consumers.
- [extends] crates/xtask/src/bans/cargo_env.rs:79 - keys	fn	3014..3963 | Widens `cargo_env::keys` visibility so `profile_violations` can read the decoded TOML key parts.
- [reuses] crates/xtask/src/bans/cargo_env.rs:128 - violations	fn	4827..6110 | Uses `cargo_env::numbered` for the original line text, physical line numbers and tokens consumed by the Cargo environment check.
- [extends] crates/xtask/src/bans/cargo_env.rs:173 - NAMES	const	6233..6295 | Widens `cargo_env::NAMES` to crate visibility so `retries::is_cargo_config` uses the same basenames as `cargo_env::candidates`.
- [reuses] crates/xtask/src/cell.rs:232 impl(fmt,::,Display,for,Failure) fmt	fn	8772..15842 | Calls `cell::write_each` in the `Failure::Definition` arm (matching `Failure::Teardown`, `Failure::CleanUp` and `lib.rs` `Display for Error`), preserving exact output for `Error::Cell` and tests while `Failure::Step` and `Failure::Install` stay separate for `EngineText` escaping and the 20-item cap. Compared `fmt` candidates `cell::definition::Digest` (`Debug` and `Display`), `ironafs_events::fit::CapError`, `ironafs_os::udp6::Udp6Error` and `ironafs_events::fit::EncodeError` (cut=127), which format unrelated types.
- [extends] crates/xtask/src/cell.rs:396 - write_each	fn	15903..16123 | Generalizes `cell::write_each` from cell failures to any `Display` value and makes it available to the xtask error formatter.
- [reuses] crates/xtask/src/cell/index.rs:241 - release_entry	fn	8960..11129 | Changes only because the line helper’s signature changed. `release_entry` now passes the UTF-8 error’s valid-prefix offset to `line_at`.
- [reuses] crates/xtask/src/cell/runtime.rs:549 - checked	fn	18835..19487 | Calls `cell::runtime::line_at` with `error.utf8_error().valid_up_to()` (replacing removed `utf8_error_line`, alongside `cell::index::release_entry` and `retries::command_violations`) and already calls candidate `cell::runtime::require_success`, keeping identical results for callers `checked_output` and `cell::probe::wait`. Compared candidates `ironafs_os::peer::checked`, `cell::machine::tests::checked`, `os::binding::checked` and `os::self_test::mirrors::checked` (cut=2), which check unrelated domains.
- [extends] crates/xtask/src/cell/runtime.rs:570 - line_at	fn	19549..19710 | Generalizes `cell::runtime::utf8_error_line` to accept any byte offset, serving both UTF-8 errors and retry command matches.
- [extends] crates/xtask/src/check.rs:20 - run	fn	500..3340 | Adds `retries::run` to `check::run` inside the existing loop that runs each check in ordinary and self-test modes.
- [reuses] crates/xtask/src/deps/purpose/walk.rs:419 - package_rules	fn	12910..17436 | Calls `fuzz::git_ls_files_text` to obtain the UTF-8 cached-path listing used to find manifests outside the package list.
- [reuses] crates/xtask/src/fuzz.rs:440 - git_ls_files_text	fn	16615..16860 | Calls `fuzz::git_ls_files` and adds strict UTF-8 decoding for the repository, length and dependency checks.
- [reuses] crates/xtask/src/length.rs:67 - scan	fn	2150..3369 | Calls `fuzz::git_ls_files_text` before passing the staged Rust listing to `length::staged`.
- [extends] crates/xtask/src/lib.rs:54 - Error	enum	1220..2146 | Adds `Error::Unverified` with a check name and reasons for a run that could not verify its inputs.
- [reuses] crates/xtask/src/lib.rs:119 impl(Error) unverified	fn	3083..3266 | Calls `finding_lines`, which also serves `Error::rules` and `Error::self_test_findings`, to preserve order, duplicates and embedded newlines.
- [extends] crates/xtask/src/lib.rs:158 impl(Error) exit_code	fn	4191..4693 | Extends `Error::exit_code` so `Unverified` shares status 2 with `Usage`.
- [reuses] crates/xtask/src/lib.rs:178 impl(fmt,::,Display,for,Error) fmt	fn	4731..6627 | Uses `cell::write_each` for the existing `Rules` and `SelfTest` lists and the new `Unverified` reasons, with a heading specific to each variant.
- [extends] crates/xtask/src/lib.rs:226 - run_task	fn	6631..8578 | Adds a `CheckRetries` arm to `run_task` that forwards `self_test` and the output writer to `retries::run`.
- [extends] crates/xtask/src/pure.rs:733 - read	fn	28766..28889 | Widens `pure::read` to crate visibility so the retry reader can use the same byte reader and path-aware I/O diagnostic as the purity check.
- [reuses] crates/xtask/src/repository.rs:23 - root	fn	716..989 | Extracts the root lookup from `repository::with_scratch` and calls `repository::git_text` for the Git result before canonicalizing the path.
- [reuses] crates/xtask/src/repository.rs:33 - with_scratch	fn	1120..1482 | Calls the extracted `repository::root` before creating scratch space with `fixture::with_fresh_dir`.
- [extends] crates/xtask/src/repository.rs:72 - paths	fn	2479..2748 | Generalizes `reuse_report::tree::paths` with a check name and selection predicate while retaining `repository::records` and `repository::checked`.
- [extends] crates/xtask/src/repository.rs:86 - working_paths	fn	2939..3518 | Generalizes `reuse_report::tree::worktree`’s path inventory with a caller-supplied filter and returns both the selected working paths and their untracked subset.
- [reuses] crates/xtask/src/repository.rs:91 working_paths list	closure	3106..3249 | Calls `fuzz::git_ls_files_text` and `repository::paths` for each listing requested by `working_paths`.
- [new] crates/xtask/src/retries.rs:60 - CHECK	const	2734..2770 | Names the retries check in its rule errors and self-test. The `CHECK` constants in `bans` and `fuzz` identify their own commands.
- [departure] crates/xtask/src/retries.rs:64 - PROFILES	const	2880..2926 | `self_test::PROFILES` spells the same path independently so the planted tree can catch a wrong lookup path in the checker.
- [new] crates/xtask/src/retries.rs:65 - GITHUB	const	2927..2958 | Names the recursive `.github` scan root. `workflows::inspect` uses that path to validate the parent of its narrower `DIRECTORY` inventory.
- [new] crates/xtask/src/retries.rs:66 - XTASK	const	2959..2994 | Names the literal xtask subtree for `retries::below`. `seams::workspace_files` derives source roots from Cargo workspace members and targets.
- [departure] crates/xtask/src/retries.rs:71 - OPTION	const	3167..3213 | `self_test::OPTION` spells the same retry option independently (split at a different point) so the self-test can catch a misspelling in the scanner, and `check::run` writes the literal argument directly before `"0"`; the scanner assembles `OPTION` from fragments so its own source does not present a bare retry option to the scan.
- [new] crates/xtask/src/retries.rs:72 - REFUSED	const	3214..3394 | Lists retry and configuration spellings for the recursive text scan (`self_test::VARIABLE` and `self_test::CONFIG_OPTION` independently spell two entries for planted self-test cases); `pure::CLEARED_ENVIRONMENT` (also imported by `bans`) lists variables to remove from child processes, and `pure::CONFIG_WORDS` and `pure::FILE_MACROS` list different forbidden raw-text spellings.
- [reuses] crates/xtask/src/retries.rs:83 - profile_violations	fn	3651..4578 | Uses `cargo_env::numbered` and `cargo_env::keys` for BOM handling, physical lines and decoded TOML keys, then checks the original text for the permitted assignment.
- [new] crates/xtask/src/retries.rs:113 - zero_follows	fn	4829..5355 | Checks the exact zero suffixes in command text and list strings. `pure::word_at` checks identifier boundaries, and `fuzz::manifest::has_anchor` checks Rust declaration anchors.
- [reuses] crates/xtask/src/retries.rs:130 - command_violations	fn	5566..6533 | Calls `zero_follows` to validate retry option suffixes and `cell::line_at` to locate both invalid options and prohibited names.
- [reuses] crates/xtask/src/retries.rs:158 - include_violations	fn	6643..7240 | Calls `cargo_env::violations` and maps its include and unreadable variants to retries diagnostics.
- [new] crates/xtask/src/retries.rs:177 - below	fn	7406..7620 | Checks strict descent in Git path strings with ASCII case folding and excludes a bare trailing slash. `reuse_report::tree::scoped` uses case-sensitive prefix exclusions.
- [reuses] crates/xtask/src/retries.rs:185 - is_cargo_config	fn	7698..7946 | Uses `cargo_env::NAMES` for accepted basenames and `is_cargo_dir` for the parent check, with ASCII case folding for Git path spellings.
- [new] crates/xtask/src/retries.rs:195 - is_cargo_dir	fn	7997..8138 | Checks the final component of a Git path for `.cargo` with ASCII case folding. `pure::config_files` compares an on-disk parent basename case-sensitively, and `cargo_env::candidates` constructs candidate paths.
- [reuses] crates/xtask/src/retries.rs:202 - is_searched	fn	8190..8299 | Combines `below` for the `.github` and `crates/xtask` subtrees with `is_cargo_config` for Cargo configuration files.
- [reuses] crates/xtask/src/retries.rs:209 - is_directory_name	fn	8490..8702 | Calls `is_cargo_dir` after trimming trailing slashes and uses the same trimmed path for the `.github` and `crates/xtask` directory comparisons.
- [reuses] crates/xtask/src/retries.rs:225 - read	fn	9070..9606 | Calls `repository::working_file` for regular-file and containment checks and `pure::read` for bytes, then applies the retry scanner’s encoding rules.
- [new] crates/xtask/src/retries.rs:241 - Scan	struct	9649..9876 | Carries a repository file count, policy violations and unread inputs. The `Scan` types in `deps::purpose::walk` and `os::scan` carry source analysis results.
- [new] crates/xtask/src/retries.rs:256 - scan	fn	10040..11325 | Orchestrates the retries scan by calling shared `repository::working_paths` and `retries::read` (via `repository::working_file` and `pure::read`), then dispatches `profile_violations`, `include_violations` and `command_violations` while separating `violations` and `unread` for callers `retries::check` and `retries::self_test::check_planted`. Compared candidates `InitReply::new`, `Mint::caller`, `Mint::handle`, `os::self_test::replace_compiled` and `os::scan::scan` (cut=5), plus neighbours `length::scan`, `deps::pure_source::scan`, `reuse_report::tree::worktree` and `bans::cargo_env::check`, none of which combines `.config/nextest.toml`, required-directory presence checks and the `Scan` split.
- [reuses] crates/xtask/src/retries.rs:301 - check	fn	11552..11964 | Calls `retries::scan` and returns the file count on success. It appends unread reasons after rule violations and uses `Error::unverified` when unread reasons are the only result.
- [departure] crates/xtask/src/retries.rs:327 - run	fn	12228..12610 | Shares `repository::with_scratch` with `length::run` for the self-test. The ordinary retry check needs only `repository::root`, and the self-test preserves its result when scratch removal fails.
- [departure] crates/xtask/src/retries.rs:347 - settle	fn	12927..13256 | Like `seams::census::self_test::run`, gives a completed check’s error precedence over cleanup. `settle` also handles setup failure before the self-test starts by returning `Unverified`.
- [reuses] crates/xtask/src/retries.rs:361 - run_at	fn	13492..13714 | Calls `retries::check` and `could_not_run`, then prints the number of files that passed and maps write failures through `Error::io`.
- [reuses] crates/xtask/src/retries.rs:368 - could_not_run	fn	13836..14046 | Calls `Error::unverified` for startup and execution errors, and passes through the existing `Rules`, `SelfTest` and `Unverified` diagnostics.
- [departure] crates/xtask/src/retries/self_test.rs:21 - OPTION	const	743..800 | The fixture splits its independent `OPTION` spelling at a different point from `retries::OPTION` so it can catch a misspelling in the scanner.
- [departure] crates/xtask/src/retries/self_test.rs:22 - VARIABLE	const	801..866 | The fixture supplies its own retry environment variable spelling to check the matching entry in `retries::REFUSED` independently.
- [departure] crates/xtask/src/retries/self_test.rs:23 - CONFIG_OPTION	const	867..935 | The fixture supplies its own alternate-configuration option spelling to check the matching entry in `retries::REFUSED` independently.
- [departure] crates/xtask/src/retries/self_test.rs:25 - PROFILES	const	937..983 | Keeps the planted profile path independent of `retries::PROFILES` so a wrong production lookup path fails the self-test.
- [departure] crates/xtask/src/retries/self_test.rs:26 - WORKFLOW	const	984..1034 | `workflows::lint::tests::FILE` names the same relative path for lint tests. This constant locates a synthetic retry command and supplies its independently expected diagnostic path.
- [departure] crates/xtask/src/retries/self_test.rs:27 - CARGO	const	1035..1076 | `pure::self_test::clean` (a fixture builder, not a path constant) embeds `".cargo/config.toml"` as an inline literal for a Cargo alias; the retries fixture defines `CARGO` independently so it can plant its own alias and check where the retry is reported.
- [new] crates/xtask/src/retries/self_test.rs:28 - OLD_CARGO	const	1077..1123 | Names the fixture path for Cargo’s extensionless configuration filename. `cargo_env::NAMES` supplies basenames, and `cargo_env::candidates` derives paths from caller directories.
- [new] crates/xtask/src/retries/self_test.rs:29 - SOURCE	const	1124..1173 | Names the fixture file under `crates/xtask/src/` used in `clean` and `cases`. Compared `fuzz::manifest::self_test::SOURCE` (a planted decoder library source path), `os::self_test::clauses::impl_count::SOURCE` (inline Rust source) and `ironafs_xdr::encode::tests::SOURCE` (an XDR error fixture).
- [new] crates/xtask/src/retries/self_test.rs:30 - SHARED	const	1174..1220 | Names the xtask fixture outside `src`. The `SHARED` constant in `os::self_test::mirrors` belongs to the OS mirror fixture.
- [departure] crates/xtask/src/retries/self_test.rs:33 - refused	fn	1289..1517 | Builds the expected command refusal from fixture text and the fixture's `OPTION`, independently of `command_violations`.
- [new] crates/xtask/src/retries/self_test.rs:41 - clean	fn	1587..2225 | Supplies six retry-free files for the planted baseline. `pure::self_test::clean` and `deps::self_test::clean` construct Cargo workspace fixtures for their own checks.
- [new] crates/xtask/src/retries/self_test.rs:64 - Case	type	2356..2427 | Represents a file-specific edit and one expected diagnostic. The workflow self-test's `Case` applies its edits to a single shared PR fixture, and the grants self-test's `Case` has builder and predicate fields.
- [departure] crates/xtask/src/retries/self_test.rs:66 - cases	fn	2429..5355 | Uses `refused` and independently specifies the expected diagnostics for profiles, command arguments, environment settings and Cargo includes.
- [new] crates/xtask/src/retries/self_test.rs:160 - Exit	type	5531..5630 | Defines a fixture step with a file write or removal, an expected process status and expected output text. The neighboring `Case` type describes a text replacement and expected in-process diagnostic.
- [departure] crates/xtask/src/retries/self_test.rs:169 - exits	fn	5688..6816 | Keeps independent expected exit codes and output fragments, including the literal success message `check-retries: 6 files passed`, rather than deriving them from `retries::run_at`, `Error::exit_code` and `Error::fmt`, so the self-test catches CLI output and exit-status regressions; `cases` checks single-file `check_planted` violations rather than sequential subprocess runs.
- [reuses] crates/xtask/src/retries/self_test.rs:216 - exit_status	fn	6978..7315 | Uses `fixture::write_file` for file updates and calls `ends` to verify the subprocess after either branch of the fixture edit.
- [departure] crates/xtask/src/retries/self_test.rs:231 - ends	fn	7553..8303 | Shares `fuzz::replay`’s two-statement stream conversion, then checks an exact exit code and an output fragment. A shared converter’s signature, documentation and two calls would exceed the duplicated conversion.
- [departure] crates/xtask/src/retries/self_test.rs:261 - run	fn	8545..10549 | Replaces the first match in fixtures with unique anchors. `os::self_test::plant` enforces uniqueness with a check-os diagnostic. The retries loop catches a missing anchor or target file by requiring the exact planted violation.
- [departure] crates/xtask/src/retries/self_test.rs:262 run report	closure	8627..8755 | Like `abi::check_target`’s report closure, writes one line and maps its I/O error. The operation name is check-specific, and passing it to a shared writer would leave each closure at one statement.
- [reuses] crates/xtask/src/retries/self_test.rs:311 - plant	fn	10609..10829 | Calls `fixture::write_file` to populate each case and `fixture::git` to initialize the repository and force-stage its contents.
- [reuses] crates/xtask/src/retries/self_test.rs:325 - check_planted	fn	11054..11453 | Calls `self_test::plant` and `retries::scan`, returning `Error::unverified` for unread inputs even when the scan also reports a policy violation.
- [departure] crates/xtask/src/retries/tests.rs:20 - retries_check_fails_on_nonzero_retries	fn	644..1413 | Supplies its own expected profile refusal for each invalid key or value spelling, including quoted keys and nested retry settings.
- [reuses] crates/xtask/src/retries/tests.rs:47 - profile_violations_pass_zero_and_retries_outside_a_key	fn	1415..1635 | Calls `profile_violations` on the local fixture containing a zero setting and retry text in a comment and a quoted filter.
- [departure] crates/xtask/src/retries/tests.rs:53 - profile_violations_skip_a_leading_byte_order_mark	fn	1637..2026 | Supplies its own expected refusal for a retry table header after a BOM and checks that a zero setting after a BOM passes.
- [departure] crates/xtask/src/retries/tests.rs:65 - profile_violations_refuse_a_line_they_cannot_read	fn	2028..2246 | Supplies its own expected unreadable-line diagnostic for an unterminated TOML literal.
- [departure] crates/xtask/src/retries/tests.rs:73 - command_violations_pass_only_the_accepted_forms_of_zero	fn	2248..2724 | Uses the fixture `OPTION` to check accepted zero spellings. `command_violations_refuse_every_other_value` checks invalid suffixes and argument forms.
- [departure] crates/xtask/src/retries/tests.rs:92 - command_violations_refuse_every_other_value	fn	2726..3904 | Uses `self_test::OPTION` and `self_test::refused` to check invalid suffixes. `command_violations_refuse_a_list_string_that_does_not_open_at_the_option` checks a valid suffix paired with an invalid opening.
- [departure] crates/xtask/src/retries/tests.rs:144 - command_violations_refuse_a_list_string_that_does_not_open_at_the_option	fn	3906..4232 | Uses `self_test::refused` to check a valid list suffix when the opening quote is missing or appears before other text. `command_violations_refuse_every_other_value` checks invalid suffixes.
- [departure] crates/xtask/src/retries/tests.rs:156 - command_violations_catch_every_name_that_can_set_retries	fn	4234..4769 | Uses fixture spellings for the refused names and checks an independently written diagnostic prefix for one result per case.
- [departure] crates/xtask/src/retries/tests.rs:174 - command_violations_count_lines_past_a_letter_whose_upper_case_is_shorter	fn	4771..5098 | Supplies its own expected line and variable spelling for a match after a dotless i, independently of the scanner's case conversion and offset calculation.
- [departure] crates/xtask/src/retries/tests.rs:185 - include_violations_catch_an_include_and_an_unreadable_line	fn	5100..5544 | Supplies independent expected strings for a decoded include and an unreadable line. The Cargo reader tests `violations_refuse_an_include` and `violations_refuse_a_line_they_cannot_read` check the underlying variants.
- [departure] crates/xtask/src/retries/tests.rs:199 - below_holds_for_what_a_directory_contains_in_any_case_and_for_nothing_else	fn	5546..6615 | Checks that `below` accepts mixed-case descendants and excludes the directory itself, including its slash form. `is_directory_name_holds_with_and_without_a_slash_at_the_end` checks recognition of the directory entry itself.
- [departure] crates/xtask/src/retries/tests.rs:242 - is_directory_name_holds_with_and_without_a_slash_at_the_end	fn	6617..6988 | Checks that `is_directory_name` recognizes bare, slash-terminated and uppercase directory entries. `below_holds_for_what_a_directory_contains_in_any_case_and_for_nothing_else` checks strict descent.
- [reuses] crates/xtask/src/retries/tests.rs:254 - repository	fn	7186..7597 | Uses `fixture::test_dir`, `fixture::write_file` and `fixture::git` to create an unstaged baseline and make ignore behavior controlled by the test.
- [reuses] crates/xtask/src/retries/tests.rs:270 - found	fn	7645..7861 | Calls `check` for repository tests, extracting `Rules` findings and failing the test if the scan returns another error.
- [departure] crates/xtask/src/retries/tests.rs:279 - check_searches_a_file_that_is_not_utf8_and_refuses_utf16	fn	7863..8622 | Uses `refused` for a match after invalid UTF-8 and an independent diagnostic literal for both UTF-16 byte order marks.
- [departure] crates/xtask/src/retries/tests.rs:302 - check_reads_a_cargo_configuration_named_in_any_case	fn	8624..9001 | Uses `repository` and `refused` to check mixed-case Cargo path components. `check_reads_files_in_a_directory_cargo_builds_into` checks files under configured build destinations.
- [departure] crates/xtask/src/retries/tests.rs:314 - check_reads_files_in_a_directory_cargo_builds_into	fn	9003..9744 | Uses `repository` and `refused` to check that Cargo and workflow files remain searchable under configured build destinations. `check_reads_a_cargo_configuration_named_in_any_case` checks path casing.
- [reuses] crates/xtask/src/retries/tests.rs:334 - check_reads_an_ignored_file_only_if_it_is_tracked	fn	9746..10226 | Uses `repository`, `fixture::write_file`, `fixture::git`, `OPTION`, `found`, `refused` and `fixture::remove_dir` to verify that forcing an ignored workflow file into the index changes the check’s result.
- [departure] crates/xtask/src/retries/tests.rs:345 - check_passes_over_a_plain_file_named_cargo	fn	10228..10538 | Uses `repository` and `found` to verify that a regular file named `.cargo` is skipped. `check_refuses_a_nested_repository_in_place_of_a_directory` checks refusal of Git’s nested-repository entries.
- [new] crates/xtask/src/retries/tests.rs:358 - check_refuses_a_link_in_each_place_it_reads	fn	10540..12258 | Tests symlink refusal across every file and directory `retries::check` reads using `repository`, `found` and `fixture::{write_file, remove_dir}`, with independent expected messages matching the module's test style. Compared candidates `check_refuses_a_nested_repository_in_place_of_a_directory`, `check_reads_a_cargo_configuration_named_in_any_case`, `bans::canary::tests` link tests and `cell::record::tests::source_revision_reports_a_file_it_cannot_read_and_uses_nothing_in_its_place` (cut=5), plus `pure::tests` and `deps::pure_source::tests` symlink tests, none of which covers `retries::check` links.
- [departure] crates/xtask/src/retries/tests.rs:405 - check_refuses_a_nested_repository_in_place_of_a_directory	fn	12260..12771 | Uses `repository` and independent expected path errors for nested repositories at all three directory locations. `check_refuses_a_link_in_each_place_it_reads` exercises symbolic links.
- [reuses] crates/xtask/src/retries/tests.rs:421 - unverified	fn	12827..13015 | Calls `check` and extracts `Unverified` reasons for the repository tests. The companion `found` helper extracts rule violations.
- [departure] crates/xtask/src/retries/tests.rs:429 - check_verifies_nothing_without_a_place_it_must_read	fn	13017..13567 | Uses `repository` and `unverified` with an independent baseline count and expected reasons when required content is removed. `check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read` covers a replacement file.
- [departure] crates/xtask/src/retries/tests.rs:447 - check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read	fn	13569..14270 | Independently expects the missing-content reason when a plain file replaces either required directory. `check_verifies_nothing_without_a_place_it_must_read` exercises removal without a replacement.
- [departure] crates/xtask/src/retries/tests.rs:467 - check_lists_an_unread_file_after_the_violations_of_the_others	fn	14272..15040 | Uses `unverified`, `found` and `refused` to assert that a missing profile alone leaves the check unverified and that its read error follows a planted retry finding.
- [departure] crates/xtask/src/retries/tests.rs:489 - run_at_fails_with_status_1_if_only_the_report_cannot_be_written	fn	15042..15528 | Independently checks the operation label and status 1 when the ordinary check’s output fails. `self_test_fails_with_status_1_if_only_its_report_cannot_be_written` exercises self-test output.
- [departure] crates/xtask/src/retries/tests.rs:508 - self_test_verifies_nothing_if_it_cannot_plant_a_case	fn	15530..16068 | Uses `fixture::test_dir` to put a file in place of the self-test directory and independently expects the fixture creation diagnostic and status 2.
- [departure] crates/xtask/src/retries/tests.rs:523 - self_test_fails_with_status_1_if_only_its_report_cannot_be_written	fn	16070..16488 | Independently checks the operation label and status 1 when self-test output fails. `run_at_fails_with_status_1_if_only_the_report_cannot_be_written` exercises ordinary check output.
- [departure] crates/xtask/src/retries/tests.rs:540 - check_planted_tells_a_file_it_cannot_read_from_a_finding	fn	16490..17525 | Uses `check_planted` and independent expectations to verify that a retry finding is reported for a complete fixture and that removing the profile yields `Unverified` while leaving the retry in place.
- [departure] crates/xtask/src/retries/tests.rs:565 - settle_keeps_what_the_self_test_says_if_its_directory_stays	fn	17527..18788 | Uses local `stays` and `shown` fixtures with independent status and diagnostic expectations for completed runs, failed cleanup and runs that never started.
- [reuses] crates/xtask/src/retries/tests.rs:566 settle_keeps_what_the_self_test_says_if_its_directory_stays stays	closure	17606..17729 | Calls `Error::io` to create the synthetic permission-denied cleanup error used by the `settle` test.
- [new] crates/xtask/src/retries/tests.rs:571 settle_keeps_what_the_self_test_says_if_its_directory_stays shown	closure	17734..17875 | Local test closure calling `retries::settle`, `Error::exit_code` and `Display for Error` six times inside `settle_keeps_what_the_self_test_says_if_its_directory_stays` to return `(exit_code, message)`. Compared name-only candidates `cell::tests::install_failure_lists_20_violations_and_says_how_many_there_were::shown`, `cell::tests::smoke::records_every_answer::shown` and `seams::check_sampling_body::shown` (cut=0), plus `xtask/src/tests.rs`, none of which wraps `retries::settle`.
- [reuses] crates/xtask/src/reuse_report/tree.rs:60 - paths	fn	1693..1795 | Delegates the reuse report’s changed-path parsing to `repository::paths` with its existing `scoped` predicate.
- [reuses] crates/xtask/src/reuse_report/tree.rs:127 - worktree	fn	3867..4408 | Calls `repository::working_paths` with `scoped`, adds its untracked subset to the changed paths and still reads the selected source and manifest files through `repository::working_file`.
- [departure] crates/xtask/src/tests.rs:86 - unverified_keeps_its_reasons_and_exits_with_status_2	fn	2901..3412 | Independently specifies the reason order, embedded newline, rendered diagnostic and status 2. `rules_preserve_display_order` covers the `Rules` variant and status 1.
- [extends] crates/xtask/src/workflows/policy.rs:18 - PR_BLOBS	const	647..774 | Updates `PR_BLOBS` to pin the PR workflow with the retry steps, with and without the compatibility job.
- [extends] crates/xtask/src/workflows/policy.rs:24 - PR_BASE_BLOBS	const	902..1034 | Updates `PR_BASE_BLOBS` to retain both predecessor PR workflow definitions as base-role pins.
- [extends] crates/xtask/src/workflows/policy.rs:28 - MAIN_BLOB	const	1035..1102 | Updates `MAIN_BLOB` to pin the main-push workflow containing both retry checks.
- [departure] crates/xtask/src/workflows/policy.rs:29 - MAIN_BASE_BLOB	const	1103..1175 | `MAIN_BASE_BLOB` retains the predecessor main-push definition for historical roles. `MAIN_BLOB` pins the current definition, and `PR_BASE_BLOBS` holds the historical pins for a different workflow class.
- [extends] crates/xtask/src/workflows/policy.rs:179 - reviewed_blob	fn	6905..7278 | Extends `reviewed_blob` so the existing base, default and prior role condition also admits `MAIN_BASE_BLOB` for main-push workflows.
- [departure] crates/xtask/src/workflows/policy/tests.rs:25 - reviewed_blob_refuses_the_base_only_main_blob_for_candidate_and_merge	fn	867..1463 | `reviewed_blob_refuses_base_only_pr_blobs_for_candidate_and_merge` checks PR predecessor pins. The new test independently lists the expected roles for the main predecessor pin and also checks its refusal as PR.
- [extends] crates/xtask/src/workflows/self_test.rs:624 - COMPATIBILITY	const	21794..21860 | Extracts `check_admission`'s compatibility-job marker into `COMPATIBILITY` so both historical and current PR fixtures split at the same boundary.
- [extends] crates/xtask/src/workflows/self_test.rs:628 - approved_base	fn	22001..22480 | Generalizes the PR-only `approved_pr_base` into `approved_base` for both workflows. It calls the existing `replace` helper to remove the contiguous retry steps.
- [departure] crates/xtask/src/workflows/self_test.rs:644 - check_approved_bases	fn	22628..24346 | Extracts the historical PR cases from `check_admission` and adds the historical main-push definition. It supplies expected role outcomes independently of `reviewed_blob`, while `check_cross_ref` plants cross-ref listeners.
- [extends] crates/xtask/src/workflows/self_test.rs:695 - check_admission	fn	24348..26318 | `check_admission` delegates the predecessor workflow cases to `check_approved_bases` and uses `COMPATIBILITY` to derive the current PR fixture without the compatibility job.
- [departure] crates/xtask/src/workflows/tests.rs:39 - approved_base_refuses_a_step_between_the_two_it_removes	fn	1149..1889 | Inserts a step between the two retry checks in each current workflow fixture and supplies an independent expected replacement-failure diagnostic.

Written by claude-code:claude-opus-5-6 for the maintainer.
