// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-wipe --self-test`: runs the gate end to end, through the same
//! harness crate, builds, assembly search and profile comparison as the
//! check, first on the clean harness, which must pass, then on each planted
//! regression, which must fail on every target the gate runs on here with
//! what was planted: `wipe` not inlined, too few zero stores, a control
//! whose stores survive, and a harness built under another profile. On the
//! first installed target it runs the binary probes (`binary`), including
//! cross-crate LTO, dependency errors, opaque flags and per-package profile
//! overrides. It checks `Tools::check_config` against a planted
//! `.cargo/config.toml` that sets the release profile, and runs
//! `check-wipe` itself as a child process: once with `CARGO_HOME` holding a
//! `config.toml` that sets `[profile.release]`, which must be refused
//! before anything is built, and once with
//! `CARGO_PROFILE_RELEASE_OPT_LEVEL=1` in the environment, which must pass
//! on every installed target with `opt-level 3`.

use std::io::Write;
use std::path::Path;

use super::{
    CHECK, HARNESS_SOURCE, Tools, capture::OVERRIDES_PROFILE, check_targets, installed_targets,
};
use crate::Error;
use crate::fixture::{expect_exit, fresh_dir, remove_dir, write_file, xtask_command};
use crate::metadata::Workspace;

mod binary;

/// One planted regression: the harness source and profile, and what each
/// target's failure must say.
pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) source: String,
    pub(super) profile: String,
    pub(super) says: &'static str,
}

/// The cases, from the clean harness and `profile`.
pub(super) fn cases(profile: &str) -> Vec<Case> {
    let plant = |from: &str, to: &str| HARNESS_SOURCE.replacen(from, to, 1);
    vec![
        Case {
            name: "wipe called through a pointer, not inlined",
            source: plant(
                "let mut buffer = [fill; 64];\nironafs_os::wipe(&mut buffer);\n}",
                "let mut buffer = [fill; 64];\n\
                 let wipe: fn(&mut [u8]) = core::hint::black_box(ironafs_os::wipe);\n\
                 wipe(&mut buffer);\n}",
            ),
            profile: profile.to_owned(),
            says: "refers to ironafs-os, so `wipe` is not inlined there",
        },
        Case {
            name: "half the buffer wiped",
            source: plant(
                "ironafs_os::wipe(&mut buffer);\nbuffer.iter()",
                "ironafs_os::wipe(buffer.get_mut(..32).unwrap_or_default());\nbuffer.iter()",
            ),
            profile: profile.to_owned(),
            says: "zero byte stores for a buffer of 64 bytes",
        },
        Case {
            name: "the control's stores kept",
            source: plant(
                "core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);\n}",
                "core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);\n\
                 core::hint::black_box(&buffer);\n}",
            ),
            profile: profile.to_owned(),
            says: "the control `plain_dead`",
        },
        Case {
            // A key the workspace's release table does not set; if it ever
            // does, the harness fails to build and this case says so.
            name: "the harness built under another profile",
            source: HARNESS_SOURCE.to_owned(),
            profile: format!("{}\ncodegen-units = 7\n", profile.trim_end()),
            says: "is not built under the shipping profile",
        },
    ]
}

/// Whether `violations` hold, for every one of `targets`, a failure of that
/// target that says `says`.
pub(super) fn as_planted(violations: &[String], targets: &[&str], says: &str) -> bool {
    targets.iter().all(|target| {
        violations.iter().any(|violation| {
            violation.starts_with(&format!("{target}: ")) && violation.contains(says)
        })
    })
}

/// Runs the clean case and every planted case.
///
/// # Errors
///
/// Returns the first case that did not end as it should, or why the gate
/// could not run.
pub(super) fn run(
    tools: &Tools,
    workspace: &Workspace,
    crate_dir: &Path,
    profile: &str,
    output: &mut impl Write,
) -> Result<(), Error> {
    let targets = installed_targets(tools);
    let Some(target) = targets.first() else {
        return Err(failure(
            "the clean harness",
            &["no Linux target's standard library is installed: nothing ran".to_owned()],
        ));
    };
    let dir = fresh_dir(&workspace.target_dir, CHECK)?;
    let result = run_in(
        tools,
        &workspace.root,
        crate_dir,
        profile,
        &targets,
        &dir,
        output,
    )
    .and_then(|()| binary::run(tools, &dir.join("binary-fixtures"), target, output))
    .and_then(|()| config_override(tools, &dir.join("config-override"), output))
    .and_then(|()| command_cases(tools, &workspace.root, &targets, &dir.join("command"), output))
    .and_then(|()| say(
        output,
        "check-wipe --self-test: the clean harness passed and every planted case failed as planted",
    ));
    remove_dir(&dir)?;
    result
}

fn run_in(
    tools: &Tools,
    root: &Path,
    crate_dir: &Path,
    profile: &str,
    targets: &[&str],
    dir: &Path,
    output: &mut impl Write,
) -> Result<(), Error> {
    let mut log = Vec::new();
    match check_targets(
        tools,
        root,
        crate_dir,
        profile,
        HARNESS_SOURCE,
        &dir.join("clean"),
        &mut log,
    ) {
        Ok(()) => say(output, "passed: the clean harness")?,
        Err(Error::Rules { violations, .. }) => {
            return Err(failure("the clean harness", &violations));
        }
        Err(error) => return Err(error),
    }
    for (index, case) in cases(profile).into_iter().enumerate() {
        let mut log = Vec::new();
        let found = check_targets(
            tools,
            root,
            crate_dir,
            &case.profile,
            &case.source,
            &dir.join(format!("case-{index}")),
            &mut log,
        );
        match found {
            Err(Error::Rules { violations, .. }) if as_planted(&violations, targets, case.says) => {
                say(
                    output,
                    &format!("failed as planted on {}: {}", targets.join(", "), case.name),
                )?;
            }
            Err(Error::Rules { violations, .. }) => return Err(failure(case.name, &violations)),
            Ok(()) => return Err(failure(case.name, &[])),
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn say(output: &mut impl Write, line: &str) -> Result<(), Error> {
    writeln!(output, "{line}").map_err(Error::io("report check-wipe --self-test"))
}

/// Plants, in `dir`, a cargo configuration that sets the release profile,
/// and proves it refused. `run` has found every other configuration the
/// gate's builds read clean, so the planted line is the only refusal.
fn config_override(tools: &Tools, dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let file = dir.join(".cargo").join("config.toml");
    write_file(&file, "[profile.release]\nopt-level = 1\n")?;
    binary::expect_refusal(
        "a cargo configuration that sets the release profile",
        tools.check_config([dir]),
        &format!("{}:1: names `profile`, {OVERRIDES_PROFILE}", file.display()),
        output,
    )
}

/// Runs `check-wipe` itself as a child process twice: once with `CARGO_HOME`
/// holding a `config.toml` that sets `[profile.release]`, expecting refusal
/// before anything is built, and once with
/// `CARGO_PROFILE_RELEASE_OPT_LEVEL=1` in the child's environment, expecting
/// success with `opt-level 3` reported for every installed target. The
/// second keeps the Cargo home that `tools` resolved, since a relative one
/// would lead elsewhere from `root`.
fn command_cases(
    tools: &Tools,
    root: &Path,
    targets: &[&str],
    dir: &Path,
    output: &mut impl Write,
) -> Result<(), Error> {
    let home = dir.join("cargo-home");
    let file = home.join("config.toml");
    write_file(&file, "[profile.release]\nopt-level = 1\n")?;
    let case = "check-wipe with CARGO_HOME setting the release profile";
    let expected = format!("{}:1: names `profile`, {OVERRIDES_PROFILE}", file.display());
    let refused = xtask_command(root, &[CHECK])?
        .env("CARGO_HOME", &home)
        .output()
        .map_err(Error::io("run xtask check-wipe"))?;
    expect_exit(CHECK, case, &refused, 1, &expected)?;
    if !refused.stdout.is_empty() {
        let shown = String::from_utf8_lossy(&refused.stdout).into_owned();
        return Err(failure(case, &[shown]));
    }
    say(output, &format!("failed as planted: {case} ({expected})"))?;

    let case = "check-wipe with CARGO_PROFILE_RELEASE_OPT_LEVEL=1 in the environment";
    let ran = xtask_command(root, &[CHECK])?
        .env("CARGO_HOME", &tools.cargo_home)
        .env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "1")
        .output()
        .map_err(Error::io("run xtask check-wipe"))?;
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let passed = ran.status.code() == Some(0)
        && targets.iter().all(|target| {
            stdout.lines().any(|line| {
                line.starts_with(&format!("{target}: passed: ")) && line.contains("opt-level 3")
            })
        });
    if !passed {
        let mut found = vec![ran.status.to_string(), stdout.into_owned()];
        let stderr = String::from_utf8_lossy(&ran.stderr);
        if !stderr.is_empty() {
            found.push(stderr.into_owned());
        }
        return Err(failure(case, &found));
    }
    say(
        output,
        &format!("passed on {}: {case} (opt-level 3)", targets.join(", ")),
    )
}

fn failure(case: &'static str, found: &[String]) -> Error {
    Error::self_test(CHECK, case, found.to_vec())
}
