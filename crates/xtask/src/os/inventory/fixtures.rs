// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic inventory pairs for the inventory, source and ABI checks.

use std::path::Path;

use super::Inventory;
use crate::os::{self, CHECK, Violation, self_test::plant};
use crate::{Error, finding_lines, fixture};

pub(in crate::os) mod snapshot;

const SHARED_ADR: &str = include_str!("../../../tests/fixtures/os-inventory/shared.md");
const SHARED_COPY: &str = include_str!("../../../tests/fixtures/os-inventory/shared.json.in");
const HEADERS: &str = r#"["a.h", "b.h"]"#;
const HEADER_CELL: &str = "`a.h`, `b.h`";
const STAGED: &str = r#",
    "approved_headers": ["a.h", "b.h"]"#;
const CODE: &str = r#",
    "code": {
      "module": "fixture_shared",
      "headers": ["a.h", "b.h"],
      "extern_blocks": [{"abi": "C", "link": null, "items": [{"name": "fixture_call", "safe": false}]}],
      "blocks": [{"kind": "call", "operation": "fixture_call", "arguments": []}],
      "impls": [],
      "c_facts": {"structs": [], "constants": [], "aliases": []}
    }"#;
pub(in crate::os) const LINUX: &[&str] = &[
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];
pub(in crate::os) const MAC: &str = "aarch64-apple-darwin";
pub(in crate::os) const ID: &str = "fixture-shared";
const ROW: &str = "row 9002 (fixture-shared)";

#[derive(Clone)]
pub(crate) struct Pair {
    pub(crate) adr: String,
    pub(crate) copy: String,
}

impl Pair {
    /// Give the normal inventory loader the same two inputs on every path.
    pub(crate) fn write(&self, root: &Path) -> Result<(), Error> {
        fixture::write_file(&root.join(super::ADR), &self.adr)?;
        fixture::write_file(&root.join("crates/ironafs-os").join(os::SITES), &self.copy)
    }

    pub(in crate::os) fn read(
        &self,
        root: &Path,
    ) -> Result<Result<Inventory, Vec<Violation>>, Error> {
        self.write(root)?;
        os::read_inventory(root, &root.join("crates/ironafs-os"))
    }

    fn copy_edit(&self, case: &'static str, from: &str, to: &str) -> Result<Self, Error> {
        Ok(Self {
            adr: self.adr.clone(),
            copy: plant(&self.copy, from, to, case)?,
        })
    }

    fn both_edit(&self, case: &'static str, from: &str, to: &str) -> Result<Self, Error> {
        let mut pair = self.copy_edit(case, from, to)?;
        pair.adr = plant(&pair.adr, from, to, case)?;
        Ok(pair)
    }
}

/// A shared site set with the indicated targets implemented.
pub(in crate::os) fn shared(targets: &[&str], headers: bool) -> Result<Pair, Error> {
    let name = "the shared-site row";
    let (_, copy) = SHARED_COPY
        .split_once("\n\n")
        .ok_or(Error::UnexpectedOutput("shared inventory fixture"))?;
    let mut pair = Pair {
        adr: SHARED_ADR.to_owned(),
        copy: copy.to_owned(),
    };
    if !targets.is_empty() {
        pair.copy = plant(&pair.copy, STAGED, CODE, name)?;
    }
    for target in targets {
        pair.copy = plant(
            &pair.copy,
            &format!(r#""{target}": "approved""#),
            &format!(r#""{target}": "implemented""#),
            name,
        )?;
    }
    if !headers {
        pair.adr = plant(&pair.adr, HEADER_CELL, "`none`", name)?;
        pair.copy = if targets.is_empty() {
            plant(&pair.copy, STAGED, "", name)?
        } else {
            plant(&pair.copy, HEADERS, "[]", name)?
        };
    }
    Ok(pair)
}

pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) pair: Pair,
    pub(crate) expected: Vec<String>,
}

impl Case {
    fn new(
        name: &'static str,
        pair: Pair,
        expected: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name,
            pair,
            expected: expected.into_iter().map(Into::into).collect(),
        }
    }

    /// Drive the production reader and check every finding in diagnostic order.
    pub(in crate::os) fn check(&self, root: &Path) -> Result<(), Error> {
        match self.pair.read(root)? {
            Ok(_) if self.expected.is_empty() => Ok(()),
            Ok(_) => Err(Error::self_test(CHECK, self.name, Vec::new())),
            Err(found) if finding_lines(&found) == self.expected => Ok(()),
            Err(found) => Err(Error::self_test_findings(CHECK, self.name, &found)),
        }
    }
}

fn mismatch(field: &str, expected: &str, found: &str) -> String {
    format!(
        "sites.json {ROW} {field} differs from the ADR's Linux ABI headers: expected {expected}, found {found}"
    )
}

fn header_cases(staged: &Pair, implemented: &Pair, none: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    for (pair, field, plants) in [
        (
            staged,
            "approved_headers",
            [
                ("staged headers missing an element", r#"["a.h"]"#),
                (
                    "staged headers with extra element",
                    r#"["a.h", "b.h", "c.h"]"#,
                ),
                ("staged headers with a stale element", r#"["a.h", "c.h"]"#),
                ("staged headers with changed case", r#"["A.h", "b.h"]"#),
                ("staged headers out of order", r#"["b.h", "a.h"]"#),
            ],
        ),
        (
            implemented,
            "code.headers",
            [
                ("implemented headers missing an element", r#"["a.h"]"#),
                (
                    "implemented headers with an extra element",
                    r#"["a.h", "b.h", "c.h"]"#,
                ),
                (
                    "implemented headers with a stale element",
                    r#"["a.h", "c.h"]"#,
                ),
                ("implemented headers with changed case", r#"["A.h", "b.h"]"#),
                ("implemented headers out of order", r#"["b.h", "a.h"]"#),
            ],
        ),
    ] {
        for (name, value) in plants {
            cases.push(Case::new(
                name,
                pair.copy_edit(name, HEADERS, value)?,
                [mismatch(field, HEADERS, value)],
            ));
        }
    }
    let missing = "missing staged headers";
    cases.push(Case::new(
        missing,
        staged.copy_edit(missing, STAGED, "")?,
        [mismatch("approved_headers", HEADERS, "[]")],
    ));
    for (name, value, reasons) in [
        (
            "staged headers as an empty array",
            "[]",
            vec![
                mismatch("approved_headers", HEADERS, "[]"),
                format!("sites.json {ROW} approved_headers: expected a nonempty array"),
            ],
        ),
        (
            "staged headers with none as a name",
            r#"["none"]"#,
            vec![format!(
                "sites.json {ROW} approved_headers: invalid header name \"none\""
            )],
        ),
        (
            "staged headers as null",
            "null",
            vec![format!(
                "sites.json {ROW}: `approved_headers` is not an array"
            )],
        ),
        (
            "staged headers as an object",
            "{}",
            vec![format!(
                "sites.json {ROW}: `approved_headers` is not an array"
            )],
        ),
        (
            "staged headers with a non-string",
            "[0]",
            vec![format!(
                "sites.json {ROW}: `approved_headers` holds a non-string"
            )],
        ),
    ] {
        cases.push(Case::new(
            name,
            staged.copy_edit(name, HEADERS, value)?,
            reasons,
        ));
    }
    let name = "staged headers on a none row";
    cases.push(Case::new(name, none.copy_edit(name, "\n    }\n", &format!("\n    }}{STAGED}\n"))?, [
        format!("sites.json {ROW} approved_headers: forbidden when the ADR's Linux ABI headers say `none`"),
        mismatch("approved_headers", "[]", HEADERS),
    ]));
    Ok(cases)
}

fn representation_cases(
    staged: &Pair,
    implemented: &Pair,
    empty: &Pair,
) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    for (name, shell, reason) in [
        (
            "approved row with null code",
            r#", "code": null"#,
            "sites.json row 9002 (fixture-shared) code: forbidden on a wholly approved row",
        ),
        (
            "approved row with empty code",
            r#", "code": {}"#,
            "sites.json row 9002 (fixture-shared) code: forbidden on a wholly approved row",
        ),
        (
            "approved row with headers-only code",
            r#", "code": {"headers": ["a.h", "b.h"]}"#,
            "sites.json row 9002 (fixture-shared) code: forbidden on a wholly approved row",
        ),
        (
            "approved row with zero-site code",
            r#", "code": {"module":"fixture_shared","headers":["a.h","b.h"],"extern_blocks":[],"blocks":[],"impls":[],"c_facts":{"structs":[],"constants":[],"aliases":[]}}"#,
            "fixture-shared: code is recorded, but it is implemented nowhere",
        ),
    ] {
        cases.push(Case::new(
            name,
            staged.copy_edit(name, STAGED, &format!("{STAGED}{shell}"))?,
            [reason],
        ));
    }
    let name = "implemented row with incomplete code";
    cases.push(Case::new(
        name,
        implemented.copy_edit(name, CODE, r#", "code": {}"#)?,
        ["sites.json row 9002 (fixture-shared): `extern_blocks` is missing or not an array"],
    ));
    for (name, value, reason) in [
        (
            "required empty code.headers missing",
            "",
            "`code.headers` is missing",
        ),
        (
            "code.headers as null",
            "\"headers\": null,",
            "`code.headers` is not an array",
        ),
        (
            "code.headers with a non-string",
            "\"headers\": [false],",
            "`code.headers` holds a non-string",
        ),
    ] {
        cases.push(Case::new(
            name,
            empty.copy_edit(name, "\"headers\": [],", value)?,
            [format!("sites.json {ROW}: {reason}")],
        ));
    }
    let forbidden =
        format!("sites.json {ROW} approved_headers: forbidden when any target is implemented");
    for (name, suffix) in [
        ("implemented row with equal mirrors", STAGED.to_owned()),
        (
            "implemented row with conflicting mirrors",
            STAGED.replace("\"b.h\"", "\"c.h\""),
        ),
    ] {
        cases.push(Case::new(
            name,
            implemented.copy_edit(name, CODE, &format!("{CODE}{suffix}"))?,
            [forbidden.clone()],
        ));
    }
    let missing = [
        mismatch("code.headers", HEADERS, "[]"),
        "fixture-shared: implemented, but its code is not recorded".to_owned(),
    ];
    let name = "implemented row without code";
    cases.push(Case::new(
        name,
        implemented.copy_edit(name, CODE, "")?,
        missing.clone(),
    ));
    let name = "implemented row with only staged headers";
    cases.push(Case::new(
        name,
        implemented.copy_edit(name, CODE, STAGED)?,
        missing.into_iter().chain([forbidden]),
    ));
    Ok(cases)
}

fn name_cases(staged: &Pair, implemented: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    for (name, values, cell, reason) in [
        (
            "invalid header names",
            r#"["a//b.h"]"#,
            "`a//b.h`",
            "invalid header name \"a//b.h\"",
        ),
        (
            "duplicate header names",
            r#"["a.h", "a.h"]"#,
            "`a.h`, `a.h`",
            "duplicate header \"a.h\"",
        ),
    ] {
        let adr = format!("ADR {ROW} Linux ABI headers: {reason}");
        let staged_reason = format!("sites.json {ROW} approved_headers: {reason}");
        let code_reason = format!("sites.json {ROW} code.headers: {reason}");
        for (name, pair, expected) in [
            ("bad names in staged headers", staged, &staged_reason),
            (
                "bad names in implemented headers",
                implemented,
                &code_reason,
            ),
        ] {
            cases.push(Case::new(
                name,
                pair.copy_edit(name, HEADERS, values)?,
                [expected.clone()],
            ));
            let mut only_adr = pair.clone();
            only_adr.adr = plant(&only_adr.adr, HEADER_CELL, cell, name)?;
            cases.push(Case::new(
                "bad names in the ADR alone",
                only_adr,
                [adr.clone()],
            ));
        }
        let mut dual = implemented.copy_edit(
            name,
            CODE,
            &format!("{CODE}{STAGED}").replace(HEADERS, values),
        )?;
        dual.adr = plant(&dual.adr, HEADER_CELL, cell, name)?;
        cases.push(Case::new(
            name,
            dual,
            [
                adr,
                format!(
                    "sites.json {ROW} approved_headers: forbidden when any target is implemented"
                ),
                staged_reason,
                code_reason,
            ],
        ));
    }
    Ok(cases)
}

fn member_cases(staged: &Pair, implemented: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let status = r#""aarch64-apple-darwin": "approved""#;
    let id = r#""id": "fixture-shared""#;
    let module = r#""module": "fixture_shared""#;
    for (pair, original, path, key, variants) in [
        (
            staged,
            r#"{"rows": ["#,
            "rows",
            "rows",
            [
                (
                    "repeated rows with equal values",
                    staged
                        .copy
                        .trim()
                        .strip_prefix('{')
                        .and_then(|text| text.strip_suffix('}'))
                        .ok_or(Error::UnexpectedOutput("shared fixture root"))?
                        .to_owned(),
                ),
                (
                    "repeated rows with unequal values",
                    r#""rows": []"#.to_owned(),
                ),
                (
                    "repeated rows with an escaped key",
                    r#""r\u006fws": []"#.to_owned(),
                ),
            ],
        ),
        (
            staged,
            id,
            "rows[0].id",
            "id",
            [
                ("repeated row field with equal values", id.to_owned()),
                (
                    "repeated row field with unequal values",
                    r#""id": "another""#.to_owned(),
                ),
                (
                    "repeated row field with an escaped key",
                    r#""\u0069d": "fixture-shared""#.to_owned(),
                ),
            ],
        ),
        (
            staged,
            status,
            r#"rows[0].status["aarch64-apple-darwin"]"#,
            MAC,
            [
                ("repeated status with equal values", status.to_owned()),
                (
                    "repeated status with unequal values",
                    r#""aarch64-apple-darwin": "implemented""#.to_owned(),
                ),
                (
                    "repeated status with an escaped key",
                    r#""\u0061arch64-apple-darwin": "approved""#.to_owned(),
                ),
            ],
        ),
        (
            implemented,
            module,
            "rows[0].code.module",
            "module",
            [
                ("repeated code field with equal values", module.to_owned()),
                (
                    "repeated code field with unequal values",
                    r#""module": "other""#.to_owned(),
                ),
                (
                    "repeated code field with an escaped key",
                    r#""\u006dodule": "fixture_shared""#.to_owned(),
                ),
            ],
        ),
    ] {
        for (name, added) in variants {
            let changed = if path == "rows" {
                format!("{{{added}, \"rows\": [")
            } else {
                format!("{original}, {added}")
            };
            cases.push(Case::new(
                name,
                pair.copy_edit(name, original, &changed)?,
                [format!("sites.json {path}: duplicate member {key:?}")],
            ));
        }
    }
    Ok(cases)
}

fn placement_cases(staged: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let id = r#""id": "fixture-shared""#;
    for key in [
        "approved_headers",
        "code",
        "headers",
        "module",
        "defines",
        "qualified",
        "expressions",
        "extern_blocks",
        "impls",
        "c_facts",
        "stand_in",
        "blocks",
    ] {
        let name = "reserved member in an unread array and object";
        let escaped_path = r#"rows[0]["un.read\""][0].child"#;
        cases.push(Case::new(
            name,
            staged.copy_edit(
                name,
                id,
                &format!(r#"{id}, "un.read\"": [{{"child": {{"{key}": null}}}}]"#),
            )?,
            [format!(
                "sites.json {escaped_path}.{key}: member {key:?} is not allowed here"
            )],
        ));
    }
    let name = "misplaced member in the second occurrence of a row field";
    cases.push(Case::new(name, staged.copy_edit(name, id, &format!(r#"{id}, "id": [{{"approved_headers": []}}]"#))?, [
        r#"sites.json rows[0].id: duplicate member "id""#,
        r#"sites.json rows[0].id[0].approved_headers: member "approved_headers" is not allowed here"#,
    ]));
    let name = "misplaced member in the second rows array";
    cases.push(Case::new(name, staged.copy_edit(name, "\n]}\n", r#"], "rows": [{"code": {"approved_headers": []}}]}"#)?, [
        r#"sites.json rows: duplicate member "rows""#,
        r#"sites.json rows[0].code.approved_headers: member "approved_headers" is not allowed here"#,
    ]));
    let name = "unique escaped spelling of the staged field";
    cases.push(Case::new(
        name,
        staged.copy_edit(name, "\"approved_headers\"", r#""approved\u005fheaders""#)?,
        [] as [&str; 0],
    ));
    for substitute in ["approved_header", "approvedHeaders", "linux_headers"] {
        let name = "a substitute for approved_headers";
        cases.push(Case::new(
            name,
            staged.copy_edit(name, "\"approved_headers\"", &format!("{substitute:?}"))?,
            [mismatch("approved_headers", HEADERS, "[]")],
        ));
    }
    Ok(cases)
}

fn malformed_adr_cases(staged: &Pair, implemented: &Pair) -> Result<Vec<Case>, Error> {
    let bad = |pair: &Pair| -> Result<Pair, Error> {
        let mut pair = pair.clone();
        pair.adr = plant(
            &pair.adr,
            " | `a.h`, `b.h` |",
            " | `a.h`, `b.h`",
            "malformed final ADR row",
        )?;
        Ok(pair)
    };
    let mut cases = Vec::new();
    let adr = "docs/adr/0005-ironafs-os.md:8: malformed table row: missing closing pipe";
    let staged = bad(staged)?;
    let implemented = bad(implemented)?;
    for (name, value, expected) in [
        (
            "malformed ADR plus an empty staged array",
            "[]",
            "expected a nonempty array",
        ),
        (
            "malformed ADR plus a bad staged name",
            r#"["none"]"#,
            "invalid header name \"none\"",
        ),
    ] {
        cases.push(Case::new(
            name,
            staged.copy_edit(name, HEADERS, value)?,
            [
                adr.to_owned(),
                format!("sites.json {ROW} approved_headers: {expected}"),
            ],
        ));
    }
    let name = "malformed ADR plus a misplaced staged field";
    cases.push(Case::new(name, staged.copy_edit(name, STAGED, r#", "unknown": [{"approved_headers": []}]"#)?, [
        r#"sites.json rows[0].unknown[0].approved_headers: member "approved_headers" is not allowed here"#,
    ]));
    let name = "malformed ADR plus a bad code header name";
    cases.push(Case::new(
        name,
        implemented.copy_edit(name, HEADERS, r#"["none"]"#)?,
        [
            adr.to_owned(),
            format!("sites.json {ROW} code.headers: invalid header name \"none\""),
        ],
    ));
    let name = "malformed ADR plus bad names in both arrays";
    let changed = format!("{CODE}{STAGED}").replace(HEADERS, r#"["none"]"#);
    cases.push(Case::new(
        name,
        implemented.copy_edit(name, CODE, &changed)?,
        [
            adr.to_owned(),
            format!("sites.json {ROW} approved_headers: forbidden when any target is implemented"),
            format!("sites.json {ROW} approved_headers: invalid header name \"none\""),
            format!("sites.json {ROW} code.headers: invalid header name \"none\""),
        ],
    ));
    Ok(cases)
}

fn table_cases(staged: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let drift = format!(
        "sites.json {ROW} differs from the ADR's row 9002 (fixture-shared): the copy keeps the table's text as written"
    );
    for (name, before, after) in [
        (
            "targets cell differs",
            "targets(linux, macos)",
            "targets(macos)",
        ),
        ("foreign cell differs", "decl(fixture_call)", "decl(other)"),
        ("link cell differs", "items(c_library)", "items(libSystem)"),
        (
            "declarations cell differs",
            "items(C, unsafe)",
            "items(C, safe)",
        ),
        (
            "site counts cell differs",
            "call(fixture_call, 1)",
            "call(fixture_call, 2)",
        ),
    ] {
        cases.push(Case::new(
            name,
            staged.copy_edit(name, before, after)?,
            [drift.clone()],
        ));
    }
    let name = "invalid final clause mirrored in both inputs";
    cases.push(Case::new(name, staged.both_edit(name, "call(fixture_call, 1)", "calls(fixture_call, 1)")?, [
        "ADR row 9002 (fixture-shared) Site counts: `calls(fixture_call, 1)`: `calls` is no clause of the Site counts column",
    ]));
    let name = "conflicting final clause mirrored in both inputs";
    cases.push(Case::new(
        name,
        staged.both_edit(
            name,
            "`call(fixture_call, 1)`",
            "`call(fixture_call, 1)`, `call(fixture_call, 1)`",
        )?,
        ["ADR row 9002 (fixture-shared) Site counts: `call(fixture_call, 1)` is given twice"],
    ));
    let name = "invalid last ADR row after a valid row";
    let mut pair = staged.clone();
    pair.adr = plant(
        &pair.adr,
        "| 9002 |",
        "| 9001 | `fixture-prior` | `targets(macos)` | `decl(fixture_call)` | `items(libSystem)` | `items(C, unsafe)` | `call(fixture_call, 1)` | `none` |\n| ! |",
        name,
    )?;
    cases.push(Case::new(name, pair, ["docs/adr/0005-ironafs-os.md:9: malformed table row: row number must contain only ASCII digits"]));
    let name = "row identity drift cannot hide the ADR header or clause";
    let mut pair = staged.copy_edit(name, "\"fixture-shared\"", "\"somewhere-else\"")?;
    pair.adr = plant(&pair.adr, HEADER_CELL, "unquoted", name)?;
    pair.adr = plant(
        &pair.adr,
        "call(fixture_call, 1)",
        "calls(fixture_call, 1)",
        name,
    )?;
    cases.push(Case::new(name, pair, [
        "sites.json row 9002 (somewhere-else) differs from the ADR's row 9002 (fixture-shared): the copy keeps the table's text as written",
        "ADR row 9002 (fixture-shared) Site counts: `calls(fixture_call, 1)`: `calls` is no clause of the Site counts column",
        "ADR row 9002 (fixture-shared) Linux ABI headers: expected a code span, found \"unquoted\"",
    ]));

    Ok(cases)
}

fn rendering_cases(staged: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let heading = "### 2. The closed list";
    let header = "| # | Site id |";
    let raw = "raw HTML or unproved code span in ADR 0005";
    let atx = "unsupported ATX heading syntax in ADR 0005";
    for (name, end) in [
        ("empty early comment end", "<!-->"),
        ("dash early comment end", "<!--->"),
        ("bang early comment end", "<!-- x --!>"),
    ] {
        let mut pair = staged.clone();
        let opener = format!("{end}`<table><tr><td>forged</td></tr></table>`<template><!-- -->");
        pair.adr = plant(&pair.adr, heading, &format!("{opener}\n\n{heading}"), name)?;
        cases.push(Case::new(
            name,
            pair,
            [format!(
                "docs/adr/0005-ironafs-os.md:4: malformed table row: {raw}"
            )],
        ));
    }
    for (name, opener, expected) in [
        (
            "inline HTML before the inventory",
            "text <template>",
            Some(raw),
        ),
        (
            "quoted HTML before the inventory",
            "> <template>",
            Some(raw),
        ),
        ("list HTML before the inventory", "- <template>", Some(raw)),
        (
            "proved inline code and bare header",
            "`<code>` and ``a ` <tag>`` and <sys/random.h>",
            None,
        ),
    ] {
        let mut pair = staged.clone();
        pair.adr = plant(&pair.adr, header, &format!("{opener}\n\n{header}"), name)?;
        cases.push(Case::new(
            name,
            pair,
            expected.map(|reason| {
                format!("docs/adr/0005-ironafs-os.md:6: malformed table row: {reason}")
            }),
        ));
    }
    for (name, heading, number, reason) in [
        (
            "escaped alternate closed-list heading",
            r"### 2\. The closed list",
            10,
            atx,
        ),
        (
            "entity alternate closed-list heading",
            "### 2&#46; The closed list",
            10,
            atx,
        ),
        (
            "Setext alternate closed-list heading",
            "2\\. The closed list\n------------------",
            11,
            "Setext heading syntax in ADR 0005",
        ),
    ] {
        let mut pair = staged.clone();
        pair.adr = format!("{}\n{heading}\n", pair.adr);
        cases.push(Case::new(
            name,
            pair,
            [format!(
                "docs/adr/0005-ironafs-os.md:{number}: malformed table row: {reason}"
            )],
        ));
    }
    cases.extend(reference_heading_cases(staged, heading)?);
    Ok(cases)
}

pub(super) const REFERENCE_SECTION_END: &str =
    "\n[x]: /u \"\n### 3. End\n\"\n\n| # | Site id |\n|---|---|\n| 9001 | `fixture-call` |";
pub(super) const REFERENCE_HEADING_TITLE: &str = "[x]: /u \"\n### 2. The closed list\n\"";
pub(super) const REFERENCE_HEADING_LABEL: &str = "[\n### 2. The closed list\n]: /u";

fn reference_heading_cases(staged: &Pair, heading: &str) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let reason = "link reference definition syntax in ADR 0005";
    let pair = Pair {
        adr: format!("{}{REFERENCE_SECTION_END}\n", staged.adr),
        copy: staged.copy.clone(),
    };
    cases.push(Case::new(
        "reference title hiding the end of the section",
        pair,
        [format!(
            "docs/adr/0005-ironafs-os.md:10: malformed table row: {reason}"
        )],
    ));
    for (name, block, line) in [
        (
            "reference title hiding the closed-list heading",
            REFERENCE_HEADING_TITLE,
            4,
        ),
        (
            "reference label hiding the closed-list heading",
            REFERENCE_HEADING_LABEL,
            6,
        ),
    ] {
        let pair = Pair {
            adr: plant(&staged.adr, heading, block, name)?,
            copy: staged.copy.clone(),
        };
        cases.push(Case::new(
            name,
            pair,
            [format!(
                "docs/adr/0005-ironafs-os.md:{line}: malformed table row: {reason}"
            )],
        ));
    }
    Ok(cases)
}

fn status_cases(staged: &Pair, implemented: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let name = "omitted macOS status";
    cases.push(Case::new(
        name,
        staged.copy_edit(name, ",\n      \"aarch64-apple-darwin\": \"approved\"", "")?,
        ["fixture-shared: no status for aarch64-apple-darwin, which the ADR's row covers"],
    ));
    let name = "added Windows status";
    cases.push(Case::new(
        name,
        staged.copy_edit(
            name,
            r#""aarch64-apple-darwin": "approved""#,
            r#""aarch64-apple-darwin": "approved", "x86_64-pc-windows-msvc": "approved""#,
        )?,
        ["fixture-shared: a status for x86_64-pc-windows-msvc, which the ADR's row does not cover"],
    ));
    let name = "unknown status triple";
    cases.push(Case::new(
        name,
        staged.copy_edit(
            name,
            r#""aarch64-apple-darwin": "approved""#,
            r#""aarch64-apple-darwin": "approved", "other-target": "approved""#,
        )?,
        [
            "fixture-shared: a status for other-target, which the ADR's row does not cover",
            "fixture-shared: other-target is not a target of ADR 0005, point 5.3",
        ],
    ));
    let name = "invalid status value";
    cases.push(Case::new(name, staged.copy_edit(name, r#""aarch64-apple-darwin": "approved""#, r#""aarch64-apple-darwin": "pending""#)?, [
        "sites.json row 9002 (fixture-shared): status of aarch64-apple-darwin is not approved or implemented",
    ]));
    for (name, arch) in [
        ("Arm GNU and musl differ", "aarch64"),
        ("x86 GNU and musl differ", "x86_64"),
    ] {
        let target = format!("{arch}-unknown-linux-gnu");
        cases.push(Case::new(name, implemented.copy_edit(name, &format!(r#""{target}": "implemented""#), &format!(r#""{target}": "approved""#))?, [
            format!("fixture-shared: {arch}-unknown-linux-musl and {target} differ; a musl build compiles the glibc build's code, unless the row is implemented on glibc and only approved on musl because its qualified constants withhold it there"),
        ]));
    }
    let name = "implemented target with an open prerequisite";
    cases.push(Case::new(name, shared(&[MAC], true)?.both_edit(name, "`targets(linux, macos)`", "`targets(linux, macos)`, `pending(fixture_prerequisite)`")?, [
        "fixture-shared: implemented on aarch64-apple-darwin, but `pending(fixture_prerequisite)` leaves a prerequisite open, so it cannot be implemented until a change settles it (points 2 and 6.7)",
    ]));
    let name = "implemented withheld target";
    cases.push(Case::new(name, implemented.both_edit(name, "targets(linux, macos)`", "targets(linux)`, `withheld(macos, sheet14)`")?, [
        "fixture-shared: implemented on aarch64-apple-darwin, which the ADR's row withholds under sheet14",
    ]));
    Ok(cases)
}

fn eligibility_cases(staged: &Pair) -> Result<Vec<Case>, Error> {
    let mut cases = Vec::new();
    let eligibility = "ADR row 9002 (fixture-shared) Linux ABI headers: expected `none` for a row without a Linux foreign item";
    let name = "direct declarations on macOS with Linux excluded";
    let mut mac = staged.both_edit(name, "targets(linux, macos)", "targets(macos)")?;
    for target in LINUX {
        mac = mac.copy_edit(name, &format!("      \"{target}\": \"approved\",\n"), "")?;
    }
    cases.push(Case::new(name, mac, [eligibility]));
    let name = "declarations restricted to macOS by on";
    let mut mac = staged.clone();
    for (from, to) in [
        ("decl(fixture_call)", "on(macos, decl(fixture_call))"),
        (
            "`items(c_library)`",
            "`on(macos, items(c_library))`, `on(linux, none())`",
        ),
        (
            "`items(C, unsafe)`",
            "`on(macos, items(C, unsafe))`, `on(linux, none())`",
        ),
        (
            "`call(fixture_call, 1)`",
            "`on(macos, call(fixture_call, 1))`, `on(linux, none())`",
        ),
    ] {
        mac = mac.both_edit(name, from, to)?;
    }
    cases.push(Case::new(name, mac, [eligibility]));
    let name = "headers on a row without declarations";
    let mut wipe = staged.clone();
    for (from, to) in [
        (
            "decl(fixture_call)",
            "arg(core::ptr::write_volatile, 1, eq(0))",
        ),
        ("items(c_library)", "none()"),
        ("items(C, unsafe)", "none()"),
        (
            "call(fixture_call, 1)",
            "write(core::ptr::write_volatile, 1)",
        ),
    ] {
        wipe = wipe.both_edit(name, from, to)?;
    }
    cases.push(Case::new(name, wipe, [eligibility]));
    Ok(cases)
}

/// The same bytes exercise the reader, CLI self-test and ABI refusal gate.
pub(crate) fn cases(live: &Path) -> Result<Vec<Case>, Error> {
    let staged = shared(&[], true)?;
    let none = shared(&[], false)?;
    let linux = shared(LINUX, true)?;
    let mac = shared(&[MAC], true)?;
    let mac_none = shared(&[MAC], false)?;
    let all = shared(&[LINUX, &[MAC]].concat(), true)?;
    let mut cases = vec![
        Case::new(
            "wholly approved with staged headers",
            staged.clone(),
            [] as [&str; 0],
        ),
        Case::new("wholly approved with none", none.clone(), [] as [&str; 0]),
        Case::new("first Linux implementation", linux, [] as [&str; 0]),
        Case::new(
            "macOS-only implementation with Linux headers",
            mac.clone(),
            [] as [&str; 0],
        ),
        Case::new(
            "macOS-only implementation with none",
            mac_none.clone(),
            [] as [&str; 0],
        ),
        Case::new("complete implementation", all.clone(), [] as [&str; 0]),
    ];
    cases.extend(header_cases(&staged, &mac, &none)?);
    cases.extend(representation_cases(&staged, &mac, &mac_none)?);
    cases.extend(name_cases(&staged, &mac)?);
    cases.extend(member_cases(&staged, &mac)?);
    cases.extend(placement_cases(&staged)?);
    cases.extend(malformed_adr_cases(&staged, &mac)?);
    cases.extend(table_cases(&staged)?);
    cases.extend(rendering_cases(&staged)?);
    cases.extend(status_cases(&staged, &all)?);
    cases.extend(eligibility_cases(&staged)?);
    cases.extend(live_cases(live)?);
    let name = "mirrored duplicate identities";
    cases.push(Case::new(
        name,
        duplicate_identity(&staged, name)?,
        [
            format!("sites.json {ROW}: duplicate row number 9002"),
            format!("sites.json {ROW}: duplicate site id {ID:?}"),
        ],
    ));
    Ok(cases)
}

pub(super) fn duplicate_identity(pair: &Pair, name: &'static str) -> Result<Pair, Error> {
    let row = pair
        .adr
        .lines()
        .find(|line| line.starts_with("| 9002 |"))
        .ok_or(Error::UnexpectedOutput("shared fixture ADR row"))?;
    let (_, copy) = pair
        .copy
        .split_once('[')
        .and_then(|(start, rest)| rest.rsplit_once(']').map(|(row, _)| (start, row)))
        .ok_or(Error::UnexpectedOutput("shared fixture row"))?;
    let mut duplicated = pair.copy_edit(name, copy, &format!("{},{}", copy.trim_end(), copy))?;
    duplicated.adr = plant(&pair.adr, row, &format!("{row}\n{row}"), name)?;
    Ok(duplicated)
}

/// Load one live row with both inputs reduced to the same identity.
pub(crate) fn live_row(root: &Path, number: &str, id: &str) -> Result<Pair, Error> {
    let adr_path = root.join(super::ADR);
    let adr = std::fs::read_to_string(&adr_path).map_err(Error::path_io("read ADR", &adr_path))?;
    let line = adr
        .lines()
        .find(|line| line.starts_with(&format!("| {number} | `{id}` |")))
        .ok_or(Error::UnexpectedOutput("fixture ADR row"))?;
    let (table, _) = SHARED_ADR
        .split_once("| 9002 |")
        .ok_or(Error::UnexpectedOutput("fixture table heading"))?;
    let copy_path = root.join("crates/ironafs-os").join(os::SITES);
    let copy = std::fs::read_to_string(&copy_path)
        .map_err(Error::path_io("read site list", &copy_path))?;
    let anchor = format!("    {{\n      \"row\": {number},\n      \"id\": \"{id}\",");
    let (_, tail) = copy
        .split_once(&anchor)
        .ok_or(Error::UnexpectedOutput("fixture copy row"))?;
    let (fields, _) = tail
        .split_once("\n    },")
        .ok_or(Error::UnexpectedOutput("fixture copy row end"))?;
    Ok(Pair {
        adr: format!("{table}{line}\n"),
        copy: format!("{{\"rows\": [\n{anchor}{fields}\n    }}\n]}}\n"),
    })
}

/// Keep the full row 14 clauses while moving its recorded headers to approval.
pub(crate) fn staged_fdpass(root: &Path) -> Result<Pair, Error> {
    let mut pair = live_row(root, "14", "linux-fdpass")?;
    let (status, _) = pair
        .copy
        .split_once(",\n      \"code\":")
        .ok_or(Error::UnexpectedOutput("fdpass fixture code"))?;
    pair.copy = format!(
        "{},\n      \"approved_headers\": [\"sys/socket.h\", \"sys/uio.h\"]\n    }}\n]}}\n",
        status.replace("\"implemented\"", "\"approved\"")
    );
    Ok(pair)
}

/// Reopen the group prerequisite in both copies of the implemented row.
#[cfg(test)]
pub(in crate::os) fn pending_route(root: &Path) -> Result<Pair, Error> {
    live_row(root, "23", "linux-rtnetlink")?.both_edit(
        "row 23 with its group prerequisite open",
        "`targets(linux)`",
        "`targets(linux)`, `pending(netlink_group_set)`",
    )
}

fn live_cases(root: &Path) -> Result<Vec<Case>, Error> {
    let fdpass = live_row(root, "14", "linux-fdpass")?;
    let name = "row 14 implemented on withheld musl triples";
    let mut implemented = fdpass.clone();
    for target in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"] {
        implemented = implemented.copy_edit(
            name,
            &format!(r#""{target}": "approved""#),
            &format!(r#""{target}": "implemented""#),
        )?;
    }
    let staged = live_row(root, "25", "linux-role-ids")?;
    let pending_label = "row 25 implemented with a prerequisite open";
    let (settled, open) = (
        "`targets(linux)`",
        "`targets(linux)`, `pending(fixture_prerequisite)`",
    );
    let mut pending = staged.both_edit(pending_label, settled, open)?.copy_edit(
        pending_label,
        ",\n      \"approved_headers\": [\n        \"grp.h\",\n        \"unistd.h\"\n      ]",
        &CODE.replace(HEADERS, "[\"grp.h\", \"unistd.h\"]"),
    )?;
    for target in LINUX {
        pending = pending.copy_edit(
            pending_label,
            &format!(r#""{target}": "approved""#),
            &format!(r#""{target}": "implemented""#),
        )?;
    }
    Ok(vec![
        Case::new("row 14 GNU implementation with musl withholding", fdpass, [] as [&str; 0]),
        Case::new("row 14 wholly approved without qualified proof material", staged_fdpass(root)?, [] as [&str; 0]),
        Case::new("row 14 implemented on withheld musl triples", implemented, [
            "linux-fdpass: implemented on aarch64-unknown-linux-musl, which the ADR's row withholds under sheet14",
            "linux-fdpass: implemented on x86_64-unknown-linux-musl, which the ADR's row withholds under sheet14",
        ]),
        Case::new("row 25 approved with its staged headers", staged, [] as [&str; 0]),
        Case::new(pending_label, pending, LINUX.iter().map(|target| {
            format!("linux-role-ids: implemented on {target}, but `pending(fixture_prerequisite)` leaves a prerequisite open, so it cannot be implemented until a change settles it (points 2 and 6.7)")
        })),
    ])
}

pub(crate) const DARWIN_NODUMP: &str =
    include_str!("../../../tests/fixtures/os-inventory/nodump-darwin.rs.in");
pub(crate) const DARWIN_NODUMP_ABI: &str =
    include_str!("../../../tests/fixtures/os-inventory/nodump-darwin-abi.rs.in");

/// Row 11 with the same ADR cells and headers and only the macOS site set.
pub(crate) fn darwin_nodump(root: &Path) -> Result<Pair, Error> {
    let mut pair = live_row(root, "11", "unix-nodump")?;
    let (status, _) = pair
        .copy
        .split_once(",\n      \"code\":")
        .ok_or(Error::UnexpectedOutput("nodump fixture code"))?;
    let status = plant(
        &status.replace("\"implemented\"", "\"approved\""),
        r#""aarch64-apple-darwin": "approved""#,
        r#""aarch64-apple-darwin": "implemented""#,
        "macOS-only row 11",
    )?;
    pair.copy = format!(
        r#"{status},
      "code": {{
        "module": "unix_nodump",
        "headers": ["sys/resource.h", "sys/prctl.h"],
        "extern_blocks": [{{"abi": "C", "link": null, "items": [{{"name": "setrlimit", "safe": false}}]}}],
        "blocks": [{{"kind": "call", "operation": "abi::setrlimit", "arguments": ["resource", "pointer"]}}],
        "impls": [],
        "c_facts": {{"structs": ["rlimit"], "constants": ["RLIMIT_CORE"], "aliases": ["rlim_t"]}}
      }}
    }}
]}}
"#
    );
    Ok(pair)
}
