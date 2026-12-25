// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The public report's item identities, declarations and change classifications.

use super::{Sources, compare};

fn rows(before: &str, after: &str) -> Vec<String> {
    let source = |s: &str| Sources::from([("lib.rs".to_owned(), s.to_owned())]);
    compare(
        &source(before),
        &source(after),
        &["lib.rs".to_owned()].into(),
    )
    .unwrap()
    .lines()
    .filter(|line| !line.starts_with([' ', '#']))
    .map(|line| line.split('\t').take(3).collect::<Vec<_>>().join(" "))
    .collect()
}

#[test]
fn report_reads_qualified_methods_nested_functions_and_declarations() {
    let source = r#"trait Send { fn needed(&self); fn defaulted() {} }
impl Send for Port { fn needed(&self) {} }
impl Port { pub(crate) const unsafe extern "C" fn set<T: Fn()>(arg: T) where T: Copy { fn nested() {} } }
mod api { unsafe extern "C" { safe fn fetch(x: i32); } }
type Mapper = fn(u8) -> u8;"#;
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 Send defaulted fn",
            "declaration lib.rs:1 Send needed fn",
            "added lib.rs:2 impl(Send,for,Port) needed fn",
            "added lib.rs:3 impl(Port)::set nested fn",
            "added lib.rs:3 impl(Port) set fn",
            "declaration lib.rs:4 api::extern fetch fn",
            "added lib.rs:5 - Mapper type",
        ]
    );
}

#[test]
fn report_compares_every_declaration_part_and_literal_spelling() {
    let old = "pub const fn parse<'a, T>(v: &'a T) -> u8 where T: Copy { let x = 'a'; 1 }";
    for (from, to) in [
        ("pub ", "pub(crate) "),
        ("const ", ""),
        ("T>", "T: Eq>"),
        ("v:", "x:"),
        ("u8", "u16"),
        ("Copy", "Clone"),
        ("'a'", "'b'"),
        ("'a T", "'b T"),
        ("1", "2"),
    ] {
        assert_eq!(
            rows(old, &old.replace(from, to)),
            ["changed lib.rs:1 - parse fn"],
            "{from}"
        );
    }
    for (a, b) in [
        (r#"r"\n""#, r#""\n""#),
        ("b'a'", "b'b'"),
        ("br\"a\"", "b\"b\""),
        ("c\"a\"", "c\"b\""),
    ] {
        assert_eq!(
            rows(&old.replace("'a'", a), &old.replace("'a'", b)),
            ["changed lib.rs:1 - parse fn"]
        );
    }
}

#[test]
fn report_lists_an_edit_to_an_attributed_closure_in_its_function() {
    let source = "fn encode_message() {
    #[cfg(test)]
    let observe_wipe = |len_before, bytes: &[u8], capacity| {
        observe(len_before, bytes, capacity);
    };
}";
    assert_eq!(
        rows(source, &source.replace("observe(", "record(")),
        [
            "changed lib.rs:1 - encode_message fn",
            "changed lib.rs:3 encode_message observe_wipe closure",
        ]
    );
}

#[test]
fn report_includes_both_outer_attributes_in_the_closure_declaration() {
    let source = "fn run() {
    #[cfg(test)]
    #[allow(unused)]
    let measure = |input| size(input);
}";
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 - run fn",
            "added lib.rs:4 run measure closure"
        ]
    );
    assert_eq!(
        rows(source, &source.replace("cfg(test)", "cfg(unix)")),
        [
            "changed lib.rs:1 - run fn",
            "changed lib.rs:4 run measure closure"
        ]
    );
}

#[test]
fn report_lists_ref_and_ref_mut_closure_bindings() {
    let source = "fn run() {
    let ref rf = |x: u8| x;
    let ref mut mf = |y: u8| y;
}";
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 - run fn",
            "added lib.rs:2 run rf closure",
            "added lib.rs:3 run mf closure",
        ]
    );
}

#[test]
fn report_keeps_same_line_closures_distinct_and_sorted_by_name() {
    let source = "fn host(){ let same = || 1; let same = move || 2; let abc: fn() = || {}; }";
    let sources = Sources::from([("a.rs".into(), source.into())]);
    let out = compare(
        &Sources::new(),
        &sources,
        &sources.keys().cloned().collect(),
    )
    .unwrap();
    let entries: Vec<_> = out
        .lines()
        .filter(|line| line.starts_with("added"))
        .map(|line| line.split('\t').take(4).collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(
        entries,
        [
            "added a.rs:1 host abc closure 50..72",
            "added a.rs:1 - host fn 0..74",
            "added a.rs:1 host same closure 11..27",
            "added a.rs:1 host same closure 28..49",
        ]
    );
}

#[test]
fn report_ignores_line_drift_but_finds_reordered_and_relocated_functions() {
    let old = "fn alpha() {}\nfn beta() {}\nfn gamma() {}";
    assert_eq!(
        rows(
            old,
            "\n// shift\nfn alpha() {}\nfn beta() {}\nfn gamma() {}"
        ),
        ["manual lib.rs"]
    );
    assert_eq!(
        rows(old, "fn beta() {}\nfn gamma() {}\nfn alpha() {}"),
        ["moved lib.rs:3 - alpha fn"]
    );
    assert_eq!(
        rows("mod a { fn f() {} }", "mod b { fn f() {} }"),
        ["moved lib.rs:1 b f fn"]
    );
}

#[test]
fn report_tracks_an_unchanged_function_across_an_edited_neighbour() {
    let old = "fn a() { x(); }\nfn b() { y(); }";
    let reordered = "fn b() { y(); }\nfn a() { z(); }";
    assert_eq!(
        rows(old, reordered),
        ["moved lib.rs:1 - b fn", "changed lib.rs:2 - a fn"]
    );
    assert_eq!(
        rows(reordered, old),
        ["changed lib.rs:1 - a fn", "moved lib.rs:2 - b fn"]
    );
    assert_eq!(
        rows(old, "fn a() {\n z();\n}\nfn b() { y(); }"),
        ["changed lib.rs:1 - a fn"]
    );
}

#[test]
fn report_rejects_partial_parse_and_delimiter_mismatch() {
    for bad in [
        "fn ok() {} fn missing()",
        "fn ok() {} fn broken() { (] }",
        "fn broken() { let f = || 42 }",
        "fn broken() { discard! {} if c { let f = || 42 } }",
        "fn broken() { if !({ let f = || 42 }) {} }",
    ] {
        let sources = Sources::from([("broken.rs".into(), bad.into())]);
        let error = compare(
            &Sources::new(),
            &sources,
            &sources.keys().cloned().collect(),
        )
        .unwrap_err();
        assert!(
            matches!(error,crate::Error::Rules { check: "reuse-report", ref violations } if violations.iter().any(|detail| detail.contains("broken.rs:1"))),
            "{error}"
        );
    }
}

#[test]
fn report_skips_macro_metavariables_but_reads_written_items() {
    let source =
        "macro_rules! generate { ($type:ty) => { impl Handler for $type { fn convert() {} } } }";
    assert_eq!(
        rows("", source),
        ["added lib.rs:1 generate!::impl(Handler,for,$,type) convert fn"]
    );
}

#[test]
fn report_skips_a_let_fragment_in_a_macro_invocation() {
    let source = "macro_rules! discard { ($($t:tt)*) => {} }
discard! { let f = || 42 }
fn kept() {}";
    assert_eq!(rows("", source), ["added lib.rs:3 - kept fn"]);
}

#[test]
fn report_skips_a_let_fragment_in_a_block_inside_a_braced_macro() {
    let source = "macro_rules! discard { ($($t:tt)*) => {} }
fn run() { discard! { if c { let f = || 42 } } }";
    assert_eq!(rows("", source), ["added lib.rs:2 - run fn"]);
}

#[test]
fn report_skips_a_let_fragment_in_a_block_inside_a_parenthesized_macro() {
    let source = "fn run() { discard!({ let f = || 42 }); }";
    assert_eq!(rows("", source), ["added lib.rs:1 - run fn"]);
}

#[test]
fn report_keeps_the_binding_after_a_deeply_nested_macro_fragment() {
    let source = "fn run() { discard![{ [({ let f = || 42 })] }]; let g = || 9; }";
    assert_eq!(
        rows("", source),
        ["added lib.rs:1 run g closure", "added lib.rs:1 - run fn"]
    );
}

#[test]
fn report_skips_a_let_fragment_in_a_macro_template() {
    let source = "macro_rules! example { () => { let f = || 42 }; (x) => { let g = || 9; } }
fn kept() {}";
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 example! g closure",
            "added lib.rs:2 - kept fn"
        ]
    );
}

#[test]
fn report_skips_a_closure_operand_of_if_let() {
    let source = "fn run() { if let f = || 42 { f(); } }";
    assert_eq!(rows("", source), ["added lib.rs:1 - run fn"]);
}

#[test]
fn report_skips_a_closure_operand_of_a_let_chain() {
    let source = "fn run(ready: bool) { if ready && let f = || 42 { f(); } }";
    assert_eq!(rows("", source), ["added lib.rs:1 - run fn"]);
}

#[test]
fn report_keeps_the_binding_after_a_conditional_let() {
    for condition in ["let f = || 42", "ready && let f = || 42"] {
        let followed = format!("fn run(ready: bool) {{ if {condition} {{ f(); }} let g = || 9; }}");
        assert_eq!(
            rows("", &followed),
            ["added lib.rs:1 run g closure", "added lib.rs:1 - run fn"]
        );
    }
}

#[test]
fn report_keeps_the_binding_after_a_macro_fragment() {
    let source = "fn run() { discard! { let f = || 42 } let g = || 9; }";
    assert_eq!(
        rows("", source),
        ["added lib.rs:1 run g closure", "added lib.rs:1 - run fn"]
    );
}

#[test]
fn report_matches_unchanged_type_tokens_with_only_the_name_removed() {
    let before = "pub struct Empty;\nstruct Hidden;\nstruct Marked(u8);";
    let after = format!("{before}\npub struct Other;\nstruct Private(u8);");
    let result = compare(
        &Sources::from([("lib.rs".into(), before.into())]),
        &Sources::from([("lib.rs".into(), after)]),
        &["lib.rs".to_owned()].into(),
    )
    .unwrap();
    let hits: Vec<_> = result
        .lines()
        .filter(|line| line.starts_with("  "))
        .map(|line| line.split('\t').nth(1).unwrap())
        .collect();
    assert_eq!(hits, ["lib.rs:1 - Empty", "lib.rs:3 - Marked"]);
}

#[test]
fn report_keeps_short_and_long_items_with_different_bodies_below_the_floor() {
    let before = "fn helper(x: u32) { print(x); }\n";
    let after = format!("{before}fn routine() {{ let value = start(); print(value); other(); }}");
    let result = compare(
        &Sources::from([("lib.rs".into(), before.into())]),
        &Sources::from([("lib.rs".into(), after)]),
        &["lib.rs".to_owned()].into(),
    )
    .unwrap();
    assert_eq!(
        result.lines().filter(|line| line.starts_with("  ")).count(),
        0
    );
}

#[test]
fn report_preserves_macro_parameter_names_for_types_and_functions() {
    let source = "macro_rules! family { ($name:ident) => { pub(crate) struct $name { value: u8 } union $name { value: u8 } fn $name() {} } }";
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 family! $name struct",
            "added lib.rs:1 family! $name union",
            "added lib.rs:1 family! $name fn"
        ]
    );
}

#[test]
fn report_keeps_a_copy_new_when_the_original_is_edited_in_place() {
    let old = "fn record(rows: &[Row]) { save(rows); }";
    let before = Sources::from([("old.rs".into(), old.into())]);
    let after = Sources::from([
        ("old.rs".into(), old.replace("Row", "New")),
        ("copy.rs".into(), old.into()),
    ]);
    let text = compare(&before, &after, &after.keys().cloned().collect()).unwrap();
    let rows: Vec<_> = text
        .lines()
        .filter(|s| !s.starts_with('#'))
        .map(|s| s.split('\t').take(2).collect::<Vec<_>>())
        .collect();
    assert_eq!(
        rows,
        [
            ["added", "copy.rs:1 - record"],
            ["  100", "old.rs:1 - record"],
            ["changed", "old.rs:1 - record"],
            ["  100", "copy.rs:1 - record"]
        ]
    );
}

const TYPED_CLOSURE: &str =
    "fn run() -> Buffer<{ N + 1 }> { fn local() {} let map: fn(u8) -> u8 = (|x| x); }";

#[test]
fn report_reads_nested_functions_inside_const_generic_arguments_and_typed_closures() {
    assert_eq!(
        rows("", TYPED_CLOSURE),
        [
            "added lib.rs:1 run local fn",
            "added lib.rs:1 run map closure",
            "added lib.rs:1 - run fn",
        ]
    );
}

#[track_caller]
fn assert_closure_body_match(original: &str, copy: &str, name: &str, expected: &str) {
    let before = Sources::from([("lib.rs".into(), original.into())]);
    let mut after = before.clone();
    after.insert("copy.rs".into(), copy.into());
    let text = compare(&before, &after, &["copy.rs".into()].into()).unwrap();
    let mut lines = text.lines();
    let site = format!(" run {name}\tclosure\t");
    assert!(lines.any(|line| line.contains(&site)));
    assert_eq!(
        lines
            .next()
            .and_then(|line| line.split_once("\tclosure\t"))
            .map(|(hit, _)| hit),
        Some(expected)
    );
}

#[test]
fn report_matches_a_parenthesized_closure_by_body_alone() {
    assert_closure_body_match(
        "fn source() { let other = |n| n; }",
        TYPED_CLOSURE,
        "map",
        "  60\tlib.rs:1 source other",
    );
}

#[test]
fn report_matches_closures_with_renamed_mut_and_ref_parameters() {
    assert_closure_body_match(
        "fn source() { let sum = |mut a: u8, ref b| a + *b; }",
        "fn run() { let compute = |mut n: u8, ref m| n + *m; }",
        "compute",
        "  60\tlib.rs:1 source sum",
    );
}

#[test]
fn report_normalizes_only_bound_names_in_destructured_parameters() {
    let params = "(ref a, [mut b, c]): (u8, [u8; 2]), Point { left: x, right }: Point";
    let body = "visit(a, b, c, x, right, Point, left, u8)";
    let source =
        format!("fn apply({params}) {{ {body} }} fn run() {{ let map = |{params}| {body}; }}");
    let entries = super::items::read("lib.rs", &source, None).unwrap();
    for name in ["map", "apply"] {
        let entry = entries.iter().find(|e| e.site.name == name).unwrap();
        assert_eq!(
            entry.signals.body,
            [
                "visit", "(", "_", ",", "_", ",", "_", ",", "_", ",", "_", ",", "Point", ",",
                "left", ",", "u8", ")"
            ],
            "{name}"
        );
    }
}

#[test]
fn report_legend_limits_local_normalization_to_names_after_let_or_let_mut() {
    assert!(super::score::legend().contains(
        "Bodies normalize parameter bindings (including simple destructuring) and names immediately after let or let mut."
    ));
}

#[test]
fn report_accepts_a_macro_invocation_named_union() {
    let source = "macro_rules! union { ($($t:tt)*) => {}; }
union! { anything here }";
    assert_eq!(rows("", source), ["manual lib.rs"]);
}

#[test]
fn report_reads_past_a_macro_call_by_its_global_path() {
    let source = "#[cfg(not(debug_assertions))]
::core::compile_error!(\"refused\");
fn after() {}";
    assert_eq!(rows("", source), ["added lib.rs:3 - after fn"]);
    // Nothing else starts so.
    let source = |text: &str| Sources::from([("lib.rs".to_owned(), text.to_owned())]);
    let changed = ["lib.rs".to_owned()].into();
    let refused = compare(&source(""), &source("::fn after() {}"), &changed).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("lib.rs:1: cannot read Rust item")
    );
}

#[test]
fn report_lists_unions_at_file_and_block_scope() {
    let source = "pub union U { a: u8, b: u16 }
fn run() { let union = 1; union Local { value: u8 } }";
    assert_eq!(
        rows("", source),
        [
            "added lib.rs:1 - U union",
            "added lib.rs:2 run Local union",
            "added lib.rs:2 - run fn",
        ]
    );
}

#[test]
fn report_compares_nonfunction_definitions_and_skips_associated_declarations() {
    let before = "trait T { type Output; const BOUND: u8; }\nconst C: char = 'a';\nstatic S: i32 = 8;\nstruct Value(u8);\nenum Case { A }\ntype Key = u32;\nfn host() { let read = || 1; }";
    let after = before
        .replace("Output", "Result")
        .replace("BOUND", "LIMIT")
        .replace("'a'", "'b'")
        .replace("= 8", "= 9")
        .replace("Value(u8)", "Value(i8)")
        .replace("{ A }", "{ B }")
        .replace("u32", "u64")
        .replace("|| 1", "|| 2");
    assert_eq!(
        rows(before, &after),
        [
            "removed lib.rs:1 T BOUND const",
            "declaration lib.rs:1 T LIMIT const",
            "removed lib.rs:1 T Output type",
            "declaration lib.rs:1 T Result type",
            "changed lib.rs:2 - C const",
            "changed lib.rs:3 - S static",
            "changed lib.rs:4 - Value struct",
            "changed lib.rs:5 - Case enum",
            "changed lib.rs:6 - Key type",
            "changed lib.rs:7 - host fn",
            "changed lib.rs:7 host read closure"
        ]
    );
}

#[test]
fn report_records_negative_and_positive_value_matches_for_statics_and_constants() {
    let before = Sources::from([(
        "base.rs".into(),
        "const COUNT: u32=1_024; static ORIGIN:u32=55;".into(),
    )]);
    let mut after = before.clone();
    after.insert(
        "new.rs".into(),
        "const SIZE: u32=0x400;\nstatic MIRROR:u32=55;\nstatic UNRELATED:u32=54;".into(),
    );
    let text = compare(&before, &after, &["new.rs".into()].into()).unwrap();
    let pairs: Vec<_> = text
        .lines()
        .filter(|line| line.starts_with("  "))
        .map(|line| line.split('\t').nth(1).unwrap())
        .collect();
    assert_eq!(pairs, ["base.rs:1 - COUNT", "base.rs:1 - ORIGIN"]);
}

#[test]
fn report_preserves_one_row_per_site_for_whitespace_in_impl_constants() {
    let source = "impl Flag<' '> { fn ready() {} }";
    assert_eq!(
        rows("", source),
        ["added lib.rs:1 impl(Flag,<,'%20',>) ready fn"]
    );
}

#[test]
fn report_scores_a_repeated_condition_in_otherwise_different_bodies() {
    let before = Sources::from([(
        "lib.rs".into(),
        "fn start(peer: Peer) { let ch = open(); if peer.online() && peer.ready() { ch.send(); } }"
            .into(),
    )]);
    let mut after = before.clone();
    after.insert("tests.rs".into(),"fn prepare(node: Node) { reset(); if node.online() && node.ready() { advance(); } finish(); }".into());
    let text = compare(&before, &after, &["tests.rs".into()].into()).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("  "))
            .map(|line| line.split('\t').nth(1).unwrap())
            .collect::<Vec<_>>(),
        ["lib.rs:1 - start"]
    );
}

#[test]
fn report_matches_an_equal_value_across_const_and_static() {
    let before = Sources::from([("lib.rs".into(), "static HEADING: &str = \"title\";".into())]);
    let mut after = before.clone();
    after.insert("tests.rs".into(), "const LABEL: &str = \"title\";".into());
    let text = compare(&before, &after, &["tests.rs".into()].into()).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("  "))
            .map(|line| line.split('\t').nth(1).unwrap())
            .collect::<Vec<_>>(),
        ["lib.rs:1 - HEADING"]
    );
}

#[test]
fn worktree_tracks_edited_methods_and_closures_without_self_calls_or_bindings() {
    let before = "impl A { fn apply(&self) { self.apply(); old(); } }
fn outer() { let mut visit = || old(); visit(); }
fn unused() { old(); }
";
    let after = before.replace("old", "new");
    let other = "fn invoke(a: A) { a.apply(); }
fn quiet(apply: u8) { let unused = 1; }
impl B { fn apply(&self) { self.apply(); new(); } }
";
    let sources = |text: &str| {
        Sources::from([
            ("a.rs".into(), text.to_owned()),
            ("b.rs".into(), other.to_owned()),
        ])
    };
    let report = super::Inventory::read(
        &sources(before),
        &sources(&after),
        &["a.rs".into()].into(),
        true,
    )
    .unwrap()
    .rows()
    .unwrap();
    let warnings: Vec<_> = report
        .text
        .lines()
        .filter(|line| line.starts_with("# caller ") || line.starts_with("# strong "))
        .collect();
    assert_eq!(
        warnings,
        [
            "# caller a.rs:1 impl(A) apply fn 9..49 <- b.rs:1 in - invoke fn 0..30",
            "# caller a.rs:1 impl(A) apply fn 9..49 <- b.rs:3 in impl(B) apply fn 80..120",
            "# caller a.rs:2 - outer fn 52..101 <- no written references found",
            "# caller a.rs:2 outer visit closure 65..90 <- a.rs:2 in - outer fn 52..101",
            "# caller a.rs:3 - unused fn 102..124 <- no written references found",
            "# strong a.rs:1 impl(A) apply fn 9..49 -> 140 b.rs:3 impl(B) apply fn 80..120",
        ]
    );
}
