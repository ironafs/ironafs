// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the index, size, hash, removal, stop and package table checks
//! and the order of the install steps.

#[cfg(unix)]
use std::fs;

use ironafs_test_support::{Property, Source};

use super::{
    DOWNLOAD, INSTALL, InstallViolation, LEFT_BEHIND, PACKAGE_LIMIT, REMOVE_SOURCES, Row,
    SET_LISTS, compare_downloads, compare_installed, install, parse_dpkg_query, sizes,
};
use crate::cell::archive::tests::{
    AMD64_PACKAGES, APT_OPTIONS, BASE as BASE_IMAGE, DUMP, TRUST_STEPS, amd64_index, dump_text,
    fixture_definition, key_of, refuses_a_spoilt_line, script_cold_start, script_trust,
    stopped_after,
};
#[cfg(unix)]
use crate::cell::archive::tests::{run_script, scratch_with};
use crate::cell::archive::{
    LIST_SOURCES, LIST_STAGED, MEASURE, Measured, STAGE, WRITE_SOURCES, parse_measured, sources,
};
use crate::cell::definition::tests::planted;
use crate::cell::definition::{Arch, Definition, Digest, PackagePin};
use crate::cell::index::parse_packages;
use crate::cell::machine::MachineError;
use crate::cell::machine::tests::{OTHER_BOOT, boot};
use crate::cell::owned::tests::{
    BUILDER, CHECK, IMAGE, RUN, absent, config_json, created, owned, rm_with_volumes, start,
};
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, committed_definition, failed, ok, os, within};
use crate::cell::{Failure, finish};

const BASE: &str = "base-files\t13.8+deb13u1\tamd64\tinstall ok installed
debianutils\t5.23.2\tamd64\tinstall ok installed
libc6\t2.41-12\tamd64\tinstall ok installed
";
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

fn listing(text: &str) -> Vec<Row> {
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

fn architecture_independent_pin(definition: &Definition) -> &PackagePin {
    definition
        .packages_for(Arch::Amd64)
        .find(|pin| pin.name == "krb5-config")
        .unwrap()
}

#[test]
fn sizes_looks_up_an_architecture_independent_pin_as_all() {
    let definition = committed_definition();
    let pin = architecture_independent_pin(&definition);
    let record = format!(
        "Package: {}\nVersion: {}\nArchitecture: all\nFilename: {}\nSize: 123\nSHA256: {}\n",
        pin.name, pin.version, pin.filename, pin.sha256
    );
    let index = parse_packages(record.as_bytes()).unwrap();

    assert_eq!(sizes(&[pin], &index), Ok(vec![(pin, 123)]));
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

/// The query's line for a row, from its text with single spaces between
/// the first three fields.
fn line(row: &str) -> String {
    row.replacen(' ', "\t", 3) + "\n"
}

/// The row whose text is `text` ([`line`]).
fn row(text: &str) -> Row {
    listing(&line(text)).remove(0)
}

pub(in crate::cell) const KDC: &str = "krb5-kdc 1.21.3-5+deb13u1 amd64 install ok installed";
pub(in crate::cell) const LIBC: &str = "libc6 2.41-12 amd64 install ok installed";

/// [`KDC`] at another version, for another architecture, and not wholly
/// installed.
pub(in crate::cell) const KDC_VERSION: &str = "krb5-kdc 1.21.3-6 amd64 install ok installed";
pub(in crate::cell) const KDC_ARCH: &str = "krb5-kdc 1.21.3-5+deb13u1 arm64 install ok installed";
pub(in crate::cell) const KDC_STATUS: &str =
    "krb5-kdc 1.21.3-5+deb13u1 amd64 install ok half-installed";
/// A package that is neither pinned nor in the base image.
pub(in crate::cell) const ADDED: &str = "libkrb5-3 1.21.3-5+deb13u1 amd64 install ok installed";
/// [`LIBC`] at another version.
pub(in crate::cell) const LIBC_VERSION: &str = "libc6 2.41-13 amd64 install ok installed";

/// The package table of an image that shows the rows `shown` in place of
/// `row`.
#[track_caller]
pub(in crate::cell) fn table_with(row: &str, shown: &[&str]) -> Ran {
    let shown: String = shown.iter().map(|row| line(row)).collect();
    let table = planted(OK, &line(row), &shown);
    assert_ne!(table, OK);
    ok(table.as_bytes())
}

/// The violations for which the install refuses an image whose table shows
/// the rows `shown` in place of `row`, as its last step.
#[track_caller]
fn refused(row: &str, shown: &[&str]) -> Vec<InstallViolation> {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);
    run.replace("list installed packages", table_with(row, shown));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    stopped_after(&run.steps, "list installed packages");
    assert_eq!(run.unused(), Vec::<&str>::new());
    match result {
        Err(Failure::Install(violations)) => violations,
        other => panic!("{other:?}"),
    }
}

#[test]
fn install_added_package_returns_no_image() {
    // One more row for a package of the base image is an added one too.
    for added in [ADDED, LIBC] {
        assert_eq!(refused(LIBC, &[LIBC, added]), vec![unpinned(added)]);
    }
}

#[test]
fn install_base_package_changed_in_any_field_or_removed_returns_no_image() {
    for changed in [
        LIBC_VERSION,
        "libc6 2.41-12 arm64 install ok installed",
        "libc6 2.41-12 amd64 install ok unpacked",
    ] {
        assert_eq!(
            refused(LIBC, &[changed]),
            vec![unpinned(changed), libc_changed()]
        );
    }
    assert_eq!(refused(LIBC, &[]), vec![libc_changed()]);
}

/// The violation of the pin [`KDC`] shown as `found`.
pub(in crate::cell) fn wrong_row(found: &str) -> InstallViolation {
    InstallViolation::WrongRow {
        expected: row(KDC),
        found: row(found),
    }
}

/// The violation of the row `shown`, for which there is no pin.
pub(in crate::cell) fn unpinned(shown: &str) -> InstallViolation {
    InstallViolation::Unpinned(row(shown))
}

/// The violation of the base image's row [`LIBC`] not shown as it was.
pub(in crate::cell) fn libc_changed() -> InstallViolation {
    InstallViolation::BaseChanged(row(LIBC))
}

/// The violation of a second row for the pin [`KDC`].
pub(in crate::cell) fn repeated_row() -> InstallViolation {
    InstallViolation::RepeatedRow {
        package: "krb5-kdc".to_owned(),
    }
}

#[test]
fn install_pin_of_another_version_returns_no_image() {
    let found = KDC_VERSION;
    assert_eq!(refused(KDC, &[found]), vec![wrong_row(found)]);
}

#[test]
fn install_pin_of_another_architecture_returns_no_image() {
    let found = KDC_ARCH;
    assert_eq!(refused(KDC, &[found]), vec![wrong_row(found)]);
}

#[test]
fn install_half_installed_pin_returns_no_image() {
    let found = KDC_STATUS;
    assert_eq!(refused(KDC, &[found]), vec![wrong_row(found)]);
}

#[test]
fn install_second_row_for_a_pin_returns_no_image_whatever_it_shows() {
    assert_eq!(refused(KDC, &[KDC, KDC]), vec![repeated_row()]);
    let foreign = "krb5-kdc 1.21.3-5+deb13u1 i386 install ok installed";
    assert_eq!(
        refused(KDC, &[KDC, foreign]),
        vec![repeated_row(), wrong_row(foreign)]
    );
}

#[test]
fn install_absent_pin_returns_no_image() {
    assert_eq!(
        refused(KDC, &[]),
        vec![InstallViolation::NotInstalled {
            package: "krb5-kdc".to_owned()
        }]
    );
}

#[test]
fn compare_installed_wants_an_architecture_independent_pin_as_all() {
    let definition = committed_definition();
    let config = architecture_independent_pin(&definition);
    let (all, native) = (
        "krb5-config 2.7 all install ok installed",
        "krb5-config 2.7 amd64 install ok installed",
    );

    assert_eq!(compare_installed(&[config], &[], &[row(all)]), vec![]);
    assert_eq!(
        compare_installed(&[config], &[], &[row(native)]),
        vec![InstallViolation::WrongRow {
            expected: row(all),
            found: row(native),
        }]
    );
}

/// Rows of the package table, and the lines that print them.
fn table_rows(source: &mut Source) -> (Vec<Row>, Vec<String>) {
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for position in 0..source.usize_in(1..=6) {
        let package = format!("lib{position}{}", source.pick(&["", "-dev", "+x.y"]));
        let version = *source.pick(&["1:2.41-12+deb13u1", "20250419", "5.2.37-2+b10"]);
        let arch = *source.pick(&["amd64", "arm64", "all"]);
        let status = *source.pick(&["install ok installed", "deinstall ok config-files"]);
        lines.push(format!("{package}\t{version}\t{arch}\t{status}"));
        rows.push(Row {
            package,
            version: version.to_owned(),
            arch: arch.to_owned(),
            status: status.to_owned(),
        });
    }
    if rows.len() > 1 {
        source.mark_label("several rows");
    }
    (rows, lines)
}

#[test]
fn parse_dpkg_query_reads_back_every_row() {
    Property::new("parse_dpkg_query: every printed row is read back exactly")
        .require_label("several rows", 64)
        .check(table_rows, |(rows, lines)| {
            assert_eq!(parse_dpkg_query("q", &dump_text(lines)), Ok(rows.clone()));
        });
}

/// The ways [`parse_dpkg_query_refuses_a_line_that_is_not_four_plain_fields`] spoils
/// a line, in the order its generator picks them.
const ROW_REFUSALS: [&str; 8] = [
    "a missing field",
    "an empty field",
    "a fifth field",
    "an empty fifth field",
    "a space for a tab",
    "a terminal control",
    "a bidirectional control",
    "a carriage return at the end",
];

#[test]
fn parse_dpkg_query_refuses_a_line_that_is_not_four_plain_fields() {
    refuses_a_spoilt_line(
        "parse_dpkg_query: a line that is not four plain fields is refused",
        &ROW_REFUSALS,
        |source| table_rows(source).1,
        |source, line, kind| {
            let mut fields: Vec<&str> = line.split('\t').collect();
            let field = source.usize_in(0..=3);
            let spoilt;
            match kind {
                0 => {
                    fields.remove(field);
                }
                1 => fields[field] = "",
                2 => fields.push("x"),
                3 => fields.push(""),
                5 | 6 => {
                    let control = if kind == 5 { '\u{1b}' } else { '\u{202e}' };
                    spoilt = format!("{}{control}", fields[field]);
                    fields[field] = &spoilt;
                }
                7 => return format!("{line}\r"),
                _ => return line.replacen('\t', " ", 1),
            }
            fields.join("\t")
        },
        parse_dpkg_query,
    );
}

/// Scripts the steps up to the download, a clean prepare against the
/// fixture snapshot's amd64 index, the base listing's result `base` and the
/// download's result `download`.
fn script_until_download_with(
    run: &mut FakeRun,
    definition: &Definition,
    base: Ran,
    download: Ran,
) {
    script_cold_start(run);
    script_trust(run, definition, Arch::Amd64);
    run.script("list base packages", base);
    run.script("apt-get download", download);
}

/// Scripts the steps up to and including a clean download and its staging.
fn script_until_download(run: &mut FakeRun, definition: &Definition) {
    script_until_download_with(run, definition, ok(BASE.as_bytes()), ok(b""));
    run.script_ok(&["stage packages"]);
}

/// The steps after the staging, in the order the install runs them.
const AFTER_STAGING: [&str; 13] = [
    "measure packages",
    "remove sources",
    "list sources after removal",
    "dpkg -i",
    "check removed",
    "apt-config dump after install",
    "list sources before commit",
    "stop builder",
    "builder's state",
    "commit image",
    "image's label",
    "start check",
    "list installed packages",
];

/// The steps of a clean install, in order.
pub(in crate::cell) fn install_steps() -> Vec<&'static str> {
    [
        &["inspect base image", "pull image", "start builder"][..],
        &TRUST_STEPS,
        &["list base packages", "apt-get download", "stage packages"],
        &AFTER_STAGING,
    ]
    .concat()
}

/// Scripts the clean results of the steps after the staging, in the order
/// of [`AFTER_STAGING`], up to and not including the step `stop`; all of
/// them for `None`.
#[track_caller]
fn script_clean_after_staging(run: &mut FakeRun, definition: &Definition, stop: Option<&str>) {
    let end = stop.map_or(AFTER_STAGING.len(), |stop| {
        AFTER_STAGING.iter().position(|name| *name == stop).unwrap()
    });
    for name in &AFTER_STAGING[..end] {
        let ran = match *name {
            "measure packages" => ok(measure_output(&expected(definition)).as_bytes()),
            "apt-config dump after install" => ok(DUMP.as_bytes()),
            "stop builder" => created(BUILDER),
            "builder's state" => ok(b"exited false 0\n"),
            "commit image" => created(IMAGE),
            "image's label" => config_json(IMAGE, RUN),
            "start check" => created(CHECK),
            "list installed packages" => ok(OK.as_bytes()),
            _ => ok(b""),
        };
        run.script(name, ran);
    }
}

/// A fake engine whose outputs make an amd64 install of the fixture's pins
/// succeed.
pub(in crate::cell) fn clean_engine(definition: &Definition) -> FakeRun {
    let mut run = FakeRun::strict();
    script_until_download(&mut run, definition);
    script_clean_after_staging(&mut run, definition, None);
    run
}

#[test]
fn install_commits_the_stopped_builder_after_every_check_and_reads_the_images_own_table() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    let image = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(image, Ok(IMAGE.to_owned()));
    assert_eq!(run.names(), install_steps());
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert_eq!(
        run.step("pull image").args,
        os(&["pull", "--platform", "linux/amd64", BASE_IMAGE])
    );
    let options = [
        "--platform",
        "linux/amd64",
        "-e",
        "DEBIAN_FRONTEND=noninteractive",
    ];
    assert_eq!(
        run.step("start builder").args,
        start("builder", &options, BASE_IMAGE)
    );
    assert_eq!(
        run.step("stop builder").args,
        os(&["stop", "-t", "5", BUILDER])
    );
    assert_eq!(
        run.step("builder's state").args,
        os(&[
            "inspect",
            "-f",
            "{{.State.Status}} {{.State.Running}} {{.State.Pid}}",
            BUILDER
        ])
    );
    assert_eq!(run.step("commit image").args.last().unwrap(), BUILDER);
    // The table is read in a container started, with no network, from the
    // id the commit returned.
    assert_eq!(
        run.step("start check").args,
        start("check", &["--network", "none"], IMAGE)
    );
    let format = r"${Package}\t${Version}\t${Architecture}\t${Status}\n";
    for (step, container) in [
        ("list base packages", BUILDER),
        ("list installed packages", CHECK),
    ] {
        assert_eq!(
            run.step(step).args,
            within(container, &["dpkg-query", "-W", "-f", format]),
            "{step}"
        );
    }
}

/// Requires an install whose steps before `step` are clean, and whose step
/// `step`, the base listing or one after the staging, gives `ran`, to stop
/// there with `expected`. Returns the engine.
#[track_caller]
fn install_stops_at(step: &'static str, ran: Ran, expected: Failure) -> FakeRun {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    if step == "list base packages" {
        script_until_download_with(&mut run, &definition, ran, ok(b""));
    } else {
        script_until_download(&mut run, &definition);
        script_clean_after_staging(&mut run, &definition, Some(step));
        run.script(step, ran);
    }

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(result, Err(expected));
    stopped_after(&run.steps, step);
    run
}

#[test]
fn install_builder_not_shown_as_stopped_commits_nothing() {
    for state in [
        "running true 4242",
        "exited false 4242",
        "exited true 0",
        "dead false 0",
        "",
    ] {
        let expected = Failure::NotStopped(state.to_owned());
        install_stops_at("builder's state", created(state), expected);
    }
}

#[test]
fn install_builder_state_that_is_not_one_plain_line_is_refused() {
    for state in [
        &b"exited false 0\r\n"[..],
        b"exited false 0\n\n",
        b"exited\nfalse 0\n",
        b"exited \x1b[2Jfalse 0\n",
        "exited \u{202e}false 0\n".as_bytes(),
        b"exited \xff 0\n",
    ] {
        let step = "builder's state";
        install_stops_at(step, ok(state), Failure::UnexpectedOutput { step, line: 1 });
    }
}

#[test]
fn install_listing_or_state_over_its_limit_stops_there() {
    for (step, limit) in [
        ("list base packages", 256 << 10),
        ("builder's state", 4 << 10),
        ("list installed packages", 256 << 10),
    ] {
        let long = ok(&vec![b'x'; limit + 1]);
        install_stops_at(step, long, Failure::OutputLimit { step, limit });
    }
}

#[test]
fn install_builder_with_another_boot_id_fetches_nothing_and_only_the_builder_is_removed() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_cold_start(&mut run);
    run.script("builder's boot id", ok(OTHER_BOOT.as_bytes()));
    run.script_ok(&["remove container"]);
    run.respond("look for removed id", absent);
    let mut owned = owned();

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned);

    stopped_after(&run.steps, "builder's boot id");
    assert_eq!(result, Err(Failure::Machine(MachineError::OtherKernel)));
    assert_eq!(owned.remove(&mut run), Ok(()));
    assert_eq!(run.removals(), [rm_with_volumes(BUILDER)]);
}

#[test]
fn install_cut_short_leaves_every_object_made_so_far_to_be_removed() {
    let builder = os(&["rm", "-f", "-v", BUILDER]);
    let check = os(&["rm", "-f", "-v", CHECK]);
    let image = os(&["rmi", IMAGE]);
    // The step at which the time limit ends, and the removals then due; the
    // image's fails.
    for (step, removals) in [
        ("builder's boot id", vec![builder.clone()]),
        ("write sources", vec![builder.clone()]),
        ("dpkg -i", vec![builder.clone()]),
        ("stop builder", vec![builder.clone()]),
        ("image's label", vec![builder.clone(), image.clone()]),
        ("list installed packages", vec![check, builder, image]),
    ] {
        let definition = fixture_definition();
        let mut run = clean_engine(&definition);
        run.stall(step);
        run.respond("look for removed id", absent);
        run.script_ok(&["remove container"; 2]);
        let mut owned = owned();

        let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned);
        run.script("remove image", failed(1, b"image is in use\n"));
        let result = finish(result, owned.remove(&mut run));

        let cut_short = Failure::Deadline(step);
        let expected = if removals.contains(&os(&["rmi", IMAGE])) {
            Failure::AndTeardown {
                failure: Box::new(cut_short),
                teardown: Box::new(Failure::CleanUp(vec![Failure::Step {
                    name: "remove image",
                    code: Some(1),
                    detail: "image is in use".to_owned(),
                }])),
            }
        } else {
            cut_short
        };
        assert_eq!(result, Err(expected), "{step}");
        assert_eq!(run.removals(), removals, "{step}");
    }
}

#[test]
fn install_passes_values_as_arguments_not_script_text() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()).unwrap();

    // The largest size of `AMD64_SIZES`, then the options and the pins.
    let limited = ["exec", BUILDER, "sh", "-c", DOWNLOAD, "sh", "1877300"];
    let mut download = os(&[&limited[..], &APT_OPTIONS].concat());
    let pins = amd64(&definition).into_iter();
    download.extend(pins.map(|pin| format!("{}={}", pin.name, pin.version).into()));
    assert_eq!(run.step("apt-get download").args, download);
    let write = run.step("write sources");
    assert_eq!(
        write.args,
        ["exec", "-i", BUILDER, "sh", "-c", WRITE_SOURCES]
    );
    assert_eq!(
        write.stdin.as_deref(),
        Some(sources(&definition).as_bytes())
    );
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
    let mut run = FakeRun::strict();
    script_cold_start(&mut run);
    script_trust(&mut run, &definition, Arch::Amd64);

    let result = install(&mut run, &planted, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::NotInIndex {
            file: "krb5-kdc_1.21.3-5+deb13u2_amd64.deb".to_owned()
        }]))
    );
    stopped_after(&run.steps, "measure index");
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_runs_hash_check_before_dpkg() {
    let definition = fixture_definition();
    let pinned =
        Digest::parse_hex("5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1")
            .unwrap();
    let found = flip_first_digit(pinned);
    let measured = planted(
        &measure_output(&expected(&definition)),
        &pinned.to_string(),
        &found.to_string(),
    );
    let mismatch = Failure::Install(vec![InstallViolation::HashMismatch {
        file: KDC_FILE.to_owned(),
        expected: pinned,
        found,
    }]);

    let run = install_stops_at("measure packages", ok(measured.as_bytes()), mismatch);

    assert!(!run.names().contains(&"dpkg -i"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_right_hash_wrong_size_stops_before_dpkg() {
    let definition = fixture_definition();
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

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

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
}

#[test]
fn install_removes_the_trust_data_with_the_sources() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()).unwrap();

    let given = |script, paths: &[&str]| {
        os(&[&["exec", BUILDER, "sh", "-c", script, "sh"], paths].concat())
    };
    let removed = [
        "/etc/apt/sources.list.d/cell.sources",
        "/run/ironafs-cell-trust",
        "/var/cache/ironafs-cell-ca",
        "/run/ironafs-cell-ca",
        "/var/cache/cell",
    ];
    assert_eq!(
        run.step("remove sources").args,
        given(REMOVE_SOURCES, &removed)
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
    let gone = [&removed[..], &["/run/ironafs-cell-packages"]].concat();
    assert_eq!(run.step("check removed").args, given(LEFT_BEHIND, &gone));
    // The sources are listed in the same way before the update, before dpkg
    // runs and before the commit.
    for step in [
        "list sources",
        "list sources after removal",
        "list sources before commit",
    ] {
        assert_eq!(
            run.step(step).args,
            ["exec", BUILDER, "sh", "-c", LIST_SOURCES]
        );
    }
}

#[test]
fn install_trust_data_left_behind_stops_before_dpkg() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("remove sources"));
    run.script("remove sources", ok(b"/run/ironafs-cell-trust\n"));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::LeftBehind {
            path: "/run/ironafs-cell-trust".to_owned()
        }]))
    );
    stopped_after(&run.steps, "remove sources");
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_listing_not_utf8_or_with_error_output_is_refused() {
    let not_utf8 = ok(&[OK.as_bytes(), b"lib\xff\t1\tall\tx\n"].concat());
    let warned = Ran {
        stderr: b"dpkg-query: warning: first\nsecond\n".to_vec(),
        ..ok(OK.as_bytes())
    };
    for step in ["list base packages", "list installed packages"] {
        let unreadable = Failure::UnexpectedOutput {
            step,
            line: OK.lines().count() + 1,
        };
        let printed = Failure::Stderr {
            step,
            line: "dpkg-query: warning: first".to_owned(),
        };
        for (listing, refusal) in [(&not_utf8, unreadable), (&warned, printed)] {
            install_stops_at(step, listing.clone(), refusal);
        }
    }
}

#[test]
fn install_listings_that_differ_only_in_a_bad_byte_return_no_image() {
    // Read as replacement characters, the two rows would be equal.
    let spoilt = |byte: u8| ok(&[OK.as_bytes(), b"lib", &[byte], b"\t1\tall\tx\n"].concat());
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download_with(&mut run, &definition, spoilt(0xfe), ok(b""));
    run.script_ok(&["stage packages"]);
    script_clean_after_staging(&mut run, &definition, Some("list installed packages"));
    run.script("list installed packages", spoilt(0xff));

    assert_eq!(
        install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()),
        Err(Failure::UnexpectedOutput {
            step: "list base packages",
            line: OK.lines().count() + 1,
        })
    );
    stopped_after(&run.steps, "list base packages");
}

#[test]
fn install_unreadable_installed_listing_reports_its_step_and_line() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list installed packages"));
    run.script(
        "list installed packages",
        ok(format!("{OK}libc6\n").as_bytes()),
    );

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::UnexpectedOutput {
            step: "list installed packages",
            line: OK.lines().count() + 1,
        })
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_without_platform_pin_reports_missing_arch() {
    let mut definition = fixture_definition();
    definition
        .image
        .platforms
        .retain(|(arch, _)| *arch != Arch::Arm64);
    let mut run = FakeRun::strict();

    let result = install(&mut run, &definition, Arch::Arm64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::Definition(vec![
            crate::cell::definition::DefinitionError::MissingArch { arch: "arm64" }
        ]))
    );
    assert_eq!(run.steps.len(), 0);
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
            script_until_download_with(&mut run, &definition, ok(BASE.as_bytes()), ran);

            let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

            assert_eq!(
                result,
                Err(Failure::AptReported {
                    step: "apt-get download",
                    line: line.to_owned()
                }),
                "{line} on stderr: {on_stderr}"
            );
            stopped_after(&run.steps, "apt-get download");
        }
    }
}

#[test]
fn install_download_is_capped_at_the_largest_signed_size() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()).unwrap();

    let largest = expected(&definition)
        .iter()
        .map(|(_, size)| *size)
        .max()
        .unwrap();
    let download = run.step("apt-get download");
    assert_eq!(download.args[6], largest.to_string().as_str());
    assert!(
        DOWNLOAD.contains("prlimit --fsize=\"$limit\" apt-get download \"$@\"\n"),
        "{DOWNLOAD}"
    );
    // A fresh directory each time, never one the image left behind.
    assert!(
        DOWNLOAD.contains("rm -rf /var/cache/cell\nmkdir /var/cache/cell\n"),
        "{DOWNLOAD}"
    );
    assert!(!DOWNLOAD.contains("mkdir -p"), "{DOWNLOAD}");
}

#[test]
fn install_stages_the_downloads_and_installs_exactly_the_measured_files() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()).unwrap();

    assert_eq!(
        run.step("stage packages").args,
        [
            "exec",
            BUILDER,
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
            BUILDER,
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
        ["exec", BUILDER, "sh", "-c", INSTALL, "sh"]
    );
    assert_eq!(install_step.args[6..], staged);
    assert!(INSTALL.contains("dpkg -i -- \"$@\"\n"), "{INSTALL}");
    assert!(!INSTALL.contains('*'), "{INSTALL}");
}

#[test]
fn install_download_holding_a_link_is_refused_before_measuring() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    run.replace(
        "stage packages",
        ok(b"/var/cache/cell/krb5-kdc_1.21.3-5+deb13u1_amd64.deb\n"),
    );

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::NotRegular(vec![
            "/var/cache/cell/krb5-kdc_1.21.3-5+deb13u1_amd64.deb".to_owned()
        ]))
    );
    stopped_after(&run.steps, "stage packages");
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_trust_data_back_before_the_commit_stops_it() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("check removed"));
    run.script("check removed", ok(b"/run/ironafs-cell-trust\n"));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::LeftBehind {
            path: "/run/ironafs-cell-trust".to_owned()
        }]))
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_hidden_staged_file_is_measured_and_refused() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    let measured = measure_output(&expected(&definition))
        + "4 5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1  \
           /run/ironafs-cell-packages/.planted.deb\n";
    run.script("measure packages", ok(measured.as_bytes()));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::Install(vec![InstallViolation::Unexpected {
            file: ".planted.deb".to_owned()
        }]))
    );
    assert!(!run.names().contains(&"dpkg -i"));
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
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list sources after removal"));
    run.script("list sources after removal", ok(b".extra.list\n"));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::OtherSources(vec![".extra.list".to_owned()]))
    );
    assert!(!run.names().contains(&"dpkg -i"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
fn install_source_restored_by_a_package_stops_the_commit() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_download(&mut run, &definition);
    script_clean_after_staging(&mut run, &definition, Some("list sources before commit"));
    run.script(
        "list sources before commit",
        ok(b"sources.list\ndebian.sources\n"),
    );

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::OtherSources(vec![
            "sources.list".to_owned(),
            "debian.sources".to_owned()
        ]))
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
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
        let mut run = FakeRun::strict();
        script_until_config_after_install(&mut run, &definition, &format!("{DUMP}{line}\n"));

        let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

        assert_eq!(result, Err(Failure::AptConfig(key_of(line))), "{line}");
        stopped_after(&run.steps, "apt-config dump after install");
        assert!(!run.names().contains(&"commit image"));
        assert_eq!(run.unused(), Vec::<&str>::new());
    }
}

#[test]
fn install_checks_the_configuration_again_before_the_last_source_check() {
    let definition = fixture_definition();
    let mut run = clean_engine(&definition);

    install(&mut run, &definition, Arch::Amd64, boot(), &mut owned()).unwrap();

    for step in ["apt-config dump", "apt-config dump after install"] {
        assert_eq!(
            run.step(step).args,
            ["exec", BUILDER, "apt-config", "dump"],
            "{step}"
        );
    }
    let names = run.names();
    let at = |name| names.iter().position(|found| *found == name).unwrap();
    assert!(at("dpkg -i") < at("apt-config dump after install"));
    assert!(at("apt-config dump after install") < at("list sources before commit"));
}

#[test]
fn install_unreadable_configuration_after_the_install_names_that_step() {
    let definition = fixture_definition();
    let mut run = FakeRun::strict();
    script_until_config_after_install(&mut run, &definition, &format!("{DUMP}not a setting\n"));

    let result = install(&mut run, &definition, Arch::Amd64, boot(), &mut owned());

    assert_eq!(
        result,
        Err(Failure::UnexpectedOutput {
            step: "apt-config dump after install",
            line: DUMP.lines().count() + 1,
        })
    );
    assert!(!run.names().contains(&"commit image"));
    assert_eq!(run.unused(), Vec::<&str>::new());
}
