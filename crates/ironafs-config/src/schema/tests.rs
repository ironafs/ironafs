// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Catalogue, shared ownership, and the internal policy handoff.

use alloc::format;
use alloc::string::ToString;
use core::error::Error;
use core::fmt::Write;

use super::catalogue::{
    DefaultValue, Endpoints, EnvelopeForm, ROWS, Row, ValueRule, presence_bit, presence_bit_in,
    suggestions,
};
use super::diagnostic::{cell_kind, feature_expectation, syntax_error};
use super::reader::{local_with_catalogue, policy_with_catalogue};
use super::*;
use crate::{
    CellNameError, Expected, Feature, MAX_ARRAY_ELEMENTS, MAX_DEFINITIONS, MAX_FILE_BYTES,
    MAX_KEY_BYTES, MAX_LINE_BYTES, MAX_STRING_BYTES, Scalar, parse,
};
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
    assert_eq!(source.to_string(), "\"f\\xff\\x0a\\\\\"");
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

const FEATURES: &[Feature] = &[
    Feature::ByteOrderMark,
    Feature::LiteralString,
    Feature::MultiLineString,
    Feature::InlineTable,
    Feature::ArrayOfTables,
    Feature::DottedKey,
    Feature::Float,
    Feature::DateTime,
    Feature::NonDecimalInteger,
    Feature::PlusSign,
    Feature::Escape('q'),
    Feature::MixedArray,
    Feature::NestedArray,
    Feature::EmptyKey,
];

const _: fn(Feature) = |feature| match feature {
    Feature::ByteOrderMark
    | Feature::LiteralString
    | Feature::MultiLineString
    | Feature::InlineTable
    | Feature::ArrayOfTables
    | Feature::DottedKey
    | Feature::Float
    | Feature::DateTime
    | Feature::NonDecimalInteger
    | Feature::PlusSign
    | Feature::Escape(_)
    | Feature::MixedArray
    | Feature::NestedArray
    | Feature::EmptyKey => (),
};

const VALUE_RULES: &[ValueRule] = &[
    ValueRule::HomeCell,
    ValueRule::Protocol,
    ValueRule::Endpoints {
        kind: Endpoints::Cell,
        max: 1,
        port: 7003,
    },
    ValueRule::CellDiscovery,
    ValueRule::DnsScope,
    ValueRule::Interface,
    ValueRule::Families,
    ValueRule::DiscoveryEnabled,
    ValueRule::FlatList { max: 1 },
    ValueRule::CacheBytes,
    ValueRule::Sysname,
    ValueRule::Security(SecurityKey::MinClass),
    ValueRule::Envelope {
        field: EnvelopeKey::MinClientVersion,
        form: EnvelopeForm::VersionTriple,
    },
    ValueRule::Envelope {
        field: EnvelopeKey::Required,
        form: EnvelopeForm::DistinctPathList { max: 1 },
    },
    ValueRule::Envelope {
        field: EnvelopeKey::Mode,
        form: EnvelopeForm::ExactMode("unmanaged"),
    },
];

const _: fn(ValueRule) = |rule| match rule {
    ValueRule::HomeCell
    | ValueRule::Protocol
    | ValueRule::Endpoints { .. }
    | ValueRule::CellDiscovery
    | ValueRule::DnsScope
    | ValueRule::Interface
    | ValueRule::Families
    | ValueRule::DiscoveryEnabled
    | ValueRule::FlatList { .. }
    | ValueRule::CacheBytes
    | ValueRule::Sysname
    | ValueRule::Security(_) => (),
    ValueRule::Envelope { form, .. } => match form {
        EnvelopeForm::VersionTriple
        | EnvelopeForm::DistinctPathList { .. }
        | EnvelopeForm::ExactMode(_) => (),
    },
};

const EXPECTED: &[Expected] = &[
    Expected::LineStart,
    Expected::Key,
    Expected::Equals,
    Expected::Value,
    Expected::ValueOrCloseBracket,
    Expected::CommaOrCloseBracket,
    Expected::DotOrCloseBracket,
    Expected::EndOfLine,
];

const _: fn(Expected) = |expected| match expected {
    Expected::LineStart
    | Expected::Key
    | Expected::Equals
    | Expected::Value
    | Expected::ValueOrCloseBracket
    | Expected::CommaOrCloseBracket
    | Expected::DotOrCloseBracket
    | Expected::EndOfLine => (),
};

const SYNTAX_REASONS: &[SyntaxReason] = &[
    SyntaxReason::FileTooLarge,
    SyntaxReason::InvalidUtf8,
    SyntaxReason::BareCarriageReturn,
    SyntaxReason::ControlCharacter,
    SyntaxReason::BidiControl,
    SyntaxReason::LineTooLong,
    SyntaxReason::Unsupported,
    SyntaxReason::UnsupportedEscape,
    SyntaxReason::Unexpected(Expected::LineStart),
    SyntaxReason::UnterminatedString,
    SyntaxReason::KeyTooLong,
    SyntaxReason::StringTooLong,
    SyntaxReason::TooDeep,
    SyntaxReason::TooManyElements,
    SyntaxReason::TooManyDefinitions,
    SyntaxReason::LeadingZero,
    SyntaxReason::MisplacedUnderscore,
    SyntaxReason::IntegerOutOfRange,
    SyntaxReason::InvalidValue,
    SyntaxReason::Redefined,
    SyntaxReason::NotATable,
];

const _: fn(SyntaxReason) = |reason| match reason {
    SyntaxReason::FileTooLarge
    | SyntaxReason::InvalidUtf8
    | SyntaxReason::BareCarriageReturn
    | SyntaxReason::ControlCharacter
    | SyntaxReason::BidiControl
    | SyntaxReason::LineTooLong
    | SyntaxReason::Unsupported
    | SyntaxReason::UnsupportedEscape
    | SyntaxReason::Unexpected(_)
    | SyntaxReason::UnterminatedString
    | SyntaxReason::KeyTooLong
    | SyntaxReason::StringTooLong
    | SyntaxReason::TooDeep
    | SyntaxReason::TooManyElements
    | SyntaxReason::TooManyDefinitions
    | SyntaxReason::LeadingZero
    | SyntaxReason::MisplacedUnderscore
    | SyntaxReason::IntegerOutOfRange
    | SyntaxReason::InvalidValue
    | SyntaxReason::Redefined
    | SyntaxReason::NotATable => (),
};

const SCHEMA_ERROR_KINDS: &[SchemaErrorKind] = &[
    SchemaErrorKind::Syntax(SyntaxReason::InvalidUtf8),
    SchemaErrorKind::Unreadable,
    SchemaErrorKind::Untrusted,
    SchemaErrorKind::TooMany,
    SchemaErrorKind::UnknownKey,
    SchemaErrorKind::UnknownTable,
    SchemaErrorKind::Retired {
        replacement: "home_cell",
    },
    SchemaErrorKind::ExpectedTable,
    SchemaErrorKind::ExpectedValue,
    SchemaErrorKind::WrongType,
    SchemaErrorKind::OutOfRange,
    SchemaErrorKind::UnsupportedEnum,
    SchemaErrorKind::InvalidAddress,
    SchemaErrorKind::InvalidPort,
    SchemaErrorKind::InvalidInterface,
    SchemaErrorKind::SysnameRulesPending,
    SchemaErrorKind::DuplicateElement,
    SchemaErrorKind::InvalidCell {
        reason: CellReason::Empty,
        offset: 0,
    },
    SchemaErrorKind::CellAlias,
    SchemaErrorKind::DuplicateKey,
    SchemaErrorKind::LimitExceeded,
];

const _: fn(SchemaErrorKind) = |kind| match kind {
    SchemaErrorKind::Syntax(_)
    | SchemaErrorKind::Unreadable
    | SchemaErrorKind::Untrusted
    | SchemaErrorKind::TooMany
    | SchemaErrorKind::UnknownKey
    | SchemaErrorKind::UnknownTable
    | SchemaErrorKind::Retired { .. }
    | SchemaErrorKind::ExpectedTable
    | SchemaErrorKind::ExpectedValue
    | SchemaErrorKind::WrongType
    | SchemaErrorKind::OutOfRange
    | SchemaErrorKind::UnsupportedEnum
    | SchemaErrorKind::InvalidAddress
    | SchemaErrorKind::InvalidPort
    | SchemaErrorKind::InvalidInterface
    | SchemaErrorKind::SysnameRulesPending
    | SchemaErrorKind::DuplicateElement
    | SchemaErrorKind::InvalidCell { .. }
    | SchemaErrorKind::CellAlias
    | SchemaErrorKind::DuplicateKey
    | SchemaErrorKind::LimitExceeded => (),
};

fn syntax_reason_error(reason: SyntaxReason) -> SchemaError {
    let owned: Vec<u8>;
    let input: &[u8] = match reason {
        SyntaxReason::FileTooLarge => {
            owned = alloc::vec![b'#'; MAX_FILE_BYTES + 1];
            &owned
        }
        SyntaxReason::InvalidUtf8 => b"\xff",
        SyntaxReason::BareCarriageReturn => b"a = 1\r",
        SyntaxReason::ControlCharacter => b"a = \"\x01\"\n",
        SyntaxReason::BidiControl => "a = \"\u{202e}\"\n".as_bytes(),
        SyntaxReason::LineTooLong => {
            owned = alloc::vec![b'#'; MAX_LINE_BYTES + 1];
            &owned
        }
        SyntaxReason::Unsupported => b"\xef\xbb\xbfa = 1\n",
        SyntaxReason::UnsupportedEscape => b"a = \"\\q\"\n",
        SyntaxReason::Unexpected(expected) => match expected {
            Expected::LineStart => b"= 1\n",
            Expected::Key => b"[]\n",
            Expected::Equals => b"a 1\n",
            Expected::Value => b"a =\n",
            Expected::ValueOrCloseBracket => b"a = [,]\n",
            Expected::CommaOrCloseBracket => b"a = [1 2]\n",
            Expected::DotOrCloseBracket => b"[a b]\n",
            Expected::EndOfLine => b"[a]]\n",
        },
        SyntaxReason::UnterminatedString => b"a = \"x\n",
        SyntaxReason::KeyTooLong => {
            owned = format!("{} = 1\n", "a".repeat(MAX_KEY_BYTES + 1)).into_bytes();
            &owned
        }
        SyntaxReason::StringTooLong => {
            owned = format!("a = \"{}\"\n", "a".repeat(MAX_STRING_BYTES + 1)).into_bytes();
            &owned
        }
        SyntaxReason::TooDeep => b"[a.b.c.d.e.f.g.h.i]\n",
        SyntaxReason::TooManyElements => {
            owned = format!("a = [{}]\n", "1,".repeat(MAX_ARRAY_ELEMENTS + 1)).into_bytes();
            &owned
        }
        SyntaxReason::TooManyDefinitions => {
            let mut text = String::new();
            for index in 0..=MAX_DEFINITIONS {
                let _ = writeln!(text, "k{index} = 1");
            }
            owned = text.into_bytes();
            &owned
        }
        SyntaxReason::LeadingZero => b"a = 01\n",
        SyntaxReason::MisplacedUnderscore => b"a = 1__2\n",
        SyntaxReason::IntegerOutOfRange => b"a = 99999999999999999999\n",
        SyntaxReason::InvalidValue => b"a = maybe\n",
        SyntaxReason::Redefined => b"a = 1\na = 2\n",
        SyntaxReason::NotATable => b"a = 1\n[a.b]\n",
    };
    let error = syntax_error(Layer::Local, read(b"").name, parse(input).unwrap_err());
    assert_eq!(error.kind(), &SchemaErrorKind::Syntax(reason));
    error
}

#[track_caller]
fn assert_schema_error_prose(kind: SchemaErrorKind) {
    let check = |error: &SchemaError| {
        assert_eq!(error.kind(), &kind);
        assert_prose(error.expected(), kind);
        assert_prose(error.hint(), kind);
    };
    let local_err =
        |input: &[u8]| validate_local(outcomes(FileOutcome::Read(read(input)))).unwrap_err();
    match kind {
        SchemaErrorKind::Syntax(reason) => check(&syntax_reason_error(reason)),
        SchemaErrorKind::Unreadable => {
            check(
                validate_local(outcomes(FileOutcome::Unreadable(read(b"").name)))
                    .unwrap_err()
                    .first(),
            );
        }
        SchemaErrorKind::Untrusted => {
            check(
                validate_local(outcomes(FileOutcome::Untrusted(read(b"").name)))
                    .unwrap_err()
                    .first(),
            );
        }
        SchemaErrorKind::TooMany => {
            let refusal = validate_local(LocalOutcomes {
                main: None,
                directory: None,
                failure: Some(DirectoryFailure::TooMany(read(b"").name)),
                drop_ins: &[],
            })
            .unwrap_err();
            check(refusal.first());
        }
        SchemaErrorKind::UnknownKey => check(local_err(b"unknown_key = 1\n").first()),
        SchemaErrorKind::UnknownTable => check(local_err(b"[unknown_table]\n").first()),
        SchemaErrorKind::Retired { replacement } => {
            let rows = [Row {
                path: "old",
                rule: Check::HomeCell,
                default: Absent,
                restart: false,
                replacement: Some(replacement),
            }];
            let refusal =
                local_with_catalogue(outcomes(FileOutcome::Read(read(b"old = true\n"))), &rows)
                    .unwrap_err();
            check(refusal.first());
        }
        SchemaErrorKind::ExpectedTable => check(local_err(b"network = 1\n").first()),
        SchemaErrorKind::ExpectedValue => check(local_err(b"[home_cell]\n").first()),
        SchemaErrorKind::WrongType => check(local_err(b"home_cell = 1\n").first()),
        SchemaErrorKind::OutOfRange => check(local_err(b"[cache]\nsize_max = 1\n").first()),
        SchemaErrorKind::UnsupportedEnum => {
            check(local_err(b"[network]\nfamilies = \"other\"\n").first());
        }
        SchemaErrorKind::InvalidAddress => {
            check(local_err(b"[discovery]\nservers = [\"bad\"]\n").first());
        }
        SchemaErrorKind::InvalidPort => {
            check(local_err(b"[discovery]\nservers = [\"192.0.2.1:0\"]\n").first());
        }
        SchemaErrorKind::InvalidInterface => {
            check(local_err(b"[cells.example]\ndns_interface = \"..\"\n").first());
        }
        SchemaErrorKind::SysnameRulesPending => {
            check(local_err(b"[namespace]\nsysname = [\"x\"]\n").first());
        }
        SchemaErrorKind::DuplicateElement => {
            check(local_err(b"[discovery]\nservers = [\"192.0.2.1\", \"192.0.2.1:53\"]\n").first());
        }
        SchemaErrorKind::InvalidCell { .. } => check(local_err(b"home_cell = \"\"\n").first()),
        SchemaErrorKind::CellAlias => {
            check(local_err(b"[cells.example]\n[cells.EXAMPLE]\n").first());
        }
        SchemaErrorKind::DuplicateKey => {
            let refusal = validate_local(LocalOutcomes {
                main: Some(FileOutcome::Read(read(b"home_cell = \"a\"\n"))),
                directory: None,
                failure: None,
                drop_ins: &[FileOutcome::Read(read(b"home_cell = \"b\"\n"))],
            })
            .unwrap_err();
            check(refusal.first());
        }
        SchemaErrorKind::LimitExceeded => {
            let rows = ["p.a", "p.b", "p.c", "p.d"].map(|path| Row {
                path,
                rule: Check::Envelope {
                    field: EnvelopeKey::Mode,
                    form: EnvelopeForm::ExactMode("unmanaged"),
                },
                default: Absent,
                restart: false,
                replacement: None,
            });
            let keys = policy_with_catalogue(read(b"[p]\na = 1\nb = 1\nc = 1\nd = 1\n"), &rows);
            check(keys.values().unwrap_err());
        }
    }
}

#[test]
fn schema_expectations_and_hints_follow_prose_rules() {
    for &feature in FEATURES {
        assert_prose(feature_expectation(feature), feature);
        assert_prose(feature.hint(), feature);
    }
    for &rule in VALUE_RULES {
        let (expected, hint) = rule.expectation();
        assert_prose(expected, rule);
        assert_prose(hint, rule);
    }
    for row in ROWS {
        let (expected, hint) = row.rule.expectation();
        assert_prose(expected, row.path);
        assert_prose(hint, row.path);
    }
    for &reason in SYNTAX_REASONS {
        let error = syntax_reason_error(reason);
        assert_prose(error.expected(), reason);
        assert_prose(error.hint(), reason);
    }
    for &expected in EXPECTED {
        let error = syntax_reason_error(SyntaxReason::Unexpected(expected));
        assert_prose(error.expected(), expected);
        assert_prose(error.hint(), expected);
    }
    for &kind in SCHEMA_ERROR_KINDS {
        assert_schema_error_prose(kind);
    }
}

#[test]
fn presence_bits_cover_catalogue_and_stop_at_bitset_width() {
    let mut seen = 0_u32;
    let mut requirable = 0_u32;
    for row in ROWS {
        if is_known(row.path) {
            let bit = presence_bit(row.path).expect("every requirable catalogue row fits in u32");
            assert_eq!(bit.count_ones(), 1, "{}", row.path);
            assert_eq!(seen & bit, 0, "duplicate bit for {}", row.path);
            seen |= bit;
            requirable += 1;
        } else {
            assert_eq!(presence_bit(row.path), None, "{}", row.path);
        }
    }
    assert_eq!(seen.count_ones(), requirable);

    let mut paths = ["pad"; 33];
    paths[0] = "r0";
    paths[31] = "r31";
    paths[32] = "r32";
    let rows = paths.map(|path| Row {
        path,
        rule: Check::HomeCell,
        default: Absent,
        restart: false,
        replacement: None,
    });
    assert_eq!(presence_bit_in(&rows, "r0"), Some(1_u32 << 0));
    assert_eq!(presence_bit_in(&rows, "r31"), Some(1_u32 << 31));
    assert_eq!(presence_bit_in(&rows, "r32"), None);
}
