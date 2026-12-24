// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pre-push hook: scans what a push sends for secrets with gitleaks,
//! then runs the local checks.
//!
//! Two scans cover a push. gitleaks reads the ordinary commits' changes
//! through its own `git log`, which gives each finding the fingerprint that
//! `.gitleaksignore` takes. The commit messages, the names and addresses of
//! authors and committers, the annotated tags and the lines added only in a
//! merge are no part of those changes, so they are read here and handed over
//! as text.
//!
//! A commit counts as already sent only if Git says for this push that the
//! remote has it. Tracking branches can be out of date or belong to another
//! URL, so a new branch is scanned from its first commit.
//!
//! Not scanned: files Git treats as binary, file and branch names, and other
//! commit headers, such as a signature.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::thread;

use crate::fuzz::{REPOSITORY_ENV, git_in, is_git_id};
use crate::{Command, Error, json, repository};

#[cfg(test)]
mod tests;

const CHECK: &str = "pre-push";

/// The status gitleaks is told to end with on a finding. Its default is 1,
/// which commands commonly use for any failure.
const FOUND: i32 = 3;

/// `git log` options that give the same patch text whatever the caller's
/// Git configuration says: gitleaks parses that text.
const LOG: [&str; 14] = [
    "--root",
    "--pretty=medium",
    "--date=default",
    "--encoding=UTF-8",
    "--no-notes",
    "--no-decorate",
    "--no-abbrev-commit",
    "--no-show-signature",
    "--no-color",
    "--no-textconv",
    "--submodule=short",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--no-diff-merges",
];

/// Each commit's author, committer and message, under a line naming the
/// commit.
const MESSAGES: [&str; 1] = ["--format=%x00names or message of commit %H%n%an%n%ae%n%cn%n%ce%n%B"];

/// How each merge differs from its parents, as a combined diff under a line
/// naming the merge.
const MERGES: [&str; 5] = [
    "--format=%x00changes made in merge commit %H",
    "--merges",
    "-c",
    "-p",
    "-U0",
];

const ADVICE: &str = "take each secret out of the commits, and first revoke one that was already \
                      pushed (.claude/skills/land-change/SKILL.md, section 0)";

/// Runs the pre-push hook for the updates Git writes to `input`.
///
/// # Errors
///
/// Returns an error if the input is malformed, gitleaks finds a secret or
/// is not shown to have read everything, or a local check fails.
pub(super) fn run(input: &mut impl Read, output: &mut impl Write) -> Result<(), Error> {
    let mut updates = Vec::new();
    input
        .read_to_end(&mut updates)
        .map_err(Error::io("read pre-push updates"))?;
    let gitleaks = Gitleaks {
        program: Path::new("gitleaks"),
        root: &repository::root()?,
    };
    scan(&gitleaks, &updates, output)?;
    crate::check::run(output)
}

/// Scans everything the updates send.
fn scan(gitleaks: &Gitleaks<'_>, updates: &[u8], output: &mut impl Write) -> Result<(), Error> {
    let root = gitleaks.root;
    let mut commits = Vec::new();
    let mut texts = Vec::new();
    let mut known = Vec::new();
    for update in parse(updates)? {
        if is_zero(update.local) {
            // A deletion sends nothing.
            continue;
        }
        commits.push(peel(root, update.local, &mut texts)?);
        // Git refuses a range from a commit this repository lacks, as after
        // someone else's push. Without it the scan only covers more.
        if has_commit(root, update.remote)? {
            known.push(update.remote.to_owned());
        }
    }
    let mut count = 0;
    if !commits.is_empty() {
        let mut revisions = commits;
        revisions.push("--not".to_owned());
        revisions.append(&mut known);
        count = git(root, &["rev-list"], &revisions)?.lines().count();
        if count != 0 {
            gitleaks.scan_changes(&revisions)?;
            texts.extend(entries(root, &MESSAGES, &revisions)?);
            let merges = entries(root, &MERGES, &revisions)?;
            texts.extend(merges.iter().filter_map(|merge| added(merge)));
        }
    }
    if texts.is_empty() {
        writeln!(
            output,
            "{CHECK}: nothing to scan, the push sends no new commit or tag"
        )
    } else {
        gitleaks.scan_texts(&texts)?;
        writeln!(
            output,
            "{CHECK}: gitleaks found no secret in {count} outgoing commits"
        )
    }
    .map_err(Error::io("report secret scan"))
}

/// The two object ids of one updated ref.
#[derive(Debug, PartialEq, Eq)]
struct Update<'a> {
    local: &'a str,
    remote: &'a str,
}

/// Reads Git's `<local ref> <local id> <remote ref> <remote id>` lines. The
/// local ref is written as the caller gave it and may hold spaces, as
/// `HEAD@{1 day ago}` does, so a line is read from its end. Ref names need
/// not be UTF-8.
fn parse(updates: &[u8]) -> Result<Vec<Update<'_>>, Error> {
    let mut read = Vec::new();
    let mut violations = Vec::new();
    for (index, line) in updates.split_inclusive(|byte| *byte == b'\n').enumerate() {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let mut fields = line.rsplitn(4, |byte| *byte == b' ');
        let mut field = || fields.next();
        match (field().and_then(id), field(), field().and_then(id), field()) {
            (Some(remote), Some(_), Some(local), Some(_)) => {
                read.push(Update { local, remote });
            }
            _ => violations.push(format!(
                "line {} is not `<local ref> <local id> <remote ref> <remote id>`",
                index + 1
            )),
        }
    }
    if violations.is_empty() {
        Ok(read)
    } else {
        Err(Error::rules(CHECK, &violations))
    }
}

/// `field` as an object id.
fn id(field: &[u8]) -> Option<&str> {
    std::str::from_utf8(field).ok().filter(|id| is_git_id(id))
}

/// Git's stand-in for the side of an update that does not exist.
fn is_zero(id: &str) -> bool {
    id.bytes().all(|byte| byte == b'0')
}

/// The commit `id` names, adding each annotated tag on the way to `texts`.
fn peel(root: &Path, id: &str, texts: &mut Vec<String>) -> Result<String, Error> {
    let mut id = id.to_owned();
    loop {
        let kind = git(root, &["cat-file", "-t"], std::slice::from_ref(&id))?;
        match kind.trim_end() {
            "commit" => return Ok(id),
            "tag" => {
                let tag = git(root, &["cat-file", "tag"], std::slice::from_ref(&id))?;
                let target = tag
                    .lines()
                    .next()
                    .and_then(|line| line.strip_prefix("object "))
                    .filter(|target| is_git_id(target))
                    .ok_or(Error::UnexpectedOutput("git cat-file tag"))?
                    .to_owned();
                texts.push(format!("annotated tag {id}\n{tag}"));
                id = target;
            }
            other => {
                return Err(Error::rule(
                    CHECK,
                    format!(
                        "{id} is a {other}, not a commit: the secret scan cannot read it, so the push is refused"
                    ),
                ));
            }
        }
    }
}

/// Whether this repository holds the commit `id` names.
fn has_commit(root: &Path, id: &str) -> Result<bool, Error> {
    git_command(root)
        .args(["cat-file", "-e", &format!("{id}^{{commit}}")])
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(Error::io("git cat-file -e"))
}

/// The entries `git log` writes for `revisions` with `options`, whose format
/// starts each with a NUL. No NUL is left for gitleaks to take the text for
/// a binary file.
fn entries(root: &Path, options: &[&str], revisions: &[String]) -> Result<Vec<String>, Error> {
    let log = git(root, &[&["log"], &LOG[..], options].concat(), revisions)?;
    Ok(log
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The first line of a [`MERGES`] entry and the lines the merge adds, or
/// `None` if it adds none. A combined diff marks each line of a hunk with
/// one column per parent, and one `@` more than that starts the hunk. A line
/// that a parent holds is not added here: it is in that parent's history.
fn added(merge: &str) -> Option<String> {
    let mut lines = merge.split('\n');
    let mut text = lines.next()?.to_owned();
    let label = text.len();
    let mut new_to_all = None;
    for line in lines {
        if line.starts_with("diff ") {
            // The `+++` line of a file's header is not content.
            new_to_all = None;
        } else if line.starts_with('@') {
            let marks = line.bytes().take_while(|byte| *byte == b'@');
            new_to_all = Some("+".repeat(marks.skip(1).count()));
        } else if let Some(content) = new_to_all
            .as_deref()
            .and_then(|columns| line.strip_prefix(columns))
        {
            text.push('\n');
            text.push_str(content);
        }
    }
    (text.len() > label).then_some(text)
}

/// Git in `root`, reading the objects a push sends and not their local
/// replacements.
fn git_command(root: &Path) -> Command {
    let mut command = git_in(root);
    command.env("GIT_NO_REPLACE_OBJECTS", "1");
    command
}

/// Git's output, which holds text in any encoding.
fn git(root: &Path, args: &[&str], revisions: &[String]) -> Result<String, Error> {
    let output = git_command(root)
        .args(args)
        .args(revisions)
        .stderr(Stdio::inherit())
        .output()
        .map_err(Error::io("git"))?;
    Error::check_status("git", output.status)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The scanner, run in the repository `root`.
struct Gitleaks<'a> {
    program: &'a Path,
    root: &'a Path,
}

impl Gitleaks<'_> {
    /// Scans the changes of the ordinary commits among `revisions`.
    fn scan_changes(&self, revisions: &[String]) -> Result<(), Error> {
        // gitleaks runs `git log` itself. The same command runs here first,
        // so that a range or an object Git cannot read refuses the push
        // whatever gitleaks makes of that failure.
        git(
            self.root,
            &[&["log", "-p", "-U0"], &LOG[..]].concat(),
            revisions,
        )?;
        let options = format!("--log-opts={} {}", LOG.join(" "), revisions.join(" "));
        match self.run(&["git", &options, "."], "")? {
            None => Ok(()),
            Some(places) => Err(found(places, "gitleaks:")),
        }
    }

    /// Scans `texts`, then scans them again with a made-up secret at the
    /// end. gitleaks must find that one: it shows that the rules are on and
    /// that the text is read to its end.
    fn scan_texts(&self, texts: &[String]) -> Result<(), Error> {
        let text = texts.join("\n");
        if self.run(&["stdin"], &text)?.is_some() {
            let mut places = Vec::new();
            for text in texts {
                if self.run(&["stdin"], text)?.is_some() {
                    places.extend(text.lines().next().map(str::to_owned));
                }
            }
            return Err(found(places, "in the"));
        }
        if self
            .run(&["stdin"], &format!("{text}\n{}\n", made_up_secret()))?
            .is_none()
        {
            return Err(incomplete(
                "it missed a made-up secret added after the commit messages",
            ));
        }
        Ok(())
    }

    /// One gitleaks run with `input` on its standard input: `None` if it
    /// found nothing, else where it did.
    fn run(&self, args: &[&str], input: &str) -> Result<Option<Vec<String>>, Error> {
        let mut command = Command::new(self.program);
        for name in REPOSITORY_ENV {
            command.env_remove(name);
        }
        let mut child = command
            .current_dir(self.root)
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            // A configuration the caller uses elsewhere could have no rules.
            .env_remove("GITLEAKS_CONFIG")
            .env_remove("GITLEAKS_CONFIG_TOML")
            .args(args)
            .args(["--no-banner", "--no-color", "--redact=100"])
            .args(["--log-level=error", &format!("--exit-code={FOUND}")])
            .args(["--report-format=json", "--report-path=-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    Error::rule(
                        CHECK,
                        "gitleaks is not installed: the hook needs it to scan outgoing commits",
                    )
                } else {
                    Error::io("run gitleaks")(error)
                }
            })?;
        let pipe = child.stdin.take();
        // The input has its own thread while the output is drained, so no
        // full pipe can hold both sides up. A pipe, not a file: the text may
        // hold a secret.
        let (written, output) = thread::scope(|scope| {
            let writer = thread::Builder::new().spawn_scoped(scope, move || match pipe {
                Some(mut pipe) => pipe.write_all(input.as_bytes()),
                None => Err(io::ErrorKind::BrokenPipe.into()),
            });
            let output = child.wait_with_output();
            let written = writer.and_then(|writer| {
                writer
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other("the writing thread panicked")))
            });
            (written, output)
        });
        let output = output.map_err(Error::io("read gitleaks' output"))?;
        let found = judge(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        )?;
        match written {
            Err(error) if found.is_none() => Err(incomplete(&format!(
                "it was not given all the text: {error}"
            ))),
            _ => Ok(found),
        }
    }
}

/// Reads one run's end. gitleaks is told to log only errors, so a message
/// beside a zero status is refused as a scan that may be incomplete.
fn judge(code: Option<i32>, report: &str, errors: &str) -> Result<Option<Vec<String>>, Error> {
    match code {
        Some(0) if errors.trim().is_empty() => Ok(None),
        Some(FOUND) => Ok(Some(fingerprints(report))),
        Some(code) => Err(incomplete(&format!(
            "exit status {code}, {}",
            match errors.trim() {
                "" => "no message",
                message => message,
            }
        ))),
        None => Err(incomplete("a signal ended it")),
    }
}

fn incomplete(reason: &str) -> Error {
    Error::rule(
        CHECK,
        format!("gitleaks did not complete the scan, so the push is refused: {reason}"),
    )
}

/// The findings' fingerprints, `<commit>:<file>:<rule>:<line>`. Nothing
/// else of the report is shown: its other fields quote the found line.
fn fingerprints(report: &str) -> Vec<String> {
    json::parse(report)
        .ok()
        .as_ref()
        .and_then(json::Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|finding| finding.get("Fingerprint")?.as_str())
        .map(str::to_owned)
        .collect()
}

/// The refusal for a finding. `places` may be empty: what refuses the push
/// is gitleaks' exit status, not its report.
fn found(places: Vec<String>, prefix: &str) -> Error {
    let mut violations: Vec<_> = places
        .into_iter()
        .map(|place| format!("possible secret, {prefix} {place}"))
        .collect();
    if violations.is_empty() {
        violations.push("possible secret, at a place gitleaks did not name".to_owned());
    }
    violations.push(ADVICE.to_owned());
    Error::Rules {
        check: CHECK,
        violations,
    }
}

/// A GitHub token in form only, built here so that no scanner takes this
/// source for a leak.
fn made_up_secret() -> String {
    let tail: String = ('0'..='9').chain('a'..='z').rev().collect();
    format!("ghp_{tail}")
}
