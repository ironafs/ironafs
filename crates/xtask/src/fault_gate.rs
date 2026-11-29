// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-fault`: the merge evidence of the feature `fault` and its one
//! gate in `ironafs-disk` (ADR 0004, C4, point 3; test strategy, S4).
//!
//! Its stages run in order, each only after the one before it passed:
//!
//! 1. **The text stage and the member binding.** In its gate-only phase
//!    the package is exactly six files, each equal to the text this check
//!    holds, read without following a link; and the one workspace member
//!    Cargo calls `ironafs-disk` is that directory, its manifest and its
//!    one library target.
//! 2. **The host stage.** No build or proc-macro dependency path reaches
//!    the disk, so no host unit of it exists; one that does is MISSING.
//!    A diagnostic, with no credit, says which binary reaches the disk in
//!    the graph.
//! 3. **Builds A, B and C.** Each is one nextest command that builds the
//!    disk's library as a test and runs one test: A without default
//!    features, B as it is, C with `fault`. The build receipt (Cargo's
//!    messages, the recorded rustc invocations and the dep-info file)
//!    shows that only C compiled `entry.rs` with the fault cfg. The run
//!    receipt (the held runner, nextest's `PASS` and libtest's lines) is
//!    required, and is credited only as a reported result: a loader
//!    variable or a committed `[env]` table could interpose on the test
//!    process and leave it valid, so the runtime half of C4, point 3, is
//!    not shown here.
//! 4. **The release stage.** A fixture below the repository root, whose
//!    root manifest is the repository's, byte for byte, and whose disk is
//!    the bound member's files, is built in release three times, in an
//!    environment built from empty: the clean build must succeed, and both
//!    a Cargo selection of `fault` and a raw `feature="fault"` cfg must
//!    fail with the guard's error, at its line in `entry.rs`. The committed
//!    configuration applies as Cargo resolves it there. A Cargo
//!    configuration file in an ancestor of the fixture other than the
//!    root's is MISSING: it could mask the committed one.
//!
//! It exits 0 when every stage passed, 1 when one refused, and 2 (MISSING)
//! when it could not run: on Windows, where its dep-info receipt has no
//! native control; in another checkout than the one its xtask was built
//! from; with a nextest other than the pinned release; with a
//! host path to the disk; or with a configuration file outside the commit
//! on the fixture's path. `--self-test` runs the same stages on planted
//! copies (`docs/workflow.md` §3b).

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::capture::{self, Session};
use crate::metadata::{self, Workspace};
use crate::os::pin;
use crate::pure::first_error;
use crate::wipe::capture::{Tools, canonical};
use crate::{Command, Error};

use witness::{Build, Expect};

mod depinfo;
mod held;
mod host;
mod private_dir;
mod release;
mod self_test;
mod witness;

#[cfg(test)]
mod tests;

const CHECK: &str = "check-fault";

/// The nextest release the witness runs need: the one CI installs, which
/// a unit test reads from the workflow.
pub(crate) const NEXTEST_RELEASE: &str = "0.9.151";

/// The line of a Windows host, where the dep-info receipt has no native
/// control.
pub(crate) const WINDOWS_MISSING: &str = "MISSING: check-fault is not supported on Windows: no \
                                           native control of the dep-info receipt (#243)";

/// The disk's package name.
const DISK: &str = "ironafs-disk";

/// The stage a run stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Tools,
    Text,
    Host,
    Witness(Build),
    Release,
}

impl Stage {
    fn name(self) -> String {
        match self {
            Self::Tools => "tools".to_owned(),
            Self::Text => "text stage".to_owned(),
            Self::Host => "host stage".to_owned(),
            Self::Witness(build) => format!("build {}", build.name()),
            Self::Release => "release stage".to_owned(),
        }
    }
}

/// Why a run stopped: the stage, whether it could not run (MISSING) or
/// refused, what it found, and, for the release stage, the runs it made.
#[derive(Debug)]
pub(crate) struct Refused {
    pub(crate) stage: Stage,
    pub(crate) missing: bool,
    pub(crate) problems: Vec<String>,
    pub(crate) runs: Vec<&'static str>,
}

impl Refused {
    fn new(stage: Stage, problem: impl Into<String>) -> Self {
        Self {
            stage,
            missing: false,
            problems: vec![problem.into()],
            runs: Vec::new(),
        }
    }

    fn missing(stage: Stage, problem: impl Into<String>) -> Self {
        Self {
            missing: true,
            ..Self::new(stage, problem)
        }
    }

    /// The I/O or tool failure behind a stage, as its refusal.
    fn error(stage: Stage, error: &Error) -> Self {
        match error {
            Error::Missing(line) => Self::missing(stage, line.clone()),
            Error::Rules { violations, .. } => Self {
                problems: violations.clone(),
                ..Self::new(stage, String::new())
            },
            // A tool or input the stage needs could not be run or read:
            // it verified nothing.
            error => Self::missing(stage, error.to_string()),
        }
    }

    fn into_error(self) -> Error {
        let stage = self.stage.name();
        if self.missing {
            let line = self.problems.join("; ");
            if line.starts_with("MISSING:") {
                Error::Missing(line)
            } else {
                Error::Missing(format!("MISSING: {CHECK}: {stage}: {line}"))
            }
        } else {
            Error::Rules {
                check: CHECK,
                violations: self
                    .problems
                    .into_iter()
                    .map(|problem| format!("{stage}: {problem}"))
                    .collect(),
            }
        }
    }
}

/// What every stage of one run shares: the pinned tools, the host, the
/// pinned nextest, and the environment the run inherits.
pub(crate) struct Context {
    pub(crate) tools: Tools,
    pub(crate) host: String,
    pub(crate) nextest: PathBuf,
    /// The environment the run's processes would otherwise read: the
    /// caller's, unless a plant gives another.
    pub(crate) inherited: Vec<(OsString, OsString)>,
}

/// How one run of the judge is set: the production run's, or a plant's.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// The text stage's comparison is bypassed, in the self-test only, so
    /// that a later stage is the one shown to refuse.
    pub(crate) skip_text: bool,
    /// The nextest configuration builds A, B and C read.
    pub(crate) nextest_toml: String,
    /// Run the release stage alone, after the member binding.
    pub(crate) release_only: bool,
    /// The environment the run inherits, if not the context's.
    pub(crate) inherited: Option<Vec<(OsString, OsString)>>,
    /// The environment the release stage alone inherits, if not the run's.
    pub(crate) release_inherited: Option<Vec<(OsString, OsString)>>,
}

impl Options {
    pub(crate) fn production() -> Self {
        Self {
            skip_text: false,
            nextest_toml: held::NEXTEST_TOML.to_owned(),
            release_only: false,
            inherited: None,
            release_inherited: None,
        }
    }
}

/// The member Cargo selected as the disk, bound to its directory.
pub(crate) struct Bound {
    pub(crate) id: String,
    /// Its directory, canonical.
    pub(crate) dir: PathBuf,
    /// Its files as the inventory read them.
    pub(crate) files: Vec<(String, Vec<u8>)>,
    /// The all-features graph of the workspace.
    pub(crate) workspace: Workspace,
}

/// Runs the check on this repository, or with `self_test` proves on
/// planted copies that each stage refuses what it must.
///
/// # Errors
///
/// Returns the stage's refusal, MISSING (exit 2) when the check could not
/// run, or a self-test case that did not end as planted.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let here = std::env::current_dir()
        .map_err(|error| Error::Missing(format!("MISSING: {CHECK}: cannot run: {error}")))?;
    run_in(self_test, &here, output)
}

/// [`run`], invoked in the directory `here`.
fn run_in(self_test: bool, here: &Path, output: &mut impl Write) -> Result<(), Error> {
    if cfg!(windows) {
        return Err(Error::Missing(WINDOWS_MISSING.to_owned()));
    }
    let cannot_run = |error: Error| match error {
        Error::Missing(_) | Error::Rules { .. } | Error::SelfTest { .. } => error,
        error => Error::Missing(format!("MISSING: {CHECK}: cannot run: {error}")),
    };
    let root = checkout_root().map_err(cannot_run)?;
    let invoked = invoked_checkout(here).map_err(cannot_run)?;
    if invoked != root {
        return Err(Error::Missing(format!(
            "MISSING: {CHECK}: this xtask was built from the checkout {}, but it was invoked in \
             the checkout {}: its evidence would be the other checkout's",
            root.display(),
            invoked.display()
        )));
    }
    let context = Context::resolve(&root).map_err(tools_missing)?;
    if self_test {
        return self_test::run(&context, &root, output).map_err(cannot_run);
    }
    let report = judge(&context, &root, &Options::production()).map_err(Refused::into_error)?;
    for line in report {
        writeln!(output, "{line}").map_err(Error::io("report check-fault"))?;
    }
    Ok(())
}

/// The checkout this xtask was built from, the directory two above its
/// own manifest's, found without reading any member's manifest: the text
/// stage compares the package before the pinned `cargo metadata` run
/// resolves the workspace.
///
/// # Errors
///
/// Returns an error if the directory cannot be resolved.
fn checkout_root() -> Result<PathBuf, Error> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or(Error::UnexpectedOutput("the xtask manifest directory"))?;
    canonical(root)
}

/// The checkout an invocation in `here` runs in, as the aggregate's other
/// checks find it through Cargo's lookup from the working directory: the
/// nearest directory, from `here` up, that holds `.git` and a `Cargo.toml`
/// with a `[workspace]` table, canonical. No member's manifest is read.
///
/// # Errors
///
/// Returns MISSING if no directory from `here` up is one, or if one cannot
/// be read.
fn invoked_checkout(here: &Path) -> Result<PathBuf, Error> {
    let here = canonical(here)?;
    for dir in here.ancestors() {
        let manifest = dir.join("Cargo.toml");
        let text = match fs::read_to_string(&manifest) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(Error::Missing(format!(
                    "MISSING: {CHECK}: {} cannot be read: {error}",
                    manifest.display()
                )));
            }
        };
        if text.lines().any(|line| line.trim() == "[workspace]")
            && fs::symlink_metadata(dir.join(".git")).is_ok()
        {
            return Ok(dir.to_path_buf());
        }
    }
    Err(Error::Missing(format!(
        "MISSING: {CHECK}: {} is in no checkout: no directory from it up holds .git and a \
         workspace Cargo.toml",
        here.display()
    )))
}

/// A failure to resolve the pinned tools, as this check's MISSING: no
/// stage ran. The shared resolver refuses in check-wipe's name.
fn tools_missing(error: Error) -> Error {
    match error {
        Error::Missing(_) => error,
        Error::Rules { violations, .. } => Error::Missing(format!(
            "MISSING: {CHECK}: the pinned tools cannot be used: {}",
            violations.join("; ")
        )),
        error => Error::Missing(format!(
            "MISSING: {CHECK}: the pinned tools cannot be resolved: {error}"
        )),
    }
}

impl Context {
    /// Resolves the pinned tools from `root`, the host triple, and the
    /// pinned nextest.
    ///
    /// # Errors
    ///
    /// Returns MISSING if nextest is not the pinned release, or an error if
    /// a tool cannot be resolved.
    pub(crate) fn resolve(root: &Path) -> Result<Self, Error> {
        let tools = Tools::resolve(root)?;
        let verbose = pin::verbose_version(root, &tools.pinned.rustc)?;
        let host = verbose
            .lines()
            .find_map(|line| line.strip_prefix("host: "))
            .ok_or(Error::UnexpectedOutput("pinned rustc host"))?
            .to_owned();
        let inherited: Vec<_> = std::env::vars_os().collect();
        let nextest = resolve_nextest(&tools, root, &inherited)?;
        Ok(Self {
            tools,
            host,
            nextest,
            inherited,
        })
    }
}

/// The first `cargo-nextest` on `PATH`, canonical, if its `release:` line
/// is `NEXTEST_RELEASE`.
fn resolve_nextest(
    tools: &Tools,
    root: &Path,
    inherited: &[(OsString, OsString)],
) -> Result<PathBuf, Error> {
    let name = format!("cargo-nextest{}", std::env::consts::EXE_SUFFIX);
    let path = inherited
        .iter()
        .find(|(key, _)| key == "PATH")
        .map_or_else(OsString::new, |(_, value)| value.clone());
    let found = std::env::split_paths(&path)
        .map(|dir| dir.join(&name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            Error::Missing(format!(
                "MISSING: {CHECK}: no {name} on PATH: the witness runs need nextest \
                 {NEXTEST_RELEASE}"
            ))
        })?;
    let nextest = canonical(&found)?;
    let mut command = Command::new(&nextest);
    command.current_dir(root).args(["nextest", "--version"]);
    witness_environment(&mut command, tools, inherited);
    let output = command.output().map_err(|error| {
        Error::Missing(format!(
            "MISSING: {CHECK}: {} nextest --version cannot be run: {error}",
            nextest.display()
        ))
    })?;
    nextest_release_problem(output.status.success(), &output.stdout, &nextest)
        .map_or(Ok(nextest), |problem| {
            Err(Error::Missing(format!("MISSING: {CHECK}: {problem}")))
        })
}

/// Why nextest's `--version` run is not the pinned release, if it is not:
/// it must succeed and write UTF-8 with the pinned `release:` line.
pub(crate) fn nextest_release_problem(success: bool, stdout: &[u8], path: &Path) -> Option<String> {
    if !success {
        return Some(format!("{} nextest --version failed", path.display()));
    }
    let Ok(version) = std::str::from_utf8(stdout) else {
        return Some(format!(
            "{} nextest --version wrote output that is not UTF-8",
            path.display()
        ));
    };
    match pin::release(version) {
        Some(release) if release == NEXTEST_RELEASE => None,
        Some(release) => Some(format!(
            "{} reports release {release}, not the pinned {NEXTEST_RELEASE}: the witness runs \
             use only the pinned nextest",
            path.display()
        )),
        None => Some(format!(
            "{} reports no release: the witness runs need nextest {NEXTEST_RELEASE}",
            path.display()
        )),
    }
}

/// The environment of the nextest commands: the pinned Cargo and rustc,
/// no wrapper but the recording one the caller adds, no variable that
/// changes the compiler or its flags, no nextest variable and no
/// configured target runner.
fn witness_environment(command: &mut Command, tools: &Tools, inherited: &[(OsString, OsString)]) {
    command.env_clear();
    for (key, value) in inherited {
        let name = key.to_string_lossy();
        let runner = name.starts_with("CARGO_TARGET_") && name.ends_with("_RUNNER");
        if !name.starts_with("NEXTEST_") && !runner {
            command.env(key, value);
        }
    }
    pin::pin_cargo(command, &tools.pinned);
    command
        .env("CARGO", &tools.cargo)
        .env("CARGO_ENCODED_RUSTFLAGS", "")
        .env("CARGO_INCREMENTAL", "0");
}

/// The judge: each stage in order on the workspace at `root`; returns the
/// report, or where it stopped.
///
/// # Errors
///
/// Returns the stage it stopped at, with what it found.
pub(crate) fn judge(
    context: &Context,
    root: &Path,
    options: &Options,
) -> Result<Vec<String>, Refused> {
    let inherited = options.inherited.as_deref().unwrap_or(&context.inherited);
    let bound = text_stage(context, root, options.skip_text, inherited)?;
    let mut report = Vec::new();
    if !options.release_only {
        report.extend(host::stage(&bound)?);
        report.extend(witness_stage(context, root, &bound, options, inherited)?);
    }
    let release_inherited = options.release_inherited.as_deref().unwrap_or(inherited);
    report.extend(release::stage(context, root, &bound, release_inherited)?);
    if options.release_only {
        return Ok(report);
    }
    report.push(format!(
        "{CHECK}: passed: the text stage and the member binding, the host stage, builds A, B \
         and C (their build receipts and dep-info as evidence; their witness transcripts as \
         reported results only, so the runtime half of ADR 0004, C4, point 3, stays pending), \
         and the release stage"
    ));
    Ok(report)
}

/// `cargo metadata` with every feature on, run by the pinned Cargo at
/// `root`, its lock held fixed.
fn workspace_metadata(
    context: &Context,
    root: &Path,
    inherited: &[(OsString, OsString)],
) -> Result<Workspace, Error> {
    let mut command = Command::new(&context.tools.cargo);
    command.current_dir(root).args([
        "metadata",
        "--format-version",
        "1",
        "--all-features",
        "--locked",
        "--offline",
    ]);
    command.env_clear().envs(inherited.iter().cloned());
    pin::pin_cargo(&mut command, &context.tools.pinned);
    let output = command.output().map_err(Error::io("cargo metadata"))?;
    if !output.status.success() {
        return Err(Error::Rules {
            check: CHECK,
            violations: vec![format!(
                "cargo metadata failed: {}",
                first_error(&output.stderr)
            )],
        });
    }
    let text =
        String::from_utf8(output.stdout).map_err(|_| Error::UnexpectedOutput("cargo metadata"))?;
    metadata::parse_workspace(&text)
}

/// Stage 1: the package is the six held files, read without following a
/// link, and the member Cargo selected by the name `ironafs-disk` is
/// that directory, its manifest and its one library target.
fn text_stage(
    context: &Context,
    root: &Path,
    skip_text: bool,
    inherited: &[(OsString, OsString)],
) -> Result<Bound, Refused> {
    let stage = Stage::Text;
    let dir = root.join(held::DIR);
    if fs::symlink_metadata(&dir).is_err() {
        return Err(Refused::missing(
            stage,
            format!(
                "{} does not exist: there is no fault feature to check",
                held::DIR
            ),
        ));
    }
    let files =
        crate::bans::canary::files_under(root, held::DIR).map_err(|e| Refused::error(stage, &e))?;
    if !skip_text {
        let found =
            crate::bans::canary::differences(held::DIR, CHECK, "hold", &held::FILES, &files);
        if !found.is_empty() {
            return Err(Refused {
                problems: found,
                ..Refused::new(stage, String::new())
            });
        }
    }
    let workspace =
        workspace_metadata(context, root, inherited).map_err(|e| Refused::error(stage, &e))?;
    let id = bind(&workspace, &dir).map_err(|problem| Refused::new(stage, problem))?;
    let dir = canonical(&dir).map_err(|e| Refused::error(stage, &e))?;
    Ok(Bound {
        id,
        dir,
        files,
        workspace,
    })
}

/// The member named `ironafs-disk`, if it is the one at `dir`, with its
/// manifest there and one library target whose source is its
/// `src/lib.rs`; its package id.
///
/// # Errors
///
/// Returns what does not bind.
pub(crate) fn bind(workspace: &Workspace, dir: &Path) -> Result<String, String> {
    let named: Vec<_> = workspace
        .members
        .iter()
        .filter(|member| member.name == DISK)
        .collect();
    let [member] = named.as_slice() else {
        return Err(format!(
            "{} workspace members are named {DISK}, not one",
            named.len()
        ));
    };
    let inventoried = fs::canonicalize(dir).ok();
    if fs::canonicalize(&member.dir).ok() != inventoried || inventoried.is_none() {
        return Err(format!(
            "the member named {DISK} is at {}, not {}: the package is checked there",
            member.dir.display(),
            held::DIR
        ));
    }
    // Cargo's manifest path against the directory the inventory read, not
    // against the member's directory, which the reader derives from it.
    let manifest = inventoried
        .as_ref()
        .and_then(|dir| fs::canonicalize(dir.join("Cargo.toml")).ok());
    if manifest.is_none() || fs::canonicalize(&member.manifest_path).ok() != manifest {
        return Err(format!(
            "the member's manifest is {}, not the inventoried directory's Cargo.toml",
            member.manifest_path.display()
        ));
    }
    let lib = member.dir.join(held::LIB);
    match member.targets.as_slice() {
        [target] if target.kinds == ["lib"] && target.root == lib => Ok(member.id.clone()),
        _ => Err(format!(
            "the member's targets are not exactly one lib whose source is {}",
            held::LIB
        )),
    }
}

/// Stage 3: builds A, B and C, each built and run by one nextest command,
/// with their build and run receipts; then their settings compared.
fn witness_stage(
    context: &Context,
    root: &Path,
    bound: &Bound,
    options: &Options,
    inherited: &[(OsString, OsString)],
) -> Result<Vec<String>, Refused> {
    let private = private_dir::make(
        root,
        &["target", "xtask-self-test"],
        &format!("check-fault-witness-{}", std::process::id()),
        private_dir::Parent::Protected,
    )
    .map_err(|problem| {
        Refused::missing(
            Stage::Tools,
            format!("MISSING: the witness stage's private directory cannot be used: {problem}"),
        )
    })?;
    let result = witness_runs(context, root, bound, options, inherited, private.path());
    let removed = private.remove();
    let report = result?;
    removed.map_err(|problem| {
        Refused::missing(
            Stage::Tools,
            format!("MISSING: the witness stage's private directory cannot be removed: {problem}"),
        )
    })?;
    Ok(report)
}

fn witness_runs(
    context: &Context,
    root: &Path,
    bound: &Bound,
    options: &Options,
    inherited: &[(OsString, OsString)],
    private: &Path,
) -> Result<Vec<String>, Refused> {
    let tools_error = |e: Error| Refused::error(Stage::Tools, &e);
    let private = canonical(private).map_err(tools_error)?;
    let nextest_toml = private.join("nextest.toml");
    let runner = private.join("runner.sh");
    crate::fixture::write_file(&nextest_toml, &options.nextest_toml).map_err(tools_error)?;
    crate::fixture::write_file(&runner, held::RUNNER).map_err(tools_error)?;
    executable(&runner).map_err(tools_error)?;
    let mut report = Vec::new();
    let mut settings = Vec::new();
    for build in Build::ALL {
        let stage = Stage::Witness(build);
        let found = witness_build(
            context,
            root,
            bound,
            inherited,
            &private.join(build.name()),
            [&nextest_toml, &runner],
            build,
        )
        .map_err(|problem| match problem {
            Ok(problem) => Refused::new(stage, problem),
            Err(error) => Refused::error(stage, &error),
        })?;
        settings.push(found);
        report.push(format!(
            "build {}: passed: the disk compiled as a test with features {:?}, its dep-info \
             listing {} source files; its witness {} reported passed (a reported result only)",
            build.name(),
            witness_features(build),
            build.sources().len(),
            build.test()
        ));
    }
    if let [a, b, c] = settings.as_slice() {
        witness::same_settings(a, b, c)
            .map_err(|problem| Refused::new(Stage::Witness(Build::C), problem))?;
    }
    report.push(
        "builds A, B and C: the same settings, C differing only by --cfg feature=\"fault\""
            .to_owned(),
    );
    Ok(report)
}

fn witness_features(build: Build) -> Vec<&'static str> {
    if build == Build::C {
        vec!["fault"]
    } else {
        Vec::new()
    }
}

/// Makes `path` executable by its owner.
#[cfg(unix)]
fn executable(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(Error::path_io("make the held runner executable", path))
}

/// The held runner is a shell script: there is none on Windows, where
/// the check does not run.
#[cfg(not(unix))]
fn executable(_path: &Path) -> Result<(), Error> {
    Err(Error::Missing(WINDOWS_MISSING.to_owned()))
}

/// One witness build: runs it and judges both receipts. A refusal is
/// `Err(Ok(problem))`; a failure to run is `Err(Err(error))`.
fn witness_build(
    context: &Context,
    root: &Path,
    bound: &Bound,
    inherited: &[(OsString, OsString)],
    dir: &Path,
    [nextest_toml, runner]: [&Path; 2],
    build: Build,
) -> Result<Vec<String>, Result<String, Error>> {
    let target = dir.join("target");
    let build_dir = dir.join("build");
    for path in [&target, &build_dir] {
        fs::create_dir_all(path)
            .map_err(Error::path_io("create a witness directory", path))
            .map_err(Err)?;
    }
    let build_dir = canonical(&build_dir).map_err(Err)?;
    let session = Session::create(
        &build_dir,
        &context.tools.pinned.rustc,
        capture::EVERY,
        &context.host,
    )
    .map_err(Err)?;
    let mut command = Command::new(&context.nextest);
    command.current_dir(root);
    witness_environment(&mut command, &context.tools, inherited);
    command
        .env("RUSTC_WRAPPER", &context.tools.wrapper)
        .env(capture::SESSION_ENV, &session.dir)
        .args([
            "nextest",
            "run",
            "--locked",
            "--offline",
            "--color",
            "never",
        ])
        .args(["--target", &context.host, "-p", DISK, "--lib"])
        .args(build.flag())
        .args(["--cargo-profile", "test", "--cargo-message-format", "json"])
        .arg("--config-file")
        .arg(nextest_toml)
        .args(["--user-config-file", "none", "-P", "default", "--config"])
        .arg(format!(
            "target.{}.runner=\"{}\"",
            context.host,
            runner.display()
        ))
        .args(["--retries", "0", "--no-tests", "fail", "--success-output"])
        .args(["immediate", "-E"])
        .arg(format!("test(=gate::tests::{})", build.test()));
    crate::bans::isolated_build(&mut command, &target).map_err(Err)?;
    command.env("CARGO_BUILD_BUILD_DIR", &build_dir);
    let output = command
        .output()
        .map_err(Error::io("run cargo-nextest"))
        .map_err(Err)?;
    let records = session.records().map_err(Err)?;
    let artifact = witness::stream(&output.stdout).map_err(|problem| {
        if output.status.success() {
            Ok(problem)
        } else {
            let compilations = records
                .iter()
                .filter(|record| {
                    record
                        .split_first()
                        .is_none_or(|(_, argv)| !witness::is_probe(argv, &context.host))
                })
                .count();
            Ok(format!(
                "{problem} (nextest exited {:?}, {compilations} compilations recorded: {})",
                output.status.code(),
                first_error(&output.stderr)
            ))
        }
    })?;
    let lib_source = bound.dir.join(held::LIB);
    let compilation = witness::compilation(&records, &context.host, &lib_source).map_err(Ok)?;
    let expect = Expect {
        package_id: &bound.id,
        member_dir: &bound.dir,
        build_dir: &build_dir,
    };
    witness::artifact(&artifact, build, &expect, &compilation).map_err(Ok)?;
    outputs_in_build_dir(&expect, &compilation)?;
    dep_info(&expect, &compilation, build)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    witness::run_receipt(&stderr, output.status.code(), build, runner, &context.host)
        .map_err(Ok)?;
    Ok(compilation.settings)
}

/// A witness file check's stop: `Ok` a refusal, `Err` a check that could
/// not inspect (MISSING) or run.
type Stop = Result<String, Error>;

/// A file that could not be inspected: MISSING, unless it does not exist,
/// which is `absent`'s refusal.
fn inspected(error: &std::io::Error, absent: String, what: &str) -> Stop {
    if error.kind() == std::io::ErrorKind::NotFound {
        Ok(absent)
    } else {
        Err(Error::Missing(format!(
            "MISSING: {CHECK}: {what} cannot be inspected: {error}"
        )))
    }
}

/// The executable and the dep-info file are each a regular file inside
/// the build directory, canonical, and the only files of their names
/// there; a directory or entry that cannot be read is MISSING.
fn outputs_in_build_dir(
    expect: &Expect<'_>,
    compilation: &witness::Compilation,
) -> Result<(), Stop> {
    let (executable, dep_info) = witness::outputs(compilation);
    for (what, path) in [("executable", &executable), ("dep-info file", &dep_info)] {
        let resolved = fs::canonicalize(path)
            .map_err(|error| inspected(&error, format!("the {what} does not exist"), what))?;
        if !resolved.starts_with(expect.build_dir) {
            return Err(Ok(format!(
                "the {what} is outside this build's build directory"
            )));
        }
        let kind = fs::symlink_metadata(&resolved)
            .map_err(|error| inspected(&error, format!("the {what} does not exist"), what))?;
        if !kind.is_file() {
            return Err(Ok(format!("the {what} is not a regular file")));
        }
        let name = path.file_name().unwrap_or_default();
        let count = files_named(expect.build_dir, name)
            .map_err(|problem| Err(Error::Missing(format!("MISSING: {CHECK}: {problem}"))))?;
        if count != 1 {
            return Err(Ok(format!(
                "{count} files in this build's build directory are named as the {what}"
            )));
        }
    }
    Ok(())
}

/// How many files below `dir`, links not followed, are named `name`.
///
/// # Errors
///
/// Returns which directory or entry could not be read.
fn files_named(dir: &Path, name: &std::ffi::OsStr) -> Result<usize, String> {
    let unreadable = |path: &Path| {
        format!(
            "the build directory cannot be inventoried at {}",
            path.display()
        )
    };
    let mut count = 0;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).map_err(|_| unreadable(&next))? {
            let entry = entry.map_err(|_| unreadable(&next))?;
            let path = entry.path();
            let kind = fs::symlink_metadata(&path).map_err(|_| unreadable(&path))?;
            if kind.is_dir() {
                pending.push(path);
            } else if entry.file_name() == name {
                count += 1;
            }
        }
    }
    Ok(count)
}

/// Item 6: the dep-info file, read by the closed reader; its resolved
/// prerequisites must be the bound member's source files of this build.
fn dep_info(
    expect: &Expect<'_>,
    compilation: &witness::Compilation,
    build: Build,
) -> Result<(), Stop> {
    let (executable, path) = witness::outputs(compilation);
    let text = fs::read_to_string(&path).map_err(|error| {
        inspected(
            &error,
            "the dep-info file does not exist".to_owned(),
            "the dep-info file",
        )
    })?;
    let (Some(d), Some(exe)) = (path.to_str(), executable.to_str()) else {
        return Err(Ok("the dep-info targets are not UTF-8".to_owned()));
    };
    let expected = |sources: Vec<&str>| -> Vec<String> {
        sources
            .iter()
            .map(|file| format!("{}/{file}", held::DIR))
            .collect()
    };
    let wanted = expected(build.sources());
    let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    let prerequisites = match depinfo::read(&text, [d, exe], &wanted) {
        Ok(prerequisites) => prerequisites,
        Err(problem) => {
            // The other side's file set, validated by the same reader: if the
            // file reads as that build's, `entry.rs`'s presence or absence is
            // the difference, named from the validated lists.
            let other = if build == Build::C {
                Build::A
            } else {
                Build::C
            };
            let other = expected(other.sources());
            let other: Vec<&str> = other.iter().map(String::as_str).collect();
            return Err(Ok(match depinfo::read(&text, [d, exe], &other) {
                Ok(_) if build == Build::C => {
                    "entry.rs is not a source input of build C".to_owned()
                }
                Ok(_) => format!("entry.rs is a source input of build {}", build.name()),
                Err(_) => problem,
            }));
        }
    };
    for prerequisite in prerequisites {
        let not_the_member = || {
            Ok(format!(
                "the dep-info prerequisite {prerequisite} is not the bound member's file"
            ))
        };
        let resolved = fs::canonicalize(compilation.cwd.join(&prerequisite)).map_err(|error| {
            inspected(
                &error,
                not_the_member().unwrap_or_default(),
                "a prerequisite",
            )
        })?;
        let relative = prerequisite
            .strip_prefix(&format!("{}/", held::DIR))
            .ok_or_else(not_the_member)?;
        let wanted = fs::canonicalize(expect.member_dir.join(relative)).map_err(|error| {
            inspected(
                &error,
                not_the_member().unwrap_or_default(),
                "a member file",
            )
        })?;
        if resolved != wanted {
            return Err(not_the_member());
        }
    }
    Ok(())
}
