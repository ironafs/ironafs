// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the `JUnit` report reader.

use super::{Case, MAX_DEPTH, parse};

fn case(binary: &str, name: &str, passed: bool) -> Case {
    Case {
        binary: binary.to_owned(),
        name: name.to_owned(),
        passed,
    }
}

#[test]
fn parse_reads_passed_and_failed_cases_by_suite() {
    let report = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="3">
    <testsuite name="xtask" tests="2">
        <testcase name="a::ok" classname="xtask" time="0.1"/>
        <testcase name="a::bad" classname="xtask">
            <failure type="test failure">assertion &lt;failed&gt;</failure>
            <system-out><![CDATA[seed 1 <testcase name="fake"/>]]></system-out>
        </testcase>
    </testsuite>
    <!-- a comment <testcase name="hidden"/> -->
    <!--><testcase name="hidden"/>-->
    <?><testcase name="hidden"/>?>
    <testsuite name="ironafs-cli::bin/afs" tests="1">
        <testcase name="b::with_output"><system-out>out</system-out><system-err>err</system-err></testcase>
    </testsuite>
</testsuites>
"#;

    assert_eq!(
        parse(report).unwrap(),
        [
            case("xtask", "a::ok", true),
            case("xtask", "a::bad", false),
            case("ironafs-cli::bin/afs", "b::with_output", true),
        ]
    );
}

#[test]
fn parse_counts_any_other_child_of_a_case_as_not_passed() {
    for child in [
        "<error/>",
        "<skipped/>",
        "<flakyFailure/>",
        "<rerunFailure>x</rerunFailure>",
    ] {
        let report = format!(
            "<testsuites><testsuite name=\"x\"><testcase name=\"t\">{child}</testcase></testsuite></testsuites>"
        );
        assert_eq!(parse(&report).unwrap(), [case("x", "t", false)], "{child}");
    }
}

#[test]
fn parse_decodes_entities_in_names() {
    let report = "<testsuites><testsuite name='a&amp;b'>\
                  <testcase name=\"q&quot;&apos;&lt;&gt;&#65;&#x42;\"/></testsuite></testsuites>";

    assert_eq!(parse(report).unwrap(), [case("a&b", "q\"'<>AB", true)]);
}

#[test]
fn parse_refuses_a_case_that_appears_twice_in_one_binary() {
    let suite = |name: &str, cases: &str| format!("<testsuite name=\"{name}\">{cases}</testsuite>");
    let one = "<testcase name=\"t\"/>";
    let report =
        |suites: &[String]| parse(&format!("<testsuites>{}</testsuites>", suites.concat()));

    for suites in [
        &[suite("x", &format!("{one}{one}"))][..],
        &[suite("x", one), suite("x", one)][..],
    ] {
        assert_eq!(
            report(suites).unwrap_err().reason,
            "a testcase appears twice"
        );
    }
    assert_eq!(
        report(&[suite("x", one), suite("y", one)]).unwrap(),
        [case("x", "t", true), case("y", "t", true)]
    );
}

#[test]
fn parse_refuses_nesting_past_the_limit() {
    let nested = |depth: usize| {
        // The root, the suite and the case are the first three levels.
        let inner = depth - 3;
        format!(
            "<testsuites><testsuite name=\"x\"><testcase name=\"t\">{}{}</testcase></testsuite></testsuites>",
            "<a>".repeat(inner),
            "</a>".repeat(inner)
        )
    };
    assert!(parse(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(
        parse(&nested(MAX_DEPTH + 1)).unwrap_err().reason,
        "nesting too deep"
    );
}

#[test]
fn parse_refuses_text_that_is_not_well_formed_xml() {
    let tag = |attributes: &str| {
        format!(
            "<testsuites><testsuite name=\"x\"><testcase{attributes}/></testsuite></testsuites>"
        )
    };
    let outside = "text outside the testsuites element";
    for (report, reason) in [
        (tag(" name=\"a\" name=\"b\""), "an attribute appears twice"),
        (
            tag(" name=\"a\"time=\"1\""),
            "expected a space before an attribute",
        ),
        (tag(" name=\"&#+65;\""), "invalid entity"),
        (tag(" name=\"&#x+41;\""), "invalid entity"),
        (tag(" name=\"&#X41;\""), "invalid entity"),
        (tag(" name=\"&#;\""), "invalid entity"),
        (tag(" name=\"&#0;\""), "invalid entity"),
        (tag(" name=\"&#x1B;\""), "invalid entity"),
        (
            "<testsuites></ testsuites>".to_owned(),
            "invalid element name",
        ),
        (
            "<testsuites></testsuites x>".to_owned(),
            "invalid element name",
        ),
        ("x<testsuites/>".to_owned(), outside),
        ("<testsuites/>x".to_owned(), outside),
        ("<testsuites/>x<!-- -->".to_owned(), outside),
        ("<testsuites/><![CDATA[x]]>".to_owned(), outside),
        (
            "<!DOCTYPE testsuites [<!ELEMENT a ANY>]><testsuites/>".to_owned(),
            "unexpected declaration",
        ),
    ] {
        assert_eq!(parse(&report).unwrap_err().reason, reason, "{report:?}");
    }
    assert_eq!(parse(" <testsuites></testsuites\n>\n").unwrap(), []);
}

#[test]
fn parse_rejects_malformed_reports() {
    let end = "unexpected end of report";
    let root = "expected one testsuites element";
    for (report, reason) in [
        ("", end),
        ("<testsuites>", end),
        (
            "<testsuites><testsuite name=\"x\"></testsuites>",
            "mismatched end tag",
        ),
        (
            "<testsuites><testcase name=\"t\"/></testsuites>",
            "expected a testsuite",
        ),
        (
            "<testsuites><testsuite><testcase name=\"t\"/></testsuite></testsuites>",
            "testsuite without a name",
        ),
        (
            "<testsuites><testsuite name=\"x\"><testcase/></testsuite></testsuites>",
            "testcase without a name",
        ),
        (
            "<testsuites><testsuite name=\"x\"><testcase name=\"t&bogus;\"/></testsuite></testsuites>",
            "invalid entity",
        ),
        (
            "<testsuites><testsuite name=\"x\"><testcase name=t/></testsuite></testsuites>",
            "expected a quoted value",
        ),
        ("<other/>", root),
        ("<testsuites/><testsuites/>", root),
        (
            "<testsuites><!-- unterminated </testsuites>",
            "unterminated comment",
        ),
    ] {
        assert_eq!(parse(report).unwrap_err().reason, reason, "{report:?}");
    }
}
