// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-source validation at the public boundary.

use std::sync::Arc;

use ironafs_config::{
    CellName, DirectoryFailure, DnsScope, Families, FileOutcome, KnownValue, LocalLayer,
    LocalOutcomes, LocalRefusal, PolicyKeys, Position, SchemaErrorKind, Scope, SecurityKey,
    SourceName, SyntaxReason, default_value, has_value, is_known, is_restart, validate_local,
    validate_policy_source,
};

use super::schema_invariants::read;

fn local(input: &str) -> Result<LocalLayer, LocalRefusal> {
    validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(b"local", input.as_bytes()))),
        directory: None,
        failure: None,
        drop_ins: &[],
    })
}

fn policy(input: &str) -> PolicyKeys {
    validate_policy_source(read(b"policy", input.as_bytes()))
}

#[test]
fn source_syntax_precedes_schema() {
    let input = "[cells.x]\nmin_class = \"reserved\"\nvalue = false\n[future]\nvalue = [\n";
    let refusal = local(input).unwrap_err();
    assert!(matches!(
        refusal.first().kind(),
        SchemaErrorKind::Syntax(SyntaxReason::Unexpected(_))
    ));
    assert_eq!(refusal.rules().iter().count(), 0);
    let keys = policy(input);
    assert!(matches!(
        keys.values().unwrap_err().kind(),
        SchemaErrorKind::Syntax(SyntaxReason::Unexpected(_))
    ));
    assert_eq!(keys.rules().iter().count(), 0);
    assert_eq!(keys.unknowns().named().len(), 0);

    let bytes = super::syntax::comments(262_145, 64);
    let keys = validate_policy_source(read(b"policy", &bytes));
    let failure = keys.values().unwrap_err();
    assert_eq!(
        failure.kind(),
        &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
    );
    assert_eq!(failure.position(), None);
}

#[test]
fn source_walk_respects_definition_order() {
    let refusal = local("[network]\nfamilies = 1\n[cells.bad.protocol.more]\n").unwrap_err();
    assert_eq!(refusal.first().kind(), &SchemaErrorKind::WrongType);
    assert_eq!(
        refusal.first().position(),
        Some(Position {
            line: 2,
            column: 12
        })
    );

    let keys = policy(
        "[cells.bad_name.x.x]\n[cells.bad_name.x.y]\n[cells.bad_name.x]\n[future]\n[cells.bad_name]\n",
    );
    let paths: Vec<_> = keys
        .unknowns()
        .named()
        .iter()
        .map(|record| record.path.as_slice())
        .collect();
    assert_eq!(paths, [vec!["cells", "bad_name", "x"], vec!["future"]]);
    assert_eq!(
        keys.unknowns().named()[0].at.position,
        Position { line: 1, column: 1 }
    );
    assert!(matches!(
        keys.values().unwrap_err().kind(),
        SchemaErrorKind::InvalidCell { .. }
    ));
    for input in ["[cells.x.protocol.more]\n", "[policy.required.more]\n"] {
        assert_eq!(
            policy(input).values().unwrap_err().kind(),
            &SchemaErrorKind::ExpectedValue
        );
    }
    for input in ["network = 1\n", "[cells]\nx = 1\n"] {
        assert_eq!(
            policy(input).values().unwrap_err().kind(),
            &SchemaErrorKind::ExpectedTable
        );
    }
}

#[test]
fn presence_is_explicit_and_existential() {
    let first = policy(
        "[policy]\nrequired = [\"discovery.enabled\"]\n[cells.first]\n[security]\nmin_class = \"\"\n",
    );
    let second = policy(
        "[discovery]\nenabled = false\nservers = []\n[cells.second]\nprotocol = \"afs3\"\nmin_class = \"\"\n",
    );
    let first = first.values().unwrap();
    let second = second.values().unwrap();
    let both = [first, second];
    assert!(
        has_value(&both, "discovery.enabled"),
        "sole witness in the second file"
    );
    assert!(!has_value(&[first], "discovery.enabled"));
    assert!(has_value(&both, "discovery.servers"));
    assert!(has_value(&both, "cells.*.protocol"));
    assert!(has_value(&both, "cells.*.min_class"));
    assert!(has_value(&[first], "security.min_class"));
    assert!(!has_value(&[first], "cells.*.min_class"));
    let local_layer = local("home_cell = \"local-only\"\n").unwrap();
    assert_eq!(local_layer.settings().len(), 1);
    for path in [
        "home_cell",
        "cells.*.discovery",
        "cells.second.protocol",
        "cells",
        "policy.required",
        "future",
        "Discovery.enabled",
    ] {
        assert!(!has_value(&both, path), "{path}");
    }
}

#[test]
fn validation_never_inserts_defaults() {
    for input in ["", "[namespace]\n[cells.example]\n"] {
        let layer = local(input).unwrap();
        assert_eq!(layer.settings().len(), 0);
        let keys = policy(input);
        let values = keys.values().unwrap();
        assert_eq!(values.settings().len(), 0);
        for path in ["network.families", "discovery.enabled", "cells.*.servers"] {
            assert!(default_value(path).is_some());
            assert!(!has_value(&[values], path));
        }
    }
}

#[test]
fn sysname_is_known_without_a_witness() {
    let path = "namespace.sysname";
    assert!(is_known(path));
    assert_eq!(is_restart(path), Some(false));
    assert_eq!(default_value(path), Some(KnownValue::SysnameTargetDefault));
    let first = policy("[namespace]\n");
    let second = policy("[policy]\nrequired = [\"namespace.sysname\"]\n");
    assert!(!has_value(
        &[first.values().unwrap(), second.values().unwrap()],
        path
    ));
}

#[test]
fn sysname_refuses_explicit_values_pending_rules() {
    let mut prose = None;
    for value in [
        "[]".into(),
        "[\"one\"]".into(),
        "[".to_owned() + &"\"name\",".repeat(17) + "]",
        "\"first sentinel\"".into(),
        "\"other sentinel\"".into(),
    ] {
        let input =
            format!("[namespace]\nsysname = {value}\n[cells.example]\nmin_class = \"reserved\"\n");
        let local_failure = local(&input).unwrap_err();
        let keys = policy(&input);
        let policy_failure = keys.values().unwrap_err();
        for failure in [local_failure.first(), policy_failure] {
            assert_eq!(failure.kind(), &SchemaErrorKind::SysnameRulesPending);
            assert_eq!(
                failure.position(),
                Some(Position {
                    line: 2,
                    column: 11
                })
            );
            assert_eq!(
                failure.expected(),
                "a list checked against the namespace per-name rules"
            );
            assert_eq!(
                failure.hint(),
                "omit this setting while the namespace per-name rules are pending"
            );
        }
        assert_eq!(local_failure.rules().iter().count(), 1);
        assert_eq!(keys.unknowns().named().len(), 0);
        let display = policy_failure.to_string();
        assert_eq!(prose.get_or_insert_with(|| display.clone()), &display);
    }
}

#[test]
fn configured_cells_use_one_constructor() {
    let keys = policy("[cells.bad_name.future]\n[cells.\"First.Example.\"]\n");
    let values = keys.values().unwrap();
    assert_eq!(values.cells().len(), 1);
    assert_eq!(values.cells()[0].name.as_str(), "first.example");
    assert_eq!(values.cells()[0].spelling, "First.Example.");
    assert_eq!(values.settings().len(), 0);

    for alias in ["Example", "example."] {
        let input = format!("[cells.example]\n[cells.\"{alias}\"]\n");
        let failure = local(&input).unwrap_err();
        assert_eq!(failure.first().kind(), &SchemaErrorKind::CellAlias);
        assert_eq!(failure.first().position().unwrap().line, 2);
        assert_eq!(failure.first().related().unwrap().position.line, 1);
    }
    let failure = local("[cells.example]\n[cells.\"example\"]\n").unwrap_err();
    assert_eq!(
        failure.first().kind(),
        &SchemaErrorKind::Syntax(SyntaxReason::Redefined)
    );

    let label = "a".repeat(63);
    let max_name = format!("{label}.{label}.{label}.{}", "b".repeat(61));
    for (name, valid) in [
        (max_name.clone(), true),
        (format!("{max_name}."), true),
        (format!("{max_name}b"), false),
        (label.clone(), true),
        (format!("{label}a"), false),
        ("a_b".into(), false),
        ("a..b".into(), false),
        ("a..".into(), false),
        ("MiXeD".into(), true),
        (".".into(), false),
    ] {
        for input in [
            format!("home_cell = \"{name}\"\n"),
            format!("[cells.\"{name}\"]\n"),
        ] {
            let got = local(&input);
            if valid {
                assert!(got.is_ok(), "{name}: {got:?}");
            } else {
                assert!(matches!(
                    got.unwrap_err().first().kind(),
                    SchemaErrorKind::InvalidCell { .. }
                ));
            }
        }
    }
}

#[test]
fn local_duplicate_names_both_origins() {
    for second in ["false", "\"wrong type\""] {
        let second = format!("[cells.\"first.\"]\ndiscovery = {second}\n");
        let drops = [FileOutcome::Read(read(b"drop", second.as_bytes()))];
        let result = validate_local(LocalOutcomes {
            main: Some(FileOutcome::Read(read(
                b"main",
                b"[cells.First]\ndiscovery = false\n",
            ))),
            directory: None,
            failure: None,
            drop_ins: &drops,
        })
        .unwrap_err();
        let error = result.first();
        assert_eq!(error.kind(), &SchemaErrorKind::DuplicateKey);
        assert_eq!(error.source_name().as_bytes(), b"drop");
        assert_eq!(error.position(), Some(Position { line: 2, column: 1 }));
        let related = error.related().unwrap();
        assert_eq!(related.source.as_bytes(), b"main");
        assert_eq!(related.position, Position { line: 2, column: 1 });
    }

    let drops = [
        FileOutcome::Read(read(b"drop1", b"[cells.\"first.\"]\nprotocol = \"afs3\"\n")),
        FileOutcome::Read(read(b"drop2", b"[cells.first]\n")),
    ];
    let layer = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(
            b"main",
            b"[cells.First]\ndiscovery = false\n",
        ))),
        directory: None,
        failure: None,
        drop_ins: &drops,
    })
    .unwrap();
    assert_eq!(layer.cells().len(), 1);
    let list = b"[cells.first]\nservers = [\"192.0.2.1\"]\n";
    let same = [FileOutcome::Read(read(b"drop", list))];
    let repeated = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(b"main", list))),
        directory: None,
        failure: None,
        drop_ins: &same,
    })
    .unwrap_err();
    assert_eq!(repeated.first().kind(), &SchemaErrorKind::DuplicateKey);
    assert_eq!(
        repeated.first().related().unwrap().source.as_bytes(),
        b"main"
    );

    let cell = &layer.cells()[0];
    assert_eq!(cell.spelling, "First");
    assert_eq!(cell.first.source.as_bytes(), b"main");
    assert_eq!(
        cell.additional
            .iter()
            .map(|(name, at)| (name.as_str(), at.source.as_bytes()))
            .collect::<Vec<_>>(),
        [
            ("first.", b"drop1".as_slice()),
            ("first", b"drop2".as_slice())
        ]
    );
    assert_eq!(
        layer
            .settings()
            .iter()
            .map(|setting| setting.origin.key.source.as_bytes())
            .collect::<Vec<_>>(),
        [b"main".as_slice(), b"drop1".as_slice()]
    );
}

#[test]
fn failed_drop_in_refuses_local_but_keeps_later_rules() {
    let label = SourceName::new(Arc::from(b"first".as_slice()));
    let later = FileOutcome::Read(read(b"later", b"[security]\nfips = \"\"\n"));
    for (failure, kind) in [
        (
            FileOutcome::Untrusted(label.clone()),
            SchemaErrorKind::Untrusted,
        ),
        (
            FileOutcome::Unreadable(label.clone()),
            SchemaErrorKind::Unreadable,
        ),
    ] {
        let refused = validate_local(LocalOutcomes {
            main: None,
            directory: None,
            failure: None,
            drop_ins: &[failure, later.clone()],
        })
        .unwrap_err();
        assert_eq!(refused.first().kind(), &kind);
        assert_eq!(refused.first().source_name(), &label);
        assert_eq!(
            refused.rules().iter().next().unwrap().key,
            SecurityKey::Fips
        );
    }
}

#[test]
fn untrusted_main_file_is_refused_beside_a_healthy_directory() {
    let refused = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Untrusted(SourceName::new(Arc::from(
            b"main".as_slice(),
        )))),
        directory: Some(SourceName::new(Arc::from(b"directory".as_slice()))),
        failure: None,
        drop_ins: &[FileOutcome::Read(read(b"drop", b""))],
    })
    .unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::Untrusted);
    assert_eq!(refused.first().source_name().as_bytes(), b"main");
}

#[test]
fn local_outcomes_are_bounded_and_atomic() {
    let absent = validate_local(LocalOutcomes {
        main: None,
        directory: None,
        failure: None,
        drop_ins: &[],
    })
    .unwrap();
    assert_eq!(absent.settings().len(), 0);
    assert_eq!(local("").unwrap().settings().len(), 0);
    let mut drops = vec![FileOutcome::Read(read(b"empty", b"")); 63];
    drops.push(FileOutcome::Read(read(
        b"64",
        b"[security]\nmin_level = \"\"\n",
    )));
    let main = Some(FileOutcome::Read(read(
        b"main",
        b"[security]\nmin_class = \"\"\n",
    )));
    let accepted = validate_local(LocalOutcomes {
        main: main.clone(),
        directory: None,
        failure: None,
        drop_ins: &drops,
    })
    .unwrap();
    assert_eq!(accepted.rules().iter().count(), 2);
    drops.push(FileOutcome::Read(read(b"65", b"[security]\nfips = \"\"\n")));
    let refused = validate_local(LocalOutcomes {
        main,
        directory: None,
        failure: None,
        drop_ins: &drops,
    })
    .unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::TooMany);
    assert_eq!(refused.first().source_name().as_bytes(), b"ironafs.d");
    assert_eq!(refused.first().position(), None);
    assert_eq!(
        refused
            .rules()
            .iter()
            .map(|rule| rule.key)
            .collect::<Vec<_>>(),
        [SecurityKey::MinClass, SecurityKey::MinLevel]
    );

    let file_failure = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Unreadable(SourceName::new(Arc::from(
            b"missing".as_slice(),
        )))),
        directory: None,
        failure: None,
        drop_ins: &drops[..64],
    })
    .unwrap_err();
    assert_eq!(file_failure.first().kind(), &SchemaErrorKind::Unreadable);
    assert_eq!(file_failure.first().position(), None);
    assert_eq!(file_failure.rules().iter().count(), 1);

    let label = SourceName::new(Arc::from(b"directory".as_slice()));
    let refused = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Untrusted(SourceName::new(Arc::from(
            b"main".as_slice(),
        )))),
        directory: Some(label.clone()),
        failure: Some(DirectoryFailure::Unreadable(label.clone())),
        drop_ins: &drops,
    })
    .unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::Untrusted);
    assert_eq!(refused.first().position(), None);
    assert_eq!(refused.rules().iter().count(), 1);
    drops[0] = FileOutcome::Read(read(b"bad", b"unknown = 1\n"));
    for (failure, kind) in [
        (None, SchemaErrorKind::TooMany),
        (
            Some(DirectoryFailure::Unreadable(label.clone())),
            SchemaErrorKind::Unreadable,
        ),
        (
            Some(DirectoryFailure::Untrusted(label.clone())),
            SchemaErrorKind::Untrusted,
        ),
        (
            Some(DirectoryFailure::TooMany(label.clone())),
            SchemaErrorKind::TooMany,
        ),
    ] {
        let refused = validate_local(LocalOutcomes {
            main: None,
            directory: Some(label.clone()),
            failure,
            drop_ins: &drops,
        })
        .unwrap_err();
        assert_eq!(refused.first().kind(), &kind);
        assert_eq!(refused.first().source_name().as_bytes(), b"directory");
        assert_eq!(refused.rules().iter().count(), 1);
    }
}

const SCOPED: &str = "[cells.first]\nmin_class = \"\"\n[cells.second]\n";

#[test]
fn policy_min_class_refuses_only_its_cell() {
    let keys = policy(SCOPED);
    let values = keys.values().unwrap();
    assert_eq!(values.cells().len(), 2);
    let rules = values.rules();
    assert_eq!(rules.iter().count(), 1);
    let rule = rules.iter().next().unwrap();
    assert!(rule.covers(&values.cells()[0].name));
    assert!(!rule.covers(&values.cells()[1].name));
    assert_eq!(
        rule.value.position,
        Position {
            line: 2,
            column: 13
        }
    );
    let machine = policy("[cells.first]\n[security]\nmin_class = \"\"\n");
    let rule = machine.rules().iter().next().unwrap();
    assert_eq!(rule.scope, Scope::All);
    assert!(rule.covers(&CellName::new(b"unconfigured").unwrap()));
}

#[test]
fn local_min_class_refuses_only_its_cell() {
    let layer = local(SCOPED).unwrap();
    assert_eq!(layer.cells().len(), 2);
    let rules = layer.rules();
    assert_eq!(rules.iter().count(), 1);
    let rule = rules.iter().next().unwrap();
    assert!(rule.covers(&layer.cells()[0].name));
    assert!(!rule.covers(&layer.cells()[1].name));
    assert_eq!(
        rule.value.position,
        Position {
            line: 2,
            column: 13
        }
    );
    let machine = local("[cells.first]\n[security]\nfips = \"\"\n").unwrap();
    let rule = machine.rules().iter().next().unwrap();
    assert_eq!(rule.scope, Scope::All);
    assert!(rule.covers(&CellName::new(b"unconfigured").unwrap()));

    let refused = local("[cells.first]\nunknown = 1\n[security]\nfips = \"\"\n").unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::UnknownKey);
    assert_eq!(refused.rules().iter().next().unwrap().scope, Scope::All);
}

#[test]
fn local_failure_scans_all_parsed_security_values() {
    let drops = [
        FileOutcome::Read(read(b"collision", b"[cells.\"Example.\"]\nmin_class = \"two\"\nmin_level = \"three\"\n[cells.example.future]\nmin_class = \"lookalike\"\n[cells.bad_name]\nmin_class = \"invalid\"\n")),
        FileOutcome::Read(read(b"bad-syntax", b"[security]\nfips = \"no rule\"\ninvalid = [")),
        FileOutcome::Read(read(b"later", b"[security]\nanonymous = \"all\"\nlearned = true\n")),
    ];
    let refused = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(
            b"main",
            b"[cells.example]\nmin_class = \"one\"\n",
        ))),
        directory: None,
        failure: None,
        drop_ins: &drops,
    })
    .unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::DuplicateKey);
    assert_eq!(
        refused
            .rules()
            .iter()
            .map(|rule| (
                rule.key,
                rule.value.source.as_bytes(),
                rule.value.position.line
            ))
            .collect::<Vec<_>>(),
        [
            (SecurityKey::MinClass, b"main".as_slice(), 2),
            (SecurityKey::MinClass, b"collision".as_slice(), 2),
            (SecurityKey::MinLevel, b"collision".as_slice(), 3),
            (SecurityKey::Anonymous, b"later".as_slice(), 2)
        ]
    );
}

#[test]
fn failed_policy_exposes_only_rule_evidence_and_report() {
    let keys = policy(
        "unknown = \"ignored\"\n[policy]\nmode = \"directive sentinel\"\n[cells.first]\nmin_class = \"floor sentinel\"\ndiscovery = \"wrong type\"\nother = \"unknown sentinel\"\n[security]\nfips = \"machine sentinel\"\n",
    );
    assert_eq!(
        keys.values().unwrap_err().kind(),
        &SchemaErrorKind::WrongType
    );
    assert_eq!(keys.first_failure().unwrap().position().unwrap().line, 6);
    assert_eq!(
        keys.rules()
            .iter()
            .map(|rule| (rule.key, rule.value.position.line))
            .collect::<Vec<_>>(),
        [(SecurityKey::MinClass, 5), (SecurityKey::Fips, 9)]
    );
    assert_eq!(
        keys.unknowns()
            .named()
            .iter()
            .map(|record| record.at.position.line)
            .collect::<Vec<_>>(),
        [1, 7]
    );
    assert!(!format!("{keys:?}").contains("sentinel"));
    let keys = policy("[security]\nfips = \"\"\ninvalid = [");
    assert_eq!(keys.rules().iter().count(), 0);
    assert_eq!(keys.unknowns().named().len(), 0);
}

#[test]
fn interface_obeys_byte_bounds() {
    for (input, accepted) in [
        ("", false),
        ("a", true),
        ("abcdeFG0123._-Z", true),
        ("abcdefghijklmnop", false),
        (".", false),
        ("..", false),
        ("eth:0", false),
        ("ethé", false),
        ("eth 0", false),
    ] {
        let document = format!("[cells.example]\ndns_interface = \"{input}\"\n");
        let keys = policy(&document);
        if accepted {
            assert_eq!(
                keys.values().unwrap().settings()[0].value,
                KnownValue::DnsInterface(input.into())
            );
            assert_eq!(
                local(&document).unwrap().settings()[0].value,
                KnownValue::DnsInterface(input.into())
            );
        } else {
            assert_eq!(
                keys.values().unwrap_err().kind(),
                &SchemaErrorKind::InvalidInterface
            );
            assert_eq!(
                local(&document).unwrap_err().first().kind(),
                &SchemaErrorKind::InvalidInterface
            );
        }
    }
}

#[test]
fn address_lists_compare_decoded_endpoints() {
    let document = "[cells.example]\nservers = [\"192.0.2.1\", \"[::ffff:192.0.2.1]:7003\", \"[::1]:1\", \"[1::]:65535\", \"::0:0:0:0:0:0:2\", \"0:0:0:0:0:0:3::\", \"0:0:0:0:0:0:0:4\"]\n";
    let accepted = local(document).unwrap();
    let KnownValue::CellServers(endpoints) = &accepted.settings()[0].value else {
        panic!("expected typed endpoints");
    };
    assert_eq!(
        endpoints
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [
            "192.0.2.1:7003",
            "[::ffff:192.0.2.1]:7003",
            "[::1]:1",
            "[1::]:65535",
            "[::2]:7003",
            "[::3:0]:7003",
            "[::4]:7003"
        ]
    );
    for input in [
        "host.example",
        "::1%eth0",
        "1::2::3",
        "192.0.002.1",
        "192.0.2.256",
        "::ffff:192.0.02.1",
        "[::1]",
        "192.0.2.1:0",
        "[::1]:0001",
        "[::1]:65536",
        "[::1]:123456789012",
        "[::1]:+2",
        "192.0.2.1:",
    ] {
        let document = format!("[cells.example]\nservers = [\"{input}\"]\n");
        let keys = policy(&document);
        let error = keys.values().unwrap_err();
        assert!(
            matches!(
                error.kind(),
                SchemaErrorKind::InvalidAddress | SchemaErrorKind::InvalidPort
            ),
            "{input}: {error:?}"
        );
        assert_eq!(
            error.position(),
            Some(Position {
                line: 2,
                column: 12
            })
        );
    }
    for document in [
        "[cells.example]\nservers = [\"192.0.2.1\", \"192.0.2.1:7003\"]\n",
        "[cells.example]\ndns_servers = [\"::1\", \"[0:0:0:0:0:0:0:1]:53\"]\n",
        "[discovery]\nflat_list_confirmed = [\"::1\", \"0:0:0:0:0:0:0:1\"]\n",
        "[discovery]\nservers = [\"::1\", \"[::0:0:0:0:0:0:1]:53\"]\n",
    ] {
        let failure = local(document).unwrap_err();
        assert_eq!(failure.first().kind(), &SchemaErrorKind::DuplicateElement);
        assert!(failure.first().related().unwrap().position < failure.first().position().unwrap());
    }
    for bad in ["[::1]:53", "192.0.2.1:53"] {
        let document = format!("[discovery]\nflat_list_confirmed = [\"{bad}\"]\n");
        assert_eq!(
            local(&document).unwrap_err().first().kind(),
            &SchemaErrorKind::InvalidAddress
        );
    }
}

#[test]
fn network_and_dns_values_keep_their_variants() {
    for (input, expected) in [
        (
            "[network]\nfamilies = \"dual\"",
            KnownValue::Families(Families::Dual),
        ),
        (
            "[network]\nfamilies = \"ipv4\"",
            KnownValue::Families(Families::Ipv4),
        ),
        (
            "[network]\nfamilies = \"ipv6\"",
            KnownValue::Families(Families::Ipv6),
        ),
        (
            "[cells.x]\ndns_scope = \"host\"",
            KnownValue::DnsScope(DnsScope::Host),
        ),
        (
            "[cells.x]\ndns_scope = \"servers\"",
            KnownValue::DnsScope(DnsScope::Servers),
        ),
    ] {
        assert_eq!(local(input).unwrap().settings()[0].value, expected);
        assert_eq!(
            policy(input).values().unwrap().settings()[0].value,
            expected
        );
    }
}

#[test]
fn each_live_row_checks_type_and_range() {
    let typed = [
        ("", "home_cell", "\"ExAmPle.\"", "1"),
        ("cells.x", "protocol", "\"afs3\"", "false"),
        ("cells.x", "servers", "[]", "true"),
        ("cells.x", "discovery", "true", "\"true\""),
        ("cells.x", "dns_scope", "\"servers\"", "true"),
        ("cells.x", "dns_servers", "[\"::1\"]", "[true]"),
        ("cells.x", "dns_interface", "\"en0\"", "0"),
        ("network", "families", "\"ipv6\"", "false"),
        ("discovery", "enabled", "false", "1"),
        ("discovery", "flat_list_confirmed", "[\"::1\"]", "[1]"),
        ("discovery", "servers", "[]", "1"),
        ("cache", "size_max", "67_108_864", "\"64 MiB\""),
    ];
    let reserved = [
        "min_class",
        "min_level",
        "legacy_fileservers",
        "anonymous",
        "learned",
        "rxgk",
    ];
    let reserved = ["cells.x", "security"]
        .into_iter()
        .flat_map(|table| reserved.map(|key| (table, key, "\"\"", "false")));
    for (table, key, good, wrong) in typed
        .into_iter()
        .chain(reserved)
        .chain([("security", "fips", "\"\"", "false")])
    {
        let header = if table.is_empty() {
            String::new()
        } else {
            format!("[{table}]\n")
        };
        let accepted = format!("{header}{key} = {good}\n");
        assert_eq!(local(&accepted).unwrap().settings().len(), 1, "{key}");
        assert_eq!(
            policy(&accepted).values().unwrap().settings().len(),
            1,
            "{key}"
        );
        let refused = format!("{header}{key} = {wrong}\n");
        assert_eq!(
            local(&refused).unwrap_err().first().kind(),
            &SchemaErrorKind::WrongType,
            "{key}"
        );
        assert_eq!(
            policy(&refused).values().unwrap_err().kind(),
            &SchemaErrorKind::WrongType,
            "{key}"
        );
    }
    assert_address_list_bounds();
    assert_cache_and_enum_bounds();
}

#[track_caller]
fn assert_address_list_bounds() {
    for (table, key, cap) in [
        ("cells.x", "servers", 16),
        ("cells.x", "dns_servers", 8),
        ("discovery", "servers", 8),
        ("discovery", "flat_list_confirmed", 3),
    ] {
        for (count, valid) in [(0, true), (cap, true), (cap + 1, false)] {
            let addresses = (0..count)
                .map(|i| format!("\"192.0.2.{i}\""))
                .collect::<Vec<_>>()
                .join(",");
            let input = format!("[{table}]\n{key} = [{addresses}]\n");
            let keys = policy(&input);
            if valid {
                assert_eq!(local(&input).unwrap().settings().len(), 1);
                assert_eq!(keys.values().unwrap().settings().len(), 1);
            } else {
                assert_eq!(
                    local(&input).unwrap_err().first().kind(),
                    &SchemaErrorKind::OutOfRange
                );
                assert_eq!(
                    keys.values().unwrap_err().kind(),
                    &SchemaErrorKind::OutOfRange
                );
            }
        }
    }
}

#[track_caller]
fn assert_cache_and_enum_bounds() {
    for (value, kind) in [
        ("-1", SchemaErrorKind::OutOfRange),
        ("67108863", SchemaErrorKind::OutOfRange),
        ("4611686018427387904", SchemaErrorKind::OutOfRange),
        (
            "9223372036854775808",
            SchemaErrorKind::Syntax(SyntaxReason::IntegerOutOfRange),
        ),
    ] {
        let input = format!("[cache]\nsize_max = {value}\n");
        assert_eq!(local(&input).unwrap_err().first().kind(), &kind);
        assert_eq!(policy(&input).values().unwrap_err().kind(), &kind);
    }
    let maximum = "[cache]\nsize_max = 4611686018427387903\n";
    assert_eq!(
        local(maximum).unwrap().settings()[0].value,
        KnownValue::CacheSizeMax(4_611_686_018_427_387_903)
    );
    assert_eq!(
        policy(maximum).values().unwrap().settings()[0].value,
        KnownValue::CacheSizeMax(4_611_686_018_427_387_903)
    );
    for input in [
        "[cells.x]\nprotocol = \"AFS3\"\n",
        "[cells.x]\nprotocol = \"other\"\n",
        "[cells.x]\ndns_scope = \"HOST\"\n",
        "[network]\nfamilies = \"Dual\"\n",
    ] {
        assert_eq!(
            local(input).unwrap_err().first().kind(),
            &SchemaErrorKind::UnsupportedEnum
        );
        assert_eq!(
            policy(input).values().unwrap_err().kind(),
            &SchemaErrorKind::UnsupportedEnum
        );
    }
}

#[test]
fn failed_policy_hides_envelope() {
    use ironafs_config::EnvelopeKey;
    let successful = policy("[policy]\nmode = \"sentinel envelope\"\n");
    assert_eq!(
        successful.values().unwrap().envelope()[0].field,
        EnvelopeKey::Mode
    );
    assert!(!format!("{successful:?}").contains("sentinel envelope"));
    let failed = policy("[policy]\nmode = \"sentinel envelope\"\n[cache]\nsize_max = false\n");
    assert_eq!(
        failed.values().unwrap_err().kind(),
        &SchemaErrorKind::WrongType
    );
    assert!(!format!("{failed:?}").contains("sentinel envelope"));
}

#[test]
fn local_layer_cannot_be_forged() {
    let accepted: LocalLayer = local("[discovery]\nenabled = false\n").unwrap();
    assert_eq!(
        accepted.settings()[0].value,
        KnownValue::DiscoveryEnabled(false)
    );
    let refused: LocalRefusal = local("[discovery]\nenabled = 1\n").unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::WrongType);
}

#[test]
fn policy_unknowns_are_bounded_and_value_free() {
    use ironafs_config::{IgnoredKind, render_path};
    use std::fmt::Write;
    for count in [0_usize, 64, 65, 4096] {
        let mut input = String::new();
        for index in 0..count {
            writeln!(input, "unk_{index} = \"ignored-sentinel\"").unwrap();
        }
        let keys = policy(&input);
        assert_eq!(keys.unknowns().named().len(), count.min(64));
        assert_eq!(keys.unknowns().omitted(), count.saturating_sub(64));
        for (index, record) in keys.unknowns().named().iter().enumerate() {
            assert_eq!(record.path, [format!("unk_{index}")]);
            assert_eq!(record.kind, IgnoredKind::UnknownKey);
            assert_eq!(
                record.at.position,
                Position {
                    line: index + 1,
                    column: 1
                }
            );
        }
        assert!(!format!("{keys:?}").contains("ignored-sentinel"));
    }
    let mut input = String::new();
    for index in 0..63 {
        writeln!(input, "unk_{index} = false").unwrap();
    }
    input.push_str("[cells.bad_name.future.child]\n[cells.bad_name.future.second]\n[network]\nfamilies = 1\n[discovery.\"ué.\\\"\\\\\"]\nchild = \"ignored-sentinel\"\n[future.zero]\n[future.one]\n");
    let keys = policy(&input);
    assert_eq!(
        keys.values().unwrap_err().kind(),
        &SchemaErrorKind::WrongType
    );
    let unknown = keys.unknowns();
    assert_eq!(unknown.named().len(), 64);
    assert_eq!(unknown.omitted(), 2);
    assert_eq!(unknown.named()[63].path, ["cells", "bad_name", "future"]);
    assert_eq!(unknown.named()[63].kind, IgnoredKind::UnknownTable);

    let escaped = policy("[discovery.\"ué.\\\"\\\\\"]\nchild = \"ignored-sentinel\"\n");
    let mut path = String::new();
    render_path(&escaped.unknowns().named()[0].path, &mut path).unwrap();
    assert_eq!(path, "discovery.\"u\\xc3\\xa9.\\\"\\\\\"");
    let debug = format!("{escaped:?}");
    assert!(debug.contains(&path), "{debug}");
    assert!(!debug.contains("ignored-sentinel"));
}

#[test]
fn accepted_policy_debug_hides_source_and_values() {
    let source = read(b"policy", b"[security]\nfips = \"sentinel\"\n");
    assert_eq!(format!("{source:?}"), format!("{:?}", read(b"policy", b"")));
    let keys = validate_policy_source(source);
    let value = &keys.values().unwrap().settings()[0].value;
    let KnownValue::Security(_, text) = value else {
        panic!("expected security text")
    };
    assert!(!format!("{text:?}").contains("sentinel"));
    assert!(!format!("{keys:?}").contains("sentinel"));
    assert!(!format!("{:?}", KnownValue::DnsInterface("sentinel".into())).contains("sentinel"));
}

#[test]
fn cell_refusal_names_the_scoped_key_and_value_site() {
    let cell = CellName::new(b"First.").unwrap();
    for (table, key, path, column) in [
        ("cells.first", "min_class", "cells.*.min_class", 13),
        ("security", "min_class", "security.min_class", 13),
        ("security", "fips", "security.fips", 8),
    ] {
        let input = format!("[{table}]\n{key} = \"sentinel\"\n");
        let keys = validate_policy_source(read(b"src\xff", input.as_bytes()));
        let mut out = String::new();
        ironafs_config::render_cell_refusal(&cell, keys.rules().iter().next().unwrap(), &mut out)
            .unwrap();
        assert!(out.contains("first"), "{out}");
        assert!(out.contains(path), "{out}");
        assert!(out.contains("\"src\\xff\""), "{out}");
        assert!(out.contains(&format!("line 2, column {column}")), "{out}");
        assert!(!out.contains("sentinel"));
    }
}

#[test]
fn diagnostics_retain_sites_and_redact_data() {
    use std::error::Error;
    let label = b"src\xff\n\"\\";
    let cases = [
        (
            "home_cell = \"xx!sentinel\"\n",
            "home_cell = \"xx@private!\"\n",
        ),
        ("home_cell = \"\\g\"\n", "home_cell = \"\\j\"\n"),
        ("home_cell = \"\u{1}\"\n", "home_cell = \"\u{2}\"\n"),
        ("home_cell = \"\u{202e}\"\n", "home_cell = \"\u{202d}\"\n"),
        ("home_cell ! \"sentinel\"\n", "home_cell @ \"private!\"\n"),
        ("home_cell = \"oké\" !\n", "home_cell = \"okè\" @\n"),
        (
            "[policy]\nmode = \"sentinel\"\n[security]\nfips = \"sentinel\"\n[network]\nfamilies = \"sentinel\"\n",
            "[policy]\nmode = \"private!\"\n[security]\nfips = \"private!\"\n[network]\nfamilies = \"private!\"\n",
        ),
    ];
    for (a, b) in cases {
        let a = validate_policy_source(read(label, a.as_bytes()));
        let b = validate_policy_source(read(label, b.as_bytes()));
        let first = a.values().unwrap_err();
        let second = b.values().unwrap_err();
        assert_eq!(first.kind(), second.kind());
        assert_eq!(first.layer(), second.layer());
        assert_eq!(first.source_name(), second.source_name());
        assert_eq!(first.position(), second.position());
        assert_eq!(first.related(), second.related());
        assert_eq!(first.path(), second.path());
        assert_eq!(first.expected(), second.expected());
        assert_eq!(first.hint(), second.hint());
        assert_eq!(first.suggestions(), &[] as &[&str]);
        assert!(first.source().is_none());
        assert_ne!(first.expected(), "");
        assert_ne!(first.hint(), "");
        let prose = first.to_string();
        assert_eq!(prose, second.to_string());
        assert_eq!(format!("{first:?}"), format!("{second:?}"));
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        assert!(!prose.contains("sentinel"));
        assert!(!format!("{a:?}").contains("sentinel"));
        assert!(!format!("{b:?}").contains("private!"));
        assert!(prose.starts_with("\"src\\xff\\x0a\\\"\\\\\""));
    }
    let unknown = local("[\"futuré\"]\n").unwrap_err();
    let diagnostic = format!("{unknown:?}");
    assert!(diagnostic.contains("futur\\xc3\\xa9"), "{diagnostic}");

    let crlf = policy("# first\r\n\"é\" = \"ok\" !\r\n");
    let failure = crlf.values().unwrap_err();
    assert_eq!(
        failure.position(),
        Some(Position {
            line: 2,
            column: 12
        })
    );
    assert!(failure.to_string().contains("line 2, column 12"));

    let duplicate = policy("x = 1\r\nx = 2\r\n");
    let error = duplicate.values().unwrap_err();
    assert_eq!(error.position(), Some(Position { line: 2, column: 1 }));
    assert_eq!(
        error.related().unwrap().position,
        Position { line: 1, column: 1 }
    );

    let oversized = super::syntax::comments(262_145, 64);
    let keys = validate_policy_source(read(label, &oversized));
    let failure = keys.values().unwrap_err();
    assert_eq!(
        failure.kind(),
        &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
    );
    assert_eq!(failure.position(), None);
    assert!(!failure.to_string().contains("line"));
}

#[derive(Debug)]
struct Model {
    cells_per_file: Vec<Vec<(bool, bool)>>,
    discovery: bool,
    cache_bytes: u64,
}

fn model(source: &mut ironafs_test_support::Source) -> Model {
    let count = source.usize_in(1..=5);
    let cells_per_file = (0..count)
        .map(|_| {
            let cells = source.usize_in(1..=6);
            (0..cells).map(|_| (source.bool(), source.bool())).collect()
        })
        .collect();
    Model {
        cells_per_file,
        discovery: source.bool(),
        cache_bytes: source.u64_in(67_108_864..=4_611_686_018_427_387_903),
    }
}

#[test]
fn valid_local_model_preserves_assignments() {
    ironafs_test_support::Property::new("local schema model")
        .seed(43601)
        .cases(256)
        .check(model, assert_local_model);
}

struct RenderedModel {
    main: String,
    files: Vec<(String, String)>,
    expected_cells: Vec<(String, String, Vec<u8>, usize)>,
    expected_settings: Vec<ExpectedSetting>,
    expected_rules: Vec<(String, Vec<u8>, usize)>,
}

type ExpectedSetting = (
    &'static str,
    Option<String>,
    KnownValue,
    Vec<u8>,
    usize,
    usize,
);

fn render_model(model: &Model) -> RenderedModel {
    use std::fmt::Write;
    let main = format!(
        "[discovery]\nenabled = {}\n[cache]\nsize_max = {}\n",
        model.discovery, model.cache_bytes
    );
    let mut files = Vec::new();
    let mut expected_cells = Vec::new();
    let mut expected_settings = vec![
        (
            "discovery.enabled",
            None,
            KnownValue::DiscoveryEnabled(model.discovery),
            b"main".to_vec(),
            2,
            11,
        ),
        (
            "cache.size_max",
            None,
            KnownValue::CacheSizeMax(model.cache_bytes),
            b"main".to_vec(),
            4,
            12,
        ),
    ];
    let mut expected_rules = Vec::new();
    for (file, cells) in model.cells_per_file.iter().enumerate() {
        let name = format!("drop-{file}");
        let mut document = String::new();
        let mut line = 1;
        for (index, (discovery, reserved)) in cells.iter().copied().enumerate() {
            let canonical = format!("cell-{file}-{index}.example");
            let spelling = format!("Cell-{file}-{index}.EXAMPLE.");
            writeln!(document, "[cells.\"{spelling}\"]").unwrap();
            expected_cells.push((canonical.clone(), spelling, name.clone().into_bytes(), line));
            line += 1;
            writeln!(document, "discovery = {discovery}").unwrap();
            expected_settings.push((
                "cells.*.discovery",
                Some(canonical.clone()),
                KnownValue::CellDiscovery(discovery),
                name.clone().into_bytes(),
                line,
                13,
            ));
            line += 1;
            if reserved {
                writeln!(document, "min_class = \"reserved\"").unwrap();
                expected_rules.push((canonical, name.clone().into_bytes(), line));
                line += 1;
            }
        }
        files.push((name, document));
    }
    RenderedModel {
        main,
        files,
        expected_cells,
        expected_settings,
        expected_rules,
    }
}

#[track_caller]
fn assert_local_model(model: &Model) {
    let RenderedModel {
        main,
        files,
        expected_cells,
        expected_settings,
        expected_rules,
    } = render_model(model);
    let drops = files
        .iter()
        .map(|(name, text)| FileOutcome::Read(read(name.as_bytes(), text.as_bytes())))
        .collect::<Vec<_>>();
    let layer = validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(b"main", main.as_bytes()))),
        directory: None,
        failure: None,
        drop_ins: &drops,
    })
    .unwrap();
    let cells = layer
        .cells()
        .iter()
        .map(|cell| {
            assert_eq!(cell.first.position.column, 1);
            (
                cell.name.as_str().to_owned(),
                cell.spelling.clone(),
                cell.first.source.as_bytes().to_vec(),
                cell.first.position.line,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(cells, expected_cells);
    let explicit = layer
        .settings()
        .iter()
        .filter(|setting| setting.path() != "cells.*.min_class")
        .map(|setting| {
            assert_eq!(setting.origin.key.position.column, 1);
            assert_eq!(setting.origin.key.position.line, setting.origin.value.line);
            (
                setting.path(),
                setting.cell.as_ref().map(|name| name.as_str().to_owned()),
                setting.value.clone(),
                setting.origin.key.source.as_bytes().to_vec(),
                setting.origin.key.position.line,
                setting.origin.value.column,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(explicit, expected_settings);
    let rules = layer
        .rules()
        .iter()
        .map(|rule| {
            assert_eq!(rule.key, SecurityKey::MinClass);
            assert_eq!(rule.value.position.column, 13);
            let Scope::Cell(name) = &rule.scope else {
                panic!("expected a cell rule")
            };
            (
                name.as_str().to_owned(),
                rule.value.source.as_bytes().to_vec(),
                rule.value.position.line,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(rules, expected_rules);
    assert_eq!(
        layer.settings().len(),
        expected_settings.len() + expected_rules.len()
    );
}

#[test]
fn arbitrary_sources_are_deterministic() {
    use super::{schema_invariants, syntax};
    use ironafs_test_support::Property;
    Property::new("schema: arbitrary sources")
        .seed(43602)
        .cases(4096)
        .check(
            |source| match source.usize_in(0..=3) {
                0 => (source.bytes(0..=96), false),
                1 => {
                    let mut input =
                        b"[policy]\nmode = true\n[cells.example]\nmin_class = \"reserved\"\n"
                            .to_vec();
                    input.extend(syntax::fragments(source));
                    (input, false)
                }
                2 => (syntax::fragments(source), false),
                _ => {
                    let label = source.usize_in(0..=100);
                    (
                        format!("[cells.c{label}.future]\nkey = {}\n", source.bool()).into_bytes(),
                        true,
                    )
                }
            },
            |(bytes, unknown_subtree)| {
                let _ = schema_invariants::check_local(bytes);
                let policy = schema_invariants::check_policy(bytes);
                if *unknown_subtree {
                    assert_eq!(policy.values().unwrap().cells().len(), 0);
                    assert_eq!(policy.unknowns().named().len(), 1);
                }
            },
        );
}
