<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Review record: check-pure under inherited cargo settings (#512)

Class I. Base `5ee18e2f5639ee641488412b3938c17492aa3bde`. The reviews below read
the change before its commit; the commit holds the same content.

A build directory, a compiler wrapper or forced colour from the environment or
a cargo configuration could hide a result of `check-pure`: outputs landed where
the matrix does not look, a wrapper replaced the compiler, or an error line was
not recognised. Each build now goes through the three helpers that `check-bans`
and `check-os` already use, and the restricted sysroot and the ban on unsafe
code are set after them. A build path with a brace is refused.

## Seats

All verdicts are uncalibrated on IronAFS for this kind of seat. Quota headroom
was not reported for each run.

| Seat | Agent, served model, effort | Verdict |
|---|---|---|
| Repair plan | `gemini`, `gemini-4-neon-high`, high | used as a lead only; the implementer checked it in the code, kept its order of the helpers and wrote other tests |
| Implementation | `claude-code`, `claude-opus-5-5`, high, through the Antigravity CLI, without a shell | the change |
| Checks, fix round 1 | `claude-code`, `claude-opus-5-6` | see below |
| Whole change | `glm`, `glm-5.3`, max | PASS 0/0/2 |
| Whole change, extra | `gemini`, `gemini-4-neon-high`, high | PASS 0/0/2; not independent, because it wrote the plan |
| Consistency pass, writer | `gemini`, `gemini-4-neon-high`, high | PASS 0/0/0 |
| Consistency pass, second family | `glm`, `glm-5.3`, max | PASS 0/0/0, all 11 lines; read before fix round 1, which changed two comments only and moved positions |

## Findings

| Finding | Severity, origin, kind | Disposition |
|---|---|---|
| Both: two comments said that the build overrides the compiler that a cargo configuration names. It removes the compiler named in the environment; one named by `build.rustc` outside the workspace still counts | minor, introduced by the change, contract | Fixed: the comments say what is removed and what is overridden. The setting itself belongs to #241 |
| Gemini: the comment of `CLEARED_ENVIRONMENT` said that each variable is removed, but the two wrapper variables are now set to the empty string | minor, introduced by the change, contract | Fixed |
| GLM: no test holds the order of the helpers and the flags | minor, introduced by the change, correctness | Refuted: no helper touches `CARGO_ENCODED_RUSTFLAGS`, so both orders give the same command. A helper that began to clear it would fail the test of the command, which asks for the exact flags |

## Evidence

EXECUTED on macOS Arm64, on the final content unless said otherwise:

- `cargo fmt --all --check` and `cargo clippy --all-targets --workspace`: clean.
- `cargo nextest run --workspace --retries 0 --no-tests fail`: 2,792 passed, two skipped.
- `cargo xtask check-pure`: every pure crate present, for six targets and two profiles. `cargo xtask check-pure --self-test`: 42 planted cases and five matrix controls failed as planted. Both before fix round 1, which changes comments only.
- With the old command in place, all five new tests failed. The configured build directory gave the missing and the extra matrix entry, the wrapper was run and not found, and the coloured error had no recognisable line.

## Consistency pass

Commit: d7c67cae9589755748bc940a3efa659816c1fabb

- [reuses] crates/xtask/src/pure.rs:1138 - check_command	fn	43844..44697 | Calls `Cargo::command` (`crates/xtask/src/pure.rs:378`, line 1146), `os::pin::without_wrappers` (`crates/xtask/src/os/pin.rs:157`, line 1150), `bans::plain_terminal` (`crates/xtask/src/bans.rs:1284`, line 1151), and `bans::isolated_build` (`crates/xtask/src/bans.rs:1321`, line 1152) before setting `CARGO_ENCODED_RUSTFLAGS`, `--target`, and `--release`. Compared with candidate `crates/xtask/src/plant/nextest.rs:109` (`command`, score 66), which calls the same three isolation helpers at lines 142-144 for `cargo nextest run` with nextest filters and libtest-json flags rather than `cargo check` with the pure-crate sysroot.
- [reuses] crates/xtask/src/pure.rs:1175 - compile	fn	45010..46513 | Replaces its inline `CLEARED_ENVIRONMENT` loop and `--target-dir` setup with a call to `check_command` (`crates/xtask/src/pure.rs:1138`, line 1183), propagating `Error::PathIo` from `bans::isolated_build` to callers `build_violations` (`crates/xtask/src/pure.rs:1119`), `Build::check_with` (`crates/xtask/src/pure/self_test.rs:1131`), and `compile_refuses_a_build_directory_with_a_template_brace` (`crates/xtask/src/pure/tests.rs:704`). Compared with candidates `crates/xtask/src/abi.rs:1370` (`compile`), `crates/ironafs-fuse/src/reply.rs:690` (`InitReply::new`), `crates/ironafs-vfs/src/capability.rs:260` (`Mint::caller`) and `279` (`Mint::handle`), and `crates/xtask/src/os/self_test.rs:60` (`replace_compiled`; `cut=32`), none compiles pure crates via Cargo.
- [new] crates/xtask/src/pure/tests.rs:623 - check_command_overrides_inherited_settings_and_keeps_the_probe_flags	fn	22524..24766 | Unit test calling `check_command` (`crates/xtask/src/pure.rs:1138`, line 628) with literal paths and independently checking its arguments, overridden environment variables, and `CARGO_ENCODED_RUSTFLAGS`. Compared with candidates `crates/xtask/src/plant/nextest/tests.rs:199` (`command_fixes_everything_but_the_filter`, score 50, checks `nextest::command`), `crates/xtask/src/pure.rs:1275` (`run`), and `crates/xtask/src/pure/tests.rs:692` (`compile_refuses_a_build_directory_with_a_template_brace`), plus `crates/xtask/src/bans/tests.rs:834` (`plain_terminal_sets_every_terminal_setting_over_the_caller`) and `crates/xtask/src/os/pin/tests.rs:42` (`pin_cargo_names_the_pinned_compiler_and_no_wrapper`).
- [departure] crates/xtask/src/pure/tests.rs:638 check_command_overrides_inherited_settings_and_keeps_the_probe_flags text	closure	22929..23001 | Repeats the one-line `OsStr::to_string_lossy().into_owned()` binding in `crates/xtask/src/plant/nextest/tests.rs:215` (`command_fixes_everything_but_the_filter::built::text`, score 100), which is a private closure inside another module's test; kept local here because it is applied across `get_args()` and `get_envs()` keys and values in one test and a shared wrapper over two standard-library calls adds indirection without preventing drift. Other candidates `crates/xtask/src/plant/nextest/tests.rs:205` (`built`), `crates/xtask/src/bans/tests.rs:840` (`set`), `crates/xtask/src/os/self_test.rs:1124` (`target_cases::text`), and `crates/xtask/src/plant/nextest.rs:186` (`Ended::judge::text`) construct commands or look up map/JSON entries instead.
- [reuses] crates/xtask/src/pure/tests.rs:692 - compile_refuses_a_build_directory_with_a_template_brace	fn	24768..25738 | Calls existing helpers `workspace` (`crates/xtask/src/pure/tests.rs:490`) and `package` (`crates/xtask/src/pure/tests.rs:475`) at line 693 to verify `compile` (`crates/xtask/src/pure.rs:1175`, line 704) returns `Error::PathIo` (`InvalidInput`) for brace-containing build directories without starting Cargo. Compared with candidates `crates/xtask/src/pure.rs:1275` (`run`) and `crates/xtask/src/pure/tests.rs:623` (`check_command_overrides_inherited_settings_and_keeps_the_probe_flags`), and with `crates/xtask/src/bans/tests.rs:1053` (`isolated_build_refuses_a_directory_cargo_would_read_as_a_template`) and `1071` (`assert_isolated_build_refuses`), which test `bans::isolated_build` directly rather than `compile`'s error propagation.
- [departure] crates/xtask/src/pure/tests.rs:722 - CLEAN	const	25813..25899 | Matches the inline three-line pure library string in `crates/xtask/src/pure/self_test.rs:1014` (`run_later`, outside `#[cfg(test)]`), kept as a local test constant shared by `crates/xtask/src/pure/tests.rs:788` and `803` to avoid coupling unit tests to a private self-test fixture. Candidates `crates/xtask/src/cell/archive/tests.rs:1973` (`CLEAN`), `crates/xtask/src/os/self_test.rs:1146` (`unscanned_case::CLEAN`), and `crates/xtask/src/workflows/lint/self_test.rs:12` (`CLEAN`) hold unrelated apt, description, and workflow strings.
- [new] crates/xtask/src/pure/tests.rs:726 - Under	struct	25983..26225 | Test-only result struct returned by `build_under` (`crates/xtask/src/pure/tests.rs:740`) pairing `violations`, `compiled`, `expected`, and `redirected`; no report candidates appeared (`cut=0`). Compared with `crates/xtask/src/pure.rs:1088` (`BuildResult`), `crates/xtask/src/pure.rs:1096` (`Compiled`), and `crates/xtask/src/pure/self_test.rs:1076` (`Run`), none carries both `expected` and a `redirected` flag.
- [reuses] crates/xtask/src/pure/tests.rs:740 - build_under	fn	26551..28041 | Calls `fixture::test_dir` (`crates/xtask/src/fixture.rs:477`, line 741), `toolchain_sysroot` (`crates/xtask/src/pure.rs:976`, line 742), `core_sysroot` (`crates/xtask/src/pure.rs:1002`, line 745), `Fixture::load` (`crates/xtask/src/fixture.rs:347`, line 749), `fixture::write_file` (`crates/xtask/src/fixture.rs:381`, line 753), `pure_members` (`crates/xtask/src/pure.rs:397`, line 760), `build_violations` (`crates/xtask/src/pure.rs:1111`, line 765), and `fixture::remove_dir` (`crates/xtask/src/fixture.rs:566`, line 775) to test `build_violations` under a `.cargo/config.toml` written after `cargo metadata`. Compared with `crates/xtask/src/pure/self_test.rs:1109` (`Build::check_with`, which runs `static_violations` and `compile`/`judge` without post-load config injection or redirect checks) and candidates `crates/ironafs-xdr/tests/it/support.rs:84` (`sealed_bytes`) and `crates/xtask/src/fixture/tests.rs:131`, `215`, `237`, `254` (`cut=6`), none of which runs `build_violations`.
- [reuses] crates/xtask/src/pure/tests.rs:785 - build_violations_ignore_a_configured_build_dir	fn	28043..28436 | Calls `build_under` (`crates/xtask/src/pure/tests.rs:740`, line 786) with `CLEAN` (`crates/xtask/src/pure/tests.rs:722`, line 788) to verify `build_violations` ignores a configured `build.build-dir` and writes nothing to it. Compared with candidate `crates/xtask/src/pure/tests.rs:800` (`build_violations_run_no_configured_compiler_wrapper`, score 59, tests configured wrappers) and `crates/xtask/src/bans/self_test/canary.rs:258` (tests `build-dir` isolation for `check-bans`).
- [reuses] crates/xtask/src/pure/tests.rs:800 - build_violations_run_no_configured_compiler_wrapper	fn	28438..28805 | Calls `build_under` (`crates/xtask/src/pure/tests.rs:740`, line 801) with `CLEAN` (`crates/xtask/src/pure/tests.rs:722`, line 803) to verify `build_violations` overrides configured `rustc-wrapper` and `rustc-workspace-wrapper` entries. Compared with candidate `crates/xtask/src/pure/tests.rs:785` (`build_violations_ignore_a_configured_build_dir`, score 59, tests `build-dir`), `crates/xtask/src/pure/self_test.rs:677` (tests static refusal of `rustc-wrapper`), `crates/xtask/src/bans/self_test/canary.rs:189`, and `crates/xtask/src/wipe/self_test/binary.rs:35` (wrapper tests for other checks).
- [reuses] crates/xtask/src/pure/tests.rs:812 - build_violations_report_the_compiler_s_error_plainly_under_forced_colour	fn	28807..29403 | Calls `build_under` (`crates/xtask/src/pure/tests.rs:740`, line 813) with a `std`-importing library root and `[term]` `color = 'always'` to verify `Violation::Build` reports an uncoloured `error[E0463]` prefix; no report candidates appeared (`cut=0`). Compared with `crates/xtask/src/pure/tests.rs:431` (`first_error_prefers_the_compiler_s_own_line`), `crates/xtask/src/pure/tests.rs:785` and `800`, `crates/xtask/src/bans/tests.rs:834` (`plain_terminal_sets_every_terminal_setting_over_the_caller`), and `crates/xtask/src/pure/self_test.rs:1042` (`run_later`, same `std` fixture string without forced colour).

Written by claude-code:claude-opus-5-6 for the maintainer.
