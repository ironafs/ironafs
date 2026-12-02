// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the CA package's certificate files, comparing them
//! and the package's index record with the pin, and scoping the bundle.

use super::{
    BUILD, CaError, DOWNLOADS, FETCH, LIST, apt_options, check_index, compare_members,
    listed_members,
};
use ironafs_test_support::{Property, Source};

use crate::cell::definition::{CaPin, Definition, Digest, parse};
use crate::cell::index::parse_packages;
use crate::cell::{archive, install};

/// The committed pin file, parsed.
fn committed() -> Definition {
    parse(include_str!("../../../cell/pins.txt")).unwrap()
}

fn pin() -> CaPin {
    committed().ca
}

fn small_pin() -> CaPin {
    CaPin {
        members: vec!["mozilla/A.crt".to_owned(), "mozilla/B.crt".to_owned()],
        ..pin()
    }
}

#[test]
fn listed_members_keeps_only_certificate_files_under_the_directory() {
    let listing = "./\n./usr/sbin/update-ca-certificates\n./usr/share/ca-certificates/\n\
                   ./usr/share/ca-certificates/mozilla/\n./usr/share/ca-certificates/mozilla/A.crt\n\
                   ./usr/share/doc/ca-certificates/examples/Local_Root_CA.crt\n\
                   ./usr/share/ca-certificates/mozilla/F\\305\\221.crt\n";

    assert_eq!(
        listed_members(listing),
        vec![
            "mozilla/A.crt".to_owned(),
            "mozilla/F\\305\\221.crt".to_owned()
        ]
    );
}

#[test]
fn compare_members_exact_set_is_accepted_in_any_order() {
    let listed = vec!["mozilla/B.crt".to_owned(), "mozilla/A.crt".to_owned()];

    assert_eq!(compare_members(&small_pin(), &listed), Ok(()));
}

#[test]
fn compare_members_reports_missing_extra_and_repeated_files() {
    let listed = vec![
        "mozilla/A.crt".to_owned(),
        "mozilla/C.crt".to_owned(),
        "mozilla/A.crt".to_owned(),
    ];

    assert_eq!(
        compare_members(&small_pin(), &listed),
        Err(CaError::Members {
            missing: vec!["mozilla/B.crt".to_owned()],
            extra: vec!["mozilla/C.crt".to_owned(), "mozilla/A.crt".to_owned()],
        })
    );
}

fn record(pin: &CaPin, filename: &str, size: u64, sha256: Digest, architecture: &str) -> String {
    format!(
        "Package: {}\nVersion: {}\nArchitecture: {architecture}\nFilename: {filename}\n\
         Size: {size}\nSHA256: {sha256}\n",
        pin.name, pin.version
    )
}

#[test]
fn staged_refusal_says_whether_the_copy_was_empty_or_held_other_files() {
    assert_eq!(
        CaError::Staged { files: vec![] }.to_string(),
        "the private copy of the CA download holds no file"
    );
    assert_eq!(
        CaError::Staged {
            files: vec!["other.deb".to_owned()]
        }
        .to_string(),
        "the private copy of the CA download holds [\"other.deb\"], not the one file ca.deb"
    );
}

#[test]
fn check_index_accepts_the_pinned_record() {
    let pin = pin();
    let index = parse_packages(record(&pin, &pin.filename, pin.size, pin.sha256, "all").as_bytes())
        .unwrap();

    assert_eq!(check_index(&pin, &index), Ok(()));
}

#[test]
fn check_index_refuses_a_record_other_than_pinned() {
    let pin = pin();
    for text in [
        record(
            &pin,
            "pool/main/c/ca-certificates/other_20250419_all.deb",
            pin.size,
            pin.sha256,
            "all",
        ),
        record(&pin, &pin.filename, pin.size + 1, pin.sha256, "all"),
        record(&pin, &pin.filename, pin.size, Digest([7; 32]), "all"),
        record(&pin, &pin.filename, pin.size, pin.sha256, "arm64"),
        String::new(),
    ] {
        let index = parse_packages(text.as_bytes()).unwrap();

        assert_eq!(
            check_index(&pin, &index),
            Err(CaError::NotInIndex),
            "{text}"
        );
    }
}

#[test]
fn apt_options_scope_the_bundle_to_the_snapshot_host() {
    let definition = committed();

    assert_eq!(
        apt_options(&definition),
        [
            "-o",
            "Acquire::https::snapshot.debian.org::CaInfo=/run/ironafs-cell-trust/ca.pem",
            "-o",
            "Acquire::https::snapshot.debian.org::Verify-Peer=true",
            "-o",
            "Acquire::https::snapshot.debian.org::Verify-Host=true",
        ]
    );
}

#[test]
fn scripts_never_install_the_package_or_generate_a_bundle() {
    for script in [FETCH, LIST, BUILD] {
        assert!(!script.contains("dpkg -i"), "{script}");
        assert!(!script.contains("update-ca-certificates"), "{script}");
    }
    assert!(BUILD.contains("chmod 0644 /run/ironafs-cell-trust/ca.pem"));
}

#[test]
fn only_the_ca_fetch_turns_verification_off_and_for_the_snapshot_host_only() {
    assert!(FETCH.contains("-o \"Acquire::https::$host::Verify-Peer=false\""));
    assert!(FETCH.contains("-o \"Acquire::https::$host::Verify-Host=false\""));
    assert_eq!(FETCH.matches("=false").count(), 2, "{FETCH}");
    assert!(!FETCH.contains("Acquire::https::Verify-"), "{FETCH}");
    for script in [
        LIST,
        BUILD,
        archive::STAGE,
        archive::VERIFY,
        archive::READ_INDEX,
        archive::WRITE_SOURCES,
        archive::LIST_SOURCES,
        archive::MEASURE,
        install::DOWNLOAD,
        install::REMOVE_SOURCES,
        install::LEFT_BEHIND,
        install::INSTALL,
    ] {
        for setting in ["Verify-", "=false", "AllowInsecure", "trusted="] {
            assert!(!script.contains(setting), "{setting} in {script}");
        }
    }
}

#[test]
fn fetch_is_capped_at_the_pinned_size_and_read_only_from_its_staged_copy() {
    assert!(
        FETCH.contains("prlimit --fsize=\"$size\" /usr/lib/apt/apt-helper"),
        "{FETCH}"
    );
    for script in [LIST, BUILD] {
        assert!(script.contains("/run/ironafs-cell-ca/ca.deb"), "{script}");
        assert!(!script.contains(DOWNLOADS), "{script}");
    }
    // A fresh download directory, never one the image left behind.
    assert!(
        FETCH.contains("rm -rf /var/cache/ironafs-cell-ca\nmkdir /var/cache/ironafs-cell-ca\n"),
        "{FETCH}"
    );
    assert!(!FETCH.contains("mkdir -p"), "{FETCH}");
}

/// Distinct certificate file names, as `tar` lists them with its escape
/// quoting: some in a subdirectory, some with an escaped byte.
fn members(source: &mut Source) -> Vec<String> {
    let count = source.usize_in(1..=8);
    (0..count)
        .map(|position| {
            let directory = *source.pick(&["mozilla/", "mozilla/extra/", ""]);
            source.mark_label(match directory {
                "" => "a member at the top",
                "mozilla/" => "a member in a directory",
                _ => "a member in a subdirectory",
            });
            let escape = *source.pick(&["", "\\305\\221", "_=+-."]);
            if escape.starts_with('\\') {
                source.mark_label("an escaped byte");
            }
            format!("{directory}C{position}{escape}.crt")
        })
        .collect()
}

/// A package listing that names `members` under the certificate directory
/// in the given order, among directories and files elsewhere.
fn listing(source: &mut Source, members: &[String]) -> String {
    let mut lines: Vec<String> = members
        .iter()
        .map(|member| format!("./usr/share/ca-certificates/{member}"))
        .collect();
    let others = [
        "./",
        "./usr/share/ca-certificates/",
        "./usr/share/ca-certificates/mozilla/",
        "./usr/sbin/update-ca-certificates",
        "./usr/share/doc/ca-certificates/examples/Local_Root_CA.crt",
        "./etc/ssl/certs/ca.crt",
    ];
    let others_count = source.usize_in(0..=6);
    if others_count > 0 {
        source.mark_label("other entries in the listing");
    }
    for _ in 0..others_count {
        let at = source.usize_in(0..=lines.len());
        lines.insert(at, (*source.pick(&others)).to_owned());
    }
    lines
        .iter()
        .fold(String::new(), |text, line| text + line + "\n")
}

/// The pinned members, in byte order as the pin file holds them, and a
/// listing that names them in a seeded order.
fn pinned_and_listed(source: &mut Source) -> (CaPin, Vec<String>, String) {
    let mut listed = members(source);
    let turn = source.usize_in(0..=listed.len() - 1);
    if turn > 0 {
        source.mark_label("listed in a rotated order");
    }
    listed.rotate_left(turn);
    let text = listing(source, &listed);
    let mut sorted = listed.clone();
    sorted.sort();
    (
        CaPin {
            members: sorted,
            ..pin()
        },
        listed,
        text,
    )
}

#[test]
fn listed_members_reads_back_every_listed_certificate_file() {
    Property::new("listed_members: the certificate files are read back in order")
        .require_label("a member at the top", 64)
        .require_label("a member in a directory", 64)
        .require_label("a member in a subdirectory", 64)
        .require_label("an escaped byte", 64)
        .require_label("other entries in the listing", 64)
        .require_label("listed in a rotated order", 64)
        .check(pinned_and_listed, |(pin, listed, text)| {
            assert_eq!(&listed_members(text), listed);
            assert_eq!(compare_members(pin, &listed_members(text)), Ok(()));
        });
}

#[test]
fn compare_members_refuses_a_missing_extra_or_repeated_file() {
    Property::new("compare_members: a missing, unpinned or repeated file is refused")
        .require_label("a file missing", 32)
        .require_label("a file not pinned", 32)
        .require_label("a file repeated", 32)
        .check(
            |source| {
                let (pin, mut listed, _) = pinned_and_listed(source);
                let kind = source.usize_in(0..=2);
                source.mark_label(["a file missing", "a file not pinned", "a file repeated"][kind]);
                let at = source.usize_in(0..=listed.len() - 1);
                let expected = match kind {
                    0 => CaError::Members {
                        missing: vec![listed.remove(at)],
                        extra: vec![],
                    },
                    1 => {
                        let unpinned = "mozilla/Unpinned.crt".to_owned();
                        listed.insert(at, unpinned.clone());
                        CaError::Members {
                            missing: vec![],
                            extra: vec![unpinned],
                        }
                    }
                    _ => {
                        let repeated = listed[at].clone();
                        listed.push(repeated.clone());
                        CaError::Members {
                            missing: vec![],
                            extra: vec![repeated],
                        }
                    }
                };
                let text = listing(source, &listed);
                (pin, text, expected)
            },
            |(pin, text, expected)| {
                assert_eq!(
                    compare_members(pin, &listed_members(text)).as_ref(),
                    Err(expected)
                );
            },
        );
}
