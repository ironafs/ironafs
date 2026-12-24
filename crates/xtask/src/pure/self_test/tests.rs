// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the control that removes a dependency-info file: which file it
//! removes, how it fails, and the line it prints.

use std::fs;
use std::io::ErrorKind;
use std::path::{MAIN_SEPARATOR, Path};

use super::{
    Built, CHECK, CONTROLS, SYSROOT, TOP, core_sysroot, remove_first_dep_info, run_controls,
};
use crate::Error;
use crate::fixture::{remove_dir, test_dir, write_file};
use crate::pure::matrix::read_gap;
use crate::pure::matrix::tests::triple;
use crate::pure::toolchain_sysroot;

/// The control under test.
const NAME: &str = "a run whose dependency-info file is gone";

/// A library reported for `name`, with its files below `dir`.
fn library(dir: &Path, name: &str, target: &str, profile: &str) -> Built {
    Built {
        triple: triple(name, target, profile),
        dep_info: dir.join(format!("{target}/{profile}/{name}.d")),
        lib_root: dir.join(format!("crates/{name}/src/lib.rs")),
    }
}

#[test]
fn remove_first_dep_info_is_caught_alike_in_either_report_order() {
    let dir = test_dir("pure-dep-info-order").unwrap();
    // Neither order starts with the first triple of the planted crate, and
    // the first triple of all is another crate's.
    let reported = |reversed: bool| {
        let mut found = vec![
            library(&dir, TOP, "b", "dev"),
            library(&dir, "ironafs-time", "a", "dev"),
            library(&dir, TOP, "a", "release"),
            library(&dir, TOP, "a", "dev"),
            library(&dir, TOP, "c", "dev"),
        ];
        if reversed {
            found.reverse();
        }
        found
    };
    // Each library with a gap: whether its file is gone, and the finding. A
    // library with none still lists its root.
    let caught = |reversed: bool| -> Vec<(bool, String)> {
        let reported = reported(reversed);
        for found in &reported {
            let root = found.lib_root.strip_prefix(&dir).unwrap();
            let text = format!("x: {}\n", root.display());
            write_file(&found.dep_info, &text).unwrap();
            assert_eq!(read_gap(found, Some(&text), &dir), None);
        }
        remove_first_dep_info(&reported).unwrap();
        reported
            .iter()
            .filter_map(|found| {
                let present = found.dep_info.try_exists().unwrap();
                let text = present.then(|| fs::read_to_string(&found.dep_info).unwrap());
                let gap = read_gap(found, text.as_deref(), &dir)?;
                Some((!present, gap.to_string()))
            })
            .collect()
    };
    let [one, other] = [caught(false), caught(true)];
    remove_dir(&dir).unwrap();
    assert_eq!(one, other);
    let [(gone, finding)] = &one[..] else {
        panic!("expected one finding, got {one:?}");
    };
    assert!(gone, "the file is still there: {finding}");
    assert!(finding.starts_with("(ironafs-xdr, a, dev): "), "{finding}");
}

#[test]
fn remove_first_dep_info_fails_without_a_library_of_the_planted_crate() {
    let other = library(Path::new("/t"), "ironafs-time", "a", "dev");
    for reported in [&[][..], &[other][..]] {
        let error = remove_first_dep_info(reported).unwrap_err();
        let Error::SelfTest { check, case, found } = error else {
            panic!("expected a self-test failure, got {error:?}");
        };
        assert_eq!((check, case), (CHECK, NAME));
        assert_eq!(found, ["cargo reported no library of ironafs-xdr"]);
    }
}

#[test]
fn remove_first_dep_info_fails_when_the_file_cannot_be_removed() {
    let dir = test_dir("pure-dep-info-absent").unwrap();
    let absent = library(&dir, TOP, "a", "dev");
    let result = remove_first_dep_info(std::slice::from_ref(&absent));
    remove_dir(&dir).unwrap();
    let error = result.unwrap_err();
    let Error::PathIo {
        operation,
        path,
        source,
    } = error
    else {
        panic!("expected a file error, got {error:?}");
    };
    assert_eq!(operation, "remove dependency-info file");
    assert_eq!(path, absent.dep_info);
    assert_eq!(source.kind(), ErrorKind::NotFound);
}

/// Runs the control through cargo and the matrix judge in two directories
/// that differ only in the process id their names end with. Only that id is
/// replaced before the lines are compared.
#[test]
fn missing_dep_info_control_prints_one_line_whatever_its_directory() {
    let scratch = test_dir("pure-dep-info-line").unwrap();
    let toolchain = toolchain_sysroot(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let targets = ["x86_64-unknown-linux-gnu".to_owned()];
    let control = CONTROLS
        .iter()
        .position(|control| control.name == NAME)
        .unwrap();
    // With the separator after it, so that only the whole name matches.
    let named = |id: &str| {
        let dir = scratch.join(format!("check-pure-{id}"));
        format!("{}{MAIN_SEPARATOR}", dir.display())
    };
    let shown = named("PID");
    let printed = |process: u32| {
        let dir = scratch.join(format!("check-pure-{process}"));
        core_sysroot(&toolchain, &targets, &dir.join(SYSROOT)).unwrap();
        let mut output = Vec::new();
        run_controls(&CONTROLS[control..=control], &targets, &dir, &mut output).unwrap();
        String::from_utf8(output)
            .unwrap()
            .replace(&named(&process.to_string()), &shown)
    };
    let [one, other] = [printed(1), printed(23456)];
    remove_dir(&scratch).unwrap();
    assert_eq!(one, other);
    let line = one.strip_suffix('\n').unwrap();
    assert!(!line.contains('\n'), "more than one line: {one}");
    assert!(
        line.starts_with(&format!(
            "caught: {NAME}: ({TOP}, x86_64-unknown-linux-gnu, dev): "
        )),
        "{line}"
    );
    assert!(line.contains(&shown), "{line}");
}
