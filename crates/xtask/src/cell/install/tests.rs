// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the index, size, hash, removal and version checks and the
//! order of the install steps.

use std::fs;

use super::{
    DOWNLOAD, INSTALL, InstallViolation, LEFT_BEHIND, PACKAGE_LIMIT, REMOVE_SOURCES, SET_LISTS,
    compare_downloads, compare_installed, install, parse_dpkg_query, sizes,
};
use crate::cell::Failure;
use crate::cell::archive::tests::{
    AMD64_PACKAGES, DUMP, TRUST_STEPS, amd64_index, base_image, ca_index_definitions,
    fixture_definition, key_of, pin_evidence_cases, script_cold_start, script_trust, trust_results,
};
#[cfg(unix)]
use crate::cell::archive::tests::{run_script, scratch_with};
use crate::cell::archive::{
    LIST_SOURCES, LIST_STAGED, MEASURE, Measured, STAGE, parse_measured, sources,
};
use crate::cell::ca::CaError;
use crate::cell::definition::{Arch, Definition, Digest, PackagePin};
use crate::cell::index::parse_packages;
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, failed, ok, os, run_dir};
use crate::cell::state::RunDir;
use crate::cell::state::{State, Unknown, down, teardown};
use crate::files::tests::{Call, Fault, Faults};

const BASE: &str = "base-files 13.8+deb13u1\ndebianutils 5.23.2\nlibc6 2.41-12\n";
const OK: &str = include_str!("../../../tests/fixtures/cell/dpkg-query-ok.txt");
const KDC_FILE: &str = "krb5-kdc_1.21.3-5+deb13u1_amd64.deb";

fn amd64(definition: &Definition) -> Vec<&PackagePin> {
    definition
        .packages
        .iter()
        .filter(|pin| pin.arch == Arch::Amd64)
        .collect()
}

/// The sizes the fixture's amd64 index lists for the pinned packages,
/// written out here rather than read with `sizes`, so the doubles do not
/// measure with the function under test.
const AMD64_SIZES: [(&str, u64); 7] = [
    ("krb5-admin-server", 95_188),
    ("krb5-kdc", 190_828),
    ("krb5-user", 120_080),
    ("openafs-client", 1_877_300),
    ("openafs-dbserver", 570_428),
    ("openafs-fileserver", 1_315_716),
    ("openafs-krb5", 329_792),
];

/// The amd64 pins with the sizes the signed index lists ([`AMD64_SIZES`]).
fn expected(definition: &Definition) -> Vec<(&PackagePin, u64)> {
    amd64(definition)
        .into_iter()
        .map(|pin| {
            let (_, size) = AMD64_SIZES
                .iter()
                .find(|(name, _)| *name == pin.name)
                .unwrap();
            (pin, *size)
        })
        .collect()
}

/// `MEASURE` output for the pins, as the builder container prints it.
fn measure_output(expected: &[(&PackagePin, u64)]) -> String {
    expected.iter().fold(String::new(), |text, (pin, size)| {
        text + &format!(
            "{size} {}  /run/ironafs-cell-packages/{}\n",
            pin.sha256,
            pin.local_file()
        )
    })
}

fn measured(expected: &[(&PackagePin, u64)]) -> Vec<Measured> {
    parse_measured("measure packages", &measure_output(expected)).unwrap()
}

fn listing(text: &str) -> Vec<(String, String)> {
    parse_dpkg_query("list installed packages", text).unwrap()
}

fn flip_first_digit(digest: Digest) -> Digest {
    let mut bytes = digest.0;
    bytes[0] ^= 0x10;
    Digest(bytes)
}

#[test]
fn sizes_reads_each_pin_from_the_signed_index() {
    let definition = fixture_definition();

    assert_eq!(
        sizes(&amd64(&definition), &amd64_index()),
        Ok(expected(&definition))
    );
}

#[test]
fn sizes_pin_not_in_the_signed_index_is_reported() {
    let definition = fixture_definition();
    let mut planted = definition.clone();
    let kdc = planted
        .packages
        .iter_mut()
        .find(|pin| pin.arch == Arch::Amd64 && pin.name == "krb5-kdc")
        .unwrap();
    kdc.sha256 = flip_first_digit(kdc.sha256);

    assert_eq!(
        sizes(&amd64(&planted), &amd64_index()),
        Err(vec![InstallViolation::NotInIndex {
            file: KDC_FILE.to_owned()
        }])
    );
}

#[test]
fn compare_downloads_all_matching_is_clean() {
    let definition = fixture_definition();
    let expected = expected(&definition);

    assert_eq!(compare_downloads(&expected, &measured(&expected)), vec![]);
}

#[test]
fn compare_downloads_flipped_digit_reports_hash_mismatch() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    let kdc = measured
        .iter_mut()
        .find(|found| found.file == KDC_FILE)
        .unwrap();
    kdc.sha256 = flip_first_digit(kdc.sha256);

    let pinned =
        Digest::parse_hex("5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1")
            .unwrap();
    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![InstallViolation::HashMismatch {
            file: KDC_FILE.to_owned(),
            expected: pinned,
            found: flip_first_digit(pinned),
        }]
    );
}

#[test]
fn compare_downloads_right_hash_wrong_size_reports_size_mismatch() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    let kdc = measured
        .iter_mut()
        .find(|found| found.file == KDC_FILE)
        .unwrap();
    kdc.size += 1;

    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![InstallViolation::SizeMismatch {
            file: KDC_FILE.to_owned(),
            expected: 190_828,
            found: 190_829,
        }]
    );
}

#[test]
fn compare_downloads_wrong_hash_and_wrong_size_reports_both() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    let kdc = measured
        .iter_mut()
        .find(|found| found.file == KDC_FILE)
        .unwrap();
    kdc.sha256 = flip_first_digit(kdc.sha256);
    kdc.size += 1;

    let pinned =
        Digest::parse_hex("5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1")
            .unwrap();
    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![
            InstallViolation::HashMismatch {
                file: KDC_FILE.to_owned(),
                expected: pinned,
                found: flip_first_digit(pinned),
            },
            InstallViolation::SizeMismatch {
                file: KDC_FILE.to_owned(),
                expected: 190_828,
                found: 190_829,
            },
        ]
    );
}

#[test]
fn compare_downloads_pinned_file_measured_twice_reports_the_repeat_and_each_wrong_row() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    let kdc = measured
        .iter()
        .find(|found| found.file == KDC_FILE)
        .unwrap()
        .clone();
    // The second measurement is the one that is wrong: the first alone
    // matches the pin.
    measured.push(Measured { size: 1, ..kdc });

    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![
            InstallViolation::Repeated {
                file: KDC_FILE.to_owned()
            },
            InstallViolation::SizeMismatch {
                file: KDC_FILE.to_owned(),
                expected: 190_828,
                found: 1,
            },
        ]
    );
}

#[test]
fn compare_downloads_missing_file_reports_not_downloaded() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    measured.retain(|found| found.file != KDC_FILE);

    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![InstallViolation::NotDownloaded {
            file: KDC_FILE.to_owned()
        }]
    );
}

#[test]
fn compare_downloads_extra_file_reports_unexpected() {
    let definition = fixture_definition();
    let expected = expected(&definition);
    let mut measured = measured(&expected);
    measured.push(Measured {
        file: "libkrb5-3_1.21.3-5+deb13u1_amd64.deb".to_owned(),
        size: 1,
        sha256: Digest([7; 32]),
    });

    assert_eq!(
        compare_downloads(&expected, &measured),
        vec![InstallViolation::Unexpected {
            file: "libkrb5-3_1.21.3-5+deb13u1_amd64.deb".to_owned()
        }]
    );
}

#[test]
fn compare_installed_ok_fixture_is_clean() {
    let definition = fixture_definition();

    assert_eq!(
        compare_installed(&amd64(&definition), &listing(BASE), &listing(OK)),
        vec![]
    );
}

#[test]
fn compare_installed_extra_package_reports_unpinned() {
    let definition = fixture_definition();
    let after = listing(include_str!(
        "../../../tests/fixtures/cell/dpkg-query-extra.txt"
    ));

    assert_eq!(
        compare_installed(&amd64(&definition), &listing(BASE), &after),
        vec![InstallViolation::Unpinned {
            package: "libkrb5-3".to_owned(),
            version: "1.21.3-5+deb13u1".to_owned(),
        }]
    );
}

#[test]
fn compare_installed_changed_base_package_reports_unpinned() {
    let definition = fixture_definition();
    let after = listing(&OK.replace("libc6 2.41-12", "libc6 2.41-13"));

    assert_eq!(
        compare_installed(&amd64(&definition), &listing(BASE), &after),
        vec![InstallViolation::Unpinned {
            package: "libc6".to_owned(),
            version: "2.41-13".to_owned(),
        }]
    );
}

#[test]
fn compare_installed_other_version_reports_version_mismatch() {
    let definition = fixture_definition();
    let after = listing(&OK.replace("krb5-kdc 1.21.3-5+deb13u1", "krb5-kdc 1.21.3-6"));

    assert_eq!(
        compare_installed(&amd64(&definition), &listing(BASE), &after),
        vec![InstallViolation::VersionMismatch {
            package: "krb5-kdc".to_owned(),
            expected: "1.21.3-5+deb13u1".to_owned(),
            found: "1.21.3-6".to_owned(),
        }]
    );
}

#[test]
fn compare_installed_absent_pin_reports_not_installed() {
    let definition = fixture_definition();
    let after = listing(&OK.replace("krb5-kdc 1.21.3-5+deb13u1\n", ""));

    assert_eq!(
        compare_installed(&amd64(&definition), &listing(BASE), &after),
        vec![InstallViolation::NotInstalled {
            package: "krb5-kdc".to_owned()
        }]
    );
}

#[test]
fn parse_dpkg_query_bad_line_reports_unexpected_output() {
    assert_eq!(
        parse_dpkg_query("list base packages", "libc6\n"),
        Err(Failure::UnexpectedOutput {
            step: "list base packages",
            line: 1
        })
    );
}

/// Scripts the steps up to the download, a clean prepare against the
/// fixture snapshot's amd64 index and the base listing, and the download's
/// result `download`.
fn script_until_download_with(run: &mut FakeRun, definition: &Definition, download: Ran) {
    script_cold_start(run, &base_image(definition, Arch::Amd64));
    script_trust(run, definition, Arch::Amd64);
    run.script("list base packages", ok(BASE.as_bytes()));
    run.script("apt-get download", download);
}

/// Scripts the steps up to and including a clean download and its staging.
fn script_until_download(run: &mut FakeRun, definition: &Definition) {
    script_until_download_with(run, definition, ok(b""));
    run.script_ok(&["stage packages"]);
}

/// Scripts the clean results of the steps after the staging, in the order
/// the install runs them, up to and not including the step `stop`; all of
/// them for `None`.
#[track_caller]
fn script_clean_after_staging(run: &mut FakeRun, definition: &Definition, stop: Option<&str>) {
    let steps = [
        (
            "measure packages",
            ok(measure_output(&expected(definition)).as_bytes()),
        ),
        ("remove sources", ok(b"")),
        ("list sources after removal", ok(b"")),
        ("dpkg -i", ok(b"")),
        ("list installed packages", ok(OK.as_bytes())),
        ("check removed", ok(b"")),
        ("apt-config dump after install", ok(DUMP.as_bytes())),
        ("list sources before commit", ok(b"")),
        ("commit image", ok(b"")),
    ];
    let end = stop.map_or(steps.len(), |stop| {
        steps.iter().position(|(name, _)| *name == stop).unwrap()
    });
    for (name, ran) in steps.into_iter().take(end) {
        run.script(name, ran);
    }
}

/// A fake engine whose outputs make an amd64 install of the committed
/// pins succeed.
fn clean_engine(definition: &Definition) -> FakeRun {
    let mut run = FakeRun::strict();
    script_install(&mut run, definition);
    run
}

fn script_install(run: &mut FakeRun, definition: &Definition) {
    script_until_download(run, definition);
    script_clean_after_staging(run, definition, None);
}

/// Queue the changed reply first. Leave the whole clean script available
/// so a missed refusal can reach the protected step and even commit.
fn install_case(
    name: &str,
    definition: &Definition,
    reply: Option<(&'static str, Ran)>,
) -> (Result<String, Failure>, FakeRun) {
    let (target, dir) = run_dir("install", name);
    let mut run = FakeRun::strict();
    if let Some((step, ran)) = reply {
        run.script(step, ran);
    }
    script_install(&mut run, definition);
    let result = install(
        &mut run,
        definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );
    fs::remove_dir_all(&target).unwrap();
    (result, run)
}

#[track_caller]
fn assert_clean_install(name: &str, definition: &Definition) {
    let (result, run) = install_case(name, definition, None);
    assert_eq!(result, Ok("ironafs-cell:r1".to_owned()));
    assert_eq!(run.names().last(), Some(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_refuses_unavailable_verifier_and_changed_index_before_download() {
    let definition = fixture_definition();
    for case in pin_evidence_cases() {
        let (result, run) =
            install_case("index-evidence", &definition, Some((case.step, case.ran)));
        assert_eq!(result, Err(case.failure));
        assert_eq!(run.names().last(), Some(&case.last));
        for forbidden in ["apt-get download", "dpkg -i", "commit image"] {
            assert!(!run.names().contains(&forbidden), "reached {forbidden}");
        }
    }
    assert_clean_install("index-evidence", &definition);
}

#[test]
fn install_failed_measurements_stop_before_extraction_update_or_dpkg() {
    let definition = fixture_definition();
    let trust = trust_results(&definition, Arch::Amd64);
    let packages = ok(measure_output(&expected(&definition)).as_bytes());
    for (step, consumer) in [
        ("measure ca package", "list ca members"),
        ("measure ca bundle", "apt-get update"),
        ("measure packages", "dpkg -i"),
    ] {
        // Even an apparently matching digest is unusable on failure.
        let stdout = if step == "measure packages" {
            packages.stdout.clone()
        } else {
            trust
                .iter()
                .find(|(name, _)| *name == step)
                .unwrap()
                .1
                .stdout
                .clone()
        };
        let reply = Ran {
            stdout,
            ..failed(1, b"measurement failed\n")
        };
        let (result, run) = install_case("failed-measurement", &definition, Some((step, reply)));
        assert!(
            !run.names().contains(&consumer),
            "{step} reached {consumer}"
        );
        assert!(!run.names().contains(&"commit image"));
        assert_eq!(
            result,
            Err(Failure::Step {
                name: step,
                code: Some(1),
                detail: "measurement failed".to_owned(),
            })
        );
    }
    assert_clean_install("failed-measurement", &definition);
}

#[track_caller]
fn assert_cache_escape_refused(key: &str) {
    let definition = fixture_definition();
    let defaults = DUMP.replace(&format!("{key} \"\";\n"), "");
    let dump = format!("{defaults}{key} \"/outside/packages.bin\";\n");
    for (step, installed) in [
        ("apt-config dump", false),
        ("apt-config dump after install", true),
    ] {
        let (result, run) = install_case(
            "cache-escape",
            &definition,
            Some((step, ok(dump.as_bytes()))),
        );
        assert_eq!(result, Err(Failure::AptConfig(key.to_owned())), "{step}");
        assert_eq!(run.names().last(), Some(&step));
        assert_eq!(run.names().contains(&"fetch ca package"), installed);
        assert_eq!(run.names().contains(&"dpkg -i"), installed);
        assert!(!run.names().contains(&"commit image"));
    }
    assert_clean_install("cache-escape", &definition);
}

#[test]
fn install_refuses_pkgcache_escape_before_fetch_or_commit() {
    assert_cache_escape_refused("Binary::apt-get::Dir::Cache::pkgcache");
    assert_cache_escape_refused("Dir::Cache::pkgcache");
}

#[test]
fn install_refuses_srcpkgcache_escape_before_fetch_or_commit() {
    assert_cache_escape_refused("Binary::apt-get::Dir::Cache::srcpkgcache");
    assert_cache_escape_refused("Dir::Cache::srcpkgcache");
}

#[test]
fn install_update_out_of_space_stops_before_release_or_commit() {
    let definition = fixture_definition();
    let update = failed(100, b"No space left on device\n");
    let (result, run) = install_case("update-full", &definition, Some(("apt-get update", update)));
    assert_eq!(
        result,
        Err(Failure::Step {
            name: "apt-get update",
            code: Some(100),
            detail: "No space left on device".to_owned(),
        })
    );
    for forbidden in ["verify release", "read index", "dpkg -i", "commit image"] {
        assert!(!run.names().contains(&forbidden), "reached {forbidden}");
    }
    assert_clean_install("update-full", &definition);
}

#[test]
fn install_refuses_ca_bootstrap_pin_missing_from_signed_index() {
    for (change, definition) in ca_index_definitions() {
        let (result, run) = install_case("ca-index", &definition, None);

        let steps = run.names();
        assert_eq!(
            (
                steps.contains(&"apt-get download"),
                steps.contains(&"dpkg -i")
            ),
            (false, false),
            "CA index {change} mismatch reached ordinary download or dpkg"
        );
        assert_eq!(
            result,
            Err(Failure::Ca(CaError::NotInIndex)),
            "CA index {change}"
        );
    }

    assert_clean_install("ca-index", &fixture_definition());
}

#[test]
fn install_clean_run_commits_the_image_after_every_check() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "clean");
    let mut run = clean_engine(&definition);
    let mut state = State::default();

    let image = install(&mut run, &definition, Arch::Amd64, &dir, &mut state).unwrap();

    assert_eq!(image, "ironafs-cell:r1");
    assert_eq!(
        run.names(),
        [
            &["inspect base image", "pull image", "start builder"][..],
            &TRUST_STEPS,
            &[
                "list base packages",
                "apt-get download",
                "stage packages",
                "measure packages",
                "remove sources",
                "list sources after removal",
                "dpkg -i",
                "list installed packages",
                "check removed",
                "apt-config dump after install",
                "list sources before commit",
                "commit image",
            ],
        ]
        .concat()
    );
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        "pulled docker.io/library/debian@sha256:\
         bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99\n\
         container ironafs-cell-r1-builder\n\
         image ironafs-cell:r1\n"
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    let pull = &run.steps[1].args;
    assert_eq!(
        pull.last().unwrap(),
        "docker.io/library/debian@sha256:bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99"
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_passes_values_as_arguments_not_script_text() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "arguments");
    let mut run = clean_engine(&definition);

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    let download = run.step("apt-get download");
    let args: Vec<&str> = download
        .args
        .iter()
        .map(|arg| arg.to_str().unwrap())
        .collect();
    assert!(args.contains(&"krb5-kdc=1.21.3-5+deb13u1"));
    // The download goes through the run-local bundle, for the snapshot's
    // host only.
    assert!(
        args.contains(
            &"Acquire::https::snapshot.debian.org::CaInfo=/run/ironafs-cell-trust/ca.pem"
        )
    );
    let write = run.step("write sources");
    assert_eq!(
        write.stdin.as_deref(),
        Some(sources(&definition).as_bytes())
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_pin_not_in_the_signed_index_stops_before_download() {
    let definition = fixture_definition();
    let mut planted = definition.clone();
    let kdc = planted
        .packages
        .iter_mut()
        .find(|pin| pin.arch == Arch::Amd64 && pin.name == "krb5-kdc")
        .unwrap();
    kdc.version = "1.21.3-5+deb13u2".to_owned();
    let (target, dir) = run_dir("install", "not-indexed");
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, &base_image(&definition, Arch::Amd64));
    script_trust(&mut run, &definition, Arch::Amd64);

    let result = install(&mut run, &planted, Arch::Amd64, &dir, &mut State::default());

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::NotInIndex {
            file: "krb5-kdc_1.21.3-5+deb13u2_amd64.deb".to_owned()
        }]))
    );
    assert_eq!(run.names().last(), Some(&"measure index"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_runs_hash_check_before_dpkg() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "hash-first");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    let planted = measure_output(&expected(&definition)).replace(
        "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1",
        "4533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1",
    );
    run.script("measure packages", ok(planted.as_bytes()));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    let pinned =
        Digest::parse_hex("5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1")
            .unwrap();
    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::HashMismatch {
            file: KDC_FILE.to_owned(),
            expected: pinned,
            found: flip_first_digit(pinned),
        }]))
    );
    assert_eq!(run.names().last(), Some(&"measure packages"));
    assert!(!run.names().contains(&"dpkg -i"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_right_hash_wrong_size_stops_before_dpkg() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "size-first");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    let planted = measure_output(&expected(&definition)).replace(
        &format!(
            "190828 {}",
            "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1"
        ),
        &format!(
            "190827 {}",
            "5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1"
        ),
    );
    run.script("measure packages", ok(planted.as_bytes()));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::SizeMismatch {
            file: KDC_FILE.to_owned(),
            expected: 190_828,
            found: 190_827,
        }]))
    );
    assert!(!run.names().contains(&"dpkg -i"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_removes_the_trust_data_with_the_sources() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "removal-args");
    let mut run = clean_engine(&definition);

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    let remove = run.step("remove sources");
    let args: Vec<&str> = remove
        .args
        .iter()
        .map(|arg| arg.to_str().unwrap())
        .collect();
    assert_eq!(
        args[args.len() - 5..],
        [
            "/etc/apt/sources.list.d/cell.sources",
            "/run/ironafs-cell-trust",
            "/var/cache/ironafs-cell-ca",
            "/run/ironafs-cell-ca",
            "/var/cache/cell",
        ]
    );
    // The lists, hidden or not, are removed and checked by one
    // enumeration of the directory each script names once
    // (`remove_sources_removes_hidden_lists_too`).
    assert_eq!(SET_LISTS, "lists=/var/lib/apt/lists\n");
    let lists = r#""$lists"/* "$lists"/.[!.]* "$lists"/..?*"#;
    for script in [REMOVE_SOURCES, LEFT_BEHIND] {
        assert!(script.starts_with(SET_LISTS), "{script}");
        assert_eq!(script.matches("lists=").count(), 1, "{script}");
        assert!(script.contains(lists), "{script}");
    }
    // Immediately before the commit, everything the run brought in, and
    // the staged packages, are checked gone again.
    let check = run.step("check removed");
    assert_eq!(
        check.args[..5],
        ["exec", "ironafs-cell-r1-builder", "sh", "-c", LEFT_BEHIND]
    );
    assert_eq!(
        check.args[6..],
        [
            "/etc/apt/sources.list.d/cell.sources",
            "/run/ironafs-cell-trust",
            "/var/cache/ironafs-cell-ca",
            "/run/ironafs-cell-ca",
            "/var/cache/cell",
            "/run/ironafs-cell-packages",
        ]
    );
    // No source is left before dpkg runs, and none came back before the
    // commit.
    for step in ["list sources after removal", "list sources before commit"] {
        assert_eq!(
            run.step(step).args,
            ["exec", "ironafs-cell-r1-builder", "sh", "-c", LIST_SOURCES]
        );
    }
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_trust_data_left_behind_stops_before_dpkg() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "left-behind");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("remove sources"));
    run.script("remove sources", ok(b"/run/ironafs-cell-trust\n"));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::LeftBehind {
            path: "/run/ironafs-cell-trust".to_owned()
        }]))
    );
    assert_eq!(run.names().last(), Some(&"remove sources"));
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_unpinned_package_stops_before_commit() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "unpinned");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list installed packages"));
    run.script(
        "list installed packages",
        ok(include_bytes!(
            "../../../tests/fixtures/cell/dpkg-query-extra.txt"
        )),
    );

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::Unpinned {
            package: "libkrb5-3".to_owned(),
            version: "1.21.3-5+deb13u1".to_owned(),
        }]))
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_unreadable_installed_listing_reports_its_step_and_line() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "unreadable-listing");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list installed packages"));
    run.script(
        "list installed packages",
        ok(format!("{OK}libc6\n").as_bytes()),
    );

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::UnexpectedOutput {
            step: "list installed packages",
            line: OK.lines().count() + 1,
        })
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_without_platform_pin_reports_missing_arch() {
    let mut definition = fixture_definition();
    definition
        .image
        .platforms
        .retain(|(arch, _)| *arch != Arch::Arm64);
    let (target, dir) = run_dir("install", "no-platform");
    let mut run = FakeRun::strict();

    let result = install(
        &mut run,
        &definition,
        Arch::Arm64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Definition(vec![
            crate::cell::definition::DefinitionError::MissingArch { arch: "arm64" }
        ]))
    );
    assert_eq!(run.steps.len(), 0);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn sizes_record_with_another_pool_file_name_is_reported() {
    let definition = fixture_definition();
    let index = parse_packages(
        AMD64_PACKAGES
            .replace(
                "Filename: pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_amd64.deb",
                "Filename: pool/main/k/krb5/krb5-kdc_1.21.3-5+deb13u1_amd64.deb.planted",
            )
            .as_bytes(),
    )
    .unwrap();

    assert_eq!(
        sizes(&amd64(&definition), &index),
        Err(vec![InstallViolation::NotInIndex {
            file: KDC_FILE.to_owned()
        }])
    );
}

#[test]
fn sizes_signed_size_at_the_hard_limit_is_accepted() {
    let definition = fixture_definition();
    let index = parse_packages(
        AMD64_PACKAGES
            .replace("Size: 190828\n", &format!("Size: {PACKAGE_LIMIT}\n"))
            .as_bytes(),
    )
    .unwrap();

    let sized = sizes(&amd64(&definition), &index).unwrap();

    assert_eq!(
        sized
            .iter()
            .find(|(pin, _)| pin.local_file() == KDC_FILE)
            .map(|(_, size)| *size),
        Some(PACKAGE_LIMIT)
    );
}

#[test]
fn sizes_signed_size_over_the_hard_limit_is_refused() {
    let definition = fixture_definition();
    let size = PACKAGE_LIMIT + 1;
    let index = parse_packages(
        AMD64_PACKAGES
            .replace("Size: 190828\n", &format!("Size: {size}\n"))
            .as_bytes(),
    )
    .unwrap();

    assert_eq!(
        sizes(&amd64(&definition), &index),
        Err(vec![InstallViolation::TooLarge {
            file: KDC_FILE.to_owned(),
            size,
        }])
    );
}

#[test]
fn install_download_diagnostics_on_either_stream_are_refused_whatever_the_exit() {
    for line in [
        "W: Download is performed unsandboxed as root",
        "E: Failed to fetch",
        "N: Ignoring file",
    ] {
        for on_stderr in [false, true] {
            let definition = fixture_definition();
            let (target, dir) = run_dir("install", "download-diagnostic");
            let text = format!("Get:1 krb5-kdc\n{line}\n");
            let ran = if on_stderr {
                Ran {
                    stderr: text.into_bytes(),
                    ..ok(b"")
                }
            } else {
                ok(text.as_bytes())
            };
            let mut run = FakeRun::strict();
            script_until_download_with(&mut run, &definition, ran);

            let result = install(
                &mut run,
                &definition,
                Arch::Amd64,
                &dir,
                &mut State::default(),
            );

            assert_eq!(
                result,
                Err(Failure::AptReported {
                    step: "apt-get download",
                    line: line.to_owned()
                }),
                "{line} on stderr: {on_stderr}"
            );
            assert_eq!(run.names().last(), Some(&"apt-get download"));
            fs::remove_dir_all(&target).unwrap();
        }
    }
}

#[test]
fn install_download_is_capped_at_the_largest_signed_size() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "download-cap");
    let mut run = clean_engine(&definition);

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    let largest = expected(&definition)
        .iter()
        .map(|(_, size)| *size)
        .max()
        .unwrap();
    let download = run.step("apt-get download");
    assert_eq!(
        download.args[..6],
        [
            "exec",
            "ironafs-cell-r1-builder",
            "sh",
            "-c",
            DOWNLOAD,
            "sh"
        ]
    );
    assert_eq!(download.args[6], largest.to_string().as_str());
    assert!(
        DOWNLOAD.contains("prlimit --fsize=\"$limit\" apt-get download \"$@\"\n"),
        "{DOWNLOAD}"
    );
    // A fresh directory each time, never one the image left behind.
    assert!(
        DOWNLOAD.contains("rm -rf --one-file-system -- \"$download\"\nmkdir -- \"$download\"\n"),
        "{DOWNLOAD}"
    );
    assert!(!DOWNLOAD.contains("mkdir -p"), "{DOWNLOAD}");
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_stages_the_downloads_and_installs_exactly_the_measured_files() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "staged");
    let mut run = clean_engine(&definition);

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    assert_eq!(
        run.step("stage packages").args,
        [
            "exec",
            "ironafs-cell-r1-builder",
            "sh",
            "-c",
            STAGE,
            "sh",
            "/var/cache/cell",
            "/run/ironafs-cell-packages",
        ]
    );
    let measure = run.step("measure packages");
    assert_eq!(
        measure.args,
        [
            "exec",
            "ironafs-cell-r1-builder",
            "sh",
            "-c",
            &format!("{LIST_STAGED}{MEASURE}"),
            "sh",
            "/run/ironafs-cell-packages",
        ]
    );
    let staged: Vec<std::ffi::OsString> = amd64(&definition)
        .iter()
        .map(|pin| format!("/run/ironafs-cell-packages/{}", pin.local_file()).into())
        .collect();
    let install_step = run.step("dpkg -i");
    assert_eq!(
        install_step.args[..6],
        ["exec", "ironafs-cell-r1-builder", "sh", "-c", INSTALL, "sh"]
    );
    assert_eq!(install_step.args[6..], staged);
    assert!(INSTALL.contains("dpkg -i -- \"$@\"\n"), "{INSTALL}");
    assert!(!INSTALL.contains('*'), "{INSTALL}");
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_download_holding_a_link_is_refused_before_measuring() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "download-link");
    let mut run = FakeRun::strict();
    script_until_download_with(&mut run, &definition, ok(b""));
    run.script(
        "stage packages",
        ok(b"/var/cache/cell/krb5-kdc_1.21.3-5+deb13u1_amd64.deb\n"),
    );

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::NotRegular(vec![
            "/var/cache/cell/krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned()
        ]))
    );
    assert_eq!(run.names().last(), Some(&"stage packages"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_trust_data_back_before_the_commit_stops_it() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "back-before-commit");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("check removed"));
    run.script("check removed", ok(b"/run/ironafs-cell-trust\n"));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::LeftBehind {
            path: "/run/ironafs-cell-trust".to_owned()
        }]))
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_hidden_staged_file_is_measured_and_refused() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "hidden-staged");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    let measured = measure_output(&expected(&definition))
        + "4 5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1  \
           /run/ironafs-cell-packages/.planted.deb\n";
    run.script("measure packages", ok(measured.as_bytes()));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::Unexpected {
            file: ".planted.deb".to_owned()
        }]))
    );
    assert!(!run.names().contains(&"dpkg -i"));
    fs::remove_dir_all(&target).unwrap();
}

#[cfg(unix)]
#[test]
fn remove_sources_removes_hidden_lists_too() {
    let (root, lists) = scratch_with("remove-lists", "lists");
    for entry in ["visible_Packages", ".hidden_Packages", "..dotted"] {
        fs::write(lists.join(entry), b"planted").unwrap();
    }

    let ran = run_script(REMOVE_SOURCES, SET_LISTS, &lists, &[], &root);

    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(String::from_utf8(ran.stdout).unwrap(), "");
    assert_eq!(fs::read_dir(&lists).unwrap().count(), 0);
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn left_behind_reports_a_hidden_list() {
    let (root, lists) = scratch_with("left-lists", "lists");
    for entry in [".hidden_Packages", "..dotted"] {
        fs::write(lists.join(entry), b"planted").unwrap();
    }

    let ran = run_script(LEFT_BEHIND, SET_LISTS, &lists, &[], &root);

    assert!(ran.status.success(), "{ran:?}");
    let lists = lists.to_str().unwrap().to_owned();
    assert_eq!(
        String::from_utf8(ran.stdout).unwrap(),
        format!("{lists}/.hidden_Packages\n{lists}/..dotted\n")
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn install_source_present_after_removal_stops_before_dpkg() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "source-before-dpkg");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list sources after removal"));
    run.script("list sources after removal", ok(b".extra.list\n"));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::OtherSources(vec![".extra.list".to_owned()]))
    );
    assert!(!run.names().contains(&"dpkg -i"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_source_restored_by_a_package_stops_the_commit() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "source-before-commit");
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list sources before commit"));
    run.script(
        "list sources before commit",
        ok(b"sources.list\ndebian.sources\n"),
    );

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::OtherSources(vec![
            "sources.list".to_owned(),
            "debian.sources".to_owned()
        ]))
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

/// Scripts a clean install up to the configuration check after it, which
/// prints `dump`.
fn script_until_config_after_install(run: &mut FakeRun, definition: &Definition, dump: &str) {
    script_until_download(run, definition);
    script_clean_after_staging(run, definition, Some("apt-config dump after install"));
    run.script("apt-config dump after install", ok(dump.as_bytes()));
}

#[test]
fn install_package_configuration_that_moves_or_weakens_apt_stops_the_commit() {
    for line in [
        // A package's apt.conf.d file that moves the sources elsewhere, so
        // the source check would read paths apt does not.
        "Dir::Etc::sourceparts \"/etc/apt/elsewhere.d\";",
        "Dir::Etc \"etc/elsewhere\";",
        // One that turns verification off, or accepts unsigned archives.
        "Acquire::https::Verify-Peer \"false\";",
        "Acquire::AllowInsecureRepositories \"true\";",
    ] {
        let definition = fixture_definition();
        let (target, dir) = run_dir("install", "config-after-install");
        let mut run = FakeRun::strict();
        script_until_config_after_install(&mut run, &definition, &format!("{DUMP}{line}\n"));

        let result = install(
            &mut run,
            &definition,
            Arch::Amd64,
            &dir,
            &mut State::default(),
        );

        assert_eq!(result, Err(Failure::AptConfig(key_of(line))), "{line}");
        assert_eq!(run.names().last(), Some(&"apt-config dump after install"));
        assert!(!run.names().contains(&"commit image"));
        assert_eq!(run.unused(), Vec::<&str>::new());
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn install_checks_the_configuration_again_before_the_last_source_check() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "config-order");
    let mut run = clean_engine(&definition);

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    assert_eq!(
        run.step("apt-config dump after install").args,
        ["exec", "ironafs-cell-r1-builder", "apt-config", "dump"]
    );
    let names = run.names();
    let at = |name| names.iter().position(|found| *found == name).unwrap();
    assert!(at("dpkg -i") < at("apt-config dump after install"));
    assert!(at("apt-config dump after install") < at("list sources before commit"));
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_unreadable_configuration_after_the_install_names_that_step() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "config-after-unreadable");
    let mut run = FakeRun::strict();
    script_until_config_after_install(&mut run, &definition, &format!("{DUMP}not a setting\n"));

    let result = install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    );

    assert_eq!(
        result,
        Err(Failure::UnexpectedOutput {
            step: "apt-config dump after install",
            line: DUMP.lines().count() + 1,
        })
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

/// The committed amd64 base image, by its platform digest.
const BASE_IMAGE: &str = "docker.io/library/debian@sha256:bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";

/// The state file text once the install's prepare has recorded its two
/// objects.
fn prepared_text() -> String {
    format!("pulled {BASE_IMAGE}\ncontainer ironafs-cell-r1-builder\n")
}

/// Installs with the image record's write (the run's third) failing its
/// rename, and checks the outcome before any teardown. Returns the run
/// directory, the engine with the teardown removals scripted, and the
/// record.
fn install_with_unpublished_image(
    name: &str,
) -> (std::path::PathBuf, RunDir, FakeRun, State<Faults>) {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", name);
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("commit image"));
    run.script_ok(&["remove container", "remove image"]);
    let mut state = State::with_staging(Faults::new().fail(3, Fault::Rename));

    let installed = install(&mut run, &definition, Arch::Amd64, &dir, &mut state);

    assert_eq!(
        installed,
        Err(Failure::Io {
            operation: "write the cell state file",
            path: dir.root.join("state.txt"),
            error: "planted staging failure".to_owned(),
        })
    );
    assert_eq!(run.names().last(), Some(&"list sources before commit"));
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        prepared_text()
    );
    assert_eq!(State::load(&dir).unwrap(), state);
    (target, dir, run, state)
}

#[test]
fn install_unpublished_image_record_commits_nothing_and_teardown_removes_the_builder_and_base() {
    let (target, dir, mut run, state) = install_with_unpublished_image("unpublished-image");

    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));

    assert_eq!(
        run.removals(),
        [
            os(&["rm", "-f", "ironafs-cell-r1-builder"]),
            os(&["rmi", BASE_IMAGE])
        ]
    );
    assert!(!run.names().contains(&"commit image"));
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_unpublished_image_record_is_recovered_by_down_without_the_image() {
    let (target, dir, mut run, _) = install_with_unpublished_image("unpublished-image-down");

    assert_eq!(
        down(&mut run, &target, Unknown::Keep),
        Ok(Some("r1".to_owned()))
    );

    assert_eq!(
        run.removals(),
        [
            os(&["rm", "-f", "ironafs-cell-r1-builder"]),
            os(&["rmi", BASE_IMAGE])
        ]
    );
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_image_record_makes_no_cleanup_call_after_publication_and_commits() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "published-image-cleanup");
    let mut run = clean_engine(&definition);
    run.script_ok(&["remove container", "remove image", "remove image"]);
    let faults = Faults::new().fail(3, Fault::RemoveAfterRename);
    let mut state = State::with_staging(faults.clone());

    let installed = install(&mut run, &definition, Arch::Amd64, &dir, &mut state);
    let saved = fs::read_to_string(dir.root.join("state.txt")).unwrap();

    // The image's record was published after prepare's two.
    assert_eq!(saved, format!("{}image ironafs-cell:r1\n", prepared_text()));
    assert_eq!(installed, Ok("ironafs-cell:r1".to_owned()));
    assert!(run.names().contains(&"commit image"), "{:?}", run.names());
    assert_eq!(faults.unused(), [(3, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert_eq!(
        run.removals(),
        [
            os(&["rm", "-f", "ironafs-cell-r1-builder"]),
            os(&["rmi", "ironafs-cell:r1"]),
            os(&["rmi", BASE_IMAGE]),
        ]
    );
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn install_image_record_is_readable_when_the_commit_is_issued() {
    let definition = fixture_definition();
    let (target, dir) = run_dir("install", "readable");
    let mut run = clean_engine(&definition);
    run.read_at("commit image", dir.root.join("state.txt"));

    install(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
    )
    .unwrap();

    assert_eq!(
        run.read("commit image"),
        Some(format!("{}image ironafs-cell:r1\n", prepared_text()).into_bytes())
    );
    fs::remove_dir_all(&target).unwrap();
}
