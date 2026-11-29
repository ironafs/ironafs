// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pin file grammar and its refusals.

use super::{Arch, DefinitionError, Digest, PackagePin, parse};

const FILESERVER: &str = "openafs-fileserver";

#[track_caller]
fn errors(text: &str) -> Vec<DefinitionError> {
    parse(text).expect_err("the planted pin file parsed")
}

#[test]
fn parse_committed_pins_is_ok() {
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();

    assert_eq!(
        definition.image.index.to_string(),
        "9c6e381421d0f48d1b8133e573f33c185ee16cbf505eda9c4a8a4791b25ea8a6"
    );
    assert_eq!(definition.image.repository, "docker.io/library/debian");
    assert_eq!(definition.image.tag, "trixie");
    assert_eq!(
        definition.image.platforms,
        vec![
            (
                Arch::Amd64,
                Digest::parse_hex(
                    "bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99"
                )
                .unwrap()
            ),
            (
                Arch::Arm64,
                Digest::parse_hex(
                    "e529717ccc8118a0b9d38525f2b4e78cf150dbe470ad60d733c7c0023cabc3b0"
                )
                .unwrap()
            ),
        ]
    );
    assert_eq!(
        definition.snapshot.url(),
        "https://snapshot.debian.org/archive/debian/20261120T023438Z"
    );
    assert_eq!(definition.cell.cell, "test.ironafs.invalid");
    assert_eq!(definition.cell.realm, "TEST.IRONAFS.INVALID");
    let kdc = definition
        .packages
        .iter()
        .find(|pin| pin.arch == Arch::Amd64 && pin.name == "krb5-kdc")
        .unwrap();
    assert_eq!(kdc.version, "1.21.3-5+deb13u1");
    assert_eq!(
        kdc.sha256.to_string(),
        "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1"
    );
    assert_eq!(kdc.local_file(), "krb5-kdc_1.21.3-5+deb13u1_amd64.deb");
}

#[test]
fn parse_version_with_star_reports_floating() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-floating.txt"
        )),
        vec![DefinitionError::FloatingVersion {
            line: 15,
            name: FILESERVER.into()
        }]
    );
}

#[test]
fn parse_short_digest_reports_bad_digest() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-short-digest.txt"
        )),
        vec![DefinitionError::BadDigest { line: 11 }]
    );
}

#[test]
fn parse_url_with_userinfo_reports_credentials() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-userinfo.txt"
        )),
        vec![DefinitionError::CredentialsInUrl { line: 7 }]
    );
}

#[test]
fn parse_url_with_query_reports_credentials() {
    assert_eq!(
        errors(include_str!("../../../tests/fixtures/cell/pins-query.txt")),
        vec![DefinitionError::CredentialsInUrl { line: 7 }]
    );
}

#[test]
fn parse_trusted_yes_reports_insecure_option() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-trusted.txt"
        )),
        vec![DefinitionError::InsecureOption { line: 7 }]
    );
}

#[test]
fn parse_bracketed_option_reports_insecure_option() {
    let text = include_str!("../../../cell/pins.txt").replace(
        "snapshot https://",
        "snapshot [signed-by=/dev/null] https://",
    );

    assert_eq!(
        errors(&text),
        vec![DefinitionError::InsecureOption {
            line: line_of(&text, "snapshot ")
        }]
    );
}

#[test]
fn parse_missing_arm64_pin_reports_missing_arch() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-no-arm64.txt"
        )),
        vec![DefinitionError::MissingArch { arch: "arm64" }]
    );
}

#[test]
fn parse_fileserver_at_other_version_reports_required_pin_wrong() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-other-version.txt"
        )),
        vec![DefinitionError::RequiredPinWrong {
            arch: "amd64",
            name: FILESERVER,
            expected: "1.8.13.2-1",
            found: Some("1.8.14-1".into()),
        }]
    );
}

#[test]
fn parse_absent_required_package_reports_required_pin_wrong() {
    let text = without_lines(&committed(), "package arm64 krb5-user ");

    assert_eq!(
        errors(&text),
        vec![DefinitionError::RequiredPinWrong {
            arch: "arm64",
            name: "krb5-user",
            expected: "1.21.3-5+deb13u1",
            found: None,
        }]
    );
}

#[test]
fn parse_real_looking_cell_reports_not_synthetic() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-real-cell.txt"
        )),
        vec![DefinitionError::NotSynthetic { line: 9 }]
    );
}

#[test]
fn parse_duplicate_package_reports_duplicate() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-duplicate.txt"
        )),
        vec![DefinitionError::Duplicate {
            line: 12,
            what: "package amd64 krb5-kdc".into()
        }]
    );
}

#[test]
fn parse_errors_are_all_reported_not_first_only() {
    assert_eq!(
        errors(include_str!(
            "../../../tests/fixtures/cell/pins-two-errors.txt"
        )),
        vec![
            DefinitionError::BadDigest { line: 11 },
            DefinitionError::FloatingVersion {
                line: 15,
                name: FILESERVER.into()
            },
        ]
    );
}

#[test]
fn parse_empty_text_reports_every_missing_entry() {
    assert_eq!(
        errors(""),
        vec![
            DefinitionError::Missing("image"),
            DefinitionError::Missing("snapshot"),
            DefinitionError::Missing("snapshot-release"),
            DefinitionError::Missing("cell"),
            DefinitionError::Missing("ca-package"),
            DefinitionError::Missing("ca-bundle"),
            DefinitionError::Missing("ca-member"),
            DefinitionError::MissingArch { arch: "amd64" },
            DefinitionError::MissingArch { arch: "arm64" },
        ]
    );
}

#[test]
fn parse_unknown_key_reports_unknown_key() {
    let text = format!("{}mirror https://example.invalid\n", committed());

    assert_eq!(
        errors(&text),
        vec![DefinitionError::UnknownKey {
            line: line_of(&text, "mirror ")
        }]
    );
}

#[test]
fn parse_filename_for_another_package_reports_malformed() {
    let text = committed().replace(
        "pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_amd64.deb",
        "pool/main/k/krb5/krb5-user_1.21.3-5+deb13u1_amd64.deb",
    );

    assert_eq!(
        errors(&text),
        vec![DefinitionError::Malformed {
            line: line_of(&text, "package amd64 krb5-kdc ")
        }]
    );
}

#[test]
fn parse_package_all_expands_to_both_arches() {
    let text = without_lines(&committed(), "package amd64 krb5-kdc ");
    let text = without_lines(&text, "package arm64 krb5-kdc ")
        + &format!(
            "package all krb5-kdc 1.21.3-5+deb13u1 {} pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_all.deb\n",
            "0".repeat(64)
        );

    let definition = parse(&text).unwrap();

    let arches: Vec<Arch> = definition
        .packages
        .iter()
        .filter(|pin| pin.name == "krb5-kdc")
        .map(|pin| pin.arch)
        .collect();
    assert_eq!(arches, vec![Arch::Amd64, Arch::Arm64]);
}

#[test]
fn digest_parse_hex_refuses_uppercase_and_wrong_length() {
    let lower = "ab".repeat(32);
    assert!(Digest::parse_hex(&lower).is_some());
    assert_eq!(Digest::parse_hex(&lower.to_uppercase()), None);
    assert_eq!(Digest::parse_hex(&"ab".repeat(31)), None);
    assert_eq!(Digest::parse_hex(&format!("{lower}0")), None);
    assert_eq!(Digest::parse_hex(&"zz".repeat(32)), None);
}

#[test]
fn parse_epoch_version_matches_pool_file_without_epoch() {
    let text = committed().replace(
        "package amd64 krb5-user 1.21.3-5+deb13u1",
        "package amd64 krb5-user 1:1.21.3-5+deb13u1",
    );

    // The pool file name carries no epoch, so the line parses; the
    // required version check then reports the other version.
    assert_eq!(
        errors(&text),
        vec![DefinitionError::RequiredPinWrong {
            arch: "amd64",
            name: "krb5-user",
            expected: "1.21.3-5+deb13u1",
            found: Some("1:1.21.3-5+deb13u1".into()),
        }]
    );
}

#[test]
fn local_file_quotes_the_epoch_and_keeps_the_deb_arch() {
    let pin = PackagePin {
        arch: Arch::Arm64,
        name: "krb5-config".into(),
        version: "1:2.7".into(),
        sha256: Digest([0; 32]),
        filename: "pool/main/k/krb5-config/krb5-config_2.7_all.deb".into(),
    };

    assert_eq!(pin.local_file(), "krb5-config_1%3a2.7_all.deb");
}

#[test]
fn parse_committed_pins_reads_the_ca_pin() {
    let definition = parse(&committed()).unwrap();
    let ca = &definition.ca;

    assert_eq!(ca.name, "ca-certificates");
    assert_eq!(ca.version, "20250419");
    assert_eq!(ca.size, 161_704);
    assert_eq!(
        ca.sha256.to_string(),
        "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184"
    );
    assert_eq!(
        ca.filename,
        "pool/main/c/ca-certificates/ca-certificates_20250419_all.deb"
    );
    assert_eq!(
        ca.bundle.to_string(),
        "714d457d580922dbf1d0be8bd35ba236a842b50b0072ae791582a19adef772a5"
    );
    assert_eq!(ca.members.len(), 150);
    assert_eq!(ca.members.first().unwrap(), "mozilla/ACCVRAIZ1.crt");
    assert!(ca.members.is_sorted());
}

#[test]
fn parse_ca_members_out_of_order_are_sorted() {
    let text = format!("{}ca-member mozilla/0_First.crt\n", committed());

    let definition = parse(&text).unwrap();

    assert_eq!(
        definition.ca.members.first().unwrap(),
        "mozilla/0_First.crt"
    );
    assert!(definition.ca.members.is_sorted());
}

#[test]
fn parse_ca_member_twice_reports_duplicate() {
    let text = format!("{}ca-member mozilla/ACCVRAIZ1.crt\n", committed());

    assert_eq!(
        errors(&text),
        vec![DefinitionError::Duplicate {
            line: text.lines().count(),
            what: "ca-member mozilla/ACCVRAIZ1.crt".into()
        }]
    );
}

#[test]
fn parse_ca_member_outside_its_directory_reports_malformed() {
    for member in [
        "../ssl/x.crt",
        "mozilla/../x.crt",
        "/etc/x.crt",
        "mozilla//x.crt",
        "mozilla/x.pem",
        "mozilla/x y.crt",
        "mozilla/x.crt extra",
    ] {
        let text = format!("{}ca-member {member}\n", committed());

        assert_eq!(
            errors(&text),
            vec![DefinitionError::Malformed {
                line: text.lines().count()
            }],
            "{member}"
        );
    }
}

#[test]
fn parse_ca_package_not_architecture_independent_reports_malformed() {
    let text = committed().replace(
        "ca-certificates_20250419_all.deb",
        "ca-certificates_20250419_amd64.deb",
    );

    assert_eq!(
        errors(&text),
        vec![DefinitionError::Malformed {
            line: line_of(&text, "ca-package ")
        }]
    );
}

#[test]
fn parse_ca_package_bad_size_or_digest_is_refused() {
    let zero = committed().replace(" 20250419 161704 ", " 20250419 0 ");
    let short = committed().replace(
        "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184",
        "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c18",
    );
    let bundle = committed().replace("ca-bundle 714d457d", "ca-bundle 714D457D");

    assert_eq!(
        errors(&zero),
        vec![DefinitionError::Malformed {
            line: line_of(&zero, "ca-package ")
        }]
    );
    assert_eq!(
        errors(&short),
        vec![DefinitionError::BadDigest {
            line: line_of(&short, "ca-package ")
        }]
    );
    assert_eq!(
        errors(&bundle),
        vec![DefinitionError::BadDigest {
            line: line_of(&bundle, "ca-bundle ")
        }]
    );
}

#[test]
fn parse_ca_package_twice_reports_duplicate() {
    let line = committed()
        .lines()
        .find(|line| line.starts_with("ca-package "))
        .unwrap()
        .to_owned();
    let text = format!("{}{line}\n", committed());

    assert_eq!(
        errors(&text),
        vec![DefinitionError::Duplicate {
            line: text.lines().count(),
            what: "ca-package".into()
        }]
    );
}

#[test]
fn parse_ca_version_floating_reports_floating() {
    let text = committed().replace(" 20250419 161704 ", " 2025* 161704 ");

    assert_eq!(
        errors(&text),
        vec![DefinitionError::FloatingVersion {
            line: line_of(&text, "ca-package "),
            name: "ca-certificates".into()
        }]
    );
}

fn committed() -> String {
    include_str!("../../../cell/pins.txt").to_owned()
}

/// `text` without the lines starting with `prefix`.
fn without_lines(text: &str, prefix: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with(prefix))
        .fold(String::new(), |kept, line| kept + line + "\n")
}

/// The 1-based number of the first line starting with `prefix`.
#[track_caller]
fn line_of(text: &str, prefix: &str) -> usize {
    text.lines()
        .position(|line| line.starts_with(prefix))
        .unwrap()
        + 1
}

#[test]
fn arch_host_matches_the_build_target() {
    let expected = if cfg!(target_arch = "x86_64") {
        Some(Arch::Amd64)
    } else if cfg!(target_arch = "aarch64") {
        Some(Arch::Arm64)
    } else {
        None
    };

    assert_eq!(Arch::host(), expected);
}

#[test]
fn load_returns_the_committed_text_and_its_definition() {
    let text = include_str!("../../../cell/pins.txt");

    assert_eq!(super::load(), Ok((text.to_owned(), parse(text).unwrap())));
}

/// The SHA-256 of the release text `sqv` verified for the pinned
/// snapshot, as the committed pins hold it.
const RELEASE: &str = "8604eb6fba4e103b48f029f4d945e8c96d07a418b663de8386617d0b78bd3bcf";

#[test]
fn parse_snapshot_release_is_read() {
    let definition = parse(&committed()).unwrap();

    assert_eq!(
        definition.snapshot.release,
        Digest::parse_hex(RELEASE).unwrap()
    );
}

#[test]
fn parse_without_snapshot_release_reports_missing() {
    assert_eq!(
        errors(&without_lines(&committed(), "snapshot-release ")),
        vec![DefinitionError::Missing("snapshot-release")]
    );
}

#[test]
fn parse_snapshot_release_bad_or_twice_is_refused() {
    let upper = committed().replace(
        &format!("snapshot-release {RELEASE}"),
        &format!("snapshot-release {}", RELEASE.to_ascii_uppercase()),
    );
    let twice = format!("{}snapshot-release {RELEASE}\n", committed());

    assert_eq!(
        errors(&upper),
        vec![DefinitionError::BadDigest {
            line: line_of(&upper, "snapshot-release ")
        }]
    );
    assert_eq!(
        errors(&twice),
        vec![DefinitionError::Duplicate {
            line: twice.lines().count(),
            what: "snapshot-release".into()
        }]
    );
}

#[test]
fn parse_package_named_as_the_ca_package_is_reserved() {
    for arch in ["all", "amd64"] {
        let text = format!(
            "{}package {arch} ca-certificates 20250419 \
             ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184 \
             pool/main/c/ca-certificates/ca-certificates_20250419_all.deb\n",
            committed()
        );

        assert_eq!(
            errors(&text),
            vec![DefinitionError::Reserved {
                line: text.lines().count(),
                name: "ca-certificates".into()
            }],
            "{arch}"
        );
    }
}

#[test]
fn pool_arch_reads_the_architecture_of_a_plain_pool_file() {
    let name = "krb5-kdc";
    let pool = |file: &str| format!("pool/main/k/krb5/{file}");

    assert_eq!(
        super::pool_arch(
            &pool("krb5-kdc_1.21.3-5+deb13u1_amd64.deb"),
            name,
            "1.21.3-5+deb13u1"
        ),
        Some("amd64")
    );
    assert_eq!(
        super::pool_arch(&pool("krb5-kdc_1.21.3_all.deb"), name, "1:1.21.3"),
        Some("all")
    );
    for (filename, version) in [
        // The epoch is not in the pool file name.
        (pool("krb5-kdc_1:1.21.3_amd64.deb"), "1:1.21.3"),
        (pool("krb5-kdc_1.21.3_amd64.deb"), "1.21.4"),
        (pool("krb5-admin-server_1.21.3_amd64.deb"), "1.21.3"),
        (pool("krb5-kdc_1.21.3_amd64.udeb"), "1.21.3"),
        (pool("krb5-kdc_1.21.3_x_amd64.deb"), "1.21.3"),
        ("main/k/krb5/krb5-kdc_1.21.3_amd64.deb".to_owned(), "1.21.3"),
        (
            "pool/main/../krb5-kdc_1.21.3_amd64.deb".to_owned(),
            "1.21.3",
        ),
        ("pool/main//krb5-kdc_1.21.3_amd64.deb".to_owned(), "1.21.3"),
        ("pool/ma=in/krb5-kdc_1.21.3_amd64.deb".to_owned(), "1.21.3"),
    ] {
        assert_eq!(
            super::pool_arch(&filename, name, version),
            None,
            "{filename}"
        );
    }
}

#[test]
fn exact_version_refuses_patterns_and_other_characters() {
    assert!(super::exact_version("1:1.21.3-5+deb13u1~bpo1"));
    for version in ["", "1.*", "a1", ">=1", "1 2", "1/2", "1_2"] {
        assert!(!super::exact_version(version), "{version}");
    }
}
