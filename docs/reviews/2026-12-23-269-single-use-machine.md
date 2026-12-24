<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Test cell: commands run only on a marked single-use machine

Class S. The machine check of
[#269](https://github.com/ironafs/ironafs/issues/269), section 3 of the
[test cell specification](../specs/test-cell.md), and its measurements on
real machines ([#353](https://github.com/ironafs/ironafs/issues/353)).
Pull request: [#472](https://github.com/ironafs/ironafs/pull/472).

- Merge base of the reviews: `40cc7203a4cd2e272ee785aab847cd1d0535f875`.
- Pins of the candidate: see "Whole-change read".

`claude-code:claude-opus-5-6` wrote the code, the tests, the specification's
changes, the evidence text and this record. The verdict lines of the
consistency pass are `codex:gpt-6.2-sol`'s, a few in
`gemini:gemini-4-neon-high`'s wording. The specification's own authors are
in [its record](2026-12-22-269-test-cell-design.md). GPT, Gemini and GLM
wrote none of the code.

## What changes

- Every cell command first makes the checks of §3: Linux, the mark and its
  boot id, no container, no engine variable, the lock on the mark, the
  engine, the builder's boot id. Before this change `cell pin` ran on any
  machine with Docker.
- An engine can be started only with a value that the machine check alone
  can make.
- Check 6 accepts one reply: a version, a space, `"Engine"` in quotes, and at
  most a newline. The code had expected a platform name; the first
  measurement refuted that, because Ubuntu's Docker leaves it empty.
- The specification's machine facts Q1 to Q7 are measured, on Ubuntu 24.04
  x86_64 with Ubuntu's own packages, and
  [recorded](evidence/269/README.md#machine-facts-of-the-test-cell).

## Cases of the specification

The ids are those of §10. The tests are in `crates/xtask/src/cell/tests.rs`
unless the row says otherwise; `crates/xtask/tests/refusal-cases.txt` is the
mapping that the `xtask` tests check. For R1 to R11 and the refused run of R14 they
show that no engine was started.

| Case | Test |
|---|---|
| R1 | `dispatch_pin_refuses_a_machine_without_a_mark` |
| R2 | `dispatch_pin_refuses_a_mark_from_an_earlier_boot` |
| R3 | `dispatch_pin_refuses_a_mark_or_boot_id_that_is_no_uuid`, `..._it_cannot_open`, `..._it_cannot_read` (Unix); `boot_id_is_read_only_as_the_kernel_writes_it` and the boot id's property tests in `machine/tests.rs` |
| R4 | `dispatch_pin_refuses_a_mark_not_owned_by_root` |
| R5 | `dispatch_pin_refuses_a_mark_its_group_or_others_may_write` |
| R6 | `dispatch_pin_refuses_a_mark_that_is_a_link` |
| R7 | `dispatch_pin_refuses_a_mark_that_is_not_a_regular_file` |
| R8 | `dispatch_pin_refuses_each_container_file_on_its_own` |
| R9 | `dispatch_pin_refuses_a_build_for_macos` |
| R10 | `dispatch_pin_refuses_a_build_for_windows` |
| R11 | `dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine`, `dispatch_pin_refuses_each_variable_of_its_own_environment_even_set_to_nothing` |
| R12 | `pin_command_refuses_every_reply_but_the_specified_one_before_any_other_step`, `pin_command_refused_server_keeps_a_failed_removal_beside_it`, `a_refused_engine_shows_the_expected_answer_and_where_its_own_begins_and_ends` |
| R13 | `pin_command_builder_with_another_boot_id_is_removed_before_any_fetch`, `pin_command_second_builder_with_another_boot_id_is_removed_before_any_fetch_in_it`, `pin_command_builder_with_another_boot_id_that_cannot_be_removed_is_kept_on_record` |
| R14 | `dispatch_pin_second_run_is_refused_at_once_and_the_first_finishes` |

Each guard was switched off on its own in a copy of the final code, and the
`cell::` tests were run (EXECUTED, 2026-12-23, macOS). All of them pass with
every guard in place. R1's guard is what tells a missing mark from another
refusal; the others were made to let the machine or the engine through.

| Guard off | Tests that fail (under `cell::`) |
|---|---|
| R1 | `tests::dispatch_pin_refuses_a_machine_without_a_mark` |
| R2 | `tests::dispatch_pin_refuses_a_mark_from_an_earlier_boot` |
| R3 | `tests::dispatch_pin_refuses_a_mark_or_boot_id_that_is_no_uuid` |
| R4 | `machine::tests::check_judges_the_opened_mark_not_only_its_path`, `machine::tests::check_refuses_by_the_specification_s_order_when_every_check_would_fail`, `tests::dispatch_pin_refuses_a_mark_not_owned_by_root` |
| R5 | `machine::tests::check_judges_the_opened_mark_not_only_its_path`, `tests::dispatch_pin_refuses_a_mark_its_group_or_others_may_write` |
| R6, R7 | `machine::tests::check_judges_the_opened_mark_not_only_its_path`, `tests::dispatch_pin_refuses_a_mark_that_is_a_link`, `tests::dispatch_pin_refuses_a_mark_that_is_not_a_regular_file` |
| R8 | `machine::tests::check_refuses_by_the_specification_s_order_when_every_check_would_fail`, `tests::dispatch_pin_refuses_each_container_file_on_its_own` |
| R9, R10 | `machine::tests::check_refuses_by_the_specification_s_order_when_every_check_would_fail`, `machine::tests::this_build_is_refused_before_it_looks_at_the_machine`, `tests::dispatch_pin_refuses_a_build_for_macos`, `tests::dispatch_pin_refuses_a_build_for_windows` |
| R11 | `machine::tests::check_refuses_by_the_specification_s_order_when_every_check_would_fail`, `tests::dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine`, `tests::dispatch_pin_refuses_each_variable_of_its_own_environment_even_set_to_nothing` |
| R12 | `machine::tests::version_before_any_other_name_is_refused_with_that_name`, `tests::pin_command_refused_server_keeps_a_failed_removal_beside_it`, `tests::pin_command_refuses_every_reply_but_the_specified_one_before_any_other_step` |
| R13 | `install::tests::install_builder_with_another_boot_id_fetches_nothing_and_only_the_builder_is_removed`, `tests::pin_command_builder_with_another_boot_id_is_removed_before_any_fetch`, `tests::pin_command_builder_with_another_boot_id_that_cannot_be_removed_is_kept_on_record`, `tests::pin_command_second_builder_with_another_boot_id_is_removed_before_any_fetch_in_it` |
| R14 | `machine::tests::check_refuses_by_the_specification_s_order_when_every_check_would_fail`, `tests::dispatch_pin_second_run_is_refused_at_once_and_the_first_finishes` |

**Not covered:** no refusal by `cell pin` was tried on a real machine.
`cell smoke` and its cases are the next change.

## Evidence

- EXECUTED, 2026-12-23, by the controller, on macOS: on the final code, 1334 of
  1334 `xtask` tests, and clippy on `xtask` without warnings for Linux,
  Windows and macOS. On the tree below, joined with `main`: `cargo xtask
  check` passes, with 2498 tests passed and one skipped; `gitleaks` finds
  nothing in the change.
- EXECUTED, 2026-12-23, on single-use virtual machines: the
  [first measurement](evidence/269/README.md#machine-facts-of-the-test-cell)
  answered Q1, Q2, Q3 and Q5, and refuted the old check 6 (Q4). The
  [second](evidence/269/README.md#second-measurement), with the program at
  `c56ab950` (this change's code, before fix rounds 4 to 13, joined with the next
  change's), answered Q1, Q2, Q3, Q6 and Q7. In it `cell pin` passed on a
  marked machine: its output had the committed pins' SHA-256, and the lists
  of containers, networks and images were the same before and after.
- Fix rounds 4 to 13 came after that measurement. In the program they change
  how a boot id's digits are decoded, move the test of the six engine
  variables into a function that a test can call too, and change the text of
  one message and comments. The code after them has not run on a real machine.
- Reproduction of the check 6 defect, when that check was changed: with the
  old check and the new tests, 11 of the then 38 tests of `cell::tests` failed, among them the one that lists
  the refused replies.
- CI: the hosted checks run on the pull request; its merge waits for them.

**For later:** a step's exit seen just after its deadline is accepted, at
most one 10 ms poll late. That code is on `main` already and needs its own
change.

## Reviews

B, M and m are blockers, majors and minors. Every seat read a pinned clone,
the frozen branch or inlined text, and changed nothing. The GPT seats ran
through the codex CLI, the Gemini seats through the Antigravity CLI. Quota
headroom was not reported. Every GPT and Gemini verdict is uncalibrated on
IronAFS. The security seat is Gemini's.

| Part | Round | Read | Seat | Verdict (B/M/m) |
|---|---|---|---|---|
| Machine check | 1 | `40cc7203..feaf24f4` | `glm:glm-5.3`, high | FAIL 0/1/1 |
| | 1 | same | `gemini:gemini-4-neon-high` | PASS 0/0/5 |
| | Refutation | GLM's major | `codex:gpt-6.3-astra`, xhigh | Closed for this change |
| | 2, fix round 1 | `feaf24f4..f5ca9e59` | both first seats | PASS 0/0/0, twice |
| Check 6, specification | 1 | `f5ca9e59..eb43f3f9` | `codex:gpt-6.2-sol`, xhigh | FAIL 1/8/0 |
| | 1 | same | `gemini:gemini-4-neon-high` | FAIL 0/6/2 |
| | 2, fix round 1 | `eb43f3f9..90a73f0d` | `codex:gpt-6.2-sol`, xhigh | FAIL 1/2/0 |
| | 2, fix round 1 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | 3, fix round 2 | `90a73f0d..e3ab0759` | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 3, fix round 2 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| Check 6, code | 1 | `e3ab0759..2e839cfa` | `codex:gpt-6.2-sol`, xhigh, fresh session | FAIL 2/4/0 |
| | 1 | same | `gemini:gemini-4-neon-high` | FAIL 0/2/2 |
| | Ruling | three findings the controller disputed | `gemini:gemini-4-neon-high`, separate session | None is a defect of this change |
| | 2, fix round 1 | `2e839cfa..5f3181e5` | `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/0 |
| | 2, fix round 1 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | 3, fix round 2 | `5f3181e5..e0e29dd8`, read at the join with the next change | `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/0 |
| | 3, fix round 2 | same | `gemini:gemini-4-neon-high` | FAIL 0/1/0 |
| | 4, fix round 3 | `e0e29dd8..e3b73d76`, read at the join | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 4, fix round 3 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| Results of the second measurement | 1 | the text on `e3b73d76`, not yet committed | `codex:gpt-6.2-sol`, xhigh | FAIL 0/5/2 |
| | 1 | same | `gemini:gemini-4-neon-high` | FAIL 0/3/2 |
| | 2, fix round 1 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/1/3 |
| | 2, fix round 1 | same | `gemini:gemini-4-neon-high` | PASS 0/0/2 |
| | 3, fix round 2 | the fixes, committed unchanged as `b6a37eec` | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 3, fix round 2 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| Reuse findings | 5, fix round 4 | the fixes on the final results text, committed with round 5 as `3b29029a` | `codex:gpt-6.2-sol`, xhigh | FAIL 0/0/2 |
| | 5, fix round 4 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| | 6, fix round 5 | the fixes | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 6, fix round 5 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| Whole-change findings | 7, fix round 6 | the fixes, committed with rounds 4 to 13 as `3b29029a` | `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/0 |
| | 7, fix round 6 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | Ruling | the mark replaced between its examination and its opening | `glm:glm-5.3`, high | Not a defect: only root can do it |
| | 8, fix round 7 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/1/0 |
| | 8, fix round 7 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| | 9, fix round 8 | the fixes | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 9, fix round 8 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| | Audit, rule by rule | the whole change after round 8 | `codex:gpt-6.2-sol`, xhigh, fresh session | 0/14/0 |
| | Rulings | five of its points and of the fourth whole-change read | `gemini:gemini-4-neon-high`, separate sessions | None is a defect of this change |
| | 10, fix round 9 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/7/0 |
| | 10, fix round 9 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | 11, fix round 10 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/0 |
| | 11, fix round 10 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | 12, fix round 11 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/2/0 |
| | 12, fix round 11 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |
| | 13, fix round 12 | the fixes | `codex:gpt-6.2-sol`, xhigh | FAIL 0/1/0 |
| | 13, fix round 12 | same | `gemini:gemini-4-neon-high` | PASS 0/0/1 |
| | Judgement | five points of round 12 that one seat alone raised | `glm:glm-5.3`, high | None is a defect of this change |
| | 14, fix round 13 | the fix | `codex:gpt-6.2-sol`, xhigh | PASS 0/0/0 |
| | 14, fix round 13 | same | `gemini:gemini-4-neon-high` | PASS 0/0/0 |

A `glm:glm-5.3` judgement on the refusal message, at max effort, stopped at
its turn limit without a verdict. It is void and was not resumed: Gemini's
confirmed finding needed a change of the same line.

### Findings: the machine check

Origin is pre-existing unless the row says otherwise, here and below.

| Finding | Severity | Kind | Disposition |
|---|---|---|---|
| `cell pin`'s run id is a process number, not 128 random bits | Major (GLM) | Contract | Closed: §6 gives that rule to `cell smoke` and says that `cell pin` still removes by name (#333). The refutation seat agreed, provided that `cell smoke` draws its own random id |
| Nothing made a command go through the machine check | Minor (both) | Contract | Fixed: the engine's constructor asks for `Entering`, which only `machine.rs` makes |
| A comment claimed an order of drops that nothing enforced | Minor | Correctness | Fixed: deleted |
| `check` took the variables' values and used only whether they are set | Minor | Other | Fixed: `is_set` |
| Tests changed one check at a time, did not show the order, and could not tell the lock on the mark from one on the boot id file | Minor | Contract | Fixed: tests |
| The mark is opened without `O_NOFOLLOW`; the boot id file is not looked at first | Minor | Other | Closed: only root could swap them, and §2 trusts root |
| The read of an id might pass its limit | Minor | Correctness | Refuted: `read_capped` takes at most the limit plus one byte |

### Findings: check 6, specification

| Finding | Severity | Kind | Origin | Disposition |
|---|---|---|---|---|
| The entries showed a directory and two account names of the measured machine | Blocker | Other | Pre-existing | Fixed before any push: placeholders, new digest |
| The call and the accepted reply were not written out | Major (both) | Contract | Pre-existing | Fixed: §3, check 6 |
| A component's name was called proof of Docker | Major, minor | Contract | Pre-existing | Fixed: §3, and "What it cannot prove" |
| The combined call was treated as measured for Podman | Major | Contract | Pre-existing | Fixed: Q6 |
| §8 and the labels paragraph left out what was not measured | Major (both) | Consistency between parts | Pre-existing | Fixed: §3, §8, evidence README |
| The README gave the code's old expectation as the specification's | Major (both) | Correctness | Pre-existing | Fixed |
| Q1 and Q5 claimed more than one restart and one local reading show | Major (both) | Contract | Pre-existing | Fixed: narrowed |
| Q6 asked for a certain output of Podman, not for a refusal | Major | Contract | Pre-existing | Fixed |
| §6 relied on the engine's answer about a removed object | Major | Contract | Pre-existing | Fixed: Q7, since measured |
| The README said where the script stopped, wrongly | Major | Correctness | Pre-existing | Fixed |
| A name that ends in a newline could pass for `Engine` | Blocker | Contract | Fix round 1 | Fixed: the name is asked for as JSON |
| "Printable characters" left the bytes open | Major, minor | Contract | Fix round 1 | Fixed: byte ranges; R12 points to check 6 |
| The README said that nothing had been removed before the stop | Major | Correctness | Fix round 1 | Fixed |

### Findings: check 6, code

| Finding | Severity | Kind | Origin | Disposition |
|---|---|---|---|---|
| A step's exit seen just after its deadline is accepted | Blocker | Correctness | Pre-existing, on `main` | Not a defect of this change (ruling). See "For later" |
| After a refusal the file `latest` names a removed directory | Blocker | Correctness | Pre-existing, on `main` | Not a defect of this change (ruling): the contract asks only that the run directory is gone. The next change writes the file after the checks |
| The output limit is not in §3 | Major | Contract | Pre-existing | Refuted (ruling): passing the limit is a failed call, which check 6 refuses |
| Accepted replies were tested only with dotted digits and a newline | Major (both) | Contract | Pre-existing | Fixed: tests |
| Five refused replies had no test | Major, minor | Contract | Pre-existing | Fixed: tests |
| The message and comments called any refused text a name | Major (both) | Correctness | Pre-existing | Fixed in rounds 1 and 2: the expected answer first, the actual one escaped |
| The error comment left out a missing space | Major | Correctness | Fix round 1 | Fixed |
| The refusal message claims more than the check knows, and no test pins its wording | Major (both) | Correctness, contract | Fix round 2 | Fixed in round 3: it says what was expected after the version and what was got; a test holds the whole text |
| An answer with an unquoted `Engine` shows the expected and the actual text alike | Major | Correctness | Fix round 2 | Fixed in round 3: both texts are quoted the same way |

### Findings: results of the second measurement

| Finding | Severity | Kind | Origin | Disposition |
|---|---|---|---|---|
| Text and comments gave results wider than the measured packages, or still called measured facts unmeasured | Major (both) | Correctness | Pre-existing | Fixed: T6 and T7 kept apart, engine versions named |
| The README took a detail of the first measurement for the second | Major | Correctness | Pre-existing | Fixed |
| The step of Q7 was said to remove by id, which the entries do not show | Major | Correctness | Pre-existing | Refuted from the measuring script; the README says that the entries leave the command out |
| A network label's command was said to differ from the raw output | Major | Correctness | Pre-existing | Refuted by comparison; both seats agreed |
| "Each call" gave the removals the lookups' exit status | Major | Correctness | Fix round 1 | Fixed: "each lookup" |
| Smaller gaps in what was compared, left out or repeated | Minor (both) | Correctness | Pre-existing, fix round 1 | Fixed |

### Findings: reuse

The verdict writer of the consistency pass raised 18 on the finished code.

| Finding | Kind | Disposition |
|---|---|---|
| `BootId::parse` decoded hexadecimal digits itself (two definitions) | Consistency between parts | Fixed: it calls `hex_bytes` |
| Tests repeated a call, a list, a panic, a directory listing, a set-up or a sabotage (eleven definitions) | Consistency between parts | Fixed: one shared item for each |
| `clean_pin` left scripted answers unused | Correctness | Fixed: the shared script takes the boot id |
| The fake machine could give two rewritten files one identity | Correctness | Fixed: a counter |
| The lock probe read any error as "not locked" | Correctness | Fixed: another error fails the test |
| The unreadable-file fake refused more paths than its comment says | Correctness | Fixed |
| After a refusal by check 7, `cell pin` removes a base image it pulled, which check 7's text excluded | Contract | The behaviour is #333, open and outside this change. Check 7 now says so |

Two more came from fix round 4, both minor, on test code: a boot id reply was
built in two places, and three tests repeated the call in `checked`. Fixed in
round 5.

### Findings: the whole-change reads, the audit and their verifications

Each row is a major unless it says otherwise. Those from fix round 6 on are
about tests and wording; the only change to the program is the text of one
message.

| Finding | Raised by | Kind | Origin | Disposition |
|---|---|---|---|---|
| R13 asks for the refusal before any fetch, but `cell pin` checks its second builder after fetching in the first | Read 1 | Contract | Pre-existing | Fixed in round 6: §3 and R13 say "in it"; a test has the second builder refused |
| That test did not see which builder was asked | Read 2, GPT | Contract | Fix round 6 | Fixed in round 7: it holds both calls |
| The lock follows the file, so a mark replaced during a run lets a second run in | Read 1 | Contract | Pre-existing | Fixed in round 6: §3 asks root not to replace the mark during the boot |
| No test tied the command to the real look at the engine variables | Read 1 | Contract | Pre-existing | Fixed in round 6: a child process runs it with each variable set to nothing |
| Two comments claimed more than was measured, or a pull that is not always made | Read 1, GPT | Correctness | Pre-existing, fix round 6 | Fixed in rounds 6 and 7 |
| The mark could become a link or a FIFO between its examination and its opening | Read 2 | Correctness | Pre-existing | Closed (ruling): only root can do that, and §2 trusts root |
| "What this proves" said more than the mark and equal boot ids show | Read 2, read 3, GPT, audit | Contract | Pre-existing, fix round 7 | Fixed in rounds 7 to 9: what the mark says, and that locality holds only if no other machine has the id |
| The specification did not say that the ids are in lowercase, and no command-level test had an uppercase one | Read 2, read 3 | Contract | Pre-existing | Fixed in rounds 7 and 8 |
| R1 to R14 had no mapping to tests, and §10 did not say that `cell pin` alone has them today | Read 3 | Contract | Pre-existing | Fixed in round 8 |
| The two new readers had no property tests | Read 4, audit | Contract | Pre-existing | Fixed in round 9 |
| The two new readers have no fuzz target | Read 4, audit | Contract | Pre-existing | Closed (ruling): the registry classes `xtask` as tooling |
| No test of the version answer's size limit; tables that stop at the first bad row; a helper that hides a failed child's output; the words "single-use" in module texts | Audit | Contract | Pre-existing | Closed (rulings) |
| A mark or boot id that cannot be opened or read was not tried through the command | Audit | Contract | Pre-existing | Fixed in rounds 9 and 10 |
| Repeated test bodies and names, a test named for more than it shows, an unchecked index | Audit | Consistency between parts | Pre-existing | Fixed in round 9 |
| The specification's opening denied that input is read; the form and limits of checks 2, 6 and 7, and what a failed removal does, were not written out; two comments and the fuzz registry's reason were inexact | Audit | Contract | Pre-existing | Fixed in rounds 9 and 10 |
| This record lacked the measured revision, each guard's red and green result, and the reuse verdicts | Audit | Contract | Pre-existing | Fixed: here |
| §3 gave the 16 MiB limit to every engine call; the package index may have up to 256 MiB | Read 5, GPT | Correctness | Fix round 9 | Fixed in round 10 |
| R13 and check 7 left out that the run directory stays when an object cannot be removed | GPT | Contract | Pre-existing | Fixed in rounds 10 to 12: what the clean-up tries, that only `cell pin` keeps the directory, and that each failure is reported |
| No test had the clean-up fail after a refusal by check 7 | Read 6 | Contract | Pre-existing | Fixed in round 11: a planted defect that loses the failure there turns only that test red |
| The message for another boot id said that the engine runs its containers elsewhere, which the check does not show | Read 6 | Correctness | Pre-existing | Fixed in round 11 |
| A comment called 64 bytes the most that is read; one more is, to see that a file is too long | GPT, read 6 (minor) | Correctness | Fix round 10 | Fixed in round 11 |
| A closure that asserts hid which of its two calls failed | GPT | Consistency between parts | Fix round 11 | Fixed in round 12 |
| The mapping left out a second test of R12 | Read 7 (minor) | Contract | Pre-existing | Fixed in round 12 |
| The new test's expected value came from the program's own `and_teardown` | GPT | Contract | Fix round 12 | Fixed in round 13: a planted defect in `and_teardown` passed all 397 `cell::` tests before, and turns only that test red now |
| The refusal for a container's file says "so this is a container" | Read 8 | Correctness | Pre-existing | Closed (judgement): check 3 defines the test as those two files, and the message names the file |
| Check 7 speaks of one builder, and R13 no longer says "every builder" | Gemini (minor) | Contract | Fix round 12 | Closed (judgement): R13 points to R25, by which every object made so far is removed |
| A new property could generate the accepted name; one was named for more than it tests; one test removed the file it was to find unopenable; a statement risked a lint; a comment was inexact | GPT, Gemini (minor) | Correctness | Fix round 9 | Fixed in round 10 |

### Convergence note

| Part | Seat | Round 1 | Round 2 | Round 3 | Round 4 |
|---|---|---|---|---|---|
| Check 6, specification | GPT | 1/8/0 | 1/2/0 | 0/0/0 | — |
| | Gemini | 0/6/2 | 0/0/1 | 0/0/0 | — |
| Check 6, code | GPT | 2/4/0 | 0/2/0 | 0/2/0 | 0/0/0 |
| | Gemini | 0/2/2 | 0/0/1 | 0/1/0 | 0/0/0 |
| Results text | GPT | 0/5/2 | 0/1/3 | 0/0/0 | — |
| | Gemini | 0/3/2 | 0/0/2 | 0/0/0 | — |
| Reuse findings | GPT | 0/0/2 | 0/0/0 | — | — |
| | Gemini | 0/0/0 | 0/0/0 | — | — |

From round 2 on, the findings on check 6's code were all about the wording of
one message; nobody disputed what the check accepts. The reuse findings came
from the consistency pass, which was made after the reviews instead of before
them.

**Fix round 3, on the refusal message.** The controller asked on 2026-12-23
for one more round and recommended it: the open findings had fallen from two
blockers and six majors to one line of text. The owner allowed it on
2026-12-23: "third fix round approved for the refusal message".

**Fix round 4, on the reuse findings.** The controller asked on 2026-12-23
for one more round, limited to those findings and with no change to what the
check accepts, and recommended it. The owner allowed it on 2026-12-23: "one
more fix round for the reuse findings".

**Fix round 5, on the two findings of round 4.** The controller asked on
2026-12-23 for one more round for these two and recommended it: 18 findings
had fallen to two minor ones in test code. The owner allowed it on
2026-12-23: "fifth fix round approved for the two test repeats".

**Fix round 6, on the first whole-change read.** The controller asked on
2026-12-23 for one more round for its four findings and recommended it. The
owner allowed it on 2026-12-23: "sixth fix round approved for the four
findings".

**Fix rounds 7 and 8.** The controller asked on 2026-12-23 for one more round
for five named items, wording and tests only, and recommended it. The owner
allowed it on 2026-12-23: "seventh fix round approved for the five items,
plus one more if needed, wording and tests only". Round 8 was the one more.

**Fix rounds 9 and 10.** After round 8 the controller had the whole change
audited rule by rule, so that what was left would be found at once, and
asked on 2026-12-23 for one more round for the twelve points that held, and
recommended it. The owner allowed it on 2026-12-23: "ninth fix round
approved for the twelve points, plus one more if needed, wording and tests
only". Round 10 was the one more.

**Fix rounds 11 and 12.** The controller asked on 2026-12-23 for one more
round for five named points, among them the text of one message. It said that
the majors of the whole-change reads no longer fell, recommended the round
because what was left was small, and set a limit: after it, a major that one
family alone raises goes to the judgement seat. The owner allowed it on
2026-12-23: "eleventh fix round approved for the five points, including the
message text, plus one more if needed, wording and tests only". Round 12 was
the one more.

**Fix round 13.** The controller asked on 2026-12-23 for one more round for
one test assertion, which its own round 12 had weakened, and for one more for
anything the judgement seat upholds, and recommended both. The owner allowed
it on 2026-12-23: "thirteenth fix round approved for the one test assertion,
plus one more for anything the judge upholds, wording and tests only". The
second was not needed.

The majors of the nine whole-change reads were 4, 4, 3, 1, 1, 2, 0, 1 and 0.
From the second read on they were about what texts claim and what tests show.

### Whole-change read

More than two fix rounds were completed, so `codex:gpt-6.2-sol`, xhigh, which
wrote none of the change, read all of it nine times, each time in a fresh
session that had seen no earlier round.

| Read | After fix round | Squash tree | Verdict (B/M/m) |
|---|---|---|---|
| 1 | 5 | `714a0d46` | FAIL 0/4/0 |
| 2 | 6 | `f72ed4df` | FAIL 0/4/0 |
| 3 | 7 | `33470bca` | FAIL 0/3/0 |
| 4 | 8 | `6edb9205` | FAIL 0/1/0 |
| 5 | 9 | `e3607d02` | FAIL 0/1/0 |
| 6 | 10 | `1f936f78` | FAIL 0/2/1 |
| 7 | 11 | `e24e3b06` | PASS 0/0/1 |
| 8 | 12 | `f8457dfe` | FAIL 0/1/0 |
| 9 | 13 | `e2f57bd3` | PASS 0/0/0 |

The last read covers the change:

- Target base: `beb4c8c8336806fc4691c1971c80df22893bf1e5`.
- Pull request head: `ff8020676627bb5ee7039e081ef8e568de46aa3c`. The seat read a
  scratch commit on the target base with the same tree, made before this
  commit.
- Squash tree: `e2f57bd3cdcd9f89110014e71685e1b073997d6b`.
- Read: the whole diff; in full `AGENTS.md`, `docs/coding-standards.md`, the
  specification, `refusal-cases.txt`, the evidence README and both records of
  the machine facts, `cell.rs`, `machine.rs` and its tests, `owned.rs`,
  `runtime.rs` and `state.rs`; in part the other files the change relies on.
- Not checked by the seat: the tests, which it did not run, and the digests of
  the complete records, which are private. The eight public digests match.

The commit after that head adds this record only. The code, the
specification and the evidence are the bytes that were read, so the read
still covers the change.

## Consistency pass

Commit: ff8020676627bb5ee7039e081ef8e568de46aa3c

- **Writer:** `codex:gpt-6.2-sol`, xhigh, codex CLI, read-only, in three
  sessions (production code, and the tests in two parts); one further
  session wrote the verdicts that fix rounds 4 to 13 changed and checked the
  carried ones. A verdict was carried only where the definition's bytes are
  the same.
- **Verifier:** `gemini:gemini-4-neon-high`, Antigravity CLI, no tools. It
  judged all 208 verdicts below, in five parts, each with the report's
  candidates and the diff of its files, and with the complete files except
  the largest; it named what it could not see. Four parts passed, with two
  imprecise reasons. The fifth failed on three labels and three reasons that
  described the fix rounds and not the change. Its wording was taken for all
  of these, one more reason of that kind was corrected, and it judged the two
  parts with corrected labels again: PASS, no finding.
- **Report:** `cargo xtask reuse-report` from the merge base, floor 40,
  cap 5: 208 added or changed definitions. No `[new]` has a candidate at 100
  or more. Candidates cut by the cap were not listed to either seat.
- **Manual comparisons by the writer:** UUID and hexadecimal decoders,
  environment presence, file metadata and locks, bounded readers, engine
  reply parsers, start-up and clean-up helpers, trait implementations,
  scratch-path and directory-listing helpers, and the changed callers.
- **Findings:** 18, then two, all in "Findings: reuse"; then 20 in fix rounds
  6 to 12, all on test code but one, on a comment. 17 were fixed, and the
  judgement of round 12 closed three: two on older lines that this change
  does not alter, and one on a list of three steps that two tests share. None
  is open.
- The pass was made after the review seats and not before them, a departure
  from the workflow's step 5: the need for it was seen late.

- [extends] crates/xtask/src/cell.rs:100 - Failure	enum	3023..7348 | Extends `cell::Failure` with `Machine(MachineError)` for refusals from the machine and engine checks.
- [extends] crates/xtask/src/cell.rs:223 impl(fmt,::,Display,for,Failure) fmt	fn	7951..14552 | Extends `Failure::fmt` to render `MachineError` through `EngineText`, the formatter already used for `Ca`, `Index`, and `Bind` errors.
- [new] crates/xtask/src/cell.rs:387 - is_set	fn	15295..15365 | Extracts the presence test from the former `cell::run` closure. Compared `check::in_path` and `cargo_env::cargo_home`, which resolve a program and a directory respectively.
- [reuses] crates/xtask/src/cell.rs:396 - check_with_environment	fn	15491..15615 | Calls `machine::check` with `is_set` and `check::in_path`, sharing the same process environment predicates between `run` and the subprocess test.
- [reuses] crates/xtask/src/cell.rs:407 - run	fn	15875..16188 | Supplies `check_with_environment` on `ThisMachine` to `dispatch`, with workspace loading and `EngineRun::new` deferred to their callbacks.
- [extends] crates/xtask/src/cell.rs:426 - dispatch	fn	16612..17263 | Extends `cell::dispatch` to obtain a checked `Machine` before loading the workspace and passing it to `pin_command`.
- [reuses] crates/xtask/src/cell.rs:455 - pin_command	fn	17818..18572 | Calls `machine::enter` in `pin_command` for run-directory setup and engine startup, then passes the guard’s boot ID to `pin::pin`.
- [reuses] crates/xtask/src/cell/archive.rs:934 - prepare_owned	fn	30689..31179 | `prepare_owned` changes only because `trusted_index` gained a `host` parameter. It forwards that parameter after starting the owned builder.
- [reuses] crates/xtask/src/cell/archive.rs:965 - prepare	fn	32088..32963 | `prepare` changes only because `trusted_index` gained a `host` parameter. It forwards that parameter after starting the recorded builder.
- [extends] crates/xtask/src/cell/archive.rs:1018 - trusted_index	fn	33864..35025 | Extends `trusted_index` to call `machine::check_builder` before it writes the builder’s package sources, covering both builder preparation paths.
- [extends] crates/xtask/src/cell/archive/tests.rs:37 - TRUST_STEPS	const	1409..1805 | Extends `TRUST_STEPS` with the builder boot-ID check before `write sources`. The archive and install tests use this fixture to assert step order.
- [reuses] crates/xtask/src/cell/archive/tests.rs:226 - trust_results	fn	8472..8608 | Calls `trust_results_on` with `BOOT` to supply the default fixture results.
- [extends] crates/xtask/src/cell/archive/tests.rs:231 - trust_results_on	fn	8679..10372 | Extends the former `trust_results` table with a boot ID parameter and emits one boot reply before `write sources`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:296 - script_trust	fn	11189..11320 | Calls `script_trust_on` with `BOOT` for callers that use the default builder boot ID.
- [reuses] crates/xtask/src/cell/archive/tests.rs:301 - script_trust_on	fn	11390..11572 | Passes `trust_results_on` to `script_results` to queue the requested boot reply and retain the release and index measurement responders.
- [reuses] crates/xtask/src/cell/archive/tests.rs:442 - prepare_then_teardown_from_disk	fn	15920..16367 | Changed only because `prepare` now takes a `BootId`. The prepare-and-teardown helper supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:582 - cold_pull_failing_before_the_reference_appears_is_torn_down	fn	20307..21605 | Changed only because `prepare` now takes a `BootId`. The failed-pull test supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:696 - ownership_not_written_means_nothing_is_pulled	fn	23883..24714 | Changed only because `prepare` now takes a `BootId`. The ownership-write failure test supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:723 - failed_base_removal_is_reported_after_the_rest_and_retried	fn	24716..26115 | Uses `FakeRun::script_failure` from `cell/runtime/tests.rs` for the failed base-image removal. The test still checks that the builder is removed, the image stays recorded, and a retry removes it.
- [reuses] crates/xtask/src/cell/archive/tests.rs:819 - prepare_with	fn	27804..28379 | Changed only because `prepare` now takes a `BootId`. The scripted preparation helper supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:846 - prepare_returns_the_verified_index	fn	28589..29476 | Changed only because `prepare` now takes a `BootId`. The verified-index test supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:1775 - prepare_index_without_the_pinned_ca_package_is_refused	fn	57707..58463 | Changed only because `prepare` now takes a `BootId`. The synthetic-index test supplies `boot()`.
- [reuses] crates/xtask/src/cell/archive/tests.rs:2521 - prepare_after_prior	fn	84727..85013 | Changed only because `prepare` now takes a `BootId`. The prior-state helper supplies `boot()`.
- [extends] crates/xtask/src/cell/archive/tests.rs:2639 - prepare_records_make_no_cleanup_call_after_publication_and_go_on	fn	88387..89812 | Combines the former pull and container publication tests into one table, sharing setup and teardown while preserving each fault position and its expected engine step.
- [reuses] crates/xtask/src/cell/install.rs:633 - install	fn	22363..25149 | `install` changes only because `archive::prepare_owned` gained a `host` parameter. It forwards the boot ID to that call.
- [reuses] crates/xtask/src/cell/install/tests.rs:307 - refused	fn	9287..10105 | Changed only because `install` now takes a `BootId`. The installed-row refusal helper supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:577 - install_commits_the_stopped_builder_after_every_check_and_reads_the_images_own_table	fn	18353..20135 | Changed only because `install` now takes a `BootId`. The commit and installed-table test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:636 - install_stops_at	fn	20316..20926 | Changed only because `install` now takes a `BootId`. The step-refusal helper supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:695 - install_builder_with_another_boot_id_fetches_nothing_and_only_the_builder_is_removed	fn	22092..22809 | Uses `script_cold_start`, `boot()`, and `OTHER_BOOT` to exercise the install-specific boot mismatch. Uses `stopped_after`, `owned`, and `absent` to verify the refusal point and builder-only cleanup.
- [extends] crates/xtask/src/cell/install/tests.rs:713 - install_cut_short_leaves_every_object_made_so_far_to_be_removed	fn	22811..24573 | Adds a `FakeRun::stall` case at the builder boot-ID query to the existing install deadline test. The case supplies `boot()` and expects only the builder to be removed.
- [reuses] crates/xtask/src/cell/install/tests.rs:757 - install_passes_values_as_arguments_not_script_text	fn	24575..25425 | Changed only because `install` now takes a `BootId`. The download-argument test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:785 - install_pin_not_in_the_signed_index_stops_before_download	fn	25427..26268 | Changed only because `install` now takes a `BootId`. The unindexed-pin test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:811 - install_runs_hash_check_before_dpkg	fn	26270..27333 | Changed only because `install` now takes a `BootId`. The hash-mismatch test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:840 - install_right_hash_wrong_size_stops_before_dpkg	fn	27335..28329 | Changed only because `install` now takes a `BootId`. The size-mismatch test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:871 - install_removes_the_trust_data_with_the_sources	fn	28331..30391 | Changed only because `install` now takes a `BootId`. The trust-data removal test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:929 - install_trust_data_left_behind_stops_before_dpkg	fn	30393..31139 | Changed only because `install` now takes a `BootId`. The test for trust data left after source removal supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:972 - install_listings_that_differ_only_in_a_bad_byte_return_no_image	fn	31895..32759 | Changed only because `install` now takes a `BootId`. The bad-byte listing test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:993 - install_unreadable_installed_listing_reports_its_step_and_line	fn	32761..33476 | Changed only because `install` now takes a `BootId`. The malformed installed-listing test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1016 - install_without_platform_pin_reports_missing_arch	fn	33478..34023 | Changed only because `install` now takes a `BootId`. The missing Arm64 platform-pin test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1098 - install_download_diagnostics_on_either_stream_are_refused_whatever_the_exit	fn	35639..36808 | Changed only because `install` now takes a `BootId`. Each download-diagnostic case supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1134 - install_download_is_capped_at_the_largest_signed_size	fn	36810..37761 | Changed only because `install` now takes a `BootId`. The signed-size download-cap test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1164 - install_stages_the_downloads_and_installs_exactly_the_measured_files	fn	37763..39087 | Changed only because `install` now takes a `BootId`. The staging and measured-file test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1211 - install_download_holding_a_link_is_refused_before_measuring	fn	39089..39794 | Changed only because `install` now takes a `BootId`. The download-link refusal test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1233 - install_trust_data_back_before_the_commit_stops_it	fn	39796..40499 | Changed only because `install` now takes a `BootId`. The pre-commit trust-data test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1253 - install_hidden_staged_file_is_measured_and_refused	fn	40501..41248 | Changed only because `install` now takes a `BootId`. The hidden staged-file test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1309 - install_source_present_after_removal_stops_before_dpkg	fn	42388..43038 | Changed only because `install` now takes a `BootId`. The source-removal refusal test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1327 - install_source_restored_by_a_package_stops_the_commit	fn	43040..43798 | Changed only because `install` now takes a `BootId`. The restored-source test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1359 - install_package_configuration_that_moves_or_weakens_apt_stops_the_commit	fn	44193..45249 | Changed only because `install` now takes a `BootId`. Each post-install APT configuration refusal case supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1383 - install_checks_the_configuration_again_before_the_last_source_check	fn	45251..45888 | Changed only because `install` now takes a `BootId`. The final configuration and source-check ordering test supplies `boot()`.
- [reuses] crates/xtask/src/cell/install/tests.rs:1400 - install_unreadable_configuration_after_the_install_names_that_step	fn	45890..46524 | Changed only because `install` now takes a `BootId`. The unreadable post-install configuration test supplies `boot()`.
- [new] crates/xtask/src/cell/machine.rs:26 - MARK	const	813..860 | Compared `state::LATEST` and `wipe::capture::SESSION_FILE`, which name files under task directories. `MARK` names the root-owned boot-ID file in the command’s filesystem, and the lock is taken on that open file.
- [new] crates/xtask/src/cell/machine.rs:31 - BOOT_ID	const	1040..1096 | Compared `RunId::random`, which opens a random source for each run. `BOOT_ID` names the file read on both the host and the builder to identify their boot.
- [new] crates/xtask/src/cell/machine.rs:34 - CONTAINER_FILES	const	1158..1231 | Compared `runtime::ENGINE_VARIABLES` and `state::NO_SUCH_IMAGE`. `CONTAINER_FILES` lists the filesystem markers that indicate the command is already inside a container.
- [new] crates/xtask/src/cell/machine.rs:38 - ID_LIMIT	const	1378..1405 | Compared `runtime::OUTPUT_LIMIT` for engine streams and `wipe::capture::MAX_RECORD` for wipe records. `ID_LIMIT` makes `read_id` refuse files over 64 bytes before attempting UUID parsing.
- [departure] crates/xtask/src/cell/machine.rs:45 - COMPONENT	const	1775..1812 | `COMPONENT` in `machine.rs` defines the accepted component for the parser and diagnostic. The matching `NAME` in `machine/tests.rs` stays independent so the property tests can catch a change to the production constant.
- [new] crates/xtask/src/cell/machine.rs:49 - MachineError	enum	1885..2877 | Compared `Failure::EngineNotFound`, `Failure::EngineVariables`, and `CaError`. `MachineError` carries machine eligibility, lock, server identity, and builder boot refusals.
- [departure] crates/xtask/src/cell/machine.rs:77 impl(fmt,::,Display,for,MachineError) fmt	fn	2920..5221 | `Digest`’s `Debug::fmt` in `cell/definition.rs` wraps existing display text. `MachineError::fmt` needs variant-specific diagnostics and describes a boot-ID mismatch as insufficient evidence that the builder runs locally.
- [departure] crates/xtask/src/cell/machine.rs:133 - BootId	struct	5290..5366 | `owned::RunId` identifies one run’s engine objects. `BootId` represents the UUID reported by a host or builder so the machine check can compare the two values.
- [reuses] crates/xtask/src/cell/machine.rs:137 impl(BootId) parse	fn	5453..5792 | Uses `definition::hex_bytes` to decode the compact ID after checking its group lengths, then interprets the 16 bytes in big-endian order.
- [new] crates/xtask/src/cell/machine.rs:149 - Facts	struct	5833..6156 | Compared `os::grammar::Facts` and the metadata checks in `trusted_parent`. The machine’s `Facts` carries file kind, owner, mode, and identity through the `Host` interface.
- [new] crates/xtask/src/cell/machine.rs:160 impl(Facts) of	fn	6175..6974 | Compared `trusted_parent` and `workflows::read_text`, which check metadata for their own inputs. `Facts::of` projects metadata from both a path and an open handle into the same comparable fields.
- [new] crates/xtask/src/cell/machine.rs:212 - ThisMachine	struct	7590..7637 | Compared `files::Disk` and `FakeHost`. `ThisMachine` provides the real build target and filesystem operations for the `Host` interface.
- [new] crates/xtask/src/cell/machine.rs:215 impl(Host,for,ThisMachine) system	fn	7671..7740 | Compared the simulator’s `golden::target` and `FakeHost::system`. `ThisMachine::system` supplies just the compiled OS to the machine check.
- [reuses] crates/xtask/src/cell/machine.rs:219 impl(Host,for,ThisMachine) look	fn	7746..7873 | Calls `Facts::of` in `ThisMachine::look` to convert metadata obtained without following the final symlink.
- [reuses] crates/xtask/src/cell/machine.rs:223 impl(Host,for,ThisMachine) open	fn	7879..8056 | Calls `Facts::of` in `ThisMachine::open` on metadata taken from the returned file handle.
- [new] crates/xtask/src/cell/machine.rs:232 - Machine	struct	8123..8426 | Compared `RunDir` and `owned::Owned`, which describe the run directory and tracked engine objects. `Machine` carries the verified host boot ID and locked mark before engine startup.
- [departure] crates/xtask/src/cell/machine.rs:243 - Guard	struct	8533..8985 | `Machine` proves the host checks passed. `Guard` also carries the server version and run directory, which become available only after `enter` starts the engine and checks its reply.
- [departure] crates/xtask/src/cell/machine.rs:260 - Entering	struct	9128..9176 | `Machine` proves the host passed its checks. `Entering` separately restricts `EngineRun::new` to the startup callback invoked by `enter` in production.
- [new] crates/xtask/src/cell/machine.rs:262 - refuse	fn	9178..9276 | Compared `Failure::io` and the direct failures in `runtime::check_engine`. `refuse` wraps a `MachineError` in the cell’s generic failure result.
- [reuses] crates/xtask/src/cell/machine.rs:275 - check	fn	9704..11053 | Calls `runtime::check_engine` in `machine::check` after the host and container-file checks and before locking the mark.
- [departure] crates/xtask/src/cell/machine.rs:319 - open_mark	fn	11321..12259 | `hooks::managed_hook_exists` checks a path and reads a hook header. `open_mark` must compare the path and handle identities and return the checked handle for reading and locking.
- [reuses] crates/xtask/src/cell/machine.rs:349 - read_id	fn	12321..12615 | Calls `runtime::read_capped` to bound reads from the already-open file and `BootId::parse` to interpret the bytes.
- [reuses] crates/xtask/src/cell/machine.rs:367 - enter	fn	13136..13992 | Calls `RunDir::create_new` for startup and uses `files::remove_dir` with `finish` to preserve both the startup or version-check failure and any removal failure.
- [reuses] crates/xtask/src/cell/machine.rs:402 - docker_version	fn	14347..15094 | Calls `runtime::checked_output` for the engine version step and `definition::is_word` to require a nonempty ASCII graphic version before comparing the component name.
- [reuses] crates/xtask/src/cell/machine.rs:435 - check_builder	fn	15327..15788 | Calls `runtime::checked_output` to read the builder’s reply and the same `BootId::parse` used by `read_id` before comparing against the host ID.
- [new] crates/xtask/src/cell/machine/tests.rs:27 - BOOT	const	847..927 | Compared `BOOT_ID` and `owned::tests::RUN`. `BOOT` supplies a newline-terminated UUID for the fake host and matching builder responses.
- [departure] crates/xtask/src/cell/machine/tests.rs:30 - OTHER_BOOT	const	952..1038 | The mismatch cases need a second valid UUID distinct from `BOOT` so the check reaches the boot-ID comparison.
- [reuses] crates/xtask/src/cell/machine/tests.rs:33 - boot	fn	1060..1147 | Calls `BootId::parse` on `BOOT` to supply the typed ID used by the archive, install, and pin tests.
- [reuses] crates/xtask/src/cell/machine/tests.rs:38 - machine	fn	1213..1315 | Calls `checked` on `FakeHost::marked` and unwraps the resulting `Machine` for tests that require a successful check.
- [new] crates/xtask/src/cell/machine/tests.rs:43 - ENTERING	const	1386..1446 | Compared the token construction in `machine::enter` and the `EngineRun::new` test callers. `ENTERING` supplies the token for tests that construct the runner directly.
- [departure] crates/xtask/src/cell/machine/tests.rs:47 - roots	fn	1534..1681 | `Facts::of` reads host metadata. `roots` supplies fixed synthetic root-owned (`0o644`) baseline `Facts` with a caller-selected inode value for `FakeHost::write` and for testing opened-mark replacement.
- [departure] crates/xtask/src/cell/machine/tests.rs:58 - FakeHost	struct	1780..2202 | `ThisMachine` uses filesystem metadata and permissions. `FakeHost` keeps synthetic facts and file identities so tests can make an existing file fail at open while its lookup still succeeds.
- [reuses] crates/xtask/src/cell/machine/tests.rs:72 impl(FakeHost) marked	fn	2291..2609 | Calls `FakeHost::ids` to populate both files with `BOOT` and starts with no injected open failure.
- [new] crates/xtask/src/cell/machine/tests.rs:85 impl(FakeHost) file	fn	2615..2706 | Compared `Fixture::file`, `Fixture::root_file`, and `scratch_with`. This helper maps a host path to a flat scratch filename for fake writes, opens, and lock probes.
- [reuses] crates/xtask/src/cell/machine/tests.rs:89 impl(FakeHost) write	fn	2712..3230 | Uses `FakeHost::file` for the backing path and `roots` for its simulated facts, passing a fresh inode value on every write.
- [reuses] crates/xtask/src/cell/machine/tests.rs:105 impl(FakeHost) ids	fn	3298..3434 | Calls `FakeHost::write` for `MARK` and `BOOT_ID`, letting the dispatch tests supply the two contents independently.
- [new] crates/xtask/src/cell/machine/tests.rs:110 impl(FakeHost) unmark	fn	3440..3521 | Compared `Fixture::file` and `FakeHost::plant`. `unmark` removes the mark's metadata entry so `FakeHost::look` reports it missing.
- [reuses] crates/xtask/src/cell/machine/tests.rs:114 impl(FakeHost) plant	fn	3527..3624 | Calls `FakeHost::write` with empty contents to plant a container marker in the refusal tests.
- [departure] crates/xtask/src/cell/machine/tests.rs:120 impl(FakeHost) mark_is	fn	3760..3953 | `mark_owner` and `mark_mode` edit path facts in place. `mark_is` also saves the opened facts so a path reported as a link can still lead to a valid file.
- [reuses] crates/xtask/src/cell/machine/tests.rs:128 impl(FakeHost) deny	fn	4074..4224 | Sets the denied path and calls `FakeHost::open` to obtain the I/O error used by the dispatch assertion.
- [departure] crates/xtask/src/cell/machine/tests.rs:136 impl(FakeHost) garble	fn	4346..4580 | `FakeHost::deny` injects an open failure. `garble` replaces the backing file with a directory so the Unix open succeeds and the read fails.
- [departure] crates/xtask/src/cell/machine/tests.rs:142 impl(FakeHost) mark_owner	fn	4586..4707 | `mark_owner` sets `Facts::owner` for the ownership refusal case. The similar `mark_mode` setter targets `Facts::mode` for the permission cases.
- [departure] crates/xtask/src/cell/machine/tests.rs:146 impl(FakeHost) mark_mode	fn	4713..4830 | `mark_mode` supplies the permission bits for the group- and other-writable cases. The similar `mark_owner` setter supplies the owner for the ownership check.
- [departure] crates/xtask/src/cell/machine/tests.rs:154 impl(FakeHost) is_locked	fn	4923..5210 | `machine::check` turns lock outcomes into command results. `FakeHost::is_locked` probes a named file independently and panics on unexpected errors so the test can verify which file holds the lock.
- [departure] crates/xtask/src/cell/machine/tests.rs:164 impl(Host,for,FakeHost) system	fn	5243..5303 | `ThisMachine::system` reports the build OS. `FakeHost::system` reads the fixture field so machine and dispatch tests can choose the reported OS.
- [departure] crates/xtask/src/cell/machine/tests.rs:168 impl(Host,for,FakeHost) look	fn	5309..5475 | `ThisMachine::look` reads path metadata from the filesystem. `FakeHost::look` reads the fixture map so tests can control metadata and path absence.
- [reuses] crates/xtask/src/cell/machine/tests.rs:173 impl(Host,for,FakeHost) open	fn	5481..5876 | Uses `FakeHost::look` for synthetic facts and `ThisMachine::open` for ordinary backing-file opens. The selected path returns `PermissionDenied` after its lookup succeeds.
- [reuses] crates/xtask/src/cell/machine/tests.rs:185 - checked	fn	5957..6074 | Calls `machine::check` with no variables set and an engine present, returning `Result<Machine, Failure>` to machine and dispatch tests.
- [reuses] crates/xtask/src/cell/machine/tests.rs:190 - boot_id_is_read_only_as_the_kernel_writes_it	fn	6076..7050 | Uses `BOOT` as the accepted input to `BootId::parse` with and without the trailing newline, alongside malformed inputs.
- [new] crates/xtask/src/cell/machine/tests.rs:216 - DIGITS	const	7104..7146 | Compared the inventory test’s `DIGITS` error message and `definition::hex_digit`. This test-owned byte table supplies the lowercase alphabet for both insertion and replacement.
- [new] crates/xtask/src/cell/machine/tests.rs:219 - any_id	fn	7223..7600 | Compared `any_digest` and the fixed `BOOT` fixture. `any_id` generates a number and its lowercase UUID text independently of the parser.
- [reuses] crates/xtask/src/cell/machine/tests.rs:233 - boot_id_of_any_number_is_read_with_or_without_a_newline	fn	7602..8023 | Uses `any_id` and `Property::check` to verify that parsing returns the generated number with and without a trailing newline.
- [reuses] crates/xtask/src/cell/machine/tests.rs:247 - boot_id_with_a_byte_lost_a_digit_added_or_a_wrong_byte_is_refused	fn	8025..9627 | Uses `any_id`, `DIGITS`, and `Property::require_label` to exercise deletion, digit insertion, invalid replacement, and uppercase replacement.
- [new] crates/xtask/src/cell/machine/tests.rs:248 boot_id_with_a_byte_lost_a_digit_added_or_a_wrong_byte_is_refused SPOILT	const	8110..8257 | Compared the labels used by `refuses_a_spoilt_line`. `SPOILT` names the four boot-ID edits for both coverage requirements and generated cases.
- [reuses] crates/xtask/src/cell/machine/tests.rs:270 boot_id_with_a_byte_lost_a_digit_added_or_a_wrong_byte_is_refused wrong	closure	8910..9156 | Uses `DIGITS` to exclude valid replacements at digit positions and excludes hyphens at separator positions.
- [departure] crates/xtask/src/cell/machine/tests.rs:294 - NAME	const	9739..9771 | `machine.rs` uses `COMPONENT` to decide which reply to accept. The property tests define `NAME` independently so a change to `COMPONENT` can fail them.
- [reuses] crates/xtask/src/cell/machine/tests.rs:297 - version	fn	9839..10015 | Uses `FakeRun::strict` and `ok` to feed one version reply directly to `docker_version` for the property tests.
- [departure] crates/xtask/src/cell/machine/tests.rs:304 - any_version	fn	10058..10293 | `Source::ascii_string` can produce empty strings, spaces, and control characters. `any_version` uses `Source::vec_of` and `u64_in` to generate nonempty versions containing only visible ASCII.
- [reuses] crates/xtask/src/cell/machine/tests.rs:313 - version_of_any_visible_ascii_is_read_with_or_without_a_newline	fn	10295..10659 | Uses `any_version`, `version`, and `NAME` from `machine/tests.rs` to verify that a visible-ASCII version is accepted with or without the final newline.
- [reuses] crates/xtask/src/cell/machine/tests.rs:325 - version_with_a_byte_outside_visible_ascii_is_refused	fn	10661..11531 | Uses `any_version`, `version`, and `NAME` from `machine/tests.rs` to check for `UnexpectedOutput` after inserting a control character or a non-ASCII character.
- [reuses] crates/xtask/src/cell/machine/tests.rs:349 - version_before_any_other_name_is_refused_with_that_name	fn	11533..12341 | Uses `any_version`, `version`, and `NAME` from `machine/tests.rs` to check the reported `NotDocker` name. It generates prefix and suffix variants and replaces any exact match with the empty name.
- [reuses] crates/xtask/src/cell/machine/tests.rs:370 - check_judges_the_opened_mark_not_only_its_path	fn	12343..13247 | Uses `FakeHost::marked`, `roots`, and `checked` to assert the exact refusals when the opened mark’s facts differ from the path facts.
- [reuses] crates/xtask/src/cell/machine/tests.rs:399 - check_file_that_cannot_be_examined_is_a_failure_not_an_absence	fn	13249..14186 | Uses `FakeHost::marked` and `checked` to verify that the `Blind` fixture produces an I/O failure naming `/.dockerenv`.
- [departure] crates/xtask/src/cell/machine/tests.rs:401 check_file_that_cannot_be_examined_is_a_failure_not_an_absence Blind	struct	13392..13415 | `Blind` wraps `FakeHost` to inject a `PermissionDenied` lookup for this test while delegating system reporting and file opens to the backing fixture.
- [reuses] crates/xtask/src/cell/machine/tests.rs:403 check_file_that_cannot_be_examined_is_a_failure_not_an_absence::impl(Host,for,Blind) system	fn	13450..13522 | Delegates `Blind`'s system reporting to `FakeHost::system`.
- [reuses] crates/xtask/src/cell/machine/tests.rs:406 check_file_that_cannot_be_examined_is_a_failure_not_an_absence::impl(Host,for,Blind) look	fn	13531..13751 | Uses `CONTAINER_FILES` to select the permission fault and delegates all other lookups to `FakeHost::look`.
- [reuses] crates/xtask/src/cell/machine/tests.rs:412 check_file_that_cannot_be_examined_is_a_failure_not_an_absence::impl(Host,for,Blind) open	fn	13760..13857 | `Blind::open` delegates to `FakeHost::open`, preserving the normal fake open behavior while `Blind::look` supplies the test fault.
- [reuses] crates/xtask/src/cell/machine/tests.rs:430 - check_refuses_by_the_specification_s_order_when_every_check_would_fail	fn	14249..15413 | Uses `FakeHost::marked`, `checked`, `mark_owner`, and `plant` to exercise refusal order with the mark already locked.
- [departure] crates/xtask/src/cell/machine/tests.rs:437 check_refuses_by_the_specification_s_order_when_every_check_would_fail refusal	closure	14588..14776 | `checked` fixes the environment predicate to false. This closure calls `check` with a switchable `DOCKER_HOST` predicate so the same locked host can exercise both variable refusal and lock contention.
- [reuses] crates/xtask/src/cell/machine/tests.rs:467 - this_build_is_refused_before_it_looks_at_the_machine	fn	15514..15931 | Passes `never_looked_for` to `check` alongside the variable-read trap and asserts the exact build refusal on macOS and Windows.
- [new] crates/xtask/src/cell/machine/tests.rs:468 this_build_is_refused_before_it_looks_at_the_machine is_set	closure	15619..15668 | Compared `check_engine_names_every_variable_set` and `never_read`. This predicate traps an environment lookup during the real-build check.
- [reuses] crates/xtask/src/cell/machine/tests.rs:481 - this_machine_tells_a_file_from_a_link_and_a_directory_and_knows_an_open_file	fn	15933..17361 | Uses `fixture::test_dir` and `ThisMachine::look` and `open` to exercise a regular file, a directory, a link, and a dangling link on disk.
- [reuses] crates/xtask/src/cell/machine/tests.rs:490 this_machine_tells_a_file_from_a_link_and_a_directory_and_knows_an_open_file look	closure	16407..16482 | Calls `ThisMachine::look` and unwraps its facts for each existing path examined by the test.
- [reuses] crates/xtask/src/cell/machine/tests.rs:515 - this_machine_takes_the_facts_from_the_open_file_not_from_its_path	fn	17598..18220 | Uses `fixture::test_dir`, `ThisMachine::open`, and `Facts::of` to compare descriptor and pathname metadata through `/dev/fd` on macOS.
- [reuses] crates/xtask/src/cell/pin.rs:376 - pin	fn	14853..16522 | `pin` changes only because `archive::prepare` gained a `host` parameter. It forwards the same boot ID for both architectures.
- [reuses] crates/xtask/src/cell/pin/tests.rs:64 - script_pin	fn	2425..2605 | Calls `script_pin_on` with `BOOT` to preserve the default replies for both builders.
- [extends] crates/xtask/src/cell/pin/tests.rs:74 - script_pin_on	fn	2671..3031 | Extends the former `script_pin` sequence with a boot ID argument, passing it to `script_trust_on` for both architectures and preserving each print response.
- [reuses] crates/xtask/src/cell/pin/tests.rs:92 - pin_once	fn	3186..3744 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the scripted closure.
- [reuses] crates/xtask/src/cell/pin/tests.rs:327 - pin_closure_holding_the_ca_package_is_refused_before_rendering	fn	11048..11699 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the CA-package refusal.
- [reuses] crates/xtask/src/cell/pin/tests.rs:602 - pin_resolves_an_architecture_independent_package_once_as_all	fn	19696..20856 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the shared-package test.
- [reuses] crates/xtask/src/cell/pin/tests.rs:638 - pin_package_at_the_package_limit_is_pinned	fn	20858..21583 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the package at the size limit.
- [reuses] crates/xtask/src/cell/pin/tests.rs:659 - pin_package_over_the_package_limit_is_refused_naming_its_size_and_the_limit	fn	21585..22301 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the oversized package.
- [reuses] crates/xtask/src/cell/pin/tests.rs:681 - pin_print_warning_on_stderr_with_a_zero_exit_is_refused	fn	22303..23083 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the successful exit with a warning.
- [reuses] crates/xtask/src/cell/pin/tests.rs:703 - pin_print_failure_is_a_failed_step	fn	23085..23728 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the failed print step.
- [reuses] crates/xtask/src/cell/pin/tests.rs:726 - pin_print_output_not_utf8_reports_its_line	fn	23730..24305 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the invalid UTF-8 case.
- [reuses] crates/xtask/src/cell/pin/tests.rs:768 - pin_checks_the_archive_signature_before_resolving	fn	25026..26037 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the archive signature refusal.
- [reuses] crates/xtask/src/cell/pin/tests.rs:798 - pin_teardown_removes_its_builders_and_only_the_base_it_pulled	fn	26039..27436 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the mixed held and pulled base teardown.
- [reuses] crates/xtask/src/cell/pin/tests.rs:1025 - pin_with_unpublished_record	fn	34021..35144 | Changed only because `pin` gained a `BootId` parameter. The `boot()` fixture supplies it for the unpublished state record.
- [extends] crates/xtask/src/cell/runtime.rs:169 impl(EngineRun) new	fn	5598..6192 | Extends `EngineRun::new` to require the `Entering` token supplied by `machine::enter` on the production path.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:81 impl(FakeRun) script_failure	fn	3133..3424 | Calls `FakeRun::script` and `failed` to queue an exit-1 reply, and returns the matching `Failure::Step`. `step_failure` in `cell/tests.rs` builds only a failure with no detail and scripts nothing. Archive, state and pin tests use it.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:129 impl(FakeRun) removals	fn	4808..5016 | Filters steps using `TEARDOWN_STEPS` and passes them to `args`, preserving the order of the recorded removals.
- [extends] crates/xtask/src/cell/runtime/tests.rs:180 - args	fn	6496..6658 | Extends the existing `args` helper to accept any `IntoIterator` yielding borrowed `&Step` items, including filtered iterators and the slices already passed by callers.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:186 - script_full_teardown	fn	6746..6945 | Calls `FakeRun::script_ok` to queue two container removals and two image removals for the pin and archive fixtures.
- [departure] crates/xtask/src/cell/runtime/tests.rs:344 - SPECIFIED_VARIABLES	const	11828..12029 | `runtime::ENGINE_VARIABLES` drives production refusal. `SPECIFIED_VARIABLES` gives the runtime test and both dispatch tests an independent expectation from check 4 of the specification.
- [new] crates/xtask/src/cell/runtime/tests.rs:354 - never_looked_for	fn	12095..12190 | Compared `never_started` and the former inline lookup traps in the runtime, dispatch, and build-refusal tests. This shared predicate fails if an engine lookup is attempted.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:359 - check_engine_names_every_variable_set	fn	12192..12387 | Passes `never_looked_for` to `check_engine` and uses `SPECIFIED_VARIABLES` to assert the complete ordered refusal.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:367 - engine_command_sets_empty_docker_config	fn	12389..13462 | Changed only because `EngineRun::new` gained an `Entering` parameter. The shared `ENTERING` fixture supplies it for the command setup test.
- [reuses] crates/xtask/src/cell/runtime/tests.rs:727 - engine_run_starts_no_step_once_its_time_is_over	fn	22837..23537 | Changed only because `EngineRun::new` gained an `Entering` parameter. The shared `ENTERING` fixture supplies it for the expired deadline test.
- [reuses] crates/xtask/src/cell/state/tests.rs:87 - teardown_other_failure_is_reported_and_rest_still_run	fn	2595..3420 | Uses `FakeRun::script_failure` from `cell/runtime/tests.rs` for the busy-container error. The test still checks that all four removals run, only the busy container stays recorded, and the keys are deleted.
- [extends] crates/xtask/src/cell/state/tests.rs:718 - two_containers	fn	22481..23075 | Extends `two_containers` to return the expected removal failure from `FakeRun::script_failure` alongside the directory, state, and runner. This replaces the separate `busy` constructor.
- [reuses] crates/xtask/src/cell/state/tests.rs:734 - teardown_rewrite_that_is_not_published_keeps_the_old_record_and_reports_it	fn	23077..24176 | Uses the failure returned by `two_containers` in `cell/state/tests.rs` and checks that it is reported alongside `planted_at` when the rewrite fails to publish.
- [reuses] crates/xtask/src/cell/state/tests.rs:768 - teardown_rewrite_attempts_no_cleanup_after_publication	fn	24178..24825 | Uses the failure returned by `two_containers` in `cell/state/tests.rs`. It still checks that the published record retains only the busy container and that no staged-file removal is attempted.
- [extends] crates/xtask/src/cell/tests.rs:108 - failures_with	fn	3315..4515 | Adds `Failure::Machine(MachineError::NotDocker(...))` to `failures_with` so the existing display tests check sanitization and truncation of server text.
- [new] crates/xtask/src/cell/tests.rs:453 - never_started	fn	13418..13523 | Compared the former `never_chosen` and `pin_with_failed_start`. `never_started` panics if dispatch reaches the start callback at all.
- [new] crates/xtask/src/cell/tests.rs:459 - never_read	fn	13615..13695 | Compared `workspace` and `never_started`. `never_read` panics if dispatch calls the workspace loader after a machine refusal.
- [new] crates/xtask/src/cell/tests.rs:464 - DOCKER	const	13761..13806 | Compared `runtime::tests::ok`, which wraps supplied bytes, and `archive::tests::present`, which supplies a base-platform reply. `DOCKER` supplies the accepted server-version bytes.
- [reuses] crates/xtask/src/cell/tests.rs:468 - clean_pin	fn	13949..14278 | Calls `script_pin_on` with the requested boot ID and print replies, then uses `script_full_teardown` to queue the cleanup replies.
- [reuses] crates/xtask/src/cell/tests.rs:483 - dispatch_pin_reads_the_pin_file_under_the_workspace_root	fn	14280..15450 | Uses `clean_pin` for the synthetic workspace’s successful run and `files::tests::entries` to assert that cleanup leaves only `latest`.
- [reuses] crates/xtask/src/cell/tests.rs:515 - dispatch_pin_reports_a_missing_pin_file_at_the_workspace_root	fn	15452..16239 | Changed only because `dispatch` now takes a checked-machine callback, a workspace loader, and a separate start callback. It supplies `machine`, the existing empty `workspace`, and `never_started`.
- [reuses] crates/xtask/src/cell/tests.rs:546 - dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine	fn	16241..17245 | Uses `SPECIFIED_VARIABLES`, `never_looked_for`, and `files::tests::entries` to check each variable’s refusal, lookup ordering, and directory contents.
- [departure] crates/xtask/src/cell/tests.rs:578 - dispatch_pin_refuses_each_variable_of_its_own_environment_even_set_to_nothing	fn	17357..18735 | `dispatch_pin_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine` injects predicates to verify lookup order. This test uses `SPECIFIED_VARIABLES` and `check_with_environment` in child processes to verify refusal for actual empty environment values.
- [new] crates/xtask/src/cell/tests.rs:579 dispatch_pin_refuses_each_variable_of_its_own_environment_even_set_to_nothing CHILD	const	17454..17500 | Compared the dump harness’s `ROLE`. `CHILD` identifies the re-entered test and carries the name of the variable whose value is empty.
- [reuses] crates/xtask/src/cell/tests.rs:621 - refused	fn	18927..19126 | Calls `refused_with` and wraps the caller’s expected `MachineError` in `Failure::Machine`.
- [reuses] crates/xtask/src/cell/tests.rs:630 - refused_with	fn	19188..19619 | Calls `crate::fixture::test_dir`, `FakeHost::marked`, `refusal`, and `files::tests::entries` to run a machine-refusal check on a modified host and verify the scratch directory is unchanged. `refused` delegates to it for `MachineError` cases.
- [reuses] crates/xtask/src/cell/tests.rs:645 - refusal	fn	19736..20059 | Calls `dispatch` with `checked`, `never_read`, and `never_started`, returning the full cell failure for fixture and lock assertions.
- [reuses] crates/xtask/src/cell/tests.rs:660 - dispatch_pin_refuses_a_mark_or_boot_id_it_cannot_open	fn	20061..20497 | Uses `refused_with`, `FakeHost::deny`, and `Failure::io` to assert the exact open failure for each file.
- [reuses] crates/xtask/src/cell/tests.rs:678 - dispatch_pin_refuses_a_mark_or_boot_id_it_cannot_read	fn	20563..20926 | Uses `refused_with`, `FakeHost::garble`, and `Failure::io` to assert the exact read failure for each file on Unix.
- [reuses] crates/xtask/src/cell/tests.rs:690 - dispatch_pin_refuses_a_machine_without_a_mark	fn	20928..21055 | Calls `refused` with `FakeHost::unmark` to check the missing-mark case.
- [reuses] crates/xtask/src/cell/tests.rs:695 - dispatch_pin_refuses_a_mark_from_an_earlier_boot	fn	21057..21237 | Calls `refused` with `FakeHost::ids`, giving the mark `OTHER_BOOT` and the host `BOOT`.
- [reuses] crates/xtask/src/cell/tests.rs:704 - dispatch_pin_refuses_a_mark_or_boot_id_that_is_no_uuid	fn	21239..22045 | Uses `refused` and `FakeHost::ids` to check non-UUID, empty, overlong, and uppercase mark and boot-ID values and verify that each refusal names the offending file.
- [reuses] crates/xtask/src/cell/tests.rs:729 - dispatch_pin_refuses_a_mark_not_owned_by_root	fn	22047..22222 | Calls `refused` with `FakeHost::mark_owner` to check refusal of a mark owned by UID 1000.
- [reuses] crates/xtask/src/cell/tests.rs:738 - dispatch_pin_refuses_a_mark_its_group_or_others_may_write	fn	22224..22508 | Calls `refused` with `FakeHost::mark_mode` to check group-write and other-write permissions.
- [reuses] crates/xtask/src/cell/tests.rs:749 - dispatch_pin_refuses_a_mark_that_is_a_link	fn	22510..22712 | Calls `refused` with `FakeHost::mark_is` to check refusal when the mark's path names a symbolic link.
- [reuses] crates/xtask/src/cell/tests.rs:759 - dispatch_pin_refuses_a_mark_that_is_not_a_regular_file	fn	22714..22950 | Calls `refused` with `FakeHost::mark_is` to check refusal when the mark's path names a directory or special file.
- [reuses] crates/xtask/src/cell/tests.rs:769 - dispatch_pin_refuses_each_container_file_on_its_own	fn	22952..23242 | Calls `refused` with `FakeHost::plant` to exercise each container marker in isolation.
- [reuses] crates/xtask/src/cell/tests.rs:780 - dispatch_pin_refuses_a_build_for_macos	fn	23244..23415 | Calls `refused` with a `FakeHost` reporting `macos` to check the dispatch refusal on every test platform.
- [reuses] crates/xtask/src/cell/tests.rs:789 - dispatch_pin_refuses_a_build_for_windows	fn	23417..23596 | Calls `refused` with a `FakeHost` reporting `windows` to check the dispatch refusal on every test platform.
- [reuses] crates/xtask/src/cell/tests.rs:798 - dispatch_pin_on_a_marked_machine_runs_to_its_end	fn	23598..24338 | Uses `checked` on the host configured with `OTHER_BOOT` and `clean_pin` for matching builder replies, then asserts the rendered pins.
- [reuses] crates/xtask/src/cell/tests.rs:825 - refused_in_use	fn	24461..24598 | Calls `refusal` in `cell/tests.rs` to assert `MachineError::InUse`. `#[track_caller]` identifies which of the two lock assertions failed.
- [reuses] crates/xtask/src/cell/tests.rs:833 - dispatch_pin_second_run_is_refused_at_once_and_the_first_finishes	fn	24725..25752 | Calls `refused_in_use` in `cell/tests.rs` during and after the first dispatch, and checks that the mark holds the lock, the boot-ID file is unlocked, and the first run finishes.
- [reuses] crates/xtask/src/cell/tests.rs:868 - pin_on_server	fn	26015..26739 | Calls `pin_after` with the strict runner and uses `FakeRun::step` to verify the arguments of the sole recorded version probe.
- [reuses] crates/xtask/src/cell/tests.rs:895 - pin_command_refuses_every_reply_but_the_specified_one_before_any_other_step	fn	26741..29686 | Uses `pin_on_server` to check each version refusal and `files::tests::entries` to require that only `latest` remains. Both assertions identify the failing reply.
- [reuses] crates/xtask/src/cell/tests.rs:897 pin_command_refuses_every_reply_but_the_specified_one_before_any_other_step named	closure	26869..26953 | Uses `MachineError::NotDocker` inside `Failure::Machine` to construct the expected error for replies with the wrong component name.
- [reuses] crates/xtask/src/cell/tests.rs:898 pin_command_refuses_every_reply_but_the_specified_one_before_any_other_step unread	closure	26958..27018 | Uses `Failure::UnexpectedOutput` to give malformed replies the same expected step and first-line location.
- [reuses] crates/xtask/src/cell/tests.rs:977 - pin_command_refused_server_keeps_a_failed_removal_beside_it	fn	29688..30226 | Passes `put_a_file_in_place_of` to `pin_on_server` and uses `Failure::io` and `and_teardown` to assert that the refusal carries the removal error.
- [reuses] crates/xtask/src/cell/tests.rs:989 - a_refused_engine_shows_the_expected_answer_and_where_its_own_begins_and_ends	fn	30228..30770 | Exercises the existing `Failure::Machine` display path with `MachineError::NotDocker`, checking how empty, unquoted, and escaped server answers are delimited.
- [reuses] crates/xtask/src/cell/tests.rs:1007 - enter_returns_the_checked_boot_id_the_engine_version_and_the_run_directory	fn	30772..31559 | Uses `machine`, `boot`, `DOCKER`, and `FakeRun::strict` to check the boot ID, parsed version, and run directory returned by `enter`.
- [reuses] crates/xtask/src/cell/tests.rs:1030 - pin_command_builder_with_another_boot_id_is_removed_before_any_fetch	fn	31561..33873 | Uses `first_run`, `pin_container`, and `boot_id_of` to verify the first builder’s boot query, with distinct teardown expectations for held and pulled base images.
- [reuses] crates/xtask/src/cell/tests.rs:1033 pin_command_builder_with_another_boot_id_is_removed_before_any_fetch no_id	closure	31728..31780 | Uses `MachineError::NotAnId` with the builder location for both the empty and malformed boot replies.
- [reuses] crates/xtask/src/cell/tests.rs:1097 - pin_with_failed_start	fn	34253..34436 | Calls `pin_after` with the `not_started` failure, preserving the startup error expected by both cleanup tests.
- [extends] crates/xtask/src/cell/tests.rs:1107 - pin_after	fn	34659..35264 | Generalizes the former `pin_with_failed_start` fixture to accept either startup result while retaining the workspace setup, directory capture, and sabotage order.
- [new] crates/xtask/src/cell/tests.rs:1132 - put_a_file_in_place_of	fn	35355..35483 | Compared the inline sabotage closures in the existing pin-start cleanup tests (specifically the replaced closure in `pin_command_engine_start_failure_keeps_a_failed_cleanup_beside_it`) and the inverse substitution in `write_staged_cleanup_failure_after_publish_is_still_reported`. This helper puts a file at the run-directory path for both `pin_command_engine_start_failure_keeps_a_failed_cleanup_beside_it` and `pin_command_refused_server_keeps_a_failed_removal_beside_it`.
- [reuses] crates/xtask/src/cell/tests.rs:1148 - pin_command_engine_start_failure_keeps_a_failed_cleanup_beside_it	fn	35815..36404 | Passes `put_a_file_in_place_of` to `pin_with_failed_start` and still asserts the startup error and the exact directory-removal failure together.
- [reuses] crates/xtask/src/cell/tests.rs:1182 impl(PinRun) new	fn	36871..37832 | Uses `first_run` for the fixture’s expected run ID and scripts the `DOCKER` version reply before the existing builder steps.
- [reuses] crates/xtask/src/cell/tests.rs:1211 impl(PinRun) other_boot_on_arm64	fn	37977..38365 | Calls `PinRun::new` with the arm64 pull and start steps, scripts the `OTHER_BOOT` reply for `"builder's boot id"`, and invokes the `teardown` callback to script cleanup and return its result.
- [reuses] crates/xtask/src/cell/tests.rs:1225 impl(PinRun) container	fn	38526..38613 | Calls `pin_container` with the stored run ID and requested architecture.
- [reuses] crates/xtask/src/cell/tests.rs:1233 impl(PinRun) pin	fn	38712..38982 | Changed only because `pin_command` now takes a checked `Machine` and an `Entering`-aware start callback. The `machine` fixture supplies the new argument.
- [reuses] crates/xtask/src/cell/tests.rs:1257 impl(PinRun) tore_down_both	fn	39525..39659 | Calls `PinRun::tried_to_remove_both` in `cell/tests.rs` and uses `PinRun::runs` to verify that only `latest` remains.
- [reuses] crates/xtask/src/cell/tests.rs:1265 impl(PinRun) tried_to_remove_both	fn	39816..40237 | Uses `FakeRun::removals`, `FakeRun::unused`, `rm`, `rmi`, `PinRun::container`, and `PinRun::base` for the ordered four-object removal and script-consumption assertions previously inline in `pin_command_records_make_no_cleanup_call_after_publication_and_pin`, so `PinRun::tore_down_both` and `pin_command_builder_with_another_boot_id_that_cannot_be_removed_is_kept_on_record` share them.
- [departure] crates/xtask/src/cell/tests.rs:1283 impl(PinRun) left_only	fn	40468..41383 | Constructs `Failure::AndTeardown` directly to keep the expectation independent of `Failure::and_teardown`. This lets the R13 test catch the planted defect that dropped the cleanup failure after a machine refusal.
- [departure] crates/xtask/src/cell/tests.rs:1322 - first_run	fn	41690..41760 | `RunDir::create_new` creates the directory and can retry on a collision. `first_run` independently predicts attempt zero for assertions using a fresh target.
- [departure] crates/xtask/src/cell/tests.rs:1327 - pin_container	fn	41837..41933 | `pin::pin` names the builder it starts. `pin_container` builds the independent expected name shared by the boot-query and teardown assertions.
- [departure] crates/xtask/src/cell/tests.rs:1332 - boot_id_of	fn	42003..42125 | `machine::check_builder` builds the command it executes. `boot_id_of` uses `os` to build an independent expectation so both pin tests can detect changes to that command.
- [reuses] crates/xtask/src/cell/tests.rs:1345 - pin_command_second_builder_with_another_boot_id_is_removed_before_any_fetch_in_it	fn	42296..43004 | Passes `script_full_teardown` to `PinRun::other_boot_on_arm64`, then uses `boot_id_of` and `PinRun::tore_down_both` to verify both boot queries and successful cleanup.
- [departure] crates/xtask/src/cell/tests.rs:1367 - pin_command_builder_with_another_boot_id_that_cannot_be_removed_is_kept_on_record	fn	43006..43759 | The unpublished arm64 container-record test scripts the same three successful removals. This case lists them independently through `FakeRun::script_ok` to specify which removals must still run after the arm64 builder’s removal fails.
- [reuses] crates/xtask/src/cell/tests.rs:1389 - another_boot_id_is_reported_without_saying_where_the_engine_runs	fn	43761..44051 | Exercises the `Failure::Machine` display path in `cell.rs` and checks the exact `OtherKernel` message about what the mismatch establishes.
- [reuses] crates/xtask/src/cell/tests.rs:1476 - pin_command_unpublished_record_after_a_failed_prior_removal_leaves_only_prior_records_for_down	fn	46394..47186 | Uses `FakeRun::script_failure` and `PinRun::left_only` to check that the unpublished record leaves only the prior pulled image for a later `down` to remove.
- [reuses] crates/xtask/src/cell/tests.rs:1504 - pin_command_records_make_no_cleanup_call_after_publication_and_pin	fn	47188..48118 | Calls `script_full_teardown` and `PinRun::tore_down_both` for cleanup, while retaining the assertions on rendered pins and post-publication fault handling.
