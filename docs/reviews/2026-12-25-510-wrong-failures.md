<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: tests that accepted the wrong failure (#510)

Class I. Base `782625bd34a403af1ac2bcf26d066b629ec11c36`. The review read the
change on `5ee18e2f5639ee641488412b3938c17492aa3bde`, before it was made one
commit, `436e12abf9479ef88cec35f5b4fbf56b9b411acb`. The five test files
are the same in both; nothing was changed after the review.

The strict runner's test passed when its first, scripted call panicked, though
only the second should. The tests of the target gate, of the toolchain reader
and of the IPv6 socket accepted any failure (rule 15 of
`docs/coding-standards.md`). Each now names the failure that it expects. Only
tests change.

## Seats

All verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Accepted issue, with the contract | `codex`, `gpt-6.3-astra` | the task |
| Implementation | `gemini`, `gemini-4-neon-high`, high, through the Antigravity CLI, without a shell | the change |
| Whole change | `claude-code`, `claude-opus-5-6`, effort not reported | PASS 0/0/0 |
| Consistency pass, writer | `deepseek`, `deepseek-flash`, high | PASS, 12 lines, no open finding |
| Consistency pass, second family | `claude-code`, `claude-opus-5-6`, effort not reported | all 12 lines checked: nine corrected, as listed below; no open finding |

There was no fix round.

## Findings

The whole read kept no finding. Its notes, and what the second family found in
the lines:

| Finding | Severity, origin, kind | Disposition |
|---|---|---|
| The raw refusal judged without hidden bytes does not prove the line-break rule by itself, because it also lacks the escaped value | note, introduced by the change, other | Refuted as a gap: the case of two refusal lines proves the rule, since without it that output would be accepted |
| `crates/ironafs-os/src/linux_udp6/tests/kernel.rs:102` and `crates/ironafs-os/src/unix_nodump/tests/kernel.rs:327`, `:330` and `:335` still use a bare `is_err()` | note, pre-existing, consistency between parts | Not part of this change: the issue does not name these files. No issue tracks them yet |
| The build-script failure line is written out in two neighbouring tests, `crates/xtask/src/os/gate/tests.rs:209` and `:236` | note, introduced by the change, consistency between parts | Kept: one literal, named in both lines below. A wrong edit of either fails its own test |
| Nine of the 12 consistency lines had a wrong or incomplete reason, one of them also a wrong label | minor, introduced by the lines' writer, other | Corrected, see the consistency pass |

## Evidence

EXECUTED on macOS Arm64. The runs with planted faults used isolated copies, one
with the old tests and one with the new.

- Without the scripted result, the old runner test passes and the new one fails at its first call.
- `listed`, `judge`, `cargo_refusal` and `toolchain_targets` were made to return another refusal at one check at a time. The new tests fail at each of their 25 checks, each at its own assertion. The old tests pass at all 24 that they have; the raw refusal without hidden bytes is a new check.
- Under Miri, with another error injected into `bind`, and with a scoped address refused as another variant, both old socket tests pass and both new ones fail at the new assertions.
- Miri, the library tests of `ironafs-os` for `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`: 112 passed for each, none ignored, the changed socket tests among them.
- `cargo xtask check`: passed.
- `cargo nextest run --workspace --retries 0 --no-tests fail`: 2,790 passed, two skipped.
- `cargo test --doc --workspace`: passed.

The kind that Linux returns for an IPv6 address on a Unix socket was not seen
here. `bind(2)` documents `EINVAL` for it, and the hosted Linux run on the pull
request must show it. No planted fault was run on Linux itself.

## Consistency pass

Commit: 436e12abf9479ef88cec35f5b4fbf56b9b411acb

Floor 40, cap 5. One candidate was cut by the cap, for
`strict_fake_run_refuses_an_unscripted_step`; it was not read. DeepSeek wrote the
lines and Claude checked each against the change, the code and the report, with
every candidate shown. The two imports that the change adds are outside the
report and repeat nothing. Claude corrected:

- `the_address_carries_the_family_the_port_in_network_order_and_no_scope`: the candidate also refuses a regular file and checks for open descriptors.
- `a_scoped_address_makes_no_call`: the reason now says that a neighbour already makes the same check of the address, and that the empty call log is what differs.
- `strict_fake_run_refuses_an_unscripted_step`: the reason left out that the first call's result is now required, the point of the issue, and described the candidates too vaguely to check.
- `judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point`: two of its cases do not go through `wrong_refusal`.
- `wrong_refusal`: it shares `GATE_ERROR` with `judge`, so it is not wholly independent of it.
- `cargo_refusal_error`: only the wording about an unrelated candidate.
- `cargo_refusal_needs_the_gate_s_message_in_the_failed_script_s_output`: the reason hid the literal that the next test repeats, and left out the case of a compiler error alone.
- `cargo_refusal_refuses_the_message_outside_the_script_s_standard_output`: two of its four cases expect the same line as the test before, not their own.
- `toolchain_targets_reads_the_targets_array`: the label was `[departure]` for a changed test that extends its base; two candidates had no comparison.

- [extends] crates/ironafs-os/src/linux_udp6/tests.rs:24 - the_address_carries_the_family_the_port_in_network_order_and_no_scope	fn	705..1885 | Extends base crates/ironafs-os/src/linux_udp6/tests.rs:24 - the_address_carries_the_family_the_port_in_network_order_and_no_scope, which only asserted that bind_to returned an error, to check the stand-in's EAFNOSUPPORT under Miri and Linux's InvalidInput kind for an AF_INET6 address on an AF_UNIX socket (tests.rs:31-37). The report's only candidate, crates/ironafs-os/src/linux_statvfs/tests/kernel.rs:103 - a_descriptor_that_is_not_a_directory_s_is_refused_and_nothing_stays_open (43), tests available_space refusing a regular file and a socket and leaving no descriptor open; it shares only the socket pair.
- [extends] crates/ironafs-os/src/linux_udp6/tests/stand_in.rs:98 - a_scoped_address_makes_no_call	fn	2946..3224 | Extends base crates/ironafs-os/src/linux_udp6/tests/stand_in.rs:98 - a_scoped_address_makes_no_call, which only asserted that the scoped address erred, to require the Scoped variant carry the refused address while still asserting the call log stays empty (stand_in.rs:101-105). Compared candidates a_scoped_address_opens_no_descriptor (crates/ironafs-os/src/linux_udp6/tests/kernel.rs:66, 52), which compares the open descriptors on the running kernel, and an_address_that_needs_a_zone_is_refused (crates/ironafs-os/src/linux_udp6/tests.rs:54, 51), which already makes the same check of the refused address for fe80::1 and ff02::1; what this test adds is the empty call log.
- [extends] crates/xtask/src/cell/runtime/tests.rs:393 - strict_fake_run_refuses_an_unscripted_step	fn	13828..14317 | Extends base crates/xtask/src/cell/runtime/tests.rs:393 - strict_fake_run_refuses_an_unscripted_step, which discarded the scripted call's result under #[should_panic], to require that result (tests.rs:397) and then catch the second call's panic and compare its full message (tests.rs:399-404). The catch and the payload comparison have the form of require_label_duplicate_panics_with_message (crates/ironafs-test-support/src/property/tests.rs:91, 40) and regression_test_panic_propagates_its_payload (crates/ironafs-test-support/tests/it/property.rs:326, 40), two statements on another call and message. lenient_fake_run_lets_an_unscripted_step_succeed (tests.rs:422, 52), fake_run_responds_once_the_script_is_used (tests.rs:408, 50) and output_over_the_step_limit_is_refused (tests.rs:662, 45) test the runner's other outcomes, without a panic (1 lower-scoring hit cut).
- [extends] crates/xtask/src/os/gate/tests.rs:23 - listed_refuses_a_script_without_a_plain_list	fn	639..1331 | Extends base crates/xtask/src/os/gate/tests.rs:23 - listed_refuses_a_script_without_a_plain_list, which only checked is_err, to assert the exact refusal strings returned by listed (crates/xtask/src/os/gate.rs:46) for a missing const, a non-triple, an escaped newline and an `&[` array (tests.rs:24-41) as literals independent of listed's formatting. No report candidates.
- [extends] crates/xtask/src/os/gate/tests.rs:82 - judge_accepts_only_success_with_the_rerun_rule_alone	fn	2341..3628 | Extends base crates/xtask/src/os/gate/tests.rs:68 - judge_accepts_only_success_with_the_rerun_rule_alone, which only checked is_some, to assert the exact acceptance-failure messages judge builds at crates/xtask/src/os/gate.rs:130-134 for extra rerun output, empty output and a failed exit (tests.rs:88-122), stated literally and independently of judge. No report candidates.
- [extends] crates/xtask/src/os/gate/tests.rs:126 - judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point	fn	3630..5523 | Extends base crates/xtask/src/os/gate/tests.rs:92 - judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point, which only checked is_some for each wrong run, to assert judge's exact answer (crates/xtask/src/os/gate.rs:143-150). The doubled, missing, wrong-message and no-point refusals, and the raw one judged without hidden bytes, go through the new wrong_refusal closure (tests.rs:132); the raw one with hidden bytes and the accepted one state their messages literally (tests.rs:147, tests.rs:168). Compared candidate judge_refusal_refuses_output_holding_the_hidden_bytes (crates/xtask/src/os/gate/tests.rs:173, 52), which expects the same raw-bytes message for a byte that is not UTF-8 rather than for a line break.
- [departure] crates/xtask/src/os/gate/tests.rs:132 judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point wrong_refusal	closure	3830..4107 | States the expected refusal message a second time, from shown, the run's stdout and the shared GATE_ERROR, instead of taking it from judge at crates/xtask/src/os/gate.rs:146-150, so the test can catch changes to the gate's wording; it differs by returning the expected Option<String> directly without parsing the output or checking hidden bytes (tests.rs:132-138). No report candidates.
- [extends] crates/xtask/src/os/gate/tests.rs:173 - judge_refusal_refuses_output_holding_the_hidden_bytes	fn	5525..6056 | Extends base crates/xtask/src/os/gate/tests.rs:128 - judge_refusal_refuses_output_holding_the_hidden_bytes, which only checked is_some, to assert the literal raw-bytes message (crates/xtask/src/os/gate.rs:144) when a 0xff byte is inserted into otherwise valid stdout (tests.rs:180-185). Compared candidate judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point (crates/xtask/src/os/gate/tests.rs:126, 52), which covers the printed newline and other refusal cases rather than a non-UTF-8 hidden byte.
- [departure] crates/xtask/src/os/gate/tests.rs:198 - cargo_refusal_error	fn	6525..6725 | Builds the expected Err text that cargo_refusal produces at crates/xtask/src/os/gate.rs:426-430 from the supplied first error line, independently of the function under test, so the two cargo_refusal tests can compare exact errors; it differs by returning the Err directly and doing no stderr parsing or script-output check (tests.rs:198-203). Compared candidates has_rule_shape (crates/ironafs-config/tests/it/cell_name_invariants.rs:62, 55), which checks a cell name and has nothing in common with it, and cargo_refusal (crates/xtask/src/os/gate.rs:410, 47), the production function whose message this states.
- [extends] crates/xtask/src/os/gate/tests.rs:206 - cargo_refusal_needs_the_gate_s_message_in_the_failed_script_s_output	fn	6727..7706 | Extends base crates/xtask/src/os/gate/tests.rs:151 - cargo_refusal_needs_the_gate_s_message_in_the_failed_script_s_output, which only checked is_err, to compare the exact error through cargo_refusal_error (tests.rs:198) for another target, a compiler error alone, that error after the refusal, and the crate's guard line alone (tests.rs:212-229). The expected build-script failure line (tests.rs:209) is one literal that the next test repeats at tests.rs:236; the fixture refusal (tests.rs:188) prints the same words, and the expectation is kept apart from it. Compared candidate cargo_refusal_refuses_the_message_outside_the_script_s_standard_output (crates/xtask/src/os/gate/tests.rs:233, 47), which puts the gate's message in the wrong place; here it is in the right place for another target or before a later error, or is absent.
- [extends] crates/xtask/src/os/gate/tests.rs:233 - cargo_refusal_refuses_the_message_outside_the_script_s_standard_output	fn	7708..9725 | Extends base crates/xtask/src/os/gate/tests.rs:164 - cargo_refusal_refuses_the_message_outside_the_script_s_standard_output, which only checked is_err, to compare the exact error through cargo_refusal_error (tests.rs:198) when the gate's message is on stderr, in another package's failure, outside any build-script diagnostic or behind a stdout marker that the script wrote to its stderr (tests.rs:239-277). The first and last cases expect the build-script failure line that the test before also states (tests.rs:209, tests.rs:236), a repeat of one literal; the other two expect their own first error line. Compared candidate cargo_refusal_needs_the_gate_s_message_in_the_failed_script_s_output (crates/xtask/src/os/gate/tests.rs:206, 47), whose cases vary the target and what follows the refusal.
- [extends] crates/xtask/src/pure/tests.rs:18 - toolchain_targets_reads_the_targets_array	fn	514..1306 | Extends base crates/xtask/src/pure/tests.rs:17 - toolchain_targets_reads_the_targets_array, which only checked is_err, to require Error::UnexpectedOutput("rust-toolchain.toml") for a missing and for an empty targets array (tests.rs:30-36). Compared listed_reads_the_targets_constant (crates/xtask/src/os/gate/tests.rs:15, 60): it tests listed (crates/xtask/src/os/gate.rs:46), which reads a Rust constant from a build script and returns a String error, while toolchain_targets (crates/xtask/src/pure.rs:404) reads a TOML array and returns Error. toolchain_targets_reads_this_repository_s_six_targets (crates/xtask/src/pure/tests.rs:40, 42) counts the real file's targets, and sealed_bytes (crates/ironafs-xdr/tests/it/support.rs:84, 45) encodes a message and has nothing in common with it.

Written by claude-code:claude-opus-5-6 for the maintainer.
