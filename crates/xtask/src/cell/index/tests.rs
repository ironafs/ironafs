// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the signers, the verified release text and the
//! `Packages` index.

use super::{IndexError, Record, parse_packages, release_entry, signers};
use crate::cell::definition::Digest;

const PACKAGES_SHA256: &str = "f97011263173eaccb1a215a28a6ec7ba1f6e5cebd8bb68e8fa0475b1d4021161";

/// A verified release text in the shape `sqv` writes it: an MD5 list the
/// reader ignores, then the SHA-256 list.
fn release() -> String {
    format!(
        "Origin: Debian\n\
         Suite: stable\n\
         Codename: trixie\n\
         MD5Sum:\n \
         83dce22379ce93c48a0ab7ada402b395 56162922 main/binary-arm64/Packages\n\
         SHA256:\n \
         be16b37b2f740f066ea93d35d56f04f94d63693e5a3eb421b052bf86fae75bcd  9614192 main/binary-arm64/Packages.xz\n \
         {PACKAGES_SHA256} 56162922 main/binary-arm64/Packages\n \
         {} 55000000 main/binary-amd64/Packages\n",
        "1".repeat(64)
    )
}

fn digest(text: &str) -> Digest {
    Digest::parse_hex(text).unwrap()
}

#[test]
fn signers_reads_fingerprint_lines() {
    assert_eq!(
        signers(
            b"04B54C3CDCA79751B16BC6B5225629DF75B188BD\n41587F7DB8C774BCCF131416762F67A0B2C39DE4\n"
        ),
        Ok(vec![
            "04B54C3CDCA79751B16BC6B5225629DF75B188BD".to_owned(),
            "41587F7DB8C774BCCF131416762F67A0B2C39DE4".to_owned(),
        ])
    );
}

#[test]
fn signers_none_or_other_text_is_refused() {
    for stdout in [
        &b""[..],
        b"\n",
        b"04b54c3cdca79751b16bc6b5225629df75b188bd\n",
        b"04B54C3CDCA79751B16BC6B5225629DF75B188B\n",
        b"04B54C3CDCA79751B16BC6B5225629DF75B188BD\nGood signature\n",
    ] {
        assert_eq!(signers(stdout), Err(IndexError::NoSigner), "{stdout:?}");
    }
}

#[test]
fn release_entry_reads_the_sha256_entry_for_the_path() {
    assert_eq!(
        release_entry(release().as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Ok((56_162_922, digest(PACKAGES_SHA256)))
    );
}

#[test]
fn release_entry_never_reads_the_md5_list() {
    let text = release().replace(
        &format!(" {PACKAGES_SHA256} 56162922 main/binary-arm64/Packages\n"),
        "",
    );

    assert_eq!(
        release_entry(text.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseEntry {
            path: "main/binary-arm64/Packages".to_owned(),
            count: 0
        })
    );
}

#[test]
fn release_entry_listed_twice_is_refused() {
    let text = format!(
        "{} {PACKAGES_SHA256} 56162922 main/binary-arm64/Packages\n",
        release()
    );

    assert_eq!(
        release_entry(text.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseEntry {
            path: "main/binary-arm64/Packages".to_owned(),
            count: 2
        })
    );
}

#[test]
fn release_for_another_suite_is_refused() {
    let text = release().replace("Codename: trixie", "Codename: bookworm");

    assert_eq!(
        release_entry(text.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::WrongSuite {
            expected: "trixie".to_owned(),
            found: Some("stable".to_owned())
        })
    );
}

#[test]
fn release_malformed_line_is_refused() {
    let short = release().replace(&format!("{PACKAGES_SHA256} 56162922"), PACKAGES_SHA256);
    let stray = format!("{}not a field\n", release());

    assert_eq!(
        release_entry(short.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseMalformed { line: 8 })
    );
    assert_eq!(
        release_entry(stray.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseMalformed { line: 10 })
    );
}

const CA_RECORD: &str = "Package: ca-certificates\n\
Version: 20250419\n\
Installed-Size: 390\n\
Architecture: all\n\
Depends: openssl (>= 1.1.1), debconf (>= 0.5) | debconf-2.0\n\
Description: Common CA certificates\n \
This package includes PEM files of CA certificates.\n \
.\n \
Second paragraph.\n\
Multi-Arch: foreign\n\
Filename: pool/main/c/ca-certificates/ca-certificates_20250419_all.deb\n\
Size: 161704\n\
MD5sum: ea04777e0779a9e36b0a13bac0e61b4b\n\
SHA256: ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184\n";

const KDC_RECORD: &str = "Package: krb5-kdc\n\
Source: krb5\n\
Version: 1.21.3-5+deb13u1\n\
Architecture: arm64\n\
Filename: pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_arm64.deb\n\
Size: 190000\n\
sha256: 43329914d5743bb4a9ebb7e427a05e813c4515a59d18feaa7299e14aa10f2b2c\n";

fn two_records() -> String {
    format!("{CA_RECORD}\n{KDC_RECORD}")
}

#[test]
fn parse_packages_reads_each_record() {
    let index = parse_packages(two_records().as_bytes()).unwrap();

    assert_eq!(
        index.get("ca-certificates", "20250419", "all"),
        Some(&Record {
            package: "ca-certificates".to_owned(),
            version: "20250419".to_owned(),
            architecture: "all".to_owned(),
            filename: "pool/main/c/ca-certificates/ca-certificates_20250419_all.deb".to_owned(),
            size: 161_704,
            sha256: Some(digest(
                "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184"
            )),
            md5: Some([
                0xea, 0x04, 0x77, 0x7e, 0x07, 0x79, 0xa9, 0xe3, 0x6b, 0x0a, 0x13, 0xba, 0xc0, 0xe6,
                0x1b, 0x4b
            ]),
        })
    );
    // Field names are read without regard to case; a record with no MD5
    // has none.
    let kdc = index.get("krb5-kdc", "1.21.3-5+deb13u1", "arm64").unwrap();
    assert_eq!(kdc.md5, None);
    assert_eq!(
        kdc.sha256,
        Some(digest(
            "43329914d5743bb4a9ebb7e427a05e813c4515a59d18feaa7299e14aa10f2b2c"
        ))
    );
    assert_eq!(index.get("krb5-kdc", "1.21.3-5+deb13u1", "amd64"), None);
    assert_eq!(index.get("krb5-kdc", "1.21.3-5", "arm64"), None);
}

#[test]
fn parse_packages_record_without_sha256_has_none() {
    let text = CA_RECORD.replace(
        "SHA256: ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184\n",
        "",
    );

    let index = parse_packages(text.as_bytes()).unwrap();

    assert_eq!(
        index
            .get("ca-certificates", "20250419", "all")
            .unwrap()
            .sha256,
        None
    );
}

#[test]
fn parse_packages_duplicate_record_is_refused() {
    let text = format!("{CA_RECORD}\n{CA_RECORD}");

    assert_eq!(
        parse_packages(text.as_bytes()),
        Err(IndexError::DuplicateRecord {
            package: "ca-certificates".to_owned(),
            version: "20250419".to_owned(),
            architecture: "all".to_owned(),
        })
    );
}

#[test]
fn parse_packages_malformed_records_are_refused() {
    let line = |text: &str, prefix: &str| {
        text.lines()
            .position(|line| line.starts_with(prefix))
            .unwrap()
            + 1
    };
    let two = two_records();
    let cases = [
        // A field read twice in one record.
        (
            two.replacen("Size: 161704\n", "Size: 161704\nsize: 1\n", 1),
            "size: 1",
        ),
        // A field read for the record continued onto a second line.
        (
            two.replacen("Size: 161704\n", "Size: 161704\n 5\n", 1),
            " 5",
        ),
        // A value of two words, a size that is not a number, a hash of
        // the wrong length, an empty value, a line with no colon.
        (
            two.replacen("Version: 20250419", "Version: 2025 0419", 1),
            "Version: 2025",
        ),
        (two.replacen("Size: 161704", "Size: big", 1), "Package: ca"),
        (
            two.replacen("MD5sum: ea04", "MD5sum: a04", 1),
            "Package: ca",
        ),
        (
            two.replacen("Architecture: all", "Architecture:", 1),
            "Architecture:",
        ),
        (
            two.replacen("Multi-Arch: foreign", "Multi-Arch foreign", 1),
            "Multi-Arch",
        ),
        // A record missing a required field.
        (
            two.replacen("Filename: pool/main/k/", "X-Filename: pool/main/k/", 1),
            "Package: krb5",
        ),
    ];

    for (text, prefix) in cases {
        assert_eq!(
            parse_packages(text.as_bytes()),
            Err(IndexError::PackagesMalformed {
                line: line(&text, prefix)
            }),
            "{prefix}"
        );
    }
}

#[test]
fn parse_packages_reads_bytes_that_are_not_utf8_outside_its_fields() {
    let text = [
        CA_RECORD
            .replace("Second paragraph.", "Second \u{fffd}")
            .as_bytes(),
        b"X-Note: \xff\xfe\n",
    ]
    .concat();

    assert!(
        parse_packages(&text)
            .unwrap()
            .get("ca-certificates", "20250419", "all")
            .is_some()
    );
}

#[test]
fn parse_packages_empty_index_has_no_records() {
    assert_eq!(
        parse_packages(b"")
            .unwrap()
            .get("ca-certificates", "20250419", "all"),
        None
    );
}
