// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pure-crate rules that need no compiler, and for the
//! build's cargo command and what it does under a caller's settings.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::matrix::Triple;
use super::{
    Cargo, Plan, Violation, build_violations, check_command, closure_violations, compile,
    config_files, config_words, core_sysroot, extern_lines, file_macro_words, first_error,
    library_names, pure_members, root_alloc, root_cfg_lines, root_no_std, toolchain_sysroot,
    toolchain_targets,
};
use crate::Error;
use crate::fixture::{Fixture, remove_dir, test_dir, write_file};
use crate::metadata::{Member, Package, Workspace};
use crate::rust_source;

#[test]
fn toolchain_targets_reads_the_targets_array() {
    let text = "[toolchain]\nchannel = \"1.100.0\"\n# targets = [\"commented\"]\n\
                targets = [\n  \"x86_64-unknown-linux-gnu\", # first\n  \"aarch64-apple-darwin\",\n]\n\
                after = [\"not-a-target\"]\n";
    assert_eq!(
        toolchain_targets(text).unwrap(),
        ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]
    );
    assert_eq!(
        toolchain_targets("targets = [\"a\", \"b\"]\n").unwrap(),
        ["a", "b"]
    );
    assert!(toolchain_targets("[toolchain]\nchannel = \"1\"\n").is_err());
    assert!(toolchain_targets("targets = []\n").is_err());
}

#[test]
fn toolchain_targets_reads_this_repository_s_six_targets() {
    let text = include_str!("../../../../rust-toolchain.toml");
    assert_eq!(toolchain_targets(text).unwrap().len(), 6);
}

#[test]
fn config_words_find_flags_compilers_and_environment_anywhere() {
    let text = b"[alias]\nxtask = \"run --package xtask --\"\n\
                 [build]\nrustflags = [\"-C\", \"x\"]\n\
                 [target.'cfg(unix)']\nrustflags = []\n\
                 rustc-wrapper = \"w\"\nrustc-workspace-wrapper = \"w\"\nrustc = \"r\"\n\
                 [env]\nenv.X = \"1\"\nenv = { X = \"1\" }\n\
                 # rustflags only in a comment\n\
                 environment = 1\nCARGO_ENV = 1\nmy-env = 1\n";
    let found: Vec<(usize, &str)> = config_words(text)
        .into_iter()
        .map(|(line, word, _)| (line, word))
        .collect();
    assert_eq!(
        found,
        [
            (4, "rustflags"),
            (6, "rustflags"),
            (7, "rustc"),
            (8, "rustc"),
            (9, "rustc"),
            (10, "env"),
            (11, "env"),
            (12, "env"),
            (13, "rustflags"),
            (16, "env"),
        ]
    );
}

#[test]
fn extern_lines_allow_only_the_alloc_line() {
    let text = b"#![no_std]\n  extern crate alloc;  \r\n\
                 extern crate std;\n\
                 #[cfg(not(debug_assertions))] extern crate std;\n\
                 extern crate alloc as std;\n\
                 extern crate alloc; extern crate std;\n\
                 unsafe extern \"C\" { fn f(); }\n\
                 pub extern \"C\" fn g() {}\n\
                 // extern in a comment\n\
                 let r#extern = 1;\n\
                 extern\xe2\x80\xa8crate std;\n\
                 /// External, externally, my_extern, extern_x: none of these\n";
    assert_eq!(extern_lines(text), [3, 4, 5, 6, 7, 8, 9, 10, 11]);
}

#[test]
fn file_macro_words_find_each_name_as_a_word_on_any_line() {
    let text = b"// include! in a comment\n\
                 const S: &str = \"include_str\";\n\
                 x!(r#include_bytes, include);\n\
                 included, my_include, include_strs, include_bytes2: none of these\n\
                 \xff include\n";
    assert_eq!(
        file_macro_words(text),
        [
            (1, "include"),
            (2, "include_str"),
            (3, "include"),
            (3, "include_bytes"),
            (5, "include"),
        ]
    );
}

fn root(source: &str) -> Option<usize> {
    root_no_std(&rust_source::tokens(source).unwrap())
}

#[test]
fn root_no_std_wants_the_unconditional_inner_attribute_at_the_start() {
    assert_eq!(root("//! Doc.\n#![no_std]\nextern crate alloc;\n"), Some(3));
    assert_eq!(root("#![doc = \"x\"]\n#![no_std] // why\n"), Some(9));
    assert_eq!(root("#![forbid(unsafe_code)]\n# ! [ no_std ]\n"), Some(11));
    assert_eq!(
        root("/* #![no_std] */\n#![cfg_attr(not(panic = \"abort\"), no_std)]\n"),
        None
    );
    assert_eq!(root("/*\n#![no_std]\n*/\n"), None);
    assert_eq!(root("#![cfg_attr(all(), no_std)]\n"), None);
    assert_eq!(root("const S: &str = \"\n#![no_std]\n\";\n"), None);
    assert_eq!(root("fn f() {}\n#![no_std]\n"), None);
    assert_eq!(root("macro_rules! m { () => { #![no_std] } }\n"), None);
    assert_eq!(root("#![no_std, no_main]\n"), None);
    assert_eq!(root("#![no_std\n"), None);
    // An attribute whose delimiters cross closes nothing: the list ends
    // there, and a `#![no_std]` inside it is not one of the root's.
    assert_eq!(root("#![a(] #![no_std] )]\n"), None);
    assert_eq!(root(""), None);
}

fn alloc(source: &str) -> bool {
    root_alloc(&rust_source::tokens(source).unwrap())
}

#[test]
fn root_alloc_wants_the_unconditional_line_at_the_top_level() {
    assert!(alloc("#![no_std]\nextern crate alloc;\n"));
    assert!(alloc(
        "//! Doc.\n#![no_std]\n#![forbid(unsafe_code)]\nextern crate alloc;\n"
    ));
    assert!(alloc(
        "#![no_std]\nmod a {}\n/// Doc.\nextern crate alloc;\nuse alloc::vec::Vec;\n"
    ));
    assert!(!alloc("#![no_std]\n"));
    assert!(!alloc(
        "#![no_std]\n#[cfg(not(panic = \"abort\"))]\nextern crate alloc;\n"
    ));
    assert!(!alloc(
        "#![no_std]\n#[cfg(all())] /* c */ extern crate alloc;\n"
    ));
    assert!(!alloc("#![no_std]\nmod inner { extern crate alloc; }\n"));
    assert!(!alloc(
        "#![no_std]\nmacro_rules! m { () => { extern crate alloc; } }\n"
    ));
    assert!(!alloc("#![no_std]\npub extern crate alloc;\n"));
    assert!(!alloc("#![no_std]\nextern crate alloc as a;\n"));
    assert!(!alloc("#![no_std]\n// extern crate alloc;\n"));
}

fn root_cfg(source: &str) -> Vec<usize> {
    root_cfg_lines(&rust_source::tokens(source).unwrap())
}

#[test]
fn root_cfg_lines_find_a_crate_level_cfg_in_any_form() {
    assert_eq!(root_cfg("#![no_std]\n#![cfg(unix)]\n"), [2]);
    assert_eq!(root_cfg("#![cfg(not(test))]\n#![no_std]\n"), [1]);
    assert_eq!(
        root_cfg("#![no_std]\n#![cfg_attr(windows, cfg(any()))]\n"),
        [2]
    );
    assert_eq!(
        root_cfg("#![no_std]\n#![cfg_attr(test, allow(dead_code))]\n"),
        [] as [usize; 0]
    );
    assert_eq!(
        root_cfg("#![no_std]\n#![doc = \"cfg\"]\n#[cfg(test)]\nmod tests;\n"),
        [] as [usize; 0]
    );
    assert_eq!(
        root_cfg("#![no_std]\nmod m {\n    #![cfg(unix)]\n}\n"),
        [] as [usize; 0]
    );
}

fn names(source: &str, allowed: Option<usize>) -> Vec<(usize, String)> {
    library_names(&rust_source::tokens(source).unwrap(), allowed)
        .into_iter()
        .map(|(line, name, _)| (line, name))
        .collect()
}

#[test]
fn library_names_hold_for_every_cfg() {
    let source = "#![no_std]\n\
                  extern crate alloc;\n\
                  #[cfg(not(panic = \"abort\"))]\n\
                  extern crate alloc;\n\
                  #[cfg(panic = \"abort\")] extern crate std as hidden;\n\
                  #![cfg_attr(not(target_env = \"musl\"), no_std)]\n\
                  use alloc as std;\n\
                  include!(\"../ext.rs\");\n\
                  const T: &str = core::include_str!(\"t\");\n\
                  #[doc = include_bytes!(\"b\")] fn b() {}\n\
                  use core::include as inc;\n\
                  #[path = \"../p.rs\"] mod p;\n\
                  #[cfg_attr(all(), path = \"q.rs\")] mod q;\n\
                  macro_rules! m { ($a:meta) => { #[$a] mod x {} }; ($c:ident) => { $c!(\"x\") } }\n\
                  #[cfg(debug_assertions)] fn u() { unsafe { core::arch::asm!(\"nop\") } }\n\
                  core::arch::global_asm!(\"\");\n\
                  unsafe extern \"C\" { fn f(); }\n\
                  extern crate alloc as a;\n\
                  // std, no_std, include!, unsafe and extern in a comment\n\
                  const S: &str = \"std no_std include!(x) unsafe extern\";\n\
                  fn ok(path: &str, r#unsafe: u8, r#extern: u8) { let path = 1; }\n\
                  struct S2 { std_like: u8 }\n";
    assert_eq!(
        names(source, Some(3)),
        [
            (4, "extern".into()),
            (5, "extern".into()),
            (5, "std".into()),
            (6, "no_std".into()),
            (7, "std".into()),
            (8, "include!".into()),
            (9, "include_str!".into()),
            (10, "include_bytes!".into()),
            (11, "include".into()),
            (12, "#[path]".into()),
            (13, "#[path]".into()),
            (14, "#[$".into()),
            (14, "$c!".into()),
            (15, "unsafe".into()),
            (15, "arch".into()),
            (15, "asm!".into()),
            (16, "arch".into()),
            (16, "global_asm!".into()),
            (17, "unsafe".into()),
            (17, "extern".into()),
            (18, "extern".into()),
        ]
    );
    assert_eq!(names("#![no_std]\n", None), [(1, "no_std".into())]);
}

#[test]
fn library_names_refuse_other_test_support_exports() {
    let source = "use ironafs_test_support::SeededClock;\n\
                  use {core::mem, ironafs_test_support::{Property, SeededClock as Clock}};\n\
                  use ::ironafs_test_support::{Source, self as support};\n\
                  use {::ironafs_test_support::SeededRng as Rng};\n\
                  use ironafs_test_support::*;\n\
                  use ironafs_test_support as support;\n\
                  type Clock = ::ironafs_test_support::SeededClock;\n\
                  let clock = r#ironafs_test_support::SeededClock::from_seed(1);\n\
                  return ::ironafs_test_support::SeededClock::from_seed(1);\n\
                  macro_rules! helper { ($name:ident) => { ironafs_test_support::$name }; }\n\
                  helper!(ironafs_test_support);\n\
                  macro_rules! import { ($Property:ident) => { use ironafs_test_support::{$Property}; }; }\n\
                  fn clock() -> ::ironafs_test_support::SeededClock { loop {} }\n\
                  match seed { 1 => ::ironafs_test_support::SeededClock::from_seed(1), _ => clock() };\n";
    let expected = [
        (1, "ironafs_test_support::SeededClock"),
        (2, "ironafs_test_support::SeededClock"),
        (3, "ironafs_test_support"),
        (4, "ironafs_test_support::SeededRng"),
        (5, "ironafs_test_support::*"),
        (6, "ironafs_test_support"),
        (7, "ironafs_test_support::SeededClock"),
        (8, "ironafs_test_support::SeededClock::from_seed"),
        (9, "ironafs_test_support::SeededClock::from_seed"),
        (10, "ironafs_test_support"),
        (11, "ironafs_test_support"),
        (12, "ironafs_test_support"),
        (13, "ironafs_test_support::SeededClock"),
        (14, "ironafs_test_support::SeededClock::from_seed"),
    ];
    assert_eq!(
        names(source, None),
        expected.map(|(line, name)| (line, name.into()))
    );
}

#[test]
fn library_names_report_test_support_reason_and_citation() {
    let tokens = rust_source::tokens("use ironafs_test_support::SeededClock;\n").unwrap();
    let found = library_names(&tokens, None);
    assert_eq!(
        found,
        [(
            1,
            "ironafs_test_support::SeededClock".into(),
            "a pure crate's library source may use only Property and Source from \
             ironafs-test-support",
        )]
    );
    let (line, name, reason) = found.into_iter().next().unwrap();
    let violation = Violation::Source {
        file: Path::new("crates/ironafs-xdr/src/tests.rs").into(),
        line,
        name,
        reason,
    };
    assert_eq!(
        violation.to_string(),
        "crates/ironafs-xdr/src/tests.rs:1: names ironafs_test_support::SeededClock: \
         a pure crate's library source may use only Property and Source from ironafs-test-support \
         (testing.md §5.1)"
    );
}

#[test]
fn library_names_allow_property_source_and_unrelated_names() {
    let source = "use ironafs_test_support::{Property, Source as Draws};\n\
                  use {::ironafs_test_support::Source as OtherDraws};\n\
                  let _ = Property::new(\"example\");\n\
                  let _ = Draws::from_seed(1);\n\
                  let _ = ::ironafs_test_support::Source::from_seed(1);\n\
                  use crate::ironafs_test_support::{SeededClock, Source};\n\
                  type Clock = other::ironafs_test_support::SeededClock;\n\
                  let _ = fixture.ironafs_test_support;\n\
                  let _ = SeededClock::from_seed(1);\n";
    assert_eq!(names(source, None), []);
}

#[test]
fn library_names_refuse_macro_names_anywhere() {
    let source = "#![no_std]\n\
                  macro_rules! pull { ($bang:tt $name:ident) => { $name $bang(\"x\"); }; }\n\
                  pull!(! include);\n\
                  fn f(include_str: u8, include_bytes: u8) {}\n\
                  mod asm {}\n\
                  use core::arch::{global_asm as g, naked_asm};\n\
                  const R: u8 = r#include;\n\
                  fn ok(included: u8, asm_like: u8, my_include: u8) {}\n";
    assert_eq!(
        names(source, Some(3)),
        [
            (3, "include".into()),
            (4, "include_str".into()),
            (4, "include_bytes".into()),
            (5, "asm".into()),
            (6, "arch".into()),
            (6, "global_asm".into()),
            (6, "naked_asm".into()),
            (7, "include".into()),
        ]
    );
}

#[test]
fn library_names_refuse_the_processor_s_own_interfaces_in_every_form() {
    let source = "#![no_std]\n\
                  #[cfg(target_arch = \"x86_64\")]\n\
                  pub fn id() -> u32 { core::arch::x86_64::__cpuid(0).eax }\n\
                  use core::arch::x86_64::__cpuid_count as count;\n\
                  use core::{arch as a};\n\
                  pub const R: u8 = r#arch;\n\
                  // core::arch in a comment\n\
                  pub fn ok(archive: u8, my_arch: u8) {}\n";
    assert_eq!(
        names(source, Some(3)),
        [
            (3, "arch".into()),
            (4, "arch".into()),
            (5, "arch".into()),
            (6, "arch".into()),
        ]
    );
}

#[test]
fn library_names_refuse_a_hash_that_does_not_open_an_attribute() {
    let source = "#![no_std]\n\
                  macro_rules! load { ($group:tt) => { # $group mod hidden; }; }\n\
                  load!([path = \"x\"]);\n\
                  macro_rules! inner { ($group:tt) => { # ! $group }; }\n\
                  macro_rules! pass { ($($t:tt)*) => { $($t)* }; }\n\
                  pass!(#);\n\
                  # [inline] fn spaced() {}\n\
                  # ! [allow(dead_code)]\n\
                  const S: &str = r#\"#\"#;\n\
                  // # in a comment\n";
    assert_eq!(
        names(source, Some(3)),
        [(2, "#".into()), (4, "#".into()), (6, "#".into())]
    );
}

#[cfg(unix)]
#[test]
fn package_files_list_every_file_and_follow_no_link() {
    let root = crate::fixture::test_dir("pure-package").unwrap();
    for path in [
        "ext.rs",
        "src/lib.rs",
        "src/data.bin",
        "tests/it.rs",
        "target/x.rs",
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    std::os::unix::fs::symlink(".", root.join("src/loop")).unwrap();
    std::os::unix::fs::symlink("../ext.rs", root.join("src/ext.rs")).unwrap();

    let (files, links) = super::package_files(&root, &root.join("target")).unwrap();

    assert_eq!(
        files,
        [
            root.join("ext.rs"),
            root.join("src/data.bin"),
            root.join("src/lib.rs"),
            root.join("tests/it.rs"),
        ]
    );
    assert_eq!(links, [root.join("src/ext.rs"), root.join("src/loop")]);

    let mut project = workspace(vec![package("pure", true, &[])]);
    project.root = root.clone();
    project.target_dir = root.join("target");
    project.members[0].dir = root.clone();
    project.members[0].lib_root = Some(root.join("src/lib.rs"));
    fs::write(root.join("src/lib.rs"), "#![no_std]\nextern crate alloc;\n").unwrap();
    assert_eq!(
        super::source_violations(&project, &project.members[0]).unwrap(),
        [
            Violation::Symlink("src/ext.rs".into()),
            Violation::Symlink("src/loop".into()),
        ]
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn core_sysroot_replaces_a_previous_run_without_changing_the_toolchain() {
    let root = crate::fixture::test_dir("pure-sysroot").unwrap();
    let libraries = root.join("lib/rustlib/test/lib");
    fs::create_dir_all(&libraries).unwrap();
    let library = |prefix: &str| libraries.join(format!("{prefix}test.rmeta"));
    for prefix in super::SYSROOT_LIBRARIES {
        fs::write(library(prefix), b"metadata").unwrap();
    }
    let dir = root.join("sysroot");
    let targets = ["test".to_owned()];
    super::core_sysroot(&root, &targets, &dir).unwrap();
    let stale = dir.join("stale");
    fs::write(&stale, "").unwrap();

    super::core_sysroot(&root, &targets, &dir).unwrap();

    assert!(!stale.try_exists().unwrap());
    for prefix in super::SYSROOT_LIBRARIES {
        assert_eq!(fs::read(library(prefix)).unwrap(), b"metadata");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn first_error_prefers_the_compiler_s_own_line() {
    assert_eq!(
        first_error(
            b"warning: x\nerror[E0463]: can't find crate for `std`\nerror: could not compile `a`\n"
        ),
        "error[E0463]: can't find crate for `std`"
    );
    assert_eq!(
        first_error(b"error: could not compile `a`\n"),
        "error: could not compile `a`"
    );
    assert_eq!(first_error(b""), "cargo failed with no error line");
}

#[test]
fn config_files_skip_the_target_directory_git_and_nested_checkouts() {
    let root = crate::fixture::test_dir("pure-configs").unwrap();
    for (path, contents) in [
        (".cargo/config.toml", ""),
        ("crates/a/.cargo/config", ""),
        ("crates/a/.cargo/other.toml", ""),
        ("crates/a/config.toml", ""),
        ("target/.cargo/config.toml", ""),
        (".git/.cargo/config.toml", ""),
        ("nested/.git", "gitdir: x"),
        ("nested/.cargo/config.toml", ""),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    let found = config_files(&root, &root.join("target")).unwrap();

    assert_eq!(
        found,
        [
            root.join(".cargo/config.toml"),
            root.join("crates/a/.cargo/config"),
        ]
    );
    fs::remove_dir_all(&root).unwrap();
}

fn package(name: &str, member: bool, dependencies: &[&str]) -> Package {
    Package {
        id: name.into(),
        name: name.into(),
        path: Some(PathBuf::from(format!("/w/crates/{name}"))),
        member,
        dependencies: dependencies.iter().map(|name| (*name).into()).collect(),
        dev_dependencies: Vec::new(),
        target_kinds: vec!["lib".into()],
        links: None,
        features: Vec::new(),
        declarations: Vec::new(),
    }
}

fn workspace(packages: Vec<Package>) -> Workspace {
    Workspace {
        root: PathBuf::from("/w"),
        target_dir: PathBuf::from("/w/target"),
        members: packages
            .iter()
            .filter(|package| package.member)
            .map(|package| Member {
                name: package.name.clone(),
                id: package.id.clone(),
                dir: PathBuf::from(format!("/w/crates/{}", package.name)),
                lib_root: Some(PathBuf::from(format!(
                    "/w/crates/{}/src/lib.rs",
                    package.name
                ))),
                targets: Vec::new(),
                target_kinds: package.target_kinds.clone(),
                editions: vec!["2024".into()],
                build_script: None,
                renamed: Vec::new(),
            })
            .collect(),
        packages,
    }
}

/// The kinds both checks must accept, independent of the production list.
pub(crate) const ALLOWED_TARGETS: [&str; 5] = ["lib", "rlib", "test", "bench", "example"];

/// The kinds both checks must report in input order.
pub(crate) const REFUSED_TARGETS: [&str; 4] = ["bin", "custom-build", "proc-macro", "future-kind"];

#[test]
fn closure_checks_target_kinds() {
    let mut graph = workspace(vec![
        package("ironafs-rx", true, &["ironafs-xdr"]),
        package("ironafs-xdr", true, &[]),
    ]);
    graph.packages[1].target_kinds = ALLOWED_TARGETS.map(String::from).into();
    assert_eq!(closure_violations(&graph, &graph.members[0]), []);

    graph.packages[1]
        .target_kinds
        .extend(REFUSED_TARGETS.map(String::from));
    assert_eq!(
        closure_violations(&graph, &graph.members[0]),
        REFUSED_TARGETS.map(|target| Violation::Target {
            name: "ironafs-xdr".into(),
            target: target.into(),
        })
    );
}

#[test]
fn closure_violations_keep_a_pure_crate_to_pure_crates_without_build_time_code() {
    let graph = workspace(vec![
        package("ironafs-rx", true, &["ironafs-xdr", "ironafs-client"]),
        Package {
            features: vec![("std".into(), Vec::new())],
            ..package("ironafs-xdr", true, &["ironafs-time", "outside"])
        },
        Package {
            target_kinds: vec!["lib".into(), "custom-build".into()],
            links: Some("native".into()),
            ..package("ironafs-time", true, &[])
        },
        package("ironafs-client", true, &["deeper"]),
        Package {
            target_kinds: vec!["proc-macro".into()],
            ..package("outside", false, &[])
        },
        package("deeper", false, &[]),
    ]);
    let member = |name: &str| {
        graph
            .members
            .iter()
            .find(|member| member.name == name)
            .unwrap()
    };

    assert_eq!(
        closure_violations(&graph, member("ironafs-rx")),
        [
            Violation::Closure {
                from: "ironafs-rx".into(),
                via: vec![],
                to: "ironafs-client".into(),
            },
            Violation::Closure {
                from: "ironafs-rx".into(),
                via: vec!["ironafs-xdr".into()],
                to: "outside".into(),
            },
            Violation::Features {
                name: "ironafs-xdr".into(),
                features: vec!["std".into()],
            },
            Violation::Target {
                name: "ironafs-time".into(),
                target: "custom-build".into(),
            },
            Violation::Links {
                name: "ironafs-time".into(),
                links: "native".into(),
            },
            Violation::Target {
                name: "outside".into(),
                target: "proc-macro".into(),
            },
        ]
    );
    assert_eq!(closure_violations(&graph, member("ironafs-time")).len(), 2);
}

#[test]
fn violations_name_the_file_and_the_rule() {
    let shown = Violation::Extern {
        file: Path::new("crates/ironafs-xdr/src/lib.rs").into(),
        line: 2,
    }
    .to_string();
    assert!(shown.starts_with("crates/ironafs-xdr/src/lib.rs:2: says extern"));
    let shown = Violation::Build {
        name: "ironafs-xdr".into(),
        profile: "release",
        error: "error[E0463]".into(),
    }
    .to_string();
    assert!(shown.contains("release profile") && shown.contains("E0463"));
}

#[test]
fn check_command_overrides_inherited_settings_and_keeps_the_probe_flags() {
    let cargo = Cargo {
        manifest: None,
        config: &[],
    };
    let command = check_command(
        Path::new("/w"),
        &cargo,
        Path::new("/s"),
        Path::new("/build"),
        &["x86_64-unknown-linux-gnu".to_owned()],
        "ironafs-xdr",
        "release",
    )
    .unwrap();
    let text = |text: &std::ffi::OsStr| text.to_string_lossy().into_owned();
    let arguments: Vec<_> = command.get_args().map(text).collect();
    let variables: BTreeMap<_, _> = command
        .get_envs()
        .map(|(name, value)| (text(name), value.map(text)))
        .collect();
    for pair in [
        ["--package", "ironafs-xdr"],
        ["--message-format", "json-render-diagnostics"],
        ["--target-dir", "/build"],
        ["--target", "x86_64-unknown-linux-gnu"],
    ] {
        assert!(
            arguments.windows(2).any(|found| found == pair),
            "{pair:?}: {arguments:?}"
        );
    }
    for option in ["check", "--locked", "--lib", "--quiet", "--release"] {
        assert!(
            arguments.iter().any(|text| text == option),
            "{option}: {arguments:?}"
        );
    }
    // Written out here rather than read from the lists the code uses.
    for (name, value) in [
        ("RUSTFLAGS", None),
        ("CARGO_BUILD_RUSTFLAGS", None),
        ("RUSTC", None),
        ("CARGO_BUILD_RUSTC", None),
        ("CARGO_BUILD_RUSTC_WRAPPER", None),
        ("CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER", None),
        ("RUSTC_BOOTSTRAP", None),
        ("RUSTC_WRAPPER", Some("")),
        ("RUSTC_WORKSPACE_WRAPPER", Some("")),
        ("CARGO_BUILD_BUILD_DIR", Some("/build")),
        ("CARGO_TERM_QUIET", Some("false")),
        ("CARGO_TERM_VERBOSE", Some("false")),
        ("CARGO_TERM_PROGRESS_WHEN", Some("never")),
        ("CARGO_TERM_COLOR", Some("never")),
        ("CLICOLOR_FORCE", None),
    ] {
        assert_eq!(
            variables.get(name),
            Some(&value.map(str::to_owned)),
            "{name}"
        );
    }
    assert_eq!(
        variables.get("CARGO_ENCODED_RUSTFLAGS"),
        Some(&Some("--sysroot=/s\u{1f}-Funsafe_code".to_owned()))
    );
}

#[test]
fn compile_refuses_a_build_directory_with_a_template_brace() {
    let graph = workspace(vec![package("ironafs-xdr", true, &[])]);
    let cargo = Cargo {
        manifest: None,
        config: &[],
    };
    let plan = Plan {
        members: graph.members.iter().collect(),
        targets: vec!["x86_64-unknown-linux-gnu".to_owned()],
        profiles: vec!["dev"],
    };
    for dir in ["/w/{workspace-root}/build", "/w/a{b", "/w/a}b"] {
        let Err(error) = compile(&graph, &cargo, Path::new("/s"), &plan, Path::new(dir)) else {
            panic!("{dir}: built");
        };
        let Error::PathIo {
            operation,
            path,
            source,
        } = error
        else {
            panic!("{dir}: expected a path error, got {error:?}");
        };
        assert_eq!(operation, "use as Cargo's build directory");
        assert_eq!(path, Path::new(dir));
        assert_eq!(source.kind(), ErrorKind::InvalidInput);
    }
}

/// The library root of a pure crate that builds against core and alloc.
const CLEAN: &str = "#![no_std]\nextern crate alloc;\n\npub fn level() -> u8 { 1 }\n";

/// What a build of one pure crate found under a planted cargo
/// configuration.
struct Under {
    violations: Vec<Violation>,
    compiled: BTreeSet<Triple>,
    expected: BTreeSet<Triple>,
    /// Whether the build wrote anything where the configuration can point
    /// Cargo's build directory.
    redirected: bool,
}

/// Builds a workspace of one pure crate, whose library root is `source`,
/// for one target in the dev profile, under the workspace cargo
/// configuration `config`. The configuration is written after the
/// workspace is read, so only the build sees it; `{redirected}` in it
/// names a directory outside the build's own.
fn build_under(test: &str, source: &str, config: &str) -> Under {
    let dir = test_dir(test).unwrap();
    let toolchain = toolchain_sysroot(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let targets = ["x86_64-unknown-linux-gnu".to_owned()];
    let sysroot = dir.join("sysroot");
    core_sysroot(&toolchain, &targets, &sysroot).unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-xdr", &[]);
    fixture.file("ironafs-xdr", "src/lib.rs", Some(source));
    let workspace = fixture.load(&dir, "check-pure", "settings").unwrap();
    let redirected = dir.join("redirected");
    let shown = redirected.display().to_string();
    let config = config.replace("{redirected}", &shown);
    write_file(&workspace.root.join(".cargo/config.toml"), &config).unwrap();
    let manifest = workspace.root.join("Cargo.toml");
    let cargo = Cargo {
        manifest: Some(&manifest),
        config: &[],
    };
    let plan = Plan {
        members: pure_members(&workspace),
        targets: targets.to_vec(),
        profiles: vec!["dev"],
    };
    let expected = plan.expected();
    let built = build_violations(
        &workspace,
        &cargo,
        &sysroot,
        &plan,
        &expected,
        &dir.join("build"),
    )
    .unwrap();
    let wrote = redirected.exists();
    remove_dir(&dir).unwrap();
    Under {
        violations: built.violations,
        compiled: built.compiled,
        expected,
        redirected: wrote,
    }
}

#[test]
fn build_violations_ignore_a_configured_build_dir() {
    let found = build_under(
        "pure-configured-build-dir",
        CLEAN,
        "[build]\nbuild-dir = '{redirected}'\n",
    );
    assert_eq!(found.violations, []);
    assert_eq!(found.compiled, found.expected);
    assert!(
        !found.redirected,
        "the build wrote to the configured build directory"
    );
}

#[test]
fn build_violations_run_no_configured_compiler_wrapper() {
    let found = build_under(
        "pure-configured-wrappers",
        CLEAN,
        "[build]\nrustc-wrapper = 'ironafs-absent-wrapper'\n\
         rustc-workspace-wrapper = 'ironafs-absent-wrapper'\n",
    );
    assert_eq!(found.violations, []);
    assert_eq!(found.compiled, found.expected);
}

#[test]
fn build_violations_report_the_compiler_s_error_plainly_under_forced_colour() {
    let found = build_under(
        "pure-forced-colour",
        "#![no_std]\nextern crate alloc;\nextern crate std;\n",
        "[term]\ncolor = 'always'\n",
    );
    let [Violation::Build { name, error, .. }] = found.violations.as_slice() else {
        panic!("expected one failed build, got {:?}", found.violations);
    };
    assert_eq!(name, "ironafs-xdr");
    // The sysroot holds no `std`, and no colour code comes before the line.
    assert!(error.starts_with("error[E0463]"), "{error:?}");
}
