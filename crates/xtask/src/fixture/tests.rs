// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for writing fixture workspaces.

use std::fs;

use std::path::Path;

use super::{
    Fixture, build_dir_of, remove_dir, replace_one, test_dir, with_fresh_dir,
    with_fresh_dir_settled, write_file,
};
use crate::Error;

const FIXTURE_CHECK: &str = "check-fixture";

#[test]
fn fresh_fixture_cleans_up_before_and_after_the_callback() {
    const CASE: &str = "a planted case";
    let root = test_dir("fresh-fixture-results").unwrap();
    let expected = root
        .join("xtask-self-test")
        .join(format!("{FIXTURE_CHECK}-{}", std::process::id()));

    for fails in [false, true] {
        write_file(&expected.join("stale/marker"), "old content").unwrap();
        let mut calls = 0;
        let result = with_fresh_dir(&root, FIXTURE_CHECK, |dir| -> Result<usize, Error> {
            calls += 1;
            assert_eq!(dir, expected);
            assert!(!dir.try_exists().unwrap());
            let marker = dir.join("current/marker");
            write_file(&marker, "new content").unwrap();
            assert_eq!(fs::read_to_string(marker).unwrap(), "new content");
            if fails {
                Err(Error::self_test(
                    FIXTURE_CHECK,
                    CASE,
                    vec!["distinct finding".to_owned()],
                ))
            } else {
                Ok(7)
            }
        });
        assert_eq!(calls, 1);
        assert!(
            !expected.try_exists().unwrap(),
            "fixture left behind after callback"
        );
        if fails {
            let Error::SelfTest { check, case, found } = result.unwrap_err() else {
                panic!("expected a self-test error");
            };
            assert_eq!(check, FIXTURE_CHECK);
            assert_eq!(case, CASE);
            assert_eq!(found, ["distinct finding"]);
        } else {
            assert_eq!(result.unwrap(), 7);
        }
    }

    let empty = with_fresh_dir(&root, FIXTURE_CHECK, |dir| -> Result<usize, Error> {
        assert_eq!(dir, expected);
        assert!(!dir.try_exists().unwrap());
        Ok(7)
    });
    assert_eq!(empty.unwrap(), 7);
    assert!(!expected.try_exists().unwrap());
    remove_dir(&root).unwrap();
}

#[test]
fn fresh_fixture_removal_errors_take_precedence() {
    let root = test_dir("fresh-fixture-removal").unwrap();
    let control = root.join("control");
    write_file(&control, "control file").unwrap();
    let kind = fs::remove_dir_all(&control).unwrap_err().kind();
    assert_ne!(kind, std::io::ErrorKind::NotFound);

    let expected = root
        .join("xtask-self-test")
        .join(format!("{FIXTURE_CHECK}-{}", std::process::id()));
    let assert_removal_error = |result: Result<usize, Error>| {
        let Error::PathIo {
            operation,
            path,
            source,
        } = result.unwrap_err()
        else {
            panic!("expected a removal error");
        };
        assert_eq!(operation, "remove fixture directory");
        assert_eq!(path, expected);
        assert_eq!(source.kind(), kind);
        assert!(path.try_exists().unwrap());
    };

    write_file(&expected, "blocks preparation").unwrap();
    let mut calls = 0;
    let result = with_fresh_dir(&root, FIXTURE_CHECK, |_| -> Result<usize, Error> {
        calls += 1;
        Ok(7)
    });
    assert_eq!(calls, 0);
    assert_removal_error(result);
    fs::remove_file(&expected).unwrap();

    for fails in [false, true] {
        let mut calls = 0;
        let result = with_fresh_dir(&root, FIXTURE_CHECK, |dir| -> Result<usize, Error> {
            calls += 1;
            assert_eq!(dir, expected);
            assert!(!dir.try_exists().unwrap());
            write_file(dir, "blocks cleanup").unwrap();
            if fails {
                Err(Error::self_test(
                    FIXTURE_CHECK,
                    "a planted case",
                    vec!["distinct finding".to_owned()],
                ))
            } else {
                Ok(7)
            }
        });
        assert_eq!(calls, 1);
        assert_removal_error(result);
        fs::remove_file(&expected).unwrap();
    }
    remove_dir(&root).unwrap();
}

#[test]
fn a_settled_run_keeps_its_own_error_over_the_removal_s() {
    let root = test_dir("fresh-fixture-settled").unwrap();
    let expected = root
        .join("xtask-self-test")
        .join(format!("{FIXTURE_CHECK}-{}", std::process::id()));
    // A file at the directory's path cannot be removed as one.
    for (result, status) in [
        (Ok(()), 1),
        (Err(Error::rule(FIXTURE_CHECK, "found")), 1),
        (Err(Error::unverified(FIXTURE_CHECK, &["unread"])), 2),
    ] {
        let own = result.as_ref().err().map(ToString::to_string);
        let error = with_fresh_dir_settled(&root, FIXTURE_CHECK, |dir| {
            write_file(dir, "blocks cleanup").unwrap();
            result
        })
        .unwrap_err();
        assert_eq!(error.exit_code(), status);
        match own {
            Some(own) => assert_eq!(error.to_string(), own),
            None => assert!(matches!(error, Error::PathIo { .. }), "{error:?}"),
        }
        fs::remove_file(&expected).unwrap();
    }
    write_file(&expected, "blocks preparation").unwrap();
    let error = with_fresh_dir_settled(&root, FIXTURE_CHECK, |_| Ok(())).unwrap_err();
    assert_eq!(error.exit_code(), 2);
    remove_dir(&root).unwrap();
}

#[test]
fn fixture_writes_manifests_dependencies_and_files() {
    let dir = test_dir("fixture").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-time", &[]);
    fixture.add_crate("ironafs-xdr", &["ironafs-time", "helper", "bytes"]);
    fixture.dependency_line(
        "ironafs-xdr",
        "other = { path = \"../other\", optional = true }",
    );
    fixture.manifest_tail("ironafs-xdr", "[features]\nextra = [\"dep:other\"]\n");
    fixture.lints("ironafs-time", "\n[lints]\n");
    fixture.edition("ironafs-time", "edition = \"2021\"");
    fixture.file("ironafs-xdr", "src/lib.rs", None);
    fixture.file("ironafs-xdr", "src/main.rs", Some("fn main() {}\n"));
    fixture.add_crate_at("tools/ironafs-cli", "ironafs-cli", &[]);
    fixture.add_outside_crate("helper", &["ironafs-time"]);
    fixture.add_third_party("bytes", &["libc"]);
    fixture.add_third_party("libc", &[]);

    let manifest = fixture.write(&dir).unwrap();

    assert_eq!(manifest, dir.join("workspace/Cargo.toml"));
    let read = |path: &str| fs::read_to_string(dir.join(path)).unwrap();
    assert_eq!(
        read("workspace/Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n\n\
         [workspace.package]\nedition = \"2024\"\n\n\
         [workspace.lints.rust]\nunsafe_code = \"forbid\"\n"
    );
    assert_eq!(
        read("workspace/crates/ironafs-time/Cargo.toml"),
        "[package]\nname = \"ironafs-time\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\n\n[lints]\n"
    );
    assert_eq!(
        read("workspace/crates/ironafs-xdr/Cargo.toml"),
        "[package]\nname = \"ironafs-xdr\"\nversion = \"0.0.0\"\nedition.workspace = true\n\n\
         [dependencies]\nironafs-time = { path = \"../../../workspace/crates/ironafs-time\" }\n\
         helper = { path = \"../../../outside/helper\" }\n\
         bytes = \"1\"\n\
         other = { path = \"../other\", optional = true }\n\
         \n[lints]\nworkspace = true\n\
         [features]\nextra = [\"dep:other\"]\n"
    );
    assert_eq!(
        read("outside/helper/Cargo.toml"),
        "[package]\nname = \"helper\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
         [dependencies]\nironafs-time = { path = \"../../workspace/crates/ironafs-time\" }\n"
    );
    assert_eq!(
        read("vendor/bytes/Cargo.toml"),
        "[package]\nname = \"bytes\"\nversion = \"1.0.0\"\nedition = \"2024\"\n\n\
         [dependencies]\nlibc = \"1\"\n"
    );
    assert_eq!(
        read("vendor/bytes/.cargo-checksum.json"),
        "{\"files\":{},\"package\":null}"
    );
    assert!(dir.join("workspace/tools/ironafs-cli/src/lib.rs").is_file());
    assert!(!dir.join("workspace/crates/ironafs-xdr/src/lib.rs").exists());
    assert_eq!(
        read("workspace/crates/ironafs-xdr/src/main.rs"),
        "fn main() {}\n"
    );
    assert_eq!(
        fixture.names(),
        ["ironafs-time", "ironafs-xdr", "ironafs-cli"]
    );
    assert_eq!(
        fixture.config(&dir),
        [
            "source.crates-io.replace-with='fixture'".to_owned(),
            format!(
                "source.fixture.directory='{}'",
                dir.join("vendor").display()
            ),
        ]
    );
    assert_eq!(Fixture::default().config(&dir), [] as [String; 0]);
    remove_dir(&dir).unwrap();
    remove_dir(&dir).unwrap();
}

#[test]
fn remove_dependency_line_drops_only_that_line() {
    let dir = test_dir("fixture-remove").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-time", &[]);
    fixture.add_crate("ironafs-xdr", &["ironafs-time"]);
    fixture.dependency_line("ironafs-xdr", "kept = \"1\"");
    fixture.dependency_line("ironafs-xdr", "dropped = \"1\"");

    fixture.remove_dependency_line("ironafs-xdr", "dropped = \"1\"");

    fixture.write(&dir).unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("workspace/crates/ironafs-xdr/Cargo.toml")).unwrap(),
        "[package]\nname = \"ironafs-xdr\"\nversion = \"0.0.0\"\nedition.workspace = true\n\n\
         [dependencies]\nironafs-time = { path = \"../../../workspace/crates/ironafs-time\" }\n\
         kept = \"1\"\n\
         \n[lints]\nworkspace = true\n"
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn workspace_tail_follows_the_workspace_manifest() {
    let dir = test_dir("fixture-tail").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-time", &[]);
    fixture.workspace_tail("\n[patch.crates-io]\nx = { path = \"crates/x\" }\n");

    let manifest = fixture.write(&dir).unwrap();

    assert!(
        fs::read_to_string(manifest).unwrap().ends_with(
            "unsafe_code = \"forbid\"\n\n[patch.crates-io]\nx = { path = \"crates/x\" }\n"
        )
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn outside_version_replaces_only_the_outside_crate_s_version() {
    let dir = test_dir("fixture-version").unwrap();
    // The outside crate shares a workspace crate's name: only it changes.
    let mut fixture = Fixture::default();
    fixture.add_crate("helper", &[]);
    fixture.add_outside_crate("helper", &[]);
    fixture.outside_version("helper", "2.0.0");

    fixture.write(&dir).unwrap();

    assert!(
        fs::read_to_string(dir.join("outside/helper/Cargo.toml"))
            .unwrap()
            .starts_with("[package]\nname = \"helper\"\nversion = \"2.0.0\"\n")
    );
    assert!(
        fs::read_to_string(dir.join("workspace/crates/helper/Cargo.toml"))
            .unwrap()
            .starts_with("[package]\nname = \"helper\"\nversion = \"0.0.0\"\n")
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn third_party_tail_changes_only_the_third_party_crate_of_a_shared_name() {
    let dir = test_dir("fixture-third-party-tail").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-disk", &[]);
    fixture.add_third_party("ironafs-disk", &[]);
    fixture.third_party_tail("ironafs-disk", "[features]\nextra = []\n");

    fixture.write(&dir).unwrap();

    let read = |path: &str| fs::read_to_string(dir.join(path)).unwrap();
    assert!(read("vendor/ironafs-disk/Cargo.toml").ends_with("[features]\nextra = []\n"));
    assert!(!read("workspace/crates/ironafs-disk/Cargo.toml").contains("extra"));
    remove_dir(&dir).unwrap();
}

#[test]
fn a_third_party_crate_sharing_a_workspace_crate_s_name_keeps_its_own_dependencies() {
    let dir = test_dir("fixture-shared-dependencies").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-disk", &[]);
    fixture.add_third_party("ironafs-disk", &["libc"]);
    fixture.add_third_party("libc", &[]);

    fixture.write(&dir).unwrap();

    let read = |path: &str| fs::read_to_string(dir.join(path)).unwrap();
    assert!(read("vendor/ironafs-disk/Cargo.toml").contains("[dependencies]\nlibc = \"1\"\n"));
    assert!(!read("workspace/crates/ironafs-disk/Cargo.toml").contains("libc"));
    remove_dir(&dir).unwrap();
}

#[test]
fn test_dir_lies_empty_under_the_directory_cargo_built_the_test_into() {
    let executable = std::env::current_exe().unwrap();
    let build = build_dir_of(&executable).unwrap();
    let dir = test_dir("fixture-test-dir-under-target").unwrap();

    assert!(
        dir.starts_with(build),
        "{} under {}",
        dir.display(),
        build.display()
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    // A target directory set for this run is the one in use, unless a
    // separate build directory holds the executable instead. Only a build
    // directory set in the environment is seen: one set by `build.build-dir`
    // in a configuration file or by `--config` is not, and such a run fails
    // here. Cargo resolves a relative target directory from the directory it
    // was started in, which this test does not know, so only an absolute one
    // is compared.
    if let Some(target) = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .filter(|target| target.is_absolute())
        .filter(|_| std::env::var_os("CARGO_BUILD_BUILD_DIR").is_none())
    {
        let target = fs::canonicalize(target).unwrap();
        assert!(
            fs::canonicalize(&dir).unwrap().starts_with(&target),
            "{} under {}",
            dir.display(),
            target.display()
        );
    }
    remove_dir(&dir).unwrap();
}

#[test]
fn test_dir_gives_two_names_two_directories() {
    let first = test_dir("fixture-test-dir-first").unwrap();
    let second = test_dir("fixture-test-dir-second").unwrap();

    assert_ne!(first, second);
    assert!(first.is_dir() && second.is_dir());
    remove_dir(&first).unwrap();
    remove_dir(&second).unwrap();
}

#[test]
fn test_dir_removes_a_directory_already_at_its_path_instead_of_reusing_it() {
    let earlier = test_dir("fixture-test-dir-again").unwrap();
    fs::create_dir(earlier.join("left")).unwrap();
    fs::write(earlier.join("left").join("file"), "left behind").unwrap();

    let dir = test_dir("fixture-test-dir-again").unwrap();

    assert_eq!(dir, earlier);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    remove_dir(&dir).unwrap();
}

#[test]
fn build_dir_of_is_the_executable_s_own_directory() {
    let executable = Path::new("/w/target/debug/build/xtask/0123/out/xtask-0123");

    assert_eq!(
        build_dir_of(executable).unwrap(),
        Path::new("/w/target/debug/build/xtask/0123/out")
    );
}

#[test]
fn build_dir_of_fails_rather_than_falling_back_when_the_executable_has_no_directory() {
    for executable in [Path::new("xtask-0123"), Path::new("/")] {
        match build_dir_of(executable) {
            Err(crate::Error::PathIo {
                operation,
                path,
                source,
            }) => {
                assert_eq!(operation, "find the directory of the test executable");
                assert_eq!(path, executable);
                assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
            }
            other => panic!("expected no directory for {executable:?}, found {other:?}"),
        }
    }
}

#[test]
fn replace_one_replaces_only_a_text_that_occurs_once() {
    assert_eq!(replace_one("abc", "b", "x"), Ok("axc".to_owned()));
    assert_eq!(replace_one("abc", "d", "x"), Err(0));
    assert_eq!(replace_one("aaa", "aa", "x"), Err(2), "they overlap");
    assert_eq!(replace_one("a", "", "x"), Err(0), "it names no place");
}
