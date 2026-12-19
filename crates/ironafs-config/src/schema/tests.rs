// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Catalogue, shared ownership, and the internal policy handoff.

use alloc::format;
use alloc::string::ToString;
use core::error::Error;

use super::catalogue::{DefaultValue, Endpoints, EnvelopeForm, ROWS, Row, ValueRule, suggestions};
use super::diagnostic::{cell_kind, syntax_error};
use super::reader::{local_with_catalogue, policy_with_catalogue};
use super::*;
use crate::{CellNameError, Expected, Scalar, parse};
use DefaultValue::{Absent, EmptyRequired, Setting as DefaultSetting};
use ValueRule as Check;

crate::define_config_prose_assertion!();

fn read(bytes: &[u8]) -> Read<'_> {
    Read {
        name: SourceName::new(Arc::from([b'f', 0xff, b'\n', b'\\'])),
        bytes,
    }
}

fn outcomes(main: FileOutcome<'_>) -> LocalOutcomes<'_> {
    LocalOutcomes {
        main: Some(main),
        failure: None,
        directory: None,
        drop_ins: &[],
    }
}

const EXPECTED_ROWS: [(&str, Check, DefaultValue, bool); 29] = [
    ("home_cell", Check::HomeCell, Absent, false),
    (
        "cells.*.protocol",
        Check::Protocol,
        DefaultSetting(KnownValue::Protocol(Protocol::Afs3)),
        false,
    ),
    (
        "cells.*.servers",
        Check::Endpoints {
            kind: Endpoints::Cell,
            max: 16,
            port: 7003,
        },
        DefaultSetting(KnownValue::CellServers(Vec::new())),
        false,
    ),
    (
        "cells.*.discovery",
        Check::CellDiscovery,
        DefaultSetting(KnownValue::CellDiscovery(true)),
        false,
    ),
    (
        "cells.*.dns_scope",
        Check::DnsScope,
        DefaultSetting(KnownValue::DnsScope(DnsScope::Host)),
        false,
    ),
    (
        "cells.*.dns_servers",
        Check::Endpoints {
            kind: Endpoints::CellDns,
            max: 8,
            port: 53,
        },
        DefaultSetting(KnownValue::DnsServers(Vec::new())),
        false,
    ),
    ("cells.*.dns_interface", Check::Interface, Absent, false),
    (
        "cells.*.min_class",
        Check::Security(SecurityKey::MinClass),
        Absent,
        false,
    ),
    (
        "cells.*.min_level",
        Check::Security(SecurityKey::MinLevel),
        Absent,
        false,
    ),
    (
        "cells.*.legacy_fileservers",
        Check::Security(SecurityKey::LegacyFileservers),
        Absent,
        false,
    ),
    (
        "cells.*.anonymous",
        Check::Security(SecurityKey::Anonymous),
        Absent,
        false,
    ),
    (
        "cells.*.learned",
        Check::Security(SecurityKey::Learned),
        Absent,
        false,
    ),
    (
        "cells.*.rxgk",
        Check::Security(SecurityKey::Rxgk),
        Absent,
        false,
    ),
    (
        "network.families",
        Check::Families,
        DefaultSetting(KnownValue::Families(Families::Dual)),
        true,
    ),
    (
        "discovery.enabled",
        Check::DiscoveryEnabled,
        DefaultSetting(KnownValue::DiscoveryEnabled(true)),
        false,
    ),
    (
        "discovery.flat_list_confirmed",
        Check::FlatList { max: 3 },
        DefaultSetting(KnownValue::FlatListConfirmed(Vec::new())),
        false,
    ),
    (
        "discovery.servers",
        Check::Endpoints {
            kind: Endpoints::Discovery,
            max: 8,
            port: 53,
        },
        DefaultSetting(KnownValue::DiscoveryServers(Vec::new())),
        false,
    ),
    (
        "cache.size_max",
        Check::CacheBytes,
        DefaultSetting(KnownValue::CacheSizeMax(1_073_741_824)),
        false,
    ),
    (
        "namespace.sysname",
        Check::Sysname,
        DefaultSetting(KnownValue::SysnameTargetDefault),
        false,
    ),
    (
        "security.min_class",
        Check::Security(SecurityKey::MinClass),
        Absent,
        false,
    ),
    (
        "security.min_level",
        Check::Security(SecurityKey::MinLevel),
        Absent,
        false,
    ),
    (
        "security.legacy_fileservers",
        Check::Security(SecurityKey::LegacyFileservers),
        Absent,
        false,
    ),
    (
        "security.anonymous",
        Check::Security(SecurityKey::Anonymous),
        Absent,
        false,
    ),
    (
        "security.learned",
        Check::Security(SecurityKey::Learned),
        Absent,
        false,
    ),
    (
        "security.rxgk",
        Check::Security(SecurityKey::Rxgk),
        Absent,
        false,
    ),
    (
        "security.fips",
        Check::Security(SecurityKey::Fips),
        Absent,
        false,
    ),
    (
        "policy.min_client_version",
        Check::Envelope {
            field: EnvelopeKey::MinClientVersion,
            form: EnvelopeForm::VersionTriple,
        },
        Absent,
        false,
    ),
    (
        "policy.required",
        Check::Envelope {
            field: EnvelopeKey::Required,
            form: EnvelopeForm::DistinctPathList { max: 256 },
        },
        EmptyRequired,
        false,
    ),
    (
        "policy.mode",
        Check::Envelope {
            field: EnvelopeKey::Mode,
            form: EnvelopeForm::ExactMode("unmanaged"),
        },
        Absent,
        false,
    ),
];

#[test]
fn catalogue_rows_match_contract() {
    assert_eq!(ROWS.len(), 29);
    for (index, (row, (path, rule, default, restart))) in ROWS.iter().zip(EXPECTED_ROWS).enumerate()
    {
        assert_eq!(row.path, path);
        assert_eq!(row.rule, rule, "{path}");
        assert_eq!(row.default, default, "{path}");
        assert_eq!(row.restart, restart, "{path}");
        assert_eq!(row.replacement, None, "{path}");
        assert!(row.allows(Layer::Policy));
        let requirable = index < 26;
        assert_eq!(row.allows(Layer::Local), requirable, "{path}");
        assert_eq!(is_known(path), requirable, "{path}");
        assert_eq!(is_restart(path), requirable.then_some(restart), "{path}");
        assert_eq!(
            default_value(path),
            match default {
                DefaultSetting(value) => Some(value),
                _ => None,
            },
            "{path}"
        );
    }
    for path in [
        "",
        "network",
        "security",
        "cells",
        "cells.*",
        "cells.site.protocol",
        "Network.families",
        "random",
    ] {
        assert!(!is_known(path), "{path}");
        assert_eq!(is_restart(path), None);
        assert_eq!(default_value(path), None);
    }
}

#[test]
fn source_names_share_storage() {
    let keys = {
        let text = String::from(
            "extra = false\n[policy]\nmode = false\n[cells.example]\nprotocol = \"afs3\"\nmin_class = \"reserved\"\n",
        );
        validate_policy_source(read(text.as_bytes()))
    };
    let values = keys.values().unwrap();
    let source = keys.source();
    assert_eq!(source.as_bytes(), &[b'f', 0xff, b'\n', b'\\']);
    assert_eq!(source.to_string(), "\"f\\xFF\\x0A\\\\\"");
    for name in [
        &values.cells()[0].first.source,
        &values.settings()[0].origin.key.source,
        &keys.unknowns().named()[0].at.source,
        &values.envelope()[0].origin.key.source,
        &keys.rules().iter().next().unwrap().value.source,
    ] {
        assert!(
            Arc::ptr_eq(&source.0, &name.0),
            "site must share source storage"
        );
    }
    assert!(core::ptr::eq(keys.rules(), values.rules()));
}

#[test]
fn envelope_is_raw_in_policy_and_unknown_locally() {
    let text =
        b"[policy]\nmin_client_version = 42\nrequired = [true, false]\nmode = \"sentinel mode\"\n";
    let keys = validate_policy_source(read(text));
    let envelope = keys.values().unwrap().envelope();
    assert_eq!(envelope.len(), 3);
    assert_eq!(envelope[0].field, EnvelopeKey::MinClientVersion);
    assert_eq!(envelope[0].raw(), &Value::Scalar(Scalar::Integer(42)));
    assert_eq!(
        envelope[0].origin.key.position,
        Position { line: 2, column: 1 }
    );
    assert_eq!(
        envelope[0].origin.value,
        Position {
            line: 2,
            column: 22
        }
    );
    assert_eq!(envelope[1].field, EnvelopeKey::Required);
    let Value::Array(array) = envelope[1].raw() else {
        panic!("expected raw array")
    };
    assert_eq!(array.len(), 2);
    assert_eq!(array[0].value, Scalar::Boolean(true));
    assert_eq!(array[1].value, Scalar::Boolean(false));
    assert_eq!(
        array[1].position,
        Position {
            line: 3,
            column: 19
        }
    );
    assert_eq!(envelope[2].field, EnvelopeKey::Mode);
    assert_eq!(
        envelope[2].raw(),
        &Value::Scalar(Scalar::String("sentinel mode".into()))
    );
    assert!(!format!("{keys:?}").contains("sentinel mode"));
    assert_eq!(
        validate_policy_source(read(b"[policy]\n"))
            .values()
            .unwrap()
            .envelope()
            .len(),
        0
    );
    for count in [256, 257] {
        let document = format!("[policy]\nrequired = [{}]\n", "0,".repeat(count));
        let keys = validate_policy_source(read(document.as_bytes()));
        if count == 256 {
            assert!(
                matches!(keys.values().unwrap().envelope()[0].raw(), Value::Array(items) if items.len() == 256)
            );
        } else {
            assert_eq!(
                keys.values().unwrap_err().kind(),
                &SchemaErrorKind::Syntax(SyntaxReason::TooManyElements)
            );
        }
    }
    for text in [
        b"[policy.required]\n".as_slice(),
        b"[policy.mode.future]\n",
        b"policy = 1\n",
    ] {
        assert!(matches!(
            validate_policy_source(read(text))
                .values()
                .unwrap_err()
                .kind(),
            SchemaErrorKind::ExpectedValue | SchemaErrorKind::ExpectedTable
        ));
    }
    for input in [b"[policy]\n".as_slice(), text] {
        let rejected = validate_local(outcomes(FileOutcome::Read(read(input)))).unwrap_err();
        assert_eq!(rejected.first().kind(), &SchemaErrorKind::UnknownTable);
    }
    let failed = validate_policy_source(read(
        b"[policy]\nmode = \"sentinel mode\"\n[network]\nfamilies = 5\n",
    ));
    assert_eq!(
        failed.values().unwrap_err().kind(),
        &SchemaErrorKind::WrongType
    );
    assert!(!format!("{failed:?}").contains("sentinel mode"));
}

#[test]
fn retirement_retains_replacement_and_report_kind() {
    let rows = [Row {
        path: "old",
        rule: Check::HomeCell,
        default: Absent,
        restart: false,
        replacement: Some("home_cell"),
    }];
    let refused = local_with_catalogue(outcomes(FileOutcome::Read(read(b"old = true\n"))), &rows)
        .unwrap_err();
    assert_eq!(
        refused.first().kind(),
        &SchemaErrorKind::Retired {
            replacement: "home_cell"
        }
    );
    assert!(refused.to_string().contains("home_cell"));
    let keys = policy_with_catalogue(read(b"old = \"retired sentinel\"\n"), &rows);
    let values = keys.values().unwrap();
    assert_eq!(values.settings().len(), 0);
    assert!(!has_value(&[values], "old"));
    assert_eq!(keys.unknowns().named()[0].kind, IgnoredKind::Retired);
    assert_eq!(keys.unknowns().named()[0].path, ["old"]);
    assert!(!format!("{keys:?}").contains("retired sentinel"));
}

#[test]
fn retired_rows_do_not_keep_tables_known() {
    let rows = [
        Row {
            path: "old.key",
            rule: Check::HomeCell,
            default: Absent,
            restart: false,
            replacement: Some("old.live"),
        },
        Row {
            path: "home_cell",
            rule: Check::HomeCell,
            default: Absent,
            restart: false,
            replacement: None,
        },
        Row {
            path: "old.live",
            rule: Check::HomeCell,
            default: Absent,
            restart: false,
            replacement: None,
        },
    ];
    let retired_only_table = &rows[..2];
    let [local_header, local_value] = [b"[old]\n".as_slice(), b"old = 1\n"].map(|input| {
        local_with_catalogue(outcomes(FileOutcome::Read(read(input))), retired_only_table)
            .err()
            .map(|refused| *refused.first().kind())
    });
    let policy = policy_with_catalogue(read(b"[old]\n"), retired_only_table);
    assert!(policy.values().is_ok());
    let ignored = policy.unknowns().named();
    assert_eq!(
        (
            local_header,
            local_value,
            ignored.first().map(|item| item.kind)
        ),
        (
            Some(SchemaErrorKind::UnknownTable),
            Some(SchemaErrorKind::UnknownKey),
            Some(IgnoredKind::UnknownTable),
        )
    );
    assert_eq!(ignored.len(), 1);
    assert_eq!(ignored[0].path, ["old"]);

    let refused =
        local_with_catalogue(outcomes(FileOutcome::Read(read(b"old = 1\n"))), &rows).unwrap_err();
    assert_eq!(refused.first().kind(), &SchemaErrorKind::ExpectedTable);

    let assignment = b"[old]\nkey = 1\n";
    let refused =
        local_with_catalogue(outcomes(FileOutcome::Read(read(assignment))), &rows).unwrap_err();
    assert_eq!(
        refused.first().kind(),
        &SchemaErrorKind::Retired {
            replacement: "old.live"
        }
    );
    let policy = policy_with_catalogue(read(assignment), &rows);
    assert!(policy.values().is_ok());
    let ignored = policy.unknowns().named();
    assert_eq!(ignored.len(), 1);
    assert_eq!(ignored[0].kind, IgnoredKind::Retired);
    assert_eq!(ignored[0].path, ["old", "key"]);
}

#[test]
fn local_typo_suggestions_are_ordered() {
    for (text, expected) in [
        ("[cells.site]\nprotocl = \"afs3\"\n", &["protocol"][..]),
        ("[netwrok]\n", &["network"][..]),
        (
            "[discovery]\nserver = []\n",
            &["cells.*.servers", "servers"][..],
        ),
        ("[discovery]\nenab = false\n", &[][..]),
        ("[polic]\n", &[][..]),
    ] {
        let failure =
            validate_local(outcomes(FileOutcome::Read(read(text.as_bytes())))).unwrap_err();
        assert_eq!(failure.first().suggestions(), expected, "{text}");
    }
    let rows = [
        "other.jell",
        "local.jelly",
        "local.jello",
        "other.jelly",
        "local.yell",
    ]
    .map(|path| Row {
        path,
        rule: Check::HomeCell,
        default: Absent,
        restart: false,
        replacement: None,
    });
    assert_eq!(
        suggestions(&rows, &["local".into()], "jel", false),
        ["other.jell", "jelly", "jello"]
    );
    assert_eq!(
        suggestions(&rows, &["local".into()], "jéll", false),
        ["other.jell", "jelly", "jello"]
    );
    let long = format!("[local]\n\"{}\" = 1\n", "é".repeat(127) + "a");
    let refused = local_with_catalogue(outcomes(FileOutcome::Read(read(long.as_bytes()))), &rows)
        .unwrap_err();
    assert_eq!(refused.first().suggestions(), [] as [&str; 0]);
}

#[test]
fn diagnostics_project_sentinel_causes_at_construction() {
    for (a, b, kind) in [
        ("key = {\n", "key = {\n", SyntaxReason::Unsupported),
        (
            "key = \"\\q\"\n",
            "key = \"\\z\"\n",
            SyntaxReason::UnsupportedEscape,
        ),
        (
            "key !!\n",
            "key @@\n",
            SyntaxReason::Unexpected(Expected::Equals),
        ),
        (
            "key = \"\u{1}\"\n",
            "key = \"\u{2}\"\n",
            SyntaxReason::ControlCharacter,
        ),
        (
            "key = \"\u{202e}\"\n",
            "key = \"\u{202d}\"\n",
            SyntaxReason::BidiControl,
        ),
    ] {
        let a = syntax_error(
            Layer::Policy,
            read(b"").name,
            parse(a.as_bytes()).unwrap_err(),
        );
        let b = syntax_error(
            Layer::Policy,
            read(b"").name,
            parse(b.as_bytes()).unwrap_err(),
        );
        assert_eq!(a.kind(), &SchemaErrorKind::Syntax(kind));
        assert_eq!(a, b);
        assert_eq!(a.layer(), Layer::Policy);
        assert_eq!(a.source_name().as_bytes(), b"f\xff\n\\");
        assert_eq!(a.position(), b.position());
        assert_eq!(a.related(), None);
        assert_eq!(a.path(), None);
        assert_eq!(a.suggestions(), [] as [&str; 0]);
        assert_prose(a.expected(), kind);
        assert_prose(a.hint(), kind);
        assert!(a.source().is_none());
        assert_eq!(a.to_string(), b.to_string());
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
    let a = CellNameError::InvalidOctet {
        offset: 2,
        octet: b'!',
    };
    let b = CellNameError::InvalidOctet {
        offset: 2,
        octet: b'@',
    };
    assert_eq!(
        cell_kind(a),
        SchemaErrorKind::InvalidCell {
            reason: CellReason::InvalidOctet,
            offset: 2
        }
    );
    assert_eq!(cell_kind(a), cell_kind(b));
}
