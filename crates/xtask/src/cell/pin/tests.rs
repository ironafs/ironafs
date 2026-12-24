// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the closure apt prints, binding it to the signed
//! index, and writing it back into the pin file.

use std::fs;

use ironafs_test_support::{Property, Source};

use super::{
    BindError, Printed, PrintedHash, Resolved, check_shared, parse_print_uris, pin, render, resolve,
};
use crate::cell::Failure;
use crate::cell::archive::tests::{
    AMD64_PACKAGES, amd64_index, base_image, fixture_definition, md5_of, packages,
    script_cold_start, script_synthetic_trust, script_trust, script_trust_on, trust_results,
};
use crate::cell::definition::{Arch, Definition, Digest, PackagePin, hex_bytes, parse};
use crate::cell::index::parse_packages;
use crate::cell::index::tests::any_digest;
use crate::cell::install::PACKAGE_LIMIT;
use crate::cell::machine::tests::{BOOT, boot};
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{
    FakeRun, failed, no_such_image, ok, os, run_dir, short_pins, without_lines,
};
use crate::cell::state::{State, teardown};
use crate::files::tests::{Fault, Faults};

const SNAPSHOT: &str = "https://snapshot.debian.org/archive/debian/20261120T023438Z";
/// The fixture closure, as apt prints it for each architecture.
pub(in crate::cell) const AMD64: &str =
    include_str!("../../../tests/fixtures/cell/print-uris-amd64.txt");
pub(in crate::cell) const ARM64: &str =
    include_str!("../../../tests/fixtures/cell/print-uris-arm64.txt");

/// The arm64 lines in reverse order, so the output's order is the sort's.
fn arm64_reversed() -> String {
    ARM64
        .lines()
        .rev()
        .fold(String::new(), |text, line| text + line + "\n")
}

/// The fixture's rows as apt 3 prints them, with `MD5Sum:` for each row
/// `md5` picks, keeping the hash the scripted index lists for it.
fn as_md5(text: &str, md5: impl Fn(usize) -> bool) -> String {
    text.lines()
        .enumerate()
        .fold(String::new(), |text, (index, line)| {
            let (head, sha256) = line.split_once(" SHA256:").unwrap();
            let line = if md5(index) {
                format!("{head} MD5Sum:{}", md5_of(sha256))
            } else {
                line.to_owned()
            };
            text + &line + "\n"
        })
}

/// Scripts a clean prepare of both builders against the fixture snapshot,
/// then the two print steps' results.
pub(in crate::cell) fn script_pin(
    run: &mut FakeRun,
    definition: &Definition,
    amd64: Ran,
    arm64: Ran,
) {
    script_pin_on(run, definition, BOOT, amd64, arm64);
}

/// [`script_pin`] for builders that report the boot id `boot`.
pub(in crate::cell) fn script_pin_on(
    run: &mut FakeRun,
    definition: &Definition,
    boot: &str,
    amd64: Ran,
    arm64: Ran,
) {
    for (arch, printed) in [(Arch::Amd64, amd64), (Arch::Arm64, arm64)] {
        script_cold_start(run);
        script_trust_on(run, definition, arch, boot);
        run.script("apt-get print uris", printed);
    }
}

/// Pins the fixture definition against an engine that resolves the
/// fixtures' closure, printed as `amd64` and `arm64`, and renders the pin
/// file.
#[track_caller]
fn pin_once(name: &str, amd64: &str, arm64: &str) -> String {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", name);
    let mut run = FakeRun::strict();
    script_pin(
        &mut run,
        &definition,
        ok(amd64.as_bytes()),
        ok(arm64.as_bytes()),
    );

    let packages = pin(&mut run, &definition, boot(), &dir, &mut State::default()).unwrap();

    assert_eq!(run.unused(), Vec::<&str>::new());

    fs::remove_dir_all(&target).unwrap();
    render(&without_packages(), &packages)
}

/// The short pin file with its package lines removed.
fn without_packages() -> String {
    without_lines(&short_pins(), "package ")
}

#[test]
fn parse_print_uris_decodes_epoch() {
    let line = format!(
        "'{SNAPSHOT}/pool/main/k/krb5-config/krb5-config_2.7_all.deb' krb5-config_1%3a2.7_all.deb 2000 SHA256:{}\n",
        "0".repeat(64)
    );

    assert_eq!(
        parse_print_uris(&line, SNAPSHOT),
        Ok(vec![Printed {
            pool: "pool/main/k/krb5-config/krb5-config_2.7_all.deb".to_owned(),
            name: "krb5-config".to_owned(),
            version: "1:2.7".to_owned(),
            architecture: "all".to_owned(),
            size: 2000,
            hash: PrintedHash::Sha256(Digest([0; 32])),
        }])
    );
}

/// A row exactly as apt 3.0.4 printed it on the pinned arm64 image.
const NATIVE_ROW: &str = "'https://snapshot.debian.org/archive/debian/20261120T023438Z/pool/main/f/fstrm/libfstrm0_0.6.1-1%2bb3_arm64.deb' libfstrm0_0.6.1-1+b3_arm64.deb 20956 MD5Sum:eac772008a909e28d945baecec81bef0";

#[test]
fn parse_print_uris_reads_the_native_md5_row() {
    assert_eq!(
        parse_print_uris(NATIVE_ROW, SNAPSHOT),
        Ok(vec![Printed {
            pool: "pool/main/f/fstrm/libfstrm0_0.6.1-1+b3_arm64.deb".to_owned(),
            name: "libfstrm0".to_owned(),
            version: "0.6.1-1+b3".to_owned(),
            architecture: "arm64".to_owned(),
            size: 20956,
            hash: PrintedHash::Md5(hex_bytes("eac772008a909e28d945baecec81bef0").unwrap()),
        }])
    );
}

#[test]
fn parse_print_uris_decodes_the_quoted_url() {
    let printed = parse_print_uris(AMD64, SNAPSHOT).unwrap();

    assert_eq!(printed.len(), 7);
    assert_eq!(
        printed[0].pool,
        "pool/main/k/krb5/krb5-admin-server_1.21.3-5+deb13u1_amd64.deb"
    );
    assert_eq!(printed[0].version, "1.21.3-5+deb13u1");
    assert_eq!(printed[0].architecture, "amd64");
    assert_eq!(printed[0].size, 95188);
}

#[test]
fn parse_print_uris_url_outside_snapshot_reports_unexpected_output() {
    let moved = AMD64.replacen(SNAPSHOT, "https://deb.debian.org/debian", 1);

    assert_eq!(
        parse_print_uris(&moved, SNAPSHOT),
        Err(Failure::UnexpectedOutput {
            step: "apt-get print uris",
            line: 1
        })
    );
}

#[test]
fn parse_print_uris_unexpected_row_reports_unexpected_output() {
    let first = AMD64.lines().next().unwrap();
    for row in [
        // Another hash, or none.
        first.replacen("SHA256:", "SHA512:", 1),
        first.split(" SHA256:").next().unwrap().to_owned(),
        first.replacen("SHA256:", "MD5Sum:", 1),
        // A query, fragment, credentials or a dot segment in the URL.
        first.replacen("_amd64.deb'", "_amd64.deb?x=1'", 1),
        first.replacen("_amd64.deb'", "_amd64.deb#x'", 1),
        first.replacen("/pool/main/k/", "/pool/main/k@x/", 1),
        first.replacen("/pool/main/k/krb5/", "/pool/main/k/krb5/../krb5/", 1),
        first.replacen("/pool/main/k/krb5/", "/pool/main/k/krb5/./", 1),
        first.replacen("/pool/main/", "/dists/main/", 1),
        // A local name that is not the pool file's.
        first.replacen(" krb5-admin-server_", " krb5-kdc_", 1),
        first.replacen("deb13u1_amd64.deb 95188", "deb13u1_arm64.deb 95188", 1),
        first.replacen(" 95188 ", " big ", 1),
    ] {
        assert_eq!(
            parse_print_uris(&row, SNAPSHOT),
            Err(Failure::UnexpectedOutput {
                step: "apt-get print uris",
                line: 1
            }),
            "{row}"
        );
    }
}

#[test]
fn parse_print_uris_row_the_pin_file_would_refuse_reports_unexpected_output() {
    let first = AMD64.lines().next().unwrap();
    for row in [
        // A pool path or a version with characters the pin file refuses.
        first.replacen("/pool/main/k/", "/pool/main/k%3d/", 1),
        first.replacen("/pool/main/k/", "/pool/main/k%20x/", 1),
        first
            .replacen("5%2bdeb13u1_amd64.deb'", "5%2bdeb13u1%3dx_amd64.deb'", 1)
            .replacen(
                "5+deb13u1_amd64.deb 95188",
                "5+deb13u1=x_amd64.deb 95188",
                1,
            ),
        // A package name the pin file refuses.
        first
            .replacen("/krb5-admin-server_", "/Krb5-admin-server_", 1)
            .replacen(" krb5-admin-server_", " Krb5-admin-server_", 1),
    ] {
        assert_eq!(
            parse_print_uris(&row, SNAPSHOT),
            Err(Failure::UnexpectedOutput {
                step: "apt-get print uris",
                line: 1
            }),
            "{row}"
        );
    }
}

fn kdc_resolved() -> Resolved {
    Resolved {
        name: "krb5-kdc".to_owned(),
        version: "1.21.3-5+deb13u1".to_owned(),
        architecture: "amd64".to_owned(),
        filename: "pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned(),
        size: 190_828,
        sha256: Digest::parse_hex(
            "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1",
        )
        .unwrap(),
    }
}

#[test]
fn resolve_md5_row_takes_the_signed_index_sha256() {
    let rows = parse_print_uris(&as_md5(AMD64, |_| true), SNAPSHOT).unwrap();

    let resolved = resolve(&rows, &amd64_index(), Arch::Amd64, CA).unwrap();

    assert_eq!(resolved.len(), 7);
    assert_eq!(resolved[1], kdc_resolved());
}

#[test]
fn resolve_native_md5_row_takes_the_signed_index_sha256() {
    let sha256 = "d".repeat(64);
    let index = parse_packages(
        format!(
            "Package: libfstrm0\nVersion: 0.6.1-1+b3\nArchitecture: arm64\n\
             Filename: pool/main/f/fstrm/libfstrm0_0.6.1-1+b3_arm64.deb\nSize: 20956\n\
             MD5sum: eac772008a909e28d945baecec81bef0\nSHA256: {sha256}\n"
        )
        .as_bytes(),
    )
    .unwrap();
    let rows = parse_print_uris(NATIVE_ROW, SNAPSHOT).unwrap();

    let resolved = resolve(&rows, &index, Arch::Arm64, CA).unwrap();

    assert_eq!(resolved[0].sha256, Digest::parse_hex(&sha256).unwrap());
    assert_eq!(resolved[0].size, 20956);
}

#[test]
fn resolve_mixed_hash_rows_each_take_the_signed_index_sha256() {
    let rows = parse_print_uris(&as_md5(AMD64, |index| index % 2 == 0), SNAPSHOT).unwrap();

    let resolved = resolve(&rows, &amd64_index(), Arch::Amd64, CA).unwrap();

    let all_sha256 = resolve(
        &parse_print_uris(AMD64, SNAPSHOT).unwrap(),
        &amd64_index(),
        Arch::Amd64,
        CA,
    )
    .unwrap();
    assert_eq!(resolved, all_sha256);
}

/// The bootstrap's CA package, which no closure may hold.
const CA: &str = "ca-certificates";

/// The pinned CA package, as apt prints it when a closure needs it.
fn ca_row() -> String {
    format!(
        "'{SNAPSHOT}/pool/main/c/ca-certificates/ca-certificates_20250419_all.deb' \
         ca-certificates_20250419_all.deb 161704 \
         SHA256:ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184\n"
    )
}

#[test]
fn resolve_the_ca_package_is_refused_though_the_index_lists_it() {
    let rows = parse_print_uris(&format!("{AMD64}{}", ca_row()), SNAPSHOT).unwrap();

    assert_eq!(
        resolve(&rows, &amd64_index(), Arch::Amd64, CA),
        Err(Failure::Bind(BindError::Bootstrap {
            file: "ca-certificates_20250419_all.deb".to_owned()
        }))
    );
}

#[test]
fn pin_closure_holding_the_ca_package_is_refused_before_rendering() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "bootstrap");
    let mut run = FakeRun::default();
    let with_ca = format!("{AMD64}{}", ca_row());
    script_pin(
        &mut run,
        &definition,
        ok(with_ca.as_bytes()),
        ok(ARM64.as_bytes()),
    );

    assert_eq!(
        pin(&mut run, &definition, boot(), &dir, &mut State::default()),
        Err(Failure::Bind(BindError::Bootstrap {
            file: "ca-certificates_20250419_all.deb".to_owned()
        }))
    );
    fs::remove_dir_all(&target).unwrap();
}

/// The kdc row of the amd64 fixture, with `from` replaced by `to`.
fn kdc_row(from: &str, to: &str) -> Vec<Printed> {
    let line = AMD64.lines().nth(1).unwrap().replacen(from, to, 1);
    parse_print_uris(&line, SNAPSHOT).unwrap()
}

#[test]
fn resolve_row_not_bound_to_one_signed_record_is_refused() {
    let file = "krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned();
    let index = amd64_index();
    let sha256 = "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1";
    let cases = [
        // Another version, absent from the index.
        (
            parse_print_uris(
                &AMD64.lines().nth(1).unwrap().replace("deb13u1", "deb13u2"),
                SNAPSHOT,
            )
            .unwrap(),
            BindError::NoRecord {
                file: "krb5-kdc_1.21.3-5+deb13u2_amd64.deb".to_owned(),
            },
        ),
        // Another pool file name for the same package.
        (
            kdc_row("/pool/main/k/krb5/", "/pool/main/k/krb5-other/"),
            BindError::RecordDiffers {
                file: file.clone(),
                field: "pool file name",
            },
        ),
        // Another size.
        (
            kdc_row(" 190828 ", " 190829 "),
            BindError::RecordDiffers {
                file: file.clone(),
                field: "size",
            },
        ),
        // A printed SHA-256 other than the signed one.
        (
            kdc_row(sha256, &"e".repeat(64)),
            BindError::HashDiffers {
                file: file.clone(),
                algorithm: "SHA-256",
            },
        ),
        // A printed MD5 other than the signed one.
        (
            kdc_row(
                &format!("SHA256:{sha256}"),
                &format!("MD5Sum:{}", "e".repeat(32)),
            ),
            BindError::HashDiffers {
                file: file.clone(),
                algorithm: "MD5",
            },
        ),
    ];

    for (rows, expected) in cases {
        let message = format!("{expected:?}");
        assert_eq!(
            resolve(&rows, &index, Arch::Amd64, CA),
            Err(Failure::Bind(expected)),
            "{message}"
        );
    }
}

#[test]
fn resolve_record_over_the_package_limit_is_refused() {
    let size = PACKAGE_LIMIT + 1;
    let index = parse_packages(
        AMD64_PACKAGES
            .replace("Size: 190828\n", &format!("Size: {size}\n"))
            .as_bytes(),
    )
    .unwrap();

    assert_eq!(
        resolve(
            &kdc_row(" 190828 ", &format!(" {size} ")),
            &index,
            Arch::Amd64,
            CA
        ),
        Err(Failure::Bind(BindError::TooLarge {
            file: "krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned(),
            size,
        }))
    );
}

#[test]
fn resolve_row_for_another_architecture_is_refused() {
    let rows = parse_print_uris(AMD64, SNAPSHOT).unwrap();

    assert_eq!(
        resolve(&rows, &amd64_index(), Arch::Arm64, CA),
        Err(Failure::Bind(BindError::ForeignArchitecture {
            file: "krb5-admin-server_1.21.3-5+deb13u1_amd64.deb".to_owned(),
            architecture: "amd64".to_owned(),
        }))
    );
}

#[test]
fn resolve_row_printed_twice_is_refused() {
    let line = AMD64.lines().nth(1).unwrap();
    let rows = parse_print_uris(&format!("{line}\n{line}\n"), SNAPSHOT).unwrap();

    assert_eq!(
        resolve(&rows, &amd64_index(), Arch::Amd64, CA),
        Err(Failure::Bind(BindError::DuplicateRow {
            package: "krb5-kdc".to_owned(),
            file: "krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned()
        }))
    );
}

#[test]
fn resolve_second_row_for_a_printed_package_names_the_package_and_that_row() {
    let line = AMD64.lines().nth(1).unwrap();
    let other = line
        .replace("1.21.3-5%2bdeb13u1", "1.21.3-6")
        .replace("1.21.3-5+deb13u1", "1.21.3-6");
    let rows = parse_print_uris(&format!("{line}\n{other}\n"), SNAPSHOT).unwrap();

    assert_eq!(
        resolve(&rows, &amd64_index(), Arch::Amd64, CA)
            .unwrap_err()
            .to_string(),
        "apt printed package krb5-kdc a second time, in the row for \
         krb5-kdc_1.21.3-6_amd64.deb"
    );
}

#[test]
fn resolve_record_without_sha256_is_refused_whatever_the_md5() {
    let sha256 = "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1";
    let packages = AMD64_PACKAGES.replace(&format!("SHA256: {sha256}\n"), "");
    let index = parse_packages(packages.as_bytes()).unwrap();
    let rows = kdc_row(
        &format!("SHA256:{sha256}"),
        &format!("MD5Sum:{}", md5_of(sha256)),
    );

    assert_eq!(
        resolve(&rows, &index, Arch::Amd64, CA),
        Err(Failure::Bind(BindError::MissingSha256 {
            file: "krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned()
        }))
    );
}

#[test]
fn resolve_md5_row_against_a_record_without_md5_is_refused() {
    let sha256 = "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1";
    let packages = AMD64_PACKAGES.replace(&format!("MD5sum: {}\n", md5_of(sha256)), "");
    let index = parse_packages(packages.as_bytes()).unwrap();
    let rows = kdc_row(
        &format!("SHA256:{sha256}"),
        &format!("MD5Sum:{}", md5_of(sha256)),
    );

    assert_eq!(
        resolve(&rows, &index, Arch::Amd64, CA),
        Err(Failure::Bind(BindError::HashDiffers {
            file: "krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned(),
            algorithm: "MD5",
        }))
    );
}

fn shared(sha256: Digest) -> Resolved {
    Resolved {
        name: "krb5-config".to_owned(),
        version: "2.7".to_owned(),
        architecture: "all".to_owned(),
        filename: "pool/main/k/krb5-config/krb5-config_2.7_all.deb".to_owned(),
        size: 2000,
        sha256,
    }
}

#[test]
fn check_shared_accepts_a_package_in_both_closures_alike() {
    let closures = [
        (Arch::Amd64, vec![kdc_resolved(), shared(Digest([1; 32]))]),
        (Arch::Arm64, vec![shared(Digest([1; 32]))]),
    ];

    assert_eq!(check_shared(&closures), Ok(()));
}

#[test]
fn check_shared_refuses_a_package_in_one_closure_or_unalike() {
    for closures in [
        [
            (Arch::Amd64, vec![shared(Digest([1; 32]))]),
            (Arch::Arm64, vec![]),
        ],
        [
            (Arch::Amd64, vec![]),
            (Arch::Arm64, vec![shared(Digest([1; 32]))]),
        ],
        [
            (Arch::Amd64, vec![shared(Digest([1; 32]))]),
            (Arch::Arm64, vec![shared(Digest([2; 32]))]),
        ],
    ] {
        assert_eq!(
            check_shared(&closures),
            Err(Failure::Bind(BindError::SharedDiffers {
                package: "krb5-config".to_owned()
            }))
        );
    }
}

/// The architecture-independent package [`script_shared_package`] adds.
const SHARED_FILE: &str = "krb5-config_2.7_all.deb";

/// Scripts a clean prepare of both builders against the fixture snapshot,
/// each signed index also listing the architecture-independent
/// `krb5-config` 2.7 as `size` bytes, and each print step adding its row,
/// with the same size, to the fixture's closure. Returns its SHA-256.
fn script_shared_package(run: &mut FakeRun, definition: &Definition, size: u64) -> String {
    let sha256 = "c".repeat(64);
    let row = format!(
        "'{SNAPSHOT}/pool/main/k/krb5-config/{SHARED_FILE}' {SHARED_FILE} {size} MD5Sum:{}\n",
        md5_of(&sha256)
    );
    let record = format!(
        "\nPackage: krb5-config\nVersion: 2.7\nArchitecture: all\n\
         Filename: pool/main/k/krb5-config/{SHARED_FILE}\nSize: {size}\n\
         MD5sum: {}\nSHA256: {sha256}\n",
        md5_of(&sha256)
    );
    for (arch, uris) in [(Arch::Amd64, AMD64), (Arch::Arm64, ARM64)] {
        script_cold_start(run);
        script_synthetic_trust(
            run,
            definition,
            arch,
            &(packages(arch).to_owned() + &record),
        );
        run.script("apt-get print uris", ok(format!("{uris}{row}").as_bytes()));
    }
    sha256
}

#[test]
fn pin_resolves_an_architecture_independent_package_once_as_all() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "shared");
    let mut run = FakeRun::strict();
    let sha256 = script_shared_package(&mut run, &definition, 2000);

    let packages = pin(&mut run, &definition, boot(), &dir, &mut State::default()).unwrap();
    let rendered = render(&without_packages(), &packages);

    let line = format!(
        "package all krb5-config 2.7 {sha256} pool/main/k/krb5-config/krb5-config_2.7_all.deb\n"
    );
    assert_eq!(
        rendered
            .lines()
            .filter(|line| line.contains(" krb5-config "))
            .count(),
        1,
        "{rendered}"
    );
    assert!(rendered.contains(&line), "{rendered}");
    let reparsed = parse(&rendered).unwrap();
    assert_eq!(
        reparsed
            .packages
            .iter()
            .filter(|pin| pin.name == "krb5-config")
            .map(|pin| pin.arch)
            .collect::<Vec<_>>(),
        [Arch::Amd64, Arch::Arm64]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_package_at_the_package_limit_is_pinned() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "at-limit");
    let mut run = FakeRun::strict();
    let sha256 = script_shared_package(&mut run, &definition, PACKAGE_LIMIT);

    let packages = pin(&mut run, &definition, boot(), &dir, &mut State::default()).unwrap();

    assert_eq!(
        packages
            .iter()
            .filter(|pin| pin.name == "krb5-config")
            .map(|pin| (pin.arch, pin.sha256.to_string()))
            .collect::<Vec<_>>(),
        [(Arch::Amd64, sha256.clone()), (Arch::Arm64, sha256)]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_package_over_the_package_limit_is_refused_naming_its_size_and_the_limit() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "over-limit");
    let mut run = FakeRun::strict();
    let size = PACKAGE_LIMIT + 1;
    script_shared_package(&mut run, &definition, size);

    let refused = pin(&mut run, &definition, boot(), &dir, &mut State::default())
        .map(|_| ())
        .map_err(|failure| failure.to_string());

    assert_eq!(
        refused,
        Err(format!(
            "the signed index lists {SHARED_FILE} as {size} bytes, more than the \
             {PACKAGE_LIMIT} the cell downloads"
        ))
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_print_warning_on_stderr_with_a_zero_exit_is_refused() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "stderr");
    let mut run = FakeRun::default();
    let mut warned = ok(AMD64.as_bytes());
    warned.stderr = b"W: Some packages could not be authenticated\n".to_vec();
    script_pin(&mut run, &definition, warned, ok(ARM64.as_bytes()));

    let result = pin(&mut run, &definition, boot(), &dir, &mut State::default());

    assert_eq!(
        result,
        Err(Failure::Stderr {
            step: "apt-get print uris",
            line: "W: Some packages could not be authenticated".to_owned()
        })
    );
    assert_eq!(run.names().last(), Some(&"apt-get print uris"));
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_print_failure_is_a_failed_step() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "print-fails");
    let mut run = FakeRun::default();
    script_pin(
        &mut run,
        &definition,
        failed(100, b"E: Unable to locate package\n"),
        ok(ARM64.as_bytes()),
    );

    assert_eq!(
        pin(&mut run, &definition, boot(), &dir, &mut State::default()),
        Err(Failure::Step {
            name: "apt-get print uris",
            code: Some(100),
            detail: "E: Unable to locate package".to_owned(),
        })
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_print_output_not_utf8_reports_its_line() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "not-utf8");
    let mut run = FakeRun::default();
    let output = [AMD64.as_bytes(), b"'\xff'\n"].concat();
    script_pin(&mut run, &definition, ok(&output), ok(ARM64.as_bytes()));

    assert_eq!(
        pin(&mut run, &definition, boot(), &dir, &mut State::default()),
        Err(Failure::UnexpectedOutput {
            step: "apt-get print uris",
            line: 8
        })
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_output_is_sorted_and_stable() {
    let first = pin_once("stable-1", AMD64, &arm64_reversed());
    let second = pin_once("stable-2", AMD64, &arm64_reversed());

    assert_eq!(first, second);
    // The fixtures hold exactly the short pin file's packages, so that file
    // is reproduced byte for byte.
    assert_eq!(first, short_pins());
}

#[test]
fn pin_md5_rows_resolve_to_the_same_pins() {
    let md5 = pin_once("md5", &as_md5(AMD64, |_| true), &as_md5(ARM64, |_| true));
    let mixed = pin_once(
        "mixed",
        &as_md5(AMD64, |index| index % 2 == 0),
        &as_md5(ARM64, |index| index % 2 == 1),
    );

    assert_eq!(md5, short_pins());
    assert_eq!(mixed, short_pins());
}

#[test]
fn pin_checks_the_archive_signature_before_resolving() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "signature");
    let mut run = FakeRun::strict();
    script_cold_start(&mut run);
    for (name, ran) in trust_results(&definition, Arch::Amd64) {
        if name == "apt-get update" {
            let mut update = ok(b"");
            update.stderr = b"W: GPG error: InRelease: NO_PUBKEY 0000000000000000\n".to_vec();
            run.script(name, update);
            break;
        }
        run.script(name, ran);
    }

    let result = pin(&mut run, &definition, boot(), &dir, &mut State::default());

    assert_eq!(
        result,
        Err(Failure::AptReported {
            step: "apt-get update",
            line: "W: GPG error: InRelease: NO_PUBKEY 0000000000000000".to_owned()
        })
    );
    assert!(!run.names().contains(&"apt-get print uris"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn pin_teardown_removes_its_builders_and_only_the_base_it_pulled() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", "teardown");
    let mut run = FakeRun::strict();
    // The engine already holds the amd64 base, and not the arm64 one.
    run.script("inspect base image", ok(b"linux/amd64\n"));
    run.script_ok(&["start builder"]);
    script_trust(&mut run, &definition, Arch::Amd64);
    run.script("apt-get print uris", ok(AMD64.as_bytes()));
    script_cold_start(&mut run);
    script_trust(&mut run, &definition, Arch::Arm64);
    run.script("apt-get print uris", ok(ARM64.as_bytes()));
    run.script_ok(&["remove container", "remove container", "remove image"]);
    let mut state = State::default();

    pin(&mut run, &definition, boot(), &dir, &mut state).unwrap();
    teardown(&mut run, &dir, &State::load(&dir).unwrap()).unwrap();

    assert_eq!(
        run.removals(),
        [
            os(&["rm", "-f", "ironafs-cell-r1-pin-arm64"]),
            os(&["rm", "-f", "ironafs-cell-r1-pin-amd64"]),
            os(&[
                "rmi",
                "docker.io/library/debian@sha256:\
                 e529717ccc8118a0b9d38525f2b4e78cf150dbe470ad60d733c7c0023cabc3b0"
            ]),
        ]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn render_keeps_every_other_line_and_places_packages_once() {
    let definition = fixture_definition();
    let text = short_pins().replace(
        "cell test.ironafs.invalid",
        "# a note\ncell test.ironafs.invalid",
    );

    let rendered = render(&text, &definition.packages);

    assert_eq!(rendered, text);
}

#[test]
fn render_with_no_package_lines_appends_them() {
    let definition = fixture_definition();

    assert_eq!(
        render(&without_packages(), &definition.packages),
        short_pins()
    );
}

#[test]
fn render_architecture_independent_pin_not_alike_for_every_architecture_is_written_per_architecture()
 {
    let filename = "pool/main/k/krb5-config/krb5-config_2.7_all.deb";
    let pin = |arch, sha256| PackagePin {
        arch,
        name: "krb5-config".to_owned(),
        version: "2.7".to_owned(),
        sha256,
        filename: filename.to_owned(),
    };
    let line = |arch: &str, sha256: Digest| {
        format!("package {arch} krb5-config 2.7 {sha256} {filename}\n")
    };
    let cases = [
        // Pinned for one architecture only.
        (
            vec![pin(Arch::Amd64, Digest([1; 32]))],
            line("amd64", Digest([1; 32])),
        ),
        // Pinned for both, as different builds.
        (
            vec![
                pin(Arch::Amd64, Digest([1; 32])),
                pin(Arch::Arm64, Digest([2; 32])),
            ],
            line("amd64", Digest([1; 32])) + &line("arm64", Digest([2; 32])),
        ),
    ];

    for (packages, expected) in cases {
        assert_eq!(
            render(&without_packages(), &packages),
            without_packages() + &expected
        );
    }
}

#[test]
fn render_writes_every_line_it_keeps_with_a_newline_ending() {
    let definition = fixture_definition();
    let crlf = without_packages().replace('\n', "\r\n");
    let terminated = format!("{}# last\n", without_packages());
    let unterminated = format!("{}# last", without_packages());

    assert_eq!(render(&crlf, &definition.packages), short_pins());
    assert_eq!(
        render(&unterminated, &definition.packages),
        render(&terminated, &definition.packages)
    );
}

/// A package row as apt's `--print-uris` prints it, and what it should
/// read as: a name, an exact version with or without an epoch, an
/// architecture, a size and a hash of either kind.
fn printed_row(source: &mut Source) -> (String, Printed) {
    let name = format!("lib{}-{}", source.u8(), source.pick(&["dev", "1", "x.y"]));
    let epoch = if source.bool() {
        source.mark_label("a version with an epoch");
        format!("{}:", source.u8())
    } else {
        String::new()
    };
    let upstream = format!(
        "{}.{}+deb{}u{}~{}",
        source.u8(),
        source.u16(),
        source.u8(),
        source.u8(),
        source.u8()
    );
    let version = format!("{epoch}{upstream}");
    let architecture = (*source.pick(&["all", "amd64", "arm64"])).to_owned();
    if architecture == "all" {
        source.mark_label("an architecture-independent package");
    }
    let size = source.u64();
    let digest = any_digest(source);
    let hash = if source.bool() {
        source.mark_label("a SHA-256 row");
        PrintedHash::Sha256(digest)
    } else {
        source.mark_label("an MD5 row");
        PrintedHash::Md5(digest.0[..16].try_into().unwrap())
    };
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"))
    };
    let printed_hash = match hash {
        PrintedHash::Sha256(digest) => format!("SHA256:{digest}"),
        PrintedHash::Md5(md5) => format!("MD5Sum:{}", hex(&md5)),
    };
    let pool = format!("pool/main/l/{name}/{name}_{upstream}_{architecture}.deb");
    let quoted = pool.replace('+', "%2b").replace('~', "%7e");
    let file = format!("{name}_{}_{architecture}.deb", version.replace(':', "%3a"));
    let row = format!("'{SNAPSHOT}/{quoted}' {file} {size} {printed_hash}\n");
    (
        row,
        Printed {
            pool,
            name,
            version,
            architecture,
            size,
            hash,
        },
    )
}

#[test]
fn parse_print_uris_reads_every_row_it_is_given() {
    Property::new("parse_print_uris: well-formed rows are read exactly")
        .require_label("a version with an epoch", 64)
        .require_label("an architecture-independent package", 64)
        .require_label("a SHA-256 row", 64)
        .require_label("an MD5 row", 64)
        .require_label("several rows", 64)
        .check(
            |source| {
                let rows = source.vec_of(0..=5, printed_row);
                if rows.len() > 1 {
                    source.mark_label("several rows");
                }
                rows
            },
            |rows| {
                let text = rows.iter().fold(String::new(), |text, (row, _)| text + row);
                let expected: Vec<&Printed> = rows.iter().map(|(_, printed)| printed).collect();
                let read = parse_print_uris(&text, SNAPSHOT).unwrap();
                assert_eq!(read.iter().collect::<Vec<_>>(), expected);
            },
        );
}

#[test]
fn parse_print_uris_any_text_gives_rows_or_a_refusal() {
    Property::new("parse_print_uris: arbitrary text never panics")
        .require_label("characters changed", 64)
        .check(
            |source| {
                let (row, _) = printed_row(source);
                let mut chars: Vec<char> = row.chars().collect();
                let changes = source.usize_in(0..=4);
                if changes > 0 {
                    source.mark_label("characters changed");
                }
                for _ in 0..changes {
                    let at = source.usize_in(0..=chars.len() - 1);
                    chars[at] = *source.pick(&['%', '\'', ' ', '/', '_', ':', '.', '\n', 'é']);
                }
                chars.into_iter().collect::<String>() + &source.string(8)
            },
            |text| {
                if let Err(failure) = parse_print_uris(text, SNAPSHOT) {
                    assert!(
                        matches!(failure, Failure::UnexpectedOutput { .. }),
                        "{failure:?}"
                    );
                }
            },
        );
}

/// Pins the fixture definition with the run's `nth` state write failing
/// its rename, after scripting the amd64 builder and `arm64` for the arm64
/// one. Returns the result, the engine, the record and the saved state
/// file's text, all before any teardown.
fn pin_with_unpublished_record(
    name: &str,
    nth: usize,
    arm64: &[&'static str],
) -> (
    Result<Vec<PackagePin>, Failure>,
    FakeRun,
    State<Faults>,
    String,
) {
    let definition = fixture_definition();
    let (target, dir) = run_dir("pin", name);
    let mut run = FakeRun::strict();
    script_cold_start(&mut run);
    script_trust(&mut run, &definition, Arch::Amd64);
    run.script("apt-get print uris", ok(AMD64.as_bytes()));
    run.script("inspect base image", no_such_image());
    run.script_ok(arm64);
    let mut state = State::with_staging(Faults::new().fail(nth, Fault::Rename));

    let result = pin(&mut run, &definition, boot(), &dir, &mut state);

    let saved = fs::read_to_string(dir.root.join("state.txt")).unwrap();
    assert_eq!(State::load(&dir).unwrap(), state);
    assert_eq!(
        result,
        Err(Failure::Io {
            operation: "write the cell state file",
            path: dir.root.join("state.txt"),
            error: "planted staging failure".to_owned(),
        })
    );
    fs::remove_dir_all(&target).unwrap();
    (result, run, state, saved)
}

#[test]
fn pin_unpublished_arm64_pull_record_leaves_memory_and_saved_state_at_the_amd64_records() {
    let definition = fixture_definition();

    let (_, run, _, saved) = pin_with_unpublished_record("unpublished-pull", 3, &[]);

    assert_eq!(
        saved,
        format!(
            "pulled {}\ncontainer ironafs-cell-r1-pin-amd64\n",
            base_image(&definition, Arch::Amd64)
        )
    );
    assert_eq!(
        run.names()
            .iter()
            .filter(|name| **name == "pull image")
            .count(),
        1
    );
    assert_eq!(run.names().last(), Some(&"inspect base image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn pin_unpublished_arm64_container_record_leaves_memory_and_saved_state_with_the_arm64_base() {
    let definition = fixture_definition();

    let (_, run, _, saved) =
        pin_with_unpublished_record("unpublished-container", 4, &["pull image"]);

    assert_eq!(
        saved,
        format!(
            "pulled {}\ncontainer ironafs-cell-r1-pin-amd64\npulled {}\n",
            base_image(&definition, Arch::Amd64),
            base_image(&definition, Arch::Arm64)
        )
    );
    assert_eq!(
        run.names()
            .iter()
            .filter(|name| **name == "start builder")
            .count(),
        1
    );
    assert_eq!(run.names().last(), Some(&"pull image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}
