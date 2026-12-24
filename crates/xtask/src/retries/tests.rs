// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The spellings of a retry in nextest's configuration and in commands, and
//! the files the check cannot do without.

use std::io;

use super::{OPTION, PROFILES, VARIABLE, XTASK, check, command_violations, profile_violations};
use crate::Error;
use crate::fixture::{remove_dir, test_dir, write_file};

#[test]
fn retries_check_fails_on_nonzero_retries() {
    for line in [
        "retries = 1",
        "retries = 0.5",
        "\"retries\" = 1",
        "\"r\\u0065tries\" = 1",
        "retries = { backoff = \"fixed\", count = 1, delay = \"1s\" }",
        "retries.count = 1",
        "[profile.ci.retries]",
        "profile.ci = { retries = 1 }",
    ] {
        assert_eq!(
            profile_violations(&format!("# profiles\n  {line}\n")),
            [format!(
                "{PROFILES}:2: expected `retries = 0`, found `{line}`"
            )],
            "{line}"
        );
    }
}

#[test]
fn profile_violations_pass_zero_and_retries_outside_a_key() {
    let text = "# retries = 1\nretries = 0 # never more\nfilter = 'test(retries = 1)'\n";
    assert_eq!(profile_violations(text), [] as [&str; 0]);
}

#[test]
fn profile_violations_refuse_a_line_they_cannot_read() {
    assert_eq!(
        profile_violations("filter = '''\n"),
        [format!(
            "{PROFILES}:1: cannot read this line, so it could set retries"
        )]
    );
}

#[test]
fn command_violations_catch_each_nonzero_value_on_its_line() {
    for (written, value) in [
        (" 1", "1"),
        ("=2", "2"),
        (" \"3\"", "3"),
        ("\", \"4\"", "4"),
        (" 01", "01"),
        (" $COUNT", "$COUNT"),
        (" \\\n 1", "\\"),
        ("", ""),
    ] {
        assert_eq!(
            command_violations("f", &format!("a\nb {OPTION}{written}")),
            [format!(
                "f:2: expected `{OPTION} 0`, found the value `{value}`"
            )],
            "{written:?}"
        );
    }
}

#[test]
fn command_violations_catch_every_mention_of_the_variable() {
    let expected = |line| format!("f:{line}: names {VARIABLE}, which overrides every profile");
    assert_eq!(
        command_violations("f", &format!("{VARIABLE}=1 x\n  {VARIABLE}: 0\n")),
        [expected(1), expected(2)]
    );
}

#[test]
fn command_violations_pass_zero_in_each_command_syntax() {
    for written in [
        " 0 --locked",
        "=0",
        " '0'",
        "\", \"0\"]",
        "\",\n    \"0\",",
        " 0`",
    ] {
        assert_eq!(
            command_violations("f", &format!("{OPTION}{written}")),
            [] as [&str; 0],
            "{written:?}"
        );
    }
}

#[test]
fn check_fails_without_a_place_it_must_read() {
    let root = test_dir("retries-missing").unwrap();
    for (missing, next) in [
        (PROFILES, PROFILES),
        (".github", ".github/ci.yml"),
        (XTASK, "crates/xtask/src/check.rs"),
    ] {
        let found = check(&root, &root.join("target"));
        assert!(
            matches!(&found, Err(Error::PathIo { path, source, .. })
                if *path == root.join(missing) && source.kind() == io::ErrorKind::NotFound),
            "{missing}: {found:?}"
        );
        write_file(&root.join(next), "").unwrap();
    }
    assert_eq!(check(&root, &root.join("target")).unwrap(), (Vec::new(), 3));
    remove_dir(&root).unwrap();
}
