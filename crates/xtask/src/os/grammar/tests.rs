// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the closed grammar of a row's own files: each refusal on a
//! small source, and the crate's row files as they stand.

use std::path::Path;

use super::{
    ATTRIBUTE, BINDING_SHADOWS, CFG_ATTR, CFG_FORM, CLOSURE_FORM, CLOSURE_POSITION, CLOSURE_TYPED,
    DEFINED_TWICE, DERIVE, EXTERN_SUPER_TOP, EXTERN_VIS, GENERIC_FORM, GENERIC_SHADOWS,
    IMPL_HEADER, IMPORTED_AND_DEFINED, INLINE_MOD, INNER_ATTRIBUTE, INNER_ITEM, ITEM_FORM,
    LINK_FORM, MACRO, MATCH_GUARD, MATCH_SCRUTINEE, NameRef, P1_FORM, P1_NAMES, P1_SITE,
    PARAM_FORM, PATTERN_ALT, PATTERN_DEPTH, PATTERN_FORM, PATTERN_KIND, RAW, RESERVED, TRAIT_ITEM,
    TYPE_BLOCK, USE_FORM, USE_GLOB, USE_NESTED, USE_RENAME, USE_SCOPE, USE_SELF, USE_TWICE,
    USE_VIS, Want, check, facts,
};
use crate::rust_source::tokens_with_strings;

/// The rules `source`, a file of row module `linux_random`, breaks.
fn whats_with(source: &str, has_site: bool) -> Vec<&'static str> {
    let tokens = tokens_with_strings(source).unwrap();
    let read = facts(&tokens);
    let mut found: Vec<&'static str> = check(&tokens, &read, has_site, "linux_random", false)
        .problems
        .into_iter()
        .map(|problem| problem.what)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn whats(source: &str) -> Vec<&'static str> {
    whats_with(source, false)
}

fn refs(source: &str) -> Vec<NameRef> {
    let tokens = tokens_with_strings(source).unwrap();
    check(&tokens, &facts(&tokens), false, "linux_random", false).refs
}

/// Each `(source, rule)`: the source breaks exactly that rule.
#[track_caller]
fn each_breaks(cases: &[(&str, &'static str)]) {
    for (source, rule) in cases {
        assert_eq!(whats(source), [*rule], "{source}");
    }
}

#[test]
fn the_crate_s_row_files_pass_the_grammar() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-os");
    let sites = std::fs::read_to_string(crate_dir.join("sites.json")).unwrap();
    let inventory = crate::os::inventory::parse(&sites).unwrap();
    let modules = crate::os::row_modules(&inventory);
    let mut checked = 0;
    for entry in crate::os::rust_files(&crate_dir.join("src"), &|_| false).unwrap() {
        let path = entry.strip_prefix(&crate_dir).unwrap();
        if crate::os::row_file(path, &modules).is_none() {
            continue;
        }
        let text = std::fs::read_to_string(&entry).unwrap();
        let file = crate::os::CrateFile::read(path.to_path_buf(), &text).unwrap();
        assert_eq!(file.grammar.problems, [], "{}", path.display());
        checked += 1;
    }
    assert_eq!(checked, 33);
}

#[test]
fn imports_are_read_by_the_closed_grammar() {
    assert_eq!(
        whats(
            "mod abi;\nuse core::ffi::c_int;\nuse std::io;\nuse crate::random::{Piece, fill_with};\nuse super::udp6;\nuse abi::{EINTR, EPERM};\n"
        ),
        [] as [&str; 0]
    );
    each_breaks(&[
        ("use std::io::*;\n", USE_GLOB),
        ("use std::io as input;\n", USE_RENAME),
        ("use std::{io, fmt::{Debug, Display}};\n", USE_NESTED),
        ("use std::io::{self, Read};\n", USE_SELF),
        ("use other::thing;\n", USE_FORM),
        ("use ::std::io;\n", USE_FORM),
        ("use std::io::{Read};\n", USE_FORM),
        ("use std;\n", USE_FORM),
        ("use std::io;\nuse crate::io;\n", USE_TWICE),
        ("fn f() {\n    use std::io;\n}\n", USE_SCOPE),
        ("mod inner {}\n", INLINE_MOD),
    ]);
}

#[test]
fn cfg_pairs_are_four_items_of_a_listed_pair() {
    let pair = "#[cfg(not(miri))]\nmod foreign;\n#[cfg(miri)]\npub(super) mod stand_in;\n\n\
                #[cfg(not(miri))]\npub(super) use foreign::{last_error, sendmsg};\n\
                #[cfg(miri)]\npub(super) use stand_in::{last_error, sendmsg};\n";
    assert_eq!(whats(pair), [] as [&str; 0]);
    assert_eq!(whats_with(pair, true), [P1_SITE]);
    each_breaks(&[
        (
            "#[cfg(miri)]\nmod foreign;\n#[cfg(not(miri))]\nmod stand_in;\n#[cfg(miri)]\nuse \
             foreign::f;\n#[cfg(not(miri))]\nuse stand_in::f;\n",
            P1_FORM,
        ),
        (
            "#[cfg(not(miri))]\nmod foreign;\n#[cfg(miri)]\nmod stand_in;\n#[cfg(not(miri))]\nuse \
             foreign::f;\n#[cfg(miri)]\nuse stand_in::g;\n",
            P1_NAMES,
        ),
        ("#[cfg(miri)]\nuse std::io;\n", P1_FORM),
        ("#[cfg(test)]\npub(crate) mod tests;\n", P1_FORM),
    ]);
    assert_eq!(whats("#[cfg(test)]\nmod tests;\n"), [] as [&str; 0]);
}

#[test]
fn attributes_are_on_the_lists() {
    let lint = "struct S;\nimpl S {\n    #[cfg_attr(not(miri), expect(dead_code, reason = \
                \"x\"))]\n    fn f(&self) {}\n}\n";
    assert_eq!(whats(lint), [] as [&str; 0]);
    assert_eq!(whats_with(lint, true), [CFG_FORM]);
    assert_eq!(
        whats(
            "#[repr(C)]\n#[derive(Debug, Clone, Copy)]\n#[must_use]\nstruct S;\n#[inline]\nfn f() {}\n"
        ),
        [] as [&str; 0]
    );
    each_breaks(&[
        ("#[cfg(unix)]\nfn f() {}\n", CFG_FORM),
        ("#![cfg(unix)]\nfn f() {}\n", CFG_FORM),
        ("fn f() {\n    #[cfg(unix)]\n    let x = 1;\n}\n", CFG_FORM),
        (
            "struct S {\n    #[cfg_attr(not(miri), expect(dead_code, reason = \"x\"))]\n    field: u8,\n}\n",
            CFG_FORM,
        ),
        ("#[cfg_attr(unix, inline)]\nfn f() {}\n", CFG_ATTR),
        ("#[no_mangle]\nfn f() {}\n", ATTRIBUTE),
        ("#[derive(Debug, Ord)]\nstruct S;\n", DERIVE),
        ("#[link(name = \"c\")]\nfn f() {}\n", LINK_FORM),
        (
            "#[link(name = \"x\", kind = \"dylib\")]\nunsafe extern \"C\" {}\n",
            LINK_FORM,
        ),
        (
            "#[link(name = \"x\", modifiers = \"+verbatim\")]\nunsafe extern \"C\" {}\n",
            LINK_FORM,
        ),
    ]);
    for link in [
        "#[link(name = \"Dnsapi.dll\", kind = \"raw-dylib\")]",
        "#[link(kind = \"framework\", name = \"Security\")]",
        "#[link(name = \"c\")]",
    ] {
        assert_eq!(
            whats(&format!("{link}\nunsafe extern \"C\" {{}}\n")),
            [] as [&str; 0],
            "{link}"
        );
    }
}

#[test]
fn items_are_file_scope_and_readable() {
    each_breaks(&[
        ("fn f() {\n    fn g() {}\n}\n", INNER_ITEM),
        ("fn f() {\n    type T = u8;\n}\n", INNER_ITEM),
        ("fn f() {\n    const N: u8 = 1;\n}\n", INNER_ITEM),
        ("trait T {}\n", TRAIT_ITEM),
        ("extern crate alloc;\n", ITEM_FORM),
        ("fn f() {\n    r#g();\n}\n", RAW),
        ("thread_local! {\n    static X: u8 = 0;\n}\n", MACRO),
        ("fn f() {\n    let x = vec![1];\n}\n", MACRO),
        (
            "unsafe extern \"C\" {\n    pub(crate) fn g();\n}\n",
            EXTERN_VIS,
        ),
    ]);
    assert_eq!(
        whats(
            "unsafe extern \"C\" {\n    pub(in crate::linux_random) fn g(n: i64, ...) -> i64;\n    pub(super) fn h();\n    fn k();\n}\nconst _: () = assert!(true);\nfn f() -> usize {\n    let s = format!(\"x\");\n    core::mem::offset_of!(S, f)\n}\n"
        ),
        [] as [&str; 0]
    );
    assert_eq!(whats("fn f(n: u8, ...) {}\n"), [PARAM_FORM]);
    assert_eq!(whats("fn f((a, b): (u8, u8)) {}\n"), [PARAM_FORM]);
}

#[test]
fn names_are_neither_reserved_nor_shadowed() {
    each_breaks(&[
        ("type u8 = u64;\n", RESERVED),
        ("use crate::random::Option;\n", RESERVED),
        ("fn format() {}\n", RESERVED),
        ("const X: u8 = 1;\nfn f(X: u8) {}\n", BINDING_SHADOWS),
        ("fn g() {}\nfn f() {\n    let g = 1;\n}\n", BINDING_SHADOWS),
        (
            "use std::io;\nfn f() {\n    let mut io = 1;\n}\n",
            BINDING_SHADOWS,
        ),
        (
            "fn f() {\n    let _ = Some(1).map(|u8| u8);\n}\n",
            BINDING_SHADOWS,
        ),
        (
            "use core::sync::atomic::Ordering;\nfn f<Ordering>() {}\n",
            GENERIC_SHADOWS,
        ),
        ("struct S {}\nfn S() {}\n", DEFINED_TWICE),
        ("use std::io;\nfn io() {}\n", IMPORTED_AND_DEFINED),
    ]);
    // A local of a module's name: a module is in the type namespace.
    assert_eq!(
        whats("mod number;\nfn f() {\n    let number = 1;\n}\n"),
        [] as [&str; 0]
    );
}

#[test]
fn patterns_are_read_by_the_closed_grammar() {
    let accepted = "const FLAGS: u8 = 0;\nfn f(piece: Option<[u8; 3]>, code: Option<i32>) {\n    \
                    let Some([a, b, c]) = piece else {\n        return;\n    };\n    let (quads, \
                    _) = (1, 2);\n    let () = ();\n    for (word, quad) in pairs {}\n    match code \
                    {\n        Some(1 | 2) => {}\n        Some(-3) => {}\n        None => {}\n        \
                    _ => {}\n    }\n    if let Ok(count) = r {}\n    match c {\n        FLAGS => \
                    {}\n        Clock::Boot => {}\n        _ => {}\n    }\n}\n";
    assert_eq!(whats(accepted), [] as [&str; 0]);
    let wants: Vec<(String, Want)> = refs(accepted)
        .into_iter()
        .map(|found| (found.path, found.want))
        .collect();
    assert_eq!(
        wants,
        [
            ("Some".to_owned(), Want::Constructor),
            ("Some".to_owned(), Want::Constructor),
            ("Some".to_owned(), Want::Constructor),
            ("Ok".to_owned(), Want::Constructor),
            ("Clock::Boot".to_owned(), Want::Constant),
        ]
    );
    each_breaks(&[
        ("fn f() {\n    let S { a } = s;\n}\n", PATTERN_FORM),
        ("fn f() {\n    let ref a = s;\n}\n", PATTERN_FORM),
        ("fn f() {\n    let a @ _ = s;\n}\n", PATTERN_FORM),
        ("fn f() {\n    let [a, ..] = s;\n}\n", PATTERN_FORM),
        ("fn f() {\n    let &a = s;\n}\n", PATTERN_FORM),
        (
            "fn f() {\n    match s {\n        0..=1 => {}\n        _ => {}\n    }\n}\n",
            PATTERN_FORM,
        ),
        (
            "fn f() {\n    match s {\n        0 | 1 => {}\n        _ => {}\n    }\n}\n",
            PATTERN_ALT,
        ),
        (
            "fn f() {\n    match s {\n        | 0 => {}\n        _ => {}\n    }\n}\n",
            PATTERN_ALT,
        ),
        (
            "fn f() {\n    match s {\n        a if a > 0 => {}\n        _ => {}\n    }\n}\n",
            MATCH_GUARD,
        ),
        ("fn f() {\n    let Ok = 3;\n}\n", PATTERN_KIND),
        (
            "static S: u8 = 0;\nfn f() {\n    let S = 3;\n}\n",
            PATTERN_KIND,
        ),
        ("struct T(u8);\nfn f() {\n    let T = 3;\n}\n", PATTERN_KIND),
    ]);
    // A bare imported name is left to resolution.
    let imported = refs("use abi::EINTR;\nmod abi;\nfn f() {\n    let EINTR = 4;\n}\n");
    assert!(
        imported
            .iter()
            .any(|found| found.path == "EINTR" && found.want == Want::Imported),
        "{imported:?}"
    );
}

#[test]
fn closures_stand_only_as_call_arguments() {
    assert_eq!(
        whats(
            "fn f() {\n    let a = g(|| 1).map(|_| 2).map_err(|error| error);\n    let b = h(1, \
             |x, y,| x | y);\n    let c = A | B || C;\n}\n"
        ),
        [] as [&str; 0]
    );
    each_breaks(&[
        (
            "fn f() {\n    let a = [|x| x][0](1);\n}\n",
            CLOSURE_POSITION,
        ),
        ("fn f() {\n    let a = (|x| x, 1);\n}\n", CLOSURE_POSITION),
        ("fn f() {\n    let a = &|x| x;\n}\n", CLOSURE_POSITION),
        ("fn f() {\n    let a = { 0 } | 1;\n}\n", CLOSURE_POSITION),
        ("fn f() {\n    let a = g(move |x| x);\n}\n", CLOSURE_FORM),
        ("fn f() {\n    let a = g(async |x| x);\n}\n", CLOSURE_FORM),
        ("fn f() {\n    let a = g(|(x, y)| x);\n}\n", CLOSURE_FORM),
        ("fn f() {\n    let a = g(|x: u8| x);\n}\n", CLOSURE_TYPED),
    ]);
}

#[test]
fn an_item_qualifier_inside_a_body_is_refused() {
    each_breaks(&[
        ("fn f() {\n    async fn g() {}\n}\n", INNER_ITEM),
        ("fn f() {\n    unsafe async fn g() {}\n}\n", INNER_ITEM),
        (
            "fn f() {\n    const extern \"C\" fn g() {}\n}\n",
            INNER_ITEM,
        ),
        ("fn f() {\n    const unsafe fn g() {}\n}\n", INNER_ITEM),
        ("fn f() {\n    async unsafe fn g() {}\n}\n", INNER_ITEM),
        ("fn f() {\n    safe fn g() {}\n}\n", INNER_ITEM),
    ]);
    // Blocks are no items.
    assert_eq!(
        whats("fn f() {\n    const { 1 };\n    unsafe { g() };\n}\n"),
        [] as [&str; 0]
    );
}

#[test]
fn a_brace_in_a_type_position_is_refused() {
    each_breaks(&[
        ("struct S {\n    a: [u8; { 1 }],\n}\n", TYPE_BLOCK),
        ("fn f(a: [u8; { 1 }]) {}\n", TYPE_BLOCK),
        ("fn f() -> [u8; { 1 }] {\n    [0]\n}\n", TYPE_BLOCK),
        ("enum E {\n    A = { 1 },\n}\n", TYPE_BLOCK),
        ("const N: [u8; { 1 }] = [0];\n", TYPE_BLOCK),
        ("struct T;\nimpl Clone for [u8; { 1 }] {}\n", TYPE_BLOCK),
    ]);
    assert_eq!(
        whats("enum E {\n    A { x: u8 },\n    B(u8),\n}\nstruct S {\n    a: u8,\n}\n"),
        [] as [&str; 0]
    );
}

#[test]
fn a_match_scrutinee_is_closed() {
    each_breaks(&[
        (
            "fn f() {\n    match match x {\n        _ => 1,\n    } {\n        _ => {}\n    }\n}\n",
            MATCH_SCRUTINEE,
        ),
        (
            "fn f() {\n    match if a { 1 } else { 2 } {\n        _ => {}\n    }\n}\n",
            MATCH_SCRUTINEE,
        ),
    ]);
    assert_eq!(
        whats(
            "fn f() {\n    match error.raw_os_error() {\n        _ => {}\n    }\n    match call(piece) {\n        _ => {}\n    }\n}\n"
        ),
        [] as [&str; 0]
    );
}

#[test]
fn generic_parameters_carry_no_attribute_and_associated_types_are_checked() {
    each_breaks(&[
        ("fn f<#[doc = \"x\"] T>() {}\n", GENERIC_FORM),
        (
            "use core::sync::atomic::Ordering;\nstruct S;\nimpl S {\n    type A<Ordering> = u8;\n}\n",
            GENERIC_SHADOWS,
        ),
    ]);
}

#[test]
fn plain_imports_and_modules_are_visible_within_the_crate_only() {
    each_breaks(&[
        ("pub use std::io;\n", USE_VIS),
        ("pub(in crate::linux_random) use std::io;\n", USE_VIS),
        ("pub mod abi;\n", USE_VIS),
    ]);
    assert_eq!(
        whats("pub(crate) use std::io;\npub(super) mod abi;\nmod other;\n"),
        [] as [&str; 0]
    );
}

#[test]
fn an_impl_header_with_a_turbofish_is_refused() {
    assert_eq!(
        whats("struct T;\nimpl Drop::<u8> for T {}\n"),
        [IMPL_HEADER]
    );
}

#[test]
fn a_pattern_nested_too_deep_is_refused() {
    let deep = format!(
        "fn f() {{\n    let {}x{} = y;\n}}\n",
        "(".repeat(40),
        ",)".repeat(40)
    );
    assert_eq!(whats(&deep), [PATTERN_DEPTH]);
}

#[test]
fn an_extern_item_of_a_top_level_file_is_not_pub_super() {
    let source = "unsafe extern \"C\" {\n    pub(super) fn g();\n}\n";
    let tokens = tokens_with_strings(source).unwrap();
    let read = facts(&tokens);
    let top: Vec<&str> = check(&tokens, &read, false, "linux_random", true)
        .problems
        .into_iter()
        .map(|problem| problem.what)
        .collect();
    assert_eq!(top, [EXTERN_SUPER_TOP]);
    assert_eq!(whats(source), [] as [&str; 0]);
}

#[test]
fn inner_attributes_are_refused() {
    each_breaks(&[
        ("#![doc = \"x\"]\nfn f() {}\n", INNER_ATTRIBUTE),
        (
            "#![expect(dead_code, reason = \"x\")]\nfn f() {}\n",
            INNER_ATTRIBUTE,
        ),
    ]);
}

#[test]
fn a_type_name_bound_in_a_pattern_is_refused() {
    each_breaks(&[
        (
            "struct H {}\nfn f() {\n    let H = 1;\n}\n",
            BINDING_SHADOWS,
        ),
        ("enum E {}\nfn f() {\n    let E = 1;\n}\n", BINDING_SHADOWS),
        (
            "type A = u8;\nfn f() {\n    let A = 1;\n}\n",
            BINDING_SHADOWS,
        ),
    ]);
}

#[test]
fn the_reserved_names_match_the_resolver_s_lists() {
    let mut expected: Vec<&str> = crate::os::resolve::PRIMITIVES
        .iter()
        .copied()
        .chain(crate::os::resolve::PRELUDE.iter().map(|(name, _)| *name))
        .chain(["Self", "core", "std", "alloc", "crate"])
        // Each macro of the grammar's list, by its last segment
        // (`core::mem::offset_of` reserves `offset_of`).
        .chain(
            super::MACROS
                .iter()
                .filter_map(|path| path.rsplit("::").next()),
        )
        .collect();
    expected.sort_unstable();
    let mut reserved = super::RESERVED_NAMES.to_vec();
    reserved.sort_unstable();
    assert_eq!(reserved, expected);
    for integer in crate::os::binding::INTEGERS {
        assert!(
            crate::os::resolve::PRIMITIVES.contains(integer),
            "{integer}"
        );
    }
}

/// The rules `source` breaks, each with its line.
fn lined(source: &str) -> Vec<(usize, &'static str)> {
    let tokens = tokens_with_strings(source).unwrap();
    check(&tokens, &facts(&tokens), false, "linux_random", false)
        .problems
        .into_iter()
        .map(|problem| (problem.line, problem.what))
        .collect()
}

#[test]
fn a_match_scrutinee_is_never_empty_nor_holds_a_brace() {
    each_breaks(&[
        (
            "fn f() {\n    match {} {\n        _ => {}\n    }\n}\n",
            MATCH_SCRUTINEE,
        ),
        (
            "fn f() {\n    match x + {} {\n        _ => {}\n    }\n}\n",
            MATCH_SCRUTINEE,
        ),
        (
            "fn f() {\n    match - {\n        _ => {}\n    }\n}\n",
            MATCH_SCRUTINEE,
        ),
    ]);
    assert_eq!(
        whats(
            "fn f() {\n    match x.y()? {\n        _ => {}\n    }\n    match a[0] {\n        _ => {}\n    }\n}\n"
        ),
        [] as [&str; 0]
    );
}

#[test]
fn an_impl_header_is_read_whole_or_refused() {
    each_breaks(&[
        (
            "struct T;\nimpl Trait::<> for <T as Tr>::Assoc {}\n",
            IMPL_HEADER,
        ),
        (
            "struct T;\nimpl for<'a> Trait::<'a> for T {}\n",
            IMPL_HEADER,
        ),
    ]);
    assert_eq!(
        whats(
            "struct T;\nimpl Clone for T where for<'a> T: Copy {}\nimpl T where for<'a> T: Copy {}\n"
        ),
        [] as [&str; 0]
    );
}

#[test]
fn an_extern_item_s_diagnostic_carries_its_line() {
    assert_eq!(
        lined("unsafe extern \"C\" {\n    fn f();\n    fn u8();\n}\n"),
        [(3, RESERVED)]
    );
}

#[test]
fn items_report_the_line_where_reading_stops() {
    for (source, expected) in [("#[inline]\n", 1), ("#[inline]\n\nfn", 3)] {
        let tokens = tokens_with_strings(source).unwrap();
        assert_eq!(
            super::items(&tokens, 0, tokens.len()),
            super::Parsed {
                unreadable: vec![expected],
                ..super::Parsed::default()
            },
            "{source}"
        );
    }
}

#[test]
fn items_record_the_keyword_line_after_visibility() {
    let tokens = tokens_with_strings("pub\n\nfn f() {}").unwrap();
    assert_eq!(
        super::items(&tokens, 0, tokens.len()),
        super::Parsed {
            items: vec![super::Item {
                attrs: Vec::new(),
                vis: super::Vis::Pub,
                kind: super::Kind::Fn,
                name: Some("f".into()),
                start: 0,
                keyword: 1,
                end: 7,
                body: Some((5, 6)),
                generics: None,
                params: Some((3, 4)),
                initializer: None,
                line: 3,
            }],
            ..super::Parsed::default()
        }
    );
}

#[test]
fn walk_records_lines_for_shadowing_and_imported_patterns() {
    let source =
        "use abi::EINTR;\nmod abi;\nfn g() {}\nfn f() {\n    let g = 1;\n    let EINTR = 4;\n}\n";
    assert_eq!(lined(source), [(5, BINDING_SHADOWS)]);
    assert_eq!(
        refs(source),
        [NameRef {
            path: "EINTR".into(),
            line: 6,
            want: Want::Imported,
        }]
    );
}

#[test]
fn lint_only_reads_exactly_the_lint_attribute() {
    let read = |source: &str| {
        let tokens = tokens_with_strings(source).unwrap();
        let attr = super::attribute(&tokens, 0).unwrap();
        (
            super::text(tokens.get(attr.open + 1..attr.close).unwrap()),
            attr.close - attr.open - 1,
            super::lint_only(&tokens, attr),
        )
    };
    let exact = read("#[cfg_attr(not(miri), expect(dead_code, reason = \"x\"))]");
    assert_eq!(
        exact,
        (
            "cfg_attr(not(miri),expect(dead_code,reason=\"x\"))".to_owned(),
            16,
            true
        )
    );
    for near in [
        "#[cfg_attr((not(miri)), expect(dead_code, reason = \"x\"))]",
        "#[cfg_attr(not(miri), expect(dead_code, unused, reason = \"x\"))]",
        "#[cfg_attr(not(test), expect(dead_code, reason = \"x\"))]",
        "#[cfg_attr(not(miri), expect(dead_code, reason = x))]",
        "#[cfg_attr(not(miri), allow(dead_code, reason = \"x\"))]",
    ] {
        assert!(!read(near).2, "{near}");
    }
}

#[test]
fn a_const_item_s_generics_are_checked() {
    each_breaks(&[(
        "use core::sync::atomic::Ordering;\nconst N<Ordering>: u8 = 1;\n",
        GENERIC_SHADOWS,
    )]);
}

#[test]
fn contextual_keywords_start_items_only_before_an_item() {
    assert_eq!(
        whats(
            "fn f() {\n    let mut default = 1;\n    default = 2;\n    let auto = default;\n    \
             auto;\n    let safe = auto;\n    safe;\n}\n"
        ),
        [] as [&str; 0]
    );
    each_breaks(&[
        ("fn f() {\n    default fn g() {}\n}\n", INNER_ITEM),
        ("fn f() {\n    auto trait T {}\n}\n", INNER_ITEM),
        ("fn f() {\n    safe fn g() {}\n}\n", INNER_ITEM),
    ]);
}
