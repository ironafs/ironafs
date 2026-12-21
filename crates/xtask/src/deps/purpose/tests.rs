// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for recognising code and data loading in Rust source.

use super::walk::{Site, source_violations};
use crate::rust_source::tokens_with_strings;

#[test]
fn doc_rule_checks_literal_forms_at_every_attribute_depth() {
    for value in [
        r#"concat!("a", "b")"#,
        "stringify!(a)",
        r#"include_str!("a")"#,
        r#""a\x62""#,
    ] {
        for attr in [
            format!("doc = {value}"),
            format!("cfg_attr(all(), doc = {value})"),
            format!("cfg_attr(all(), cfg_attr(all(), doc = {value}))"),
        ] {
            let text = format!("#[{attr}] fn f() {{}}");
            let tokens = tokens_with_strings(&text).unwrap();
            assert_eq!(
                super::walk::doc_violations(&super::walk::Source { text, tokens }, &[]),
                [Site {
                    line: 1,
                    rule: "X1"
                }],
                "c23: {attr}"
            );
        }
    }
}

#[test]
fn doc_rule_checks_code_forms_in_prose_and_fenced_examples() {
    for form in [
        "include!(\"a.rs\");",
        "include_str!(\"a\");",
        "include_bytes!(\"a\");",
        "#[path = \"a.rs\"]",
        "mod fixture_algorithm;",
    ] {
        for text in [
            format!("/// {form}"),
            format!("/// > - ```rust\n/// >   {form}\n/// >   ```"),
            format!("/// # {form}"),
        ] {
            let tokens = tokens_with_strings(&text).unwrap();
            assert!(
                super::walk::doc_violations(&super::walk::Source { text, tokens }, &[])
                    .iter()
                    .any(|issue| issue.rule == "X3"),
                "c44: {form}"
            );
        }
    }
    for blank in ["#\t", "#\r", "#\u{a0}"] {
        let text = format!(
            "/// #[\n/// {blank}\n/// path = \"a.rs\"\n/// ]\n/// mod\n/// {blank}\n/// fixture_algorithm;"
        );
        let tokens = tokens_with_strings(&text).unwrap();
        assert_eq!(
            super::walk::doc_violations(&super::walk::Source { text, tokens }, &[])
                .iter()
                .filter(|issue| issue.rule == "X3")
                .count(),
            2,
            "c44: {blank:?}"
        );
    }
}

#[test]
fn doc_rule_checks_loading_after_comment_markers_in_strings_or_prose() {
    let cases = [
        (
            "quoted line-comment marker before a file macro",
            "/// ```rust\n/// let s = \"//\"; include!(\"a.rs\");\n/// ```\nfn f() {}",
            2,
        ),
        (
            "quoted line-comment marker before a path attribute",
            "/// ```rust\n/// let s = \"//\"; #[path = \"a.rs\"] mod m {}\n/// ```\nfn f() {}",
            2,
        ),
        (
            "quoted line-comment marker before an out-of-line module",
            "/// ```rust\n/// let s = \"//\"; mod m;\n/// ```\nfn f() {}",
            2,
        ),
        (
            "quoted block-comment marker on a preceding line",
            "/// ```rust\n/// let s = \"/*\";\n/// mod m;\n/// ```\nfn f() {}",
            3,
        ),
        (
            "unmatched block-comment marker in earlier prose",
            "/// /*\nfn earlier() {}\n/// ```rust\n/// mod m;\n/// ```\nfn f() {}",
            4,
        ),
        (
            "unterminated string before an out-of-line module",
            "/// say \"oops // mod m;\nfn f() {}",
            1,
        ),
        (
            "unmatched block-comment marker before an out-of-line module",
            "/// /* mod m;\nfn f() {}",
            1,
        ),
        (
            "out-of-line module inside a block comment spanning doc lines",
            "/// /* mod m;\n/// comment continues here */\nfn f() {}",
            1,
        ),
        (
            "path after a block comment spanning doc lines",
            "/// #[/*\n/// */ path = \"fixture.rs\"]\nfn f() {}",
            2,
        ),
        (
            "conditional path after a block comment spanning doc lines",
            "/// #[cfg_attr(all(), /*\n/// */ path = \"fixture.rs\")]\nfn f() {}",
            2,
        ),
        (
            "module name after a block comment spanning doc lines",
            "/// mod /*\n/// */ fixture;\nfn f() {}",
            2,
        ),
        (
            "module semicolon after a block comment spanning doc lines",
            "/// mod fixture /*\n/// */;\nfn f() {}",
            2,
        ),
        (
            "path after a comment on a string continuation line",
            "/// let _ = \"\n/// \"; #[/* */ path = \"fixture.rs\"]\nfn f() {}",
            2,
        ),
        (
            "module name after a comment on a string continuation line",
            "/// let _ = \"\n/// \"; mod /* */ fixture;\nfn f() {}",
            2,
        ),
    ];
    let mismatches: Vec<_> = cases
        .into_iter()
        .filter_map(|(name, text, line)| {
            let tokens = tokens_with_strings(text).unwrap();
            let sites = super::walk::doc_violations(
                &super::walk::Source {
                    text: text.to_owned(),
                    tokens,
                },
                &[],
            );
            (sites != [Site { line, rule: "X3" }]).then_some((name, sites))
        })
        .collect();
    assert!(mismatches.is_empty(), "wrong X3 findings: {mismatches:?}");
}

#[test]
fn doc_rule_checks_text_inside_complete_rust_comments() {
    let text = "/// // include!(\"a.rs\");\n/// mod /* outer /* inner */ */ m;\nfn f() {}";
    let tokens = tokens_with_strings(text).unwrap();
    assert_eq!(
        super::walk::doc_violations(
            &super::walk::Source {
                text: text.to_owned(),
                tokens,
            },
            &[],
        ),
        [
            Site {
                line: 1,
                rule: "X3"
            },
            Site {
                line: 2,
                rule: "X3"
            }
        ],
        "commented-out loading and a module split by nested comments"
    );
}

#[test]
fn doc_rule_keeps_reading_through_comment_delimiters() {
    let cases = [
        (
            "line comment after unmatched prose opener",
            "/// /*\nfn earlier() {}\n/// #[ // x\n/// path = \"fixture.rs\"]\nfn f() {}",
            4,
        ),
        (
            "line comment after a block opener in a multiline string",
            "/// let _ = \"/*\n/// \";\n/// #[ // x\n/// path = \"fixture.rs\"]\nfn f() {}",
            4,
        ),
        (
            "optional doc attribute with a block closer",
            r##"#[doc = "#[/* y"]
#[cfg_attr(any(), doc = "*/ x")]
#[doc = r#"*/ path = "fixture.rs"]"#]
fn f() {}"##,
            3,
        ),
        (
            "line marker before a block closer",
            "/// #[/*\n/// // */ path = \"fixture.rs\"]\nfn f() {}",
            2,
        ),
        (
            "line marker before a block closer after optional doc text",
            r##"#[doc = "#[/*"]
#[cfg_attr(any(), doc = "*/ x")]
#[doc = r#"// */ path = "fixture.rs"]"#]
fn f() {}"##,
            3,
        ),
        (
            "quoted line marker before a line comment",
            "/// let _ = \"//\"; #[ // x\n/// path = \"fixture.rs\"]\nfn f() {}",
            2,
        ),
        (
            "quoted line marker before a line comment on a block continuation",
            "/// /* y\n/// */ let _ = \"//\"; #[ // x\n/// path = \"fixture.rs\"]\nfn f() {}",
            3,
        ),
        (
            "file macro after a multiline string closes at a line marker",
            "/// let _ = \"\n/// // \"; include!(\"fixture.rs\");\nfn f() {}",
            2,
        ),
        (
            "path after a multiline string closes at a line marker",
            "/// let _ = \"\n/// // \"; #[path = \"fixture.rs\"] mod fixture {}\nfn f() {}",
            2,
        ),
    ];
    let actual: Vec<_> = cases
        .iter()
        .map(|&(name, text, _)| {
            let tokens = tokens_with_strings(text).unwrap();
            let sites = super::walk::doc_violations(
                &super::walk::Source {
                    text: text.to_owned(),
                    tokens,
                },
                &[],
            );
            (name, sites)
        })
        .collect();
    let expected: Vec<_> = cases
        .iter()
        .map(|&(name, _, line)| (name, vec![Site { line, rule: "X3" }]))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn doc_rules_treat_rust_directional_marks_as_whitespace() {
    let mut mismatches = Vec::new();
    for mark in ['\u{200e}', '\u{200f}'] {
        let path = r#"path = "fixture.rs"]"#;
        let cases = [
            (
                "file macro",
                format!("/// include{mark}!(\"fixture.rs\");"),
                1,
                "X3",
            ),
            ("path token", format!("/// #[{mark}{path}"), 1, "X3"),
            ("module token", format!("/// mod{mark} fixture;"), 1, "X3"),
            (
                "line comment",
                format!("/// #[{mark}// note\n/// {path}"),
                2,
                "X3",
            ),
            (
                "block comment",
                format!("/// #[{mark}/* note */ {path}"),
                1,
                "X3",
            ),
            (
                "hidden blank line",
                format!("/// mod\n/// {mark}> #{mark}\n/// fixture;"),
                3,
                "X3",
            ),
            (
                "doc attribute",
                format!("#[{mark}doc = \"mod fixture;\"]"),
                1,
                "X3",
            ),
            (
                "conditional doc attribute",
                format!("#[{mark}cfg_attr(all(), doc = \"mod fixture;\")]"),
                1,
                "X3",
            ),
            (
                "doc inside a conditional attribute",
                format!("#[cfg_attr(all(), {mark}doc = \"mod fixture;\")]"),
                1,
                "X3",
            ),
            (
                "space after the attribute hash",
                format!("#{mark}[doc = \"mod fixture;\"]"),
                1,
                "X3",
            ),
            (
                "nonliteral doc attribute",
                format!("#[{mark}doc = stringify!(fixture)]"),
                1,
                "X1",
            ),
            (
                "purpose word boundary",
                format!("/// fixture_purpose_one{mark}text"),
                1,
                "X2",
            ),
        ];
        for (name, text, line, rule) in cases {
            let source = super::walk::Source {
                tokens: tokens_with_strings(&text).unwrap(),
                text,
            };
            let sites = super::walk::doc_violations(&source, &["fixture_purpose_one"]);
            if sites != [Site { line, rule }] {
                mismatches.push((mark, name, sites));
            }
        }
    }
    assert!(mismatches.is_empty(), "wrong doc findings: {mismatches:?}");
}

#[test]
fn doc_rules_keep_nonpattern_whitespace_as_a_text_boundary() {
    for (text, rule) in [
        ("/// include\u{a0}!(\"fixture.rs\");", "X3"),
        ("/// #[\u{a0}/* note */ path = \"fixture.rs\"]", "X3"),
        ("/// fixture_purpose_one\u{a0}text", "X2"),
    ] {
        let source = super::walk::Source {
            tokens: tokens_with_strings(text).unwrap(),
            text: text.to_owned(),
        };
        assert_eq!(
            super::walk::doc_violations(&source, &["fixture_purpose_one"]),
            [Site { line: 1, rule }]
        );
    }
}

#[test]
fn algorithm_descendants_reject_foreign_impls_nested_items_traits_and_macros() {
    for (source, rule) in [
        ("impl crate::EntropySource for [u8; 32] {}", "G8"),
        ("struct S; fn f() { impl S {} }", "G4"),
        ("trait Fixture {}", "G9"),
        ("macro_rules! fixture { () => {} }", "G6"),
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert!(
            super::guarded::violations(&tokens, None)
                .iter()
                .any(|(_, found)| *found == rule),
            "c73: {source}"
        );
    }
}

#[test]
fn guarded_impls_require_an_unconditional_local_type() {
    let cases = [
        ("#[cfg(any())]", "struct u8;", "u8"),
        ("#[cfg(test)]", "struct u8;", "u8"),
        ("#[cfg_attr(all(), cfg(any()))]", "struct u8;", "u8"),
        (
            "#[cfg_attr(all(), cfg_attr(all(), cfg(any())))]",
            "enum String {}",
            "String",
        ),
    ];
    let mismatches: Vec<_> = cases
        .into_iter()
        .flat_map(|(attr, declaration, ty)| {
            let source = format!("{attr} {declaration}\nimpl FixtureTrait for {ty} {{}}");
            let tokens = tokens_with_strings(&source).unwrap();
            [None, Some((&[][..], &[][..]))].map(|scope| {
                (
                    attr,
                    ty,
                    scope.is_some(),
                    super::guarded::violations(&tokens, scope),
                )
            })
        })
        .filter(|(_, _, _, found)| found != &[(2, "G8")])
        .collect();
    assert!(mismatches.is_empty(), "wrong G8 findings: {mismatches:?}");
}

#[test]
fn doc_text_refuses_non_literal_docs_and_code_loading() {
    let cases = [
        ("c22", "/// fixture_purpose_one\nfn f() {}", "X2"),
        (
            "c22",
            r#"#![cfg_attr(all(), cfg_attr(all(), doc = r"fixture_purpose_one"))]"#,
            "X2",
        ),
        ("c23", r#"#![doc = concat!("a", "b")]"#, "X1"),
        ("c23", r"#![cfg_attr(all(), doc = stringify!(a))]", "X1"),
        (
            "c23",
            r#"#![cfg_attr(all(), cfg_attr(all(), doc = "a\x62"))]"#,
            "X1",
        ),
        ("c23", "#![doc(test(attr(allow(dead_code))))]", "X1"),
        ("c23", "/** block docs */\nfn f() {}", "X1"),
        ("c23", "/// import docs\npub use core::fmt;", "X1"),
        ("c44", "/// >     #[path = \"a.rs\"]", "X3"),
        ("c44", "/// -     mod fixture_algorithm;", "X3"),
        ("c44", "/// #[\n/// #\t\n/// # path = \"a.rs\"\n/// ]", "X3"),
        ("c44", "/// mod\n/// #\r\n/// # fixture_algorithm;", "X3"),
        ("c44", "/// mod\n/// #\u{a0}\n/// fixture_algorithm;", "X3"),
        (
            "c44",
            r##"#[doc = "mod"] #[cfg_attr(any(), doc = "gap")] #[doc = "# fixture_algorithm;"]"##,
            "X3",
        ),
        (
            "c44",
            r#"#[cfg_attr(all(), cfg_attr(all(), doc = "> 1.     mod fixture_algorithm;"))]"#,
            "X3",
        ),
        (
            "c44",
            "/// text with an unmatched quote \" then include_bytes!",
            "X3",
        ),
    ];
    let actual: Vec<_> = cases
        .iter()
        .map(|(_, text, _)| {
            let source = super::walk::Source {
                text: (*text).to_owned(),
                tokens: tokens_with_strings(text).unwrap(),
            };
            super::walk::doc_violations(&source, &["fixture_purpose_one"])
                .into_iter()
                .map(|site| site.rule)
                .collect::<Vec<_>>()
        })
        .collect();
    let expected: Vec<_> = cases.iter().map(|(_, _, rule)| vec![*rule]).collect();
    assert_eq!(actual, expected);
}

#[test]
fn forwarding_rejects_visible_imports_and_crate_root_aliases() {
    for (source, crypto, granted, rule) in [
        ("pub use ironafs_crypto::*;", false, false, "F1"),
        ("pub(crate) use ironafs_crypto as c;", false, false, "F1"),
        ("pub(crate) use super::helper::Hasher;", false, true, "F2"),
        ("use ironafs_crypto as c;", false, false, "F3"),
        ("use ::ironafs_crypto as c;", false, false, "F3"),
        ("use ironafs_crypto::{self as c};", false, false, "F3"),
        ("extern crate ironafs_crypto;", false, false, "F3"),
        ("pub mod forward { pub use crate::*; }", true, false, "K3"),
        ("pub use crate::{*, random};", true, false, "K3"),
        ("use crate::random::{self, CryptoRng};", true, false, "K3"),
        ("use super::{self as r};", true, false, "K3"),
        ("extern crate self as c;", true, false, "K3"),
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert!(
            super::forwarding(&tokens, crypto, granted)
                .iter()
                .any(|(_, found)| *found == rule),
            "{rule}: {source}"
        );
    }
    let tokens =
        tokens_with_strings("use ironafs_crypto::fixture_purpose_one::{self as fixture, *};")
            .unwrap();
    assert_eq!(
        super::forwarding(&tokens, false, true),
        [] as [(usize, &str); 0]
    );
}

const NESTED_FN_IN_CONST: &str =
    "const LEN: () = { fn item() { crate::fixture_algorithm::digest(); } };";

const GUARDED_CASES: &[(&str, &str, &str)] = &[
    (
        "c60",
        "use crate::fixture_algorithm as a; pub use a as forwarded;",
        "G5",
    ),
    (
        "c60",
        "use crate::fixture_algorithm as a; pub type Forward = a::State;",
        "G5",
    ),
    (
        "c60",
        "use crate::fixture_algorithm as a; pub const SIZE: usize = a::LEN;",
        "G5",
    ),
    (
        "c60",
        "use crate::fixture_algorithm as a; pub fn forward() -> a::State { loop {} }",
        "G5",
    ),
    (
        "c61",
        "struct Other { field: crate::fixture_algorithm::State }",
        "G3",
    ),
    (
        "c61",
        "struct Hasher { pub state: crate::fixture_algorithm::State }",
        "G3",
    ),
    (
        "c61",
        "const N: usize = crate::fixture_algorithm::LEN;",
        "G3",
    ),
    ("c61", "enum Variant { fixture_algorithm }", "G3"),
    (
        "c61",
        "struct Gate; impl Trait for Gate { type Field = crate::fixture_algorithm::State; }",
        "G3",
    ),
    (
        "c61",
        "struct Hasher { state: (), other: crate::fixture_algorithm::State }",
        "G3",
    ),
    (
        "c61",
        "fn state() -> crate::fixture_algorithm::State { loop {} }",
        "G3",
    ),
    (
        "c61",
        "const LEN: usize = { crate::fixture_algorithm::LEN };",
        "G3",
    ),
    (
        "c61",
        "static LEN: usize = crate::fixture_algorithm::LEN;",
        "G3",
    ),
    (
        "c62",
        "fn f() { test!(crate::fixture_algorithm::State); }",
        "G6",
    ),
    ("c62", "macro_rules! m { () => {} }", "G6"),
    ("c63", "mod child {}", "G7"),
    ("c63", "mod child;", "G7"),
    (
        "c64",
        "struct Gate; fn f() { impl Gate { fn g() {} } }",
        "G4",
    ),
    (
        "c64",
        "struct Gate; const N: () = { impl Gate { fn g() {} } };",
        "G4",
    ),
    (
        "c64",
        "struct Gate; fn f() { impl Leak for Gate { type H = crate::fixture_algorithm::State; } }",
        "G4",
    ),
    (
        "c64",
        "struct Hasher; fn f() { impl Hasher { pub(crate) fn inner(self) -> crate::fixture_algorithm::State { loop {} } } }",
        "G4",
    ),
    (
        "c64",
        "struct Gate; enum E { Foo = { impl Gate {} 0 } }",
        "G4",
    ),
    (
        "c64",
        "struct Gate { bytes: [u8; { impl Gate {} 0 }] }",
        "G4",
    ),
    (
        "c65",
        "fn f() -> [u8; { crate::fixture_algorithm::LEN }] { [0; 0] }",
        "G3",
    ),
    (
        "c65",
        "fn f<T>() where T: Into<[u8; { crate::fixture_algorithm::LEN }]> {}",
        "G3",
    ),
    (
        "c66",
        "impl crate::random::EntropySource for [u8; 32] {}",
        "G8",
    ),
    ("c66", "impl<T> SomeTrait for T {}", "G8"),
    (
        "c66",
        "impl SomeTrait for String { fn f() { crate::fixture_algorithm::digest(); } }",
        "G8",
    ),
    (
        "c67",
        "trait Gate { fn f() { crate::fixture_algorithm::digest(); } }",
        "G9",
    ),
    ("c68", "fn r#gate() {}", "G1"),
    ("c68", "extern crate core;", "G1"),
    ("c68", "unsafe extern \"C\" { fn fixture(); }", "G1"),
    ("c68", "unknown item span;", "G1"),
    ("c68", NESTED_FN_IN_CONST, "G3"),
    ("c68", NESTED_FN_IN_CONST, "G4"),
    ("c68", "item_macro!();", "G1"),
    ("c68", "struct Gate; impl Gate { item_macro!(); }", "G1"),
    ("c69", "pub(crate) use core::fmt;", "G5"),
];

#[test]
fn guarded_items_reject_references_that_can_escape_the_file() {
    let fields = [("Hasher", "state")];
    for &(case, source, rule) in GUARDED_CASES {
        let production = source
            .replace(
                "crate::fixture_algorithm",
                "ironafs_crypto::fixture_purpose_one",
            )
            .replace("fixture_algorithm", "fixture_purpose_one");
        for (text, word, storage) in [
            (source, "fixture_algorithm", fields.as_slice()),
            (production.as_str(), "fixture_purpose_one", &[]),
        ] {
            let tokens = tokens_with_strings(text).unwrap();
            let found = super::guarded::violations(&tokens, Some((&[word], storage)));
            assert!(
                found.iter().any(|(_, seen)| *seen == rule),
                "{case}: {text}: {found:?}"
            );
        }
    }
    let tokens = tokens_with_strings("struct Hasher { state: crate::fixture_algorithm::State } impl Hasher { fn f(&self) { crate::fixture_algorithm::digest(); } }").unwrap();
    assert_eq!(
        super::guarded::violations(
            &tokens,
            Some((&["fixture_algorithm"], &[("Hasher", "state")]))
        ),
        [] as [(usize, &str); 0]
    );
}

#[test]
fn guarded_items_refuse_each_nested_item_keyword() {
    for keyword in [
        "impl",
        "use",
        "mod",
        "macro_rules",
        "macro",
        "struct",
        "enum",
        "union",
        "trait",
        "type",
        "const",
        "static",
        "fn",
        "extern",
    ] {
        let source = format!("fn outer() {{ fixture!({keyword}); }}");
        let tokens = tokens_with_strings(&source).unwrap();
        assert!(
            super::guarded::violations(&tokens, Some((&["fixture_purpose_one"], &[])))
                .iter()
                .any(|(_, rule)| *rule == "G4"),
            "c64: {keyword}"
        );
    }
}

#[test]
fn purpose_table_accepts_the_word_only_in_initializer_strings() {
    for (text, expected) in [
        (
            r#"const PURPOSES: &[&str] = &["fixture_purpose_one", "fixture_algorithm"];"#,
            true,
        ),
        (
            r#"const PURPOSES: &str = "fixture_purpose_one"; const NAME: &str = "fixture_purpose_one";"#,
            false,
        ),
        (
            r#"const PURPOSES: &str = "fixture_purpose_one"; // fixture_purpose_one"#,
            false,
        ),
        (r"const PURPOSES: &str = fixture_purpose_one;", false),
        (
            r#"const PURPOSES: &[&str] = &[#[cfg(test)] "fixture_purpose_one"];"#,
            false,
        ),
    ] {
        let source = super::walk::Source {
            text: text.to_owned(),
            tokens: tokens_with_strings(text).unwrap(),
        };
        assert_eq!(
            super::table_names(&source, "fixture_purpose_one"),
            expected,
            "c05/c24: {text}"
        );
    }
}

#[test]
fn forwarding_refuses_qualified_crate_root_aliases() {
    let cases = [
        (
            "self-qualified root before a glob",
            "use ironafs_crypto;\nuse self::ironafs_crypto as c;\npub use c::*;",
            2,
        ),
        ("super-qualified root", "use super::ironafs_crypto as c;", 1),
        ("crate-qualified root", "use crate::ironafs_crypto as c;", 1),
        (
            "grouped self leaf of a qualified root",
            "use self::{ironafs_crypto::{self as c}};",
            1,
        ),
    ];
    let mismatches: Vec<_> = cases
        .into_iter()
        .filter_map(|(name, source, line)| {
            let tokens = tokens_with_strings(source).unwrap();
            let findings = super::forwarding(&tokens, false, false);
            (findings != [(line, "F3")]).then_some((name, findings))
        })
        .collect();
    assert!(mismatches.is_empty(), "wrong F3 findings: {mismatches:?}");

    let allowed = "use ironafs_crypto; use self::ironafs_crypto::random::Item as Local;";
    let tokens = tokens_with_strings(allowed).unwrap();
    assert_eq!(
        super::forwarding(&tokens, false, false),
        [] as [(usize, &str); 0]
    );
}

#[test]
fn stale_allowances_reject_missing_production_entries_and_shared_grants() {
    use super::{Algorithm, Grant, Purpose, Purposes};
    let workspace = crate::metadata::Workspace {
        root: "/fixture".into(),
        target_dir: "/fixture/target".into(),
        members: Vec::new(),
        packages: Vec::new(),
    };
    let inventory = super::walk::Inventory::default();
    let grant = &[Grant {
        manifest: "Cargo.toml",
        target: "missing",
        kind: "test",
        root: "tests/missing.rs",
    }];
    let row = |module| Purpose {
        module,
        file: "missing.rs",
        algorithms: &[],
        storage: &[],
        production: Some("missing-production.rs"),
        tests: grant,
    };
    let table = Purposes {
        purposes: &[row("fixture_purpose_one"), row("fixture_purpose_two")],
        algorithms: &[Algorithm {
            module: "fixture_algorithm",
            file: "missing-algorithm.rs",
            prerequisites: &[],
        }],
        joint_tests: &[],
    };
    let production = super::stale_allowances(&workspace, &inventory, &table, true);
    let fixture = super::stale_allowances(&workspace, &inventory, &table, false);
    let finding = |rule, file, detail| {
        super::Finding::new(&workspace, rule, &workspace.root.join(file), 0, detail)
    };
    let missing_grant = finding("Z1", super::TABLE, "target grant missing has no target");
    let missing_production = finding(
        "Z1",
        "missing-production.rs",
        "production grant has no package library file",
    );
    let missing_purpose = finding("Z1", "missing.rs", "table entry has no file");
    let missing_algorithm = finding("Z1", "missing-algorithm.rs", "table entry has no file");
    assert_eq!(
        production
            .iter()
            .filter(|issue| issue.rule == "Z1")
            .collect::<Vec<_>>(),
        [
            &missing_grant,
            &missing_production,
            &missing_grant,
            &missing_production,
            &missing_purpose,
            &missing_purpose,
            &missing_algorithm,
        ],
        "c80"
    );
    let shared = [
        finding("Z2", super::TABLE, "shared purpose file missing.rs"),
        finding(
            "Z2",
            super::TABLE,
            "shared production file missing-production.rs",
        ),
        finding("Z2", super::TABLE, "shared target grant missing"),
    ];
    assert_eq!(
        production
            .iter()
            .filter(|issue| issue.rule == "Z2")
            .collect::<Vec<_>>(),
        shared.iter().collect::<Vec<_>>(),
        "c80"
    );
    assert_eq!(fixture, shared, "c80");
}

#[test]
fn walk_refuses_unresolvable_source_forms() {
    for (case, source, rule) in [
        ("c32", r#"include!("fixture.rs");"#, "E3"),
        ("c33", r#"#[path = "dir"] mod fixture { mod child; }"#, "E2"),
        ("c36", "check!(include);", "E4"),
        ("c36", "use core::include as pull;", "E4"),
        ("c36", r#"core::include_str!("fixture.txt");"#, "E4"),
        ("c36", r#"include_str!(concat!("a", "b"));"#, "E4"),
        ("c36", r#"include_str!(env!("FIXTURE"));"#, "E4"),
        ("c36", r#"include_str!("a\x62");"#, "E4"),
        ("c36", r#"#[path = "f\x2ers"] mod fixture;"#, "E2"),
        ("c36", r#"#[path = concat!("a", "b")] mod fixture;"#, "E2"),
        (
            "c38",
            r#"mod inline { #[path = "a.rs"] mod fixture; }"#,
            "E2",
        ),
        (
            "c38",
            r#"fn test() { #[path = "a.rs"] mod fixture; }"#,
            "E2",
        ),
        ("c38", r#"#![path = "a.rs"] mod fixture;"#, "E2"),
        ("c38", r#"#[path = "a.rs"] fn test() {}"#, "E2"),
        ("c39", "macro_rules! test { () => { mod fixture; } }", "E4"),
        (
            "c39",
            "macro_rules! test { ($m:ident) => { mod $m; } }",
            "E4",
        ),
        (
            "c41",
            r#"#[doc = include_str!("fixture.txt")] fn test() {}"#,
            "E5",
        ),
        ("c42", "#![feature(test)]", "E8"),
        (
            "c42",
            "#![cfg_attr(all(), cfg_attr(all(), feature(test)))]",
            "E8",
        ),
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert_eq!(
            source_violations(&tokens, false),
            [Site { line: 1, rule }],
            "{case}: {source}"
        );
    }
}

#[test]
fn walk_limits_standard_library_names_in_build_scripts() {
    for source in [
        "use std::fs;",
        "use std::process::Command;",
        "use std::*;",
        "use std::{fs, env};",
        "use ::r#std::process::{ExitCode, Command};",
        "let _ = 1usize << 0 > ::std::fs::write(\"out\", b\"\").is_ok() as usize;",
        "extern crate std;",
    ] {
        let tokens = tokens_with_strings(source).unwrap();
        assert_eq!(
            source_violations(&tokens, true),
            [Site {
                line: 1,
                rule: "B6"
            }],
            "c57: {source}"
        );
    }
    let tokens = tokens_with_strings("use std::ffi::OsString; use std::process::ExitCode; fn f() { std::env::var_os(\"TARGET\"); }").unwrap();
    assert_eq!(source_violations(&tokens, true), []);
}

#[test]
fn joint_only_table_rejects_unresolved_members() {
    use super::{Finding, Grant, JointGrant, Purposes};
    use crate::fixture::{self, Fixture};

    let dir = fixture::test_dir("purpose-joint-only").unwrap();
    fixture::with_fresh_dir(&dir, "purpose-joint-only", |root| {
        let mut fixture = Fixture::default();
        fixture.add_crate("xtask", &[]);
        let workspace = fixture.load(root, "check-deps", "B08/joint-only")?;
        fixture::git(&workspace.root, &["init", "-q"])?;
        let table = Purposes {
            joint_tests: &[JointGrant {
                members: ["first", "second"],
                grant: Grant {
                    manifest: "Cargo.toml",
                    target: "it",
                    kind: "test",
                    root: "tests/it.rs",
                },
            }],
            ..Purposes::NONE
        };
        let findings = super::check_table(&workspace, &table, false)?;
        assert_eq!(
            findings,
            [Finding::new(
                &workspace,
                "Z2",
                &workspace.root.join(super::TABLE),
                0,
                "invalid joint target grant it: members must name two distinct purposes",
            )],
            "B08: joint-only table must reach validation outside production mode"
        );
        assert_eq!(super::check_table(&workspace, &Purposes::NONE, false)?, []);
        Ok(())
    })
    .unwrap();
    fixture::remove_dir(&dir).unwrap();
}

#[test]
fn production_table_pins_the_two_purposes_and_joint_targets() {
    use super::{Algorithm, Grant, JointGrant, PURPOSES, Purpose};

    let schema = concat!("ipc_schema_", "sha256");
    let reference = concat!("opaque_reference_", "hmac");
    let schema_file = concat!("crates/ironafs-crypto/src/ipc_schema_", "sha256.rs");
    let reference_file = concat!("crates/ironafs-crypto/src/opaque_reference_", "hmac.rs");
    assert_eq!(
        PURPOSES.purposes,
        [
            Purpose {
                module: schema,
                file: schema_file,
                algorithms: &["sha256"],
                storage: &[("Hasher", "state")],
                production: None,
                tests: &[],
            },
            Purpose {
                module: reference,
                file: reference_file,
                algorithms: &["hmac256"],
                storage: &[("Key", "storage"), ("Computation", "core")],
                production: None,
                tests: &[],
            },
        ]
    );
    assert_eq!(
        PURPOSES.algorithms,
        [
            Algorithm {
                module: "sha256",
                file: "crates/ironafs-crypto/src/sha256.rs",
                prerequisites: &[],
            },
            Algorithm {
                module: "hmac256",
                file: "crates/ironafs-crypto/src/hmac256.rs",
                prerequisites: &["sha256"],
            },
        ]
    );
    assert_eq!(
        PURPOSES.joint_tests,
        [
            JointGrant {
                members: [schema, reference],
                grant: Grant {
                    manifest: "crates/ironafs-crypto/Cargo.toml",
                    target: "it",
                    kind: "test",
                    root: "crates/ironafs-crypto/tests/it/main.rs",
                },
            },
            JointGrant {
                members: [schema, reference],
                grant: Grant {
                    manifest: "fuzz/Cargo.toml",
                    target: "ironafs-crypto_sha256_split",
                    kind: "bin",
                    root: "fuzz/fuzz_targets/ironafs-crypto_sha256_split.rs",
                },
            },
        ]
    );
}
