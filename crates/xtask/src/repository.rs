// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Git paths, regular working files and exact source blobs shared by
//! the repository checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, Cursor, Read};
use std::path::{Component, Path, PathBuf};

use crate::Error;
use crate::fixture::{self, write_file};
use crate::fuzz::{git_in, git_ls_files_text, is_git_id};

#[cfg(test)]
mod tests;

pub(crate) type Sources = BTreeMap<String, String>;

pub(crate) fn git_text(dir: &Path, args: &[&str]) -> Result<String, Error> {
    crate::output_text(git_in(dir).args(args), "git")
}

/// Ask for every best common ancestor so a criss-cross merge cannot
/// silently choose the revision a check compares against.
pub(crate) fn merge_base(
    check: &'static str,
    root: &Path,
    base: &str,
    head: &str,
) -> Result<String, Error> {
    let answer = git_text(root, &["merge-base", "--all", base, head])?;
    let id = answer.trim_end();
    if !is_git_id(id) {
        return Err(Error::rule(
            check,
            format!("expected one merge base for {base} and {head}"),
        ));
    }
    Ok(id.to_owned())
}

/// The canonical root of the repository that holds the current directory.
pub(crate) fn root() -> Result<PathBuf, Error> {
    let root = PathBuf::from(
        git_text(Path::new("."), &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\r', '\n']),
    );
    root.canonicalize()
        .map_err(Error::path_io("locate repository", &root))
}

/// Run a check at the repository root with private scratch space beside
/// the executable. Remove it even if the check failed.
pub(crate) fn with_scratch<T>(
    check: &'static str,
    run: impl FnOnce(&Path, &Path) -> Result<T, Error>,
) -> Result<T, Error> {
    let root = root()?;
    let executable = std::env::current_exe().map_err(Error::io("locate xtask"))?;
    fixture::with_fresh_dir(fixture::build_dir_of(&executable)?, check, |scratch| {
        run(&root, scratch)
    })
}

/// [`with_scratch`] for a check that tells what it found from what kept it
/// from running. An error of `run` comes before that of the removal.
///
/// # Errors
///
/// Returns the error of `run`; that of the removal if `run` had none; or
/// [`Error::Unverified`] if `run` never started.
pub(crate) fn with_scratch_settled(
    check: &'static str,
    run: impl FnOnce(&Path, &Path) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut ended = None;
    let scratch = with_scratch(check, |root, scratch| {
        ended = Some(run(root, scratch));
        Ok(())
    });
    settle(check, ended, scratch)
}

/// The result of a run of `check` that `ended` so, or never started, in a
/// scratch directory whose making and removal gave `scratch`.
///
/// # Errors
///
/// As [`with_scratch_settled`].
fn settle(
    check: &'static str,
    ended: Option<Result<(), Error>>,
    scratch: Result<(), Error>,
) -> Result<(), Error> {
    match (ended, scratch) {
        (Some(result), scratch) => result.and(scratch),
        (None, Err(error)) => Err(Error::could_not_run(check)(error)),
        (None, Ok(())) => Err(Error::unverified(check, &["the run did not start"])),
    }
}

/// Git paths are slash separated, including on Windows. Never let a tree
/// entry redirect a scratch write or introduce another report row.
pub(crate) fn checked<'a>(check: &'static str, path: &'a str) -> Result<&'a str, Error> {
    if path.is_empty()
        || path.contains(['\\', '\n', '\r', '\t', ':'])
        || path
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
        || Path::new(path)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(Error::rule(
            check,
            format!("unsupported repository path {path:?}"),
        ));
    }
    Ok(path)
}

pub(crate) fn records(text: &str) -> Result<impl Iterator<Item = &str>, Error> {
    if !text.is_empty() && !text.ends_with('\0') {
        return Err(Error::UnexpectedOutput("git path list"));
    }
    Ok(text.split_terminator('\0'))
}

/// The paths of a git listing that `keep` selects, each checked.
pub(crate) fn paths(
    check: &'static str,
    text: &str,
    keep: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, Error> {
    records(text)?
        .filter(|path| keep(path))
        .map(|path| checked(check, path).map(str::to_owned))
        .collect()
}

/// Whether `path` names a Rust source.
pub(crate) fn rust(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|ext| ext == "rs")
}

/// The working files under `root` that `keep` selects: every tracked file
/// still present and every untracked one git does not ignore. The second
/// set holds the untracked ones alone.
pub(crate) fn working_paths(
    check: &'static str,
    root: &Path,
    keep: impl Fn(&str) -> bool,
) -> Result<(BTreeSet<String>, BTreeSet<String>), Error> {
    let list = |options: &[&str]| {
        let text = git_ls_files_text(root, options, Path::new("."))?;
        paths(check, &text, &keep)
    };
    let mut present = list(&["--cached"])?;
    for deleted in list(&["--deleted"])? {
        present.remove(&deleted);
    }
    let untracked = list(&["--others", "--exclude-standard"])?;
    present.extend(untracked.iter().cloned());
    Ok((present, untracked))
}

/// Resolve a checked path only within the canonical repository root.
pub(crate) fn working_file(check: &'static str, root: &Path, path: &str) -> Result<PathBuf, Error> {
    let file = root.join(path);
    let info = file
        .symlink_metadata()
        .map_err(Error::path_io("inspect source", &file))?;
    if !info.is_file()
        || !file
            .canonicalize()
            .map_err(Error::path_io("resolve source", &file))?
            .starts_with(root)
    {
        return Err(Error::rule(
            check,
            format!("{path}: expected a regular repository file"),
        ));
    }
    Ok(file)
}

/// One batch per tree. Check each response against the requested object id
/// before attaching it to a path. A file for stdin avoids a full-pipe wait.
pub(crate) fn read_blobs(
    root: &Path,
    dir: &Path,
    blobs: &BTreeMap<&str, &str>,
    missing: impl Fn(&str) -> Error,
) -> Result<Sources, Error> {
    const GIT: &str = "git cat-file --batch";
    let request = dir.join("objects");
    let mut ids = String::new();
    for id in blobs.values() {
        ids.push_str(id);
        ids.push('\n');
    }
    write_file(&request, &ids)?;
    let input = fs::File::open(&request).map_err(Error::path_io("read object list", &request))?;
    let output = git_in(root)
        .args(["--no-replace-objects", "cat-file", "--batch"])
        .stdin(input)
        .output()
        .map_err(Error::io(GIT))?;
    Error::check_status(GIT, output.status)?;
    let mut reply = Cursor::new(output.stdout);
    let mut files = Sources::new();
    let unexpected = || Error::UnexpectedOutput(GIT);
    for (&path, &id) in blobs {
        let mut header = String::new();
        reply.read_line(&mut header).map_err(Error::io(GIT))?;
        if header == format!("{id} missing\n") {
            return Err(missing(path));
        }
        let size = header
            .strip_prefix(&format!("{id} blob "))
            .and_then(|s| s.strip_suffix('\n'))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(unexpected)?;
        let mut text = String::new();
        let read = reply
            .by_ref()
            .take(size)
            .read_to_string(&mut text)
            .map_err(Error::path_io("read source blob", Path::new(path)))?;
        let mut delimiter = [0];
        reply.read_exact(&mut delimiter).map_err(Error::io(GIT))?;
        if delimiter != *b"\n" || u64::try_from(read) != Ok(size) {
            return Err(unexpected());
        }
        files.insert(path.to_owned(), text);
    }
    if !reply.fill_buf().map_err(Error::io(GIT))?.is_empty() {
        return Err(unexpected());
    }
    Ok(files)
}
