// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The spellings of a retry in nextest's configuration and in commands, the
//! files that are hard to read, and those the check cannot do without.

use std::fs;
use std::io;
use std::path::Path;

use super::self_test::{CONFIG_OPTION, OPTION, VARIABLE, refused};
use super::{check, command_violations, include_violations, profile_violations};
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
        "profile.default.retries = 0",
        "retries = +0",
        "retries = \"0\"",
        "retries = '0' # 0",
        "\"retries\" = 0",
    ] {
        assert_eq!(
            profile_violations(&format!("# profiles\n  {line}\n")),
            [format!(
                ".config/nextest.toml:2: expected `retries = 0` on its own line, found `{line}`"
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
fn profile_violations_skip_a_leading_byte_order_mark() {
    assert_eq!(
        profile_violations("\u{feff}[profile.default.retries]\ncount = 1\n"),
        [
            ".config/nextest.toml:1: expected `retries = 0` on its own line, \
          found `[profile.default.retries]`"
        ]
    );
    assert_eq!(profile_violations("\u{feff}retries = 0\n"), [] as [&str; 0]);
}

#[test]
fn profile_violations_refuse_a_line_they_cannot_read() {
    assert_eq!(
        profile_violations("filter = '''\n"),
        [".config/nextest.toml:1: cannot read this line, so it could set retries"]
    );
}

#[test]
fn command_violations_pass_only_the_accepted_forms_of_zero() {
    for written in [
        " 0 --locked",
        " 0\n",
        " 0",
        "=0 x",
        "\", \"0\"]",
        "\",\n    \"0\",",
        "\", \"0\" ]",
    ] {
        assert_eq!(
            command_violations("f", &format!("{OPTION}{written}")),
            [] as [&str; 0],
            "{written:?}"
        );
    }
}

#[test]
fn command_violations_refuse_every_other_value() {
    for written in [
        "",
        " 1",
        "=2",
        " 01",
        " 0\"1\"",
        " 0'1'",
        " 0\\",
        " 0$COUNT",
        " 0`echo 1`",
        " 0>log 1",
        " 0\u{a0}1",
        " \"0\"",
        " '0'",
        "  0",
        " \\",
        " $COUNT",
        "\", \"1\"]",
        "\", \"0\\u{31}\"]",
        "\", // none",
        " 0,1",
        "=0,1",
        " 0)1",
        "=0)1",
        "=0\")1",
        " 0]",
        " 0\"",
        "=0\"",
        "=0\", \"x\"]",
        "=0\" .replace('0', \"1\"))",
        "\", \"0 1\"]",
        "\", \"0,1\"]",
        "\", \"0\")",
        "\", \"0\"",
        "\", \"0\" .replace('0', \"1\").as_str()]",
        "\").arg(\"0\")",
        "\").arg(\"0 1\")",
        "\").arg(\"0\" .replace(\"0\", \"1\"))",
        "\").arg(\"1\")",
        "\").arg(count)",
    ] {
        assert_eq!(
            command_violations("f", &format!("a\nb {OPTION}{written}")),
            [refused("f", 2, written)],
            "{written:?}"
        );
    }
}

#[test]
fn command_violations_catch_every_name_that_can_set_retries() {
    for name in [
        VARIABLE,
        concat!("nextest_", "retries"),
        concat!("NEXTEST_CONFIG", "_FILE"),
        concat!("Nextest_Config", "_File"),
        CONFIG_OPTION,
        concat!("--tool-config", "-file"),
    ] {
        let found = command_violations("f", &format!("a\n  {name}: 0\n"));
        assert!(
            matches!(found.as_slice(), [only] if only.starts_with("f:2: names ")),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn command_violations_count_lines_past_a_letter_whose_upper_case_is_shorter() {
    let name = concat!("nextest_", "retries");
    assert_eq!(
        command_violations("f", &format!("\u{131}\n{name}=1")),
        [format!(
            "f:2: names {VARIABLE}, which can set retries past this check"
        )]
    );
}

#[test]
fn include_violations_catch_an_include_and_an_unreadable_line() {
    assert_eq!(
        include_violations(
            "f",
            "\u{feff}\"in\\u0063lude\" = [\"a\"]\n[env]\nCLIPPY_CONF_DIR = \"x\"\nt = \"\"\"\n"
        ),
        [
            "f:1: includes another cargo configuration, which this check does not read",
            "f:4: cannot read this line, so it could include another configuration",
        ]
    );
}

#[test]
fn check_searches_a_file_that_is_not_utf8_and_refuses_utf16() {
    let root = test_dir("retries-bytes").unwrap();
    for file in [".config/nextest.toml", "crates/xtask/src/check.rs"] {
        write_file(&root.join(file), "").unwrap();
    }
    let binary = root.join(".github/logo.png");
    write_file(&binary, "").unwrap();
    fs::write(&binary, b"\x89PNG\xff\n").unwrap();
    let found = |root: &Path| check(root, &root.join("target")).unwrap().0;
    assert_eq!(found(&root), [] as [&str; 0]);

    let mut text = b"\xff\n".to_vec();
    text.extend(format!("{OPTION} 1").bytes());
    fs::write(&binary, text).unwrap();
    assert_eq!(found(&root), [refused(".github/logo.png", 2, " 1")]);

    for mark in [b"\xff\xfe", b"\xfe\xff"] {
        fs::write(&binary, mark).unwrap();
        let found = check(&root, &root.join("target"));
        assert!(
            matches!(&found, Err(Error::PathIo { path, source, .. })
                if *path == binary && source.kind() == io::ErrorKind::InvalidData),
            "{mark:?}: {found:?}"
        );
    }
    remove_dir(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn check_refuses_links_in_github_and_reads_through_a_linked_cargo_directory() {
    use std::os::unix::fs::symlink;

    let root = test_dir("retries-links").unwrap();
    for (file, text) in [
        (".config/nextest.toml", String::new()),
        ("crates/xtask/src/check.rs", String::new()),
        (".github/ci.yml", String::new()),
        ("tools/cargo/config.toml", format!("a = \"{OPTION} 1\"\n")),
    ] {
        write_file(&root.join(file), &text).unwrap();
    }
    symlink("../tools", root.join(".github/dir")).unwrap();
    symlink("../tools/cargo/config.toml", root.join(".github/file")).unwrap();
    symlink("tools/cargo", root.join(".cargo")).unwrap();
    assert_eq!(
        check(&root, &root.join("target")).unwrap().0,
        [
            ".github/dir: a symbolic link, which this check does not follow".to_owned(),
            ".github/file: a symbolic link, which this check does not follow".to_owned(),
            refused(".cargo/config.toml", 1, " 1\""),
        ]
    );
    remove_dir(&root).unwrap();
}

#[test]
fn check_fails_without_a_place_it_must_read() {
    let root = test_dir("retries-missing").unwrap();
    for (missing, next) in [
        (".config/nextest.toml", ".config/nextest.toml"),
        (".github", ".github/ci.yml"),
        ("crates/xtask/src", "crates/xtask/src/check.rs"),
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
