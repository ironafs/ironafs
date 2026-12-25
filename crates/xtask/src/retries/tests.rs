// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The spellings of a retry in nextest's configuration and in commands, the
//! files that are hard to read, and those the check cannot do without.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::self_test::{self, CONFIG_OPTION, OPTION, VARIABLE, refused};
use super::{
    CHECK, below, check, command_violations, could_not_run, include_violations, is_directory_name,
    profile_violations, run, run_at, settle,
};
use crate::Error;
use crate::fixture::{git, remove_dir, test_dir, write_file};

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
    for (before, after) in [
        ("", " 0 --locked"),
        ("", " 0\n"),
        ("", " 0"),
        ("", "=0 x"),
        ("[\"", "\", \"0\"]"),
        ("[\"", "\",\n    \"0\","),
        ("[\"", "\", \"0\" ]"),
    ] {
        assert_eq!(
            command_violations("f", &format!("{before}{OPTION}{after}")),
            [] as [&str; 0],
            "{before:?} {after:?}"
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
        let quote = if written.starts_with('"') { "\"" } else { "" };
        assert_eq!(
            command_violations("f", &format!("a {OPTION} 0\nb {quote}{OPTION}{written}")),
            [refused("f", 2, written)],
            "{written:?}"
        );
    }
}

#[test]
fn command_violations_refuse_a_list_string_that_does_not_open_at_the_option() {
    let rest = "\", \"0\"]";
    for before in ["", "[\"run "] {
        assert_eq!(
            command_violations("f", &format!("{before}{OPTION}{rest}")),
            [refused("f", 1, rest)],
            "{before:?}"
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
fn below_holds_for_what_a_directory_contains_in_any_case_and_for_nothing_else() {
    for (dir, inside, outside) in [
        (
            ".github",
            [
                ".github/ci.yml",
                ".github/workflows/ci.yml",
                ".GitHub/ci.yml",
            ],
            [
                ".github",
                ".GITHUB",
                ".github/",
                ".github2/ci.yml",
                "a/.github/ci.yml",
            ],
        ),
        (
            "crates/xtask",
            [
                "crates/xtask/a.rs",
                "crates/xtask/src/a.rs",
                "Crates/XTask/a.rs",
            ],
            [
                "crates/xtask",
                "crates/XTASK",
                "crates/xtask/",
                "crates/xtask2/a.rs",
                "crates",
            ],
        ),
    ] {
        for path in inside {
            assert!(below(path, dir), "{path}");
        }
        for path in outside {
            assert!(!below(path, dir), "{path}");
        }
    }
}

#[test]
fn is_directory_name_holds_with_and_without_a_slash_at_the_end() {
    for dir in [".github", "crates/xtask", ".cargo", "tools/.cargo"] {
        for path in [dir.to_owned(), format!("{dir}/"), dir.to_ascii_uppercase()] {
            assert!(is_directory_name(&path), "{path}");
        }
        assert!(!is_directory_name(&format!("{dir}/a")), "{dir}");
    }
}

/// A new repository for one test, with an empty file in each place the
/// check cannot do without. Git ignores nothing there but what the test
/// says, whatever the user's own settings ignore.
fn repository(test: &str) -> PathBuf {
    let root = test_dir(test).unwrap().canonicalize().unwrap();
    for file in [
        ".config/nextest.toml",
        ".github/ci.yml",
        "crates/xtask/src/check.rs",
    ] {
        write_file(&root.join(file), "").unwrap();
    }
    git(&root, &["init", "-q", "--template="]).unwrap();
    git(&root, &["config", "core.excludesFile", ""]).unwrap();
    root
}

/// What the check refuses in the repository.
#[track_caller]
fn found(root: &Path) -> Vec<String> {
    match check(root) {
        Ok(_) => Vec::new(),
        Err(Error::Rules { violations, .. }) => violations,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn check_searches_a_file_that_is_not_utf8_and_refuses_utf16() {
    let root = repository("retries-bytes");
    let binary = root.join(".github/logo.png");
    fs::write(&binary, b"\x89PNG\xff\n").unwrap();
    assert_eq!(found(&root), [] as [&str; 0]);

    let mut text = b"\xff\n".to_vec();
    text.extend(format!("{OPTION} 1").bytes());
    fs::write(&binary, text).unwrap();
    assert_eq!(found(&root), [refused(".github/logo.png", 2, " 1")]);

    for mark in [b"\xff\xfe", b"\xfe\xff"] {
        fs::write(&binary, mark).unwrap();
        assert_eq!(
            found(&root),
            [".github/logo.png: UTF-16, which this check does not read; save it as UTF-8"],
            "{mark:?}"
        );
    }
    remove_dir(&root).unwrap();
}

#[test]
fn check_reads_a_cargo_configuration_named_in_any_case() {
    let root = repository("retries-case");
    let text = format!("a = \"nextest run {OPTION} 1\"\n");
    write_file(&root.join("tools/.Cargo/Config.toml"), &text).unwrap();
    assert_eq!(
        found(&root),
        [refused("tools/.Cargo/Config.toml", 1, " 1\"")]
    );
    remove_dir(&root).unwrap();
}

#[test]
fn check_reads_files_in_a_directory_cargo_builds_into() {
    for (test, target, file) in [
        ("retries-target-cargo", ".cargo", ".cargo/config.toml"),
        ("retries-target-github", ".github/out", ".github/out/ci.yml"),
    ] {
        let root = repository(test);
        let setting = format!("build.target-dir = \"{target}\"\n");
        write_file(&root.join(".cargo/config.toml"), &setting).unwrap();
        let before = if file == ".cargo/config.toml" {
            setting
        } else {
            "\n".to_owned()
        };
        write_file(&root.join(file), &format!("{before}# {OPTION} 1\n")).unwrap();
        assert_eq!(found(&root), [refused(file, 2, " 1")]);
        remove_dir(&root).unwrap();
    }
}

#[test]
fn check_reads_an_ignored_file_only_if_it_is_tracked() {
    let root = repository("retries-ignored");
    write_file(&root.join(".gitignore"), "local.yml\n").unwrap();
    write_file(&root.join(".github/local.yml"), &format!("{OPTION} 1\n")).unwrap();
    assert_eq!(found(&root), [] as [&str; 0]);
    git(&root, &["add", "-f", "--", ".github/local.yml"]).unwrap();
    assert_eq!(found(&root), [refused(".github/local.yml", 1, " 1")]);
    remove_dir(&root).unwrap();
}

#[test]
fn check_passes_over_a_plain_file_named_cargo() {
    let root = repository("retries-cargo-file");
    write_file(
        &root.join(".cargo"),
        &format!("it's no configuration {OPTION} 1\n"),
    )
    .unwrap();
    assert_eq!(found(&root), [] as [&str; 0]);
    remove_dir(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn check_refuses_a_link_in_each_place_it_reads() {
    let root = repository("retries-links");
    write_file(&root.join("tools/cargo/config.toml"), "").unwrap();
    for (link, target) in [
        (".cargo", "tools/cargo"),
        ("tools/.cargo", "cargo"),
        (".github/dir", "../tools"),
        (".github/.cargo/config.toml", "missing"),
        ("crates/xtask/shared.rs", "../../tools/cargo/config.toml"),
    ] {
        let path = root.join(link);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, &path).unwrap();
        assert_eq!(
            found(&root),
            [format!("{link}: expected a regular repository file")]
        );
        fs::remove_file(&path).unwrap();
    }
    for (dir, moved, target) in [
        (".github", "tools/github", "tools/github"),
        ("crates/xtask", "tools/xtask", "../tools/xtask"),
    ] {
        let path = root.join(dir);
        fs::rename(&path, root.join(moved)).unwrap();
        std::os::unix::fs::symlink(target, &path).unwrap();
        assert_eq!(
            found(&root),
            [
                format!("{dir}: expected a regular repository file"),
                format!("{dir}/: no file to read")
            ]
        );
        fs::remove_file(&path).unwrap();
        fs::rename(root.join(moved), &path).unwrap();
    }
    let profiles = ".config/nextest.toml";
    fs::remove_file(root.join(profiles)).unwrap();
    std::os::unix::fs::symlink("../tools/cargo/config.toml", root.join(profiles)).unwrap();
    assert_eq!(
        found(&root),
        [format!("{profiles}: expected a regular repository file")]
    );
    remove_dir(&root).unwrap();
}

#[test]
fn check_refuses_a_nested_repository_in_place_of_a_directory() {
    let root = repository("retries-nested");
    write_file(&root.join(".cargo/config.toml"), "").unwrap();
    for dir in [".cargo", ".github", "crates/xtask"] {
        git(&root.join(dir), &["init", "-q"]).unwrap();
        assert_eq!(
            found(&root),
            [format!("unsupported repository path \"{dir}/\"")]
        );
        remove_dir(&root.join(dir).join(".git")).unwrap();
    }
    remove_dir(&root).unwrap();
}

/// Why the check verified nothing in the repository.
#[track_caller]
fn unverified(root: &Path) -> Vec<String> {
    match check(root) {
        Err(Error::Unverified { reasons, .. }) => reasons,
        other => panic!("{other:?}"),
    }
}

#[test]
fn check_verifies_nothing_without_a_place_it_must_read() {
    let root = repository("retries-missing");
    assert_eq!(check(&root).unwrap(), 3);
    for (file, expected) in [
        (
            "crates/xtask/src/check.rs",
            "crates/xtask/: no file to read",
        ),
        (".github/ci.yml", ".github/: no file to read"),
    ] {
        fs::remove_file(root.join(file)).unwrap();
        assert_eq!(unverified(&root), [expected]);
        write_file(&root.join(file), "").unwrap();
    }
    remove_dir(&root).unwrap();
}

#[test]
fn check_verifies_nothing_if_a_file_stands_for_a_directory_it_must_read() {
    let root = repository("retries-file-for-directory");
    for (dir, inside) in [(".github", "ci.yml"), ("crates/xtask", "src/check.rs")] {
        let path = root.join(dir);
        fs::remove_dir_all(&path).unwrap();
        for text in ["", &format!("{OPTION} 1\n")] {
            fs::write(&path, text).unwrap();
            assert_eq!(
                unverified(&root),
                [format!("{dir}/: no file to read")],
                "{text:?}"
            );
        }
        fs::remove_file(&path).unwrap();
        write_file(&path.join(inside), "").unwrap();
    }
    remove_dir(&root).unwrap();
}

#[test]
fn check_lists_an_unread_file_after_the_violations_of_the_others() {
    let root = repository("retries-unread");
    let profiles = root.join(".config/nextest.toml");
    fs::remove_file(&profiles).unwrap();
    let unread = format!("inspect source at {}: ", profiles.display());
    let reasons = unverified(&root);
    assert!(
        matches!(reasons.as_slice(), [only] if only.starts_with(&unread)),
        "{reasons:?}"
    );

    write_file(&root.join(".github/ci.yml"), &format!("{OPTION} 1\n")).unwrap();
    let found = found(&root);
    assert!(
        matches!(found.as_slice(), [retry, last]
            if *retry == refused(".github/ci.yml", 1, " 1") && last.starts_with(&unread)),
        "{found:?}"
    );
    remove_dir(&root).unwrap();
}

#[test]
fn run_at_fails_with_status_1_if_only_the_report_cannot_be_written() {
    let root = repository("retries-report");
    let mut full: &mut [u8] = &mut [];
    let error = run_at(&root, &mut full).unwrap_err();
    assert!(
        matches!(
            &error,
            Error::Io {
                operation: "report check-retries",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 1);
    remove_dir(&root).unwrap();
}

#[test]
fn self_test_verifies_nothing_if_it_cannot_plant_a_case() {
    let root = test_dir("retries-no-scratch").unwrap();
    let file = root.join("file");
    fs::write(&file, "").unwrap();
    let error = self_test::run(&file, &mut Vec::new()).unwrap_err();
    assert!(
        matches!(&error, Error::Unverified { reasons, .. }
            if matches!(reasons.as_slice(), [only] if only.starts_with("create fixture directory at "))),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 2);
    remove_dir(&root).unwrap();
}

#[test]
fn self_test_fails_with_status_1_if_only_its_report_cannot_be_written() {
    let mut full: &mut [u8] = &mut [];
    let error = run(true, &mut full).unwrap_err();
    assert!(
        matches!(
            &error,
            Error::Io {
                operation: "report check-retries self-test",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 1);
}

#[test]
fn check_planted_tells_a_file_it_cannot_read_from_a_finding() {
    let dir = test_dir("retries-planted").unwrap();
    let mut files = vec![
        (".github/ci.yml", format!("{OPTION} 1\n")),
        ("crates/xtask/src/check.rs", String::new()),
        (".config/nextest.toml", String::new()),
    ];
    let found = self_test::check_planted(&files, &dir.join("finding")).unwrap();
    assert_eq!(found, [refused(".github/ci.yml", 1, " 1")]);

    // The retry stays, and is no result of a case that was not read whole.
    files.pop();
    let error = self_test::check_planted(&files, &dir.join("unread")).unwrap_err();
    assert!(
        matches!(&error, Error::Unverified { reasons, .. }
            if matches!(reasons.as_slice(), [only] if only.starts_with("inspect source at "))),
        "{error:?}"
    );
    assert_eq!(could_not_run(error).exit_code(), 2);
    let mismatch = Error::self_test(CHECK, "a case", Vec::new());
    assert_eq!(could_not_run(mismatch).exit_code(), 1);
    remove_dir(&dir).unwrap();
}

#[test]
fn settle_keeps_what_the_self_test_says_if_its_directory_stays() {
    let stays = || {
        Err(Error::io("remove scratch")(
            ErrorKind::PermissionDenied.into(),
        ))
    };
    let shown = |ended, scratch| {
        let error = settle(ended, scratch).unwrap_err();
        (error.exit_code(), error.to_string())
    };
    settle(Some(Ok(())), Ok(())).unwrap();
    for scratch in [Ok(()), stays()] {
        let unread = Error::unverified(CHECK, &["no fixture"]);
        assert_eq!(
            shown(Some(Err(unread)), scratch),
            (
                2,
                "check-retries verified nothing, for 1 reasons:\n  no fixture".to_owned()
            )
        );
    }
    let mismatch = Error::self_test(CHECK, "a case", Vec::new());
    let text = mismatch.to_string();
    assert_eq!(shown(Some(Err(mismatch)), stays()), (1, text));
    assert_eq!(
        shown(Some(Ok(())), stays()),
        (1, "remove scratch: permission denied".to_owned())
    );
    assert_eq!(
        shown(None, stays()),
        (
            2,
            "check-retries verified nothing, for 1 reasons:\n  remove scratch: permission denied"
                .to_owned()
        )
    );
    assert_eq!(shown(None, Ok(())).0, 2);
}
