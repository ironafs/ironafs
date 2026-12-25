// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for command routing and rejected arguments.

use std::ffi::OsString;

use super::{CellCommand, Task, TrailerMode, UsageError, parse};

/// Requires each case's arguments to be read as it says.
#[track_caller]
fn parses<const N: usize>(cases: [(&[&str], Result<Task, UsageError>); N]) {
    for (args, expected) in cases {
        assert_eq!(parse(args.iter().map(OsString::from)), expected, "{args:?}");
    }
}

#[test]
fn parse_rejects_unknown_command() {
    assert_eq!(
        parse(["unknown"].into_iter().map(OsString::from)),
        Err(UsageError::UnknownCommand("unknown".into()))
    );
}

#[test]
fn parse_requires_hooks_subcommand() {
    assert_eq!(
        parse(["hooks"].into_iter().map(OsString::from)),
        Err(UsageError::MissingHookSubcommand)
    );
}

#[test]
fn parse_pre_push_takes_no_argument() {
    parses([
        (&["pre-push"], Ok(Task::PrePush)),
        (
            &["pre-push", "origin"],
            Err(UsageError::UnexpectedArgument("origin".into())),
        ),
    ]);
}

#[test]
fn parse_accepts_force_only_for_install() {
    assert_eq!(
        parse(
            ["hooks", "install", "--force"]
                .into_iter()
                .map(OsString::from)
        ),
        Ok(Task::InstallHook { force: true })
    );
    assert_eq!(
        parse(
            ["hooks", "uninstall", "--force"]
                .into_iter()
                .map(OsString::from)
        ),
        Err(UsageError::UnexpectedArgument("--force".into()))
    );
}

#[test]
fn parse_routes_each_trailer_mode_and_message_path() {
    for (args, mode) in [
        (&["trailers", "pr"][..], TrailerMode::Pr),
        (
            &["trailers", "commit", "commit message"][..],
            TrailerMode::Commit("commit message".into()),
        ),
        (&["trailers", "main"][..], TrailerMode::Main(None)),
        (
            &["trailers", "main", "commit message"][..],
            TrailerMode::Main(Some("commit message".into())),
        ),
    ] {
        assert_eq!(
            parse(args.iter().map(OsString::from)),
            Ok(Task::Trailers(mode))
        );
    }
}

#[test]
fn parse_rejects_missing_unknown_and_extra_trailer_arguments() {
    for (args, error) in [
        (&["trailers"][..], UsageError::MissingTrailerMode),
        (
            &["trailers", "commit"][..],
            UsageError::MissingCommitMessagePath,
        ),
        (
            &["trailers", "test"][..],
            UsageError::UnknownTrailerMode("test".into()),
        ),
        (
            &["trailers", "pr", "file"][..],
            UsageError::UnexpectedArgument("file".into()),
        ),
        (
            &["trailers", "main", "file", "extra"][..],
            UsageError::UnexpectedArgument("extra".into()),
        ),
        (
            &["trailers", "commit", "file", "extra"][..],
            UsageError::UnexpectedArgument("extra".into()),
        ),
    ] {
        assert_eq!(parse(args.iter().map(OsString::from)), Err(error));
    }
}

#[test]
fn parse_routes_rule_checks_with_and_without_self_test() {
    parses([
        (&["check-deps"], Ok(Task::CheckDeps { self_test: false })),
        (
            &["check-deps", "--self-test"],
            Ok(Task::CheckDeps { self_test: true }),
        ),
        (
            &["check-fuzz-deny"],
            Ok(Task::CheckFuzzDeny { self_test: false }),
        ),
        (
            &["check-fuzz-deny", "--self-test"],
            Ok(Task::CheckFuzzDeny { self_test: true }),
        ),
        (
            &["check-fuzz-manifest"],
            Ok(Task::CheckFuzzManifest { self_test: false }),
        ),
        (
            &["check-fuzz-manifest", "--self-test"],
            Ok(Task::CheckFuzzManifest { self_test: true }),
        ),
        (
            &["check-grants"],
            Ok(Task::CheckGrants { self_test: false }),
        ),
        (
            &["check-grants", "--self-test"],
            Ok(Task::CheckGrants { self_test: true }),
        ),
        (
            &["check-length"],
            Ok(Task::CheckLength { self_test: false }),
        ),
        (
            &["check-length", "--self-test"],
            Ok(Task::CheckLength { self_test: true }),
        ),
        (&["check-bans"], Ok(Task::CheckBans { self_test: false })),
        (
            &["check-bans", "--self-test"],
            Ok(Task::CheckBans { self_test: true }),
        ),
        (&["check-pure"], Ok(Task::CheckPure { self_test: false })),
        (&["fuzz"], Ok(Task::Fuzz { self_test: false })),
        (&["fuzz", "--self-test"], Ok(Task::Fuzz { self_test: true })),
        (&["plant"], Ok(Task::Plant { self_test: false })),
        (
            &["plant", "--self-test"],
            Ok(Task::Plant { self_test: true }),
        ),
        (
            &["check-pure", "--self-test"],
            Ok(Task::CheckPure { self_test: true }),
        ),
        (
            &["check-retries"],
            Ok(Task::CheckRetries { self_test: false }),
        ),
        (
            &["check-retries", "--self-test"],
            Ok(Task::CheckRetries { self_test: true }),
        ),
        (&["check-os"], Ok(Task::CheckOs { self_test: false })),
        (
            &["check-os", "--self-test"],
            Ok(Task::CheckOs { self_test: true }),
        ),
        (&["check-seams"], Ok(Task::CheckSeams { self_test: false })),
        (
            &["check-seams", "--self-test"],
            Ok(Task::CheckSeams { self_test: true }),
        ),
    ]);
}

#[test]
fn parse_rejects_extra_rule_check_arguments() {
    parses([
        (
            &["check-deps", "--force"],
            Err(UsageError::UnexpectedArgument("--force".into())),
        ),
        (
            &["check-grants", "--self-test", "extra"],
            Err(UsageError::UnexpectedArgument("extra".into())),
        ),
        (
            &["check-fuzz-deny", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-fuzz-manifest", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-length", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-length", "--self-test", "extra"],
            Err(UsageError::UnexpectedArgument("extra".into())),
        ),
        (
            &["check-bans", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-pure", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-retries", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["check-seams", "--all"],
            Err(UsageError::UnexpectedArgument("--all".into())),
        ),
        (
            &["plant", "ironafs-xdr"],
            Err(UsageError::UnexpectedArgument("ironafs-xdr".into())),
        ),
    ]);
}

#[test]
fn parse_routes_check_abi_with_and_without_a_target() {
    for (args, task) in [
        (
            &["check-abi"][..],
            Task::CheckAbi {
                self_test: false,
                target: None,
                mode: super::Mode::Complete,
            },
        ),
        (
            &["check-abi", "--self-test"][..],
            Task::CheckAbi {
                self_test: true,
                target: None,
                mode: super::Mode::Complete,
            },
        ),
        (
            &["check-abi", "--target", "aarch64-unknown-linux-musl"][..],
            Task::CheckAbi {
                self_test: false,
                target: Some("aarch64-unknown-linux-musl".into()),
                mode: super::Mode::Complete,
            },
        ),
        (&["check-wipe"][..], Task::CheckWipe { self_test: false }),
        (
            &["check-wipe", "--self-test"][..],
            Task::CheckWipe { self_test: true },
        ),
    ] {
        assert_eq!(parse(args.iter().map(OsString::from)), Ok(task));
    }
    for (args, error) in [
        (&["check-abi", "--target"][..], UsageError::MissingTarget),
        (
            &["check-abi", "--target", "x", "y"][..],
            UsageError::UnexpectedArgument("y".into()),
        ),
    ] {
        assert_eq!(parse(args.iter().map(OsString::from)), Err(error));
    }
}

#[test]
fn parse_routes_legacy_abi_only_with_an_explicit_gnu_target() {
    for target in ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"] {
        for args in [
            ["check-abi", "--target", target, "--legacy-glibc-2-28"],
            ["check-abi", "--legacy-glibc-2-28", "--target", target],
        ] {
            assert!(
                matches!(
                    parse(args.into_iter().map(OsString::from)),
                    Ok(Task::CheckAbi { self_test: false, target: Some(ref found), mode: super::Mode::LegacyGlibc228 })
                        if found == target
                ),
                "{args:?}"
            );
        }
    }
    for (args, error) in [
        (
            &["check-abi", "--legacy-glibc-2-28"][..],
            UsageError::MissingTarget,
        ),
        (
            &["check-abi", "--self-test", "--legacy-glibc-2-28"][..],
            UsageError::UnexpectedArgument("--legacy-glibc-2-28".into()),
        ),
        (
            &[
                "check-abi",
                "--target",
                "x86_64-unknown-linux-musl",
                "--legacy-glibc-2-28",
            ][..],
            UsageError::UnexpectedArgument("x86_64-unknown-linux-musl".into()),
        ),
        (
            &[
                "check-abi",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--legacy-glibc-2-28",
                "--target",
                "aarch64-unknown-linux-gnu",
            ][..],
            UsageError::UnexpectedArgument("--target".into()),
        ),
        (
            &[
                "check-abi",
                "--legacy-glibc-2-28",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--legacy-glibc-2-28",
            ][..],
            UsageError::UnexpectedArgument("--legacy-glibc-2-28".into()),
        ),
    ] {
        assert_eq!(
            parse(args.iter().map(OsString::from)),
            Err(error),
            "{args:?}"
        );
    }
}

#[test]
fn parse_cell_pin() {
    assert_eq!(
        parse(["cell", "pin"].into_iter().map(OsString::from)),
        Ok(Task::Cell(CellCommand::Pin))
    );
}

#[test]
fn parse_cell_smoke_takes_no_option() {
    parses([
        (&["cell", "smoke"], Ok(Task::Cell(CellCommand::Smoke))),
        (
            &["cell", "smoke", "--keep"],
            Err(UsageError::UnexpectedArgument("--keep".into())),
        ),
    ]);
}

#[test]
fn parse_cell_unknown_subcommand_reports_usage() {
    for (args, error) in [
        (&["cell"][..], UsageError::MissingCellSubcommand),
        (
            &["cell", "start"][..],
            UsageError::UnknownCellSubcommand("start".into()),
        ),
        (
            &["cell", "pin", "extra"][..],
            UsageError::UnexpectedArgument("extra".into()),
        ),
    ] {
        assert_eq!(parse(args.iter().map(OsString::from)), Err(error));
    }
}

#[test]
fn usage_names_the_cell_command() {
    let usage = UsageError::MissingCellSubcommand.to_string();

    assert_eq!(usage.lines().next(), Some("missing cell subcommand"));
    assert!(usage.ends_with(" | cell pin | cell smoke"));
}

#[test]
fn parse_workflow_lint_requires_both_tools_and_only_allows_self_test() {
    for self_test in [false, true] {
        let mut args = vec!["lint-workflows", "bin/actionlint", "bin/shellcheck"];
        if self_test {
            args.push("--self-test");
        }
        assert_eq!(
            parse(args.into_iter().map(OsString::from)),
            Ok(Task::LintWorkflows {
                actionlint: "bin/actionlint".into(),
                shellcheck: "bin/shellcheck".into(),
                self_test,
            })
        );
    }
    for args in [
        &["lint-workflows"][..],
        &["lint-workflows", "actionlint"],
        &["lint-workflows", "actionlint", ""],
        &["lint-workflows", "actionlint", "--self-test"],
    ] {
        assert_eq!(
            parse(args.iter().map(OsString::from)),
            Err(UsageError::MissingWorkflowTool)
        );
    }
    assert_eq!(
        parse(
            ["lint-workflows", "actionlint", "shellcheck", "--ignore"]
                .into_iter()
                .map(OsString::from)
        ),
        Err(UsageError::UnexpectedArgument("--ignore".into()))
    );
}

#[test]
fn parse_routes_workflow_modes_and_rejects_mixed_options() {
    use crate::workflows::Mode;

    parses([
        (
            &["check-workflows"],
            Ok(Task::CheckWorkflows(Mode::Inspect)),
        ),
        (
            &["check-workflows", "--self-test"],
            Ok(Task::CheckWorkflows(Mode::SelfTest)),
        ),
        (
            &["check-workflows", "--manifest", "input.json"],
            Ok(Task::CheckWorkflows(Mode::Admit("input.json".into()))),
        ),
        (
            &["check-workflows", "--manifest"],
            Err(UsageError::MissingWorkflowManifest),
        ),
        (
            &["check-workflows", "--self-test", "--manifest"],
            Err(UsageError::UnexpectedArgument("--manifest".into())),
        ),
    ]);
}

#[test]
fn parse_reuse_report_pins_both_ends_or_selects_the_worktree() {
    use crate::reuse_report::Mode;
    for (args, mode) in [
        (&["a..b"][..], Mode::Range("a".into(), "b".into())),
        (
            &["--require", "abc1234", "deadbeef"][..],
            Mode::Require("abc1234".into(), "deadbeef".into()),
        ),
        (
            &["--worktree", "origin/main"][..],
            Mode::Worktree("origin/main".into()),
        ),
        (&["--worktree"][..], Mode::Worktree("HEAD".into())),
        (&["--self-test"][..], Mode::SelfTest),
    ] {
        assert_eq!(
            parse(
                std::iter::once("reuse-report")
                    .chain(args.iter().copied())
                    .map(OsString::from)
            ),
            Ok(Task::ReuseReport(mode))
        );
    }
}

#[test]
fn parse_reuse_report_rejects_ambiguous_ranges_and_extra_options() {
    for (args, error) in [
        (&["--require"][..], UsageError::MissingRange),
        (&["--require", "base"][..], UsageError::MissingRange),
        (
            &["--require", "base", "--bad"][..],
            UsageError::UnexpectedArgument("--bad".into()),
        ),
        (
            &["--require", "base", "head", "record.md"][..],
            UsageError::UnexpectedArgument("record.md".into()),
        ),
    ] {
        assert_eq!(
            parse(
                std::iter::once("reuse-report")
                    .chain(args.iter().copied())
                    .map(OsString::from)
            ),
            Err(error)
        );
    }
    for bad in ["a", "..b", "a..", "a...b", "a..b..c", "--bad..b"] {
        assert_eq!(
            parse(["reuse-report", bad].into_iter().map(OsString::from)),
            Err(UsageError::UnexpectedArgument(bad.into()))
        );
    }
    for option in ["--self-test", "--worktree", "a..b"] {
        assert_eq!(
            parse(
                ["reuse-report", option, "--extra"]
                    .into_iter()
                    .map(OsString::from)
            ),
            Err(UsageError::UnexpectedArgument("--extra".into()))
        );
    }
}

#[test]
fn parse_routes_each_inventory_mode() {
    use crate::inventory::Mode;

    let inventory = |mode| Ok(Task::Inventory(mode));
    parses([
        (&["inventory"], inventory(Mode::Check { base: None })),
        (
            &["inventory", "--base", "HEAD^1"],
            inventory(Mode::Check {
                base: Some("HEAD^1".into()),
            }),
        ),
        (&["inventory", "--self-test"], inventory(Mode::SelfTest)),
        (&["inventory", "update"], inventory(Mode::Update)),
    ]);
}

#[test]
fn parse_rejects_inventory_arguments_it_does_not_know() {
    let unexpected = |argument: &str| Err(UsageError::UnexpectedArgument(argument.into()));
    parses([
        (&["inventory", "--base"], Err(UsageError::MissingBase)),
        (
            &["inventory", "--base", "--self-test"],
            Err(UsageError::MissingBase),
        ),
        (&["inventory", "--report", "a.xml"], unexpected("--report")),
        (
            &["inventory", "--base", "a", "--base", "b"],
            unexpected("--base"),
        ),
        (
            &["inventory", "update", "--self-test"],
            unexpected("--self-test"),
        ),
        (
            &["inventory", "--base", "a", "update"],
            unexpected("update"),
        ),
    ]);
}
