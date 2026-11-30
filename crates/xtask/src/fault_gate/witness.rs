// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The receipts of builds A, B and C: what the build receipt requires of
//! Cargo's messages and the recorded rustc invocations, and what the run
//! receipt requires of nextest's report. Each function reads recorded
//! inputs and says what is wrong; the stage that runs the builds is in
//! the parent module.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::held;
use crate::capture::{self, Message};
use crate::json::Value;

#[cfg(test)]
mod tests;

/// One of the three witness builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Build {
    /// `--no-default-features`.
    A,
    /// No feature flag.
    B,
    /// `--features fault`.
    C,
}

impl Build {
    pub(crate) const ALL: [Self; 3] = [Self::A, Self::B, Self::C];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// The feature flag of the command, if any.
    pub(crate) fn flag(self) -> &'static [&'static str] {
        match self {
            Self::A => &["--no-default-features"],
            Self::B => &[],
            Self::C => &["--features", "fault"],
        }
    }

    /// The one test the build runs.
    pub(crate) fn test(self) -> &'static str {
        match self {
            Self::A | Self::B => "check_without_fault_fires_nothing",
            Self::C => "check_with_fault_reaches_the_probe_entry_point",
        }
    }

    /// The features Cargo must report for the disk.
    fn features(self) -> &'static [&'static str] {
        match self {
            Self::A | Self::B => &[],
            Self::C => &["fault"],
        }
    }

    /// The package's files that are the compilation's source inputs.
    pub(crate) fn sources(self) -> Vec<&'static str> {
        held::FILES
            .iter()
            .map(|(file, _)| *file)
            .filter(|file| {
                Path::new(file).extension().is_some_and(|ext| ext == "rs")
                    && (self == Self::C || *file != held::ENTRY)
            })
            .collect()
    }
}

/// What a build's receipt is judged against.
#[derive(Debug)]
pub(crate) struct Expect<'a> {
    /// The bound member's package id.
    pub(crate) package_id: &'a str,
    /// The bound member's directory, canonical.
    pub(crate) member_dir: &'a Path,
    /// This build's build directory, canonical.
    pub(crate) build_dir: &'a Path,
}

/// The diagnostic text of an error-level compiler message: its code,
/// message and primary span, with the span's highlighted text.
pub(crate) fn error_text(message: &Value) -> String {
    let diagnostic = message.get("message");
    let text = diagnostic
        .and_then(|diagnostic| diagnostic.get("message"))
        .and_then(Value::as_str)
        .unwrap_or("a diagnostic with no text");
    let code = diagnostic
        .and_then(|diagnostic| diagnostic.get("code"))
        .and_then(|code| code.get("code"))
        .and_then(Value::as_str);
    let mut found = match code {
        Some(code) => format!("{code} {text}"),
        None => text.to_owned(),
    };
    if let Some(span) = primary_span(message) {
        let file = span.get("file_name").and_then(Value::as_str).unwrap_or("?");
        let line = number(span, "line_start").unwrap_or_default();
        let _ = write!(found, " at {file}:{line}");
        if let Some(highlight) = highlighted(span) {
            let _ = write!(found, " (`{highlight}`)");
        }
    }
    found
}

/// The primary span of a compiler message.
pub(crate) fn primary_span(message: &Value) -> Option<&Value> {
    message
        .get("message")?
        .get("spans")?
        .as_array()?
        .iter()
        .find(|span| span.get("is_primary") == Some(&Value::Bool(true)))
}

/// A JSON number field, as an integer.
pub(crate) fn number(value: &Value, key: &str) -> Option<usize> {
    match value.get(key)? {
        Value::Number(number) => number.parse().ok(),
        _ => None,
    }
}

/// The text a span highlights on its first line.
fn highlighted(span: &Value) -> Option<String> {
    let line = span.get("text")?.as_array()?.first()?;
    let text = line.get("text")?.as_str()?;
    let start = number(line, "highlight_start")?.checked_sub(1)?;
    let end = number(line, "highlight_end")?.checked_sub(1)?;
    text.chars()
        .skip(start)
        .take(end.checked_sub(start)?)
        .collect::<String>()
        .into()
}

/// Item 1, the stream in its narrow form: every line JSON; only
/// `compiler-artifact`, `compiler-message` and one last `build-finished`
/// with `success: true`; no error-level message; exactly one artifact,
/// which is returned.
///
/// # Errors
///
/// Returns what is wrong, the first error-level message's text included.
pub(crate) fn stream(stdout: &[u8]) -> Result<Value, String> {
    let messages = capture::messages(stdout).map_err(|error| error.to_string())?;
    let mut artifacts = Vec::new();
    let mut finished = false;
    for message in messages {
        if finished {
            return Err("Cargo reported a message after build-finished".to_owned());
        }
        match message {
            Message::Artifact(artifact) => artifacts.push(artifact),
            Message::Compiler { level, line } => {
                if !matches!(level.as_deref(), Some("warning" | "note" | "help")) {
                    return Err(format!(
                        "an error-level compiler message: {}",
                        error_text(&line)
                    ));
                }
            }
            Message::Finished(Some(true)) => finished = true,
            Message::Finished(_) => {
                return Err("Cargo reported a build-finished without success".to_owned());
            }
            Message::BuildScriptExecuted => {
                return Err("Cargo reported a build-script-executed record".to_owned());
            }
            Message::Other => {
                return Err("Cargo reported a message of another reason".to_owned());
            }
        }
    }
    if !finished {
        return Err("Cargo's stream ended without build-finished".to_owned());
    }
    match <[Value; 1]>::try_from(artifacts) {
        Ok([artifact]) => Ok(artifact),
        Err(artifacts) => Err(format!(
            "Cargo reported {} compiler artifacts, not one",
            artifacts.len()
        )),
    }
}

/// The non-emitting print probe Cargo runs, after the rustc path, without
/// its `--target` pair.
const PRINT_PROBE: [&str; 21] = [
    "-",
    "--crate-name",
    "___",
    "--print=file-names",
    "--crate-type",
    "bin",
    "--crate-type",
    "rlib",
    "--crate-type",
    "dylib",
    "--crate-type",
    "cdylib",
    "--crate-type",
    "staticlib",
    "--crate-type",
    "proc-macro",
    "--print=sysroot",
    "--print=split-debuginfo",
    "--print=crate-name",
    "--print=cfg",
    "-Wwarnings",
];

/// Whether `argv`, after the rustc path, is one of the three probe forms.
pub(crate) fn is_probe(argv: &[String], host: &str) -> bool {
    if argv == ["-vV"] {
        return true;
    }
    if argv == PRINT_PROBE {
        return true;
    }
    let mut with_target: Vec<&str> = PRINT_PROBE.to_vec();
    with_target.splice(4..4, ["--target", host]);
    argv == with_target.as_slice()
}

/// The one compilation of a build, as its options read.
#[derive(Debug)]
pub(crate) struct Compilation {
    pub(crate) cwd: PathBuf,
    pub(crate) out_dir: PathBuf,
    pub(crate) extra_filename: String,
    pub(crate) cfgs: Vec<String>,
    /// The argv with each per-build value replaced, for the settings
    /// comparison.
    pub(crate) settings: Vec<String>,
}

/// The rustc options that take no value.
const FLAGS: &[&str] = &["--test", "-g", "-O", "-v", "--verbose"];

/// The value of a per-build option, replaced in the settings comparison.
const PER_BUILD: &str = "<per-build>";

/// Item 2: each record is a probe or a compilation, and there is exactly
/// one compilation, of the disk's library source as a test, for `host`,
/// emitting dep-info and the executable. Each record is its working
/// directory, then rustc's argv after the rustc path.
///
/// # Errors
///
/// Returns what is wrong.
pub(crate) fn compilation(
    records: &[Vec<String>],
    host: &str,
    lib_source: &Path,
) -> Result<Compilation, String> {
    let mut compilations = Vec::new();
    for record in records {
        let Some((cwd, argv)) = record.split_first() else {
            return Err("an empty rustc record".to_owned());
        };
        if !is_probe(argv, host) {
            compilations.push((cwd, argv));
        }
    }
    let [(cwd, argv)] = compilations.as_slice() else {
        return Err(format!(
            "{} compilations were recorded, not one",
            compilations.len()
        ));
    };
    read_compilation(Path::new(cwd), argv, host, lib_source)
}

fn read_compilation(
    cwd: &Path,
    argv: &[String],
    host: &str,
    lib_source: &Path,
) -> Result<Compilation, String> {
    let mut source = None;
    let mut name = None;
    let mut target = None;
    let mut emit = None;
    let mut out_dir = None;
    let mut extra_filename = None;
    let mut test = false;
    let mut cfgs = Vec::new();
    let mut settings = Vec::new();
    // Every raw word, values included, before any is consumed as a value:
    // a stricter scope than check-wipe's reader, which judges an explicit
    // output only where an option stands.
    for word in argv {
        if capture::response_file(word) {
            return Err("the compilation uses a response file".to_owned());
        }
        if capture::explicit_output(word) {
            return Err("the compilation names an explicit output".to_owned());
        }
    }
    let mut words = argv.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if word == "-" || !word.starts_with('-') {
            if source.replace(word).is_some() {
                return Err("the compilation has two sources".to_owned());
            }
            settings.push(word.to_owned());
            continue;
        }
        if FLAGS.contains(&word) {
            test |= word == "--test";
            settings.push(word.to_owned());
            continue;
        }
        let (key, attached) = capture::split_option(word);
        let value = attached
            .or_else(|| words.next())
            .ok_or_else(|| format!("the rustc option {key} has no value"))?;
        let shown = match key {
            "--crate-name" => {
                name = Some(value);
                value
            }
            "--target" => {
                target = Some(value);
                value
            }
            "--emit" => {
                emit = Some(value);
                value
            }
            "--cfg" => {
                cfgs.push(value.to_owned());
                value
            }
            "--out-dir" => {
                // The artifact and dep-info names derive from it, and the
                // dep-info file's rule targets must match them as raw
                // absolute paths: a relative one is refused before any
                // path is resolved. Rooted is absolute on Unix, where the
                // check runs.
                if !Path::new(value).has_root() {
                    return Err("the compilation's --out-dir is not absolute".to_owned());
                }
                out_dir = Some(PathBuf::from(value));
                PER_BUILD
            }
            "-C" if value.starts_with("metadata=") => "metadata=<per-build>",
            "-C" => match value.strip_prefix("extra-filename=") {
                Some(extra) => {
                    extra_filename = Some(extra.to_owned());
                    "extra-filename=<per-build>"
                }
                None => value,
            },
            "-L" if value.starts_with("dependency=") => "dependency=<per-build>",
            _ => value,
        };
        settings.push(format!("{key}={shown}"));
    }
    if name != Some("ironafs_disk") {
        return Err("the compilation is not of the crate ironafs_disk".to_owned());
    }
    let source = source.ok_or("the compilation has no source")?;
    let resolved = std::fs::canonicalize(cwd.join(source)).ok();
    if resolved.as_deref() != Some(lib_source) {
        return Err(format!(
            "the compilation's source {source} is not the bound member's library source"
        ));
    }
    if !test {
        return Err("the compilation has no --test".to_owned());
    }
    if target != Some(host) {
        return Err(format!("the compilation is not for --target {host}"));
    }
    if emit != Some("dep-info,link") {
        return Err("the compilation does not emit exactly dep-info,link".to_owned());
    }
    Ok(Compilation {
        cwd: cwd.to_path_buf(),
        out_dir: out_dir.ok_or("the compilation has no --out-dir")?,
        extra_filename: extra_filename.ok_or("the compilation has no extra-filename")?,
        cfgs,
        settings,
    })
}

/// The disk's test executable and dep-info file names, from the
/// compilation's output directory and extra filename.
pub(crate) fn outputs(compilation: &Compilation) -> (PathBuf, PathBuf) {
    let stem = format!("ironafs_disk{}", compilation.extra_filename);
    (
        compilation
            .out_dir
            .join(format!("{stem}{}", std::env::consts::EXE_SUFFIX)),
        compilation.out_dir.join(format!("{stem}.d")),
    )
}

/// Item 3, the artifact, and item 4, the effective cfg.
///
/// # Errors
///
/// Returns what is wrong.
pub(crate) fn artifact(
    artifact: &Value,
    build: Build,
    expect: &Expect<'_>,
    compilation: &Compilation,
) -> Result<(), String> {
    if artifact.get("package_id").and_then(Value::as_str) != Some(expect.package_id) {
        return Err("the artifact is not the bound member's".to_owned());
    }
    let target = artifact.get("target");
    if target
        .and_then(|target| target.get("name"))
        .and_then(Value::as_str)
        != Some("ironafs_disk")
        || strings(target.and_then(|target| target.get("kind"))) != Some(vec!["lib".to_owned()])
    {
        return Err("the artifact is not the ironafs_disk library target".to_owned());
    }
    let profile = artifact.get("profile");
    for key in ["test", "debug_assertions"] {
        if profile.and_then(|profile| profile.get(key)) != Some(&Value::Bool(true)) {
            return Err(format!("the artifact's profile.{key} is not true"));
        }
    }
    if artifact.get("fresh") != Some(&Value::Bool(false)) {
        return Err("the artifact is not fresh: false".to_owned());
    }
    let features = strings(artifact.get("features"))
        .ok_or_else(|| "the artifact's features is not an array of strings".to_owned())?;
    if features != build.features() {
        return Err(format!(
            "the artifact's features are {features:?}, not {:?}",
            build.features()
        ));
    }
    let (executable, _) = outputs(compilation);
    if artifact.get("executable").and_then(Value::as_str) != executable.to_str() {
        return Err(
            "the artifact's executable is not <out-dir>/ironafs_disk<extra-filename><EXE_SUFFIX>"
                .to_owned(),
        );
    }
    let cfgs: Vec<String> = features
        .iter()
        .map(|feature| format!("feature=\"{feature}\""))
        .collect();
    if compilation.cfgs != cfgs {
        return Err(format!(
            "the compilation's --cfg arguments are {:?}, not {cfgs:?}",
            compilation.cfgs
        ));
    }
    Ok(())
}

/// A JSON array of strings.
fn strings(value: Option<&Value>) -> Option<Vec<String>> {
    value?
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// Item 5: with the per-build values replaced, A and B are identical, and
/// C differs from A only by `--cfg feature="fault"`.
///
/// # Errors
///
/// Returns what differs.
pub(crate) fn same_settings(a: &[String], b: &[String], c: &[String]) -> Result<(), String> {
    if a != b {
        return Err("builds A and B differ in a setting".to_owned());
    }
    let fault = "--cfg=feature=\"fault\"";
    let mut without: Vec<&String> = c.iter().collect();
    match without.iter().position(|setting| *setting == fault) {
        Some(index) => {
            without.remove(index);
        }
        None => return Err("build C has no --cfg feature=\"fault\"".to_owned()),
    }
    if without.into_iter().ne(a.iter()) {
        return Err(
            "build C differs from build A in a setting other than the fault cfg".to_owned(),
        );
    }
    Ok(())
}

/// Whether nextest reported one `Starting 1 test across 1 binary`
/// before the `PASS` line at `at`, and one summary of 1 passed, 0
/// skipped after it.
fn in_order(lines: &[&str], at: usize) -> bool {
    let starting: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("Starting"))
        .map(|(index, _)| index)
        .collect();
    let summaries: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("Summary"))
        .map(|(index, _)| index)
        .collect();
    match (starting.as_slice(), summaries.as_slice()) {
        ([starting], [summary]) => {
            lines.get(*starting) == Some(&"Starting 1 test across 1 binary")
                && lines.get(*summary).is_some_and(|line| {
                    line.strip_prefix("Summary [")
                        .and_then(|rest| rest.strip_suffix("s] 1 test run: 1 passed, 0 skipped"))
                        .is_some_and(is_duration)
                })
                && *starting < at
                && at < *summary
        }
        _ => false,
    }
}

/// The pinned reporter's header of a test's captured standard output.
const STDOUT_HEADER: &str = "stdout ───";

/// Whether `line` is a line of the reporter's separator.
fn is_separator(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|character| character == '─')
}

/// Whether `line` is the pinned reporter's `PASS` line for `name`:
/// `PASS [<seconds>s] (1/1) ironafs-disk <name>`, the seconds padded with
/// spaces on the left.
fn is_pass_line(line: &str, name: &str) -> bool {
    line.strip_prefix("PASS [")
        .and_then(|rest| rest.split_once("s] (1/1) ironafs-disk "))
        .is_some_and(|(time, test)| test == name && is_duration(time))
}

/// Whether `time` is the reporter's bracketed duration, its seconds
/// padded with spaces on the left: `<digits>.<digits>`.
fn is_duration(time: &str) -> bool {
    time.trim_start()
        .split_once('.')
        .is_some_and(|(whole, fraction)| {
            !whole.is_empty()
                && !fraction.is_empty()
                && whole
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|b| b.is_ascii_digit())
        })
}

/// The libtest result line's form: `<t>` as libtest prints it.
fn finished_in(line: &str) -> bool {
    line.strip_prefix(
        "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in ",
    )
    .and_then(|rest| rest.strip_suffix('s'))
    .and_then(|time| time.split_once('.'))
    .is_some_and(|(whole, fraction)| {
        !whole.is_empty()
            && !fraction.is_empty()
            && whole
                .bytes()
                .chain(fraction.bytes())
                .all(|byte| byte.is_ascii_digit())
    })
}

/// The run receipt, read from nextest's stderr and its exit status: the
/// held runner and no other, the witness's own completed result, the
/// summary, and exit 0.
///
/// # Errors
///
/// Returns what is wrong; a terminated hang is reported as timed out.
pub(crate) fn run_receipt(
    stderr: &str,
    status: Option<i32>,
    build: Build,
    runner: &Path,
    host: &str,
) -> Result<(), String> {
    let lines: Vec<&str> = stderr.lines().map(str::trim).collect();
    if lines.iter().any(|line| line.starts_with("TIMEOUT")) {
        return Err(format!("build {}'s witness timed out", build.name()));
    }
    let runner = runner.display();
    let expected = ["target", "host"].map(|platform| {
        format!(
            "info: for the {platform} platform, using target runner `{runner}` defined by \
             `target.{host}.runner` specified by `--config`"
        )
    });
    let runners: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.contains("using target runner"))
        .collect();
    if runners != expected.iter().map(String::as_str).collect::<Vec<_>>() {
        return Err(format!(
            "nextest did not report exactly the held runner for the target and the host: \
             {runners:?}"
        ));
    }
    let name = format!("gate::tests::{}", build.test());
    let passes: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with("PASS"))
        .map(|(index, _)| index)
        .collect();
    let [at] = passes.as_slice() else {
        return Err(format!(
            "nextest reported {} PASS lines, not one",
            passes.len()
        ));
    };
    if !lines.get(*at).is_some_and(|line| is_pass_line(line, &name)) {
        return Err(format!(
            "nextest's PASS line is not `PASS [<time>s] (1/1) ironafs-disk {name}`"
        ));
    }
    let header = lines.get(at + 1).copied();
    let block: Vec<&str> = lines
        .iter()
        .skip(at + 2)
        .take_while(|line| !is_separator(line) && !line.starts_with("Summary"))
        .copied()
        .filter(|line| !line.is_empty())
        .collect();
    let ran = format!("test {name} ... ok");
    let libtest_result = match (header, block.as_slice()) {
        (Some(STDOUT_HEADER), [running, test, result])
            if *running == "running 1 test" && *test == ran =>
        {
            *result
        }
        _ => {
            return Err(format!(
                "nextest showed no captured libtest result for {name}: the test did not report \
                 running"
            ));
        }
    };
    if !finished_in(libtest_result) {
        return Err(format!(
            "libtest's result line for {name} is not one passed and none filtered out"
        ));
    }
    let ordered = in_order(&lines, *at);
    if !ordered {
        return Err(
            "nextest did not report starting 1 test across 1 binary and, after it, one summary \
             of 1 passed, 0 skipped"
                .to_owned(),
        );
    }
    if status != Some(0) {
        return Err(format!("nextest exited with {status:?}, not 0"));
    }
    Ok(())
}
