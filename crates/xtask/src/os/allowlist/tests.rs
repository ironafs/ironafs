// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the target-allowlist evaluator.

use super::{CRATE_ROOT_GUARD_SPAN, Cfg, accepts, allowlist_range, guard, parse_cfg};
use crate::rust_source::tokens_with_strings;

fn cfg(lines: &str) -> Cfg {
    parse_cfg(lines)
}

const LINUX_GNU: &str = "panic=\"unwind\"\ntarget_abi=\"\"\ntarget_arch=\"x86_64\"\n\
                         target_endian=\"little\"\ntarget_env=\"gnu\"\ntarget_os=\"linux\"\n\
                         target_pointer_width=\"64\"\ntarget_vendor=\"unknown\"\nunix\n";

const ROOT: &str = "#[cfg(not(all(target_pointer_width = \"64\", any(all(target_os = \"linux\", \
                    target_vendor = \"unknown\", any(target_env = \"gnu\", target_env = \"musl\")), \
                    all(target_os = \"macos\")))))]\ncompile_error!(\"no\");\n";

#[test]
fn guard_reads_the_allowlist_and_accepts_only_matching_cfg_sets() {
    let expression = guard(&tokens_with_strings(ROOT).unwrap()).unwrap();
    assert!(accepts(&expression, &cfg(LINUX_GNU)));
    assert!(!accepts(
        &expression,
        &cfg(&LINUX_GNU.replace("target_pointer_width=\"64\"", "target_pointer_width=\"32\""))
    ));
    assert!(!accepts(
        &expression,
        &cfg(&LINUX_GNU.replace("target_vendor=\"unknown\"", "target_vendor=\"unikraft\""))
    ));
    assert!(accepts(
        &expression,
        &cfg(&LINUX_GNU.replace("target_os=\"linux\"", "target_os=\"macos\""))
    ));
}

#[test]
fn guard_range_covers_the_crate_root_attribute() {
    let tokens = tokens_with_strings(include_str!("../../../../ironafs-os/src/lib.rs")).unwrap();
    assert_eq!(allowlist_range(&tokens), Some(CRATE_ROOT_GUARD_SPAN));
}

#[test]
fn guard_refuses_a_root_with_no_allowlist_or_an_unknown_predicate() {
    for (source, expected) in [
        ("fn main() {}", "the crate root has no compile_error!"),
        (
            "compile_error!(\"no\");",
            "no attribute stands directly before compile_error!",
        ),
        (
            "#[cfg(any())] compile_error!(\"no\");",
            "the attribute is not #[cfg(not(...))]",
        ),
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert_eq!(guard(&tokens).unwrap_err(), expected);
        assert_eq!(allowlist_range(&tokens), None);
    }
    let odd = ROOT.replace("any(target_env", "one_of(target_env");
    let tokens = tokens_with_strings(&odd).unwrap();
    assert_eq!(
        guard(&tokens).unwrap_err(),
        "line 1: `one_of(...)` is not all, any or not"
    );
    assert_eq!(allowlist_range(&tokens), Some(0..47));
}

#[test]
fn guard_reports_the_nested_predicate_line() {
    for (source, error) in [
        (
            "#[cfg(not(all(\n\n    one_of(unix)\n)))]\ncompile_error!(\"no\");\n",
            "line 3: `one_of(...)` is not all, any or not",
        ),
        (
            "#[cfg(not(all(\n    unix,\n\n    target_os =\n)))]\ncompile_error!(\"no\");\n",
            "line 4: `target_os =` without a string",
        ),
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert_eq!(guard(&tokens).unwrap_err(), error);
    }
}

#[test]
fn parse_cfg_reads_names_and_key_value_pairs() {
    let found = cfg("unix\ntarget_os=\"linux\"\ntarget_feature=\"sse\"\ntarget_feature=\"sse2\"\n");
    assert!(found.contains(&("unix".to_owned(), None)));
    assert!(found.contains(&("target_feature".to_owned(), Some("sse2".to_owned()))));
    assert_eq!(found.len(), 4);
}

#[test]
fn guard_refuses_a_guard_another_attribute_could_switch_off() {
    for source in [
        format!("#[cfg(any())]\n{ROOT}"),
        format!("mod inner {{\n{ROOT}}}\n"),
        format!("fn f() {{}}\nconst A: u8 = 1 + {ROOT}"),
    ] {
        assert!(
            guard(&tokens_with_strings(&source).unwrap()).is_err(),
            "{source}"
        );
    }
    let with_inner = format!("#![no_std]\n//! Docs.\n{ROOT}");
    assert!(guard(&tokens_with_strings(&with_inner).unwrap()).is_ok());
}

#[test]
fn guard_refuses_a_crate_attribute_that_can_remove_the_crate() {
    for attribute in [
        "#![cfg(target_os = \"linux\")]",
        "#![cfg_attr(target_arch = \"x86_64\", cfg(any()))]",
        "#![r#cfg_attr(not(unix), cfg(any()))]",
        "#! [cfg(any())]",
    ] {
        let source = format!("{attribute}\n{ROOT}");
        assert!(
            guard(&tokens_with_strings(&source).unwrap()).is_err(),
            "{source}"
        );
    }
    for harmless in ["#![no_std]", "#![doc = \"cfg\"]", "#![warn(missing_docs)]"] {
        let source = format!("{harmless}\n{ROOT}");
        assert!(
            guard(&tokens_with_strings(&source).unwrap()).is_ok(),
            "{source}"
        );
    }
}

#[test]
fn guard_locators_use_the_shared_backward_matcher() {
    let read = |source: &str| tokens_with_strings(source).unwrap();
    let plain = read("#[cfg(not(any(target_os = \"linux\", x)))] compile_error!(\"x\");");
    assert_eq!(super::guard_attribute(&plain), Ok(0..17));
    assert_eq!(allowlist_range(&plain), Some(0..17));
    assert_eq!(super::top_level_alone(&plain, 0), Ok(()));
    // The `[` of `[x]` inside an earlier attribute is not taken for the
    // guard's own `[`, and that earlier attribute is seen.
    let nested = read("#[doc = stringify!([x])] #[cfg(not(x))] compile_error!(\"x\");");
    assert_eq!(super::guard_attribute(&nested), Ok(12..22));
    assert_eq!(allowlist_range(&nested), Some(12..22));
    assert_eq!(
        super::top_level_alone(&nested, 12),
        Err(
            "another attribute stands on the compile_error! guard's item, and could remove it"
                .to_owned()
        )
    );
    let inner = read("#![a([b])] #[cfg(not(x))] compile_error!(\"x\");");
    assert_eq!(super::guard_attribute(&inner), Ok(10..20));
    assert_eq!(super::top_level_alone(&inner, 10), Ok(()));
    let stray = read("x ] compile_error!(\"x\");");
    assert_eq!(
        super::guard_attribute(&stray),
        Err("no attribute stands directly before compile_error!")
    );
    assert_eq!(allowlist_range(&stray), None);
    // A bracketed group inside the guard itself does not end it early.
    let nested_guard = read("#[cfg(not(a([b])))] compile_error!(\"x\");");
    assert_eq!(super::guard_attribute(&nested_guard), Ok(0..15));
    assert_eq!(allowlist_range(&nested_guard), Some(0..15));
    // A guard whose parentheses do not close inside its brackets is no
    // attribute: the brackets alone balancing is not enough.
    let crossed = read("#[cfg(not(x)] compile_error!(\"x\");");
    assert_eq!(
        super::guard_attribute(&crossed),
        Err("no attribute stands directly before compile_error!")
    );
    assert_eq!(allowlist_range(&crossed), None);
    // A parenthesis before compile_error! is no attribute.
    let parenthesis = read("#(x) compile_error!(\"x\");");
    assert_eq!(
        super::guard_attribute(&parenthesis),
        Err("no attribute stands directly before compile_error!")
    );
}
