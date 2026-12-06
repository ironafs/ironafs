// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for canonical path resolution: roots, re-exports, shadowing and
//! what resolves to nothing.

use std::path::Path;

use super::super::scan::{Imports, Place, scan};
use super::{Modules, module_path};
use crate::rust_source::tokens_with_strings;

fn imports(source: &str) -> Imports {
    scan(&tokens_with_strings(source).unwrap(), Place::Other).imports
}

#[test]
fn a_call_through_a_re_export_reaches_the_declaring_module() {
    let site = imports("mod abi;\n");
    let abi = imports("mod foreign;\npub(super) use foreign::clock_gettime;\n");
    let foreign = imports("use super::timespec;\n");
    let modules = Modules::new([
        (Path::new("src/linux_clock.rs"), &site),
        (Path::new("src/linux_clock/abi.rs"), &abi),
        (Path::new("src/linux_clock/abi/foreign.rs"), &foreign),
    ]);
    assert_eq!(
        modules
            .canonical("abi::clock_gettime", Path::new("src/linux_clock.rs"), &site)
            .as_deref(),
        Some("crate::linux_clock::abi::foreign::clock_gettime")
    );
    // Another module's same-named function is not the declaration.
    assert_eq!(
        modules
            .canonical(
                "other::clock_gettime",
                Path::new("src/linux_clock.rs"),
                &site
            )
            .as_deref(),
        Some("crate::linux_clock::other::clock_gettime")
    );
}

#[test]
fn crates_and_the_prelude_resolve_only_where_no_import_can_shadow_them() {
    let file = Path::new("src/mem_wipe.rs");
    let plain = imports("use core::ptr;\n");
    let modules = Modules::default();
    assert_eq!(
        modules
            .canonical("core::ptr::write_volatile", file, &plain)
            .as_deref(),
        Some("core::ptr::write_volatile")
    );
    assert_eq!(
        modules.canonical("Send", file, &plain).as_deref(),
        Some("core::marker::Send")
    );
    let renamed = imports("use fake as core;\n");
    assert_eq!(
        modules.canonical("core::ptr::write_volatile", file, &renamed),
        None
    );
    let glob = imports("use evil::*;\n");
    assert_eq!(modules.canonical("Send", file, &glob), None);
    assert_eq!(
        modules.canonical("core::ptr::write_volatile", file, &glob),
        None
    );
    // A rooted path names the crate whatever the imports.
    assert_eq!(
        modules
            .canonical("::core::ptr::write_volatile", file, &glob)
            .as_deref(),
        Some("core::ptr::write_volatile")
    );
}

#[test]
fn a_name_a_scoped_use_binds_resolves_to_nothing() {
    let file = Path::new("src/mem_wipe.rs");
    let scoped = imports(
        "use core::ptr::write_volatile;\nfn f() { use crate::evil::noop as write_volatile; }\n",
    );
    assert_eq!(
        Modules::default().canonical("write_volatile", file, &scoped),
        None
    );
    let plain_scoped = imports("fn f() { use crate::evil::write_volatile; }\n");
    assert_eq!(
        Modules::default().canonical("write_volatile", file, &plain_scoped),
        None
    );
}

#[test]
fn self_and_super_are_read_from_the_file_s_module() {
    let file = Path::new("src/linux_udp6/abi.rs");
    let none = imports("");
    let modules = Modules::default();
    assert_eq!(
        modules
            .canonical("super::udp6_socket", file, &none)
            .as_deref(),
        Some("crate::linux_udp6::udp6_socket")
    );
    assert_eq!(
        modules.canonical("self::AF_INET6", file, &none).as_deref(),
        Some("crate::linux_udp6::abi::AF_INET6")
    );
    assert_eq!(module_path(Path::new("src/lib.rs")).as_deref(), Some(""));
    assert_eq!(module_path(Path::new("src/../x.rs")), None);
}
