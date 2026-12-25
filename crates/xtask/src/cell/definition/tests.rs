// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the pin file grammar and its refusals.

use ironafs_test_support::{Property, Source};

use super::{Arch, CaPin, DefinitionError, Digest, PackagePin, REQUIRED, parse};
use crate::cell::index::tests::any_digest;
use crate::cell::runtime::tests::{committed, committed_definition, short_pins, without_lines};

const FILESERVER: &str = "openafs-fileserver";

#[track_caller]
fn errors(text: &str) -> Vec<DefinitionError> {
    parse(text).expect_err("the planted pin file parsed")
}

#[test]
fn parse_committed_pins_is_ok() {
    let definition = committed_definition();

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

/// The prefix of the committed amd64 `openafs-fileserver` line.
const AMD64_FILESERVER: &str = "package amd64 openafs-fileserver ";

/// The prefix of the committed amd64 `krb5-kdc` line.
const AMD64_KDC: &str = "package amd64 krb5-kdc ";

/// `text` with its one line starting with `prefix` changed by `change`,
/// which must change it.
#[track_caller]
fn with_line(text: &str, prefix: &str, change: impl Fn(&str) -> String) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with(prefix))
        .collect();
    let [line] = lines.as_slice() else {
        panic!("{} lines start with {prefix:?}", lines.len());
    };
    let changed = change(line);
    assert_ne!(&changed, line);
    planted(text, &format!("{line}\n"), &format!("{changed}\n"))
}

/// `text` with `from` replaced by `to`, where `from` occurs exactly once,
/// so a plant changes only what it means to.
#[track_caller]
pub(in crate::cell) fn planted(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?}");
    text.replacen(from, to, 1)
}

/// The 1-based numbers of every line of `text` starting with `prefix`.
fn lines_of(text: &str, prefix: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with(prefix))
        .map(|(index, _)| index + 1)
        .collect()
}

/// The committed pins with the amd64 `openafs-fileserver` version made a
/// pattern.
fn floating_fileserver(text: &str) -> String {
    with_line(text, AMD64_FILESERVER, |line| {
        planted(line, " 1.8.13.2-1 ", " 1.8.13.2-* ")
    })
}

/// The committed pins with the amd64 `krb5-kdc` digest one digit short.
fn short_kdc_digest(text: &str) -> String {
    with_line(text, AMD64_KDC, |line| planted(line, "c7ea7c1 ", "c7ea7c "))
}

#[test]
fn parse_version_with_star_reports_floating() {
    let text = floating_fileserver(&committed());

    assert_eq!(
        errors(&text),
        vec![DefinitionError::FloatingVersion {
            line: line_of(&text, AMD64_FILESERVER),
            name: FILESERVER.into()
        }]
    );
}

#[test]
fn parse_short_digest_reports_bad_digest() {
    let text = short_kdc_digest(&committed());

    assert_eq!(
        errors(&text),
        vec![DefinitionError::BadDigest {
            line: line_of(&text, AMD64_KDC)
        }]
    );
}

#[test]
fn parse_url_with_userinfo_reports_credentials() {
    let text = with_line(&committed(), "snapshot ", |line| {
        planted(line, "https://", "https://u:p@")
    });

    assert_eq!(
        errors(&text),
        vec![DefinitionError::CredentialsInUrl {
            line: line_of(&text, "snapshot ")
        }]
    );
}

#[test]
fn parse_url_with_query_reports_credentials() {
    let text = with_line(&committed(), "snapshot ", |line| {
        planted(line, "/debian ", "/debian?token=x ")
    });

    assert_eq!(
        errors(&text),
        vec![DefinitionError::CredentialsInUrl {
            line: line_of(&text, "snapshot ")
        }]
    );
}

#[test]
fn parse_http_snapshot_reports_malformed() {
    let text = with_line(&committed(), "snapshot ", |line| {
        planted(line, "https://", "http://")
    });
    let line = line_of(&text, "snapshot ");

    assert_eq!(errors(&text), vec![DefinitionError::Malformed { line }]);
}

#[test]
fn parse_non_https_url_with_userinfo_reports_credentials() {
    let text = committed().replace(
        "snapshot https://snapshot.debian.org/archive/debian ",
        "snapshot ftp://user@host/x ",
    );

    assert_eq!(
        errors(&text),
        vec![DefinitionError::CredentialsInUrl {
            line: line_of(&text, "snapshot ")
        }]
    );
}

#[test]
fn parse_trusted_yes_reports_insecure_option() {
    let text = with_line(&committed(), "snapshot ", |line| {
        format!("{line} trusted=yes")
    });

    assert_eq!(
        errors(&text),
        vec![DefinitionError::InsecureOption {
            line: line_of(&text, "snapshot ")
        }]
    );
}

#[test]
fn parse_bracketed_option_reports_insecure_option() {
    let text = committed().replace(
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
fn committed_pins_hold_the_closure_of_each_architecture() {
    let packages = committed_definition().packages;

    for arch in Arch::ALL {
        assert_eq!(packages.iter().filter(|pin| pin.arch == arch).count(), 49);
    }
    // The two architecture-independent packages are written once.
    let text = committed();
    assert_eq!(lines_of(&text, "package ").len(), 96);
    assert_eq!(lines_of(&text, "package all ").len(), 2);
}

#[test]
fn short_pins_are_the_committed_pins_with_fewer_packages() {
    let entries = |text: &str, packages: bool| -> Vec<String> {
        text.lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .filter(|line| line.starts_with("package ") == packages)
            .map(str::to_owned)
            .collect()
    };
    let (short, full) = (short_pins(), committed());

    assert_eq!(entries(&short, false), entries(&full, false));
    let packages = entries(&short, true);
    let committed_packages = entries(&full, true);
    assert_eq!(packages.len(), REQUIRED.len() * Arch::ALL.len());
    for line in packages {
        assert!(committed_packages.contains(&line), "{line}");
    }
}

#[test]
fn parse_missing_arm64_pin_reports_missing_arch() {
    let text = without_lines(
        &without_lines(&short_pins(), "image-platform arm64 "),
        "package arm64 ",
    );
    // The arm64 platform and its seven packages.
    assert_eq!(short_pins().lines().count() - text.lines().count(), 8);

    assert_eq!(
        errors(&text),
        vec![DefinitionError::MissingArch { arch: "arm64" }]
    );
}

#[test]
fn parse_fileserver_at_other_version_reports_required_pin_wrong() {
    let text = with_line(&committed(), AMD64_FILESERVER, |line| {
        planted(
            &planted(line, " 1.8.13.2-1 ", " 1.8.14-1 "),
            "_1.8.13.2-1_",
            "_1.8.14-1_",
        )
    });

    assert_eq!(
        errors(&text),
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
    let text = with_line(&committed(), "cell ", |line| {
        planted(
            line,
            " test.ironafs.invalid TEST.IRONAFS.INVALID",
            " example.org EXAMPLE.ORG",
        )
    });

    assert_eq!(
        errors(&text),
        vec![DefinitionError::NotSynthetic {
            line: line_of(&text, "cell ")
        }]
    );
}

#[test]
fn parse_duplicate_package_reports_duplicate() {
    let text = with_line(&committed(), AMD64_KDC, |line| format!("{line}\n{line}"));
    let lines = lines_of(&text, AMD64_KDC);
    assert_eq!(lines.len(), 2);

    // The second occurrence is the duplicate.
    assert_eq!(
        errors(&text),
        vec![DefinitionError::Duplicate {
            line: lines[1],
            what: "package amd64 krb5-kdc".into()
        }]
    );
}

#[test]
fn parse_errors_are_all_reported_not_first_only() {
    let text = floating_fileserver(&short_kdc_digest(&committed()));

    assert_eq!(
        errors(&text),
        vec![
            DefinitionError::BadDigest {
                line: line_of(&text, AMD64_KDC)
            },
            DefinitionError::FloatingVersion {
                line: line_of(&text, AMD64_FILESERVER),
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
fn parse_ca_member_with_a_malformed_escape_reports_malformed() {
    let accepted = format!("{}ca-member mozilla/F\\305\\221.crt\n", committed());
    assert!(parse(&accepted).is_ok());
    for member in [
        // A backslash starts only an escape tar's escape quoting writes:
        // a backslash, a control letter, or three octal digits for a byte.
        "mozilla/x\\.crt",
        "mozilla/x\\30.crt",
        "mozilla/x\\38a.crt",
        "mozilla/x\\400.crt",
        "mozilla/x\\q.crt",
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
fn parse_ca_member_with_every_escape_tar_writes_is_accepted() {
    // GNU tar's escape quoting writes a backslash in a name as two, and
    // these control characters as a backslash and a letter.
    for member in [
        "mozilla/a\\\\b.crt",
        "mozilla/x\\\\101.crt",
        "mozilla/a\\a\\b\\f\\n\\r\\t\\vb.crt",
    ] {
        let text = format!("{}ca-member {member}\n", committed());

        assert!(
            parse(&text).is_ok_and(|definition| definition
                .ca
                .members
                .iter()
                .any(|listed| listed == member)),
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

/// The 1-based number of the first line starting with `prefix`.
#[track_caller]
pub(in crate::cell) fn line_of(text: &str, prefix: &str) -> usize {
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
fn load_returns_the_text_and_definition_of_the_pin_file_under_the_root() {
    let root = crate::fixture::test_dir("cell-definition-load").unwrap();
    let dir = root.join("crates").join("xtask").join("cell");
    std::fs::create_dir_all(&dir).unwrap();
    let text = format!("# A pin file under a scratch root.\n{}", committed());
    std::fs::write(dir.join("pins.txt"), &text).unwrap();

    assert_eq!(
        super::load(&root),
        Ok((text.clone(), parse(&text).unwrap()))
    );
    std::fs::remove_dir_all(&root).unwrap();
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

#[test]
fn exact_version_refuses_an_epoch_that_is_not_a_number_or_has_no_version() {
    assert!(super::exact_version("12:1.0"));
    for version in ["1x:1.0", "1.0:1.0", "1-1:1.0", "1:", "1:a1", "1::1"] {
        assert!(!super::exact_version(version), "{version}");
    }
}

#[test]
fn exact_version_refuses_an_empty_debian_revision() {
    assert!(super::exact_version("1.2-1"));
    for version in ["1.2-", "1:1.2-", "1.2--"] {
        assert!(!super::exact_version(version), "{version}");
    }
}

#[test]
fn pool_arch_refuses_a_version_whose_epoch_is_not_a_number() {
    let file = "pool/main/k/krb5/krb5-kdc_1.21.3_amd64.deb";

    assert_eq!(super::pool_arch(file, "krb5-kdc", "1x:1.21.3"), None);
    assert_eq!(super::pool_arch(file, "krb5-kdc", "x:1.21.3"), None);
}

#[test]
fn parse_ca_package_with_a_malformed_epoch_reports_malformed() {
    let text = committed().replace(
        "ca-package ca-certificates 20250419 ",
        "ca-package ca-certificates 1x:20250419 ",
    );
    let line = line_of(&text, "ca-package");

    assert_eq!(errors(&text), vec![DefinitionError::Malformed { line }]);
}

/// The entries the CA bootstrap added to the pin file, as `source` picks
/// them: the snapshot's release, the CA package, the bundle and the
/// distinct certificate files.
#[derive(Debug)]
struct Added {
    release: Digest,
    ca: CaPin,
    /// The `ca-member` lines' order in the file.
    listed: Vec<String>,
    /// The pin file: the committed one with these entries in place of its
    /// own, in an order `source` picks.
    text: String,
}

fn added(source: &mut Source) -> Added {
    let version = format!("{}.{}", source.u16(), source.u8());
    let count = source.usize_in(1..=6);
    let listed: Vec<String> = (0..count)
        .map(|position| {
            let directory = *source.pick(&["mozilla/", "mozilla/extra/", ""]);
            if directory.is_empty() {
                source.mark_label("a member at the top");
            }
            let name = *source.pick(&["Root", "F\\305\\221", "A_B=C+D-E.F"]);
            if name.contains('\\') {
                source.mark_label("an escaped byte");
            }
            format!("{directory}{name}{position}.crt")
        })
        .collect();
    let mut members = listed.clone();
    members.sort();
    let ca = CaPin {
        name: "ca-certificates".to_owned(),
        filename: format!("pool/main/c/ca-certificates/ca-certificates_{version}_all.deb"),
        version,
        size: source.u64_in(1..=u64::MAX),
        sha256: any_digest(source),
        bundle: any_digest(source),
        members,
    };
    let release = any_digest(source);
    let mut lines = vec![
        format!("snapshot-release {release}"),
        format!(
            "ca-package {} {} {} {} {}",
            ca.name, ca.version, ca.size, ca.sha256, ca.filename
        ),
        format!("ca-bundle {}", ca.bundle),
    ];
    lines.extend(listed.iter().map(|member| format!("ca-member {member}")));
    let blanks = source.usize_in(0..=3);
    if blanks > 0 {
        source.mark_label("blank or comment lines");
    }
    for _ in 0..blanks {
        let at = source.usize_in(0..=lines.len());
        lines.insert(at, (*source.pick(&["", "# a comment", "   "])).to_owned());
    }
    let turn = source.usize_in(0..=lines.len() - 1);
    if turn > 0 {
        source.mark_label("entries in a rotated order");
    }
    lines.rotate_left(turn);
    let kept = without_lines(&without_lines(&committed(), "snapshot-release "), "ca-");
    let text = lines.iter().fold(kept, |text, line| text + line + "\n");
    Added {
        release,
        ca,
        listed,
        text,
    }
}

#[test]
fn parse_reads_back_the_release_and_ca_entries_it_is_given() {
    Property::new("parse: the release and CA entries are read back exactly")
        .require_label("a member at the top", 64)
        .require_label("an escaped byte", 64)
        .require_label("blank or comment lines", 64)
        .require_label("entries in a rotated order", 64)
        .check(added, |added| {
            let definition = parse(&added.text).unwrap();
            assert_eq!(definition.snapshot.release, added.release);
            assert_eq!(definition.ca, added.ca);
        });
}

/// The ways [`parse_refuses_a_bad_repeated_or_missing_release_or_ca_entry`]
/// spoils a pin file, in the order its generator picks them.
const PIN_REFUSALS: [&str; 8] = [
    "a bad member path",
    "a member repeated",
    "a bad CA package size",
    "a CA package for one architecture",
    "the CA package repeated",
    "a bad digest",
    "a digest entry repeated",
    "an entry missing",
];

#[test]
fn parse_refuses_a_bad_repeated_or_missing_release_or_ca_entry() {
    let mut property =
        Property::new("parse: a bad, repeated or missing release or CA entry is refused");
    for label in PIN_REFUSALS {
        property = property.require_label(label, 10);
    }
    property.check(
        |source| {
            let added = added(source);
            let word: String = source
                .ascii_string(6)
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect();
            let ca = &added.ca;
            let package = |size: &str, filename: &str| {
                format!(
                    "ca-package {} {} {size} {} {filename}",
                    ca.name, ca.version, ca.sha256
                )
            };
            let kind = source.usize_in(0..=7);
            source.mark_label(PIN_REFUSALS[kind]);
            let (line, expected): (String, fn(usize, &str) -> DefinitionError) = match kind {
                0 => {
                    let member = match source.usize_in(0..=5) {
                        0 => format!("../{word}.crt"),
                        1 => format!("mozilla//{word}.crt"),
                        2 => format!("/{word}.crt"),
                        3 => format!("mozilla/{word}.pem"),
                        4 => format!("mozilla/{word}*.crt"),
                        _ => format!("mozilla/./{word}.crt"),
                    };
                    (format!("ca-member {member}"), |line, _| {
                        DefinitionError::Malformed { line }
                    })
                }
                1 => {
                    let member = source.pick(&added.listed).clone();
                    (format!("ca-member {member}"), |line, text| {
                        DefinitionError::Duplicate {
                            line,
                            what: text.to_owned(),
                        }
                    })
                }
                2 => {
                    let size = *source.pick(&["0", "x", "-1", "18446744073709551616"]);
                    (package(size, &ca.filename), |line, _| {
                        DefinitionError::Malformed { line }
                    })
                }
                3 => {
                    let filename = ca.filename.replace("_all.deb", "_amd64.deb");
                    (package(&ca.size.to_string(), &filename), |line, _| {
                        DefinitionError::Malformed { line }
                    })
                }
                4 => (package(&ca.size.to_string(), &ca.filename), |line, _| {
                    DefinitionError::Duplicate {
                        line,
                        what: "ca-package".to_owned(),
                    }
                }),
                5 => {
                    let key = *source.pick(&["ca-bundle", "snapshot-release"]);
                    let digest = any_digest(source).to_string();
                    let short = digest.get(1..).unwrap().to_owned();
                    (format!("{key} {short}"), |line, _| {
                        DefinitionError::BadDigest { line }
                    })
                }
                6 => {
                    let key = *source.pick(&["ca-bundle", "snapshot-release"]);
                    (format!("{key} {}", any_digest(source)), |line, text| {
                        DefinitionError::Duplicate {
                            line,
                            what: text.split(' ').next().unwrap().to_owned(),
                        }
                    })
                }
                _ => {
                    let key =
                        *source.pick(&["snapshot-release", "ca-package", "ca-bundle", "ca-member"]);
                    let text = without_lines(&added.text, &format!("{key} "));
                    return (text, vec![DefinitionError::Missing(key)]);
                }
            };
            let text = format!("{}{line}\n", added.text);
            let number = text.lines().count();
            (text, vec![expected(number, &line)])
        },
        |(text, expected)| assert_eq!(&errors(text), expected),
    );
}

#[test]
fn parse_any_change_to_a_pin_file_gives_an_answer_not_a_panic() {
    Property::new("parse: arbitrary changes to a pin file never panic")
        .require_label("several changes", 64)
        .require_label("a line split", 32)
        .check(
            |source| {
                let mut text: Vec<char> = added(source).text.chars().collect();
                let changes = source.usize_in(1..=6);
                if changes > 1 {
                    source.mark_label("several changes");
                }
                for _ in 0..changes {
                    let at = source.usize_in(0..=text.len() - 1);
                    let replacement = *source.pick(&[' ', '/', '.', '*', '\u{e9}', '\n', '0', 'x']);
                    if replacement == '\n' {
                        source.mark_label("a line split");
                    }
                    text[at] = replacement;
                }
                text.into_iter().collect::<String>()
            },
            |text| {
                if let Err(errors) = parse(text) {
                    assert_ne!(errors, vec![]);
                }
            },
        );
}
