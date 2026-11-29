// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the CA package's certificate files, comparing them
//! and the package's index record with the pin, and scoping the bundle.

use super::{
    BUILD, CaError, DOWNLOADS, FETCH, LIST, apt_options, check_index, compare_members,
    listed_members,
};
use crate::cell::definition::{CaPin, Digest, parse};
use crate::cell::index::parse_packages;
use crate::cell::{archive, install};

fn pin() -> CaPin {
    parse(include_str!("../../../cell/pins.txt")).unwrap().ca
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
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();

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
