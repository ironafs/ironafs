// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the Rust token reader and the `std` paths it finds.

use super::{
    CfgTest, DocComment, LexError, Token, TokenKind, angle_closing, cfg_test_attribute, closing,
    core_shadows, doc_comments, ends_arrow, integer_literal, line, opening, punct, std_paths,
    tokens, tokens_with_strings, use_items, use_paths,
};

const SEPARATED_TOKENS: &str = "a\n\n/* one\ntwo */ b\n\n\nc";

#[test]
fn doc_comments_report_line_and_block_forms_in_source_order() {
    let source = r##"//! inner
//// ordinary
/// outer
let a = "/// literal";
let b = r#"/*! literal */"#;
/* nested /** ordinary */ */
/**/
/** outer /* nested */ */
/*! inner */
/*** ordinary */
"##;
    assert_eq!(
        doc_comments(source).unwrap(),
        [
            DocComment::Line {
                line: 1,
                start: 0,
                inner: true,
                text: " inner".into()
            },
            DocComment::Line {
                line: 3,
                start: 24,
                inner: false,
                text: " outer".into()
            },
            DocComment::Block { line: 8 },
            DocComment::Block { line: 9 },
        ]
    );
}

#[test]
fn doc_comments_refuse_unterminated_block_comments() {
    assert_eq!(
        doc_comments("/// line\n/*! unterminated").unwrap_err(),
        LexError {
            line: 2,
            reason: "unterminated block comment"
        }
    );
}

#[test]
fn line_keeps_source_locations_after_slicing() {
    let lexed = tokens(SEPARATED_TOKENS).unwrap();
    assert_eq!(line(&lexed[1..], 0), 4);
    assert_eq!([0, 1, 2].map(|at| line(&lexed, at)), [1, 4, 7]);
}

#[test]
fn line_returns_zero_for_absent_tokens() {
    let lexed = tokens(SEPARATED_TOKENS).unwrap();
    assert_eq!(line(&[], 0), 0);
    assert_eq!(line(&lexed, lexed.len()), 0);
    assert_eq!(line(&lexed, usize::MAX), 0);
}

#[test]
fn integer_literal_reads_rust_digits_and_suffixes() {
    for (word, value, radix, suffix) in [
        ("046", 46, 10, None),
        ("0b_10_11_u8", 11, 2, Some("u8")),
        ("0o5_6i16", 46, 8, Some("i16")),
        ("4_6__", 46, 10, None),
        ("0x_2E_usize", 46, 16, Some("usize")),
        ("0xff32", 0xff32, 16, None),
        (
            "0xFF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF_FF",
            u128::MAX,
            16,
            None,
        ),
    ] {
        assert_eq!(
            integer_literal(word),
            Some((value, radix, suffix)),
            "{word}"
        );
    }
}

#[test]
fn integer_literal_refuses_invalid_or_incomplete_spellings() {
    for word in [
        "",
        "_46",
        "-46",
        "+46",
        "0X2e",
        "0b102",
        "0o8",
        "0x_",
        "0xu8",
        "0xg",
        "4.6",
        "1e2",
        "46f32",
        "46u8extra",
        "46 u8",
        "46٣",
        "340282366920938463463374607431768211456",
    ] {
        assert_eq!(integer_literal(word), None, "{word}");
    }
}

fn idents(source: &str) -> Vec<String> {
    tokens(source)
        .unwrap()
        .into_iter()
        .filter_map(|token| match token.kind {
            TokenKind::Ident(name) => Some(name),
            _ => None,
        })
        .collect()
}

fn paths(source: &str) -> Vec<(String, usize)> {
    std_paths(&tokens(source).unwrap())
        .into_iter()
        .map(|path| (path.path, path.line))
        .collect()
}

#[test]
fn tokens_skip_comments_literals_and_lifetime_names() {
    let source = r##"
        // std::net in a line comment
        /* std::fs /* nested std::thread */ still comment */
        /// std::net in a doc comment
        let a = "std::net \" escaped";
        let b = r#"std::fs "quoted" inside"#;
        let c = br"std::thread";
        let d = b"std::net";
        let e = c"std::fs";
        let f = '"';
        let g = '\'';
        let h = b'x';
        let i = '\u{1F600}';
        fn life<'a>(x: &'a str) -> &'static str { x }
        let r#type = 1;
    "##;

    assert_eq!(
        idents(source),
        [
            "let", "a", "let", "b", "let", "c", "let", "d", "let", "e", "let", "f", "let", "g",
            "let", "h", "let", "i", "fn", "life", "x", "str", "str", "x", "let", "type", "1",
        ]
    );
}

#[test]
fn tokens_count_lines_through_multi_line_comments_and_strings() {
    let lexed = tokens("a\n/* one\ntwo */ b \"x\ny\" c\n::").unwrap();

    assert_eq!(
        lexed,
        [
            Token {
                kind: TokenKind::Ident("a".into()),
                line: 1,
                raw: false,
                start: 0,
                after_literal: false,
            },
            Token {
                kind: TokenKind::Ident("b".into()),
                line: 3,
                raw: false,
                start: 16,
                after_literal: false,
            },
            Token {
                kind: TokenKind::Ident("c".into()),
                line: 4,
                raw: false,
                start: 24,
                after_literal: true,
            },
            Token {
                kind: TokenKind::PathSep,
                line: 5,
                raw: false,
                start: 26,
                after_literal: false,
            },
        ]
    );
}

#[test]
fn tokens_reject_unterminated_comments_and_strings() {
    for (source, line, reason) in [
        ("a /* b", 1, "unterminated block comment"),
        ("\n\"abc", 2, "unterminated string"),
        ("r#\"abc\"", 1, "unterminated string"),
        ("'\\", 1, "unterminated character literal"),
    ] {
        assert_eq!(
            tokens(source),
            Err(LexError { line, reason }),
            "source {source:?}"
        );
    }
}

#[test]
fn std_paths_expand_use_trees() {
    let source = "use std::{fs, net::{self, UdpSocket as U}, time::*};\n\
                  pub(crate) use ::std::thread::spawn;\n\
                  use {std::io, other::thing};\n\
                  use std as s;\n\
                  extern crate std as t;\n";

    assert_eq!(
        paths(source),
        [
            ("std::fs".into(), 1),
            ("std::net".into(), 1),
            ("std::net::UdpSocket".into(), 1),
            ("std::time::*".into(), 1),
            ("std::thread::spawn".into(), 2),
            ("std::io".into(), 3),
            ("std".into(), 4),
            ("std".into(), 5),
        ]
    );
}

#[test]
fn std_paths_find_expression_paths_and_ignore_other_crates() {
    let source = "let s = std::net::UdpSocket::bind(a);\n\
                  let t: Vec<std::thread::JoinHandle<()>> = x;\n\
                  let u = ::std::time::Instant::now();\n\
                  let v = other::std::net::Thing;\n\
                  let w = value.std;\n\
                  let x = core::net::Ipv4Addr::LOCALHOST;\n";

    assert_eq!(
        paths(source),
        [
            ("std::net::UdpSocket::bind".into(), 1),
            ("std::thread::JoinHandle".into(), 2),
            ("std::time::Instant::now".into(), 3),
        ]
    );
}

#[test]
fn std_paths_find_absolute_roots_after_operators_and_where() {
    let source = "let _ = n > ::std::mem::size_of::<u8>();\n\
                  let _ = n >> ::std::mem::size_of::<u16>();\n\
                  let _ = 0 < n && n > ::std::mem::size_of::<u32>();\n\
                  fn bounded() where ::std::sync::Arc<u8>: Clone {}\n\
                  take(0 < n, n > ::std::mem::size_of::<u8>());\n";

    assert_eq!(
        paths(source),
        [
            ("std::mem::size_of".into(), 1),
            ("std::mem::size_of".into(), 2),
            ("std::mem::size_of".into(), 3),
            ("std::sync::Arc".into(), 4),
            ("std::mem::size_of".into(), 5),
        ]
    );
}

#[test]
fn std_paths_find_absolute_roots_after_higher_ranked_binders() {
    let source = r"fn higher_ranked_trait<F>()
where
    F: for<'a> ::std::ops::Fn(&'a u8),
{
}
fn higher_ranked_type()
where
    for<'a> ::std::slice::Iter<'a, u8>: Clone,
{
}
fn ordinary()
where
    ::std::sync::Arc<u8>: Clone,
{
}
fn logical(n: usize) {
    let _ = 0 < n && n > ::std::mem::size_of::<u8>();
}";

    assert_eq!(
        paths(source),
        [
            ("std::ops::Fn".into(), 3),
            ("std::slice::Iter".into(), 8),
            ("std::sync::Arc".into(), 13),
            ("std::mem::size_of".into(), 17),
        ]
    );
}

#[test]
fn std_paths_find_every_absolute_root_after_a_closing_angle() {
    // Lines 13 and 14 name a local associated item: the price of a rule
    // that does not guess which `>` closes a generic list.
    let source = "let _ = n > ::std::fs::read(p);\n\
                  let _ = x << 1 > ::std::fs::read(p);\n\
                  let _ = if x << 1 < 2 { 1 } else { 2 } > ::std::fs::read(p);\n\
                  let _ = match v { _ if x << 1 < 0 => n > ::std::fs::read(p), _ => false };\n\
                  if x < 1 { return false; } n > ::std::fs::read(p)\n\
                  while x < 1 { x += 1; } n > ::std::fs::read(p)\n\
                  let _ = 0 < 1 .. 2 > ::std::fs::read(p);\n\
                  let _ = s < |x: usize| x > ::std::fs::read(p);\n\
                  impl<T> ::std::fs::read for Local<T> {}\n\
                  impl<'a> ::std::fs::read for Local<'a> {}\n\
                  let _ = \"a\" < \"b\" && n > ::std::fs::read(p);\n\
                  let _ = a < b? && n > ::std::fs::read(p);\n\
                  let _ = Local::<u8>::std;\n\
                  let _ = <fn() -> u8 as LocalTrait>::std;\n";

    let mut expected: Vec<(String, usize)> = (1..=12)
        .map(|line| ("std::fs::read".to_owned(), line))
        .collect();
    expected.extend((13..=14).map(|line| ("std".to_owned(), line)));
    assert_eq!(paths(source), expected);
}

#[test]
fn std_paths_find_roots_after_any_marker_inside_a_macro() {
    // Lines 15, 18 and 19 are outside a macro: none of them names the
    // standard library.
    let source = "macro_rules! run { (go $e:expr) => { $e }; }\n\
                  let _ = run!(go ::std::mem::size_of::<u8>());\n\
                  let _ = run!((go ::std::fs::read(p)));\n\
                  let _ = run!(other::std::net::Thing);\n\
                  let _ = run![tag ::std::time::Instant::now()];\n\
                  run! { tag ::std::env::var(\"X\") }\n\
                  let _ = r#match!(go ::std::process::exit(1));\n\
                  let _ = run!(std::thread ::std::fs::read(p));\n\
                  run!(use std::thread ::std::fs::read(p));\n\
                  run!(use x as ::std::fs::read(p));\n\
                  run!(extern crate std ::std::fs::read(p));\n\
                  cfg_if! { if #[cfg(unix)] { use std::{fs, net}; } }\n\
                  let _ = run!(. std::fs::read(\"x\"));\n\
                  let _ = outer!(inner!(x), go ::std::fs::read(p));\n\
                  let _ = other::std::net::Thing;\n\
                  let _ = run!(value.std);\n\
                  let _ = run!(value.std::<u8>());\n\
                  fn f() -> bool { return !(other::std::net::Thing::ok()); }\n\
                  fn g() -> ! { let _ = other::std::net::Thing; loop {} }\n\
                  macro_rules! m { ($t:tt) => { $t ::std::fs::read(p) } }\n\
                  grab!(use std::{});\n\
                  grab!(use std::{::});\n\
                  grab!(use ::std::{});\n\
                  grab!(extern crate std::{});\n";

    assert_eq!(
        paths(source),
        [
            ("std::mem::size_of".into(), 2),
            ("std::fs::read".into(), 3),
            ("std::net::Thing".into(), 4),
            ("std::time::Instant::now".into(), 5),
            ("std::env::var".into(), 6),
            ("std::process::exit".into(), 7),
            ("std::thread::std::fs::read".into(), 8),
            ("std::fs::read".into(), 8),
            ("std::thread::std::fs::read".into(), 9),
            ("std::fs::read".into(), 9),
            ("std::fs::read".into(), 10),
            ("std::std::fs::read".into(), 11),
            ("std::fs::read".into(), 11),
            ("std::fs".into(), 12),
            ("std::net".into(), 12),
            ("std::fs::read".into(), 13),
            ("std::fs::read".into(), 14),
            ("std".into(), 16),
            ("std".into(), 17),
            ("std::fs::read".into(), 20),
            ("std".into(), 21),
            ("std".into(), 22),
            ("std".into(), 23),
            ("std".into(), 24),
        ]
    );
}

#[test]
fn std_paths_see_through_raw_identifiers_and_list_a_bare_std() {
    let source = "let a = r#std::r#fs::read(p);\n\
                  use r#std::{r#net};\n\
                  v!(std);\n\
                  macro_rules! w { ($($t:tt)*) => { std $($t)* } }\n\
                  let b = value.std;\n";

    assert_eq!(
        paths(source),
        [
            ("std::fs::read".into(), 1),
            ("std::net".into(), 2),
            ("std".into(), 3),
            ("std".into(), 4),
        ]
    );
}

#[test]
fn use_paths_list_every_imported_path_from_any_crate_and_no_expression_path() {
    let source = "use std::include as pull;\n\
                  extern crate core as c;\n\
                  use c::{println as say, fmt::Write};\n\
                  let x = std::fs::read(p);\n\
                  use crate::local::print;\n\
                  use self::inner::asm;\n";

    let found: Vec<(String, usize)> = use_paths(&tokens(source).unwrap())
        .into_iter()
        .map(|found| (found.path, found.line))
        .collect();
    assert_eq!(
        found,
        [
            ("std::include".into(), 1),
            ("core".into(), 2),
            ("c::println".into(), 3),
            ("c::fmt::Write".into(), 3),
            ("crate::local::print".into(), 5),
            ("self::inner::asm".into(), 6),
        ]
    );
}

#[test]
fn std_paths_end_on_malformed_use_trees() {
    assert_eq!(
        paths("use std::{fs; net};\nuse std::{thread"),
        [
            ("std::fs".into(), 1),
            ("std::net".into(), 1),
            ("std::thread".into(), 2),
        ]
    );
}

#[test]
fn tokens_refuse_an_identifier_character_directly_after_a_literal() {
    for source in [
        "\"\"r\"\\\" \"",
        "b\"x\"s",
        "br\"x\"_s",
        "r#\"x\"#y",
        "c\"x\"z",
        "cr\"x\"z",
        "'a'b",
        "b'a'b",
        "'\\''s",
        "\"x\"\u{e9}",
    ] {
        assert_eq!(
            tokens(source),
            Err(LexError {
                line: 1,
                reason: "a literal followed by an identifier character, which the compiler reads \
                         as a suffix"
            }),
            "source {source:?}"
        );
    }
}

#[test]
fn tokens_accept_a_literal_followed_by_punctuation_or_space() {
    for source in [
        "f(\"x\", 'a')",
        "\"x\".len()",
        "r\"x\"#",
        "b'a'..b'z'",
        "[\"x\"]",
    ] {
        assert!(tokens(source).is_ok(), "source {source:?}");
    }
}

#[test]
fn tokens_read_a_lifetime_with_its_name_so_no_name_can_start_a_literal() {
    let lexed = tokens("drop_all!('r\"\\\" \");\ninclude!(\"x\"); // \"").unwrap();
    let kinds: Vec<TokenKind> = lexed.into_iter().map(|token| token.kind).collect();

    assert_eq!(
        kinds,
        [
            TokenKind::Ident("drop_all".into()),
            TokenKind::Punct('!'),
            TokenKind::Punct('('),
            TokenKind::Lifetime,
            TokenKind::Punct(')'),
            TokenKind::Punct(';'),
            TokenKind::Ident("include".into()),
            TokenKind::Punct('!'),
            TokenKind::Punct('('),
            TokenKind::Punct(')'),
            TokenKind::Punct(';'),
        ]
    );
}

#[test]
fn tokens_read_raw_and_non_ascii_lifetime_names_whole() {
    let kinds = |source: &str| -> Vec<TokenKind> {
        tokens(source)
            .unwrap()
            .into_iter()
            .map(|token| token.kind)
            .collect()
    };

    assert_eq!(kinds("'r#b \"x\""), [TokenKind::Lifetime]);
    assert_eq!(kinds("'a\u{b7}r\"\\\" \""), [TokenKind::Lifetime]);
    assert_eq!(
        kinds("'outer: loop {}"),
        [
            TokenKind::Lifetime,
            TokenKind::Punct(':'),
            TokenKind::Ident("loop".into()),
            TokenKind::Punct('{'),
            TokenKind::Punct('}'),
        ]
    );
}

#[test]
fn tokens_read_non_alphanumeric_identifier_starts() {
    let lexed = tokens("\u{2118}a r#\u{212e}b").unwrap();
    let names: Vec<_> = lexed
        .iter()
        .map(|token| (super::ident(Some(token)), token.raw))
        .collect();
    assert_eq!(
        names,
        [(Some("\u{2118}a"), false), (Some("\u{212e}b"), true)]
    );
}

#[test]
fn tokens_keep_non_ascii_numeric_suffixes_and_raw_identifiers_whole() {
    let string = "\"\\\"\"";
    let hidden = r#"#[path = "./hidden.rs"]
mod hidden;
extern crate std;
pub fn leak() -> (u32, std::process::ExitCode) { (hidden::secret(), std::process::ExitCode::SUCCESS) }"#;
    let mut mismatches = Vec::new();
    for (word, tail) in [
        ("0_a\u{0301}r", string),
        ("1.0a\u{0301}r", string),
        ("0_a\u{200c}r", string),
        ("0_a\u{0301}b", "'a"),
        ("0_a\u{203f}b", "'a"),
        ("r#a\u{0301}r", string),
        ("r#a\u{0301}b", "'a"),
        ("r#a\u{0301}r", "#use"),
    ] {
        let quote = if tail == "'a" { '\'' } else { '"' };
        let source = format!(
            "#![no_std]\npub const X: &str = stringify!({word}{tail});\n{hidden}\n// {quote});\n"
        );
        let lexed = tokens_with_strings(&source).unwrap();
        let argument: Vec<_> = lexed
            .iter()
            .skip_while(|token| token.kind != TokenKind::Punct('('))
            .skip(1)
            .take_while(|token| token.kind != TokenKind::Punct(')'))
            .map(|token| (token.kind.clone(), token.raw))
            .collect();

        // The reader keeps the decimal point as punctuation.
        let mut expected = Vec::new();
        if word.starts_with("1.") {
            expected.push((TokenKind::Ident("1".into()), false));
            expected.push((TokenKind::Punct('.'), false));
        }
        let name = word.trim_start_matches("1.").trim_start_matches("r#");
        expected.push((TokenKind::Ident(name.into()), word.starts_with("r#")));
        match tail {
            "'a" => expected.push((TokenKind::Lifetime, false)),
            "#use" => {
                expected.push((TokenKind::Punct('#'), false));
                expected.push((TokenKind::Ident("use".into()), false));
            }
            _ => expected.push((TokenKind::Str("\\\"".into()), false)),
        }
        let visible: Vec<_> = lexed
            .iter()
            .filter(|token| token.line >= 3)
            .filter_map(|token| super::ident(Some(token)))
            .collect();
        if argument != expected
            || visible
                != [
                    "path", "mod", "hidden", "extern", "crate", "std", "pub", "fn", "leak", "u32",
                    "std", "process", "ExitCode", "hidden", "secret", "std", "process", "ExitCode",
                    "SUCCESS",
                ]
        {
            mismatches.push(format!("{word}{tail}: {argument:?}, visible: {visible:?}"));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn tokens_treat_rust_directional_marks_as_whitespace() {
    let kinds = |source: &str| {
        tokens(source).map(|result| {
            result
                .into_iter()
                .map(|token| token.kind)
                .collect::<Vec<_>>()
        })
    };
    let mut mismatches = Vec::new();
    for mark in ['\u{200e}', '\u{200f}'] {
        let checks = [
            ("identifier boundary", !super::identifier_like(mark)),
            (
                "token separator",
                kinds(&format!("a{mark}b")) == kinds("a b"),
            ),
            (
                "literal suffix boundary",
                tokens(&format!("\"a\"{mark}b")).is_ok_and(|result| {
                    result.len() == 1
                        && result.first().and_then(|token| super::ident(Some(token))) == Some("b")
                }),
            ),
            (
                "inner attribute at file start",
                kinds(&format!("#!{mark}[no_std]")) == kinds("#![no_std]"),
            ),
            (
                "frontmatter fence",
                tokens(&format!("\n{mark}---\n---\n"))
                    == Err(LexError {
                        line: 2,
                        reason: "a frontmatter fence, whose content the compiler skips unread",
                    }),
            ),
            (
                "opening comments",
                super::opening_comments(&format!("{mark}// first\n{mark}/* second */\n"))
                    .is_ok_and(|comments| comments == ["// first", "/* second */"]),
            ),
        ];
        mismatches.extend(
            checks
                .into_iter()
                .filter_map(|(name, passed)| (!passed).then_some((mark, name))),
        );
    }
    assert!(
        mismatches.is_empty(),
        "wrong whitespace handling: {mismatches:?}"
    );
}

#[test]
fn tokens_reject_nonpattern_unicode_whitespace() {
    let extras = [
        '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
        '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}', '\u{202f}',
        '\u{205f}', '\u{3000}',
    ];
    let expected_shebang = LexError {
        line: 1,
        reason: "a shebang line, which the compiler skips unread",
    };
    let expected_space = LexError {
        line: 1,
        reason: "Unicode whitespace outside Rust's Pattern_White_Space",
    };
    let mut mismatches = Vec::new();
    for space in extras {
        let source = format!("#!{space}[\"\npub fn fixture() {{}}\n//\"]\n");
        if tokens(&source).as_ref().err() != Some(&expected_shebang) {
            mismatches.push(format!("shebang with U+{:04X}", u32::from(space)));
        }
        if tokens(&format!("fn{space}fixture() {{}}")).as_ref().err() != Some(&expected_space) {
            mismatches.push(format!("U+{:04X} in code", u32::from(space)));
        }
    }
    assert!(
        mismatches.is_empty(),
        "not refused as expected: {mismatches:?}"
    );
    assert_eq!(
        super::opening_comments("\u{a0}// fixture"),
        Err(expected_space)
    );
}

#[test]
fn tokens_accept_pattern_whitespace_and_allow_other_spaces_in_literals_and_comments() {
    for space in [
        '\t', '\n', '\x0b', '\x0c', '\r', ' ', '\u{85}', '\u{200e}', '\u{200f}', '\u{2028}',
        '\u{2029}',
    ] {
        assert_eq!(idents(&format!("a{space}b")), ["a", "b"]);
        assert_eq!(idents(&format!("#!{space}[no_std]")), ["no_std"]);
    }
    let source = "// \u{a0}\n/* \u{a0} */ \"\u{a0}\" '\u{a0}'";
    assert_eq!(
        tokens_with_strings(source)
            .unwrap()
            .into_iter()
            .map(|token| token.kind)
            .collect::<Vec<_>>(),
        [TokenKind::Str("\u{a0}".into())]
    );
}

#[test]
fn tokens_refuse_a_shebang_line() {
    for source in [
        "#!/usr/bin/env run\nfn main() {}",
        "#! \"\nfn main() {}",
        "\u{feff}#!/bin/x \"\n",
        "#!/// doc\n[no_std]",
        "#!//! doc\n[no_std]",
        "#!/** doc */[no_std]",
        "#!/*! doc */[no_std]",
        "#!/* opened on the shebang\nfn fixture() {}",
    ] {
        assert_eq!(
            tokens(source),
            Err(LexError {
                line: 1,
                reason: "a shebang line, which the compiler skips unread"
            }),
            "source {source:?}"
        );
    }
}

#[test]
fn tokens_refuse_a_frontmatter_fence() {
    for (source, line) in [
        ("---\nkey = \"\n---\nfn main() {}", 1),
        ("---cargo\n---\n", 1),
        ("\u{feff}---\n---\n", 1),
        ("\n\n  \t---\n'\n---\n", 3),
        ("\u{feff}\n-----\n-----\n", 2),
    ] {
        assert_eq!(
            tokens(source),
            Err(LexError {
                line,
                reason: "a frontmatter fence, whose content the compiler skips unread"
            }),
            "source {source:?}"
        );
    }
}

#[test]
fn tokens_read_dashes_after_the_first_token() {
    for source in ["fn f() -> i32 { --1 }\n---\n", "// c\n---\n", "--\n", "-\n"] {
        assert!(
            tokens(source).is_ok_and(|lexed| lexed
                .iter()
                .any(|token| token.kind == TokenKind::Punct('-'))),
            "source {source:?}"
        );
    }
}

#[test]
fn tokens_read_an_inner_attribute_at_the_start_and_a_leading_byte_order_mark() {
    for source in [
        "#![no_std]",
        "#!  [no_std]",
        "#!/* ordinary */[no_std]",
        "#!/* outer\n/* nested */ */[no_std]",
        "#!/**/[no_std]",
        "#!/*** ordinary */[no_std]",
        "#!// ordinary\n[no_std]",
        "#!//// ordinary\n[no_std]",
        "\u{feff}#![no_std]",
        "\u{feff}fn f() {}",
    ] {
        let lexed = tokens(source).unwrap();
        assert!(
            lexed
                .iter()
                .all(|token| token.kind != TokenKind::Punct('\u{feff}')),
            "source {source:?}"
        );
    }
    assert_eq!(
        tokens("#![no_std]")
            .unwrap()
            .first()
            .map(|token| &token.kind),
        Some(&TokenKind::Punct('#'))
    );
    let lexed = tokens("#!/* first\n/* nested */ */\n[no_std]").unwrap();
    assert_eq!(lexed.first().map(|token| token.line), Some(1));
    assert_eq!(lexed.last().map(|token| token.line), Some(3));
}

#[test]
fn tokens_with_strings_keep_the_text_of_plain_and_raw_strings_only() {
    let source = r#"#[expect(unsafe_code, reason = "linux-clock")] let a = r"x \y"; let b = b"no"; let c = c"no"; let d = "a\"b";"#;
    let strings: Vec<String> = tokens_with_strings(source)
        .unwrap()
        .into_iter()
        .filter_map(|token| match token.kind {
            TokenKind::Str(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(strings, ["linux-clock", "x \\y", "a\\\"b"]);
    assert!(
        tokens(source)
            .unwrap()
            .iter()
            .all(|token| !matches!(token.kind, TokenKind::Str(_)))
    );
}

#[test]
fn core_shadows_finds_every_item_or_import_named_core() {
    for source in [
        "mod core { pub mod ffi {} }\n",
        "mod core;\n",
        "pub(crate) struct core;\n",
        "enum core {}\n",
        "type core = u8;\n",
        "trait core {}\n",
        "union core { a: u8 }\n",
        "extern crate std as core;\n",
        "use other::thing as core;\n",
        "use crate::shadow::core;\n",
        "use crate::shadow::{core, other};\n",
        "macro_rules! core { () => {} }\n",
        "fn f<core>() {}\n",
        "fn f<T, core>() {}\n",
        "impl<'a, T, core: Copy> S<'a, T> {}\n",
        "struct S<const N: usize, core>;\n",
        "fn f<F: Fn() -> u8, core>() {}\n",
        "trait T<core = u8> {}\n",
        "extern crate core;\n",
        "mod r#core {}\n",
    ] {
        let found = core_shadows(&tokens(source).unwrap());
        assert_eq!(found, [1], "{source}");
    }
    for source in [
        "use core::ffi::{c_int, c_long};\n",
        "use core::ptr;\nfn f() { core::ptr::null::<u8>(); }\n",
        "let x = ::core::mem::size_of::<u8>();\n",
        "// mod core\n",
        // The value namespace: none of these can stand for the first
        // segment of a `core::` path.
        "fn f() { let core = 1; let _ = core; }\n",
        "struct S { core: u8 }\nfn f(s: S) -> u8 { s.core }\n",
        "fn f(core: u8) -> u8 { core }\n",
        "fn g() -> S { S { core: 1 } }\n",
        "fn core() {}\n",
        "const core: u8 = 0;\n",
        "static core: u8 = 0;\n",
        "fn f(x: u8) -> bool { x < 1 && core::convert::identity(true) }\n",
    ] {
        assert_eq!(
            core_shadows(&tokens(source).unwrap()),
            Vec::<usize>::new(),
            "{source}"
        );
    }
}

#[test]
fn use_items_give_each_import_s_paths_attributes_depth_and_shape() {
    let source = "use core::{ffi::c_int, cell::{self, Cell}};\n\
                  #[cfg(target_env = \"gnu\")]\npub(super) use gnu::msghdr;\n\
                  fn f() { use super::*; }\nuse a::b as c;\nuse a::{b\n";
    let items = use_items(&tokens_with_strings(source).unwrap());
    let shape: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item.paths
                    .iter()
                    .map(|path| path.join("::"))
                    .collect::<Vec<_>>(),
                item.attributes.clone(),
                item.depth,
                item.glob,
                item.renamed,
                item.plain,
            )
        })
        .collect();
    let paths = |list: &[&str]| {
        list.iter()
            .map(|path| (*path).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape,
        [
            (
                paths(&["core::ffi::c_int", "core::cell", "core::cell::Cell"]),
                vec![],
                0,
                false,
                false,
                true
            ),
            (
                paths(&["gnu::msghdr"]),
                vec!["cfg(target_env=\"gnu\")".to_owned()],
                0,
                false,
                false,
                true
            ),
            (paths(&["super::*"]), vec![], 1, true, false, false),
            (paths(&["a::b"]), vec![], 0, false, true, false),
            (paths(&["a::b"]), vec![], 0, false, false, false),
        ]
    );
}

#[test]
fn use_items_match_each_attribute_s_brackets_with_nesting_counted() {
    let source = "#[cfg(miri)]\n#[doc = stringify!([x])]\npub(super) use core::ffi::c_int;\n\
                  #[doc = stringify!([x])]\nuse core::ffi::c_long;\n\
                  #[cfg(miri)]\npub(in crate::a) use b::c;\n\
                  #[cfg(miri)]\npub(crate) use d::{e, f};\n";
    let items = use_items(&tokens_with_strings(source).unwrap());
    let attributes: Vec<Vec<String>> = items.iter().map(|item| item.attributes.clone()).collect();
    assert_eq!(
        attributes,
        [
            vec!["cfg(miri)".to_owned(), "doc=stringify!([x])".to_owned()],
            vec!["doc=stringify!([x])".to_owned()],
            vec!["cfg(miri)".to_owned()],
            vec!["cfg(miri)".to_owned()],
        ]
    );
}

/// The `<` and `>` of each generic list `generic_lists` finds, as written.
fn list_ends(source: &str) -> Vec<(usize, usize)> {
    super::generic_lists(&tokens(source).unwrap())
}

#[test]
fn generic_lists_end_at_the_angle_the_compiler_closes() {
    // The `>` of `=>` inside a braced const default closes nothing.
    assert_eq!(
        list_ends("struct S<const N: usize = { match 0 { _ => 1 } }, core = u8>(core);"),
        [(2, 22)]
    );
    // Nor do a comparison or a shift inside a block.
    assert_eq!(
        list_ends("fn f<const N: bool = { 1 >= 2 }, U>() {}"),
        [(2, 16)]
    );
    assert_eq!(list_ends("fn f<T: X<{ a >> b }>, U>() {}"), [(2, 16)]);
    // A nested list closes at its own `>`; an arrow's `>` closes nothing.
    assert_eq!(list_ends("struct S<T: X<Y>>(u8);"), [(2, 9)]);
    assert_eq!(list_ends("fn f<F: Fn() -> u8>() {}"), [(2, 11)]);
}

#[test]
fn core_shadows_finds_core_after_a_braced_const_default() {
    let source = "struct S<const N: usize = { match 0 { _ => 1 } }, core = u8>(core);";
    assert_eq!(core_shadows(&tokens(source).unwrap()), [1]);
}

/// The index of the `n`th (from 0) token that is the punctuation `c`.
fn nth_punct(tokens: &[Token], c: char, n: usize) -> usize {
    tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| punct(Some(token)) == Some(c))
        .nth(n)
        .unwrap()
        .0
}

#[test]
fn ends_arrow_is_true_on_thin_and_fat_arrows_only() {
    for (source, expected) in [
        ("a -> b", vec![true]),
        ("a => b", vec![true]),
        ("a > b", vec![false]),
        ("a >= b", vec![false]),
        ("a >> b", vec![false, false]),
    ] {
        let read = tokens(source).unwrap();
        let found: Vec<bool> = read
            .iter()
            .enumerate()
            .filter(|(_, token)| punct(Some(token)) == Some('>'))
            .map(|(at, _)| ends_arrow(&read, at))
            .collect();
        assert_eq!(found, expected, "{source}");
    }
    // A token after `-` that is not a `>` ends no arrow.
    let read = tokens("a - b").unwrap();
    assert!(!ends_arrow(&read, 2));
}

#[test]
fn closing_pairs_each_delimiter_with_its_own_kind_and_nesting() {
    for (source, expected) in [
        ("( ( a ) )", 4),
        ("[ [ ] ]", 3),
        ("{ { } }", 3),
        ("( [ { } ] )", 5),
        ("{ ( [ ] ) [ ] }", 7),
    ] {
        assert_eq!(
            closing(&tokens(source).unwrap(), 0),
            Some(expected),
            "{source}"
        );
    }
}

#[test]
fn closing_is_none_on_an_unmatched_opener_a_closer_and_a_non_bracket() {
    for source in ["( a", ") a", "a )", "< a >"] {
        assert_eq!(closing(&tokens(source).unwrap(), 0), None, "{source}");
    }
}

#[test]
fn opening_matches_with_nesting_never_the_nearest() {
    let read = tokens("#[doc = stringify!([x])]").unwrap();
    let last = read.len() - 1;
    assert_eq!(opening(&read, last), Some(1));
    assert_eq!(opening(&tokens("( ( ) )").unwrap(), 3), Some(0));
    assert_eq!(opening(&tokens("( [ { } ] )").unwrap(), 5), Some(0));
}

#[test]
fn opening_is_none_on_an_unmatched_closer_an_opener_and_a_non_bracket() {
    assert_eq!(opening(&tokens("a )").unwrap(), 1), None);
    assert_eq!(opening(&tokens("( a").unwrap(), 0), None);
    assert_eq!(opening(&tokens("a").unwrap(), 0), None);
    assert_eq!(opening(&tokens("a > b").unwrap(), 1), None);
}

#[test]
fn angle_closing_skips_groups_and_arrows() {
    for source in [
        "S<{ match 0 { _ => 1 } }, core>",
        "S<F: Fn() -> u8, T>",
        "S<{ a > b }, c>",
        "S<(a > b), c>",
        "S<[u8; { 1 >> 2 }], c>",
        "S<T: X<Y>>",
    ] {
        let read = tokens(source).unwrap();
        let open = nth_punct(&read, '<', 0);
        assert_eq!(angle_closing(&read, open), Some(read.len() - 1), "{source}");
    }
}

#[test]
fn angle_closing_is_none_when_unclosed_or_not_at_an_angle() {
    for source in ["S<T", "S<(T>", "S<{ T >"] {
        let read = tokens(source).unwrap();
        assert_eq!(angle_closing(&read, 1), None, "{source}");
    }
    assert_eq!(angle_closing(&tokens("S<T>").unwrap(), 0), None);
}

#[test]
fn cfg_test_attribute_reads_exactly_cfg_test() {
    let read = |source: &str| cfg_test_attribute(&tokens(source).unwrap(), 0);
    assert_eq!(
        read("#[cfg(test)] mod tests;"),
        Some(CfgTest {
            inner: false,
            end: 7
        })
    );
    assert_eq!(
        read("#![cfg(test)]"),
        Some(CfgTest {
            inner: true,
            end: 8
        })
    );
    for source in ["#[r#cfg(test)]", "#[cfg(r#test)]"] {
        assert_eq!(
            read(source),
            Some(CfgTest {
                inner: false,
                end: 7
            }),
            "{source}"
        );
    }
    for source in [
        "#[cfg(any(test))]",
        "#[cfg(any(test, feature = \"x\"))]",
        "#[cfg(not(test))]",
        "#[cfg(test, x)]",
        "#[cfg(test)",
        "#[cfg_attr(test, x)]",
        "cfg(test)",
    ] {
        assert_eq!(read(source), None, "{source}");
    }
}

/// The tokens marked as following a literal, written out.
fn marked(read: &[Token]) -> Vec<String> {
    read.iter()
        .filter(|token| token.after_literal)
        .map(|token| match &token.kind {
            TokenKind::Ident(word) => word.clone(),
            TokenKind::Punct(c) => c.to_string(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn tokens_mark_the_token_after_every_literal() {
    let source = "f('a' < c, b\"x\" /* c */ | y, \"s\")";
    assert_eq!(marked(&tokens(source).unwrap()), ["<", "|", ")"]);
    // A kept string marks the token after it too, so a reader that drops
    // the string later still sees the mark.
    assert_eq!(
        marked(&tokens_with_strings(source).unwrap()),
        ["<", "|", ")"]
    );
}

#[test]
fn tokens_mark_a_raw_identifier_after_a_literal() {
    assert_eq!(marked(&tokens("m!('a' r#x)").unwrap()), ["x"]);
}

#[test]
fn closing_and_opening_refuse_crossed_delimiters_both_ways() {
    // Every delimiter kind's nesting is checked, not only the pair asked
    // for: a closer of another kind than the innermost open one ends the
    // walk.
    for source in ["( [ ) ]", "{ ) }", "( } )", "[ ( ] )"] {
        let read = tokens(source).unwrap();
        assert_eq!(closing(&read, 0), None, "{source}: forward");
        assert_eq!(opening(&read, read.len() - 1), None, "{source}: backward");
    }
    let read = tokens("( [ ) ]").unwrap();
    assert_eq!(closing(&read, 1), None);
    assert_eq!(opening(&read, 2), None);
}

#[test]
fn ends_arrow_needs_touching_characters() {
    // `b = "a" > "b"`: the dropped string leaves `=` and `>` apart in the
    // source, so the `>` is a comparison, through either reader.
    for read in [
        tokens("b = \"a\" > \"b\"").unwrap(),
        tokens_with_strings("b = \"a\" > \"b\"")
            .unwrap()
            .into_iter()
            .filter(|token| !matches!(token.kind, TokenKind::Str(_)))
            .collect(),
    ] {
        let at = nth_punct(&read, '>', 0);
        assert!(!ends_arrow(&read, at));
    }
    for (source, expected) in [("a = > b", false), ("a - > b", false), ("a -> b", true)] {
        let read = tokens(source).unwrap();
        assert_eq!(
            ends_arrow(&read, nth_punct(&read, '>', 0)),
            expected,
            "{source}"
        );
    }
}

#[test]
fn angle_closing_is_none_on_a_stray_closer() {
    for source in ["S<T)>", "S<T]>", "S<T}>"] {
        assert_eq!(angle_closing(&tokens(source).unwrap(), 1), None, "{source}");
    }
}

#[test]
fn matchers_visit_each_token_once() {
    let read = tokens("f(a, [b, {c}], (d)) <T, (U, V)>").unwrap();
    let before = super::steps();
    assert_eq!(closing(&read, 1), Some(15));
    // Each of the 15 tokens from `(` to `)` once: no fewer (a counter
    // that stopped counting), no more.
    let forward = super::steps() - before;
    assert_eq!(forward, 15, "{forward} steps");
    let before = super::steps();
    assert_eq!(opening(&read, 15), Some(1));
    assert_eq!(super::steps() - before, 15);
    let before = super::steps();
    assert_eq!(angle_closing(&read, 16), Some(read.len() - 1));
    // The angle's own walk, and once more for each group it skips.
    let angle = super::steps() - before;
    assert!(
        read.len() - 16 <= angle && angle <= 2 * (read.len() - 16),
        "{angle} steps"
    );
}

#[test]
fn spelled_tokens_preserve_literals_raw_names_and_lifetimes_without_comments() {
    let source = r##"r#fn 'life /* gap */ 'é' '\n' b'Z' b"a" c"b" r#"c"# cr"d" br"e" "f""##;
    let (tokens, text) = super::spelled_tokens(source).unwrap();
    assert_eq!(
        text,
        [
            "r#fn", "'life", "'é'", "'\\n'", "b'Z'", "b\"a\"", "c\"b\"", "r#\"c\"#", "cr\"d\"",
            "br\"e\"", "\"f\""
        ]
    );
    assert_eq!(tokens.len(), text.len());
    assert_eq!(
        tokens[2].start,
        source.chars().position(|c| c == 'é').unwrap() - 1
    );
}

#[test]
fn opening_comments_keep_only_whole_comments_before_the_first_token() {
    let source = "\u{feff}// α\r\n\n /* a /* b */ c */\n//! docs\nfn f() {} // late";
    assert_eq!(
        super::opening_comments(source).unwrap(),
        ["// α\r", "/* a /* b */ c */", "//! docs"]
    );
    let (read, spelling) = super::spelled_tokens(source).unwrap();
    assert_eq!(spelling, ["fn", "f", "(", ")", "{", "}"]);
    assert_eq!(read, tokens(source).unwrap());
    assert_eq!(read[0].line, 5);
}

#[test]
fn opening_comments_stop_even_at_a_literal_the_token_reader_drops() {
    for first in ["\"\"", "b\"\"", "'a'", "r#\"// inside\"#", "#[test]", "/"] {
        let source = format!("// first\n{first}\n// late");
        assert_eq!(
            super::opening_comments(&source).unwrap(),
            ["// first"],
            "{first}"
        );
    }
}

#[test]
fn opening_comments_refuse_an_unterminated_block_at_its_opening_line() {
    assert_eq!(
        super::opening_comments("// first\n/* open /* nested */"),
        Err(LexError {
            line: 2,
            reason: "unterminated block comment"
        })
    );
}
