// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the generated apt source, the checks of the builder's apt
//! sources and configuration, the archive signature check, the verified
//! index, and the order of the steps that prepare a builder; and the
//! scripted snapshot the other cell modules' tests prepare against.

use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use super::{
    Measured, check_apt, check_apt_config, check_apt_update, check_sources, list_file,
    parse_measured, prepare, sources,
};
use crate::cell::Failure;
use crate::cell::ca::CaError;
use crate::cell::definition::{Arch, Definition, Digest, parse};
use crate::cell::index::IndexError;
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, failed, no_such_image, ok};
use crate::cell::state::{RunDir, State, Unknown, down, teardown};

/// The steps [`prepare`] runs once the builder has started, in order.
pub(in crate::cell) const TRUST_STEPS: [&str; 14] = [
    "write sources",
    "list sources",
    "apt-config dump",
    "fetch ca package",
    "measure ca package",
    "list ca members",
    "build ca bundle",
    "measure ca bundle",
    "apt-get update",
    "verify release",
    "read release",
    "copy index",
    "measure index",
    "read index",
];

/// The SHA-256 the scripted release lists for the scripted index, and the
/// scripted measurement reports.
const INDEX_SHA256: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// Part of the pinned image's `apt-config dump`, as it prints it.
pub(in crate::cell) const DUMP: &str = "APT \"\";
APT::Architecture \"arm64\";
APT::Update \"\";
APT::Update::Post-Invoke \"\";
APT::Update::Post-Invoke:: \"rm -f /var/cache/apt/archives/*.deb /var/cache/apt/archives/partial/*.deb /var/cache/apt/*.bin || true\";
Dir \"/\";
Dir::State \"var/lib/apt\";
Dir::State::lists \"lists/\";
Dir::Cache \"var/cache/apt\";
Dir::Cache::archives \"archives/\";
Dir::Cache::pkgcache \"\";
Dir::Etc \"etc/apt\";
Dir::Etc::sourcelist \"sources.list\";
Dir::Etc::sourceparts \"sources.list.d\";
Acquire::AllowInsecureRepositories \"0\";
Acquire::AllowWeakRepositories \"0\";
Acquire::AllowDowngradeToInsecureRepositories \"0\";
Acquire::Snapshots::URI::Host::deb.debian.org \"https://snapshot.debian.org/archive/@PATH@/@SNAPSHOTID@/\";
Acquire::GzipIndexes \"true\";
DPkg::Pre-Install-Pkgs \"\";
DPkg::Pre-Install-Pkgs:: \"/usr/sbin/dpkg-preconfigure --apt || true\";
DPkg::Post-Invoke \"\";
DPkg::Post-Invoke:: \"rm -f /var/cache/apt/archives/*.deb /var/cache/apt/archives/partial/*.deb /var/cache/apt/*.bin || true\";
";

/// The MD5 a scripted index record lists for a package: synthetic, the
/// first half of its SHA-256.
pub(in crate::cell) fn md5_of(sha256: &str) -> &str {
    sha256.get(..32).unwrap()
}

/// A `Packages` index holding a record for each line of `print_uris`,
/// `--print-uris` output with `SHA256:` hashes, and for the pinned CA
/// package.
pub(in crate::cell) fn packages_for(def: &Definition, print_uris: &str) -> String {
    let mut text = format!(
        "Package: {}\nVersion: {}\nArchitecture: all\nDescription: Common CA certificates\n \
         Second line.\nFilename: {}\nSize: {}\nSHA256: {}\n",
        def.ca.name, def.ca.version, def.ca.filename, def.ca.size, def.ca.sha256
    );
    for line in print_uris.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let pool = fields[0]
            .trim_matches('\'')
            .split_once("/pool/")
            .map(|(_, pool)| format!("pool/{}", pool.replace("%2b", "+")))
            .unwrap();
        let stem = fields[1].strip_suffix(".deb").unwrap();
        let parts: Vec<&str> = stem.split('_').collect();
        let sha256 = fields[3].strip_prefix("SHA256:").unwrap();
        write!(
            text,
            "\nPackage: {}\nVersion: {}\nArchitecture: {}\nFilename: {pool}\nSize: {}\n\
             MD5sum: {}\nSHA256: {sha256}\n",
            parts[0],
            parts[1].replace("%3a", ":"),
            parts[2],
            fields[2],
            md5_of(sha256)
        )
        .unwrap();
    }
    text
}

/// The results [`prepare`]'s steps return, once the builder has started,
/// for a clean run against a snapshot whose `arch` index is `packages`.
pub(in crate::cell) fn trust_results(
    def: &Definition,
    arch: Arch,
    packages: &str,
) -> Vec<(&'static str, Ran)> {
    let members: String = def.ca.members.iter().fold(String::new(), |text, member| {
        text + "./usr/share/ca-certificates/" + member + "\n"
    });
    let release = format!(
        "Suite: stable\nCodename: trixie\nSHA256:\n {INDEX_SHA256} {} main/binary-{}/Packages\n",
        packages.len(),
        arch.debian()
    );
    vec![
        ("write sources", ok(b"")),
        ("list sources", ok(b"cell.sources\n")),
        ("apt-config dump", ok(DUMP.as_bytes())),
        (
            "fetch ca package",
            ok(b"Get:1 https://snapshot.debian.org/archive/debian/20261120T023438Z/pool/main/c/\
                 ca-certificates/ca-certificates_20250419_all.deb [162 kB]\n\
                 Fetched 162 kB in 0s (1163 kB/s)\n"),
        ),
        (
            "measure ca package",
            ok(format!(
                "{} {}  /var/cache/ironafs-cell-ca/ca.deb\n",
                def.ca.size, def.ca.sha256
            )
            .as_bytes()),
        ),
        (
            "list ca members",
            ok(format!(
                "./\n./usr/share/ca-certificates/\n./usr/share/ca-certificates/mozilla/\n{members}\
                 ./usr/share/doc/ca-certificates/examples/local/Local_Root_CA.crt\n"
            )
            .as_bytes()),
        ),
        ("build ca bundle", ok(b"")),
        (
            "measure ca bundle",
            ok(format!("224449 {}  /run/ironafs-cell-trust/ca.pem\n", def.ca.bundle).as_bytes()),
        ),
        (
            "apt-get update",
            ok(b"Get:1 https://snapshot.debian.org/archive/debian/20261120T023438Z trixie InRelease [140 kB]\n\
                 Reading package lists...\n"),
        ),
        (
            "verify release",
            ok(b"04B54C3CDCA79751B16BC6B5225629DF75B188BD\n"),
        ),
        ("read release", ok(release.as_bytes())),
        ("copy index", ok(b"")),
        (
            "measure index",
            ok(format!(
                "{} {INDEX_SHA256}  /run/ironafs-cell-trust/Packages\n",
                packages.len()
            )
            .as_bytes()),
        ),
        ("read index", ok(packages.as_bytes())),
    ]
}

/// Scripts a clean run of [`prepare`]'s steps once the builder has
/// started, against a snapshot whose `arch` index is `packages`.
pub(in crate::cell) fn script_trust(
    run: &mut FakeRun,
    def: &Definition,
    arch: Arch,
    packages: &str,
) {
    for (name, ran) in trust_results(def, arch, packages) {
        run.script(name, ran);
    }
}

/// [`trust_results`] for the committed amd64 pins, with `name`'s result
/// replaced by `ran`.
fn trust_with(name: &str, ran: Ran) -> Vec<(&'static str, Ran)> {
    let definition = committed();
    let packages = packages_for(&definition, AMD64_URIS);
    let mut results = trust_results(&definition, Arch::Amd64, &packages);
    results
        .iter_mut()
        .find(|(step, _)| *step == name)
        .unwrap()
        .1 = ran;
    results
}

const AMD64_URIS: &str = include_str!("../../../tests/fixtures/cell/print-uris-amd64.txt");

fn committed() -> Definition {
    parse(include_str!("../../../cell/pins.txt")).unwrap()
}

#[test]
fn sources_has_signed_by_and_no_trusted() {
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();

    assert_eq!(
        sources(&definition),
        "Types: deb\n\
         URIs: https://snapshot.debian.org/archive/debian/20261120T023438Z\n\
         Suites: trixie\n\
         Components: main\n\
         Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg\n"
    );
}

#[test]
fn apt_update_output_with_gpg_error_is_refused() {
    let mut ran = ok(b"");
    ran.stderr = include_bytes!("../../../tests/fixtures/cell/apt-update-gpg-error.txt").to_vec();

    assert_eq!(
        check_apt_update(&ran),
        Err(Failure::ArchiveNotVerified(
            "  The following signatures couldn't be verified because the public key is not \
             available: NO_PUBKEY 0000000000000000"
                .to_owned()
        ))
    );
}

#[test]
fn apt_update_warning_on_stdout_is_refused() {
    let ran = ok(b"Hit:1 https://snapshot.invalid trixie InRelease\nW: some warning\n");

    assert_eq!(
        check_apt_update(&ran),
        Err(Failure::ArchiveNotVerified("W: some warning".to_owned()))
    );
}

#[test]
fn apt_update_nonzero_status_is_refused() {
    assert_eq!(
        check_apt_update(&failed(100, b"E: failed to fetch\n")),
        Err(Failure::Step {
            name: "apt-get update",
            code: Some(100),
            detail: "E: failed to fetch".to_owned(),
        })
    );
}

#[test]
fn apt_update_clean_output_is_accepted() {
    let ran =
        ok(b"Get:1 https://snapshot.invalid trixie InRelease [140 kB]\nReading package lists...\n");

    assert_eq!(check_apt_update(&ran), Ok(()));
}

/// Scripts a clean trust run against the committed amd64 pins.
fn script_committed_trust(run: &mut FakeRun) {
    let definition = committed();
    script_trust(
        run,
        &definition,
        Arch::Amd64,
        &packages_for(&definition, AMD64_URIS),
    );
}

/// The committed amd64 base image, by its platform digest.
const BASE: &str = "docker.io/library/debian@sha256:bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";

const BUILDER: &str = "ironafs-cell-r1-builder";

/// What the engine reports for a base image it holds.
fn present() -> Ran {
    ok(b"linux/amd64\n")
}

/// A run directory under a fresh target, holding a key file.
fn keyed_run_dir(name: &str) -> (PathBuf, RunDir) {
    let target = std::env::temp_dir().join(format!(
        "ironafs-xtask-cell-archive-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&target);
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    fs::create_dir(dir.root.join("keys")).unwrap();
    fs::write(dir.root.join("keys").join("rxkad.keytab"), b"key").unwrap();
    (target, dir)
}

/// Prepares the amd64 builder, then tears down from the state reloaded
/// from disk, as a later `cell down` after an interruption would.
fn prepare_then_teardown_from_disk(
    run: &mut FakeRun,
    dir: &RunDir,
) -> (Result<(), Failure>, Result<(), Failure>) {
    let definition = committed();
    let prepared = prepare(
        run,
        &definition,
        Arch::Amd64,
        dir,
        &mut State::default(),
        BUILDER,
    )
    .map(|_| ());
    let recorded = State::load(dir).unwrap();
    (prepared, teardown(run, dir, &recorded))
}

fn removals(run: &FakeRun) -> Vec<Vec<OsString>> {
    run.steps
        .iter()
        .filter(|step| step.name.starts_with("remove "))
        .map(|step| step.args.clone())
        .collect()
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn prepare_inspects_the_exact_base_reference_first() {
    let (target, dir) = keyed_run_dir("inspect-args");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);
    run.script("remove container", ok(b""));

    let _ = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        run.steps[0].args,
        os(&[
            "image",
            "inspect",
            "--format",
            "{{.Os}}/{{.Architecture}}",
            BASE
        ])
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn warm_base_image_survives_a_successful_run() {
    let (target, dir) = keyed_run_dir("warm-ok");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);
    run.script("remove container", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    // The image was already there, so it is neither pulled nor removed.
    assert_eq!(
        run.names(),
        [
            &["inspect base image", "start builder"][..],
            &TRUST_STEPS,
            &["remove container"]
        ]
        .concat()
    );
    assert_eq!(removals(&run), [os(&["rm", "-f", BUILDER])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn warm_base_image_survives_a_builder_failure() {
    let steps = trust_results(
        &committed(),
        Arch::Amd64,
        &packages_for(&committed(), AMD64_URIS),
    );
    let failing_steps = ["start builder"]
        .into_iter()
        .chain(steps.iter().map(|(name, _)| *name));
    for failing in failing_steps {
        let (target, dir) = keyed_run_dir("warm-fail");
        let mut run = FakeRun::strict();
        run.script("inspect base image", present());
        for (step, ran) in [("start builder", ok(b""))]
            .into_iter()
            .chain(steps.clone())
        {
            if step == failing {
                run.script(step, failed(100, b"E: failed\n"));
                break;
            }
            run.script(step, ran);
        }
        run.script("remove container", ok(b""));

        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

        assert!(
            matches!(prepared, Err(Failure::Step { name, .. }) if name == failing),
            "{failing}: {prepared:?}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(removals(&run), [os(&["rm", "-f", BUILDER])], "{failing}");
        assert_eq!(run.unused(), Vec::<&str>::new());
        assert!(!dir.root.exists());
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn cold_base_image_pulled_by_the_run_is_removed_once() {
    let (target, dir) = keyed_run_dir("cold-ok");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", ok(b""));
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);
    run.script("remove container", ok(b""));
    run.script("remove image", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(
        run.names(),
        [
            &["inspect base image", "pull image", "start builder"][..],
            &TRUST_STEPS,
            &["remove container", "remove image"]
        ]
        .concat()
    );
    assert_eq!(
        removals(&run),
        [os(&["rm", "-f", BUILDER]), os(&["rmi", BASE])]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn cold_pull_failing_before_the_reference_appears_is_torn_down() {
    let (target, dir) = keyed_run_dir("cold-before");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", failed(1, b"Error: network is unreachable\n"));
    // Nothing was pulled, so the engine reports the image already gone.
    run.script("remove image", no_such_image());

    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();
    let prepared = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    );
    // Ownership was written before the pull, so an interruption here is
    // recovered from the file alone.
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("pulled {BASE}\n")
    );
    let torn_down = teardown(&mut run, &dir, &State::load(&dir).unwrap());

    assert!(matches!(
        prepared,
        Err(Failure::Step {
            name: "pull image",
            ..
        })
    ));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(removals(&run), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn cold_pull_interrupted_after_the_reference_appears_is_removed() {
    let (target, dir) = keyed_run_dir("cold-after");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", failed(130, b"interrupted\n"));
    run.script("remove image", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert!(matches!(
        prepared,
        Err(Failure::Step {
            name: "pull image",
            ..
        })
    ));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(removals(&run), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_probe_failure_takes_no_ownership_and_pulls_nothing() {
    let (target, dir) = keyed_run_dir("probe-fails");
    let mut run = FakeRun::strict();
    run.script(
        "inspect base image",
        failed(
            1,
            b"Cannot connect to the Docker daemon at unix:///var/run/docker.sock\n",
        ),
    );

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        prepared,
        Err(Failure::Step {
            name: "inspect base image",
            code: Some(1),
            detail: "Cannot connect to the Docker daemon at unix:///var/run/docker.sock".to_owned(),
        })
    );
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.names(), ["inspect base image"]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_of_another_platform_stops_before_any_builder() {
    let (target, dir) = keyed_run_dir("wrong-platform");
    let mut run = FakeRun::strict();
    run.script("inspect base image", ok(b"linux/arm64\n"));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        prepared,
        Err(Failure::WrongPlatform {
            image: BASE.to_owned(),
            wanted: "linux/amd64".to_owned(),
            found: "linux/arm64".to_owned(),
        })
    );
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.names(), ["inspect base image"]);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn ownership_not_written_means_nothing_is_pulled() {
    let (target, dir) = keyed_run_dir("unwritten");
    // The state file cannot be written once the run directory is gone.
    fs::remove_dir_all(&dir.root).unwrap();
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    let mut state = State::default();

    let prepared = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut state,
        BUILDER,
    );

    assert!(matches!(prepared, Err(Failure::Io { .. })), "{prepared:?}");
    assert_eq!(run.names(), ["inspect base image"]);
    // Nothing unwritten is torn down later either.
    assert_eq!(state, State::default());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn failed_base_removal_is_reported_after_the_rest_and_retried() {
    let (target, dir) = keyed_run_dir("removal-fails");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", ok(b""));
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);
    run.script("remove container", ok(b""));
    run.script(
        "remove image",
        failed(1, b"Error: image is in use by a container\n"),
    );

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(
        torn_down,
        Err(Failure::Teardown(vec![Failure::Step {
            name: "remove image",
            code: Some(1),
            detail: "Error: image is in use by a container".to_owned(),
        }]))
    );
    assert_eq!(
        removals(&run),
        [os(&["rm", "-f", BUILDER]), os(&["rmi", BASE])]
    );
    assert!(!dir.root.join("keys").exists());
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("pulled {BASE}\n")
    );

    // A retry removes only what remains, then the run directory.
    run.script("remove image", ok(b""));
    assert_eq!(
        teardown(&mut run, &dir, &State::load(&dir).unwrap()),
        Ok(())
    );
    assert_eq!(
        removals(&run),
        [
            os(&["rm", "-f", BUILDER]),
            os(&["rmi", BASE]),
            os(&["rmi", BASE])
        ]
    );
    assert!(!dir.root.exists());
    assert_eq!(down(&mut run, &target, Unknown::Keep), Ok(None));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_answer_other_than_one_platform_line_is_refused() {
    for answer in [
        "",
        "\n",
        "linux/amd64\n\n",
        "linux/amd64\r\n",
        "linux/amd64\nlinux/amd64\n",
        "linux",
        "linux/",
        "/amd64",
        "linux/amd64/v8",
        "Linux/AMD64",
        " linux/amd64",
    ] {
        let (target, dir) = keyed_run_dir("answer-shape");
        let mut run = FakeRun::strict();
        run.script("inspect base image", ok(answer.as_bytes()));

        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

        assert_eq!(
            prepared,
            Err(Failure::UnexpectedOutput {
                step: "inspect base image",
                line: 1,
            }),
            "{answer:?}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(run.names(), ["inspect base image"], "{answer:?}");
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn base_image_answer_without_a_final_newline_is_read() {
    let (target, dir) = keyed_run_dir("no-newline");
    let mut run = FakeRun::strict();
    run.script("inspect base image", ok(b"linux/amd64"));
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);
    run.script("remove container", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

/// Prepares the committed amd64 builder, the base image already held,
/// against `results` for the steps after the builder starts.
fn prepare_with(name: &str, results: Vec<(&'static str, Ran)>) -> (FakeRun, Result<(), Failure>) {
    let (target, dir) = keyed_run_dir(name);
    let mut run = FakeRun::default();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    for (step, ran) in results {
        run.script(step, ran);
    }
    let prepared = prepare(
        &mut run,
        &committed(),
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    )
    .map(|_| ());
    fs::remove_dir_all(&target).unwrap();
    (run, prepared)
}

/// The steps run after `last`, which must have run.
#[track_caller]
fn stopped_after(run: &FakeRun, last: &str) {
    assert_eq!(run.names().last(), Some(&last), "{:?}", run.names());
}

#[test]
fn prepare_returns_the_verified_index() {
    let definition = committed();
    let (target, dir) = keyed_run_dir("index");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    script_committed_trust(&mut run);

    let index = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    )
    .unwrap();

    let kdc = index.get("krb5-kdc", "1.21.3-5+deb13u1", "amd64").unwrap();
    assert_eq!(
        kdc.sha256,
        Some(
            Digest::parse_hex("5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1")
                .unwrap()
        )
    );
    assert_eq!(kdc.size, 190_828);
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn write_sources_removes_every_other_source() {
    assert!(
        super::WRITE_SOURCES.contains("rm -rf /etc/apt/sources.list /etc/apt/sources.list.d\n")
    );
    assert!(super::LIST_SOURCES.contains("ls -A sources.list.d"));
}

#[test]
fn check_sources_accepts_only_the_cell_source() {
    assert_eq!(check_sources("cell.sources\n"), Ok(()));
    for listing in [
        "",
        "cell.sources\ndebian.sources\n",
        "sources.list\ncell.sources\n",
        "other.list\n",
    ] {
        assert_eq!(
            check_sources(listing),
            Err(Failure::OtherSources(
                listing.lines().map(str::to_owned).collect()
            )),
            "{listing:?}"
        );
    }
}

#[test]
fn prepare_with_another_source_stops_before_any_fetch() {
    let (run, prepared) = prepare_with(
        "other-source",
        trust_with("list sources", ok(b"cell.sources\nextra.sources\n")),
    );

    assert_eq!(
        prepared,
        Err(Failure::OtherSources(vec![
            "cell.sources".to_owned(),
            "extra.sources".to_owned()
        ]))
    );
    stopped_after(&run, "list sources");
}

#[test]
fn check_apt_config_accepts_the_image_dump() {
    assert_eq!(check_apt_config(DUMP), Ok(()));
}

#[test]
fn check_apt_config_refuses_weakened_tls_or_signatures() {
    for line in [
        "Acquire::https::Verify-Peer \"false\";",
        "Acquire::https::snapshot.debian.org::Verify-Host \"0\";",
        "Acquire::http::Proxy \"http://proxy.invalid:3128\";",
        "Acquire::https::Proxy::snapshot.debian.org \"DIRECT\";",
        "Acquire::https::CaInfo \"/tmp/other.pem\";",
        "Acquire::https::SslCert \"/tmp/client.pem\";",
        "Acquire::AllowInsecureRepositories \"1\";",
        "APT::Get::AllowUnauthenticated \"true\";",
        "Dir::Etc::sourceparts \"/tmp/sources\";",
        "Dir::Etc::sourcelist \"/tmp/sources.list\";",
        "Acquire::https::CaPath \"/etc/ssl/certs\";",
        "Acquire::https::CrlFile \"/tmp/crl.pem\";",
        "Acquire::https::IssuerCert \"/tmp/issuer.pem\";",
        "Acquire::https::SslKey \"/tmp/client.key\";",
        "Acquire::https::SslForceVersion \"TLSv1\";",
        "Acquire::AllowDowngradeToInsecureRepositories \"1\";",
        "Acquire::AllowWeakRepositories \"yes\";",
        "Dir \"/tmp/root/\";",
        "Dir::Etc \"tmp/apt\";",
        "Dir::State \"tmp/state\";",
        "Dir::State::lists \"/tmp/lists/\";",
        "Dir::Cache \"tmp/cache\";",
        "Dir::Cache::archives \"/tmp/archives/\";",
        // apt's keys are not case-sensitive.
        "dir::etc::sourceparts \"/tmp/sources\";",
        "DIR::STATE::LISTS \"/tmp/lists/\";",
        // Paths are: this is another directory.
        "Dir::State::lists \"LISTS/\";",
        // A hook the pinned image does not have, or another command in
        // one it has.
        "APT::Update::Pre-Invoke:: \"/tmp/hook\";",
        "APT::Update::Post-Invoke-Success:: \"/tmp/hook\";",
        "DPkg::Pre-Invoke:: \"/tmp/hook\";",
        "dpkg::post-invoke:: \"/tmp/hook\";",
        "DPkg::Pre-Install-Pkgs:: \"/tmp/hook\";",
    ] {
        assert_eq!(
            check_apt_config(&format!("{DUMP}{line}\n")),
            Err(Failure::AptConfig(line.to_owned())),
            "{line}"
        );
    }
}

#[test]
fn check_apt_config_refuses_a_dump_without_a_directory_setting() {
    assert_eq!(
        check_apt_config(""),
        Err(Failure::AptConfig("Dir is not set".to_owned()))
    );
    let without_lists = DUMP.replace("Dir::State::lists \"lists/\";\n", "");
    assert_eq!(
        check_apt_config(&without_lists),
        Err(Failure::AptConfig(
            "Dir::State::lists is not set".to_owned()
        ))
    );
}

#[test]
fn check_apt_config_reads_keys_without_regard_to_case() {
    let dump = DUMP
        .replace("Dir::State::lists ", "dir::state::LISTS ")
        .replace("DPkg::Post-Invoke:: ", "dpkg::post-invoke:: ");

    assert_eq!(check_apt_config(&dump), Ok(()));
}

#[test]
fn prepare_config_probe_printing_on_stderr_stops_before_any_fetch() {
    let ran = Ran {
        stderr: b"W: Unable to read /etc/apt/apt.conf.d/x - open (13: Permission denied)\n"
            .to_vec(),
        ..ok(DUMP.as_bytes())
    };
    let (run, prepared) = prepare_with("config-stderr", trust_with("apt-config dump", ran));

    assert_eq!(
        prepared,
        Err(Failure::Stderr {
            step: "apt-config dump",
            line: "W: Unable to read /etc/apt/apt.conf.d/x - open (13: Permission denied)"
                .to_owned()
        })
    );
    stopped_after(&run, "apt-config dump");
}

#[test]
fn check_apt_config_accepts_verification_left_on() {
    let dump = format!(
        "{DUMP}Acquire::https::Verify-Peer \"true\";\nAcquire::https::Verify-Host \"1\";\n"
    );

    assert_eq!(check_apt_config(&dump), Ok(()));
}

#[test]
fn check_apt_config_unreadable_line_reports_unexpected_output() {
    assert_eq!(
        check_apt_config("Dir \"/\";\nnot a setting\n"),
        Err(Failure::UnexpectedOutput {
            step: "apt-config dump",
            line: 2
        })
    );
}

#[test]
fn prepare_with_weakened_apt_config_stops_before_any_fetch() {
    let dump = format!("{DUMP}Acquire::https::Verify-Peer \"false\";\n");
    let (run, prepared) = prepare_with(
        "weak-config",
        trust_with("apt-config dump", ok(dump.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::AptConfig(
            "Acquire::https::Verify-Peer \"false\";".to_owned()
        ))
    );
    stopped_after(&run, "apt-config dump");
}

#[test]
fn prepare_fetches_the_pinned_ca_package_without_trusting_the_transport() {
    let (run, prepared) = prepare_with("fetch-args", trust_with("read index", ok(b"")));

    // The index read is empty, so the pinned package is not in it.
    assert_eq!(prepared, Err(Failure::Ca(CaError::NotInIndex)));
    let fetch = run
        .steps
        .iter()
        .find(|step| step.name == "fetch ca package")
        .unwrap();
    assert_eq!(
        fetch.args[fetch.args.len() - 3..],
        os(&[
            "snapshot.debian.org",
            "https://snapshot.debian.org/archive/debian/20261120T023438Z/pool/main/c/\
             ca-certificates/ca-certificates_20250419_all.deb",
            "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184",
        ])
    );
}

#[test]
fn prepare_ca_fetch_warning_is_refused() {
    let mut warned = ok(b"");
    warned.stderr = b"W: Download is performed unsandboxed as root\n".to_vec();
    let (run, prepared) = prepare_with("fetch-warning", trust_with("fetch ca package", warned));

    assert_eq!(
        prepared,
        Err(Failure::ArchiveNotVerified(
            "W: Download is performed unsandboxed as root".to_owned()
        ))
    );
    stopped_after(&run, "fetch ca package");
}

#[test]
fn prepare_ca_package_other_than_pinned_is_refused_before_extraction() {
    let definition = committed();
    let other = Digest([7; 32]);
    for (size, sha256) in [
        (definition.ca.size + 1, definition.ca.sha256),
        (definition.ca.size, other),
    ] {
        let measured = format!("{size} {sha256}  /var/cache/ironafs-cell-ca/ca.deb\n");
        let (run, prepared) = prepare_with(
            "ca-package",
            trust_with("measure ca package", ok(measured.as_bytes())),
        );

        assert_eq!(
            prepared,
            Err(Failure::Ca(CaError::Package {
                expected: (definition.ca.size, definition.ca.sha256),
                found: (size, sha256),
            }))
        );
        stopped_after(&run, "measure ca package");
    }
}

#[test]
fn prepare_ca_members_other_than_pinned_are_refused_before_the_bundle() {
    let definition = committed();
    let listing: String = definition
        .ca
        .members
        .iter()
        .skip(1)
        .fold(String::new(), |text, member| {
            text + "./usr/share/ca-certificates/" + member + "\n"
        })
        + "./usr/share/ca-certificates/mozilla/Planted_Root.crt\n";
    let (run, prepared) = prepare_with(
        "ca-members",
        trust_with("list ca members", ok(listing.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::Ca(CaError::Members {
            missing: vec!["mozilla/ACCVRAIZ1.crt".to_owned()],
            extra: vec!["mozilla/Planted_Root.crt".to_owned()],
        }))
    );
    stopped_after(&run, "list ca members");
}

#[test]
fn prepare_builds_the_bundle_from_the_pinned_members_in_order() {
    let definition = committed();
    let (run, _) = prepare_with("bundle-args", trust_with("read index", ok(b"")));

    let build = run
        .steps
        .iter()
        .find(|step| step.name == "build ca bundle")
        .unwrap();
    let members: Vec<OsString> = definition.ca.members.iter().map(OsString::from).collect();
    assert_eq!(build.args[build.args.len() - members.len()..], members);
}

#[test]
fn prepare_bundle_with_other_digest_is_refused_before_the_update() {
    let definition = committed();
    let measured = format!(
        "224449 {}  /run/ironafs-cell-trust/ca.pem\n",
        Digest([7; 32])
    );
    let (run, prepared) = prepare_with(
        "ca-bundle",
        trust_with("measure ca bundle", ok(measured.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::Ca(CaError::Bundle {
            expected: definition.ca.bundle,
            found: Digest([7; 32]),
        }))
    );
    stopped_after(&run, "measure ca bundle");
}

#[test]
fn prepare_gives_the_bundle_to_apt_for_the_snapshot_host_only() {
    let (run, _) = prepare_with("update-args", trust_with("read index", ok(b"")));

    let update = run
        .steps
        .iter()
        .find(|step| step.name == "apt-get update")
        .unwrap();
    assert_eq!(
        update.args,
        os(&[
            "exec",
            BUILDER,
            "apt-get",
            "-o",
            "Acquire::https::snapshot.debian.org::CaInfo=/run/ironafs-cell-trust/ca.pem",
            "-o",
            "Acquire::https::snapshot.debian.org::Verify-Peer=true",
            "-o",
            "Acquire::https::snapshot.debian.org::Verify-Host=true",
            "update",
        ])
    );
}

#[test]
fn apt_update_certificate_failure_is_refused() {
    let mut ran = ok(b"");
    ran.stderr =
        include_bytes!("../../../tests/fixtures/cell/apt-update-certificate-error.txt").to_vec();

    assert!(matches!(
        check_apt_update(&ran),
        Err(Failure::ArchiveNotVerified(line))
            if line.starts_with("W: Failed to fetch") && line.contains("certificate verify failed")
    ));
}

#[test]
fn check_apt_refuses_errors_and_notices_under_the_step_name() {
    assert_eq!(
        check_apt(
            "fetch ca package",
            &ok(b"N: Repository changed its Label\n")
        ),
        Err(Failure::ArchiveNotVerified(
            "N: Repository changed its Label".to_owned()
        ))
    );
    assert_eq!(
        check_apt("fetch ca package", &failed(100, b"E: Failed to fetch\n")),
        Err(Failure::Step {
            name: "fetch ca package",
            code: Some(100),
            detail: "E: Failed to fetch".to_owned(),
        })
    );
}

#[test]
fn prepare_release_without_a_signer_is_refused_before_reading_it() {
    let (run, prepared) = prepare_with("no-signer", trust_with("verify release", ok(b"")));

    assert_eq!(prepared, Err(Failure::Index(IndexError::NoSigner)));
    stopped_after(&run, "verify release");
}

#[test]
fn prepare_release_sqv_refuses_is_a_failed_step() {
    let (run, prepared) = prepare_with(
        "sqv-refuses",
        trust_with(
            "verify release",
            failed(1, b"Error: No acceptable signatures found\n"),
        ),
    );

    assert_eq!(
        prepared,
        Err(Failure::Step {
            name: "verify release",
            code: Some(1),
            detail: "Error: No acceptable signatures found".to_owned(),
        })
    );
    stopped_after(&run, "verify release");
}

#[test]
fn prepare_verifies_the_list_apt_wrote_into_a_private_output() {
    let (run, _) = prepare_with("sqv-args", trust_with("read index", ok(b"")));

    let verify = run
        .steps
        .iter()
        .find(|step| step.name == "verify release")
        .unwrap();
    assert_eq!(
        verify.args,
        os(&[
            "exec",
            BUILDER,
            "sqv",
            "--keyring",
            "/usr/share/keyrings/debian-archive-keyring.gpg",
            "--message",
            "--output",
            "/run/ironafs-cell-trust/Release",
            "/var/lib/apt/lists/snapshot.debian.org_archive_debian_20261120T023438Z_dists_trixie_InRelease",
        ])
    );
    let copy = run
        .steps
        .iter()
        .find(|step| step.name == "copy index")
        .unwrap();
    assert_eq!(
        copy.args.last().unwrap(),
        "/var/lib/apt/lists/snapshot.debian.org_archive_debian_20261120T023438Z_dists_trixie_main_binary-amd64_Packages"
    );
}

#[test]
fn prepare_release_without_an_index_entry_is_refused() {
    let release = "Suite: stable\nCodename: trixie\nSHA256:\n";
    let (run, prepared) = prepare_with(
        "no-entry",
        trust_with("read release", ok(release.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::Index(IndexError::ReleaseEntry {
            path: "main/binary-amd64/Packages".to_owned(),
            count: 0
        }))
    );
    stopped_after(&run, "read release");
}

#[test]
fn prepare_index_other_than_signed_is_refused_before_reading_it() {
    let definition = committed();
    let packages = packages_for(&definition, AMD64_URIS);
    let size = u64::try_from(packages.len()).unwrap();
    let signed = Digest::parse_hex(INDEX_SHA256).unwrap();
    for (found_size, found) in [(size + 1, signed), (size, Digest([7; 32]))] {
        let measured = format!("{found_size} {found}  /run/ironafs-cell-trust/Packages\n");
        let (run, prepared) = prepare_with(
            "index-differs",
            trust_with("measure index", ok(measured.as_bytes())),
        );

        assert_eq!(
            prepared,
            Err(Failure::Index(IndexError::IndexMismatch {
                path: "main/binary-amd64/Packages".to_owned(),
                expected: (size, signed),
                found: (found_size, found),
            }))
        );
        stopped_after(&run, "measure index");
    }
}

#[test]
fn prepare_index_without_the_pinned_ca_package_is_refused() {
    let definition = committed();
    let packages = packages_for(&definition, AMD64_URIS)
        .replace(&format!("Size: {}\n", definition.ca.size), "Size: 1\n");
    let mut results = trust_results(&definition, Arch::Amd64, &packages);
    results.retain(|(name, _)| *name != "read index");
    results.push(("read index", ok(packages.as_bytes())));
    let (_, prepared) = prepare_with("ca-not-indexed", results);

    assert_eq!(prepared, Err(Failure::Ca(CaError::NotInIndex)));
}

#[test]
fn list_file_names_the_list_as_apt_does() {
    assert_eq!(
        list_file(&committed(), "dists/trixie/InRelease"),
        "/var/lib/apt/lists/snapshot.debian.org_archive_debian_20261120T023438Z_dists_trixie_InRelease"
    );
}

#[test]
fn parse_measured_reads_size_digest_and_file() {
    let digest = "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184";

    assert_eq!(
        parse_measured(
            "m",
            &format!("161704 {digest}  /var/cache/ironafs-cell-ca/ca.deb\n")
        ),
        Ok(vec![Measured {
            file: "ca.deb".to_owned(),
            size: 161_704,
            sha256: Digest::parse_hex(digest).unwrap(),
        }])
    );
}

#[test]
fn parse_measured_bad_line_reports_unexpected_output() {
    for line in [
        "abc  /x.deb",
        "1 abc  /x.deb",
        "x ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184  /x.deb",
        "1 ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184  /dir/",
    ] {
        assert_eq!(
            parse_measured("m", line),
            Err(Failure::UnexpectedOutput { step: "m", line: 1 }),
            "{line}"
        );
    }
}
