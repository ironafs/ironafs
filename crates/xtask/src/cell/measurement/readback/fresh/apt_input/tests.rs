// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn include_scanner_requires_a_bounded_number_of_directives() {
    use std::fmt::Write;
    let mut input = String::new();
    for index in 0..256 {
        writeln!(input, "#include \"/etc/apt/item{index}\";").unwrap();
    }
    assert_eq!(includes(&input).unwrap().len(), 256);
    input.push_str("#include \"/etc/apt/excess\";\n");
    assert_eq!(includes(&input), Err(UNSAFE));
}

#[test]
fn apt_grammar_accepts_scalar_lists_comments_and_clear() {
    let config = concat!(
        "// site-wide setting\n",
        "Acquire::Languages \"none\"; // reviewed\n",
        "DPkg::Post-Invoke {\n",
        "    \"echo safe\";\n",
        "};\n",
        "#clear Acquire::Retries;\n",
        "#include \"/etc/apt/config-file\";\n",
    );
    assert_eq!(includes(config).unwrap(), ["etc/apt/config-file"]);
}

#[test]
fn quoted_values_require_horizontal_whitespace_after_the_key() {
    for text in [r#"Key"v";"#, r#"Dir::Et"c";"#] {
        assert_eq!(includes(text), Err(UNSAFE), "{text}");
    }
    assert_eq!(includes("Key\t\"v\";"), Ok(vec![]));
}

#[test]
fn slash_comments_refuse_block_comment_delimiters() {
    for prefix in ["", "Key \"v\"; ", "#include \"/etc/apt/reviewed\"; "] {
        for marker in ["/*", "*/"] {
            let text = format!("{prefix}// comment {marker}\n");
            assert_eq!(includes(&text), Err(UNSAFE), "{text:?}");
        }
    }
}

#[test]
#[ignore = "requires byte-exact APT inputs extracted from the pinned Debian layers"]
fn measured_apt_inputs_pass() {
    let fixtures = std::path::PathBuf::from(
        std::env::var_os("IRONAFS_APT_INPUT_FIXTURES").expect("APT fixture directory"),
    );
    for arch in ["amd64", "arm64"] {
        for name in [
            "01autoremove",
            "70debconf",
            "docker-autoremove-suggests",
            "docker-clean",
            "docker-gzip-indexes",
            "docker-no-languages",
        ] {
            let text = std::fs::read_to_string(fixtures.join(arch).join(name)).unwrap();
            assert_eq!(includes(&text), Ok(vec![]), "{arch}/{name}");
        }
    }
}

#[test]
fn whole_hash_comment_does_not_open_or_close_blocks() {
    let config = concat!(
        "# { top-level comment\n",
        "#\n",
        "APT {\n",
        "  # } inside a block\n",
        "  #\ta comment with an opening brace {\n",
        "  Acquire::Languages \"none\";\n",
        "};\n",
    );
    assert_eq!(includes(config), Ok(vec![]));
}

#[test]
fn split_scope_accepts_blank_and_comment_lines() {
    let config = "APT \t\n\t\n  # a comment with a brace {\n  // another }\n  {\nChild\n\t{ \"entry\"; };\n};\n";
    assert_eq!(includes(config), Ok(vec![]));
}

#[test]
fn split_scope_requires_an_immediate_brace_after_blank_and_comment_lines() {
    for (label, text) in [
        (
            "statement",
            "APT\n  # comment\nAcquire::Languages \"none\";\n{ Child \"entry\"; };\n",
        ),
        (
            "include",
            "APT\n#include \"/etc/apt/reviewed\";\n{ Child \"entry\"; };\n",
        ),
        (
            "clear",
            "APT\n#clear Acquire::Retries;\n{ Child \"entry\"; };\n",
        ),
        ("value", "APT\n\"value\";\n"),
        ("dangling", "APT\n# comment\n"),
        (
            "key after statement",
            "Acquire::Languages \"none\"; APT\n{ Child \"entry\"; };\n",
        ),
        (
            "key with trailing comment",
            "APT // comment\n{ Child \"entry\"; };\n",
        ),
        ("forbidden key", "Dir::Etc\n{ Child \"entry\"; };\n"),
        ("split Dir", "Dir\n{ Child \"entry\"; };\n"),
        (
            "nested split RootDir",
            "APT {\nRootDir\n{ Child \"entry\"; };\n};\n",
        ),
        ("key after opening", "APT { Child\n{ \"entry\"; };\n};\n"),
        (
            "key after split opening",
            "APT\n{ Child\n{ \"entry\"; };\n};\n",
        ),
        ("brace in comment", "APT\n# {\nChild \"entry\";\n};\n"),
        ("close before opening", "APT {\n Child\n};\n"),
        (
            "block comment",
            "APT\n/* comment */\n{ Child \"entry\"; };\n",
        ),
    ] {
        assert_eq!(includes(text), Err(UNSAFE), "{label}");
    }
}

#[test]
fn block_depth_is_bounded_with_same_and_split_lines() {
    for opener in ["Scope {\n", "Scope\n{\n"] {
        let at_limit = opener.repeat(MAX_DEPTH) + &"};\n".repeat(MAX_DEPTH);
        assert_eq!(includes(&at_limit), Ok(vec![]));
        let over_limit = opener.repeat(MAX_DEPTH + 1) + &"};\n".repeat(MAX_DEPTH + 1);
        assert_eq!(includes(&over_limit), Err(UNSAFE));
    }
}

#[test]
fn mixed_scope_openers_share_the_depth_limit() {
    let mixed = "Scope {\nScope\n{\n".repeat(8);
    let closed = "};\n".repeat(16);
    assert_eq!(includes(&format!("{mixed}{closed}")), Ok(vec![]));
    for (label, extra) in [("same", "Scope {\n"), ("split", "Scope\n{\n")] {
        assert_eq!(
            includes(&format!("{mixed}{extra}}};\n{closed}")),
            Err(UNSAFE),
            "{label}"
        );
    }
}

#[test]
fn hash_comments_do_not_hide_directives_or_extend_inline_syntax() {
    let checked = "# ordinary comment\n#include \"/etc/apt/reviewed\";\n";
    assert_eq!(includes(checked), Ok(vec!["etc/apt/reviewed"]));
    for (label, text) in [
        (
            "unquoted",
            "# ordinary comment\n#include /etc/apt/reviewed;\n",
        ),
        (
            "nested",
            "APT {\n# ordinary comment\n#include \"/etc/apt/reviewed\";\n};\n",
        ),
        ("no separator", "#include\"/etc/apt/reviewed\";\n"),
        ("wrong case", "#Include \"/etc/apt/reviewed\";\n"),
        (
            "directive with block comment",
            "#include/* note */ \"/etc/apt/reviewed\";\n",
        ),
        ("clear banned key", "#clear Dir::Etc;\n"),
        ("after statement", "APT::Quiet \"1\"; # comment\n"),
        ("after opening", "APT { # comment\n};\n"),
        (
            "after directive",
            "#include \"/etc/apt/reviewed\"; # comment\n",
        ),
    ] {
        assert_eq!(includes(text), Err(UNSAFE), "{label}");
    }
}

#[test]
fn only_unambiguous_hash_comments_are_skipped() {
    for (label, text) in [
        ("spliced include", "#/*x*/include \"/etc/apt/x\";\n"),
        ("attached path", "#include/x\n"),
        ("relative dot path", "#include./x;\n"),
        ("parent dot path", "#include../x;\n"),
        ("attached scope", "#clear::Dir;\n"),
        ("attached colon", "#clear:Dir;\n"),
        ("attached dash", "#clear-Dir::Etc;\n"),
        ("attached underscore", "#include_x\n"),
        ("spaced include", "# include \"x\";\n"),
        ("spaced clear", "# clear Dir::Etc;\n"),
        ("trimmed mixed case", "#\t  InClUdE \"x\";\n"),
        ("clear prefix", "# Clearwater note\n"),
        ("include prefix", "# included in the notes\n"),
        ("unknown word", "#x\n"),
        ("unknown statement", "#unknown; Dir::Etc \"/tmp/x\";\n"),
        ("block start", "# a /* b\n"),
        ("block end", "# a */ b\n"),
        ("cross-line key", "# /*\n# */ Dir::Etc \"/tmp/x\";\n"),
        (
            "cross-line include",
            "# /*\n# */ #include \"/etc/apt/x\";\n",
        ),
    ] {
        assert_eq!(includes(text), Err(UNSAFE), "{label}");
    }
}

#[test]
fn hash_directives_still_require_exact_top_level_syntax() {
    for (label, text) in [
        ("include slash comment", "#include//comment\n"),
        ("clear slash comment", "#clear//comment\n"),
        ("empty include", "#include\n"),
        ("empty clear", "#clear\n"),
        ("nested clear", "APT {\n#clear Acquire::Retries;\n};\n"),
        ("wrong-case clear", "#Clear Acquire::Retries;\n"),
        (
            "block comment after clear",
            "#clear/* note */ Acquire::Retries;\n",
        ),
        ("unseparated clear", "#clear\"Acquire::Retries\";\n"),
    ] {
        assert_eq!(includes(text), Err(UNSAFE), "{label}");
    }
}
