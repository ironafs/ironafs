// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The release stage. A fixture below the repository root, under its
//! `target/` directory, with no `.cargo` directory of its own: its root
//! manifest is the repository's, byte for byte, its disk the bound
//! member's files, its `ironafs-cli` a binary `afs` with one normal
//! dependency on the disk, and its lock file a held text. Cargo, run in
//! it, reads the repository root's own configuration as an ancestor's, in
//! place. Three release builds of `afs`, each in an environment built from
//! empty, in order: the green must succeed, and the Cargo-selection red
//! and the raw-cfg red must each fail with the guard's error alone. The
//! stage stops at its first refused run, and removes the fixture after.
//!
//! What a passing stage shows is this, and no more: it observed the green
//! fixture build succeed and both specified red invocations fail with the
//! bound guard diagnostic, under the configuration Cargo actually resolved
//! for each run.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{Bound, Context, DISK, Refused, Stage, held};
use crate::capture::{self, Message};
use crate::json::Value;
use crate::metadata;
use crate::os::pin;
use crate::pure::first_error;
use crate::{Command, Error};

#[cfg(test)]
mod tests;

/// The fixture's binary member.
const CLI: &str = "ironafs-cli";

/// The Cargo subcommands the stage runs, each `--locked`: none generates
/// or updates a lock file.
const METADATA: &str = "metadata";
const BUILD: &str = "build";
#[cfg(test)]
pub(crate) const SUBCOMMANDS: [&str; 2] = [METADATA, BUILD];

/// The fixture binary's manifest: the workspace keys, one binary, one
/// normal path dependency on the disk, and the workspace lints.
pub(crate) const CLI_MANIFEST: &str = "[package]
name = \"ironafs-cli\"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true
autobins = false
autoexamples = false
autotests = false
autobenches = false

[[bin]]
name = \"afs\"
path = \"src/main.rs\"

[dependencies]
ironafs-disk = { path = \"../ironafs-disk\" }

[lints]
workspace = true
";

/// The fixture binary's source.
const CLI_MAIN: &str = "fn main() {}\n";

/// The raw-cfg red's flags: `--cfg` and `feature="fault"`, as Cargo's
/// encoded flag variable separates them.
const RAW_CFG: &str = "--cfg\u{1f}feature=\"fault\"";

/// One release run of the stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Run {
    Green,
    Selection,
    RawCfg,
}

impl Run {
    pub(crate) const ALL: [Self; 3] = [Self::Green, Self::Selection, Self::RawCfg];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Selection => "Cargo-selection red",
            Self::RawCfg => "raw-cfg red",
        }
    }
}

/// The fixture's identities, from its own metadata.
#[derive(Debug)]
pub(crate) struct Identities {
    pub(crate) disk: String,
    pub(crate) cli: String,
    /// The fixture's root, against which Cargo's relative span paths are
    /// read.
    pub(crate) fixture: PathBuf,
    /// The fixture disk's `entry.rs`, as Cargo names the disk's directory.
    pub(crate) entry: PathBuf,
}

/// The guard's line in the held `entry.rs`, from 1: the line of
/// `compile_error!`.
pub(crate) fn guard_line() -> Option<usize> {
    held::ENTRY_RS
        .lines()
        .position(|line| line.starts_with("compile_error!("))
        .map(|index| index + 1)
}

/// The guard's message, read from the held `entry.rs`: the string literal
/// of its `compile_error!`, with each line continuation joined as Rust
/// joins it.
pub(crate) fn guard_message() -> Option<String> {
    let start = guard_line()?;
    let mut literal = String::new();
    for line in held::ENTRY_RS.lines().skip(start) {
        if line.starts_with(");") {
            break;
        }
        literal.push_str(line);
        literal.push('\n');
    }
    let inner = literal.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut message = String::new();
    let mut rest = inner;
    while let Some((head, tail)) = rest.split_once("\\\n") {
        message.push_str(head);
        rest = tail.trim_start();
    }
    message.push_str(rest);
    (!message.contains('\\') && !message.contains('"')).then_some(message)
}

/// The release stage on the workspace at `root`.
///
/// # Errors
///
/// Returns MISSING if a configuration file outside the commit applies to
/// the fixture, or the refusal of the first run that is not as required,
/// with the runs made.
pub(crate) fn stage(
    context: &Context,
    root: &Path,
    bound: &Bound,
    inherited: &[(OsString, OsString)],
) -> Result<Vec<String>, Refused> {
    let private = private_dir(root)?;
    let result = runs(context, root, bound, inherited, &private);
    let removed = remove_private(&private, root);
    let report = result?;
    removed?;
    Ok(report)
}

/// The stop of a private directory that cannot be made or used below the
/// root.
fn unusable(problem: &str) -> Refused {
    Refused::missing(
        Stage::Release,
        format!("MISSING: the release stage's private directory cannot be used: {problem}"),
    )
}

/// The stage's private directory, `target/xtask-self-test/
/// check-fault-release-<pid>` below `root`, made before the stage writes
/// anything else. Each directory on the way is checked before anything is
/// made in it: one that exists must be a directory and not a link, one
/// that does not is made alone. The leaf is made new, never reused, so
/// the stage removes only a directory this run made.
///
/// # Errors
///
/// Returns MISSING for a link, a file, an existing leaf, or a directory
/// that cannot be inspected or made.
fn private_dir(root: &Path) -> Result<PathBuf, Refused> {
    let mut dir = root.to_path_buf();
    for part in ["target", "xtask-self-test"] {
        dir.push(part);
        if fs::symlink_metadata(&dir).is_err_and(|error| error.kind() == ErrorKind::NotFound) {
            match fs::create_dir(&dir) {
                Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                    return Err(unusable(&format!(
                        "{} cannot be created: {error}",
                        dir.display()
                    )));
                }
                _ => {}
            }
        }
        placed_below(&dir, root).map_err(|problem| unusable(&problem))?;
    }
    let leaf = dir.join(format!("check-fault-release-{}", std::process::id()));
    fs::create_dir(&leaf).map_err(|error| {
        unusable(&if error.kind() == ErrorKind::AlreadyExists {
            format!("{} already exists: it is not this run's", leaf.display())
        } else {
            format!("{} cannot be created: {error}", leaf.display())
        })
    })?;
    placed_below(&leaf, root).map_err(|problem| unusable(&problem))?;
    Ok(leaf)
}

/// Removes the stage's private directory `leaf`, which this run made,
/// once each directory from `root` to it is still a directory and not a
/// link.
///
/// # Errors
///
/// Returns MISSING if it is no longer below the root, which leaves it in
/// place, or if it cannot be removed.
fn remove_private(leaf: &Path, root: &Path) -> Result<(), Refused> {
    placed_below(leaf, root).map_err(|problem| unusable(&problem))?;
    crate::fixture::remove_dir(leaf).map_err(|error| Refused::error(Stage::Release, &error))
}

/// Each `.cargo/config` and `.cargo/config.toml` in `fixture` or a
/// directory above it, up to the filesystem root, other than in `root`'s
/// own `.cargo`. Only a file that is not found is absent.
///
/// # Errors
///
/// Returns the path whose presence cannot be inspected.
pub(crate) fn outside_configuration(fixture: &Path, root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for dir in fixture.ancestors() {
        if dir == root {
            continue;
        }
        for name in ["config", "config.toml"] {
            let path = dir.join(".cargo").join(name);
            match fs::symlink_metadata(&path) {
                Ok(_) => found.push(path),
                // Cargo's discovery reads a `.cargo` that is a file as no
                // configuration.
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) => {}
                Err(error) => {
                    return Err(format!("{} cannot be inspected: {error}", path.display()));
                }
            }
        }
    }
    Ok(found)
}

/// Whether `fixture` lies below `root`: each directory from `root` down
/// to it is a directory and not a link, and its canonical path is a
/// descendant of the root's, so the root's own configuration is the one
/// Cargo reads at the fixture.
///
/// # Errors
///
/// Returns the path that is a link or not a directory, or that cannot be
/// inspected.
pub(crate) fn placed_below(fixture: &Path, root: &Path) -> Result<(), String> {
    let relative = fixture
        .strip_prefix(root)
        .map_err(|_| format!("{} is not below {}", fixture.display(), root.display()))?;
    let mut step = root.to_path_buf();
    for part in relative.components() {
        step.push(part);
        let kind = fs::symlink_metadata(&step)
            .map_err(|error| format!("{} cannot be inspected: {error}", step.display()))?;
        if kind.file_type().is_symlink() {
            return Err(format!("{} is a link", step.display()));
        }
        if !kind.is_dir() {
            return Err(format!("{} is not a directory", step.display()));
        }
    }
    let canonical = |path: &Path| {
        fs::canonicalize(path)
            .map_err(|error| format!("{} cannot be resolved: {error}", path.display()))
    };
    if canonical(fixture)?.starts_with(canonical(root)?) {
        Ok(())
    } else {
        Err(format!(
            "{} resolves outside {}",
            fixture.display(),
            root.display()
        ))
    }
}

fn runs(
    context: &Context,
    root: &Path,
    bound: &Bound,
    inherited: &[(OsString, OsString)],
    private: &Path,
) -> Result<Vec<String>, Refused> {
    let tools = |error: Error| Refused::error(Stage::Release, &error);
    let fixture = private.join("fixture");
    fs::create_dir(&fixture)
        .map_err(Error::path_io("create the release fixture", &fixture))
        .map_err(tools)?;
    placed_below(&fixture, root).map_err(|problem| {
        Refused::missing(
            Stage::Release,
            format!("MISSING: the fixture is not below the repository root: {problem}"),
        )
    })?;
    let fixture = crate::wipe::capture::canonical(&fixture).map_err(tools)?;
    let root = crate::wipe::capture::canonical(root).map_err(tools)?;
    let outside = outside_configuration(&fixture, &root).map_err(|problem| {
        Refused::missing(
            Stage::Release,
            format!("MISSING: the fixture's ancestors cannot be inspected: {problem}"),
        )
    })?;
    if let Some(path) = outside.first() {
        return Err(Refused::missing(
            Stage::Release,
            format!(
                "MISSING: a Cargo configuration file outside the commit applies to the \
                 fixture: {}",
                path.display()
            ),
        ));
    }
    write_fixture(&root, &fixture, bound).map_err(tools)?;
    let private = crate::wipe::capture::canonical(private).map_err(tools)?;
    let environment = Environment::new(&private, inherited).map_err(tools)?;
    let identities = identities(context, &fixture, &environment)?;
    let (Some(line), Some(message)) = (guard_line(), guard_message()) else {
        return Err(Refused::new(
            Stage::Release,
            "the held entry.rs has no guard to require",
        ));
    };
    let mut made = Vec::new();
    for run in Run::ALL {
        made.push(run.name());
        let dir = private.join(format!("out-{}", made.len()));
        let output = build(context, &fixture, &environment, &dir, run).map_err(tools)?;
        let judged = match run {
            Run::Green => green(&output, &identities),
            Run::Selection | Run::RawCfg => red(&output, run, &identities, line, &message),
        };
        if let Err(problem) = judged {
            return Err(Refused {
                runs: made,
                ..Refused::new(Stage::Release, problem)
            });
        }
    }
    Ok(vec![format!(
        "release stage: passed: the green release build of the fixture's afs succeeded, and \
         the Cargo-selection red and the raw-cfg red each failed with the guard's error alone, \
         at entry.rs line {line}, column 1, under the configuration Cargo resolved for each run"
    )])
}

/// Writes the fixture: the root manifest, byte for byte; the disk's files
/// as the inventory read them; the binary; and the held lock text.
fn write_fixture(root: &Path, fixture: &Path, bound: &Bound) -> Result<(), Error> {
    let manifest = root.join("Cargo.toml");
    let bytes = fs::read(&manifest).map_err(Error::path_io("read the root manifest", &manifest))?;
    let path = fixture.join("Cargo.toml");
    fs::write(&path, bytes).map_err(Error::path_io("write the fixture manifest", &path))?;
    for (file, bytes) in &bound.files {
        let path = fixture.join(held::DIR).join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(Error::path_io("create a fixture directory", parent))?;
        }
        fs::write(&path, bytes).map_err(Error::path_io("write a fixture file", &path))?;
    }
    let cli = fixture.join("crates").join(CLI);
    crate::fixture::write_file(&cli.join("Cargo.toml"), CLI_MANIFEST)?;
    crate::fixture::write_file(&cli.join("src").join("main.rs"), CLI_MAIN)?;
    crate::fixture::write_file(&fixture.join("Cargo.lock"), held::FIXTURE_LOCK)
}

/// The release stage's environment, built from empty: `PATH`, fresh
/// `HOME` and `CARGO_HOME`, the pinned compiler and no wrapper,
/// `CARGO_INCREMENTAL=0`, and nothing else.
pub(crate) struct Environment {
    path: Option<OsString>,
    home: PathBuf,
    cargo_home: PathBuf,
}

impl Environment {
    /// Fresh `HOME` and `CARGO_HOME` directories in `private`, and `PATH`
    /// from `inherited`, for the linker.
    ///
    /// # Errors
    ///
    /// Returns an error if a directory cannot be created.
    pub(crate) fn new(private: &Path, inherited: &[(OsString, OsString)]) -> Result<Self, Error> {
        let home = private.join("home");
        let cargo_home = private.join("cargo-home");
        for dir in [&home, &cargo_home] {
            fs::create_dir_all(dir).map_err(Error::path_io("create a fresh home", dir))?;
        }
        Ok(Self {
            path: inherited
                .iter()
                .find(|(key, _)| key == "PATH")
                .map(|(_, value)| value.clone()),
            home,
            cargo_home,
        })
    }

    /// Applies the environment to `command`, clearing the caller's.
    pub(crate) fn apply(&self, command: &mut Command, context: &Context) {
        command.env_clear();
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        command
            .env("HOME", &self.home)
            .env("CARGO_HOME", &self.cargo_home)
            .env("CARGO_INCREMENTAL", "0");
        pin::pin_cargo(command, &context.tools.pinned);
    }
}

/// The fixture's identities, from `cargo metadata` in it: exactly the two
/// members, the disk's one library target and its `entry.rs`.
fn identities(
    context: &Context,
    fixture: &Path,
    environment: &Environment,
) -> Result<Identities, Refused> {
    let mut command = Command::new(&context.tools.cargo);
    command
        .current_dir(fixture)
        .args([METADATA, "--locked", "--offline", "--format-version", "1"]);
    environment.apply(&mut command, context);
    read_metadata_output(command.output(), fixture)
}

/// The fixture's identities from the `cargo metadata` run's outcome. A run
/// that cannot be launched, or output that cannot be read as metadata, is
/// MISSING; a run Cargo refused (as under a lock-file redirect) is the
/// stage's refusal.
///
/// # Errors
///
/// Returns the stop.
pub(crate) fn read_metadata_output(
    output: std::io::Result<std::process::Output>,
    fixture: &Path,
) -> Result<Identities, Refused> {
    let missing = |problem: String| Refused::missing(Stage::Release, format!("MISSING: {problem}"));
    let output = output.map_err(|error| {
        missing(format!(
            "cargo metadata cannot be run in the fixture: {error}"
        ))
    })?;
    if !output.status.success() {
        return Err(Refused::new(
            Stage::Release,
            format!(
                "cargo metadata in the fixture failed: {}",
                first_error(&output.stderr)
            ),
        ));
    }
    let text = String::from_utf8(output.stdout)
        .map_err(|_| missing("cargo metadata in the fixture wrote non-UTF-8 output".to_owned()))?;
    let workspace = metadata::parse_workspace(&text)
        .map_err(|error| missing(format!("the fixture's metadata cannot be read: {error}")))?;
    read_identities(&workspace, fixture).map_err(|problem| Refused::new(Stage::Release, problem))
}

/// The fixture's identities from its metadata: its workspace members are
/// exactly the disk and the binary, and the disk has one library target.
///
/// # Errors
///
/// Returns what is wrong.
pub(crate) fn read_identities(
    workspace: &metadata::Workspace,
    fixture: &Path,
) -> Result<Identities, String> {
    let member = |name: &str| workspace.members.iter().find(|member| member.name == name);
    let (Some(disk), Some(cli)) = (member(DISK), member(CLI)) else {
        return Err("the fixture's workspace members lack ironafs-disk or ironafs-cli".to_owned());
    };
    if workspace.members.len() != 2 {
        return Err(format!(
            "the fixture has {} workspace members, not exactly the two",
            workspace.members.len()
        ));
    }
    match disk.targets.as_slice() {
        [target] if target.kinds == ["lib"] => {}
        _ => return Err("the fixture disk's targets are not exactly one lib".to_owned()),
    }
    Ok(Identities {
        disk: disk.id.clone(),
        cli: cli.id.clone(),
        fixture: fixture.to_path_buf(),
        entry: disk.dir.join(held::ENTRY),
    })
}

/// The output of one release build.
pub(crate) struct Output {
    pub(crate) status: Option<i32>,
    pub(crate) stdout: Vec<u8>,
}

/// Runs one release build of the fixture's `afs` in fresh target and build
/// directories under `dir`.
fn build(
    context: &Context,
    fixture: &Path,
    environment: &Environment,
    dir: &Path,
    run: Run,
) -> Result<Output, Error> {
    let target = dir.join("target");
    let build_dir = dir.join("build");
    for path in [&target, &build_dir] {
        fs::create_dir_all(path).map_err(Error::path_io("create a release directory", path))?;
    }
    let mut command = Command::new(&context.tools.cargo);
    command.current_dir(fixture);
    environment.apply(&mut command, context);
    command
        .args([
            BUILD,
            "--release",
            "--locked",
            "--offline",
            "--color",
            "never",
        ])
        .args(["--message-format=json", "--target", &context.host])
        .args(["-p", CLI, "--bin", "afs"]);
    match run {
        Run::Green => {}
        Run::Selection => {
            command.arg("--features=ironafs-disk/fault");
        }
        Run::RawCfg => {
            command.env("CARGO_ENCODED_RUSTFLAGS", RAW_CFG);
        }
    }
    crate::bans::isolated_build(&mut command, &target)?;
    command.env("CARGO_BUILD_BUILD_DIR", &build_dir);
    let output = command.output().map_err(Error::io("run a release build"))?;
    Ok(Output {
        status: output.status.code(),
        stdout: output.stdout,
    })
}

/// The JSON lines of a release build, and their closing `build-finished`.
fn closed(stdout: &[u8]) -> Result<(Vec<Message>, bool), String> {
    let mut messages = capture::messages(stdout).map_err(|error| error.to_string())?;
    match messages.pop() {
        Some(Message::Finished(Some(success))) => {
            if messages
                .iter()
                .any(|message| matches!(message, Message::Finished(_)))
            {
                return Err("the release build reported build-finished twice".to_owned());
            }
            Ok((messages, success))
        }
        _ => Err("the release build's stream does not close with build-finished".to_owned()),
    }
}

fn kinds(artifact: &Value) -> Option<Vec<&str>> {
    artifact
        .get("target")?
        .get("kind")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect()
}

fn package_id(value: &Value) -> Option<&str> {
    value.get("package_id").and_then(Value::as_str)
}

/// The green: exit 0; a closed stream ending in `build-finished` with
/// success; no error; exactly one disk artifact, the fixture disk's lib
/// with no feature, and exactly one `afs` artifact, both fresh: false.
///
/// # Errors
///
/// Returns what is wrong.
pub(crate) fn green(output: &Output, identities: &Identities) -> Result<(), String> {
    let (messages, success) = closed(&output.stdout)?;
    if output.status != Some(0) || !success {
        return Err(format!(
            "the green failed (exit {:?}): the fixture's clean release build must succeed",
            output.status
        ));
    }
    let mut disk = Vec::new();
    let mut cli = Vec::new();
    for message in &messages {
        match message {
            Message::Artifact(artifact) if package_id(artifact) == Some(&identities.disk) => {
                disk.push(artifact);
            }
            Message::Artifact(artifact) if package_id(artifact) == Some(&identities.cli) => {
                cli.push(artifact);
            }
            Message::Artifact(_) => {
                return Err("the green built a package outside the fixture".to_owned());
            }
            Message::Compiler { level, line } => match level_of(level.as_deref()) {
                Level::Admitted => {}
                Level::Error => {
                    return Err(format!(
                        "the green reported an error: {}",
                        super::witness::error_text(line)
                    ));
                }
                Level::Malformed => return Err(malformed(level.as_deref())),
            },
            _ => return Err("the green reported a message of another reason".to_owned()),
        }
    }
    let ([disk], [cli]) = (disk.as_slice(), cli.as_slice()) else {
        return Err("the green did not report exactly one disk and one afs artifact".to_owned());
    };
    let fresh = |artifact: &Value| artifact.get("fresh") == Some(&Value::Bool(false));
    if kinds(disk) != Some(vec!["lib"])
        || disk.get("features").and_then(Value::as_array) != Some(&[])
        || !fresh(disk)
    {
        return Err("the green's disk artifact is not a fresh lib with features []".to_owned());
    }
    let named_afs = cli
        .get("target")
        .and_then(|target| target.get("name"))
        .and_then(Value::as_str)
        == Some("afs");
    if kinds(cli) != Some(vec!["bin"]) || !named_afs || !fresh(cli) {
        return Err("the green's afs artifact is not a fresh bin named afs".to_owned());
    }
    Ok(())
}

/// A red: exit 101; `build-finished` without success; exactly one error,
/// the guard's: the fixture disk's lib target, the guard's message, its
/// primary span at the guard's line of the fixture disk's `entry.rs`,
/// from the first column. A red that succeeds is reported with the
/// disk's features and `profile.debug_assertions` as Cargo reported them,
/// and no cause.
///
/// # Errors
///
/// Returns what is wrong.
pub(crate) fn red(
    output: &Output,
    run: Run,
    identities: &Identities,
    line: usize,
    message: &str,
) -> Result<(), String> {
    let (messages, success) = closed(&output.stdout)?;
    let name = run.name();
    if success || output.status == Some(0) {
        return Err(succeeded(name, &messages, identities));
    }
    if output.status != Some(101) {
        return Err(format!("the {name} exited {:?}, not 101", output.status));
    }
    let mut errors: Vec<&Value> = Vec::new();
    for found in &messages {
        match found {
            Message::Compiler { level, line } => match level_of(level.as_deref()) {
                Level::Admitted => {}
                Level::Error => errors.push(line),
                Level::Malformed => return Err(malformed(level.as_deref())),
            },
            Message::Artifact(_) => {}
            _ => return Err(format!("the {name} reported a message of another reason")),
        }
    }
    let [error] = errors.as_slice() else {
        return Err(format!(
            "the {name} reported {} errors, not the guard's alone",
            errors.len()
        ));
    };
    let target = error.get("target");
    if package_id(error) != Some(&identities.disk)
        || target
            .and_then(|target| target.get("name"))
            .and_then(Value::as_str)
            != Some("ironafs_disk")
        || kinds(error) != Some(vec!["lib"])
    {
        return Err(format!(
            "the {name}'s error is not in the fixture disk's library: {}",
            super::witness::error_text(error)
        ));
    }
    let text = error
        .get("message")
        .and_then(|diagnostic| diagnostic.get("message"))
        .and_then(Value::as_str);
    if text != Some(message) {
        return Err(format!(
            "the {name}'s error is not the guard's: {}",
            super::witness::error_text(error)
        ));
    }
    let primary: Vec<&Value> = error
        .get("message")
        .and_then(|diagnostic| diagnostic.get("spans"))
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |spans| {
            spans
                .iter()
                .filter(|span| span.get("is_primary") == Some(&Value::Bool(true)))
                .collect()
        });
    let [span] = primary.as_slice() else {
        return Err(format!(
            "the {name}'s guard error has not exactly one primary span: {}",
            super::witness::error_text(error)
        ));
    };
    let span = Some(*span);
    let file = span
        .and_then(|span| span.get("file_name"))
        .and_then(Value::as_str);
    let at = span.and_then(|span| super::witness::number(span, "line_start"));
    let column = span.and_then(|span| super::witness::number(span, "column_start"));
    let resolved = file.and_then(|file| {
        let path = Path::new(file);
        fs::canonicalize(identities.fixture.join(path)).ok()
    });
    if resolved.is_none()
        || resolved != fs::canonicalize(&identities.entry).ok()
        || at != Some(line)
        || column != Some(1)
    {
        return Err(format!(
            "the {name}'s guard error is not at entry.rs line {line}, column 1: {}",
            super::witness::error_text(error)
        ));
    }
    Ok(())
}

/// How a compiler message's level is read: a diagnostic Cargo may report
/// beside a build, an error, or a level that is absent or of another
/// name.
enum Level {
    Admitted,
    Error,
    Malformed,
}

fn level_of(level: Option<&str>) -> Level {
    match level {
        Some("warning" | "note" | "help" | "failure-note") => Level::Admitted,
        Some("error") => Level::Error,
        _ => Level::Malformed,
    }
}

fn malformed(level: Option<&str>) -> String {
    format!(
        "Cargo reported a compiler message whose level is not warning, note, help or error: \
         {level:?}"
    )
}

/// A JSON value as the diagnostic quotes it: a string quoted, anything
/// else named by its type.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Array(_) => "an array with an item that is not a string".to_owned(),
        _ => "a value of another type".to_owned(),
    }
}

/// The diagnostic of a red that succeeded: the red, its success, and the
/// disk artifact's fields as Cargo reported them, with no cause named.
fn succeeded(name: &str, messages: &[Message], identities: &Identities) -> String {
    let disk = messages.iter().find_map(|message| match message {
        Message::Artifact(artifact) if package_id(artifact) == Some(&identities.disk) => {
            Some(artifact)
        }
        _ => None,
    });
    let field = disk.and_then(|artifact| artifact.get("features"));
    let features: Option<Option<Vec<String>>> = field.map(|field| {
        field.as_array().and_then(|features| {
            features
                .iter()
                .map(|feature| feature.as_str().map(str::to_owned))
                .collect()
        })
    });
    let debug_assertions = match disk
        .and_then(|artifact| artifact.get("profile"))
        .and_then(|profile| profile.get("debug_assertions"))
    {
        Some(Value::Bool(value)) => value.to_string(),
        _ => "not reported".to_owned(),
    };
    let observed = match features {
        None => "Cargo reported no features field for ironafs-disk".to_owned(),
        Some(None) => format!(
            "Cargo reported a features field for ironafs-disk that is not an array of \
             strings: {}",
            field.map_or_else(String::new, shown)
        ),
        Some(Some(features)) if features.iter().any(|feature| feature == "fault") => format!(
            "Cargo reported features {features:?} and profile.debug_assertions \
             {debug_assertions} for ironafs-disk"
        ),
        Some(Some(features)) => {
            format!("Cargo reported no fault feature for ironafs-disk (features: {features:?})")
        }
    };
    format!("the {name} succeeded where the guard's error was required; {observed}")
}
