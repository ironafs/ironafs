// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Integer, Literal, Operand, Values, indices};
use crate::abi::DataModel;
use crate::rust_source::tokens_with_strings;
use std::collections::BTreeSet;
use std::fmt::Write;

#[test]
fn selectors_every_and_after_expand_actual_indices() {
    let every = Operand::Name("every".to_owned());
    let after = Operand::Clause(super::Clause {
        name: "after".to_owned(),
        operands: vec![Operand::Number(0)],
    });
    assert_eq!(indices(Some(&every), 4), Some(0..4));
    assert_eq!(indices(Some(&after), 4), Some(1..4));
    assert_eq!(indices(Some(&after), 1), None);
    assert_eq!(indices(Some(&every), 0), None);
    assert_eq!(indices(Some(&Operand::Number(u64::MAX)), 4), None);
}

#[test]
fn literal_signed_endpoint_and_target_width_are_checked() {
    let scalar = Integer::of("core::ffi::c_long", DataModel::Lp64).unwrap();
    let narrower = Integer::of("core::ffi::c_long", DataModel::Llp64).unwrap();
    let tokens = tokens_with_strings("-0x8000_0000_0000_0000i64").unwrap();
    let literal = Literal::read(&tokens).unwrap();
    assert_eq!(literal.value(scalar), Some(i128::from(i64::MIN)));
    assert_eq!(literal.value(narrower), None);
    assert!(Integer::of("core::ffi::c_char", DataModel::Lp64).is_none());
}

#[test]
fn literal_refuses_a_dropped_literal_before_the_minus() {
    let tokens = tokens_with_strings("b\"x\" -1i32").unwrap();
    assert!(Literal::read(&tokens).is_none());
}

#[test]
fn constant_evaluation_reuses_a_deep_wide_chain() {
    let mut source = "const C0: i32 = 1;\n".to_owned();
    for level in 1..=14 {
        let previous = format!("C{}", level - 1);
        let terms = [previous.as_str(); 8].join(" | ");
        writeln!(source, "const C{level}: i32 = {terms};").unwrap();
    }
    let file = super::CrateFile::read("src/site.rs".into(), &source).unwrap();
    with_reader(&file, |reader| {
        let resolved = reader.modules.resolve("C14", &file.path).unwrap();
        assert_eq!(
            reader.constant(&resolved, 0),
            Some((super::Type::Named("i32".to_owned()), Ok(1)))
        );
    });
}

#[test]
fn value_set_when_narrowed_keeps_noncontiguous_members() {
    let mut values = Values::Set(BTreeSet::from([1, 3, 6]));
    assert!(values.narrow(2, 6));
    assert!(values.included_in(&BTreeSet::from([3, 6])));
    assert!(!values.contains(4));
    assert!(!values.narrow(4, 5));
}

#[test]
fn call_trailing_dropped_literal_preserves_its_operand_position() {
    let file = super::CrateFile::read(
        "src/site.rs".into(),
        r#"
fn site() {
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe { f(2i32, b'x') };
}
"#,
    )
    .unwrap();
    let site = file.scan.sites.first().unwrap();
    let span = site.call.as_ref().unwrap();
    assert_eq!(span.arguments.len(), 2);
    let function = super::enclosing(&file, site.at).unwrap();
    let call = super::Call::read(&file, function, site.at, span).unwrap();
    let fault = with_reader(&file, |reader| {
        reader.atom(&call, span.arguments[1], false).err().unwrap()
    });
    assert_eq!(fault.reason, super::OPERAND_FORM);
}

#[test]
fn local_initializer_refuses_a_dropped_literal_before_the_semicolon() {
    dropped_literal_is_refused("", "", r#"let x: i32 = 1 b"x";"#, "x", "eq", 1);
}

#[test]
fn constant_refuses_a_dropped_literal_before_or() {
    dropped_literal_is_refused(r#"const C: i32 = 1 b"x" | 2;"#, "", "", "C", "eq", 3);
}

#[test]
fn refusal_refuses_a_dropped_literal_before_the_block() {
    dropped_literal_is_refused(
        "",
        "input: i32",
        r#"let x: i32 = identity(input); if x < 0 b"x" { return 1; }"#,
        "x",
        "at_least",
        0,
    );
}

#[test]
fn enum_match_refuses_a_dropped_literal_before_the_comma() {
    dropped_literal_is_refused(
        "enum Pick { One, Two }",
        "pick: Pick",
        r#"let x: i32 = match pick { Pick::One => 1 b"x", Pick::Two => 2, };"#,
        "x",
        "at_least",
        1,
    );
}

#[test]
fn local_match_with_string_or_pattern_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            "",
            "s: &str",
            r#"let x: i32 = match s { "a" | "b" => 1, _ => 2 };"#,
            "x",
            "at_least",
            1,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn local_matches_with_byte_string_or_pattern_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            "",
            "s: &[u8; 1]",
            r#"let x: i32 = matches!(s, b"a" | b"b") as i32;"#,
            "x",
            "at_least",
            0,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn constant_matches_with_byte_string_or_pattern_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            r#"const C: i32 = matches!(b"a", b"a" | b"b") as i32;"#,
            "",
            "",
            "C",
            "eq",
            1,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn enum_match_with_string_guard_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            "enum Pick { One, Two }",
            "pick: Pick, s: &str",
            r#"let x: i32 = match pick { Pick::One if s == "a" => 1, _ => 2 };"#,
            "x",
            "at_least",
            1,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn enum_match_with_an_unread_arm_value_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            r"
enum Pick { One, Two }
struct Offset;
impl core::ops::Add<&str> for Offset {
    type Output = i32;
    fn add(self, _: &str) -> i32 { 1 }
}
",
            "pick: Pick",
            r#"let x: i32 = match pick { Pick::One => Offset + "a", Pick::Two => 2 };"#,
            "x",
            "at_least",
            1,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn constant_or_with_a_dropped_literal_before_the_right_atom_has_no_value_proof() {
    assert_eq!(
        check_fixture_operand(
            r#"const VALUE: i32 = 2; const C: i32 = 1 | b"x" VALUE;"#,
            "",
            "",
            "C",
            "eq",
            3,
        ),
        Err(super::VALUE_PROOF),
    );
}

#[test]
fn refusal_with_a_dropped_literal_before_the_bound_rejects_the_local_use() {
    assert_eq!(
        check_fixture_operand(
            "const MIN: i32 = 0;",
            "input: i32",
            r#"let x: i32 = identity(input); if x < b"x" MIN { return 1; }"#,
            "x",
            "at_least",
            0,
        ),
        Err(super::LOCAL_USE),
    );
}

#[track_caller]
fn dropped_literal_is_refused(
    items: &str,
    parameters: &str,
    body: &str,
    operand: &str,
    predicate: &str,
    limit: u64,
) {
    assert_eq!(
        check_fixture_operand(items, parameters, body, operand, predicate, limit),
        Err(super::OPERAND_FORM),
    );
}

#[track_caller]
fn check_fixture_operand(
    items: &str,
    parameters: &str,
    body: &str,
    operand: &str,
    predicate: &str,
    limit: u64,
) -> Result<(), &'static str> {
    let source = format!(
        r#"
{items}
fn site({parameters}) -> i32 {{
    {body}
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe {{ f({operand}) }};
    0
}}
"#,
    );
    let file = super::CrateFile::read("src/lib.rs".into(), &source).unwrap();
    let clause = super::Clause {
        name: "arg".to_owned(),
        operands: vec![
            Operand::Name("f".to_owned()),
            Operand::Number(0),
            Operand::Clause(super::Clause {
                name: predicate.to_owned(),
                operands: vec![Operand::Number(limit)],
            }),
        ],
    };
    check_operand(&file, &clause)
}

#[test]
fn binding_walk_when_patterns_and_closures_rebind_records_each_name() {
    let source = r#"
fn site() {
    let length: i32 = 1;
    for length in [2] { f(length); }
    f(|length| g(length));
    match choice { length => f(length), }
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe { f(length) };
}
"#;
    let file = super::CrateFile::read("src/site.rs".into(), source).unwrap();
    let site = file.scan.sites.first().unwrap();
    let function = super::enclosing(&file, site.at).unwrap();
    let call = super::Call::read(&file, function, site.at, site.call.as_ref().unwrap()).unwrap();
    let lines: Vec<_> = call
        .bindings("length")
        .iter()
        .map(|at| file.tokens[*at].line)
        .collect();
    assert_eq!(lines, [3, 4, 5, 6]);
}

#[test]
fn refusal_endpoints_one_step_outside_fail_the_bound() {
    for (lower, upper, predicate, limit) in
        [("-2", "257", "at_least", 0), ("-1", "258", "at_most", 256)]
    {
        let file = super::CrateFile::read(
            "src/site.rs".into(),
            &format!(
                r#"
fn site(input: i32) -> i32 {{
    let length: i32 = identity(input);
    if length <= {lower} || length >= {upper} {{ return 1; }}
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe {{ f(length) }};
    0
}}
"#,
            ),
        )
        .unwrap();
        let clause = super::Clause {
            name: "arg".to_owned(),
            operands: vec![
                Operand::Name("f".to_owned()),
                Operand::Number(0),
                Operand::Clause(super::Clause {
                    name: predicate.to_owned(),
                    operands: vec![Operand::Number(limit)],
                }),
            ],
        };
        assert_eq!(check_operand(&file, &clause), Err(super::PARTIAL_PREDICATE));
    }
}

#[test]
fn operand_type_same_width_primitive_fails_the_ffi_endpoint() {
    let file = super::CrateFile::read(
        "src/site.rs".into(),
        r#"
fn site() {
    let number: i64 = 46;
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe { f(number) };
}
"#,
    )
    .unwrap();
    let clause = super::Clause {
        name: "operand_type".to_owned(),
        operands: vec![
            Operand::Name("f".to_owned()),
            Operand::Number(0),
            Operand::Name("core::ffi::c_long".to_owned()),
        ],
    };
    assert_eq!(check_operand(&file, &clause), Err(super::PREDICATE));
}

#[track_caller]
fn check_operand(file: &super::CrateFile, clause: &super::Clause) -> Result<(), &'static str> {
    let site = file.scan.sites.first().unwrap();
    let span = site.call.as_ref().unwrap();
    let function = super::enclosing(file, site.at).unwrap();
    let call = super::Call::read(file, function, site.at, span).unwrap();
    with_reader(file, |reader| {
        let fact = reader
            .atom(&call, span.arguments[0], false)
            .map_err(|fault| fault.reason)?;
        if clause.name == "pointee" {
            let pointee = reader
                .pointee(&call, span.arguments[0].0, &fact.ty)
                .map_err(|fault| fault.reason)?;
            reader
                .meets_pointee(
                    &call,
                    span.arguments[0].0,
                    clause.clause_at(2).unwrap(),
                    &pointee,
                )
                .map_err(|fault| fault.reason)
        } else {
            reader.meets(file, clause, &fact)
        }
    })
}

fn with_reader<T>(file: &super::CrateFile, check: impl FnOnce(&super::Reader<'_, '_>) -> T) -> T {
    let code = crate::os::self_test::empty_fixture_code("site");
    let modules = super::Modules::new(
        "x86_64-unknown-linux-gnu",
        [(file.path.as_path(), &file.scan.facts, super::Class::Row)],
        BTreeSet::new(),
    );
    check(&super::Reader::new(
        "site",
        "x86_64-unknown-linux-gnu",
        &code,
        &[file],
        &modules,
    ))
}

#[test]
fn pointee_integer_cast_preserves_object_type_and_value() {
    let source = "
        let mut object: i32 = 12;
        let pointer: *mut core::ffi::c_void = (&raw mut object).cast();
    ";
    assert_eq!(
        check_pointee(source, "type", Operand::Name("i32".into())),
        Ok(())
    );
    assert_eq!(check_pointee(source, "eq", Operand::Number(12)), Ok(()));
}

#[test]
fn pointee_without_a_closed_borrow_fails_with_an_annotated_type() {
    for source in [
        "let pointer: *const i32 = core::ptr::null();",
        "let pointer: *const i32 = core::ptr::without_provenance(4);",
        "let object: i32 = 12; let pointer: *const i32 = (&raw const object).cast().cast();",
    ] {
        assert_eq!(
            check_pointee(source, "type", Operand::Name("i32".into())),
            Err("no admitted pointee provenance"),
        );
    }
}

#[test]
fn pointee_c_string_requires_the_complete_unescaped_ascii_literal() {
    for (init, expected) in [
        (r#"c"fuse".as_ptr()"#, Ok(())),
        (r#"c"fuse" /* source comment */ .as_ptr()"#, Ok(())),
        (
            r#"c"fu\x73e".as_ptr()"#,
            Err("no admitted pointee provenance"),
        ),
        (
            r#"cr"fuse".as_ptr()"#,
            Err("no admitted pointee provenance"),
        ),
        (
            r#"c"fuse\0tail".as_ptr()"#,
            Err("no admitted pointee provenance"),
        ),
        (
            r#"c"fuse".as_ptr().cast()"#,
            Err("no admitted pointee provenance"),
        ),
    ] {
        let source = format!("let pointer: *const core::ffi::c_char = {init};");
        assert_eq!(
            check_pointee(&source, "c_string", Operand::Text("fuse".into())),
            expected,
            "{init}",
        );
    }
}

fn check_pointee(body: &str, predicate: &str, value: Operand) -> Result<(), &'static str> {
    let source = format!(
        r#"
fn site() {{
    {body}
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe {{ f(pointer) }};
}}
"#,
    );
    let file = super::CrateFile::read("src/lib.rs".into(), &source).unwrap();
    let clause = super::Clause {
        name: "pointee".to_owned(),
        operands: vec![
            Operand::Name("f".to_owned()),
            Operand::Number(0),
            Operand::Clause(super::Clause {
                name: predicate.to_owned(),
                operands: vec![value],
            }),
        ],
    };
    check_operand(&file, &clause)
}

#[test]
fn pointee_selectors_report_each_selected_operand() {
    let file = super::CrateFile::read(
        "src/lib.rs".into(),
        r#"
fn site(first: &i32, second: &i32) {
    let p: *const i32 = first;
    let q: *const i32 = second;
    #[expect(unsafe_code, reason = "site")]
    let () = unsafe { f(p, q) };
}
"#,
    )
    .unwrap();
    let contract = super::Contract::read(
        &[
            "`targets(linux)`",
            "`decl(f)`, `pointee(f, every, type(i32))`, `pointee(f, after(0), type(i32))`",
            "`items(c_library)`",
            "`items(C, unsafe)`",
            "`call(f, 1)`",
        ]
        .map(str::to_owned),
    )
    .unwrap();
    let site = file.scan.sites.first().unwrap();
    let span = site.call.as_ref().unwrap();
    let function = super::enclosing(&file, site.at).unwrap();
    let call = super::Call::read(&file, function, site.at, span).unwrap();
    let clauses = contract
        .on(super::Column::Foreign, "x86_64-unknown-linux-gnu")
        .into_iter()
        .filter(|clause| clause.name == "pointee")
        .collect();
    let proved = with_reader(&file, |reader| {
        reader.prove_call(&call, clauses, "site", "f", |subject, clause, proof, at| {
            super::Record {
                row: "site".to_owned(),
                target: "x86_64-unknown-linux-gnu".to_owned(),
                function: "site".to_owned(),
                operation: "call f".to_owned(),
                ordinal: 1,
                subject,
                subject_name: None,
                clause,
                proof,
                location: file.location(at),
            }
        })
    })
    .unwrap();
    assert_eq!(
        proved
            .iter()
            .map(|record| (record.subject, record.clause.as_deref()))
            .collect::<Vec<_>>(),
        [
            (None, None),
            (Some(0), Some("pointee(f, every, type(i32))")),
            (Some(1), Some("pointee(f, every, type(i32))")),
            (Some(1), Some("pointee(f, after(0), type(i32))")),
        ]
    );
}
