// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the generated apt source, the checks of the builder's apt
//! sources and configuration, the archive signature check, the verified
//! index, and the order of the steps that prepare a builder; and the
//! scripted snapshot the other cell modules' tests prepare against.

use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

use ironafs_test_support::{Property, Source};

use super::{
    CELL_SOURCE, Measured, check_apt, check_apt_config, check_apt_update, check_sources, list_file,
    parse_measured, prepare, sources,
};
use crate::cell::Failure;
use crate::cell::ca::CaError;
use crate::cell::definition::{Arch, Definition, Digest};
use crate::cell::index::tests::{any_case, any_digest};
use crate::cell::index::{Index, IndexError, parse_packages};
use crate::cell::runtime::tests::{
    FakeRun, committed_definition, failed, no_such_image, ok, os, run_dir,
};
use crate::cell::runtime::{Ran, Step};
use crate::cell::state::{Object, RunDir, State, Unknown, down, teardown};
use crate::files::tests::{Call, Fault, Faults};

/// The steps [`prepare`] runs once the builder has started, in order.
pub(in crate::cell) const TRUST_STEPS: [&str; 14] = [
    "write sources",
    "list sources",
    "apt-config dump",
    "fetch ca package",
    "stage ca package",
    "measure ca package",
    "list ca members",
    "build ca bundle",
    "measure ca bundle",
    "apt-get update",
    "verify release",
    "measure release",
    "read index",
    "measure index",
];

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
Dir::Cache::srcpkgcache \"\";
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
Binary::apt::APT::Color \"1\";
Binary::apt::DPkg::Lock::Timeout \"120\";
";

/// The release text of the fixture snapshot, as `sqv` writes it: it lists
/// the two fixture indexes below by their size and SHA-256.
const RELEASE_TEXT: &[u8] = include_bytes!("../../../tests/fixtures/cell/release-trixie.txt");

/// Another release, as validly signed for the same suite and listing the
/// same indexes, that the pins do not name.
const OTHER_RELEASE: &[u8] =
    include_bytes!("../../../tests/fixtures/cell/release-trixie-other.txt");

/// The fixture snapshot's `Packages` indexes: the pinned CA package and
/// the packages the pin file lists, a partial set rather than the
/// resolved closure, each record written out in the file. Each
/// record's MD5 is synthetic, the first half of its SHA-256.
pub(in crate::cell) const AMD64_PACKAGES: &str =
    include_str!("../../../tests/fixtures/cell/packages-amd64.txt");
pub(in crate::cell) const ARM64_PACKAGES: &str =
    include_str!("../../../tests/fixtures/cell/packages-arm64.txt");
pub(in crate::cell) const CHANGED_AMD64_PACKAGES: &[u8] =
    include_bytes!("../../../tests/fixtures/cell/packages-amd64-changed.txt");

const AMD64_SHA256: &str = "c3ce56e1140bbce8212f9ccb869b05112cbb3c44d5a972b0d928829659775dc5";
const CHANGED_AMD64_SHA256: &str =
    "483f57c94145152f72b62b722d33504ca09c840799b8dd2e791b7cf9babdbf7f";

/// The SHA-256 of the release fixture, which [`fixture_definition`] pins.
const RELEASE_SHA256: &str = "1b9e889dd4a433f7f5cf184a8fe0fa03cc2e76c70c4527995b21e0827e00dc7d";
const OTHER_RELEASE_SHA256: &str =
    "59cac3033426cffd4a8be429562544be2f3865f80bc2a7c0a94a16d5f20461db";

/// The fixtures' SHA-256 digests, taken with `sha256sum` when they were
/// written and not derived from anything in these tests. The fake below
/// answers by matching the input against the fixtures' current bytes, so
/// it alone would give an edited fixture its old digest;
/// `known_digests_are_the_fixtures_own` checks each digest against the
/// fixture's bytes with the host's own tool.
const KNOWN: [Fixture; 5] = [
    (RELEASE_TEXT, RELEASE_SHA256),
    (OTHER_RELEASE, OTHER_RELEASE_SHA256),
    (AMD64_PACKAGES.as_bytes(), AMD64_SHA256),
    (
        ARM64_PACKAGES.as_bytes(),
        "0363e830e0123b7d6ccbaaebf770d4a01b0f679b85fd993172decc8321c31a5a",
    ),
    (CHANGED_AMD64_PACKAGES, CHANGED_AMD64_SHA256),
];

type Fixture = (&'static [u8], &'static str);

struct CaIndexFixture {
    change: &'static str,
    release: Fixture,
    index: Fixture,
}

// Each Release lists the modified amd64 index and the unchanged arm64
// index. Only one field in the CA stanza differs from the matching index.
const CA_INDEX_FIXTURES: [CaIndexFixture; 3] = [
    CaIndexFixture {
        change: "identity",
        release: (
            include_bytes!("../../../tests/fixtures/cell/release-ca-identity.txt"),
            "467f146cd5b798008763d4d9739090b07d97ff52da103999458a5026bb951406",
        ),
        index: (
            include_bytes!("../../../tests/fixtures/cell/packages-amd64-ca-identity.txt"),
            "e63a6ccfc451aceb7a2ef9c7a350f4a33f7247f42f5f18ec9cd0b369ef408dcc",
        ),
    },
    CaIndexFixture {
        change: "size",
        release: (
            include_bytes!("../../../tests/fixtures/cell/release-ca-size.txt"),
            "965ffcf2e2eb0889ad5405dde6b17717b82eccfc51d638bd0d4afb2b7c2af3d5",
        ),
        index: (
            include_bytes!("../../../tests/fixtures/cell/packages-amd64-ca-size.txt"),
            "68e75d6a90c06c42b7a769eb486d71749d3708b2d4b3848d7e5c6bc989cbeb8d",
        ),
    },
    CaIndexFixture {
        change: "digest",
        release: (
            include_bytes!("../../../tests/fixtures/cell/release-ca-digest.txt"),
            "13c476f9e7e5d8f050d5f116d22bb0929eff6c60ebf7ce687ee69ba0d92780ad",
        ),
        index: (
            include_bytes!("../../../tests/fixtures/cell/packages-amd64-ca-digest.txt"),
            "59627d8930302ee3c8a5a8f6a15cd03a060b7f6d1a4f9f6e68706a7d4131d4fa",
        ),
    },
];

fn known_fixtures() -> impl Iterator<Item = Fixture> {
    KNOWN.into_iter().chain(
        CA_INDEX_FIXTURES
            .iter()
            .flat_map(|fixture| [fixture.release, fixture.index]),
    )
}

/// Each [`KNOWN`] digest is the SHA-256 of its fixture's bytes, as the
/// host's `sha256sum`, or `shasum -a 256` where that is the tool, computes
/// it: a fixture edited without its digest fails here.
///
/// Only on Unix, like the other tests that run a host tool.
#[cfg(unix)]
#[test]
fn known_digests_are_the_fixtures_own() {
    use std::io::Write;
    use std::process::Stdio;

    for (bytes, digest) in known_fixtures() {
        let mut child = crate::Command::new("sha256sum")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .or_else(|_| {
                crate::Command::new("shasum")
                    .args(["-a", "256"])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
            })
            .unwrap();
        child.stdin.take().unwrap().write_all(bytes).unwrap();
        let ran = child.wait_with_output().unwrap();
        assert!(ran.status.success(), "{ran:?}");
        assert_eq!(
            String::from_utf8(ran.stdout).unwrap(),
            format!("{digest}  -\n")
        );
    }
}

/// What `sha256sum` prints for input none of [`KNOWN`] is: a digest no
/// fixture has.
const UNKNOWN: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

/// The signers `sqv` reports for a verified release.
const SIGNERS: &[u8] = b"04B54C3CDCA79751B16BC6B5225629DF75B188BD\n";

/// `sha256sum` of the step's input, for the fixtures: the step's input
/// is measured, not the test's expectation of it.
pub(in crate::cell) fn sha256sum(step: &Step) -> Ran {
    let input = step.stdin.as_deref().unwrap_or_default();
    let digest = known_fixtures()
        .find(|(bytes, _)| *bytes == input)
        .map_or(UNKNOWN, |(_, digest)| digest);
    ok(format!("{digest}  -\n").as_bytes())
}

/// The fixture index for `arch`.
pub(in crate::cell) fn packages(arch: Arch) -> &'static str {
    match arch {
        Arch::Amd64 => AMD64_PACKAGES,
        Arch::Arm64 => ARM64_PACKAGES,
    }
}

/// The fixture snapshot's amd64 index, parsed.
pub(in crate::cell) fn amd64_index() -> Index {
    parse_packages(packages(Arch::Amd64).as_bytes()).unwrap()
}

/// The committed pins, with the fixture snapshot's release pinned in place
/// of the real snapshot's.
pub(in crate::cell) fn fixture_definition() -> Definition {
    let mut definition = committed_definition();
    definition.snapshot.release = Digest::parse_hex(RELEASE_SHA256).unwrap();
    definition
}

pub(in crate::cell) fn ca_index_definitions() -> impl Iterator<Item = (&'static str, Definition)> {
    CA_INDEX_FIXTURES.iter().map(|fixture| {
        let mut definition = fixture_definition();
        definition.snapshot.release = Digest::parse_hex(fixture.release.1).unwrap();
        (fixture.change, definition)
    })
}

/// What the verify step returns for a release `sqv` verified: the release
/// text on its output and the signers on its error stream.
fn verified(release: &[u8]) -> Ran {
    Ran {
        stderr: SIGNERS.to_vec(),
        ..ok(release)
    }
}

/// The MD5 a fixture record lists for a package: synthetic, the first half
/// of its SHA-256.
pub(in crate::cell) fn md5_of(sha256: &str) -> &str {
    sha256.get(..32).unwrap()
}

/// The lines a listing of the CA package gives `members`, as `tar` lists
/// them under the package's certificate directory.
fn member_lines(members: &[String]) -> String {
    members.iter().fold(String::new(), |text, member| {
        text + "./usr/share/ca-certificates/" + member + "\n"
    })
}

/// The scripted results of [`prepare`]'s steps once the builder has
/// started, for a clean run against the fixture snapshot for `arch`. The
/// measurements are not scripted: [`script_trust`] measures what the
/// steps are given.
pub(in crate::cell) fn trust_results(def: &Definition, arch: Arch) -> Vec<(&'static str, Ran)> {
    let members = member_lines(&def.ca.members);
    let release_pin = def.snapshot.release.to_string();
    let fixture = CA_INDEX_FIXTURES
        .iter()
        .find(|fixture| fixture.release.1 == release_pin);
    let release = fixture.map_or(RELEASE_TEXT, |fixture| fixture.release.0);
    let index = match (arch, fixture) {
        (Arch::Amd64, Some(fixture)) => fixture.index.0,
        _ => packages(arch).as_bytes(),
    };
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
                "{} {}  /run/ironafs-cell-ca/ca.deb\n",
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
        ("stage ca package", ok(b"")),
        (
            "measure ca bundle",
            ok(format!("224449 {}  /run/ironafs-cell-trust/ca.pem\n", def.ca.bundle).as_bytes()),
        ),
        (
            "apt-get update",
            ok(b"Get:1 https://snapshot.debian.org/archive/debian/20261120T023438Z trixie InRelease [140 kB]\n\
                 Reading package lists...\n"),
        ),
        ("verify release", verified(release)),
        ("read index", ok(index)),
    ]
}

/// A failed inspection naming the exact base being acquired.
pub(in crate::cell) fn absent_base(image: &str) -> Ran {
    failed(1, format!("Error: No such image: {image}\n").as_bytes())
}

/// Scripts a builder's start from a base image the engine does not hold:
/// the probe finds none, and the pull and the start succeed.
pub(in crate::cell) fn script_cold_start(run: &mut FakeRun, image: &str) {
    run.script("inspect base image", absent_base(image));
    run.script_ok(&["pull image", "start builder"]);
}

/// Scripts `results` and measures the release and the index with
/// [`sha256sum`].
fn script_results(run: &mut FakeRun, results: Vec<(&'static str, Ran)>) {
    for (name, ran) in results {
        run.script(name, ran);
    }
    run.respond("measure release", sha256sum);
    run.respond("measure index", sha256sum);
}

/// Scripts a clean run of [`prepare`]'s steps once the builder has
/// started, against the fixture snapshot for `arch`.
pub(in crate::cell) fn script_trust(run: &mut FakeRun, def: &Definition, arch: Arch) {
    script_results(run, trust_results(def, arch));
}

/// A digest the synthetic release lists for a synthetic index.
const SYNTHETIC: &str = "5555555555555555555555555555555555555555555555555555555555555555";

/// Scripts a clean run against a synthetic snapshot whose `arch` index is
/// `packages`, for a test whose subject is what the index holds: the
/// release lists the index by a synthetic digest and the measurements are
/// scripted to agree, so these runs never show the byte binding, which the
/// fixture runs do.
pub(in crate::cell) fn script_synthetic_trust(
    run: &mut FakeRun,
    def: &Definition,
    arch: Arch,
    packages: &str,
) {
    let release = format!(
        "Suite: stable\nCodename: trixie\nSHA256:\n {SYNTHETIC} {} main/binary-{}/Packages\n",
        packages.len(),
        arch.debian()
    );
    for (name, ran) in trust_results(def, arch) {
        let ran = match name {
            "verify release" => verified(release.as_bytes()),
            "read index" => ok(packages.as_bytes()),
            _ => ran,
        };
        run.script(name, ran);
    }
    run.script(
        "measure release",
        ok(format!("{}  -\n", def.snapshot.release).as_bytes()),
    );
    run.script("measure index", ok(format!("{SYNTHETIC}  -\n").as_bytes()));
}

/// [`trust_results`] for amd64, with `name`'s result set to `ran`.
fn trust_with(name: &'static str, ran: Ran) -> Vec<(&'static str, Ran)> {
    let mut results = trust_results(&fixture_definition(), Arch::Amd64);
    match results.iter_mut().find(|(step, _)| *step == name) {
        Some(result) => result.1 = ran,
        None => results.push((name, ran)),
    }
    results
}

/// One unsuitable result at the verifier or index-read boundary.
pub(in crate::cell) struct PinEvidence {
    pub(in crate::cell) step: &'static str,
    pub(in crate::cell) ran: Ran,
    pub(in crate::cell) last: &'static str,
    pub(in crate::cell) failure: Failure,
}

impl PinEvidence {
    pub(in crate::cell) fn script(&self, run: &mut FakeRun) {
        script_results(run, trust_with(self.step, self.ran.clone()));
    }
}

pub(in crate::cell) fn pin_evidence_cases() -> [PinEvidence; 7] {
    let size = AMD64_PACKAGES.len() as u64;
    assert_eq!(CHANGED_AMD64_PACKAGES.len() as u64, size);
    let failed_hash = |step, digest| PinEvidence {
        step,
        ran: Ran {
            stdout: format!("{digest}  -\n").into_bytes(),
            ..failed(1, b"hash failed\n")
        },
        last: step,
        failure: Failure::Step {
            name: step,
            code: Some(1),
            detail: "hash failed".to_owned(),
        },
    };
    [
        PinEvidence {
            step: "verify release",
            // Even well-formed output must not survive a failed status.
            ran: Ran {
                success: false,
                code: Some(1),
                ..verified(RELEASE_TEXT)
            },
            last: "verify release",
            failure: Failure::Step {
                name: "verify release",
                code: Some(1),
                detail: String::from_utf8_lossy(SIGNERS).trim_end().to_owned(),
            },
        },
        PinEvidence {
            step: "verify release",
            ran: failed(127, b"sh: sqv: not found\n"),
            last: "verify release",
            failure: Failure::Step {
                name: "verify release",
                code: Some(127),
                detail: "sh: sqv: not found".to_owned(),
            },
        },
        PinEvidence {
            step: "verify release",
            ran: Ran {
                stderr: SIGNERS[..39].to_vec(),
                ..ok(RELEASE_TEXT)
            },
            last: "verify release",
            failure: Failure::Index(IndexError::NoSigner),
        },
        failed_hash("measure release", RELEASE_SHA256),
        PinEvidence {
            step: "verify release",
            ran: verified(OTHER_RELEASE),
            last: "measure release",
            failure: Failure::Index(IndexError::ReleaseNotPinned {
                expected: Digest::parse_hex(RELEASE_SHA256).unwrap(),
                found: Digest::parse_hex(OTHER_RELEASE_SHA256).unwrap(),
            }),
        },
        failed_hash("measure index", AMD64_SHA256),
        PinEvidence {
            step: "read index",
            ran: ok(CHANGED_AMD64_PACKAGES),
            last: "measure index",
            failure: Failure::Index(IndexError::IndexMismatch {
                path: "main/binary-amd64/Packages".to_owned(),
                expected: (size, Digest::parse_hex(AMD64_SHA256).unwrap()),
                found: (size, Digest::parse_hex(CHANGED_AMD64_SHA256).unwrap()),
            }),
        },
    ]
}

#[test]
fn sources_has_signed_by_and_no_trusted() {
    let definition = committed_definition();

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
        Err(Failure::AptReported {
            step: "apt-get update",
            line: "  The following signatures couldn't be verified because the public key is not \
                   available: NO_PUBKEY 0000000000000000"
                .to_owned()
        })
    );
}

#[test]
fn apt_update_warning_on_stdout_is_refused() {
    let ran = ok(b"Hit:1 https://snapshot.invalid trixie InRelease\nW: some warning\n");

    assert_eq!(
        check_apt_update(&ran),
        Err(Failure::AptReported {
            step: "apt-get update",
            line: "W: some warning".to_owned()
        })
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
    script_trust(run, &fixture_definition(), Arch::Amd64);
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
    let (target, dir) = run_dir("archive", name);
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
    let definition = fixture_definition();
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
    assert_eq!(run.removals(), [os(&["rm", "-f", BUILDER])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn warm_base_image_survives_a_builder_failure() {
    let steps = trust_results(&fixture_definition(), Arch::Amd64);
    for failing in ["start builder"].into_iter().chain(TRUST_STEPS) {
        let (target, dir) = keyed_run_dir("warm-fail");
        let mut run = FakeRun::strict();
        run.script("inspect base image", present());
        run.respond("measure release", sha256sum);
        run.respond("measure index", sha256sum);
        for step in ["start builder"].into_iter().chain(TRUST_STEPS) {
            if step == failing {
                run.script(step, failed(100, b"E: failed\n"));
                break;
            }
            if let Some((_, ran)) = steps.iter().find(|(name, _)| *name == step) {
                run.script(step, ran.clone());
            } else if step == "start builder" {
                run.script(step, ok(b""));
            }
        }
        run.script("remove container", ok(b""));

        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

        assert!(
            matches!(prepared, Err(Failure::Step { name, .. }) if name == failing),
            "{failing}: {prepared:?}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(run.removals(), [os(&["rm", "-f", BUILDER])], "{failing}");
        assert_eq!(run.unused(), Vec::<&str>::new());
        assert!(!dir.root.exists());
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn cold_base_image_pulled_by_the_run_is_removed_once() {
    let (target, dir) = keyed_run_dir("cold-ok");
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, BASE);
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
        run.removals(),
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
    run.script("inspect base image", absent_base(BASE));
    run.script("pull image", failed(1, b"Error: network is unreachable\n"));
    // Nothing was pulled, so the engine reports the image already gone.
    run.script(
        "remove image",
        failed(1, format!("Error: No such image: {BASE}\n").as_bytes()),
    );

    let definition = committed_definition();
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
    assert_eq!(run.removals(), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn cold_pull_failing_with_unnamed_removal_keeps_the_reference() {
    let (target, dir) = keyed_run_dir("cold-unnamed");
    let mut run = FakeRun::strict();
    run.script("inspect base image", absent_base(BASE));
    run.script("pull image", failed(1, b"unreachable"));
    run.script("remove image", no_such_image());

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);
    assert_eq!(
        prepared,
        Err(Failure::Step {
            name: "pull image",
            code: Some(1),
            detail: "unreachable".to_owned(),
        })
    );
    assert_eq!(
        torn_down,
        Err(Failure::Teardown(vec![Failure::Step {
            name: "remove image",
            code: Some(1),
            detail: "Error response from daemon: No such image".to_owned(),
        }]))
    );
    assert_eq!(run.removals(), [os(&["rmi", BASE])]);
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("pulled {BASE}\n")
    );
    fs::remove_dir_all(target).unwrap();
}

#[test]
fn cold_pull_interrupted_after_the_reference_appears_is_removed() {
    let (target, dir) = keyed_run_dir("cold-after");
    let mut run = FakeRun::strict();
    run.script("inspect base image", absent_base(BASE));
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
    assert_eq!(run.removals(), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_probe_accepts_only_named_absence_spellings() {
    let familiar = BASE.strip_prefix("docker.io/library/").unwrap();
    for message in [
        format!("Error response from daemon: No such image: {familiar}"),
        format!("Error: {BASE}: image not known"),
        format!("Error: No such image: {BASE}"),
        format!("Error: No such image: {familiar}"),
        format!("Error response from daemon: No such image: {BASE}"),
    ] {
        for ending in ["", "\n"] {
            for stdout in ["", "\n"] {
                let mut run = FakeRun::strict();
                let response = Ran {
                    stdout: stdout.as_bytes().to_vec(),
                    ..failed(1, format!("{message}{ending}").as_bytes())
                };
                run.script("inspect base image", response);
                assert_eq!(
                    super::base_presence(&mut run, BASE, "linux/amd64"),
                    Ok(super::Presence::Absent),
                    "stdout {stdout:?}, stderr ending {ending:?}"
                );
            }
        }
    }
}

#[test]
fn ambiguous_base_image_probe_never_claims_ownership() {
    for (label, code, message, stdout) in [
        (
            "context",
            1,
            "context unavailable: no such image cache".to_owned(),
            "",
        ),
        ("other", 1, format!("Error: No such image: {OTHER}"), ""),
        ("unnamed", 1, "Error: No such image".to_owned(), ""),
        (
            "stdout",
            1,
            format!("Error: No such image: {BASE}"),
            "unexpected",
        ),
        (
            "two-lfs",
            1,
            format!("Error: No such image: {BASE}"),
            "\n\n",
        ),
        ("exit", 2, format!("Error: {BASE}: image not known"), ""),
    ] {
        let (target, dir) = keyed_run_dir(&format!("probe-{label}"));
        let mut run = FakeRun::strict();
        let mut ran = failed(code, message.as_bytes());
        ran.stdout = stdout.as_bytes().to_vec();
        run.script("inspect base image", ran);
        run.script("pull image", failed(1, b"unexpected pull"));
        run.script_ok(&["remove image"]);
        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);
        assert_eq!(
            prepared,
            Err(Failure::Step {
                name: "inspect base image",
                code: Some(code),
                detail: message,
            }),
            "{label}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(run.names(), ["inspect base image"]);
        fs::remove_dir_all(target).unwrap();
    }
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
    let definition = committed_definition();
    let mut run = FakeRun::strict();
    run.script("inspect base image", absent_base(BASE));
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
    script_cold_start(&mut run, BASE);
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
        run.removals(),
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
        run.removals(),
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
    script_results(&mut run, results);
    let prepared = prepare(
        &mut run,
        &fixture_definition(),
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

fn prepare_scripted(
    name: &str,
    definition: &Definition,
    script: impl FnOnce(&mut FakeRun),
) -> (FakeRun, Result<Index, Failure>) {
    let (target, dir) = keyed_run_dir(name);
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, BASE);
    script(&mut run);
    let result = prepare(
        &mut run,
        definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    );
    fs::remove_dir_all(&target).unwrap();
    (run, result)
}

pub(in crate::cell) fn index_read_count(run: &FakeRun, arch: Arch) -> usize {
    let path = list_file(
        &fixture_definition(),
        &format!("dists/trixie/main/binary-{}/Packages", arch.debian()),
    );
    run.steps
        .iter()
        .filter(|step| step.args.last().is_some_and(|arg| *arg == path.as_str()))
        .count()
}

#[test]
fn pin_refuses_unavailable_verifier_and_changed_index_before_emitting() {
    let definition = fixture_definition();
    for case in pin_evidence_cases() {
        let (run, result) =
            prepare_scripted("bad-pin-evidence", &definition, |run| case.script(run));

        assert_eq!(result.map(|_| ()), Err(case.failure));
        stopped_after(&run, case.last);
    }

    let (run, result) = prepare_scripted("checked-index", &definition, |run| {
        script_trust(run, &definition, Arch::Amd64);
        run.script("reopen index", ok(CHANGED_AMD64_PACKAGES));
    });

    assert_eq!(result, Ok(amd64_index()));
    assert_eq!(
        run.step("measure index").stdin.as_deref(),
        Some(AMD64_PACKAGES.as_bytes()),
    );
    assert_eq!(
        index_read_count(&run, Arch::Amd64),
        1,
        "the signed index must be read once"
    );
}

#[test]
fn prepare_returns_the_verified_index() {
    let definition = fixture_definition();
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
    assert!(super::LIST_SOURCES.contains("ls -A sources.list.d/"));
}

/// Runs [`LIST_SOURCES`] with `sh` against a fresh configuration
/// directory that `plant` fills, and returns its result.
#[cfg(unix)]
fn list_sources_in(test: &str, plant: fn(&Path)) -> std::process::Output {
    let (root, etc) = scratch_with(test, "apt");
    plant(&etc);
    let ran = run_script(super::LIST_SOURCES, super::SET_ETC, &etc, &[], &root);
    fs::remove_dir_all(&root).unwrap();
    ran
}

#[cfg(unix)]
#[test]
fn list_sources_without_a_parts_directory_lists_nothing_there() {
    let ran = list_sources_in("sources-no-parts", |_| {});

    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(String::from_utf8(ran.stdout).unwrap(), "");
}

#[cfg(unix)]
#[test]
fn list_sources_lists_the_list_file_and_every_part_hidden_or_not() {
    let ran = list_sources_in("sources-parts", |etc| {
        fs::write(etc.join("sources.list"), b"deb x").unwrap();
        fs::create_dir(etc.join("sources.list.d")).unwrap();
        fs::write(etc.join("sources.list.d").join(".hidden.list"), b"deb x").unwrap();
    });

    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(
        String::from_utf8(ran.stdout).unwrap(),
        "sources.list\n.hidden.list\n"
    );
}

#[cfg(unix)]
#[test]
fn list_sources_parts_directory_that_cannot_be_listed_fails() {
    // A link to nowhere: there is something at the path, and `ls` cannot
    // list it, whoever runs the test.
    let ran = list_sources_in("sources-dangling", |etc| {
        std::os::unix::fs::symlink(etc.join("missing"), etc.join("sources.list.d")).unwrap();
    });

    assert!(!ran.status.success(), "{ran:?}");
}

#[cfg(unix)]
#[test]
fn list_sources_parts_path_that_is_a_file_fails() {
    let ran = list_sources_in("sources-file", |etc| {
        fs::write(etc.join("sources.list.d"), b"deb x").unwrap();
    });

    assert!(!ran.status.success(), "{ran:?}");
}

#[test]
fn list_sources_names_its_directory_once() {
    assert_eq!(super::SET_ETC, "etc=/etc/apt\n");
    assert!(super::LIST_SOURCES.starts_with(super::SET_ETC));
    assert_eq!(super::LIST_SOURCES.matches("/etc/apt").count(), 1);
}

#[test]
fn check_sources_accepts_only_the_cell_source() {
    assert_eq!(check_sources("cell.sources\n", &[CELL_SOURCE]), Ok(()));
    for listing in [
        "",
        "cell.sources\ndebian.sources\n",
        "sources.list\ncell.sources\n",
        "other.list\n",
    ] {
        assert_eq!(
            check_sources(listing, &[CELL_SOURCE]),
            Err(Failure::OtherSources(
                listing.lines().map(str::to_owned).collect()
            )),
            "{listing:?}"
        );
    }
}

#[test]
fn check_sources_with_none_expected_refuses_any_source() {
    assert_eq!(check_sources("", &[]), Ok(()));
    for listing in ["cell.sources\n", "sources.list\n", ".hidden.list\n"] {
        assert_eq!(
            check_sources(listing, &[]),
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
    assert_eq!(check_apt_config("apt-config dump", DUMP), Ok(()));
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
        // A root, or a directory setting one tool reads in place of the
        // base ones.
        "RootDir \"/tmp/root/\";",
        "rootdir \"/\";",
        "Binary::apt-get::RootDir \"/tmp/root/\";",
        "Binary::apt-get::Dir::State::lists \"/tmp/lists/\";",
        "Binary::apt::Dir \"/tmp/\";",
        "binary::apt-get::dir::etc::sourceparts \"sources.list.d\";",
        "Binary::apt-helper::Dir::Cache::archives \"archives/\";",
    ] {
        assert_eq!(
            check_apt_config("apt-config dump", &format!("{DUMP}{line}\n")),
            Err(Failure::AptConfig(key_of(line))),
            "{line}"
        );
    }
}

/// The key of an `apt-config dump` line, which a refusal names.
pub(in crate::cell) fn key_of(line: &str) -> String {
    line.split_once(" \"").unwrap().0.to_owned()
}

#[test]
fn check_apt_config_refusal_names_the_key_never_its_value() {
    // A proxy URL may carry a user and a password: the refusal is shown
    // in the command's output, so it names the setting, not what it holds.
    let line = "Acquire::http::Proxy \"http://cell-user:planted-password@proxy.invalid:3128\";";

    let shown = check_apt_config("apt-config dump", &format!("{DUMP}{line}\n"))
        .unwrap_err()
        .to_string();

    assert!(!shown.contains("planted-password"), "{shown}");
    assert!(!shown.contains("proxy.invalid"), "{shown}");
    assert!(shown.contains("Acquire::http::Proxy"), "{shown}");
}

#[test]
fn check_apt_config_refuses_named_children_of_hook_lists() {
    // apt runs the values of a hook list's named children as well as of
    // its anonymous entries, so a named child is a hook too.
    for line in [
        "APT::Update::Pre-Invoke::x \"/tmp/hook\";",
        "APT::Update::Post-Invoke::cleanup \"/tmp/hook\";",
        "APT::Update::Post-Invoke-Success::x \"/tmp/hook\";",
        "DPkg::Pre-Invoke::x \"/tmp/hook\";",
        "DPkg::Post-Invoke::x \"/tmp/hook\";",
        "DPkg::Pre-Install-Pkgs::x \"/tmp/hook\";",
        "dpkg::POST-INVOKE::X \"/tmp/hook\";",
        "Binary::apt::DPkg::Post-Invoke::x \"/tmp/hook\";",
        // The image's own command under a named child is not the image's
        // hook: only the exact entries are.
        "DPkg::Post-Invoke::x \"rm -f /var/cache/apt/archives/*.deb \
         /var/cache/apt/archives/partial/*.deb /var/cache/apt/*.bin || true\";",
    ] {
        assert_eq!(
            check_apt_config("apt-config dump", &format!("{DUMP}{line}\n")),
            Err(Failure::AptConfig(key_of(line))),
            "{line}"
        );
    }
}

#[test]
fn check_apt_config_refuses_a_dump_without_a_directory_setting() {
    assert_eq!(
        check_apt_config("apt-config dump", ""),
        Err(Failure::AptUnset("Dir"))
    );
    let without_lists = DUMP.replace("Dir::State::lists \"lists/\";\n", "");
    assert_eq!(
        check_apt_config("apt-config dump", &without_lists),
        Err(Failure::AptUnset("Dir::State::lists"))
    );
}

#[test]
fn check_apt_config_requires_both_package_caches_disabled() {
    for key in ["Dir::Cache::pkgcache", "Dir::Cache::srcpkgcache"] {
        let disabled = format!("{key} \"\";\n");
        let missing = DUMP.replace(&disabled, "");
        assert_eq!(
            check_apt_config("apt-config dump", &missing),
            Err(Failure::AptUnset(key))
        );
        let upper = key.to_ascii_uppercase();
        let enabled = DUMP.replace(&disabled, &format!("{upper} \"cache.bin\";\n"));
        assert_eq!(
            check_apt_config("apt-config dump", &enabled),
            Err(Failure::AptConfig(upper))
        );
    }
    assert_eq!(check_apt_config("apt-config dump", DUMP), Ok(()));
}

#[test]
fn check_apt_config_unset_directory_is_reported_as_unset() {
    assert_eq!(
        check_apt_config("apt-config dump", "")
            .unwrap_err()
            .to_string(),
        "the image's apt configuration does not set Dir, which the cell requires at its default"
    );
}

#[test]
fn check_apt_config_reads_keys_without_regard_to_case() {
    let dump = DUMP
        .replace("Dir::State::lists ", "dir::state::LISTS ")
        .replace("DPkg::Post-Invoke:: ", "dpkg::post-invoke:: ");

    assert_eq!(check_apt_config("apt-config dump", &dump), Ok(()));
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

    assert_eq!(check_apt_config("apt-config dump", &dump), Ok(()));
}

#[test]
fn check_apt_config_unreadable_line_reports_unexpected_output() {
    assert_eq!(
        check_apt_config("apt-config dump", "Dir \"/\";\nnot a setting\n"),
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
        Err(Failure::AptConfig("Acquire::https::Verify-Peer".to_owned()))
    );
    stopped_after(&run, "apt-config dump");
}

#[test]
fn prepare_unreadable_apt_config_names_the_dump_step() {
    let dump = format!("{DUMP}not a setting\n");
    let (run, prepared) = prepare_with(
        "unreadable-config",
        trust_with("apt-config dump", ok(dump.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::UnexpectedOutput {
            step: "apt-config dump",
            line: DUMP.lines().count() + 1,
        })
    );
    stopped_after(&run, "apt-config dump");
}

#[test]
fn prepare_fetches_the_pinned_ca_package_without_trusting_the_transport() {
    let (run, prepared) = prepare_with(
        "fetch-args",
        trust_results(&fixture_definition(), Arch::Amd64),
    );

    assert_eq!(prepared, Ok(()));
    let fetch = run.step("fetch ca package");
    assert_eq!(
        fetch.args[fetch.args.len() - 4..],
        os(&[
            "snapshot.debian.org",
            "https://snapshot.debian.org/archive/debian/20261120T023438Z/pool/main/c/\
             ca-certificates/ca-certificates_20250419_all.deb",
            "ef590f89563aa4b46c8260d49d1cea0fc1b181d19e8df3782694706adf05c184",
            "161704",
        ])
    );
    assert_eq!(
        run.step("stage ca package").args,
        os(&[
            "exec",
            BUILDER,
            "sh",
            "-c",
            super::STAGE,
            "sh",
            "/var/cache/ironafs-cell-ca",
            "/run/ironafs-cell-ca",
        ])
    );
    assert_eq!(
        run.step("measure ca package").args,
        os(&[
            "exec",
            BUILDER,
            "sh",
            "-c",
            &format!("{}{}", super::LIST_STAGED, super::MEASURE),
            "sh",
            "/run/ironafs-cell-ca",
        ])
    );
}

#[test]
fn prepare_staged_ca_download_holding_another_file_is_refused() {
    let definition = fixture_definition();
    let measured = format!(
        "{} {}  /run/ironafs-cell-ca/ca.deb\n1 {}  /run/ironafs-cell-ca/.planted\n",
        definition.ca.size, definition.ca.sha256, definition.ca.sha256
    );
    let (run, prepared) = prepare_with(
        "ca-extra",
        trust_with("measure ca package", ok(measured.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::Ca(CaError::Staged {
            files: vec!["ca.deb".to_owned(), ".planted".to_owned()]
        }))
    );
    stopped_after(&run, "measure ca package");
}

#[test]
fn list_staged_names_every_entry_hidden_or_not() {
    let list = super::LIST_STAGED;

    assert!(
        list.contains("for path in \"$dir\"/* \"$dir\"/.[!.]* \"$dir\"/..?*; do\n"),
        "{list}"
    );
    assert!(list.contains("set -- \"$@\" \"$path\"\n"), "{list}");
}

#[cfg(unix)]
fn root_mount_only(script: &str) -> String {
    script.replace(
        "/proc/self/mountinfo\n",
        "<<'MOUNTS'\n1 0 0:1 / / rw - tmpfs tmpfs rw\nMOUNTS\n",
    )
}

/// Outside Linux use a synthetic root mount and the host's recursive rm.
/// The script text tests check the GNU option on every host.
#[cfg(unix)]
fn host_script(script: &str) -> String {
    if cfg!(target_os = "linux") {
        script.to_owned()
    } else {
        root_mount_only(script).replace(" --one-file-system", "")
    }
}

/// Run the fetch with its cache under scratch. Leave removal, creation and
/// directory changes intact. Record where ownership and download would start.
#[cfg(unix)]
#[track_caller]
fn check_fetch_paths(step: &'static str, script: &str, leaf: &str, args: &[&str]) {
    let (root, real) = scratch_with(leaf, "real");
    let real = real.canonicalize().unwrap();
    let cache = real.join("cache");
    let downloads = cache.join(leaf);
    let alias = real.with_file_name("alias");
    let sentinel = downloads.join("sentinel");
    fs::create_dir_all(&downloads).unwrap();
    fs::write(&sentinel, b"old").unwrap();
    let script = format!(
        "cache=/var/cache
chown() {{ echo chown \"$@\"; }}
prlimit() {{ echo fetch; }}
{}",
        host_script(script)
            .replace("'/var/cache/", "\"$cache\"/'")
            .replace("/var/cache/", "\"$cache\"/")
    );
    assert!(!script.contains("/var/cache/"));
    let fetch = |dir: &Path| {
        let output = run_script(&script, "cache=/var/cache\n", dir, args, &root);
        Ran {
            success: output.status.success(),
            code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    };
    let refused = |ran: Ran, link: &Path| {
        assert!(
            ran.stdout.is_empty(),
            "{step} reached {:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert_eq!(
            check_apt(step, &ran),
            Err(Failure::Step {
                name: step,
                code: Some(1),
                detail: link.display().to_string(),
            })
        );
    };

    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let ran = fetch(&alias.join("cache"));
    assert!(sentinel.exists(), "{step} removed the sentinel");
    assert_eq!(fs::read(&sentinel).unwrap(), b"old");
    assert_eq!(fs::read_link(&alias).unwrap(), real);
    refused(ran, &alias);

    let target = real.join("target");
    fs::rename(&downloads, &target).unwrap();
    std::os::unix::fs::symlink(&target, &downloads).unwrap();
    refused(fetch(&cache), &downloads);
    assert_eq!(fs::read_link(&downloads).unwrap(), target);
    assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"old");
    let saved = real.join("saved");
    fs::rename(&target, &saved).unwrap();
    refused(fetch(&cache), &downloads);
    assert_eq!(fs::read_link(&downloads).unwrap(), target);
    assert!(!target.exists());
    fs::remove_file(&downloads).unwrap();

    fs::rename(&saved, &downloads).unwrap();
    let clean = fetch(&cache);
    assert_eq!(check_apt(step, &clean), Ok(()));
    assert_eq!(
        String::from_utf8(clean.stdout).unwrap(),
        format!("chown -- _apt {}\nfetch\n", downloads.display())
    );
    assert!(downloads.is_dir());
    assert!(!sentinel.exists());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn fetch_refuses_linked_ancestor_without_touching_target() {
    check_fetch_paths(
        "fetch ca package",
        super::ca::FETCH,
        "ironafs-cell-ca",
        &["host.invalid", "url", "digest", "10"],
    );
}

#[cfg(unix)]
#[test]
fn download_refuses_linked_ancestor_without_touching_target() {
    check_fetch_paths(
        "apt-get download",
        crate::cell::install::DOWNLOAD,
        "cell",
        &["10", "package=1"],
    );
}

#[cfg(unix)]
#[test]
fn fresh_download_dir_keeps_one_literal_operand_per_command() {
    macro_rules! downloads {
        () => {
            "/cache with space/[abc]*"
        };
    }
    let script = concat!(
        "set -eu\n",
        "rm() { printf 'rm <%s>\\n' \"$@\"; }\n",
        "mkdir() { printf 'mkdir <%s>\\n' \"$@\"; }\n",
        "chown() { printf 'chown <%s>\\n' \"$@\"; }\n",
        // Bound even a relative walk so we can observe each command.
        "dirname() { echo /; }\n",
        super::fresh_download_dir!(downloads)
    );
    let script = root_mount_only(script);
    let output = crate::Command::new("sh")
        .args(["-c", &script])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let dir = downloads!();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "rm <-rf>\nrm <--one-file-system>\nrm <-->\nrm <{dir}>\n\
             mkdir <-->\nmkdir <{dir}>\nchown <-->\nchown <_apt>\nchown <{dir}>\n"
        )
    );
}

#[cfg(unix)]
#[test]
fn fresh_download_dir_refuses_nested_mounts_before_removal_or_fetch() {
    let (root, cache) = scratch_with("download-mount", "cache");
    let mounts = cache.join("mountinfo");
    for (script, leaf) in [
        (super::ca::FETCH, "ironafs-cell-ca"),
        (crate::cell::install::DOWNLOAD, "cell"),
    ] {
        // The host's /var may itself be a symlink.
        let dir = format!("/cache/{leaf}");
        fs::write(
            &mounts,
            format!("2 1 0:1 /bind {dir}/nested rw - tmpfs tmpfs rw\n"),
        )
        .unwrap();
        let script = format!(
            "mounts=/mounts\nrm() {{ echo removal; exit 91; }}\nprlimit() {{ exit 92; }}\n{}",
            script
                .replace("/var/cache/", "/cache/")
                .replace("/proc/self/mountinfo", "\"$mounts\"")
        );
        let output = run_script(
            &script,
            "mounts=/mounts\n",
            &mounts,
            &["host.invalid", "url", "digest", "10"],
            &root,
        );
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(output.stderr, format!("{dir}\n").as_bytes());
        assert_eq!(output.stdout, b"");
    }
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn guard_dirs_refuses_invalid_paths_without_walking_them() {
    // Fail promptly if the walker reaches a fixed point other than root.
    let script = host_script(concat!(
        "set -eu\n",
        "dirname() { case $2 in ''|.|//) exit 91;; *) command dirname \"$@\";; esac; }\n",
        super::guard_dirs!("\"$1\"", "printf '%s\\n' \"$dir\"; exit 0")
    ));
    for path in [
        "",
        "relative",
        "//",
        "/run/stage/",
        "/run//stage",
        "/run/./stage",
        "/run/../stage",
    ] {
        let output = crate::Command::new("sh")
            .args(["-c", &script, "sh", path])
            .output()
            .unwrap();
        assert!(output.status.success(), "{path:?}: {output:?}");
        assert_eq!(output.stdout, format!("{path}\n").as_bytes(), "{path:?}");
    }
}

#[cfg(unix)]
#[test]
fn stage_refuses_trailing_slash_at_a_linked_leaf() {
    let (root, from) = scratch_with("stage-slash", "downloads");
    let from = from.canonicalize().unwrap();
    let alias = from.with_file_name("alias");
    let to = from.with_file_name("stage");
    std::os::unix::fs::symlink(&from, &alias).unwrap();
    fs::create_dir(&to).unwrap();
    fs::write(to.join("sentinel"), b"old").unwrap();
    let linked = alias.join("");
    assert_eq!(
        stage_in(&linked, &to),
        Err(Failure::NotRegular(vec![linked.display().to_string()]))
    );
    assert_eq!(fs::read(to.join("sentinel")).unwrap(), b"old");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_a_non_directory_destination_without_unlinking_it() {
    let (root, from) = scratch_with("stage-file", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    fs::write(&to, b"old").unwrap();
    fs::hard_link(&to, from.with_file_name("alias")).unwrap();
    assert_eq!(
        stage_in(&from, &to),
        Err(Failure::NotRegular(vec![to.display().to_string()]))
    );
    assert_eq!(fs::read(&to).unwrap(), b"old");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_mounts_at_or_below_either_directory_before_removal() {
    let (root, from) = scratch_with("stage-mounts", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    let mounts = root.join("mountinfo");
    fs::create_dir(&to).unwrap();
    fs::write(to.join("sentinel"), b"old").unwrap();
    fs::write(from.join("package"), b"new").unwrap();
    let script = host_script(&super::STAGE.replace("/proc/self/mountinfo", "\"$mounts\""));
    let stage = |mount: &Path| {
        let point = mount.to_str().unwrap().replace(' ', "\\040");
        fs::write(
            &mounts,
            format!("2 1 0:1 /bind {point} rw - tmpfs tmpfs rw\n"),
        )
        .unwrap();
        let output = run_script(
            &format!("mounts=/mounts\n{script}"),
            "mounts=/mounts\n",
            &mounts,
            &[from.to_str().unwrap(), to.to_str().unwrap()],
            &root,
        );
        assert!(output.status.success(), "{output:?}");
        output.stdout
    };
    for dir in [&to, &from] {
        for mount in [dir.clone(), dir.join("nested")] {
            assert_eq!(stage(&mount), format!("{}\n", dir.display()).as_bytes());
            assert_eq!(fs::read(to.join("sentinel")).unwrap(), b"old");
        }
    }
    assert_eq!(stage(&to.with_file_name("stage-other")), b"");
    assert_eq!(fs::read(to.join("package")).unwrap(), b"new");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stage_script_refuses_a_linked_or_missing_directory() {
    let stage = super::STAGE;

    // Every directory on the way to the download and to the copy is
    // checked for a link before anything is removed or created.
    assert!(
        stage.contains("for dir in \"$from\" \"$to\"; do\n"),
        "{stage}"
    );
    assert!(
        stage.contains(
            "if [ ! -d \"$from\" ]; then\n    printf '%s\\n' \"$from\"\n    exit 0\nfi\n"
        ),
        "{stage}"
    );
    assert!(
        stage
            .split_once("rm -rf --one-file-system -- \"$to\"")
            .is_some_and(|(before, _)| before.contains("if [ -L \"$dir\" ]; then refuse_dir; fi")),
        "{stage}"
    );
}

/// Run the actual staging script and pass its output through the same
/// refusal check as the builder. Both paths are absolute scratch paths.
#[cfg(unix)]
#[track_caller]
fn stage_in(from: &Path, to: &Path) -> Result<(), Failure> {
    let mut run = FakeRun::strict();
    run.respond("stage packages", |step| {
        let output = crate::Command::new("sh")
            .arg(&step.args[3])
            .arg(host_script(step.args[4].to_str().unwrap()))
            .args(&step.args[5..])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        ok(&output.stdout)
    });
    super::stage(
        &mut run,
        "stage packages",
        BUILDER,
        from.to_str().unwrap(),
        to.to_str().unwrap(),
    )
}

#[cfg(unix)]
#[test]
fn stage_refuses_linked_ancestors_without_touching_the_target() {
    let (root, real) = scratch_with("stage-ancestors", "real");
    let real = real.canonicalize().unwrap();
    let alias = real.with_file_name("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let from = real.join("downloads");
    let to = real.join("stage");
    fs::create_dir(&from).unwrap();
    fs::create_dir(&to).unwrap();
    fs::write(from.join("package"), b"new").unwrap();
    fs::write(to.join("sentinel"), b"old").unwrap();

    for (source, destination) in [
        (alias.join("downloads"), to.clone()),
        (from.clone(), alias.join("stage")),
    ] {
        let result = stage_in(&source, &destination);
        assert!(to.join("sentinel").exists(), "staging removed the sentinel");
        assert_eq!(fs::read(to.join("sentinel")).unwrap(), b"old");
        assert_eq!(fs::read_dir(&to).unwrap().count(), 1);
        assert_eq!(fs::read_link(&alias).unwrap(), real);
        assert_eq!(
            result,
            Err(Failure::NotRegular(vec![alias.display().to_string()]))
        );
    }

    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(to.join("package")).unwrap(), b"new");
    assert!(!to.join("sentinel").exists());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_linked_destination_without_touching_target() {
    let (root, from) = scratch_with("stage-destination", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    let target = from.with_file_name("target");
    fs::write(from.join("package"), b"new").unwrap();
    std::os::unix::fs::symlink(&target, &to).unwrap();

    for live in [false, true] {
        if live {
            fs::create_dir(&target).unwrap();
            fs::write(target.join("sentinel"), b"old").unwrap();
        }
        let result = stage_in(&from, &to);
        assert!(to.is_symlink(), "staging unlinked the destination");
        assert_eq!(fs::read_link(&to).unwrap(), target);
        assert_eq!(target.exists(), live);
        if live {
            assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"old");
            assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
        }
        assert_eq!(
            result,
            Err(Failure::NotRegular(vec![to.display().to_string()]))
        );
    }
    fs::remove_file(&to).unwrap();
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(to.join("package")).unwrap(), b"new");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_multiply_linked_inputs_before_copy() {
    let (root, from) = scratch_with("stage-hard-link", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    fs::create_dir(&to).unwrap();
    fs::write(from.join("package"), b"new").unwrap();
    let download = from.join(".hidden");
    fs::write(&download, b"old").unwrap();
    // Clearing the old stage first would drop the second link.
    let alias = to.join("alias");
    fs::hard_link(&download, &alias).unwrap();

    let result = stage_in(&from, &to);
    assert!(alias.exists(), "staging removed the other hard link");
    assert_eq!(fs::read(&alias).unwrap(), b"old");
    assert_eq!(fs::read_dir(&to).unwrap().count(), 1);
    assert_eq!(
        result,
        Err(Failure::NotRegular(vec![download.display().to_string()]))
    );
    fs::remove_file(&alias).unwrap();
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(to.join(".hidden")).unwrap(), b"old");
    assert_eq!(fs::read(to.join("package")).unwrap(), b"new");
    fs::remove_dir_all(root).unwrap();
}

/// Substitute one scratch entry after the input check, when staging
/// creates the private directory. Catch a blocking copy before it opens
/// the FIFO, which deliberately has no writer.
#[cfg(unix)]
#[track_caller]
fn check_stage_substitution(test: &str, substitute: impl FnOnce(&Path, &Path)) {
    let (root, from) = scratch_with(test, "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    let package = from.join("package");
    let replacement = from.with_file_name("replacement");
    fs::write(&package, b"clean").unwrap();
    substitute(&replacement, &root);
    let script = format!(
        "replacement=/replacement\n\
        mkdir() {{ command mkdir \"$@\"; mv -- \"$replacement\" \"$from/package\"; }}\n\
        cp() {{ if [ -p \"$from/package\" ]; then echo 'blocking copy'; exit 91; fi; command cp \"$@\"; }}\n{}",
        host_script(super::STAGE)
    );
    let output = run_script(
        &script,
        "replacement=/replacement\n",
        &replacement,
        &[from.to_str().unwrap(), to.to_str().unwrap()],
        &root,
    );
    assert!(!replacement.exists());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", package.display())
    );
    assert_eq!(fs::read_dir(&to).unwrap().count(), 0);

    fs::remove_file(&package).unwrap();
    fs::write(&package, b"clean").unwrap();
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(to.join("package")).unwrap(), b"clean");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_fifo_substituted_after_input_check_without_blocking() {
    check_stage_substitution("stage-fifo-swap", |replacement, _| {
        assert!(
            crate::Command::new("mkfifo")
                .arg(replacement)
                .status()
                .unwrap()
                .success()
        );
    });
}

#[cfg(unix)]
#[test]
fn stage_refuses_hard_link_substituted_after_input_check() {
    check_stage_substitution("stage-link-swap", |replacement, root| {
        let other = root.join("other");
        fs::write(&other, b"other").unwrap();
        fs::hard_link(&other, replacement).unwrap();
    });
}

#[cfg(unix)]
#[test]
fn stage_refuses_a_multiply_linked_private_copy() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let (root, from) = scratch_with("stage-copy-link", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    let staged = to.join("package");
    let package = from.join("package");
    fs::write(&package, b"new").unwrap();
    fs::set_permissions(&package, fs::Permissions::from_mode(0o644)).unwrap();
    // A second name outside the private directory must give other users
    // no access to the copy, even before the final check refuses it.
    let check = "check_entries \"$to\"";
    let script = format!(
        "alias=/alias\numask 022\n{}",
        host_script(super::STAGE)
            .replace(check, &format!("ln \"$to/package\" \"$alias\"\n{check}"))
    );
    let output = run_script(
        &script,
        "alias=/alias\n",
        &from.with_file_name("alias"),
        &[from.to_str().unwrap(), to.to_str().unwrap()],
        &root,
    );
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty(), "accepted a hard-linked copy");
    assert_eq!(output.stdout, format!("{}\n", staged.display()).as_bytes());
    let metadata = fs::metadata(&staged).unwrap();
    assert_eq!(metadata.nlink(), 2);
    assert_eq!(metadata.mode() & 0o077, 0);
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(staged).unwrap(), b"new");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_refuses_hidden_links_and_fifos_before_copy() {
    let (root, from) = scratch_with("stage-entries", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    fs::create_dir(&to).unwrap();
    fs::write(from.join("package"), b"clean").unwrap();
    let entry = from.join(".hidden");
    for fifo in [false, true] {
        if fifo {
            assert!(
                crate::Command::new("mkfifo")
                    .arg(&entry)
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            std::os::unix::fs::symlink("package", &entry).unwrap();
        }
        let result = stage_in(&from, &to);
        assert_eq!(
            fs::read_dir(&to).unwrap().count(),
            0,
            "copied before refusal"
        );
        assert_eq!(
            result,
            Err(Failure::NotRegular(vec![entry.display().to_string()]))
        );
        fs::remove_file(&entry).unwrap();
    }
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(to.join("package")).unwrap(), b"clean");
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn stage_copy_survives_writes_through_a_later_download_hard_link() {
    let (root, from) = scratch_with("stage-copy", "downloads");
    let from = from.canonicalize().unwrap();
    let to = from.with_file_name("stage");
    let download = from.join("ca.deb");
    let staged = to.join("ca.deb");
    fs::write(&download, b"good").unwrap();
    assert_eq!(stage_in(&from, &to), Ok(()));
    assert_eq!(fs::read(&staged).unwrap(), b"good");

    let alias = from.join("alias");
    fs::hard_link(&download, &alias).unwrap();
    fs::write(alias, b"evil").unwrap();
    assert_eq!(fs::read(download).unwrap(), b"evil");
    assert_eq!(fs::read(staged).unwrap(), b"good");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn prepare_ca_download_holding_a_link_or_special_file_is_refused_before_measuring() {
    let (run, prepared) = prepare_with(
        "ca-link",
        trust_with(
            "stage ca package",
            ok(b"/var/cache/ironafs-cell-ca/ca.deb\n"),
        ),
    );

    assert_eq!(
        prepared,
        Err(Failure::NotRegular(vec![
            "/var/cache/ironafs-cell-ca/ca.deb".to_owned()
        ]))
    );
    stopped_after(&run, "stage ca package");
}

#[test]
fn stage_script_copies_into_a_fresh_private_directory_and_checks_the_copies() {
    let stage = super::STAGE;

    assert!(
        stage.contains("rm -rf --one-file-system -- \"$to\"\nmkdir -m 0700 -- \"$to\"\n"),
        "{stage}"
    );
    assert!(
        stage.contains("O_RDONLY | O_NOFOLLOW | O_NONBLOCK"),
        "{stage}"
    );
    assert!(
        stage.contains("find \"$path\" -prune -type f -links 1 -print"),
        "{stage}"
    );
    // The copies are checked in the private directory, where nothing but
    // root can change them.
    assert!(stage.ends_with("check_entries \"$to\"\n"), "{stage}");
}

#[test]
fn prepare_ca_fetch_warning_is_refused() {
    let mut warned = ok(b"");
    warned.stderr = b"W: Download is performed unsandboxed as root\n".to_vec();
    let (run, prepared) = prepare_with("fetch-warning", trust_with("fetch ca package", warned));

    assert_eq!(
        prepared,
        Err(Failure::AptReported {
            step: "fetch ca package",
            line: "W: Download is performed unsandboxed as root".to_owned()
        })
    );
    stopped_after(&run, "fetch ca package");
}

#[test]
fn prepare_ca_package_other_than_pinned_is_refused_before_extraction() {
    let definition = fixture_definition();
    let other = Digest([7; 32]);
    for (size, sha256) in [
        (definition.ca.size + 1, definition.ca.sha256),
        (definition.ca.size, other),
    ] {
        let measured = format!("{size} {sha256}  /run/ironafs-cell-ca/ca.deb\n");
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
    let definition = fixture_definition();
    let listing = member_lines(&definition.ca.members[1..])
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
    let definition = fixture_definition();
    let (run, _) = prepare_with(
        "bundle-args",
        trust_results(&fixture_definition(), Arch::Amd64),
    );

    let build = run.step("build ca bundle");
    let members: Vec<OsString> = definition.ca.members.iter().map(OsString::from).collect();
    assert_eq!(build.args[build.args.len() - members.len()..], members);
}

#[test]
fn prepare_bundle_with_other_digest_is_refused_before_the_update() {
    let definition = fixture_definition();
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
    let (run, _) = prepare_with(
        "update-args",
        trust_results(&fixture_definition(), Arch::Amd64),
    );

    let update = run.step("apt-get update");
    assert_eq!(
        update.args,
        os(&[
            "exec",
            BUILDER,
            "prlimit",
            "--fsize=268435456",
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
        Err(Failure::AptReported { step: "apt-get update", line })
            if line.starts_with("W: Failed to fetch") && line.contains("certificate verify failed")
    ));
}

#[test]
fn check_apt_zero_exit_warning_names_its_step_not_a_signature_failure() {
    let shown = check_apt(
        "fetch ca package",
        &ok(b"W: Download is performed unsandboxed as root\n"),
    )
    .unwrap_err()
    .to_string();

    assert!(shown.contains("fetch ca package"), "{shown}");
    assert!(!shown.contains("signature"), "{shown}");
    assert!(
        shown.contains("W: Download is performed unsandboxed as root"),
        "{shown}"
    );
}

#[test]
fn check_apt_refuses_errors_and_notices_under_the_step_name() {
    assert_eq!(
        check_apt(
            "fetch ca package",
            &ok(b"N: Repository changed its Label\n")
        ),
        Err(Failure::AptReported {
            step: "fetch ca package",
            line: "N: Repository changed its Label".to_owned()
        })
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
    let (run, prepared) = prepare_with("no-signer", trust_with("verify release", ok(RELEASE_TEXT)));

    assert_eq!(prepared, Err(Failure::Index(IndexError::NoSigner)));
    stopped_after(&run, "verify release");
}

#[test]
fn prepare_release_with_a_diagnostic_beside_its_signers_is_refused() {
    let ran = Ran {
        stderr: [SIGNERS, b"warning: weak hash\n"].concat(),
        ..ok(RELEASE_TEXT)
    };
    let (run, prepared) = prepare_with("signer-noise", trust_with("verify release", ran));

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
fn prepare_reads_the_release_sqv_verified_and_the_index_once() {
    let (run, prepared) = prepare_with(
        "read-once",
        trust_results(&fixture_definition(), Arch::Amd64),
    );

    assert_eq!(prepared, Ok(()));
    let verify = run.step("verify release");
    assert_eq!(
        verify.args,
        os(&[
            "exec",
            BUILDER,
            "sh",
            "-c",
            super::VERIFY,
            "sh",
            "/usr/share/keyrings/debian-archive-keyring.gpg",
            "/var/lib/apt/lists/snapshot.debian.org_archive_debian_20261120T023438Z_dists_trixie_InRelease",
            "4194304",
        ])
    );
    assert_eq!(verify.limit, super::RELEASE_LIMIT);
    // What is measured is the output of the verifying step and of the one
    // read of the index, byte for byte.
    assert_eq!(
        run.step("measure release").stdin.as_deref(),
        Some(RELEASE_TEXT)
    );
    let read = run.step("read index");
    assert_eq!(
        read.args.last().unwrap(),
        "/var/lib/apt/lists/snapshot.debian.org_archive_debian_20261120T023438Z_dists_trixie_main_binary-amd64_Packages"
    );
    assert_eq!(read.limit, AMD64_PACKAGES.len());
    assert_eq!(
        run.step("measure index").stdin.as_deref(),
        Some(AMD64_PACKAGES.as_bytes())
    );
}

#[test]
fn verify_script_writes_the_release_into_a_fresh_private_directory() {
    let verify = super::VERIFY;

    assert!(verify.contains("dir=$(mktemp -d)\n"), "{verify}");
    assert!(
        verify.contains(
            "prlimit --fsize=\"$3\" sqv --keyring \"$1\" --message --output \"$dir/Release\" \"$2\" >&2\n"
        ),
        "{verify}"
    );
    assert!(verify.contains("cat -- \"$dir/Release\"\n"), "{verify}");
}

#[test]
fn prepare_release_other_than_pinned_is_refused_before_it_is_read() {
    // As validly signed, for the same suite, listing the same indexes, and
    // so the same pinned CA package: only the pin tells it apart.
    let (run, prepared) = prepare_with(
        "other-release",
        trust_with("verify release", verified(OTHER_RELEASE)),
    );

    assert_eq!(
        prepared,
        Err(Failure::Index(IndexError::ReleaseNotPinned {
            expected: Digest::parse_hex(RELEASE_SHA256).unwrap(),
            found: Digest::parse_hex(OTHER_RELEASE_SHA256).unwrap(),
        }))
    );
    stopped_after(&run, "measure release");
}

#[test]
fn prepare_release_changed_by_a_byte_is_refused() {
    let mut release = RELEASE_TEXT.to_vec();
    *release.last_mut().unwrap() ^= 1;
    let (run, prepared) = prepare_with(
        "release-byte",
        trust_with("verify release", verified(&release)),
    );

    assert_eq!(
        prepared,
        Err(Failure::Index(IndexError::ReleaseNotPinned {
            expected: Digest::parse_hex(RELEASE_SHA256).unwrap(),
            found: Digest::parse_hex(UNKNOWN).unwrap(),
        }))
    );
    stopped_after(&run, "measure release");
}

/// [`trust_with`] `release` verified and measured as the pinned release,
/// for a test of what a pinned release may hold.
fn pinned_release(release: &str) -> Vec<(&'static str, Ran)> {
    let mut results = trust_with("verify release", verified(release.as_bytes()));
    results.push((
        "measure release",
        ok(format!("{RELEASE_SHA256}  -\n").as_bytes()),
    ));
    results
}

#[test]
fn prepare_release_without_an_index_entry_is_refused() {
    let (run, prepared) = prepare_with(
        "no-entry",
        pinned_release("Suite: stable\nCodename: trixie\nSHA256:\n"),
    );

    assert_eq!(
        prepared,
        Err(Failure::Index(IndexError::ReleaseEntry {
            path: "main/binary-amd64/Packages".to_owned(),
            count: 0
        }))
    );
    stopped_after(&run, "measure release");
}

#[test]
fn prepare_signed_index_size_over_the_hard_limit_is_refused_before_reading() {
    let size = super::INDEX_LIMIT as u64 + 1;
    let release = format!(
        "Suite: stable\nCodename: trixie\nSHA256:\n {SYNTHETIC} {size} main/binary-amd64/Packages\n"
    );
    let (run, prepared) = prepare_with("index-too-large", pinned_release(&release));

    assert_eq!(
        prepared,
        Err(Failure::Index(IndexError::TooLarge {
            path: "main/binary-amd64/Packages".to_owned(),
            size,
            limit: super::INDEX_LIMIT as u64,
        }))
    );
    stopped_after(&run, "measure release");
}

#[test]
fn prepare_index_other_than_signed_is_refused_before_it_is_parsed() {
    let signed =
        Digest::parse_hex("c3ce56e1140bbce8212f9ccb869b05112cbb3c44d5a972b0d928829659775dc5")
            .unwrap();
    let size = AMD64_PACKAGES.len() as u64;
    let mut changed = AMD64_PACKAGES.as_bytes().to_vec();
    changed[0] ^= 0x20;
    let shorter = AMD64_PACKAGES.get(..AMD64_PACKAGES.len() - 1).unwrap();
    for (index, found) in [
        (
            changed.as_slice(),
            (size, Digest::parse_hex(UNKNOWN).unwrap()),
        ),
        (
            shorter.as_bytes(),
            (size - 1, Digest::parse_hex(UNKNOWN).unwrap()),
        ),
        // Another index the same size, signed for the other architecture.
        (
            ARM64_PACKAGES.as_bytes(),
            (
                size,
                Digest::parse_hex(
                    "0363e830e0123b7d6ccbaaebf770d4a01b0f679b85fd993172decc8321c31a5a",
                )
                .unwrap(),
            ),
        ),
    ] {
        let (run, prepared) = prepare_with("index-differs", trust_with("read index", ok(index)));

        assert_eq!(
            prepared,
            Err(Failure::Index(IndexError::IndexMismatch {
                path: "main/binary-amd64/Packages".to_owned(),
                expected: (size, signed),
                found,
            }))
        );
        stopped_after(&run, "measure index");
    }
}

#[test]
fn prepare_index_longer_than_signed_is_stopped_at_its_size() {
    let longer = format!("{AMD64_PACKAGES}\nPackage: planted\n");
    let (run, prepared) = prepare_with(
        "index-longer",
        trust_with("read index", ok(longer.as_bytes())),
    );

    assert_eq!(
        prepared,
        Err(Failure::OutputLimit {
            step: "read index",
            limit: AMD64_PACKAGES.len(),
        })
    );
    stopped_after(&run, "read index");
}

#[test]
fn ca_bootstrap_pin_must_also_match_signed_index() {
    for (change, definition) in ca_index_definitions() {
        let (run, result) = prepare_scripted("ca-index-mismatch", &definition, |run| {
            script_trust(run, &definition, Arch::Amd64);
        });

        assert_eq!(
            result.map(|_| ()),
            Err(Failure::Ca(CaError::NotInIndex)),
            "CA index {change}"
        );
        stopped_after(&run, "measure index");
    }

    let definition = fixture_definition();
    let (_, result) = prepare_scripted("ca-index-match", &definition, |run| {
        script_trust(run, &definition, Arch::Amd64);
    });

    assert_eq!(result, Ok(amd64_index()));
}

#[test]
fn prepare_index_without_the_pinned_ca_package_is_refused() {
    let definition = fixture_definition();
    let packages = AMD64_PACKAGES.replace(&format!("Size: {}\n", definition.ca.size), "Size: 1\n");
    let (target, dir) = keyed_run_dir("ca-not-indexed");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    script_synthetic_trust(&mut run, &definition, Arch::Amd64, &packages);

    let prepared = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    );

    assert_eq!(prepared, Err(Failure::Ca(CaError::NotInIndex)));
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn parse_sha256sum_reads_the_digest_of_standard_input() {
    assert_eq!(
        super::parse_sha256sum("m", &format!("{RELEASE_SHA256}  -\n")),
        Ok(Digest::parse_hex(RELEASE_SHA256).unwrap())
    );
    for text in [
        "",
        RELEASE_SHA256,
        &format!("{RELEASE_SHA256}  /x\n"),
        &format!("{RELEASE_SHA256}  -\n{RELEASE_SHA256}  -\n"),
        "abc  -\n",
    ] {
        assert_eq!(
            super::parse_sha256sum("m", text),
            Err(Failure::UnexpectedOutput { step: "m", line: 1 }),
            "{text:?}"
        );
    }
}

#[test]
fn list_file_names_the_list_as_apt_does() {
    assert_eq!(
        list_file(&fixture_definition(), "dists/trixie/InRelease"),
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

/// A word of up to `max` letters and digits.
fn word(source: &mut Source, max: usize) -> String {
    source
        .ascii_string(max)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

#[test]
fn check_apt_refuses_a_diagnostic_on_either_stream_whatever_else_is_printed() {
    Property::new("check_apt: a diagnostic on either stream is refused")
        .require_label("on standard error", 64)
        .require_label("on standard output", 64)
        .require_label("among other lines", 64)
        .check(
            |source| {
                let mut lines: Vec<String> = source.vec_of(0..=4, |source| {
                    format!(
                        "Get:{} https://snapshot.invalid {}",
                        source.u8(),
                        word(source, 12)
                    )
                });
                let marker =
                    *source.pick(&["W: ", "E: ", "N: ", "NO_PUBKEY", "BADSIG", "GPG error"]);
                let line = format!("{}{marker}{}", source.pick(&["", "  "]), word(source, 8));
                if !lines.is_empty() {
                    source.mark_label("among other lines");
                }
                let at = source.usize_in(0..=lines.len());
                lines.insert(at, line.clone());
                let on_stderr = source.bool();
                source.mark_label(if on_stderr {
                    "on standard error"
                } else {
                    "on standard output"
                });
                (lines, line, on_stderr)
            },
            |(lines, line, on_stderr)| {
                let text = lines
                    .iter()
                    .fold(String::new(), |text, line| text + line + "\n");
                let ran = if *on_stderr {
                    Ran {
                        stderr: text.into_bytes(),
                        ..ok(b"")
                    }
                } else {
                    ok(text.as_bytes())
                };
                assert_eq!(
                    check_apt("apt-get download", &ran),
                    Err(Failure::AptReported {
                        step: "apt-get download",
                        line: line.clone()
                    })
                );
            },
        );
}

/// `lines` in an order `source` picks.
fn shuffled(source: &mut Source, mut lines: Vec<String>) -> Vec<String> {
    for at in (1..lines.len()).rev() {
        let other = source.usize_in(0..=at);
        lines.swap(at, other);
    }
    lines
}

/// The directory settings apt must keep, with their defaults, as the
/// pinned image's dump holds them.
const DEFAULT_DIRECTORIES: [(&str, &str); 10] = [
    ("Dir", "/"),
    ("Dir::State", "var/lib/apt"),
    ("Dir::State::lists", "lists/"),
    ("Dir::Cache", "var/cache/apt"),
    ("Dir::Cache::archives", "archives/"),
    ("Dir::Cache::pkgcache", ""),
    ("Dir::Cache::srcpkgcache", ""),
    ("Dir::Etc", "etc/apt"),
    ("Dir::Etc::sourcelist", "sources.list"),
    ("Dir::Etc::sourceparts", "sources.list.d"),
];

/// The image's cache cleaning hook command.
const CLEAN: &str = "rm -f /var/cache/apt/archives/*.deb /var/cache/apt/archives/partial/*.deb \
                     /var/cache/apt/*.bin || true";

/// An accepted dump: every directory setting at its default, the image's
/// hooks, verification left on, insecure archives refused, and settings
/// the check does not read, with keys in any case and lines in any order.
fn accepted_dump(source: &mut Source) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for (key, value) in DEFAULT_DIRECTORIES {
        lines.push(format!("{} \"{value}\";", any_case(source, key)));
    }
    for (key, value) in [
        ("APT::Update::Post-Invoke", ""),
        ("APT::Update::Post-Invoke::", CLEAN),
        ("DPkg::Post-Invoke", ""),
        ("DPkg::Post-Invoke::", CLEAN),
        ("DPkg::Pre-Install-Pkgs", ""),
        (
            "DPkg::Pre-Install-Pkgs::",
            "/usr/sbin/dpkg-preconfigure --apt || true",
        ),
    ] {
        if source.bool() {
            source.mark_label("an image hook");
            lines.push(format!("{} \"{value}\";", any_case(source, key)));
        }
    }
    for key in [
        "Acquire::https::Verify-Peer",
        "Acquire::https::snapshot.debian.org::Verify-Host",
    ] {
        if source.bool() {
            source.mark_label("verification set on");
            let flag = *source.pick(&["1", "true", "yes", "on"]);
            let value = any_case(source, flag);
            lines.push(format!("{} \"{value}\";", any_case(source, key)));
        }
    }
    for key in [
        "Acquire::AllowInsecureRepositories",
        "Acquire::AllowWeakRepositories",
        "Acquire::AllowDowngradeToInsecureRepositories",
        "APT::Get::AllowUnauthenticated",
    ] {
        if source.bool() {
            source.mark_label("insecure archives set off");
            let flag = *source.pick(&["0", "false", "no", "off"]);
            let value = any_case(source, flag);
            lines.push(format!("{} \"{value}\";", any_case(source, key)));
        }
    }
    for _ in 0..source.usize_in(0..=4) {
        let key = *source.pick(&[
            "APT::Architecture",
            "Acquire::GzipIndexes",
            "Acquire::Retries",
            "Binary::apt::APT::Color",
            "Binary::apt::DPkg::Lock::Timeout",
        ]);
        source.mark_label("a setting the check does not read");
        lines.push(format!("{key} \"{}\";", word(source, 8)));
    }
    shuffled(source, lines)
}

fn dump_text(lines: &[String]) -> String {
    lines
        .iter()
        .fold(String::new(), |text, line| text + line + "\n")
}

#[test]
fn check_apt_config_accepts_a_dump_that_keeps_every_check() {
    Property::new("check_apt_config: a dump that keeps every check is accepted")
        .require_label("an image hook", 64)
        .require_label("verification set on", 64)
        .require_label("insecure archives set off", 64)
        .require_label("a setting the check does not read", 64)
        .check(accepted_dump, |lines| {
            assert_eq!(
                check_apt_config("apt-config dump", &dump_text(lines)),
                Ok(())
            );
        });
}

/// A dump with one setting that weakens a check, or one line that is not a
/// setting, or a directory setting missing, and the refusal it must get.
fn refused_dump(source: &mut Source) -> (Vec<String>, Failure) {
    let mut lines = accepted_dump(source);
    let value = word(source, 8);
    let line = match source.usize_in(0..=7) {
        0 => {
            source.mark_label("a proxy or TLS material");
            let key = *source.pick(&[
                "Acquire::http::Proxy",
                "Acquire::https::Proxy::snapshot.debian.org",
                "Acquire::https::CaInfo",
                "Acquire::https::CaPath",
                "Acquire::https::CrlFile",
                "Acquire::https::IssuerCert",
                "Acquire::https::SslCert",
                "Acquire::https::SslKey",
                "Acquire::https::SslForceVersion",
            ]);
            format!("{} \"{value}\";", any_case(source, key))
        }
        1 => {
            source.mark_label("verification off");
            let key = *source.pick(&[
                "Acquire::https::Verify-Peer",
                "Acquire::https::snapshot.debian.org::Verify-Host",
            ]);
            let flag = *source.pick(&["0", "false", "no", "off", "", "maybe"]);
            format!("{} \"{flag}\";", any_case(source, key))
        }
        2 => {
            source.mark_label("insecure archives on");
            let key = *source.pick(&[
                "Acquire::AllowInsecureRepositories",
                "Acquire::AllowWeakRepositories",
                "Acquire::AllowDowngradeToInsecureRepositories",
                "APT::Get::AllowUnauthenticated",
            ]);
            let flag = *source.pick(&["1", "true", "yes", "on", "", "maybe"]);
            format!("{} \"{flag}\";", any_case(source, key))
        }
        3 => {
            source.mark_label("a directory moved");
            let (key, default) = *source.pick(&DEFAULT_DIRECTORIES);
            format!("{} \"{default}x{value}\";", any_case(source, key))
        }
        4 => {
            source.mark_label("a root or a tool's directory");
            let key = *source.pick(&[
                "RootDir",
                "Binary::apt-get::RootDir",
                "Binary::apt::Dir",
                "Binary::apt-get::Dir::State::lists",
                "Binary::apt-helper::Dir::Cache::archives",
            ]);
            format!("{} \"/{value}\";", any_case(source, key))
        }
        5 => {
            source.mark_label("a hook the image lacks");
            let key = *source.pick(&[
                "APT::Update::Pre-Invoke::",
                "APT::Update::Post-Invoke::",
                "APT::Update::Post-Invoke-Success::",
                "DPkg::Pre-Invoke::",
                "DPkg::Post-Invoke::",
                "DPkg::Pre-Install-Pkgs::",
                "APT::Update::Pre-Invoke::named",
                "DPkg::Post-Invoke::named",
                "DPkg::Pre-Install-Pkgs::named::",
            ]);
            format!("{} \"/tmp/{value}\";", any_case(source, key))
        }
        6 => {
            source.mark_label("an unreadable line");
            let at = source.usize_in(0..=lines.len());
            let bad = (*source.pick(&[
                "not a setting",
                "Dir \"/\"",
                "Dir /;",
                "Two words \"x\";",
                " \"x\";",
            ]))
            .to_owned();
            lines.insert(at, bad);
            return (
                lines,
                Failure::UnexpectedOutput {
                    step: "apt-config dump",
                    line: at + 1,
                },
            );
        }
        _ => {
            source.mark_label("a directory setting missing");
            let (key, _) = *source.pick(&DEFAULT_DIRECTORIES);
            let prefix = format!("{} \"", key.to_ascii_lowercase());
            lines.retain(|line| !line.to_ascii_lowercase().starts_with(&prefix));
            return (lines, Failure::AptUnset(key));
        }
    };
    let at = source.usize_in(0..=lines.len());
    lines.insert(at, line.clone());
    (lines, Failure::AptConfig(key_of(&line)))
}

#[test]
fn check_apt_config_refuses_a_dump_that_weakens_a_check() {
    Property::new("check_apt_config: a weakened, unreadable or incomplete dump is refused")
        .require_label("a proxy or TLS material", 10)
        .require_label("verification off", 10)
        .require_label("insecure archives on", 10)
        .require_label("a directory moved", 10)
        .require_label("a root or a tool's directory", 10)
        .require_label("a hook the image lacks", 10)
        .require_label("an unreadable line", 10)
        .require_label("a directory setting missing", 10)
        .check(refused_dump, |(lines, refusal)| {
            assert_eq!(
                check_apt_config("apt-config dump", &dump_text(lines)).as_ref(),
                Err(refusal)
            );
        });
}

#[test]
fn check_apt_config_any_text_gives_an_answer_not_a_panic() {
    Property::new("check_apt_config: arbitrary text never panics")
        .require_label("bytes changed", 64)
        .require_label("bytes added", 64)
        .check(
            |source| {
                let mut text = dump_text(&accepted_dump(source)).into_bytes();
                let changes = source.usize_in(0..=4);
                if changes > 0 {
                    source.mark_label("bytes changed");
                }
                for _ in 0..changes {
                    let at = source.usize_in(0..=text.len() - 1);
                    text[at] = *source.pick(&[b'\n', b' ', b'"', b';', b':', 0xff, b'x']);
                }
                let added = source.bytes(0..=16);
                if !added.is_empty() {
                    source.mark_label("bytes added");
                }
                text.extend(added);
                String::from_utf8_lossy(&text).into_owned()
            },
            |text| match check_apt_config("apt-config dump", text) {
                Ok(()) | Err(Failure::AptConfig(_) | Failure::AptUnset(_)) => {}
                Err(Failure::UnexpectedOutput { step, .. }) => assert_eq!(step, "apt-config dump"),
                Err(other) => panic!("{other:?}"),
            },
        );
}

/// Measurements of distinct files, and the `MEASURE` output that prints
/// them.
fn measurements(source: &mut Source) -> (Vec<Measured>, Vec<String>) {
    let count = source.usize_in(1..=6);
    if count > 1 {
        source.mark_label("several files");
    }
    let mut measured = Vec::new();
    let mut lines = Vec::new();
    for position in 0..count {
        let directory = *source.pick(&["/run/ironafs-cell-packages/", "/run/ironafs-cell-ca/", ""]);
        if directory.is_empty() {
            source.mark_label("a bare file name");
        }
        let hidden = *source.pick(&["", "."]);
        if !hidden.is_empty() {
            source.mark_label("a hidden file");
        }
        let file = format!(
            "{hidden}{position}{}",
            source.pick(&["_1.2-3_amd64.deb", ".deb", "%3a", "+x~y"])
        );
        let size = source.u64();
        let sha256 = any_digest(source);
        lines.push(format!("{size} {sha256}  {directory}{file}"));
        measured.push(Measured { file, size, sha256 });
    }
    (measured, lines)
}

#[test]
fn parse_measured_reads_back_every_measurement() {
    Property::new("parse_measured: every printed measurement is read back exactly")
        .require_label("several files", 64)
        .require_label("a bare file name", 64)
        .require_label("a hidden file", 64)
        .check(measurements, |(measured, lines)| {
            assert_eq!(parse_measured("m", &dump_text(lines)), Ok(measured.clone()));
        });
}

/// The ways [`parse_measured_refuses_a_line_that_is_not_a_measurement`]
/// spoils a line, in the order its generator picks them.
const MEASURED_REFUSALS: [&str; 6] = [
    "a size that is not a number",
    "a negative size",
    "a short digest",
    "a digest that is not hexadecimal",
    "one space before the path",
    "no file name",
];

#[test]
fn parse_measured_refuses_a_line_that_is_not_a_measurement() {
    let mut property = Property::new("parse_measured: a line that is not a measurement is refused")
        .require_label("after a good line", 64);
    for label in MEASURED_REFUSALS {
        property = property.require_label(label, 10);
    }
    property.check(
        |source| {
            let (_, mut lines) = measurements(source);
            let at = source.usize_in(0..=lines.len() - 1);
            if at > 0 {
                source.mark_label("after a good line");
            }
            let (size, rest) = lines[at].split_once(' ').unwrap();
            let (digest, path) = rest.split_once("  ").unwrap();
            let kind = source.usize_in(0..=5);
            source.mark_label(MEASURED_REFUSALS[kind]);
            lines[at] = match kind {
                0 => format!("x{size} {digest}  {path}"),
                1 => format!("-1 {digest}  {path}"),
                2 => format!("{size} {}  {path}", digest.get(1..).unwrap()),
                3 => format!("{size} g{}  {path}", digest.get(1..).unwrap()),
                4 => format!("{size} {digest} {path}"),
                _ => format!("{size} {digest}  /run/ironafs-cell-packages/"),
            };
            (lines, at + 1)
        },
        |(lines, line)| {
            assert_eq!(
                parse_measured("m", &dump_text(lines)),
                Err(Failure::UnexpectedOutput {
                    step: "m",
                    line: *line
                })
            );
        },
    );
}

/// Distinct source names, in an order `source` picks, as
/// [`super::LIST_SOURCES`] prints them.
fn source_names(source: &mut Source) -> Vec<String> {
    let pool = [
        "cell.sources",
        "sources.list",
        ".hidden.list",
        "debian.sources",
        "extra.list",
    ];
    let mut names: Vec<String> = pool
        .iter()
        .filter(|_| source.bool())
        .map(|name| (*name).to_owned())
        .collect();
    let turn = source.usize_in(0..=names.len().saturating_sub(1));
    names.rotate_left(turn);
    if names.is_empty() {
        source.mark_label("no source");
    }
    if names.len() > 1 {
        source.mark_label("several sources");
    }
    if names.iter().any(|name| name.starts_with('.')) {
        source.mark_label("a hidden source");
    }
    names
}

#[test]
fn check_sources_accepts_exactly_the_expected_listing() {
    Property::new("check_sources: the expected listing is accepted")
        .require_label("no source", 2)
        .require_label("several sources", 64)
        .require_label("a hidden source", 64)
        .check(source_names, |names| {
            let expected: Vec<&str> = names.iter().map(String::as_str).collect();
            assert_eq!(check_sources(&dump_text(names), &expected), Ok(()));
        });
}

#[test]
fn check_sources_refuses_a_listing_other_than_expected() {
    Property::new("check_sources: an added, missing or reordered source is refused")
        .require_label("a source added", 32)
        .require_label("a source missing", 32)
        .require_label("sources reordered", 32)
        .check(
            |source| {
                let expected = source_names(source);
                let mut listed = expected.clone();
                let kind = source.usize_in(0..=2);
                if kind == 1 && !listed.is_empty() {
                    source.mark_label("a source missing");
                    let at = source.usize_in(0..=listed.len() - 1);
                    listed.remove(at);
                } else if kind == 2 && listed.len() > 1 {
                    source.mark_label("sources reordered");
                    listed.swap(0, 1);
                } else {
                    source.mark_label("a source added");
                    let at = source.usize_in(0..=listed.len());
                    listed.insert(at, "planted.sources".to_owned());
                }
                (expected, listed)
            },
            |(expected, listed)| {
                let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
                assert_eq!(
                    check_sources(&dump_text(listed), &expected),
                    Err(Failure::OtherSources(listed.clone()))
                );
            },
        );
}

#[test]
fn parse_sha256sum_reads_back_every_digest() {
    Property::new("parse_sha256sum: the digest of standard input is read back exactly")
        .require_label("starting with a letter", 32)
        .require_label("starting with a digit", 32)
        .check(
            |source| {
                let digest = any_digest(source);
                let first = digest.to_string().starts_with(|c: char| c.is_ascii_digit());
                source.mark_label(if first {
                    "starting with a digit"
                } else {
                    "starting with a letter"
                });
                digest
            },
            |digest| {
                assert_eq!(
                    super::parse_sha256sum("m", &format!("{digest}  -\n")),
                    Ok(*digest)
                );
            },
        );
}

/// The ways [`parse_sha256sum_refuses_any_other_output`] spoils the output,
/// in the order its generator picks them.
const SHA256SUM_REFUSALS: [&str; 6] = [
    "no final newline",
    "a file name in place of the input",
    "a second line",
    "a short digest",
    "an uppercase digest",
    "no output",
];

#[test]
fn parse_sha256sum_refuses_any_other_output() {
    let mut property =
        Property::new("parse_sha256sum: output other than one digest line is refused");
    for label in SHA256SUM_REFUSALS {
        property = property.require_label(label, 10);
    }
    property.check(
        |source| {
            let digest = any_digest(source).to_string();
            let kind = source.usize_in(0..=5);
            source.mark_label(SHA256SUM_REFUSALS[kind]);
            match kind {
                0 => format!("{digest}  -"),
                1 => format!("{digest}  /run/x\n"),
                2 => format!("{digest}  -\n{digest}  -\n"),
                3 => format!("{}  -\n", digest.get(1..).unwrap()),
                4 => format!("A{}  -\n", digest.get(1..).unwrap()),
                _ => String::new(),
            }
        },
        |text| {
            assert_eq!(
                super::parse_sha256sum("m", text),
                Err(Failure::UnexpectedOutput { step: "m", line: 1 })
            );
        },
    );
}

/// A fresh scratch directory for one shell test, named for `test` and this
/// process, with an empty subdirectory `child` under a parent whose name
/// holds a space, so a script that split a path on spaces would miss it.
/// Both are returned: the root first.
///
/// Only on Unix: see [`run_script`].
#[cfg(unix)]
pub(in crate::cell) fn scratch_with(test: &str, child: &str) -> (PathBuf, PathBuf) {
    let root = crate::fixture::test_dir(&format!("cell-{test}")).unwrap();
    let dir = root.join("with space").join(child);
    fs::create_dir_all(&dir).unwrap();
    (root, dir)
}

/// Runs `script`, a builder script that starts with the line `set`
/// (`<name>=<path>`), with the host's `sh` in `cwd`: the line is left off
/// and `dir` is given as the variable `<name>` in the environment, so the
/// script reads it quoted, as it reads its own path, and the rest of its
/// text runs as written. `args` are its positional arguments.
///
/// Only on Unix: these tests run the scripts with the host's `sh`, which a
/// Windows host need not have; the scripts themselves only ever run in a
/// Linux builder.
#[cfg(unix)]
pub(in crate::cell) fn run_script(
    script: &str,
    set: &str,
    dir: &Path,
    args: &[&str],
    cwd: &Path,
) -> std::process::Output {
    let body = script.strip_prefix(set).unwrap();
    let (name, _) = set.split_once('=').unwrap();
    crate::Command::new("sh")
        .args(["-c", body, "sh"])
        .args(args)
        .env(name, dir)
        .current_dir(cwd)
        .output()
        .unwrap()
}

/// The base image the cell pulls for `arch` under `definition`, by its
/// platform digest.
pub(in crate::cell) fn base_image(definition: &Definition, arch: Arch) -> String {
    let (_, digest) = definition
        .image
        .platforms
        .iter()
        .find(|(pinned, _)| *pinned == arch)
        .unwrap();
    format!("{}@sha256:{digest}", definition.image.repository)
}

/// An earlier run's pulled base image, recorded before the attempts.
const OTHER: &str = "docker.io/library/other@sha256:\
                     0000000000000000000000000000000000000000000000000000000000000000";

/// The state file text of the prior records [`prior_through`] writes.
fn prior_text() -> String {
    format!("container earlier\npulled {OTHER}\n")
}

/// A keyed run directory holding a container and another base image,
/// recorded through `faults` as its first two writes.
fn prior_through(name: &str, faults: &Faults) -> (PathBuf, RunDir, State<Faults>) {
    let (target, dir) = keyed_run_dir(name);
    let mut state = State::with_staging(faults.clone());
    state
        .record(&dir, Object::Container("earlier".to_owned()))
        .unwrap();
    state
        .record(&dir, Object::Pulled(OTHER.to_owned()))
        .unwrap();
    (target, dir, state)
}

/// Prepares the amd64 builder after the prior records.
fn prepare_after_prior(
    run: &mut FakeRun,
    dir: &RunDir,
    state: &mut State<Faults>,
) -> Result<(), Failure> {
    prepare(run, &fixture_definition(), Arch::Amd64, dir, state, BUILDER).map(|_| ())
}

/// The planted failure of the state write to `dir`'s state file.
fn planted_rename(dir: &RunDir) -> Failure {
    Failure::Io {
        operation: "write the cell state file",
        path: dir.root.join("state.txt"),
        error: "planted staging failure".to_owned(),
    }
}

/// The removals of the prior records alone, in teardown's order.
fn prior_removals() -> Vec<Vec<OsString>> {
    vec![os(&["rm", "-f", "earlier"]), os(&["rmi", OTHER])]
}

/// The removals a full teardown of the prior records and the prepared
/// builder makes, in teardown's order.
fn prior_and_builder_removals() -> Vec<Vec<OsString>> {
    vec![
        os(&["rm", "-f", BUILDER]),
        os(&["rm", "-f", "earlier"]),
        os(&["rmi", BASE]),
        os(&["rmi", OTHER]),
    ]
}

#[test]
fn prepare_unpublished_pull_record_pulls_nothing_and_teardown_removes_only_prior_objects() {
    // Once torn down from the record in memory, once from the saved file.
    for from_disk in [false, true] {
        let name = if from_disk {
            "unpublished-pull-disk"
        } else {
            "unpublished-pull"
        };
        let (target, dir, mut state) = prior_through(name, &Faults::new().fail(3, Fault::Rename));
        let mut run = FakeRun::strict();
        run.script("inspect base image", absent_base(BASE));
        run.script_ok(&["remove container", "remove image"]);

        let prepared = prepare_after_prior(&mut run, &dir, &mut state);

        assert_eq!(prepared, Err(planted_rename(&dir)));
        assert_eq!(run.names(), ["inspect base image"]);
        // The saved bytes are the prior records', and memory is what they
        // load to.
        assert_eq!(
            fs::read_to_string(dir.root.join("state.txt")).unwrap(),
            prior_text()
        );
        assert_eq!(State::load(&dir).unwrap(), state);
        let torn_down = if from_disk {
            teardown(&mut run, &dir, &State::load(&dir).unwrap())
        } else {
            teardown(&mut run, &dir, &state)
        };
        assert_eq!(torn_down, Ok(()));
        assert_eq!(run.removals(), prior_removals());
        assert!(!dir.root.exists());
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn prepare_unpublished_container_record_starts_nothing_and_teardown_removes_the_pulled_base() {
    let (target, dir, mut state) = prior_through(
        "unpublished-container",
        &Faults::new().fail(4, Fault::Rename),
    );
    let mut run = FakeRun::strict();
    run.script("inspect base image", absent_base(BASE));
    run.script_ok(&[
        "pull image",
        "remove container",
        "remove image",
        "remove image",
    ]);

    let prepared = prepare_after_prior(&mut run, &dir, &mut state);

    assert_eq!(prepared, Err(planted_rename(&dir)));
    assert_eq!(run.names(), ["inspect base image", "pull image"]);
    let saved = format!("{}pulled {BASE}\n", prior_text());
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        saved
    );
    assert_eq!(State::load(&dir).unwrap(), state);
    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert_eq!(
        run.removals(),
        [
            os(&["rm", "-f", "earlier"]),
            os(&["rmi", BASE]),
            os(&["rmi", OTHER])
        ]
    );
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn prepare_pull_record_makes_no_cleanup_call_after_publication_and_pulls() {
    let faults = Faults::new().fail(3, Fault::RemoveAfterRename);
    let (target, dir, mut state) = prior_through("published-pull-cleanup", &faults);
    let prior = prior_text();
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, BASE);
    script_committed_trust(&mut run);
    run.script_ok(&[
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ]);

    let prepared = prepare_after_prior(&mut run, &dir, &mut state);
    let saved = fs::read_to_string(dir.root.join("state.txt")).unwrap();

    // The pull's record was published after the prior records.
    assert!(
        saved.starts_with(&format!("{prior}pulled {BASE}\n")),
        "{saved}"
    );
    assert_eq!(prepared, Ok(()));
    assert!(run.names().contains(&"pull image"), "{:?}", run.names());
    assert_eq!(
        saved,
        format!("{prior}pulled {BASE}\ncontainer {BUILDER}\n")
    );
    assert_eq!(faults.unused(), [(3, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert_eq!(run.removals(), prior_and_builder_removals());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn prepare_container_record_makes_no_cleanup_call_after_publication_and_starts() {
    let faults = Faults::new().fail(4, Fault::RemoveAfterRename);
    let (target, dir, mut state) = prior_through("published-container-cleanup", &faults);
    let prior = prior_text();
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, BASE);
    script_committed_trust(&mut run);
    run.script_ok(&[
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ]);

    let prepared = prepare_after_prior(&mut run, &dir, &mut state);
    let saved = fs::read_to_string(dir.root.join("state.txt")).unwrap();

    // The container's record was published after the pull's.
    assert_eq!(
        saved,
        format!("{prior}pulled {BASE}\ncontainer {BUILDER}\n")
    );
    assert_eq!(prepared, Ok(()));
    assert!(run.names().contains(&"start builder"), "{:?}", run.names());
    assert_eq!(faults.unused(), [(4, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert_eq!(run.removals(), prior_and_builder_removals());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn prepare_records_are_readable_when_the_pull_and_the_start_are_issued() {
    let (target, dir, mut state) = prior_through("readable", &Faults::new());
    let mut run = FakeRun::strict();
    script_cold_start(&mut run, BASE);
    script_committed_trust(&mut run);
    run.read_at("pull image", dir.root.join("state.txt"));
    run.read_at("start builder", dir.root.join("state.txt"));

    assert_eq!(prepare_after_prior(&mut run, &dir, &mut state), Ok(()));

    let prior = prior_text();
    assert_eq!(
        run.read("pull image"),
        Some(format!("{prior}pulled {BASE}\n").into_bytes())
    );
    assert_eq!(
        run.read("start builder"),
        Some(format!("{prior}pulled {BASE}\ncontainer {BUILDER}\n").into_bytes())
    );
    fs::remove_dir_all(&target).unwrap();
}
