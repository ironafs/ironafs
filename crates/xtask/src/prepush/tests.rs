// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pre-push scan: Git's update lines, gitleaks' answers, and
//! whole scans of planted repositories. On Unix a stand-in script takes
//! gitleaks' place, so that these run without it; one ignored test runs the
//! same pushes with the installed gitleaks.

use super::{Update, added, fingerprints, judge, parse};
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
fn added_keeps_only_the_lines_new_to_every_parent() {
    // Contents that look like headers, and headers that look like contents.
    let two = "merge\n\ndiff --combined a\nindex 1,2..3\n--- a/a\n+++ b/a\n\
               @@@ -1,2 -1,1 +1,4 @@@ context\n--removed\n- one had\n +other has\n\
               +++ b/new\n++diff --combined x\n++@@@ y\n  both have\n\
               diff --combined b\n--- a/b\n+++ b/b\n@@@ -0,0 -0,0 +1,1 @@@\n++last\n";
    assert_eq!(
        added(two).unwrap(),
        "merge\n+ b/new\ndiff --combined x\n@@@ y\nlast"
    );
    let three = "merge\ndiff --combined a\n--- a/a\n+++ b/a\n\
                 @@@@ -1,1 -1,1 -1,1 +1,2 @@@@\n---removed\n++ one has\n+++new\n";
    assert_eq!(added(three).unwrap(), "merge\nnew");
    for none in [
        "merge\n",
        "merge\ndiff --combined a\n--- a/a\n+++ /dev/null\n@@@ -1,1 -1,1 +0,0 @@@\n--gone\n",
    ] {
        assert_eq!(added(none), None);
    }
}

#[test]
fn judge_is_clean_only_on_a_silent_zero_status() {
    assert_eq!(judge(Some(0), "[]", "").unwrap(), None);
    for (code, errors, reason) in [
        (Some(0), "git failed\n", "exit status 0, git failed"),
        (Some(1), "", "exit status 1, no message"),
        (Some(126), "unknown flag", "exit status 126, unknown flag"),
        (None, "", "a signal ended it"),
    ] {
        assert_eq!(
            refusal(judge(code, "[]", errors)),
            [format!(
                "gitleaks did not complete the scan, so the push is refused: {reason}"
            )]
        );
    }
}

#[test]
fn judge_takes_a_finding_even_without_a_readable_report() {
    assert_eq!(judge(Some(3), "not JSON", "").unwrap(), Some(Vec::new()));
}

#[test]
fn fingerprints_show_no_other_field_of_the_report() {
    let report = r#"[{"RuleID":"r","Match":"the line","Secret":"it","Fingerprint":"c:f:r:1"},
                     {"Fingerprint":"c:g:r:2"}]"#;
    assert_eq!(fingerprints(report), ["c:f:r:1", "c:g:r:2"]);
}

#[cfg(unix)]
mod planted {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::refusal;
    use crate::Error;
    use crate::fixture::{self, git, write_file};
    use crate::prepush::{ADVICE, Gitleaks, made_up_secret, scan};
    use crate::repository::git_text;

    /// gitleaks' part in a scan: it reads the changes through the `git log`
    /// options it is given, but not the messages there, or the text on
    /// standard input, and ends with status 3 and a report if a token is
    /// there.
    const STAND_IN: &str = r#"#!/bin/sh
for arg; do case $arg in --log-opts=*) options=${arg#--log-opts=} ;; esac; done
case $1 in
git) git log -p -U0 $options > "$0.read" || exit 1; lines='^[+].*' ;;
stdin) cat > "$0.read"; lines= ;;
esac
if grep -Eq "${lines}ghp_[0-9a-z]{36}" "$0.read"; then
  echo '[{"Secret":"REDACTED","Fingerprint":"commit:file:rule:1"}]'
  exit 3
fi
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

        fn scan(&self, updates: &[u8]) -> Result<String, Error> {
            let gitleaks = Gitleaks {
                program: &self.gitleaks,
                root: &self.work,
            };
            let mut output = Vec::new();
            scan(&gitleaks, updates, &mut output).map(|()| String::from_utf8(output).unwrap())
        }
    }

    impl Drop for Planted {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn script(path: &Path, text: &str) {
        write_file(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn clean(commits: usize) -> String {
        format!("pre-push: gitleaks found no secret in {commits} outgoing commits\n")
    }

    /// The refusal for one finding in the text scan.
    fn in_the(place: &str) -> Vec<String> {
        vec![
            format!("possible secret, in the {place}"),
            ADVICE.to_owned(),
        ]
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
        let id = planted.commit("a.txt", &format!("{}\n", made_up_secret()), "a");
        planted.commit("a.txt", "gone\n", "b");
        assert_eq!(refusal(planted.push(&["origin", "main"])), in_changes());
        let attributes = planted.work.join(".git/info/attributes");
        write_file(&attributes, "*.txt diff=hide\n").unwrap();
        // The push sends the commit, not what replaces it here. Git judges a
        // fast-forward by the replacement, hence the force below.
        planted.git(&["replace", &id, "HEAD~2"]);
        for (name, value) in [
            ("color.ui", "always"),
            ("diff.noprefix", "true"),
            ("diff.hide.textconv", "true"),
            ("format.pretty", "oneline"),
        ] {
            planted.git(&["config", name, value]);
        }
        assert_eq!(
            refusal(planted.push(&["--force", "origin", "main"])),
            in_changes()
        );
        let read = fs::read_to_string(planted.gitleaks.with_extension("read")).unwrap();
        assert!(read.starts_with("commit "), "{read}");
        assert!(read.contains("\ndiff --git a/a.txt b/a.txt\n"), "{read}");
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
    }

    #[test]
    fn scan_refuses_a_secret_only_in_a_merge() {
        let planted = Planted::new("prepush-merge");
        planted.git(&["checkout", "-q", "-b", "topic"]);
        planted.commit("a.txt", "a\n", "a");
        planted.git(&["checkout", "-q", "main"]);
        planted.commit("b.txt", "b\n", "b");
        planted.git(&["merge", "-q", "--no-commit", "topic"]);
        let id = planted.commit("a.txt", &format!("{}\n", made_up_secret()), "merge");
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            in_the(&format!("changes made in merge commit {id}"))
        );
        // The same result as a merge of three parents.
        let id = git_text(
            &planted.work,
            &[
                "commit-tree",
                "-p",
                "HEAD^1",
                "-p",
                "HEAD^2",
                "-p",
                "HEAD~2",
                "-m",
                "merge",
                "HEAD^{tree}",
            ],
        )
        .unwrap();
        let id = id.trim_end();
        planted.git(&["reset", "-q", "--hard", id]);
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            in_the(&format!("changes made in merge commit {id}"))
        );
    }

    #[test]
    fn scan_passes_a_merge_that_removes_a_secret_the_remote_holds() {
        let planted = Planted::new("prepush-merge-removal");
        planted.commit("a.txt", &format!("{}\nkept\n", made_up_secret()), "a");
        planted.git(&["push", "-q", "--no-verify", "origin", "main"]);
        planted.git(&["checkout", "-q", "-b", "topic"]);
        planted.commit("b.txt", "b\n", "b");
        planted.git(&["checkout", "-q", "main"]);
        planted.commit("c.txt", "c\n", "c");
        planted.git(&["merge", "-q", "--no-commit", "topic"]);
        planted.commit("a.txt", "kept\n", "merge");
        assert_eq!(planted.push(&["origin", "main"]).unwrap(), clean(3));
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
    }

    #[test]
    fn scan_says_when_a_push_sends_nothing() {
        let mut planted = Planted::new("prepush-nothing");
        planted.gitleaks = planted.dir.join("absent");
        planted.git(&["push", "-q", "--no-verify", "origin", "main:old"]);
        assert_eq!(
            planted.push(&["origin", ":old"]).unwrap(),
            "pre-push: nothing to scan, the push sends no new commit or tag\n"
        );
    }

    #[test]
    fn scan_refuses_what_it_cannot_read() {
        let planted = Planted::new("prepush-unreadable");
        let zero = "0".repeat(40);
        let absent = "1".repeat(40);
        let update = |id: &str| format!("refs/heads/t {id} refs/heads/t {zero}\n");
        assert!(matches!(
            planted.scan(update(&absent).as_bytes()),
            Err(Error::Failed { command: "git", .. })
        ));
        let blob = planted.id("HEAD:base.txt");
        assert_eq!(
            refusal(planted.scan(update(&blob).as_bytes())),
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
        let update = format!(
            "refs/heads/main {} refs/heads/main {}\n",
            planted.id("HEAD"),
            planted.id("HEAD~1")
        );
        assert!(matches!(
            planted.scan(update.as_bytes()),
            Err(Error::Failed { command: "git", .. })
        ));
    }

    #[test]
    fn scan_refuses_when_gitleaks_is_missing_fails_or_does_not_read() {
        let mut planted = Planted::new("prepush-scanner");
        planted.commit("a.txt", "a\n", "a");
        let incomplete = |reason: &str| {
            vec![format!(
                "gitleaks did not complete the scan, so the push is refused: {reason}"
            )]
        };
        for (text, reason) in [
            ("exit 1", "exit status 1, no message"),
            ("echo broken >&2", "exit status 0, broken"),
            ("kill -9 $$", "a signal ended it"),
            (
                "cat > /dev/null",
                "it missed a made-up secret added after the commit messages",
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

    /// Commits a message that no pipe holds, with a made-up secret at its
    /// end, and returns the commit's id.
    fn commit_large_message(planted: &Planted) -> String {
        let message = planted.dir.join("message");
        let text = "a line of the message\n".repeat(20_000) + &made_up_secret();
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
        let id = commit_large_message(&planted);
        assert_eq!(
            refusal(planted.push(&["origin", "main"])),
            in_the(&format!("names or message of commit {id}"))
        );
    }

    #[test]
    fn scan_refuses_when_gitleaks_ends_before_it_read_the_text() {
        let planted = Planted::new("prepush-unread");
        commit_large_message(&planted);
        for (end, reason) in [
            (
                "exit 0",
                "it was not given all the text: Broken pipe (os error 32)",
            ),
            ("exit 1", "exit status 1, no message"),
        ] {
            script(
                &planted.gitleaks,
                &format!("#!/bin/sh\n[ \"$1\" = git ] || {end}\n"),
            );
            assert_eq!(
                refusal(planted.push(&["origin", "main"])),
                [format!(
                    "gitleaks did not complete the scan, so the push is refused: {reason}"
                )]
            );
        }
    }

    #[test]
    #[ignore = "needs gitleaks on PATH; run with --run-ignored only"]
    fn installed_gitleaks_passes_a_clean_push_and_refuses_each_secret() {
        let mut planted = Planted::new("prepush-installed");
        planted.gitleaks = PathBuf::from("gitleaks");
        planted.commit("a.txt", "a\n", "a");
        assert_eq!(planted.push(&["origin", "main"]).unwrap(), clean(1));
        planted.git(&["checkout", "-q", "-b", "message"]);
        let id = planted.commit("b.txt", "b\n", &made_up_secret());
        assert_eq!(
            refusal(planted.push(&["origin", "message"])),
            in_the(&format!("names or message of commit {id}"))
        );
        planted.git(&["checkout", "-q", "-b", "change", "main"]);
        let id = planted.commit("c.txt", &format!("{}\n", made_up_secret()), "c");
        assert_eq!(
            refusal(planted.push(&["origin", "change"])),
            [
                format!("possible secret, gitleaks: {id}:c.txt:github-pat:1"),
                ADVICE.to_owned()
            ]
        );
    }
}
