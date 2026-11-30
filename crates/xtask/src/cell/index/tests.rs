// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the signers, the verified release text and the
//! `Packages` index.

use ironafs_test_support::{Property, Source};

use super::{IndexError, Record, parse_packages, release_entry, signers};
use crate::cell::definition::{Digest, hex_bytes};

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

#[test]
fn release_continuation_before_any_field_is_refused() {
    let orphan = format!(" continued\n{}", release());

    assert_eq!(
        release_entry(orphan.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseMalformed { line: 1 })
    );
}

#[test]
fn release_entry_reads_tab_indented_continuations() {
    let tabbed = release().replace("\n ", "\n\t");

    assert_eq!(
        release_entry(tabbed.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Ok((56_162_922, digest(PACKAGES_SHA256)))
    );
}

#[test]
fn release_inline_text_after_sha256_is_refused() {
    let inline = release().replace("SHA256:\n", "SHA256: junk\n");

    assert_eq!(
        release_entry(inline.as_bytes(), "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseMalformed { line: 6 })
    );
}

#[test]
fn release_not_utf8_is_refused_at_its_line() {
    let text = release();
    let mut bytes = text.clone().into_bytes();
    bytes[text.find("Codename").unwrap()] = 0xff;

    assert_eq!(
        release_entry(&bytes, "trixie", "main/binary-arm64/Packages"),
        Err(IndexError::ReleaseMalformed { line: 3 })
    );
}

#[test]
fn signers_refusal_names_a_line_that_is_not_a_fingerprint() {
    let shown = signers(b"04B54C3CDCA79751B16BC6B5225629DF75B188BD\nGood signature\n")
        .unwrap_err()
        .to_string();

    assert_eq!(
        shown,
        "sqv printed no signer of the snapshot's release file, or a line that is not a \
         signer's fingerprint"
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
fn parse_packages_continuation_before_a_records_first_field_is_refused() {
    // At the start of the index, and at the start of the second record.
    let first = format!(" continued\n{}", two_records());
    let second = format!("{CA_RECORD}\n continued\n{KDC_RECORD}");

    assert_eq!(
        parse_packages(first.as_bytes()),
        Err(IndexError::PackagesMalformed { line: 1 })
    );
    assert_eq!(
        parse_packages(second.as_bytes()),
        Err(IndexError::PackagesMalformed {
            line: CA_RECORD.lines().count() + 2
        })
    );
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
    assert_eq!(parse_packages(b"").unwrap().records.len(), 0);
}

/// Hexadecimal digits of `count` bytes drawn from `source`.
fn hex(source: &mut Source, count: usize) -> String {
    (0..count).fold(String::new(), |text, _| {
        text + &format!("{:02x}", source.u8())
    })
}

/// A digest of bytes `source` picks, for every cell test's generator.
pub(in crate::cell) fn any_digest(source: &mut Source) -> Digest {
    Digest(std::array::from_fn(|_| source.u8()))
}

/// `name` with each letter in a case `source` picks: the index's field
/// names, and apt's configuration keys, are matched without regard to
/// case.
pub(in crate::cell) fn any_case(source: &mut Source, name: &str) -> String {
    name.chars()
        .map(|c| {
            if source.bool() {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect()
}

/// Records with distinct package, version and architecture keys, and the
/// `Packages` text that lists them, with the fields in any order and case,
/// with fields the reader does not read, some of them continued.
fn records_and_text(source: &mut Source) -> (Vec<Record>, String) {
    let count = source.usize_in(0..=6);
    source.mark_label(match count {
        0 => "no record",
        1 => "one record",
        _ => "several records",
    });
    let mut records: Vec<Record> = Vec::new();
    for position in 0..count {
        let package = format!("pkg{position}-{}", source.u8());
        let version = format!("{}.{}-{}", source.u8(), source.u16(), source.u8());
        let architecture = (*source.pick(&["all", "amd64", "arm64"])).to_owned();
        records.push(Record {
            filename: format!("pool/main/p/{package}/{package}_{version}_{architecture}.deb"),
            package,
            version,
            architecture,
            size: source.u64(),
            sha256: source.option_of(any_digest),
            md5: source.option_of(|source| hex_bytes(&hex(source, 16)).unwrap()),
        });
    }
    if records.iter().any(|record| record.sha256.is_none()) {
        source.mark_label("a record without SHA-256");
    }
    if records.iter().any(|record| record.md5.is_none()) {
        source.mark_label("a record without MD5");
    }
    let text = records.iter().fold(String::new(), |text, record| {
        let mut fields = vec![
            (any_case(source, "Package"), record.package.clone()),
            (any_case(source, "Version"), record.version.clone()),
            (
                any_case(source, "Architecture"),
                record.architecture.clone(),
            ),
            (any_case(source, "Filename"), record.filename.clone()),
            (any_case(source, "Size"), record.size.to_string()),
            (
                "Description".to_owned(),
                "a package\n continued\n .\n".trim_end().to_owned(),
            ),
        ];
        if let Some(sha256) = record.sha256 {
            fields.push((any_case(source, "SHA256"), sha256.to_string()));
        }
        if let Some(md5) = record.md5 {
            let md5 = md5
                .iter()
                .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"));
            fields.push((any_case(source, "MD5sum"), md5));
        }
        // A seeded rotation puts the fields in another order.
        let turn = source.usize_in(0..=fields.len() - 1);
        if turn > 0 {
            source.mark_label("fields in a rotated order");
        }
        fields.rotate_left(turn);
        let body = fields.iter().fold(String::new(), |body, (name, value)| {
            body + name + ": " + value + "\n"
        });
        if text.is_empty() {
            body
        } else {
            text + "\n" + &body
        }
    });
    (records, text)
}

#[test]
fn parse_packages_reads_back_every_record_it_is_given() {
    Property::new("parse_packages: every listed record is read back exactly")
        .require_label("no record", 10)
        .require_label("one record", 10)
        .require_label("several records", 64)
        .require_label("a record without SHA-256", 64)
        .require_label("a record without MD5", 64)
        .require_label("fields in a rotated order", 64)
        .check(records_and_text, |(records, text)| {
            let index = parse_packages(text.as_bytes()).unwrap();
            assert_eq!(index.records.len(), records.len());
            for record in records {
                assert_eq!(
                    index.get(&record.package, &record.version, &record.architecture),
                    Some(record)
                );
            }
        });
}

#[test]
fn parse_packages_refuses_a_key_listed_twice() {
    Property::new("parse_packages: a repeated key is refused")
        .require_label("no record", 10)
        .require_label("one record", 10)
        .require_label("several records", 64)
        .require_label("a record without SHA-256", 64)
        .require_label("a record without MD5", 64)
        .require_label("fields in a rotated order", 64)
        .require_label("a record to repeat", 128)
        .check(
            |source| {
                let (mut records, text) = records_and_text(source);
                records.truncate(1);
                if !records.is_empty() {
                    source.mark_label("a record to repeat");
                }
                (records, text)
            },
            |(records, text)| {
                let Some(first) = records.first() else {
                    return;
                };
                let first_text = text.split("\n\n").next().unwrap();
                let twice = format!("{text}\n\n{first_text}\n");
                assert_eq!(
                    parse_packages(twice.as_bytes()),
                    Err(IndexError::DuplicateRecord {
                        package: first.package.clone(),
                        version: first.version.clone(),
                        architecture: first.architecture.clone(),
                    })
                );
            },
        );
}

#[test]
fn parse_packages_any_bytes_give_an_index_or_a_refusal() {
    Property::new("parse_packages: arbitrary bytes never panic")
        .require_label("bytes changed", 64)
        .require_label("bytes added", 64)
        .check(
            |source| {
                let (_, text) = records_and_text(source);
                let mut bytes = text.into_bytes();
                for _ in 0..source.usize_in(0..=4) {
                    if bytes.is_empty() {
                        break;
                    }
                    source.mark_label("bytes changed");
                    let at = source.usize_in(0..=bytes.len() - 1);
                    bytes[at] = *source.pick(&[b'\n', b' ', b'\t', b':', b'#', 0xff, b'x']);
                }
                let added = source.bytes(0..=16);
                if !added.is_empty() {
                    source.mark_label("bytes added");
                }
                bytes.extend(added);
                bytes
            },
            |bytes| {
                if let Err(error) = parse_packages(bytes) {
                    assert!(
                        matches!(
                            error,
                            IndexError::PackagesMalformed { .. }
                                | IndexError::DuplicateRecord { .. }
                        ),
                        "{error:?}"
                    );
                }
            },
        );
}

/// A release text listing `entries` under `SHA256:`, after an MD5 list of
/// the same paths, with fields the reader does not read.
fn release_text(entries: &[(u64, Digest, String)]) -> String {
    let list = |hash: &dyn Fn(&Digest) -> String| {
        entries
            .iter()
            .fold(String::new(), |text, (size, digest, path)| {
                text + &format!(" {} {size:>9} {path}\n", hash(digest))
            })
    };
    format!(
        "Origin: Debian\nSuite: stable\nCodename: trixie\nDate: Sat, 12 Sep 2026 07:55:41 UTC\n\
         MD5Sum:\n{}SHA256:\n{}",
        list(&|digest| digest.to_string().get(..32).unwrap().to_owned()),
        list(&|digest| digest.to_string())
    )
}

/// Release entries with distinct paths.
fn entries(source: &mut Source) -> Vec<(u64, Digest, String)> {
    let count = source.usize_in(1..=6);
    if count > 1 {
        source.mark_label("several entries");
    }
    (0..count)
        .map(|position| {
            let size = source.u64();
            let digest = any_digest(source);
            let compression = *source.pick(&["", ".xz", ".gz"]);
            if !compression.is_empty() {
                source.mark_label("a compressed index");
            }
            (
                size,
                digest,
                format!("main/binary-{position}/Packages{compression}"),
            )
        })
        .collect()
}

#[test]
fn release_entry_finds_exactly_the_entry_for_the_path() {
    Property::new("release_entry: the one entry for a path is found")
        .require_label("several entries", 64)
        .require_label("a compressed index", 64)
        .require_label("an entry after the first", 64)
        .check(
            |source| {
                let entries = entries(source);
                let wanted = source.usize_in(0..=entries.len() - 1);
                if wanted > 0 {
                    source.mark_label("an entry after the first");
                }
                (entries, wanted)
            },
            |(entries, wanted)| {
                let (size, digest, path) = &entries[*wanted];
                assert_eq!(
                    release_entry(release_text(entries).as_bytes(), "trixie", path),
                    Ok((*size, *digest))
                );
            },
        );
}

#[test]
fn release_entry_refuses_a_path_listed_twice_or_another_suite() {
    Property::new("release_entry: a repeated path or another suite is refused")
        .require_label("several entries", 64)
        .require_label("a compressed index", 64)
        .check(entries, |entries| {
            let (_, _, path) = &entries[0];
            let mut twice = entries.clone();
            twice.push(entries[0].clone());
            assert_eq!(
                release_entry(release_text(&twice).as_bytes(), "trixie", path),
                Err(IndexError::ReleaseEntry {
                    path: path.clone(),
                    count: 2
                })
            );
            assert_eq!(
                release_entry(release_text(entries).as_bytes(), "forky", path),
                Err(IndexError::WrongSuite {
                    expected: "forky".to_owned(),
                    found: Some("stable".to_owned())
                })
            );
        });
}

#[test]
fn release_entry_any_bytes_give_an_entry_or_a_refusal() {
    Property::new("release_entry: arbitrary bytes never panic")
        .require_label("bytes changed", 64)
        .check(
            |source| {
                let mut bytes = release_text(&entries(source)).into_bytes();
                let changes = source.usize_in(0..=4);
                if changes > 0 {
                    source.mark_label("bytes changed");
                }
                for _ in 0..changes {
                    let at = source.usize_in(0..=bytes.len() - 1);
                    bytes[at] = *source.pick(&[b'\n', b' ', b':', b'z', 0xff]);
                }
                bytes
            },
            |bytes| {
                let _ = release_entry(bytes, "trixie", "main/binary-0/Packages");
            },
        );
}

/// `count` signer fingerprints as `sqv` prints them.
fn fingerprints(source: &mut Source) -> Vec<String> {
    let count = source.usize_in(1..=4);
    (0..count)
        .map(|_| hex(source, 20).to_ascii_uppercase())
        .collect()
}

#[test]
fn signers_reads_every_fingerprint_and_refuses_any_other_line() {
    Property::new("signers: fingerprints are read, any other line refused")
        .require_label("several signers", 64)
        .require_label("the other line first", 32)
        .require_label("the other line last", 32)
        .check(
            |source| {
                let fingerprints = fingerprints(source);
                if fingerprints.len() > 1 {
                    source.mark_label("several signers");
                }
                let at = source.usize_in(0..=fingerprints.len());
                if at == 0 {
                    source.mark_label("the other line first");
                } else if at == fingerprints.len() {
                    source.mark_label("the other line last");
                }
                let other = (*source.pick(&[
                    "",
                    "warning: weak hash",
                    "04B54C3CDCA79751B16BC6B5225629DF75B188B",
                    "04b54c3cdca79751b16bc6b5225629df75b188bd",
                    "04B54C3CDCA79751B16BC6B5225629DF75B188BD ",
                ]))
                .to_owned();
                (fingerprints, at, other)
            },
            |(fingerprints, at, other)| {
                let text = fingerprints
                    .iter()
                    .fold(String::new(), |text, line| text + line + "\n");
                assert_eq!(signers(text.as_bytes()), Ok(fingerprints.clone()));
                let mut lines = fingerprints.clone();
                lines.insert(*at, other.clone());
                let text = lines
                    .iter()
                    .fold(String::new(), |text, line| text + line + "\n");
                assert_eq!(signers(text.as_bytes()), Err(IndexError::NoSigner));
            },
        );
}
