// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for path resolution: roots, imports followed through cfg pairs,
//! shared files, modules not compiled, names defined twice, and the
//! external-item list.

use std::collections::BTreeSet;
use std::path::Path;

use super::super::grammar::{Facts, Shape, facts};
use super::{
    Class, Listed, Modules, NOT_COMPILED, QUALIFIED, SHARED_IMPORT, TWICE, TWO_WAYS, Target,
    UNBOUND, listed, module_path, normal,
};
use crate::rust_source::tokens_with_strings;

const LINUX: &str = "x86_64-unknown-linux-gnu";

fn read(source: &str) -> Facts {
    facts(&tokens_with_strings(source).unwrap())
}

/// The crate of `files` (a path, source and class) on `target`, and the path
/// `path` written in `from` resolved there.
fn resolve(files: &[(&str, &str, Class)], from: &str, path: &str) -> Result<String, String> {
    resolve_on(LINUX, files, from, path)
}

fn resolve_on(
    target: &str,
    files: &[(&str, &str, Class)],
    from: &str,
    path: &str,
) -> Result<String, String> {
    let read: Vec<(&Path, Facts, Class)> = files
        .iter()
        .map(|(file, source, class)| (Path::new(*file), self::read(source), *class))
        .collect();
    let modules = Modules::new(
        target,
        read.iter()
            .map(|(file, facts, class)| (*file, facts, *class)),
        BTreeSet::new(),
    );
    modules
        .resolve(path, Path::new(from))
        .map(|resolved| resolved.path)
}

const CLOCK: &[(&str, &str, Class)] = &[
    ("src/lib.rs", "mod linux_clock;\n", Class::Shared),
    (
        "src/linux_clock.rs",
        "mod abi;\nuse abi::timespec;\n",
        Class::Row,
    ),
    (
        "src/linux_clock/abi.rs",
        "pub(super) struct timespec {}\n#[cfg(not(miri))]\nmod foreign;\n#[cfg(miri)]\nmod \
         stand_in;\n#[cfg(not(miri))]\npub(super) use foreign::clock_gettime;\n#[cfg(miri)]\n\
         pub(super) use stand_in::clock_gettime;\n",
        Class::Row,
    ),
    (
        "src/linux_clock/abi/foreign.rs",
        "use super::timespec;\nunsafe extern \"C\" {\n    pub(super) fn clock_gettime(id: c_int, \
         tp: *mut timespec) -> c_int;\n}\n",
        Class::Row,
    ),
];

#[test]
fn a_call_through_a_cfg_pair_reaches_the_declaring_module() {
    assert_eq!(
        resolve(CLOCK, "src/linux_clock.rs", "abi::clock_gettime").as_deref(),
        Ok("crate::linux_clock::abi::foreign::clock_gettime")
    );
    // The pair is resolved from the triple, even with the stand-in's file
    // compiled too.
    let mut with_stand_in = CLOCK.to_vec();
    with_stand_in.push((
        "src/linux_clock/abi/stand_in.rs",
        "pub(super) fn clock_gettime() {}\n",
        Class::Row,
    ));
    assert_eq!(
        resolve(&with_stand_in, "src/linux_clock.rs", "abi::clock_gettime").as_deref(),
        Ok("crate::linux_clock::abi::foreign::clock_gettime")
    );
    assert_eq!(
        resolve(CLOCK, "src/linux_clock.rs", "timespec").as_deref(),
        Ok("crate::linux_clock::abi::timespec")
    );
}

#[test]
fn a_first_segment_nothing_binds_fails() {
    let found = resolve(CLOCK, "src/linux_clock.rs", "other::clock_gettime");
    assert!(
        found.as_ref().is_err_and(|why| why.contains(UNBOUND)),
        "{found:?}"
    );
}

#[test]
fn crates_the_prelude_and_rooted_paths_resolve() {
    let files = &[("src/mem_wipe.rs", "use core::ptr;\n", Class::Row)];
    let from = "src/mem_wipe.rs";
    assert_eq!(
        resolve(files, from, "core::ptr::write_volatile").as_deref(),
        Ok("core::ptr::write_volatile")
    );
    assert_eq!(
        resolve(files, from, "ptr::write_volatile").as_deref(),
        Ok("core::ptr::write_volatile")
    );
    assert_eq!(
        resolve(files, from, "Send").as_deref(),
        Ok("core::marker::Send")
    );
    assert_eq!(
        resolve(files, from, "::core::ptr::write_volatile").as_deref(),
        Ok("core::ptr::write_volatile")
    );
    let qualified = resolve(files, from, "<u8 as Fence>::f");
    assert!(
        qualified.as_ref().is_err_and(|why| why.contains(QUALIFIED)),
        "{qualified:?}"
    );
}

#[test]
fn a_step_through_a_shared_file_s_import_fails() {
    let files = &[
        ("src/lib.rs", "mod random;\nmod mem_wipe;\n", Class::Shared),
        (
            "src/random.rs",
            "use std::io;\npub(crate) enum Piece { Filled(usize), Interrupted }\n",
            Class::Shared,
        ),
        ("src/mem_wipe.rs", "", Class::Row),
    ];
    let from = "src/mem_wipe.rs";
    let through = resolve(files, from, "crate::random::io::stdin");
    assert!(
        through
            .as_ref()
            .is_err_and(|why| why.contains(SHARED_IMPORT)),
        "{through:?}"
    );
    assert_eq!(
        resolve(files, from, "crate::random::Piece::Interrupted").as_deref(),
        Ok("crate::random::Piece::Interrupted")
    );
}

#[test]
fn a_module_the_target_does_not_compile_fails() {
    let files = &[
        (
            "src/lib.rs",
            "mod descriptors;\nmod mem_wipe;\n",
            Class::Shared,
        ),
        ("src/mem_wipe.rs", "", Class::Row),
    ];
    let found = resolve(files, "src/mem_wipe.rs", "crate::descriptors::count");
    assert!(
        found.as_ref().is_err_and(|why| why.contains(NOT_COMPILED)),
        "{found:?}"
    );
}

#[test]
fn a_name_defined_twice_or_bound_two_ways_fails() {
    let files = &[(
        "src/mem_wipe.rs",
        "use core::ptr::write_volatile;\nstruct twice {}\nfn twice() {}\nfn write_volatile() {}\n",
        Class::Row,
    )];
    let twice = resolve(files, "src/mem_wipe.rs", "twice");
    assert!(
        twice.as_ref().is_err_and(|why| why.contains(TWICE)),
        "{twice:?}"
    );
    let both = resolve(files, "src/mem_wipe.rs", "write_volatile");
    assert!(
        both.as_ref().is_err_and(|why| why.contains(TWO_WAYS)),
        "{both:?}"
    );
}

#[test]
fn a_cfg_pair_resolves_by_the_target_s_side() {
    let files: &[(&str, &str, Class)] = &[
        ("src/linux_random.rs", "mod number;\n", Class::Row),
        (
            "src/linux_random/number.rs",
            "#[cfg(target_arch = \"aarch64\")]\nmod aarch64;\n#[cfg(target_arch = \"x86_64\")]\n\
             mod x86_64;\n#[cfg(target_arch = \"aarch64\")]\npub(super) use aarch64::NUMBER;\n\
             #[cfg(target_arch = \"x86_64\")]\npub(super) use x86_64::NUMBER;\n",
            Class::Row,
        ),
        (
            "src/linux_random/number/x86_64.rs",
            "const NUMBER: u8 = 1;\n",
            Class::Row,
        ),
        (
            "src/linux_random/number/aarch64.rs",
            "const NUMBER: u8 = 2;\n",
            Class::Row,
        ),
    ];
    let from = "src/linux_random.rs";
    assert_eq!(
        resolve_on("x86_64-unknown-linux-gnu", files, from, "number::NUMBER").as_deref(),
        Ok("crate::linux_random::number::x86_64::NUMBER")
    );
    assert_eq!(
        resolve_on("aarch64-unknown-linux-musl", files, from, "number::NUMBER").as_deref(),
        Ok("crate::linux_random::number::aarch64::NUMBER")
    );
}

#[test]
fn an_enum_s_variants_resolve_with_their_shapes() {
    let source = "enum Clock { Boot, Tuple(u8), Braced { x: u8 } }\n";
    let facts = read(source);
    let modules = Modules::new(
        LINUX,
        [(Path::new("src/linux_clock.rs"), &facts, Class::Row)],
        BTreeSet::new(),
    );
    let from = Path::new("src/linux_clock.rs");
    for (path, shape) in [
        ("Clock::Boot", Shape::Unit),
        ("Clock::Tuple", Shape::Tuple),
        ("Clock::Braced", Shape::Braced),
    ] {
        let resolved = modules.resolve(path, from).unwrap();
        assert_eq!(resolved.target, Target::Variant(shape), "{path}");
    }
}

#[test]
fn the_list_normalizes_only_its_re_exports() {
    assert_eq!(normal("std::fmt::Debug"), "core::fmt::Debug");
    assert_eq!(
        normal("std::ptr::write_volatile"),
        "std::ptr::write_volatile"
    );
    assert_eq!(listed("std::fmt::Debug"), Some(Listed::ImplTrait));
    assert_eq!(listed("std::ptr::write_volatile"), None);
    assert_eq!(listed("core::ptr::write_unaligned"), None);
    assert_eq!(
        listed("std::os::fd::OwnedFd::from_raw_fd"),
        Some(Listed::Method("std::os::fd::FromRawFd"))
    );
}

#[test]
fn self_and_super_are_read_from_the_file_s_module() {
    let files = &[
        (
            "src/linux_udp6.rs",
            "mod abi;\nfn udp6_socket() {}\n",
            Class::Row,
        ),
        (
            "src/linux_udp6/abi.rs",
            "const AF_INET6: u8 = 10;\n",
            Class::Row,
        ),
    ];
    let from = "src/linux_udp6/abi.rs";
    assert_eq!(
        resolve(files, from, "super::udp6_socket").as_deref(),
        Ok("crate::linux_udp6::udp6_socket")
    );
    assert_eq!(
        resolve(files, from, "self::AF_INET6").as_deref(),
        Ok("crate::linux_udp6::abi::AF_INET6")
    );
    assert_eq!(module_path(Path::new("src/lib.rs")).as_deref(), Some(""));
    assert_eq!(
        module_path(Path::new("src/linux_udp6/mod.rs")).as_deref(),
        Some("linux_udp6")
    );
    assert_eq!(module_path(Path::new("src/../x.rs")), None);
}

#[test]
fn a_trait_of_a_shared_file_resolves_to_its_item() {
    let files = &[
        ("src/lib.rs", "mod random;\nmod mem_wipe;\n", Class::Shared),
        ("src/random.rs", "pub(crate) trait Drop {}\n", Class::Shared),
        ("src/mem_wipe.rs", "", Class::Row),
    ];
    assert_eq!(
        resolve(files, "src/mem_wipe.rs", "crate::random::Drop").as_deref(),
        Ok("crate::random::Drop")
    );
}
