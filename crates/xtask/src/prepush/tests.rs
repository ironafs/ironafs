// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pre-push scan: Git's update lines, gitleaks' answers, and
//! whole scans of planted repositories. On Unix a stand-in script takes
//! gitleaks' place, so that these run without it; one ignored test runs the
//! same pushes with the installed gitleaks.

use std::ffi::OsStr;
use std::path::Path;

use super::{Update, blobs, fields, judge, messages, parse, scan_command, tag_parts};
use crate::Error;

const LOCAL: &str = "1111111111111111111111111111111111111111";
const REMOTE: &str = "2222222222222222222222222222222222222222";

/// The violations of a refusal by this hook.
#[track_caller]
fn refusal<T: std::fmt::Debug>(result: Result<T, Error>) -> Vec<String> {
    match result {
        Err(Error::Rules {
            check: "pre-push",
            violations,
        }) => violations,
        other => panic!("expected a pre-push refusal, got {other:?}"),
    }
}

/// The refusal when gitleaks did not read everything, for `reason`.
fn incomplete(reason: &str) -> [String; 1] {
    [format!(
        "gitleaks did not complete the scan, so the push is refused: {reason}"
    )]
}

#[test]
fn parse_reads_each_update_and_a_local_ref_with_spaces() {
    let sha256 = "a".repeat(64);
    let updates = format!(
        "refs/heads/t {LOCAL} refs/heads/t {REMOTE}\nHEAD@{{1 day ago}} {sha256} refs/heads/u {sha256}\n"
    );
    assert_eq!(
        parse(updates.as_bytes()).unwrap(),
        [
            Update {
                local: LOCAL,
                remote: REMOTE
            },
            Update {
                local: &sha256,
                remote: &sha256
            },
        ]
    );
    assert_eq!(parse(b"").unwrap(), []);
}

#[test]
fn parse_reads_a_ref_name_that_is_not_utf8() {
    let updates = [
        b"refs/heads/\xff ",
        LOCAL.as_bytes(),
        b" refs/heads/\xff ",
        REMOTE.as_bytes(),
        b"\n",
    ]
    .concat();
    assert_eq!(
        parse(&updates).unwrap(),
        [Update {
            local: LOCAL,
            remote: REMOTE
        }]
    );
}

#[test]
fn parse_refuses_a_malformed_update() {
    for line in [
        String::new(),
        "refs/heads/t".to_owned(),
        format!("refs/heads/t {LOCAL} refs/heads/t"),
        format!("refs/heads/t xyz refs/heads/t {REMOTE}"),
        format!("refs/heads/t {LOCAL} refs/heads/t {REMOTE} extra"),
        format!("refs/heads/t {LOCAL} refs/heads/t {REMOTE}0"),
        format!(" {LOCAL} refs/heads/t {REMOTE}"),
        format!("refs/heads/t {LOCAL}  {REMOTE}"),
    ] {
        let updates = format!("refs/heads/t {LOCAL} refs/heads/t {REMOTE}\n{line}\n");
        assert_eq!(
            refusal(parse(updates.as_bytes())),
            ["line 2 is not `<local ref> <local id> <remote ref> <remote id>`"],
            "{line}"
        );
    }
}

#[test]
fn blobs_reads_each_version_and_refuses_another_form() {
    let zero = "0".repeat(40);
    assert_eq!(
        blobs(&format!(
            ":::100644 000000 160000 120000 {LOCAL} {zero} {REMOTE} {REMOTE} MAM"
        ))
        .unwrap(),
        [Some(LOCAL), None, None, Some(REMOTE)]
    );
    for other in [
        String::new(),
        "::100644 100644 100644".to_owned(),
        format!("::100644 100644 100644 {LOCAL} {LOCAL} MM"),
        format!("::100644 100644 {LOCAL} {LOCAL} {REMOTE} MM"),
        format!("100644 {LOCAL} M"),
        format!(":100644 100644 {LOCAL} {REMOTE} M"),
        format!("::100644 100644 100644 {LOCAL} {LOCAL} {REMOTE}"),
        format!("::100644 100644 100644 {LOCAL} {LOCAL} {REMOTE} M M"),
    ] {
        assert_eq!(blobs(&other), None, "{other}");
    }
}

#[test]
fn tag_parts_are_the_header_lines_the_tagger_s_fields_and_the_message() {
    assert_eq!(
        tag_parts("object 1\ntag a=>b\ntagger N <n@b> 1 +0000\n\na <b>\n\nc\n"),
        [
            "object 1",
            "tag a=>b",
            "N ",
            "n@b",
            " 1 +0000",
            "a <b>\n\nc\n"
        ]
    );
    assert_eq!(tag_parts("object 1\ntag a"), ["object 1", "tag a", ""]);
}

#[test]
fn scan_command_ignores_replacements_and_the_caller_s_diff_options() {
    let command = scan_command(Path::new("git"), Path::new("."));
    let variables: Vec<_> = command.get_envs().collect();
    for (name, value) in [
        ("GIT_NO_REPLACE_OBJECTS", Some("1")),
        ("GIT_DIFF_OPTS", None),
    ] {
        let variable = (OsStr::new(name), value.map(OsStr::new));
        assert!(variables.contains(&variable), "{variables:?}");
    }
}

#[test]
fn messages_refuse_a_log_that_is_not_of_the_listed_commits() {
    let listed = format!("{LOCAL}\n{REMOTE}\n");
    let first = format!("\0{LOCAL}\nA\na@b\nC\na@b\na\n\nb\n");
    let second = format!("\0{REMOTE}\nA\na@b\nD\na@b\nA");
    let read = messages(&format!("{first}{second}"), &listed).unwrap();
    let read: Vec<_> = read
        .iter()
        .map(|text| (text.place.clone(), &*text.contents))
        .collect();
    assert_eq!(
        read,
        [
            (LOCAL, "A"),
            (LOCAL, "a@b"),
            (LOCAL, "C"),
            (LOCAL, "a\n\nb\n"),
            (REMOTE, "D"),
            (REMOTE, "A"),
        ]
        .map(|(id, part)| (format!("names or message of commit {id}"), part))
    );
    for log in [
        String::new(),
        first.clone(),
        // An entry that ends within its id.
        format!("{first}\0{REMOTE}"),
        // As many entries, but one commit twice.
        format!("{first}{first}"),
        format!("{first}{second}{second}"),
    ] {
        assert_eq!(
            refusal(messages(&log, &listed).map(|texts| texts.len())),
            [
                "git log did not give the names and message of exactly the outgoing commits, so \
                 the push is refused"
            ],
            "{log:?}"
        );
    }
}

#[test]
fn judge_is_clean_only_on_a_silent_zero_status() {
    for report in ["", "[]\n"] {
        assert_eq!(judge(Some(0), report, true, "Secret").unwrap(), None);
    }
    let not_shown = "its message is not shown, since it could quote a secret";
    for (code, silent, reason) in [
        (Some(0), false, format!("exit status 0, {not_shown}")),
        (Some(3), false, format!("exit status 3, {not_shown}")),
        (Some(1), true, "exit status 1, no message".to_owned()),
        (Some(126), false, format!("exit status 126, {not_shown}")),
        (None, true, "a signal ended it".to_owned()),
    ] {
        assert_eq!(
            refusal(judge(code, "[]", silent, "Secret")),
            incomplete(&reason)
        );
    }
}

#[test]
fn judge_refuses_a_zero_status_that_the_report_contradicts() {
    for report in [
        r#"[{"Fingerprint":"c:f:r:1","Secret":"it"}]"#,
        "not JSON",
        "{}",
    ] {
        assert_eq!(
            refusal(judge(Some(0), report, true, "Secret")),
            incomplete(
                "exit status 0 with a report that is not empty, which is not shown, since it \
                 could quote a secret"
            ),
            "{report}"
        );
    }
}

#[test]
fn judge_takes_a_finding_even_without_a_readable_report() {
    assert_eq!(
        judge(Some(3), "not JSON", true, "Fingerprint").unwrap(),
        Some(Vec::new())
    );
}

#[test]
fn fields_give_no_other_field_of_the_report() {
    let report = r#"[{"RuleID":"r","Match":"the line","Secret":"it","Fingerprint":"c:f:r:1"},
                     {"Fingerprint":"c:g:r:2"}]"#;
    assert_eq!(fields(report, "Fingerprint"), ["c:f:r:1", "c:g:r:2"]);
    // The second finding has no such field, so what was found is not known.
    assert_eq!(fields(report, "Secret"), [] as [&str; 0]);
}

#[cfg(unix)]
mod planted {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{incomplete, refusal};
    use crate::Error;
    use crate::fixture::{self, git, write_file};
    use crate::fuzz::{REPOSITORY_ENV, git_in};
    use crate::prepush::{ADVICE, Gitleaks, LOG, made_up_secret, scan_then_check};
    use crate::repository::git_text;

    /// gitleaks' part in a scan: it reads the changes through the `git log`
    /// options it is given, but not the messages there, or the text on
    /// standard input. If a token or two halves on lines of their own are
    /// there, it ends with status 3 and a report. It fails if it is not given
    /// the rules or an option it needs.
    const STAND_IN: &str = r#"#!/bin/sh
export LC_ALL=C
for arg; do
  case $arg in
  --log-opts=*) options=${arg#--log-opts=} ;;
  --ignore-gitleaks-allow) all=yes ;;
  --redact=100) redacted=yes ;;
  esac
done
[ "$all" ] && [ "$GITLEAKS_CONFIG_TOML" = '[extend]
useDefault = true
' ] || exit 1
[ "$GITLEAKS_CONFIG$GIT_DIR$GIT_WORK_TREE$GIT_INDEX_FILE$GIT_COMMON_DIR$GIT_DIFF_OPTS" ] && exit 1
case $1 in
git)
  [ "$redacted" ] || exit 1
  git log -p -U0 $options > "$0.read" || exit 1
  grep -Eq '^[+].*ghp_[0-9a-z]{36}' "$0.read" || exit 0
  echo '[{"Secret":"REDACTED","Fingerprint":"commit:file:rule:1"}]'
  ;;
stdin)
  tr '\n' '|' > "$0.read"
  found=$(grep -aEo 'ghp_[0-9a-z]{36}|one half[|]other half' "$0.read") || exit 0
  echo "[$(echo "$found" | sed 's/.*/{"Secret":"&"}/' | paste -sd , -)]"
  ;;
esac
exit 3
"#;

    /// A repository with one pushed commit on `main`, a bare `origin`
    /// beside it, and a hook that keeps what Git tells it and refuses.
    struct Planted {
        dir: PathBuf,
        work: PathBuf,
        gitleaks: PathBuf,
    }

    impl Planted {
        fn new(test: &str) -> Self {
            let dir = fixture::test_dir(test).unwrap();
            let work = dir.join("work");
            let gitleaks = dir.join("stand-in");
            script(&gitleaks, STAND_IN);
            git(&dir, &["init", "-q", "--bare", "-b", "main", "origin.git"]).unwrap();
            git(&dir, &["init", "-q", "-b", "main", "work"]).unwrap();
            for (name, value) in [
                ("user.name", "Fixture"),
                ("user.email", "fixture@example.invalid"),
                ("commit.gpgSign", "false"),
                ("tag.gpgSign", "false"),
                ("core.hooksPath", ".git/hooks"),
            ] {
                git(&work, &["config", name, value]).unwrap();
            }
            git(&work, &["remote", "add", "origin", "../origin.git"]).unwrap();
            script(
                &work.join(".git/hooks/pre-push"),
                "#!/bin/sh\ncat > ../updates\nexit 1\n",
            );
            let planted = Self {
                dir,
                work,
                gitleaks,
            };
            planted.commit("base.txt", "base\n", "base");
            planted.git(&["push", "-q", "--no-verify", "origin", "main"]);
            planted
        }

        #[track_caller]
        fn git(&self, args: &[&str]) {
            git(&self.work, args).unwrap();
        }

        /// Commits `contents` at `path` and returns the commit's id.
        #[track_caller]
        fn commit(&self, path: &str, contents: &str, message: &str) -> String {
            write_file(&self.work.join(path), contents).unwrap();
            self.git(&["add", "--", path]);
            self.git(&["commit", "-q", "-m", message]);
            self.id("HEAD")
        }

        #[track_caller]
        fn id(&self, revision: &str) -> String {
            let id = git_text(&self.work, &["rev-parse", revision]).unwrap();
            id.trim_end().to_owned()
        }

        /// Scans what `git push <args>` hands to the hook.
        #[track_caller]
        fn push(&self, args: &[&str]) -> Result<String, Error> {
            let updates = self.dir.join("updates");
            write_file(&updates, "the hook did not run").unwrap();
            let refused = git(&self.work, &[&["push", "-q"], args].concat());
            assert!(matches!(refused, Err(Error::Failed { .. })), "{refused:?}");
            self.scan(&fs::read(updates).unwrap())
        }

        /// Commits the index as a merge of `parents` and scans a push of it to
        /// a remote that holds them. Returns the merge's id too.
        #[track_caller]
        fn scan_merge(&self, parents: &[&str]) -> (String, Result<String, Error>) {
            let tree = git_text(&self.work, &["write-tree"]).unwrap();
            let mut args = vec!["commit-tree", "-m", "merge", tree.trim_end()];
            let mut updates = Vec::new();
            for parent in parents {
                args.extend(["-p", parent]);
                let id = self.id(parent);
                updates.push(format!("refs/heads/p {id} refs/heads/p {id}\n"));
            }
            let merge = git_text(&self.work, &args).unwrap().trim_end().to_owned();
            let absent = "0".repeat(40);
            updates.push(format!(
                "refs/heads/merge {merge} refs/heads/merge {absent}\n"
            ));
            let result = self.scan(updates.concat().as_bytes());
            (merge, result)
        }

        /// Commits each of `versions` of one file on `main`, as the parents of
        /// a merge, and returns their ids.
        #[track_caller]
        fn parents(&self, versions: &[&str]) -> Vec<String> {
            versions
                .iter()
                .map(|version| {
                    self.git(&["checkout", "-q", "-f", "--detach", "main"]);
                    self.commit("a.txt", version, "parent")
                })
                .collect()
        }

        /// Scans a merge that makes `merged` of the parents' `versions` of one
        /// file.
        #[track_caller]
        fn scan_merged_file(
            &self,
            versions: &[&str],
            merged: &str,
        ) -> (String, Result<String, Error>) {
            let parents = self.parents(versions);
            write_file(&self.work.join("a.txt"), merged).unwrap();
            self.git(&["add", "a.txt"]);
            self.scan_merge(&parents.iter().map(String::as_str).collect::<Vec<_>>())
        }

        fn scan(&self, updates: &[u8]) -> Result<String, Error> {
            self.scan_then_check(updates, |_| Ok(()))
        }

        /// Scans `updates` as the hook does, with `check` as the local checks.
        fn scan_then_check(
            &self,
            updates: &[u8],
            check: impl FnOnce(&mut Vec<u8>) -> Result<(), Error>,
        ) -> Result<String, Error> {
            let gitleaks = Gitleaks {
                program: &self.gitleaks,
                root: &self.work,
            };
            let mut output = Vec::new();
            scan_then_check(&gitleaks, &mut &*updates, &mut output, check)
                .map(|()| String::from_utf8(output).unwrap())
        }
    }

    impl Drop for Planted {
        fn drop(&mut self) {
            let _ = fixture::remove_dir(&self.dir);
        }
    }

    fn script(path: &Path, text: &str) {
        write_file(path, text).unwrap();
        fixture::executable(path).unwrap();
    }

    fn clean(commits: usize) -> String {
        format!("pre-push: gitleaks found no secret in {commits} outgoing commits\n")
    }

    const NOTHING: &str = "pre-push: nothing to scan, the push sends no new commit or tag\n";

    /// The refusal for one finding in the text scan.
    fn in_the(place: &str) -> Vec<String> {
        vec![
            format!("possible secret, in the {place}"),
            ADVICE.to_owned(),
        ]
    }

    /// The refusal when Git's `command` cannot read what it is given.
    fn git_failed(command: &str) -> Vec<String> {
        vec![format!(
            "`git {command}` ended with exit status: 128, so the push is refused: its message is \
             not shown, since it could quote a secret; run the command by hand to see it"
        )]
    }

    /// The update line for a new ref at `id`.
    fn new_ref(id: &str) -> String {
        format!("refs/heads/t {id} refs/heads/t {}\n", "0".repeat(40))
    }

    /// The refusal for one finding of the stand-in in the changes.
    fn in_changes() -> Vec<String> {
        vec![
            "possible secret, gitleaks: commit:file:rule:1".to_owned(),
            ADVICE.to_owned(),
        ]
    }

    #[test]
    fn scan_passes_a_clean_branch_and_reads_a_new_one_from_its_first_commit() {
        let planted = Planted::new("prepush-clean");
        planted.commit("a.txt", "a\n", "a");
        assert_eq!(planted.push(&["origin", "main"]).unwrap(), clean(1));
        planted.git(&["checkout", "-q", "-b", "topic"]);
        planted.commit("b.txt", "b\n", "b");
        assert_eq!(planted.push(&["origin", "topic"]).unwrap(), clean(3));
    }

    #[test]
    fn scan_reads_a_commit_that_only_a_tracking_branch_says_the_remote_holds() {
        let planted = Planted::new("prepush-tracking");
        planted.git(&["checkout", "-q", "-b", "topic"]);
        planted.commit("a.txt", &made_up_secret(), "a");
        planted.git(&["update-ref", "refs/remotes/origin/topic", "HEAD"]);
        assert_eq!(refusal(planted.push(&["origin", "topic"])), in_changes());
    }

    #[test]
    fn scan_refuses_a_secret_in_a_commit_whatever_the_git_configuration() {
        let planted = Planted::new("prepush-change");
        planted.commit("b.txt", "1\n2\n3\n", "one");
        planted.commit("b.txt", "4\n2\n5\n", "two");
        let id = planted.commit("a.txt", &format!("{}\n", made_up_secret()), "a");
        // Git's settings show a submodule, a signature and a message that is
        // not ASCII in several ways.
        let signer = planted.dir.join("signer");
        script(
            &signer,
            "#!/bin/sh\ncat > /dev/null\necho '[GNUPG:] SIG_CREATED ' >&2\n\
             echo '-----BEGIN PGP SIGNATURE-----'\n",
        );
        for (name, value) in [
            ("gpg.format", "openpgp"),
            ("gpg.openpgp.program", signer.to_str().unwrap()),
        ] {
            planted.git(&["config", name, value]);
        }
        let submodule = format!("160000,{id},submodule");
        planted.git(&["update-index", "--add", "--cacheinfo", &submodule]);
        planted.git(&["commit", "-q", "-S", "-m", "\u{e9}"]);
        planted.commit("a.txt", "gone\n", "b");
        // A new branch, so that the root commit is read too.
        let read = || {
            assert_eq!(refusal(planted.push(&["origin", "main:new"])), in_changes());
            fs::read_to_string(planted.gitleaks.with_extension("read")).unwrap()
        };
        let before = read();
        let attributes = planted.work.join(".git/info/attributes");
        write_file(&attributes, "*.txt diff=hide\n").unwrap();
        // The push sends the commit, not what replaces it here.
        planted.git(&["replace", &id, "HEAD~3"]);
        for (name, value) in [
            ("color.ui", "always"),
            ("diff.noprefix", "true"),
            ("diff.hide.textconv", "true"),
            ("diff.interHunkContext", "1"),
            ("diff.submodule", "log"),
            ("format.pretty", "oneline"),
            ("i18n.logOutputEncoding", "ISO-8859-1"),
            ("log.abbrevCommit", "true"),
            ("log.date", "unix"),
            ("log.decorate", "full"),
            ("log.showRoot", "false"),
            ("log.showSignature", "true"),
        ] {
            planted.git(&["config", name, value]);
        }
        let read = read();
        assert_eq!(read, before);
        assert!(read.starts_with("commit "), "{read}");
        assert!(read.contains("\ndiff --git a/a.txt b/a.txt\n"), "{read}");
        // Two changes near each other stay apart.
        assert!(read.contains("\n@@ -3 +3 @@"), "{read}");
    }

    #[test]
    fn scan_refuses_a_secret_only_in_a_message() {
        let planted = Planted::new("prepush-message");
        let id = planted.commit("a.txt", "a\n", &format!("a\n\n{}", made_up_secret()));
        planted.commit("a.txt", "b\n", "b");
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            in_the(&format!("names or message of commit {id}"))
        );
    }

    #[test]
    fn scan_refuses_a_secret_only_in_a_name_or_address() {
        let planted = Planted::new("prepush-names");
        let secret = made_up_secret();
        let fixture = ("Fixture", "fixture@example.invalid");
        let address = format!("{secret}@example.invalid");
        let (name, address) = ((secret.as_str(), fixture.1), (fixture.0, address.as_str()));
        for (author, committer) in [
            (name, fixture),
            (address, fixture),
            (fixture, name),
            (fixture, address),
        ] {
            planted.git(&["checkout", "-q", "-B", "topic", "main"]);
            planted.git(&[
                "-c",
                &format!("user.name={}", committer.0),
                "-c",
                &format!("user.email={}", committer.1),
                "commit",
                "-q",
                "--allow-empty",
                &format!("--author={} <{}>", author.0, author.1),
                "-m",
                "a",
            ]);
            let id = planted.id("HEAD");
            assert_eq!(
                refusal(planted.push(&["origin", "topic"])),
                in_the(&format!("names or message of commit {id}"))
            );
        }
    }

    #[test]
    fn scan_refuses_a_secret_only_in_an_annotated_tag_of_a_pushed_commit() {
        let planted = Planted::new("prepush-tag");
        planted.git(&["tag", "-a", "-m", "fine", "one"]);
        assert_eq!(planted.push(&["origin", "one"]).unwrap(), clean(1));
        planted.git(&["tag", "-a", "-m", &made_up_secret(), "two"]);
        let id = planted.id("two");
        assert_eq!(
            refusal(planted.push(&["origin", "one", "two"])),
            in_the(&format!("annotated tag {id}"))
        );
        let secret = made_up_secret();
        for (tag, name, address) in [
            ("three", secret.as_str(), "fixture@example.invalid"),
            ("four", "Fixture", secret.as_str()),
            (secret.as_str(), "Fixture", "fixture@example.invalid"),
        ] {
            let (name, address) = (format!("user.name={name}"), format!("user.email={address}"));
            planted.git(&["-c", &name, "-c", &address, "tag", "-a", "-m", "fine", tag]);
            assert_eq!(
                refusal(planted.push(&["origin", tag])),
                in_the(&format!("annotated tag {}", planted.id(tag)))
            );
        }
        // A tag of a tag: each one on the way to the commit is read.
        planted.git(&["tag", "-a", "-m", "fine", "over-one", "one"]);
        assert_eq!(planted.push(&["origin", "over-one"]).unwrap(), clean(1));
        planted.git(&["tag", "-a", "-m", "fine", "over-two", "two"]);
        assert_eq!(
            refusal(planted.push(&["origin", "over-two"])),
            in_the(&format!("annotated tag {id}"))
        );
        planted.git(&["tag", "-a", "-m", &secret, "secret-over-one", "one"]);
        assert_eq!(
            refusal(planted.push(&["origin", "secret-over-one"])),
            in_the(&format!("annotated tag {}", planted.id("secret-over-one")))
        );
        // Moving a tag the remote holds sends the new tag and no commit.
        planted.git(&["push", "-q", "--no-verify", "origin", "one"]);
        planted.git(&["tag", "-f", "-a", "-m", "still fine", "one"]);
        assert_eq!(
            planted.push(&["--force", "origin", "one"]).unwrap(),
            clean(0)
        );
        planted.git(&["tag", "-f", "one", "two"]);
        assert_eq!(
            refusal(planted.push(&["--force", "origin", "one"])),
            in_the(&format!("annotated tag {id}"))
        );
    }

    #[test]
    fn scan_refuses_a_secret_that_only_a_merge_makes() {
        let planted = Planted::new("prepush-merge");
        let secret = made_up_secret();
        let (one, other, whole) = ("one half\n", "other half\n", "one half\nother half\n");
        let long = "a line\n".repeat(2000);
        for (versions, merged) in [
            // New to every parent, also at the end of a file without a final
            // newline and after a NUL, in what Git takes for a text (it looks
            // for a NUL near the start) and for a binary file.
            (&["a\n", "b\n"][..], &*format!("a\n{secret}\nb\n")),
            (&["a\n", "b\n"], &secret),
            (&["a\n", "b\n"], &format!("{long}b\0{secret}\n")),
            (&["a\n", "b\n"], &format!("a\nb\0c\n{secret}\n")),
            // Put together from what two, three and four parents hold.
            (&[one, other], whole),
            (&["a\n", one, other], whole),
            (&[one, "a\n", "b\n", other], whole),
            // Put together with a line that every parent holds, or by taking
            // out the line between.
            (&["one half\na\n", "one half\nb\n"], whole),
            (&["one half\na\nother half\n", "b\n"], whole),
        ] {
            let (id, result) = planted.scan_merged_file(versions, merged);
            assert_eq!(
                refusal(result),
                in_the(&format!("changes merge commit {id} makes to \"a.txt\"")),
                "{versions:?} {merged:?}"
            );
        }
    }

    #[test]
    fn scan_passes_a_merge_of_a_secret_that_a_parent_holds() {
        let planted = Planted::new("prepush-merge-held");
        let secret = made_up_secret();
        let held = format!("{secret}\na\n");
        for (versions, merged) in [
            // Beside a new line, taken out, and without its final newline.
            (&[&*held, "b\n"][..], &*format!("{secret}\nnew\n")),
            (&["b\n", "c\n", &held], &format!("{secret}\nnew\n")),
            (&[&held, "b\n"], "a\nb\n"),
            (&[&held, "b\n"], &secret),
            (
                &["one half\nother half\n", "b\n"],
                "one half\nother half\nb\n",
            ),
        ] {
            let (_, result) = planted.scan_merged_file(versions, merged);
            assert_eq!(result.unwrap(), clean(1), "{versions:?} {merged:?}");
        }
    }

    #[test]
    fn scan_refuses_a_new_secret_beside_one_that_a_parent_holds() {
        let planted = Planted::new("prepush-merge-beside");
        let held = format!("{}\n", made_up_secret());
        let merged = format!("{held}one half\nother half\n");
        let (id, result) = planted.scan_merged_file(&[&held, "b\n"], &merged);
        assert_eq!(
            refusal(result),
            in_the(&format!("changes merge commit {id} makes to \"a.txt\""))
        );
    }

    #[test]
    fn scan_passes_a_merge_that_renames_a_file_or_changes_no_text() {
        let planted = Planted::new("prepush-merge-rename");
        let lines = "a line that stays\n".repeat(20);
        planted.commit("a.txt", &format!("{}\n{lines}", made_up_secret()), "a");
        planted.commit("gone.txt", "in both parents\n", "gone");
        let parents: Vec<_> = ["b.txt", "c.txt"]
            .iter()
            .map(|path| {
                planted.git(&["checkout", "-q", "--detach", "main"]);
                planted.commit(path, "parent\n", path)
            })
            .collect();
        planted.git(&["mv", "a.txt", "d.txt"]);
        let renamed = format!("{}\n{lines}new\n", made_up_secret());
        write_file(&planted.work.join("d.txt"), &renamed).unwrap();
        planted.git(&["add", "d.txt"]);
        planted.git(&["update-index", "--chmod=+x", "base.txt"]);
        planted.git(&["rm", "-q", "--cached", "gone.txt"]);
        let submodule = format!("160000,{},submodule", parents[0]);
        planted.git(&["update-index", "--add", "--cacheinfo", &submodule]);
        let (_, result) = planted.scan_merge(&[&parents[0], &parents[1]]);
        assert_eq!(result.unwrap(), clean(1));

        // A secret that the merge adds to the renamed file is found.
        let added = made_up_secret().replace("ghp_z", "ghp_0");
        write_file(&planted.work.join("d.txt"), &format!("{renamed}{added}\n")).unwrap();
        planted.git(&["add", "d.txt"]);
        let (id, result) = planted.scan_merge(&[&parents[0], &parents[1]]);
        assert_eq!(
            refusal(result),
            in_the(&format!("changes merge commit {id} makes to \"d.txt\""))
        );
    }

    #[test]
    fn scan_reads_a_forced_push_over_an_unknown_commit() {
        let planted = Planted::new("prepush-force");
        let origin = planted.dir.join("origin.git");
        let theirs = git_text(
            &origin,
            &[
                "-c",
                "user.name=Other",
                "-c",
                "user.email=other@example.invalid",
                "commit-tree",
                "-p",
                "main",
                "-m",
                "theirs",
                "main^{tree}",
            ],
        )
        .unwrap();
        let theirs = theirs.trim_end();
        git(&origin, &["update-ref", "refs/heads/main", theirs]).unwrap();

        planted.commit("a.txt", "a\n", "a");
        assert_eq!(
            planted.push(&["--force", "origin", "main"]).unwrap(),
            clean(2)
        );
        let updates = fs::read_to_string(planted.dir.join("updates")).unwrap();
        assert!(updates.ends_with(&format!(" {theirs}\n")), "{updates}");
        planted.commit("a.txt", &made_up_secret(), "b");
        assert_eq!(
            refusal(planted.push(&["--force", "origin", "main"])),
            in_changes()
        );
    }

    #[test]
    fn scan_reads_every_update_and_skips_a_deletion() {
        let planted = Planted::new("prepush-several");
        planted.git(&["push", "-q", "--no-verify", "origin", "main:old"]);
        planted.git(&["checkout", "-q", "-b", "topic"]);
        planted.commit("a.txt", "a\n", "a");
        planted.git(&["checkout", "-q", "main"]);
        planted.commit("b.txt", &made_up_secret(), "b");
        assert_eq!(
            refusal(planted.push(&["origin", "main", ":old", "topic"])),
            in_changes()
        );
        // The secret is not in the last update.
        let updates = fs::read_to_string(planted.dir.join("updates")).unwrap();
        let last = updates.lines().last().unwrap();
        assert!(last.starts_with("refs/heads/topic "), "{updates}");
        // It is found behind a deletion too, in a ref whose name is not UTF-8.
        let (zero, base, id) = ("0".repeat(40), planted.id("main~1"), planted.id("main"));
        let mut updates = format!("(delete) {zero} refs/heads/old {base}\n").into_bytes();
        updates.extend_from_slice(b"refs/heads/\xff ");
        updates.extend_from_slice(format!("{id} refs/heads/main {base}\n").as_bytes());
        assert_eq!(refusal(planted.scan(&updates)), in_changes());
        // A renamed branch sends nothing: the remote holds what it deletes.
        let updates = format!(
            "(delete) {zero} refs/heads/old {base}\n\
             refs/heads/new {base} refs/heads/new {zero}\n"
        );
        assert_eq!(planted.scan(updates.as_bytes()).unwrap(), NOTHING);
    }

    #[test]
    fn scan_says_when_a_push_sends_nothing() {
        let mut planted = Planted::new("prepush-nothing");
        planted.gitleaks = planted.dir.join("absent");
        planted.git(&["push", "-q", "--no-verify", "origin", "main:old"]);
        assert_eq!(planted.push(&["origin", ":old"]).unwrap(), NOTHING);
    }

    #[test]
    fn scan_refuses_what_it_cannot_read() {
        let planted = Planted::new("prepush-unreadable");
        let absent = "1".repeat(40);
        assert_eq!(
            refusal(planted.scan(new_ref(&absent).as_bytes())),
            git_failed(&format!("cat-file -t {absent}"))
        );
        let blob = planted.id("HEAD:base.txt");
        assert_eq!(
            refusal(planted.scan(new_ref(&blob).as_bytes())),
            [format!(
                "{blob} is a blob, not a commit: the secret scan cannot read it, so the push is refused"
            )]
        );
    }

    #[test]
    fn scan_refuses_a_failed_log_that_gitleaks_passes_over() {
        let planted = Planted::new("prepush-log");
        script(
            &planted.gitleaks,
            &STAND_IN.replace("|| exit 1", "2> /dev/null || exit 0"),
        );
        planted.commit("a.txt", "a\n", "a");
        let blob = planted.id("HEAD:a.txt");
        let (start, rest) = blob.split_at(2);
        fs::remove_file(planted.work.join(".git/objects").join(start).join(rest)).unwrap();
        let (id, base) = (planted.id("HEAD"), planted.id("HEAD~1"));
        let update = format!("refs/heads/main {id} refs/heads/main {base}\n");
        assert_eq!(
            refusal(planted.scan(update.as_bytes())),
            git_failed(&format!("log -p -U0 {} {id} --not {base}", LOG.join(" ")))
        );
    }

    /// The test runs itself again as a process of its own, since what Git
    /// writes to an inherited standard error passes by this one, and to give
    /// the scan an environment that names another repository and other rules.
    #[test]
    fn scan_shows_nothing_of_git_and_takes_no_caller_settings() {
        const CHILD: &str = "IRONAFS_PREPUSH_TEST_CHILD";
        const MARKER: &str = "https://example.invalid/planted-marker";
        let absent = "1".repeat(40);
        if std::env::var_os(CHILD).is_some() {
            let planted = Planted::new("prepush-git-message");
            let attributes = planted.work.join(".git/info/attributes");
            write_file(&attributes, &format!("*.txt {MARKER}\n")).unwrap();
            // Git does quote the line, and succeeds. `--root` as in the scan:
            // the one commit has no parent.
            let log = git_in(&planted.work)
                .args(["log", "-p", "--root"])
                .output()
                .unwrap();
            assert!(log.status.success(), "{log:?}");
            let message = String::from_utf8_lossy(&log.stderr);
            assert!(message.contains(MARKER), "{message}");

            assert_eq!(
                refusal(planted.scan(new_ref(&planted.id("HEAD")).as_bytes())),
                incomplete(
                    "exit status 0, its message is not shown, since it could quote a secret"
                )
            );
            assert_eq!(
                refusal(planted.scan(new_ref(&absent).as_bytes())),
                git_failed(&format!("cat-file -t {absent}"))
            );
            return;
        }

        let ran = crate::fixture::rerun_test(
            "prepush::tests::planted::scan_shows_nothing_of_git_and_takes_no_caller_settings",
            |child| {
                child
                    .env(CHILD, "1")
                    .envs(REPOSITORY_ENV.map(|name| (name, "elsewhere")))
                    .env("GIT_DIFF_OPTS", "-u3")
                    .env("GITLEAKS_CONFIG", "elsewhere.toml")
                    .env("GITLEAKS_CONFIG_TOML", "title = \"no rules\"");
            },
        );
        // The marker, and the two ids Git is asked for and does not have. The
        // fixture's own Git calls may warn.
        let message = String::from_utf8_lossy(&ran.stderr);
        for hidden in [MARKER, &absent, &"0".repeat(40)] {
            assert!(!message.contains(hidden), "{message}");
        }
    }

    #[test]
    fn scan_gives_gitleaks_each_text_alone() {
        let planted = Planted::new("prepush-alone");
        script(
            &planted.gitleaks,
            &STAND_IN.replace(
                "  found=",
                "  [ $(grep -o 'part [0-9]' \"$0.read\" | wc -l) -gt 1 ] && exit 1\n  found=",
            ),
        );
        planted.git(&["config", "user.name", "part 1"]);
        planted.git(&["config", "user.email", "part 2"]);
        planted.commit("a.txt", "a\n", "part 3");
        planted.commit("b.txt", "b\n", "part 4");
        planted.git(&["tag", "-a", "-m", "part 5", "one"]);
        assert_eq!(planted.push(&["origin", "main", "one"]).unwrap(), clean(2));
    }

    #[test]
    fn scan_then_check_runs_the_checks_only_after_a_clean_scan() {
        let planted = Planted::new("prepush-then-check");
        let clean_update = new_ref(&planted.id("HEAD"));
        let result = planted.scan_then_check(clean_update.as_bytes(), |output| {
            assert_eq!(String::from_utf8_lossy(output), clean(1));
            Err(Error::UnexpectedOutput("a local check"))
        });
        assert!(
            matches!(result, Err(Error::UnexpectedOutput("a local check"))),
            "{result:?}"
        );

        let id = planted.commit("a.txt", &made_up_secret(), "a");
        let mut checked = false;
        let result = planted.scan_then_check(new_ref(&id).as_bytes(), |_| {
            checked = true;
            Ok(())
        });
        assert_eq!(refusal(result), in_changes());
        assert!(!checked);
    }

    #[test]
    fn scan_refuses_when_gitleaks_is_missing_fails_or_does_not_read() {
        let mut planted = Planted::new("prepush-scanner");
        planted.commit("a.txt", "a\n", "a");
        for (text, reason) in [
            ("exit 1", "exit status 1, no message"),
            (
                "echo broken >&2",
                "exit status 0, its message is not shown, since it could quote a secret",
            ),
            ("kill -9 $$", "a signal ended it"),
            (
                "cat > /dev/null",
                "it missed a made-up secret added after the text",
            ),
        ] {
            script(&planted.gitleaks, &format!("#!/bin/sh\n{text}\n"));
            assert_eq!(
                refusal(planted.push(&["origin", "main"])),
                incomplete(reason),
                "{text}"
            );
        }
        planted.gitleaks = planted.dir.join("absent");
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            ["gitleaks is not installed: the hook needs it to scan outgoing commits"]
        );
    }

    const LARGE_LINE: &str = "a line of the message";

    /// Commits a message that no pipe holds, with a made-up secret at its
    /// end, and returns the commit's id. A Linux pipe holds 16 pages, which
    /// is 1 MiB where a page has 64 KiB.
    fn commit_large_message(planted: &Planted) -> String {
        let message = planted.dir.join("message");
        let text = format!("{LARGE_LINE}\n").repeat(65_536) + &made_up_secret();
        write_file(&message, &text).unwrap();
        planted.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "-F",
            message.to_str().unwrap(),
        ]);
        planted.id("HEAD")
    }

    #[test]
    fn scan_reads_a_message_larger_than_a_pipe_to_its_end() {
        let planted = Planted::new("prepush-large");
        // The stand-in fills its output pipe before it reads its input.
        script(
            &planted.gitleaks,
            &STAND_IN.replace(
                "stdin)\n",
                "stdin)\n  head -c 2097152 /dev/zero | tr '\\0' ' '\n",
            ),
        );
        let id = commit_large_message(&planted);
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            in_the(&format!("names or message of commit {id}"))
        );
    }

    #[test]
    fn scan_refuses_when_gitleaks_fails_on_a_text() {
        let planted = Planted::new("prepush-text");
        planted.commit("a.txt", "a\n", "a");
        for (end, reason) in [
            ("exit 1", "exit status 1, no message"),
            (
                "{ cat > /dev/null; echo quoted >&2; exit 3; }",
                "exit status 3, its message is not shown, since it could quote a secret",
            ),
        ] {
            script(
                &planted.gitleaks,
                &format!("#!/bin/sh\n[ \"$1\" = git ] || {end}\n"),
            );
            assert_eq!(
                refusal(planted.push(&["origin", "main"])),
                incomplete(reason)
            );
        }
    }

    #[test]
    fn scan_refuses_a_found_made_up_secret_when_the_text_was_not_all_read() {
        let planted = Planted::new("prepush-unread-found");
        commit_large_message(&planted);
        // Every other text is read to its end, so only the message is cut.
        script(
            &planted.gitleaks,
            &format!(
                "#!/bin/sh\n[ \"$1\" = git ] && exit 0\nread -r _; read -r line\n\
                 [ \"$line\" = '{LARGE_LINE}' ] || cat > /dev/null\n\
                 echo '[{{\"Secret\":\"{}\"}}]'\nexit 3\n",
                made_up_secret()
            ),
        );
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            incomplete("it was not given all the text: Broken pipe (os error 32)")
        );
    }

    #[test]
    #[ignore = "needs gitleaks on PATH; run with --run-ignored only"]
    fn installed_gitleaks_passes_a_clean_push_and_refuses_each_secret() {
        let mut planted = Planted::new("prepush-installed");
        planted.gitleaks = PathBuf::from("gitleaks");
        // Rules in the checkout that pass over a file change nothing.
        write_file(
            &planted.work.join(".gitleaks.toml"),
            "[extend]\nuseDefault = true\n[[allowlists]]\npaths = ['c\\.txt']\n",
        )
        .unwrap();
        // No finding: the last word has no value.
        planted.commit("a.txt", "a\n", "a\n\napi_key:");
        assert_eq!(planted.push(&["origin", "main"]).unwrap(), clean(1));
        planted.git(&["checkout", "-q", "-b", "message"]);
        // A comment that asks gitleaks to allow the line changes nothing.
        let secret = format!("{} # gitleaks:allow", made_up_secret());
        let id = planted.commit("b.txt", "b\n", &secret);
        assert_eq!(
            refusal(planted.push(&["origin", "message"])),
            in_the(&format!("names or message of commit {id}"))
        );
        planted.git(&["checkout", "-q", "-b", "change", "main"]);
        let id = planted.commit("c.txt", &format!("{secret}\n"), "c");
        assert_eq!(
            refusal(planted.push(&["origin", "change"])),
            [
                format!("possible secret, gitleaks: {id}:c.txt:github-pat:1"),
                ADVICE.to_owned()
            ]
        );
        let ignore = planted.work.join(".gitleaksignore");
        write_file(&ignore, &format!("{id}:c.txt:github-pat:1\n")).unwrap();
        assert_eq!(planted.push(&["origin", "change"]).unwrap(), clean(3));
        let kind = ["RSA", "PRIVATE", "KEY"].join(" ");
        let start = format!("-----BEGIN {kind}-----\n");
        let rest = format!("{}\n-----END {kind}-----\n", "0123456789abcdef".repeat(4));
        let key = format!("{start}{rest}");
        let (id, result) = planted.scan_merged_file(&[&start, &rest], &key);
        assert_eq!(
            refusal(result),
            in_the(&format!("changes merge commit {id} makes to \"a.txt\""))
        );
        // A file that ends in a key word does not hide the next file's secret.
        let parents = planted.parents(&["one", "two"]);
        write_file(&planted.work.join("a.txt"), "api_key:\n").unwrap();
        let assigned = ["ACCESS_TOKEN", "\"k3Jx9QmW2vRt7LzP5nYb8HdC\"\n"].join(" = ");
        write_file(&planted.work.join("b.txt"), &assigned).unwrap();
        planted.git(&["add", "a.txt", "b.txt"]);
        let (id, result) = planted.scan_merge(&[&parents[0], &parents[1]]);
        assert_eq!(
            refusal(result),
            in_the(&format!("changes merge commit {id} makes to \"b.txt\""))
        );
        let held = format!("%PDF-1.7\n{key}");
        let (_, result) = planted.scan_merged_file(&[&held, "b\n"], &format!("{held}b\n"));
        assert_eq!(result.unwrap(), clean(1));
    }
}
