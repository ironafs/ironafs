// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pre-push hook: scans what a push sends for secrets with gitleaks,
//! then runs the local checks.
//!
//! Two scans cover a push. gitleaks reads the ordinary commits' changes
//! through its own `git log`, which gives each finding the fingerprint that
//! `.gitleaksignore` takes. The commit messages, the names and addresses of
//! authors and committers, the annotated tags and what a merge itself makes
//! are no part of those changes, so they are read here and handed over as
//! text.
//!
//! A merge is scanned as the whole files in which it differs from every
//! parent. A secret there counts only if no parent's version of the file
//! holds it: one that a parent holds is in that parent's history, which is
//! scanned within the limits below, or already sent. Git's rename
//! detection finds the parent's version of a renamed file; a file changed
//! too much for it counts as new.
//!
//! A commit counts as already sent only if Git says for this push that the
//! remote has it. Tracking branches can be out of date or belong to another
//! URL, so they leave nothing out: a new branch is scanned from its first
//! commit, except for what the push's other updates say the remote has.
//!
//! Not scanned: files Git treats as binary, except in a merge, the names of
//! files, branches and lightweight tags, and other commit headers, such as a
//! signature. gitleaks reads the lines each ordinary commit adds, so it finds
//! a secret whose parts come in different commits only where a merge makes it
//! whole. Its rules have limits of their own: one match can pass over a
//! secret on the next lines of the same text, and a rule that needs the very
//! end of a file does not match in the texts handed over here.
//!
//! The rules are gitleaks' defaults, whatever configuration the checkout or
//! the caller has. `.gitleaksignore` is read as the checkout holds it, so a
//! local change to it can hide a finding: the hook guards against a mistake,
//! not against the person who pushes.
//!
//! A clean scan proves that Git could make every patch, that every outgoing
//! commit's names and message were read, and that gitleaks read those texts
//! to their end. Two things escape that proof: what follows a NUL byte in a
//! message, which `git commit` refuses but an imported or directly written
//! commit can hold, and the rest of a text that itself holds the made-up
//! secret that marks the end. Nor does it prove that
//! gitleaks read the patches: one that fails only there, with status 0, an
//! empty report and no message, passes.
//!
//! What Git and gitleaks say on standard error during the scan is never
//! shown, since it can quote a file. Found text is held in ordinary memory,
//! here as in those two, and is not wiped. The scan has no time limit: it
//! runs in the terminal of the person who pushes, who can interrupt it.

use std::collections::BTreeSet;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Output, Stdio};
use std::thread;

use crate::fuzz::{command_in, is_git_id, is_zero_id};
use crate::{Command, Error, json, repository};

#[cfg(test)]
mod tests;

const CHECK: &str = "pre-push";

/// The status gitleaks is told to end with on a finding. Its default is 1,
/// which commands commonly use for any failure.
const FOUND: i32 = 3;

/// `git log` options that undo the caller's Git settings for the commit
/// header, the colours, the prefixes, the text conversion and the joining of
/// nearby changes, which would hide changes or give text that gitleaks does
/// not parse. Settings that
/// choose between two true patches, such as `diff.renames`, stay in force.
const LOG: [&str; 15] = [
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
    "--inter-hunk-context=0",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--no-diff-merges",
];

/// Each commit's author, committer and message, under a line with its id.
const MESSAGES: [&str; 1] = ["--format=%x00%H%n%an%n%ae%n%cn%n%ce%n%B"];

/// Lists the files in which a merge differs from every parent, with each
/// parent's version, found by content if the merge renamed the file.
const MERGED: [&str; 7] = [
    "diff-tree",
    "--no-commit-id",
    "--raw",
    "-c",
    "-r",
    "-M",
    "-z",
];

/// A gitleaks configuration that holds its default rules and nothing else.
const RULES: &str = "[extend]\nuseDefault = true\n";

const ADVICE: &str = "take each secret out of the commits, and first revoke one that was already \
                      pushed (.claude/skills/land-change/SKILL.md, section 0)";

/// Runs the pre-push hook for the updates Git writes to `input`.
///
/// # Errors
///
/// Returns an error if the input is malformed, gitleaks finds a secret, the
/// scan is seen to be incomplete (the module text names what is not seen),
/// or a local check fails.
pub(super) fn run(input: &mut impl Read, output: &mut impl Write) -> Result<(), Error> {
    let gitleaks = Gitleaks {
        program: Path::new("gitleaks"),
        root: &repository::root()?,
    };
    scan_then_check(&gitleaks, input, output, crate::check::run)
}

/// Runs the local checks, `check`, only after a clean scan.
fn scan_then_check<W: Write>(
    gitleaks: &Gitleaks<'_>,
    input: &mut impl Read,
    output: &mut W,
    check: impl FnOnce(&mut W) -> Result<(), Error>,
) -> Result<(), Error> {
    scan(gitleaks, input, output)?;
    check(output)
}

/// Something outside the ordinary commits' changes that a push sends.
struct Text {
    place: String,
    contents: String,
    /// The blobs whose secrets are no finding here.
    parents: Vec<String>,
}

/// Scans everything that the updates on `input` send.
fn scan(
    gitleaks: &Gitleaks<'_>,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<(), Error> {
    let mut updates = Vec::new();
    input
        .read_to_end(&mut updates)
        .map_err(Error::io("read pre-push updates"))?;
    let root = gitleaks.root;
    let mut commits = Vec::new();
    let mut texts = Vec::new();
    let mut known = Vec::new();
    for update in parse(&updates)? {
        // A deletion sends nothing, but tells what the remote holds.
        if !is_zero_id(update.local) {
            commits.push(peel(root, update.local, &mut texts)?);
        }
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
        let listed = git(root, &["rev-list"], &revisions)?;
        count = listed.lines().count();
        if count != 0 {
            gitleaks.scan_changes(&revisions)?;
            let log = git(root, &[&["log"], &LOG[..], &MESSAGES].concat(), &revisions)?;
            texts.extend(messages(&log, &listed)?);
            for merge in git(root, &["rev-list", "--merges"], &revisions)?.lines() {
                texts.extend(merged_files(root, merge)?);
            }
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
            (Some(remote), Some([_, ..]), Some(local), Some([_, ..])) => {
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

/// The commit `id` names, adding each annotated tag on the way to `texts`.
fn peel(root: &Path, id: &str, texts: &mut Vec<Text>) -> Result<String, Error> {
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
                texts.extend(tag_parts(&tag).into_iter().map(|part| Text {
                    place: format!("annotated tag {id}"),
                    contents: part.to_owned(),
                    parents: Vec::new(),
                }));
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

/// The parts of an annotated tag that are each scanned alone: its header
/// lines, with the tagger's line split into name, address and time, and its
/// message.
fn tag_parts(tag: &str) -> Vec<&str> {
    let (header, message) = tag.split_once("\n\n").unwrap_or((tag, ""));
    let mut parts = Vec::new();
    for line in header.lines() {
        match line.strip_prefix("tagger ") {
            Some(tagger) => parts.extend(tagger.split(['<', '>'])),
            None => parts.push(line),
        }
    }
    parts.push(message);
    parts
}

/// Whether this repository holds the commit `id` names.
fn has_commit(root: &Path, id: &str) -> Result<bool, Error> {
    scan_command(Path::new("git"), root)
        .args(["cat-file", "-e", &format!("{id}^{{commit}}")])
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(Error::io("git cat-file -e"))
}

/// The message of each commit, and each name and address on its own at the
/// first commit that has it, from a `log` in the form of [`MESSAGES`]. It
/// must hold the commits that `git rev-list` `listed`, in
/// the same order. Git writes nothing past a NUL in a message, so only a NUL
/// that starts an entry is in the log. `git commit` refuses one; the rest
/// of such a message is not read.
fn messages(log: &str, listed: &str) -> Result<Vec<Text>, Error> {
    let entries: Vec<_> = log
        .split('\0')
        .filter_map(|entry| entry.split_once('\n'))
        .collect();
    if entries.iter().map(|(id, _)| *id).ne(listed.lines()) {
        return Err(Error::rule(
            CHECK,
            "git log did not give the names and message of exactly the outgoing commits, so the \
             push is refused",
        ));
    }
    let mut identities = BTreeSet::new();
    let mut texts = Vec::new();
    for (id, contents) in entries {
        for (line, part) in contents.splitn(5, '\n').enumerate() {
            if line == 4 || identities.insert(part) {
                texts.push(Text {
                    place: format!("names or message of commit {id}"),
                    contents: part.to_owned(),
                    parents: Vec::new(),
                });
            }
        }
    }
    Ok(texts)
}

/// The files in which `merge` differs from every parent. The secrets of
/// their versions in the parents are no finding.
fn merged_files(root: &Path, merge: &str) -> Result<Vec<Text>, Error> {
    let list = git(root, &MERGED, &[merge.to_owned()])?;
    let mut records = repository::records(&list)?;
    let mut files = Vec::new();
    while let Some(versions) = records.next() {
        let (Some(mut versions), Some(path)) = (blobs(versions), records.next()) else {
            return Err(Error::UnexpectedOutput("git diff-tree"));
        };
        if let Some(Some(merged)) = versions.pop() {
            files.push(Text {
                place: format!("changes merge commit {merge} makes to {path:?}"),
                contents: blob(root, merged)?,
                parents: versions.into_iter().flatten().map(str::to_owned).collect(),
            });
        }
    }
    Ok(files)
}

/// The blob of each parent's version and then of the merged one, from Git's
/// `::<mode>... <id>... <status>` with a colon for each parent. A version is
/// `None` where the file is absent or a submodule.
fn blobs(versions: &str) -> Option<Vec<Option<&str>>> {
    let fields = versions.trim_start_matches(':');
    let parents = versions.len() - fields.len();
    let fields: Vec<_> = fields.split(' ').collect();
    let (modes, ids) = fields.split_at_checked(parents + 1)?;
    let (ids, status) = ids.split_at_checked(parents + 1)?;
    let whole = parents >= 2 && status.len() == 1 && ids.iter().all(|id| is_git_id(id));
    whole.then(|| {
        modes
            .iter()
            .zip(ids)
            .map(|(mode, id)| (!matches!(*mode, "000000" | "160000")).then_some(*id))
            .collect()
    })
}

fn blob(root: &Path, id: &str) -> Result<String, Error> {
    git(root, &["cat-file", "blob"], &[id.to_owned()])
}

/// `program`, which is Git or starts it, in `root`: it reads the objects a
/// push sends and not their local replacements.
fn scan_command(program: &Path, root: &Path) -> Command {
    let mut command = command_in(program, root);
    command
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        // Git prefers this to the `-U0` that gitleaks gives it.
        .env_remove("GIT_DIFF_OPTS");
    command
}

/// Git's output, which holds text in any encoding.
fn git(root: &Path, args: &[&str], revisions: &[String]) -> Result<String, Error> {
    let output = git_output(root, args, revisions, Stdio::piped())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Runs Git, which must succeed, with its standard output sent to `stdout`.
fn git_output(
    root: &Path,
    args: &[&str],
    revisions: &[String],
    stdout: Stdio,
) -> Result<Output, Error> {
    let output = scan_command(Path::new("git"), root)
        .args(args)
        .args(revisions)
        .stdout(stdout)
        .stderr(Stdio::null())
        .output()
        .map_err(Error::io("git"))?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(Error::rule(
            CHECK,
            format!(
                "`git {} {}` ended with {}, so the push is refused: its message is not shown, \
                 since it could quote a secret; run the command by hand to see it",
                args.join(" "),
                revisions.join(" "),
                output.status
            ),
        ))
    }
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
        // whatever gitleaks makes of that failure. The patches themselves can
        // be the whole history, so they are not kept.
        git_output(
            self.root,
            &[&["log", "-p", "-U0"], &LOG[..]].concat(),
            revisions,
            Stdio::null(),
        )?;
        let options = format!("--log-opts={} {}", LOG.join(" "), revisions.join(" "));
        // Only the fingerprints are shown: other fields quote the found line.
        match self.run(&["git", &options, ".", "--redact=100"], "", "Fingerprint")? {
            None => Ok(()),
            Some(places) => Err(found(places, "gitleaks:")),
        }
    }

    /// Scans each of `texts` alone, since a rule that reads across the end of
    /// one could pass over a secret at the start of the next. A secret that a
    /// parent holds is left out.
    fn scan_texts(&self, texts: &[Text]) -> Result<(), Error> {
        let mut places = Vec::new();
        for text in texts {
            let mut secrets = self.secrets(&text.contents)?;
            for parent in &text.parents {
                if secrets.is_empty() {
                    break;
                }
                let held = self.secrets(&blob(self.root, parent)?)?;
                secrets.retain(|secret| !held.contains(secret));
            }
            if !secrets.is_empty() {
                places.push(text.place.clone());
            }
        }
        // One tag or commit can hold secrets in several of its texts.
        places.dedup();
        if places.is_empty() {
            Ok(())
        } else {
            Err(found(places, "in the"))
        }
    }

    /// The secrets in `text`, which are never to be shown. gitleaks must
    /// also find a made-up one after the text: it shows that the rules are
    /// on and, unless the text itself holds the same made-up secret, that it
    /// is read to its end. The line between them keeps a rule from reading
    /// the made-up secret as the value of a last word. The first line is
    /// there because gitleaks passes over a text that starts as a binary
    /// file does; if it still skips one, it misses the made-up secret too.
    fn secrets(&self, text: &str) -> Result<Vec<String>, Error> {
        let made_up = made_up_secret();
        let input = format!("#\n{text}\n#\n{made_up}\n");
        let mut secrets = self.run(&["stdin"], &input, "Secret")?.unwrap_or_default();
        let last = secrets.iter().rposition(|secret| *secret == made_up);
        let last =
            last.ok_or_else(|| incomplete("it missed a made-up secret added after the text"))?;
        secrets.remove(last);
        Ok(secrets)
    }

    /// One gitleaks run with `input` on its standard input: `None` if it
    /// found nothing, else the `field` of each finding.
    fn run(&self, args: &[&str], input: &str, field: &str) -> Result<Option<Vec<String>>, Error> {
        let mut child = scan_command(self.program, self.root)
            // A configuration the caller uses elsewhere could have no rules.
            // gitleaks prefers the first variable to the second, and the
            // second to a `.gitleaks.toml` in the checkout.
            .env_remove("GITLEAKS_CONFIG")
            .env("GITLEAKS_CONFIG_TOML", RULES)
            .args(args)
            .args(["--no-banner", "--no-color", "--ignore-gitleaks-allow"])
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
            output.stderr.trim_ascii().is_empty(),
            field,
        )?;
        written.map_err(|error| incomplete(&format!("it was not given all the text: {error}")))?;
        Ok(found)
    }
}

/// Reads one run's end. gitleaks is told to log only errors, so unless it
/// was `silent` the scan may be incomplete and is refused, whatever the
/// status. Its message is never shown, since it could quote a secret.
fn judge(
    code: Option<i32>,
    report: &str,
    silent: bool,
    field: &str,
) -> Result<Option<Vec<String>>, Error> {
    match code {
        Some(0) if silent && is_empty(report) => Ok(None),
        Some(0) if silent => Err(incomplete(
            "exit status 0 with a report that is not empty, which is not shown, since it could \
             quote a secret",
        )),
        Some(FOUND) if silent => Ok(Some(fields(report, field))),
        Some(code) => Err(incomplete(&format!(
            "exit status {code}, {}",
            if silent {
                "no message"
            } else {
                "its message is not shown, since it could quote a secret"
            }
        ))),
        None => Err(incomplete("a signal ended it")),
    }
}

/// Whether gitleaks' report names no finding: nothing, or an empty list.
fn is_empty(report: &str) -> bool {
    report.trim_ascii().is_empty()
        || json::parse(report)
            .is_ok_and(|report| report.as_array().is_some_and(<[json::Value]>::is_empty))
}

fn incomplete(reason: &str) -> Error {
    Error::rule(
        CHECK,
        format!("gitleaks did not complete the scan, so the push is refused: {reason}"),
    )
}

/// The `field` of each finding in gitleaks' report, such as `Fingerprint`:
/// `<commit>:<file>:<rule>:<line>`. None is given if one finding lacks it.
fn fields(report: &str, field: &str) -> Vec<String> {
    json::parse(report)
        .ok()
        .as_ref()
        .and_then(json::Value::as_array)
        .unwrap_or_default()
        .iter()
        .map(|finding| Some(finding.get(field)?.as_str()?.to_owned()))
        .collect::<Option<_>>()
        .unwrap_or_default()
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
    Error::rules(CHECK, &violations)
}

/// A GitHub token in form only, built here so that no scanner takes this
/// source for a leak.
fn made_up_secret() -> String {
    let tail: String = ('0'..='9').chain('a'..='z').rev().collect();
    format!("ghp_{tail}")
}
