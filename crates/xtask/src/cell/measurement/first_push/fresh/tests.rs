// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fresh-base tests share the same scripted engine and stopped archive
//! fixtures across export, verifier and query checks.

use super::super::{
    inputs::tests::{EXPECTED, MANIFEST, PINS, PUBLISHED_MANIFEST, base_fixture, hash},
    tests as identity_tests,
};
use super::*;
use crate::cell::{
    measurement::{readback::tests::tar, tests::trace_evidence},
    runtime::tests::{FakeRun, failed, ok, os},
};

pub(in crate::cell::measurement::first_push) const VIEW: &str =
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub(in crate::cell::measurement::first_push) const VERIFIER: &str =
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const STATUS_BYTES: &str = "verified synthetic package status\n";
const APT: &str = concat!(
    "Dir \"/\";\n",
    "Dir::State \"var/lib/apt\";\n",
    "Dir::State::lists \"lists/\";\n",
    "Dir::Cache \"var/cache/apt\";\n",
    "Dir::Cache::archives \"archives/\";\n",
    "Dir::Cache::pkgcache \"\";\n",
    "Dir::Cache::srcpkgcache \"\";\n",
    "Dir::Etc \"etc/apt\";\n",
    "Dir::Etc::sourcelist \"sources.list\";\n",
    "Dir::Etc::sourceparts \"sources.list.d\";\n",
    "Dir::Etc::main \"apt.conf\";\n",
    "Dir::Etc::Parts \"apt.conf.d\";\n",
    "Dir::Bin::Methods \"/usr/lib/apt/methods\";\n",
    "Binary::apt-get::Quiet \"1\";\n",
    "Binary::apt-helper::Quiet \"1\";\n",
    "Test::Capture \"private-dump-fixture\";\n",
);
const SCRATCH_OUTPUT: &str = "/tmp/ironafs-query.Abc123xyz9\n";
const EXPORT: &str = "export checked stopped base";
const CREATE: &str = "create base verifier";
const PRE: &str = "inspect stopped base verifier";
const START: &str = "start base verifier";
const POST: &str = "inspect running base verifier";
const APT_STEP: &str = "read effective APT selectors";
const PREPARE: &str = "create private base query directory";
const QUERY_STEP: &str = "query verified base packages";

struct Member {
    kind: u8,
    mode: u64,
    data: String,
    target: String,
}

fn node(kind: u8, data: impl Into<String>) -> Member {
    Member {
        kind,
        mode: 0o755,
        data: data.into(),
        target: String::new(),
    }
}

fn link(target: &str) -> Member {
    Member {
        target: target.to_owned(),
        ..node(b'2', "")
    }
}

struct Fixture {
    base: base::Base,
    files: BTreeMap<String, Member>,
}

impl Fixture {
    fn add_perl_pair(&mut self) {
        self.files
            .insert("usr/bin/perl".to_owned(), node(b'0', "fixture"));
        self.files.insert(
            "usr/bin/perl5.40.1".to_owned(),
            Member {
                kind: b'1',
                ..link("usr/bin/perl")
            },
        );
        for (name, file) in &self.files {
            if file.kind == b'5' {
                self.base
                    .lookups
                    .entry(name.clone())
                    .or_insert(base::Entry::Directory);
            }
        }
        for tool in self.base.tools.values() {
            self.base
                .lookups
                .entry(tool.path.clone())
                .or_insert(base::Entry::File(tool.digest));
        }
    }

    fn new() -> Self {
        use base::Entry as Want;
        let mut base = base_fixture();
        let mut files = BTreeMap::new();
        for dir in [
            "etc",
            "etc/apt",
            "tmp",
            "usr",
            "usr/bin",
            "usr/local",
            "usr/sbin",
            "usr/lib",
            "usr/lib/apt",
            "usr/lib/apt/methods",
            "usr/share",
            "var",
            "var/lib",
            "var/lib/dpkg",
        ] {
            files.insert(dir.to_owned(), node(b'5', ""));
        }
        for (role, tool) in &mut base.tools {
            tool.path = match *role {
                "sh" => "usr/bin/dash".to_owned(),
                "apt-helper" => "usr/lib/apt/apt-helper".to_owned(),
                "apt-https" => "usr/lib/apt/methods/http".to_owned(),
                _ => format!("usr/bin/{role}"),
            };
            let data = format!("executable fixture {role}");
            tool.digest = hash(data.as_bytes());
            files.insert(tool.path.clone(), node(b'0', data));
        }
        for (name, target) in [
            ("usr/bin/sh", "dash"),
            ("usr/lib/apt/methods/https", "http"),
            ("bin", "usr/bin"),
            ("sbin", "usr/sbin"),
        ] {
            files.insert(name.to_owned(), link(target));
            base.lookups
                .insert(name.to_owned(), Want::Symlink(target.to_owned()));
        }
        record_path_absences(&mut base);
        base.apt
            .insert("etc/apt/apt.conf.d".to_owned(), Want::Directory);
        files.insert("etc/apt/apt.conf.d".to_owned(), node(b'5', ""));
        let apt_input = "Acquire::Languages \"none\";\n";
        base.apt.insert(
            "etc/apt/apt.conf.d/90fixture".to_owned(),
            Want::File(hash(apt_input.as_bytes())),
        );
        files.insert(
            "etc/apt/apt.conf.d/90fixture".to_owned(),
            node(b'0', apt_input),
        );

        base.keyrings.insert(
            "usr/share/keyrings/fixture-0.pgp".to_owned(),
            Want::Symlink("fixture-1.pgp".to_owned()),
        );
        for (path, record) in &mut base.keyrings {
            let file = match record {
                Want::Directory => node(b'5', ""),
                Want::Absent => continue,
                Want::Symlink(target) => link(target),
                Want::File(digest) => {
                    let data = format!("synthetic keyring {path}");
                    *digest = hash(data.as_bytes());
                    node(b'0', data)
                }
            };
            files.insert(path.clone(), file);
        }

        base.status = base::File {
            bytes: STATUS_BYTES.len() as u64,
            digest: Some(hash(STATUS_BYTES.as_bytes())),
        };
        files.insert("var/lib/dpkg/status".to_owned(), node(b'0', STATUS_BYTES));
        for (path, file) in &base.pending {
            let member = file.map_or_else(
                || node(b'5', ""),
                |file| node(b'0', "x".repeat(usize::try_from(file.bytes).unwrap())),
            );
            files.insert(path.clone(), member);
        }
        base.rows.pop_first().unwrap();
        base.rows.pop_first().unwrap();
        for (name, arch, version) in [
            ("sqv", "amd64", "1.3.0-3+b2"),
            ("debian-archive-keyring", "all", "2025.1"),
        ] {
            base.rows.insert(
                (name.to_owned(), arch.to_owned()),
                (version.to_owned(), "install ok installed".to_owned()),
            );
        }
        Self { base, files }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (path, member) in &self.files {
            let mut record = tar(&[(path, member.kind, &member.data, &member.target)]);
            record.truncate(record.len() - 1024);
            record[100..108].copy_from_slice(format!("{:07o}\0", member.mode).as_bytes());
            checksum(&mut record[..512]);
            bytes.extend(record);
        }
        bytes.resize(bytes.len() + 1024, 0);
        bytes
    }

    fn query_output(&self) -> String {
        use std::fmt::Write;
        let mut output = String::new();
        for ((name, arch), (version, status)) in &self.base.rows {
            writeln!(output, "{name}\t{arch}\t{version}\t{status}").unwrap();
        }
        output
    }
}

fn checksum(header: &mut [u8]) {
    header[148..156].fill(b' ');
    let sum: u32 = header.iter().copied().map(u32::from).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
}

fn record_path_absences(base: &mut base::Base) {
    use base::Entry as Want;
    for path in ["usr/local/bin", "usr/local/sbin"] {
        base.lookups.insert(path.to_owned(), Want::Absent);
    }
    for role in base.tools.keys() {
        base.lookups
            .insert(format!("usr/sbin/{role}"), Want::Absent);
    }
}

fn verifier_json(image: &str, running: bool) -> String {
    let state = if running { "running" } else { "created" };
    // The CLI sets all three AttachStd* fields. The predicate deliberately
    // leaves them unchecked because only an actual attach connects the streams.
    format!(
        concat!(
            r#"{{"Id":"{id}","Image":"{image}","State":{{"Status":"{state}","Running":{running}}},"#,
            r#""Mounts":[],"HostConfig":{{"NetworkMode":"none","Binds":null,"#,
            r#""RestartPolicy":{{"Name":"no","MaximumRetryCount":0}},"AutoRemove":false}},"#,
            r#""Config":{{"User":"0","WorkingDir":"/","OpenStdin":true,"StdinOnce":true,"Tty":false,"#,
            r#""AttachStdin":true,"AttachStdout":true,"AttachStderr":true,"#,
            r#""Entrypoint":["/usr/bin/dash"],"Cmd":["-c","{idle}"],"#,
            r#""Env":["PATH={path}","LC_ALL=C","DEBIAN_FRONTEND=noninteractive"]}},"#,
            r#""Path":"/usr/bin/dash","Args":["-c","{idle}"]}}"#,
        ),
        id = VERIFIER,
        image = image,
        state = state,
        running = running,
        idle = IDLE,
        path = REVIEWED_PATH
    )
}

fn fresh_config() -> String {
    identity_tests::CONFIG.replace("/usr/bin", REVIEWED_PATH)
}

fn image_id() -> String {
    format!("sha256:{}", hash(fresh_config().as_bytes()))
}

fn stopped_json(image: &str) -> String {
    format!(
        r#"{{"Id":"{VIEW}","Image":"{image}","State":{{"Status":"created","Running":false}},"Mounts":[],"HostConfig":{{"NetworkMode":"none","Binds":null}}}}"#
    )
}

fn manifest(path: &str, saved: Digest) -> String {
    let config = fresh_config();
    let prior = identity_tests::CONFIG;
    identity_tests::manifest_with_saved(saved)
        .replacen(
            &hash(prior.as_bytes()).to_string(),
            &hash(config.as_bytes()).to_string(),
            1,
        )
        .replacen(
            &format!("\"config_bytes\":{}", prior.len()),
            &format!("\"config_bytes\":{}", config.len()),
            1,
        )
        .replacen("PATH=/usr/bin", &format!("PATH={path}"), 1)
}

fn script(fixture: &Fixture, changed: &[(&str, Ran)]) -> FakeRun {
    let mut run = identity_tests::store();
    identity_tests::clean_saves_for_config(&mut run, &fresh_config());
    script_base(run, fixture, changed, &image_id())
}

fn script_base(
    mut run: FakeRun,
    fixture: &Fixture,
    changed: &[(&str, Ran)],
    image: &str,
) -> FakeRun {
    for (step, default) in [
        ("create verified stopped view", ok(VIEW.as_bytes())),
        (
            "inspect verified stopped view",
            ok(stopped_json(image).as_bytes()),
        ),
        (EXPORT, ok(&fixture.bytes())),
        (CREATE, ok(VERIFIER.as_bytes())),
        (PRE, ok(verifier_json(image, false).as_bytes())),
        (START, ok(VERIFIER.as_bytes())),
        (POST, ok(verifier_json(image, true).as_bytes())),
        (APT_STEP, ok(APT.as_bytes())),
        (PREPARE, ok(SCRATCH_OUTPUT.as_bytes())),
        (QUERY_STEP, ok(fixture.query_output().as_bytes())),
    ] {
        let response = changed
            .iter()
            .find_map(|(name, ran)| (*name == step).then_some(ran));
        run.script(step, response.cloned().unwrap_or(default));
    }
    run.script_ok(&["remove container", "remove container", "remove image"]);
    run
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::cell::measurement::first_push) enum ReplayFault {
    None,
    Base,
    Verifier,
    ViewIdentity,
    VerifierIdentity,
    Start,
    ImageAbsent,
    VerifierConfig(bool),
    VerifierStdinOnce {
        running: bool,
        replacement: &'static str,
        other_fields: bool,
    },
    AptExec,
    QueryRow,
    IdentityCleanup,
}

// Model publisher blobs and measured file digests at the existing host hash
// seam. The manifest and package pin bytes still use the real test hasher.
pub(in crate::cell::measurement::first_push) fn approved_replay(
    venue: &Venue,
    image: &Image,
    fault: ReplayFault,
) -> (FakeRun, impl Fn(&[u8]) -> identity::Field<Digest> + use<>) {
    let mut run = if venue.save_only {
        identity_tests::store()
    } else {
        let mut run = FakeRun::strict();
        run.script(
            "check engine versions",
            ok(br#"{"Client":"29.4.2","Server":"29.4.2"}"#),
        );
        run.script("check engine store", ok(br#"{"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"]]}"#));
        run
    };
    run.script(
        "check cold presence",
        crate::cell::runtime::tests::no_such_image(),
    );
    run.script_ok(&["pull image"]);
    let platform = image.manifest;
    let immutable = if venue.save_only {
        image.config_digest
    } else {
        platform
    };
    let id = format!("sha256:{immutable}");
    let arch = image.arch.debian();
    let inspection = format!(
        r#"{{"Id":"{id}","Os":"linux","Architecture":"{arch}","RepoDigests":["debian@sha256:{platform}"],"Config":{{"Cmd":["bash"],"Env":["PATH={REVIEWED_PATH}"],"WorkingDir":""}}}}"#
    );
    let config_len = usize::try_from(image.config_bytes).unwrap();
    let mut config = format!(
        r#"{{"os":"linux","architecture":"{arch}","config":{{"Cmd":["bash"],"Env":["PATH={REVIEWED_PATH}"],"WorkingDir":""}}}}"#
    );
    config.push_str(&" ".repeat(config_len - config.len()));
    let manifest = identity_tests::saved_manifest(image.config_digest, config.len(), "");
    let save =
        identity_tests::save_fixture(&config, image.config_digest, image.manifest, &manifest);
    for phase in ["save cold image", "save warm image"] {
        run.script("inspect image for identity", ok(inspection.as_bytes()));
        run.script(phase, ok(&save));
    }
    if fault == ReplayFault::IdentityCleanup {
        run.script("remove container", failed(1, b"fixture removal error"));
    } else if fault == ReplayFault::ImageAbsent {
        let message = format!("Error: No such image: debian@sha256:{platform}\n");
        run.script("remove image", failed(1, message.as_bytes()));
    }
    let mut digests = BTreeMap::from([(config, image.config_digest), (manifest, image.manifest)]);
    if venue.save_only {
        run.script_ok(&["remove image"]);
    } else {
        let mut fixture = approved_base_fixture(&image.base, &mut digests);
        fixture.add_perl_pair();
        if fault == ReplayFault::Base {
            let tool = image.base.tools.get("sh").unwrap();
            fixture.files.get_mut(&tool.path).unwrap().data = "changed fixture tool".to_owned();
        }
        let change = replay_change(fault, &fixture, &id);
        run = script_base(run, &fixture, change.as_slice(), &id);
    }
    (run, move |bytes| {
        Ok(std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| digests.get(text).copied())
            .unwrap_or_else(|| hash(bytes)))
    })
}

fn replay_change(fault: ReplayFault, fixture: &Fixture, id: &str) -> Option<(&'static str, Ran)> {
    match fault {
        ReplayFault::AptExec => {
            let mut response = failed_with_output(b"fixture-untrusted stdout");
            response.stderr = b"fixture-untrusted stderr".to_vec();
            Some((APT_STEP, response))
        }
        ReplayFault::QueryRow => {
            let output = fixture.query_output().replacen(
                "install ok installed",
                "deinstall ok config-files",
                1,
            );
            Some((QUERY_STEP, ok(output.as_bytes())))
        }
        ReplayFault::ViewIdentity => {
            let value = stopped_json(id).replace(VIEW, VERIFIER);
            Some(("inspect verified stopped view", ok(value.as_bytes())))
        }
        ReplayFault::VerifierIdentity => {
            let value = verifier_json(id, false).replace(VERIFIER, VIEW);
            Some((PRE, ok(value.as_bytes())))
        }
        ReplayFault::Start => Some((START, failed(7, b"fixture start error"))),
        ReplayFault::Verifier => Some((PRE, failed(1, b"fixture verifier error"))),
        ReplayFault::VerifierConfig(running) => {
            let value = verifier_json(id, running)
                .replace(r#""User":"0""#, r#""User":"fixture-untrusted""#);
            Some((if running { POST } else { PRE }, ok(value.as_bytes())))
        }
        ReplayFault::VerifierStdinOnce {
            running,
            replacement,
            other_fields,
        } => {
            let mut value = verifier_json(id, running).replace(r#""StdinOnce":true,"#, replacement);
            if other_fields {
                value = value
                    .replace(r#""User":"0""#, r#""User":"fixture-untrusted""#)
                    .replace(r#""Tty":false"#, r#""Tty":true"#);
            }
            Some((if running { POST } else { PRE }, ok(value.as_bytes())))
        }
        _ => None,
    }
}

#[test]
fn published_manifest_selects_measurement_policy_on_all_four_native_rows() {
    let manifest = PUBLISHED_MANIFEST.as_bytes();
    let pin = hash(manifest);
    let inputs = inputs::load(manifest, pin, PINS, |b| Ok(hash(b))).unwrap();
    for (name, arch, save_only, hardlinks) in [
        ("ubuntu-24.04", Arch::Amd64, true, Hardlinks::Global),
        (
            "ubuntu-26.04",
            Arch::Amd64,
            false,
            Hardlinks::MeasuredPerlPair,
        ),
        ("ubuntu-24.04-arm", Arch::Arm64, true, Hardlinks::Global),
        (
            "ubuntu-26.04-arm",
            Arch::Arm64,
            false,
            Hardlinks::MeasuredPerlPair,
        ),
    ] {
        let (venue, image) = inputs.select(name, arch).unwrap();
        assert_eq!(venue.save_only, save_only, "{name}");
        assert_eq!(inputs.export_hardlinks(venue), hardlinks, "{name}");
        let (run, fake_hash) = approved_replay(venue, image, ReplayFault::None);
        trace_evidence(name, Engine::Docker, run, |trace| {
            let (parent, dir) = identity_tests::scratch(name);
            let request = Request {
                manifest,
                expected: pin,
                pins: PINS,
                venue: name,
                native: arch,
            };
            let result =
                measure_base(trace, &dir, &request, fake_hash, || Ok(hash(b"abc"))).unwrap();
            assert_eq!(
                result.map(|base| base.measured_pair),
                if save_only { None } else { Some(true) }
            );
            assert_eq!(trace.run.names().contains(&EXPORT), !save_only);
            assert!(!dir.root.exists());
            fs::remove_dir_all(parent).unwrap();
        });
    }
}

fn approved_base_fixture(expected: &base::Base, digests: &mut BTreeMap<String, Digest>) -> Fixture {
    use base::Entry as Want;
    let mut files = BTreeMap::from([("tmp".to_owned(), node(b'5', ""))]);
    for (path, entry) in expected
        .lookups
        .iter()
        .chain(&expected.apt)
        .chain(&expected.keyrings)
    {
        let member = match entry {
            Want::Absent => continue,
            Want::Directory => node(b'5', ""),
            Want::Symlink(target) => link(target),
            Want::File(digest) => {
                let content = format!("# fixture {path}\n");
                digests.insert(content.clone(), *digest);
                node(b'0', content)
            }
        };
        files.insert(path.clone(), member);
    }
    for (path, entry) in expected
        .pending
        .iter()
        .map(|(path, file)| (path.as_str(), *file))
        .chain([("var/lib/dpkg/status", Some(expected.status))])
    {
        let member = entry.map_or_else(
            || node(b'5', ""),
            |file| {
                let content = "x".repeat(usize::try_from(file.bytes).unwrap());
                if let Some(digest) = file.digest {
                    digests.insert(content.clone(), digest);
                }
                node(b'0', content)
            },
        );
        files.insert(path.to_owned(), member);
    }
    let paths: Vec<_> = files.keys().cloned().collect();
    for path in paths {
        let mut remaining = path.as_str();
        while let Some((parent, _)) = remaining.rsplit_once('/') {
            files
                .entry(parent.to_owned())
                .or_insert_with(|| node(b'5', ""));
            remaining = parent;
        }
    }
    Fixture {
        base: expected.clone(),
        files,
    }
}

fn replay(
    name: &str,
    fixture: &Fixture,
    run: FakeRun,
) -> (Checked<CheckedBase>, Vec<Step>, String) {
    replay_with_hash(name, fixture, run, |b| Ok(hash(b)))
}

fn replay_with_hash(
    name: &str,
    fixture: &Fixture,
    run: FakeRun,
    hasher: impl Fn(&[u8]) -> identity::Field<Digest>,
) -> (Checked<CheckedBase>, Vec<Step>, String) {
    replay_with_policy(name, fixture, run, hasher, Hardlinks::Global)
}

fn replay_with_policy(
    name: &str,
    fixture: &Fixture,
    run: FakeRun,
    hasher: impl Fn(&[u8]) -> identity::Field<Digest>,
    hardlinks: Hardlinks,
) -> (Checked<CheckedBase>, Vec<Step>, String) {
    let ((result, steps), frame) = trace_evidence(name, Engine::Docker, run, |trace| {
        let (path, dir) = identity_tests::scratch(name);
        let saved = identity_tests::clean_saves_for_config(&mut FakeRun::strict(), &fresh_config());
        let manifest = manifest(REVIEWED_PATH, saved);
        let mut packet = inputs::load(manifest.as_bytes(), hash(manifest.as_bytes()), PINS, |b| {
            Ok(hash(b))
        })
        .unwrap();
        packet.replace_test_base(fixture.base.clone());
        let (venue, image) = packet.select("ubuntu-24.04", Arch::Amd64).unwrap();
        let mut state = State::with_staging(files::Disk);
        let checked = verify_image(trace, &dir, &mut state, venue, image, &|b| Ok(hash(b)))
            .unwrap()
            .unwrap();
        preflight(image).unwrap();
        let result = qualify(trace, &dir, &mut state, &checked, hardlinks, &hasher);
        state::teardown(trace, &dir, &state).unwrap();
        assert!(!dir.root.exists());
        fs::remove_dir_all(path).unwrap();
        (result, trace.run.steps.clone())
    });
    (result, steps, frame)
}

#[test]
fn measured_policy_accepts_the_exact_stopped_pair() {
    let mut fixture = Fixture::new();
    fixture.add_perl_pair();
    let (strict, _, _) = replay("strict-perl-pair", &fixture, script(&fixture, &[]));
    assert_eq!(strict.unwrap_err(), Refusal::Reject("base export"));
    // The fixture stands in for already verified image bytes.
    let (measured, _, _) = replay_with_policy(
        "measured-perl-pair",
        &fixture,
        script(&fixture, &[]),
        |b| Ok(hash(b)),
        Hardlinks::MeasuredPerlPair,
    );
    assert!(measured.unwrap().measured_pair);
}

fn measured_export_refuses(case: &str, fixture: &Fixture, bytes: Ran, refusal: Refusal) {
    let run = script(fixture, &[(EXPORT, bytes)]);
    let (result, steps, _) = replay_with_policy(
        case,
        fixture,
        run,
        |b| Ok(hash(b)),
        Hardlinks::MeasuredPerlPair,
    );
    assert_eq!(result.map(|_| ()), Err(refusal), "{case}");
    assert!(!steps.iter().any(|step| step.name == CREATE), "{case}");
}

#[test]
fn measured_export_requires_the_exact_members_and_directories() {
    let mut fixture = Fixture::new();
    fixture.add_perl_pair();
    let files = &fixture.files;
    let pair = [
        ("usr/bin/perl", b'0', "fixture", ""),
        ("usr/bin/perl5.40.1", b'1', "", "usr/bin/perl"),
    ];
    for (case, records) in [
        ("missing-link", vec![pair[0]]),
        ("missing-target", vec![pair[1]]),
        ("wrong-order", vec![pair[1], pair[0]]),
        (
            "extra-link",
            vec![pair[0], pair[1], ("extra", b'1', "", "usr/bin/perl")],
        ),
        ("duplicate-target", vec![pair[0], pair[0], pair[1]]),
        ("duplicate-link", vec![pair[0], pair[1], pair[1]]),
        (
            "wrong-target-kind",
            vec![("usr/bin/perl", b'5', "", ""), pair[1]],
        ),
        (
            "wrong-link-member",
            vec![pair[0], ("usr/bin/perl-other", b'1', "", "usr/bin/perl")],
        ),
        (
            "wrong-link-target",
            vec![pair[0], ("usr/bin/perl5.40.1", b'1', "", "./usr/bin/perl")],
        ),
        (
            "nonempty-link",
            vec![
                pair[0],
                ("usr/bin/perl5.40.1", b'1', "fixture", "usr/bin/perl"),
            ],
        ),
        (
            "descendant",
            vec![
                pair[0],
                pair[1],
                ("usr/bin/perl/child", b'0', "fixture", ""),
            ],
        ),
        (
            "duplicate-directory",
            vec![pair[0], pair[1], ("./usr/bin/", b'5', "", "")],
        ),
        (
            "extended-target",
            vec![("meta", b'x', "12 mtime=1.0\n", ""), pair[0], pair[1]],
        ),
        (
            "extended-link",
            vec![pair[0], ("meta", b'x', "12 mtime=1.0\n", ""), pair[1]],
        ),
    ] {
        let entries: Vec<_> = files
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "usr/bin/perl" | "usr/bin/perl5.40.1"))
            .map(|(name, member)| {
                (
                    name.as_str(),
                    member.kind,
                    member.data.as_str(),
                    member.target.as_str(),
                )
            })
            .chain(records)
            .collect();
        measured_export_refuses(
            case,
            &fixture,
            ok(&tar(&entries)),
            Refusal::Reject("base export"),
        );
    }
    let mut invalid = fixture.bytes();
    let directory = member_header(&mut invalid, "usr/bin");
    directory[156] = b'0';
    checksum(directory);
    measured_export_refuses(
        "wrong-dir-kind",
        &fixture,
        ok(&invalid),
        Refusal::Reject("base export"),
    );
    let directory = member_header(&mut invalid, "usr/bin");
    directory[156] = b'5';
    directory[134] = b'1';
    checksum(directory);
    measured_export_refuses(
        "wrong-dir-size",
        &fixture,
        ok(&invalid),
        Refusal::Reject("base export"),
    );
}

fn member_header<'a>(bytes: &'a mut [u8], name: &str) -> &'a mut [u8] {
    bytes
        .as_chunks_mut::<512>()
        .0
        .iter_mut()
        .find(|record| {
            record[..100]
                .strip_prefix(name.as_bytes())
                .is_some_and(|rest| rest.iter().all(|b| *b == 0))
        })
        .unwrap()
}

#[test]
fn measured_export_checks_the_wire_layout_and_completion() {
    let mut fixture = Fixture::new();
    fixture.add_perl_pair();
    let valid = fixture.bytes();
    for (label, offset, byte) in [
        ("raw-name-padding", 99, b'x'),
        ("raw-link-padding", 256, b'x'),
        ("raw-prefix-padding", 499, b'x'),
        ("gnu-magic", 262, b' '),
        ("wrong-version", 264, b'1'),
    ] {
        for (role, name) in [("target", "usr/bin/perl"), ("link", "usr/bin/perl5.40.1")] {
            let mut malformed = valid.clone();
            let header = member_header(&mut malformed, name);
            header[offset] = byte;
            checksum(header);
            measured_export_refuses(
                &format!("{role}-{label}"),
                &fixture,
                ok(&malformed),
                Refusal::Reject("base export"),
            );
        }
    }
    let mut bad_checksum = valid.clone();
    member_header(&mut bad_checksum, "usr/bin/perl5.40.1")[99] = b'x';
    measured_export_refuses(
        "pair-bad-checksum",
        &fixture,
        ok(&bad_checksum),
        Refusal::Reject("base export"),
    );
    measured_export_refuses(
        "pair-missing-end-record",
        &fixture,
        ok(&valid[..valid.len() - 512]),
        Refusal::Missing("base export"),
    );
    let mut dirty = ok(&valid);
    dirty.stderr = b"fixture exporter warning".to_vec();
    measured_export_refuses(
        "pair-stderr",
        &fixture,
        dirty,
        Refusal::Missing("base export"),
    );
    let mut failed = failed(1, b"fixture exporter failure");
    failed.stdout = valid.clone();
    measured_export_refuses(
        "pair-output-failure",
        &fixture,
        failed,
        Refusal::Missing("base export"),
    );
    let mut trailing = valid;
    trailing.extend([b'x'; 512]);
    measured_export_refuses(
        "pair-trailing-data",
        &fixture,
        ok(&trailing),
        Refusal::Reject("base export"),
    );
}

#[test]
fn measured_export_checks_protected_overlap_and_absence_before_export() {
    use base::Entry as Want;
    for (label, path, entry, reason) in [
        (
            "selected",
            "usr/bin/perl",
            Want::Absent,
            "base hard-link overlap",
        ),
        (
            "ancestor",
            "usr/bin/perl5.40.1/fixture",
            Want::Absent,
            "base hard-link overlap",
        ),
        ("absent-root", "usr", Want::Absent, "base hard-link overlap"),
        (
            "aliased-absence",
            "bin/perl",
            Want::Absent,
            "base hard-link lookup",
        ),
        (
            "unresolved",
            "unknown/fixture",
            Want::Absent,
            "base lookup resolution",
        ),
        (
            "aliased-command",
            "usr/bin/sh",
            Want::Symlink("perl".to_owned()),
            "base hard-link lookup",
        ),
    ] {
        measured_preflight_refuses(label, path, entry, reason);
    }
}

#[test]
fn measured_export_refuses_an_aliased_protected_file_before_export() {
    measured_preflight_refuses(
        "aliased-file",
        "bin/perl",
        base::Entry::File(hash(b"fixture")),
        "base hard-link lookup",
    );
}

#[test]
fn measured_export_refuses_an_aliased_protected_directory_before_export() {
    measured_preflight_refuses(
        "aliased-directory",
        "bin/perl5.40.1/fixture",
        base::Entry::Directory,
        "base hard-link lookup",
    );
}

fn measured_preflight_refuses(label: &str, path: &str, entry: base::Entry, reason: &'static str) {
    let mut fixture = Fixture::new();
    fixture.add_perl_pair();
    fixture.base.lookups.insert(path.to_owned(), entry);
    assert_eq!(
        fresh::check_pair_preflight(&fixture.base),
        Err(Refusal::Reject(reason)),
        "{label}"
    );
    trace_evidence(label, Engine::Docker, FakeRun::strict(), |trace| {
        let stopped = StoppedExport {
            id: VIEW.to_owned(),
            expected: &fixture.base,
            hardlinks: Hardlinks::MeasuredPerlPair,
        };
        assert_eq!(
            fresh::export(trace, &stopped, &|b| Ok(hash(b))).err(),
            Some(Refusal::Reject(reason))
        );
        assert_eq!(trace.run.names(), [] as [&str; 0]);
    });
}

#[test]
fn measured_export_rechecks_the_effective_lookup_against_the_archive() {
    let mut fixture = Fixture::new();
    fixture.add_perl_pair();
    fixture
        .base
        .lookups
        .insert("bin/fixture".to_owned(), base::Entry::Absent);
    assert_eq!(fresh::check_pair_preflight(&fixture.base), Ok(()));
    fixture.files.get_mut("bin").unwrap().target = "usr/bin/perl".to_owned();
    measured_export_refuses(
        "changed-perl-alias",
        &fixture,
        ok(&fixture.bytes()),
        Refusal::Reject("base hard-link lookup"),
    );

    for (label, path, entry) in [
        ("changed-absence-parent", "alias/perl", base::Entry::Absent),
        (
            "changed-file-parent",
            "alias/perl",
            base::Entry::File(hash(b"fixture")),
        ),
        (
            "changed-directory-parent",
            "alias/perl5.40.1/fixture",
            base::Entry::Directory,
        ),
    ] {
        let mut fixture = Fixture::new();
        fixture.add_perl_pair();
        fixture.base.lookups.insert(
            "alias".to_owned(),
            base::Entry::Symlink("usr/sbin".to_owned()),
        );
        let directory = "usr/sbin/perl5.40.1";
        fixture
            .base
            .lookups
            .insert(directory.to_owned(), base::Entry::Directory);
        fixture.files.insert(directory.to_owned(), node(b'5', ""));
        fixture.base.lookups.insert(path.to_owned(), entry);
        assert_eq!(fresh::check_pair_preflight(&fixture.base), Ok(()));
        fixture.files.insert("alias".to_owned(), link("usr/bin"));
        measured_export_refuses(
            label,
            &fixture,
            ok(&fixture.bytes()),
            Refusal::Reject("base hard-link lookup"),
        );
    }
}

#[track_caller]
fn refusal(
    label: &str,
    fixture: &Fixture,
    changed: &[(&str, Ran)],
    expected: Refusal,
    last: &str,
    removals: usize,
) -> String {
    let (result, steps, frame) = replay(label, fixture, script(fixture, changed));
    assert_eq!(result.map(|_| ()), Err(expected), "{label}");
    let (work, teardown) = steps.split_at(steps.len() - removals - 1);
    assert_eq!(work.last().unwrap().name, last, "{label}");
    assert_eq!(
        teardown.iter().map(|step| step.name).collect::<Vec<_>>(),
        [vec!["remove container"; removals], vec!["remove image"]].concat()
    );
    frame
}

#[test]
fn save_only_stops_at_identity_without_fresh_export() {
    let mut run = identity_tests::store();
    identity_tests::clean_saves(&mut run);
    run.script_ok(&["remove image"]);
    let ((result, steps), _) =
        trace_evidence("identity-save-only-fresh", Engine::Docker, run, |trace| {
            let (path, dir) = identity_tests::scratch("identity-save-only-fresh");
            let request = Request {
                manifest: MANIFEST.as_bytes(),
                expected: Digest::parse_hex(EXPECTED).unwrap(),
                pins: PINS,
                venue: "ubuntu-24.04",
                native: Arch::Amd64,
            };
            let output = measure_base(trace, &dir, &request, |b| Ok(hash(b)), || Ok(hash(b"abc")));
            assert!(!dir.root.exists());
            fs::remove_dir_all(path).unwrap();
            assert_eq!(trace.run.unused(), [] as [&str; 0]);
            (output, trace.run.steps.clone())
        });
    assert!(matches!(result, Ok(None)));
    assert_eq!(steps.last().unwrap().name, "remove image");
    assert!(steps.iter().all(|step| step.name != EXPORT));
}

#[test]
fn stopped_export_precedes_single_verified_start_and_scrubbed_query() {
    let fixture = Fixture::new();
    let (result, steps, frame) = replay("base-happy-path", &fixture, script(&fixture, &[]));
    let base = result.unwrap();
    assert_verifier_rows("base-happy-path", &frame, None, None);
    let view = steps
        .iter()
        .position(|step| step.name == "create verified stopped view")
        .unwrap();
    assert_eq!(steps[view - 1].name, "save warm image");
    let steps = &steps[view..];
    assert_eq!(base.tools, fixture.base.tools);
    assert_eq!(base.keyrings, fixture.base.keyrings);
    assert_eq!(base.rows, fixture.base.rows);
    assert_eq!(
        steps.iter().map(|s| s.name).collect::<Vec<_>>(),
        [
            "create verified stopped view",
            "inspect verified stopped view",
            EXPORT,
            CREATE,
            PRE,
            START,
            POST,
            APT_STEP,
            PREPARE,
            QUERY_STEP,
            "remove container",
            "remove container",
            "remove image",
        ]
    );
    assert_eq!(
        &steps[0].args[3..],
        os(&["--pull=never", "--network=none", &image_id()])
    );
    assert_eq!(steps[2].args, os(&["export", VIEW]));
    let create = &steps[3].args;
    assert_eq!(
        &create[3..],
        os(&[
            "--pull=never",
            "--network=none",
            "--restart=no",
            "--user=0",
            "--workdir=/",
            "--interactive",
            "--entrypoint",
            "/usr/bin/dash",
            "--env",
            &format!("PATH={REVIEWED_PATH}"),
            "--env",
            "LC_ALL=C",
            "--env",
            "DEBIAN_FRONTEND=noninteractive",
            &image_id(),
            "-c",
            "IFS= read -r ignored",
        ])
    );
    assert_eq!(steps[5].args, os(&["start", VERIFIER]));
    let scrub = [
        VERIFIER,
        "/usr/bin/env",
        "-i",
        &format!("PATH={REVIEWED_PATH}"),
        "LC_ALL=C",
        "DEBIAN_FRONTEND=noninteractive",
    ];
    assert_eq!(&steps[7].args[1..7], os(&scrub));
    assert_eq!(&steps[7].args[7..], os(&["/usr/bin/apt-config", "dump"]));
    assert_eq!(&steps[8].args[1..7], os(&scrub));
    assert_eq!(
        &steps[8].args[7..],
        os(&["/usr/bin/mktemp", "-d", "/tmp/ironafs-query.XXXXXXXXXX"])
    );
    assert!(steps[7..=9].iter().all(|step| step.secret));
    assert_eq!(steps[9].stdin.as_deref(), Some(STATUS_BYTES.as_bytes()));
    assert_eq!(&steps[9].args[..2], os(&["exec", "-i"]));
    assert_eq!(&steps[9].args[2..8], os(&scrub));
    assert_eq!(
        &steps[9].args[8..],
        os(&[
            "TMPDIR=/tmp/ironafs-query.Abc123xyz9",
            "/usr/bin/dash",
            "-c",
            QUERY,
            "query",
            "/usr/bin/cat",
            "/usr/bin/rm",
            "/usr/bin/dpkg-query",
        ])
    );
    assert_base_inventory_rows(&frame);
    assert!(!frame.contains("private-dump-fixture") && !frame.contains("Abc123xyz9"));
}

#[track_caller]
fn assert_base_inventory_rows(frame: &str) {
    assert_eq!(frame.matches("\nbase_package=").count(), 78);
    assert_eq!(frame.matches("\nbase_tool=").count(), 17);
    assert_eq!(frame.matches("\nbase_keyring=").count(), 35);
    assert!(frame.contains(&format!(
        "base_tool=sh usr/bin/dash {}\n",
        hash(b"executable fixture sh")
    )));
    assert!(frame.contains("base_keyring=etc/apt/trusted.gpg absent\n"));
    assert!(frame.contains("base_keyring=etc/apt/keyrings directory\n"));
    assert!(
        frame.contains("base_keyring=usr/share/keyrings/fixture-0.pgp symlink fixture-1.pgp\n")
    );
    assert!(frame.contains(&format!(
        "base_keyring=usr/share/keyrings/fixture-1.pgp file {}\n",
        hash(b"synthetic keyring usr/share/keyrings/fixture-1.pgp")
    )));
    assert!(frame.contains("base_package=sqv amd64 1.3.0-3+b2 install ok installed\n"));
}

#[test]
fn stopped_view_identity_and_export_capture_fail_before_create() {
    let fixture = Fixture::new();
    let wrong_view = stopped_json(&format!("sha256:{VIEW}"));
    let mut dirty = ok(&fixture.bytes());
    dirty.stderr = b"export warning".to_vec();
    let mut unsuccessful = failed(1, b"");
    unsuccessful.stdout = fixture.bytes();
    let mut short = fixture.bytes();
    short.truncate(short.len() - 512);
    for (label, step, changed, expected) in [
        (
            "wrong-view",
            "inspect verified stopped view",
            ok(wrong_view.as_bytes()),
            Refusal::Reject("container image"),
        ),
        (
            "short-export",
            EXPORT,
            ok(&short),
            Refusal::Missing("base export"),
        ),
        (
            "dirty-export",
            EXPORT,
            dirty,
            Refusal::Missing("base export"),
        ),
        (
            "failed-export",
            EXPORT,
            unsuccessful,
            Refusal::Missing("base export"),
        ),
    ] {
        refusal(label, &fixture, &[(step, changed)], expected, step, 1);
    }
}

#[test]
fn stopped_export_refuses_unselected_hardlinks_and_unknown_kinds() {
    for (label, kind, path, target) in [
        ("global-link-before", b'1', "aaa-original", "zzz-original"),
        ("global-link-after", b'1', "zzz-original", "aaa-original"),
        ("protected-link-before", b'1', "aaa-shadow", "usr/bin/cp"),
        ("protected-link-after", b'1', "zzz-shadow", "usr/bin/cp"),
        ("ancestor-link-before", b'1', "aaa-shadow", "usr/bin"),
        ("ancestor-link-after", b'1', "zzz-shadow", "usr/bin"),
        ("device-before", b'3', "aaa-device", ""),
        ("fifo-after", b'6', "zzz-fifo", ""),
    ] {
        let mut fixture = Fixture::new();
        fixture
            .files
            .insert("aaa-original".to_owned(), node(b'0', "unselected"));
        fixture
            .files
            .insert("zzz-original".to_owned(), node(b'0', "unselected"));
        fixture.files.insert(
            path.to_owned(),
            Member {
                kind,
                ..link(target)
            },
        );
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base export"),
            EXPORT,
            1,
        );
    }
}

#[test]
fn stopped_export_checks_executable_file_and_each_mode_bit() {
    for (label, path, mode) in [
        ("tool-owner-execute", "usr/bin/cp", 0o655),
        ("tool-setuid", "usr/bin/cp", 0o4755),
        ("tool-setgid", "usr/bin/cp", 0o2755),
        ("tool-group-write", "usr/bin/cp", 0o775),
        ("tool-other-write", "usr/bin/cp", 0o757),
        ("helper-owner-execute", "usr/bin/cat", 0o655),
        ("helper-setuid", "usr/bin/cat", 0o4755),
        ("helper-setgid", "usr/bin/cat", 0o2755),
        ("helper-group-write", "usr/bin/cat", 0o775),
        ("helper-other-write", "usr/bin/cat", 0o757),
    ] {
        let mut fixture = Fixture::new();
        fixture.files.get_mut(path).unwrap().mode = mode;
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base tool executable"),
            EXPORT,
            1,
        );
    }
    for (label, role, member, reason) in [
        ("missing-tool", "cp", None, "base tool"),
        ("missing-helper", "cat", None, "base tool"),
        (
            "wrong-tool-kind",
            "cp",
            Some(node(b'5', "")),
            "base tool executable",
        ),
        (
            "empty-tool",
            "cp",
            Some(node(b'0', "")),
            "base tool executable",
        ),
        (
            "wrong-tool-hash",
            "cp",
            Some(node(b'0', "wrong")),
            "base tool digest",
        ),
        (
            "wrong-helper-hash",
            "cat",
            Some(node(b'0', "wrong")),
            "base tool digest",
        ),
    ] {
        let mut fixture = Fixture::new();
        let tool = fixture.base.tools.get_mut(role).unwrap();
        if label == "empty-tool" {
            tool.digest = hash(b"");
        }
        if let Some(member) = member {
            fixture.files.insert(tool.path.clone(), member);
        } else {
            fixture.files.remove(&tool.path);
        }
        refusal(label, &fixture, &[], Refusal::Reject(reason), EXPORT, 1);
    }
    let mut fixture = Fixture::new();
    fixture.files.get_mut("usr/bin/cp").unwrap().mode |= 0o1000;
    let (result, _, _) = replay("tool-sticky", &fixture, script(&fixture, &[]));
    assert_eq!(result.unwrap().tools, fixture.base.tools);
}

#[test]
fn stopped_export_compares_all_keyring_records() {
    for (label, role, member, reason) in [
        (
            "keyring-extra",
            "etc/apt/keyrings/.hidden",
            Some(node(b'0', "extra")),
            "base keyring inventory",
        ),
        (
            "keyring-absence",
            "etc/apt/trusted.gpg",
            Some(node(b'0', "extra")),
            "base keyrings",
        ),
        ("keyring-root", "etc/apt/keyrings", None, "base keyrings"),
    ] {
        let mut fixture = Fixture::new();
        if let Some(member) = member {
            fixture.files.insert(role.to_owned(), member);
        } else {
            fixture.files.remove(role);
        }
        refusal(label, &fixture, &[], Refusal::Reject(reason), EXPORT, 1);
    }
    for (label, wrong_link) in [
        ("keyring-file-digest", false),
        ("keyring-link-target", true),
    ] {
        let mut fixture = Fixture::new();
        let path = fixture
            .base
            .keyrings
            .iter()
            .find_map(|(path, entry)| match entry {
                base::Entry::Symlink(_) if wrong_link => Some(path.clone()),
                base::Entry::File(_) if !wrong_link => Some(path.clone()),
                _ => None,
            })
            .unwrap();
        if wrong_link {
            let old = &fixture.files.get(&path).unwrap().target;
            let different = fixture
                .base
                .keyrings
                .iter()
                .find_map(|(path, value)| {
                    path.strip_prefix("usr/share/keyrings/")
                        .filter(|leaf| matches!(value, base::Entry::File(_)) && *leaf != old)
                })
                .unwrap();
            fixture.files.insert(path, link(different));
        } else {
            fixture.files.insert(path, node(b'0', "changed keyring"));
        }
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base keyrings"),
            EXPORT,
            1,
        );
    }
}

#[test]
fn stopped_export_compares_status_and_pending_records() {
    for (label, role, member, reason) in [
        ("status-missing", "var/lib/dpkg/status", None, "base status"),
        (
            "status-kind",
            "var/lib/dpkg/status",
            Some(node(b'5', "")),
            "base status",
        ),
        (
            "status-size",
            "var/lib/dpkg/status",
            Some(node(b'0', "short")),
            "base status",
        ),
        (
            "status-digest",
            "var/lib/dpkg/status",
            Some(node(b'0', "x".repeat(STATUS_BYTES.len()))),
            "base status",
        ),
        (
            "updates-kind",
            "var/lib/dpkg/updates",
            Some(node(b'0', "")),
            "base pending inventory",
        ),
        (
            "updates-hidden",
            "var/lib/dpkg/updates/.hidden",
            Some(node(b'0', "")),
            "base pending inventory",
        ),
        (
            "triggers-extra",
            "var/lib/dpkg/triggers/.hidden",
            Some(node(b'0', "")),
            "base pending inventory",
        ),
        (
            "triggers-missing",
            "var/lib/dpkg/triggers/File",
            None,
            "base pending inventory",
        ),
        (
            "triggers-size",
            "var/lib/dpkg/triggers/ldconfig",
            Some(node(b'0', "")),
            "base pending inventory",
        ),
        (
            "unincorp-kind",
            "var/lib/dpkg/triggers/Unincorp",
            Some(node(b'5', "")),
            "base pending inventory",
        ),
        (
            "unincorp-size",
            "var/lib/dpkg/triggers/Unincorp",
            Some(node(b'0', "x")),
            "base pending inventory",
        ),
        (
            "preload-override",
            "etc/ld.so.preload",
            Some(node(b'0', "extra")),
            "base verifier filesystem",
        ),
        (
            "tmp-kind",
            "tmp",
            Some(node(b'0', "")),
            "base verifier filesystem",
        ),
    ] {
        let mut fixture = Fixture::new();
        // Make the hash agree in the two size-only controls so the size
        // check is the only check that can reject these regular members.
        if label == "status-size" {
            fixture.base.status.digest = Some(hash(b"short"));
        }
        if label == "unincorp-size" {
            fixture
                .base
                .pending
                .get_mut(role)
                .unwrap()
                .as_mut()
                .unwrap()
                .digest = Some(hash(b"x"));
        }
        if let Some(member) = member {
            fixture.files.insert(role.to_owned(), member);
        } else {
            fixture.files.remove(role);
        }
        refusal(label, &fixture, &[], Refusal::Reject(reason), EXPORT, 1);
    }
}

#[test]
fn stopped_export_checks_apt_roots_ancestors_and_exact_inventory() {
    for (label, member, entry, reason) in [
        (
            "apt-hidden",
            "etc/apt/apt.conf.d/.hidden",
            Some(node(b'0', "extra")),
            "base APT inventory",
        ),
        (
            "apt-replaced",
            "etc/apt/apt.conf.d/90fixture",
            Some(node(b'0', "changed")),
            "base APT input",
        ),
        (
            "apt-file-missing",
            "etc/apt/apt.conf.d/90fixture",
            None,
            "base APT input",
        ),
        (
            "apt-link",
            "etc/apt/apt.conf.d/90fixture",
            Some(link("other")),
            "base export",
        ),
        (
            "apt-ancestor-link",
            "etc/apt",
            Some(link("other")),
            "base export",
        ),
        (
            "apt-config-appears",
            "etc/apt/apt.conf",
            Some(node(b'0', "")),
            "base APT input",
        ),
    ] {
        let mut fixture = Fixture::new();
        if let Some(entry) = entry {
            fixture.files.insert(member.to_owned(), entry);
        } else {
            fixture.files.remove(member);
        }
        refusal(label, &fixture, &[], Refusal::Reject(reason), EXPORT, 1);
    }
    let mut fixture = Fixture::new();
    fixture
        .base
        .apt
        .insert("unrecorded/absent".to_owned(), base::Entry::Absent);
    refusal(
        "apt-absent-without-ancestor",
        &fixture,
        &[],
        Refusal::Reject("base APT ancestor"),
        EXPORT,
        1,
    );
}

fn apt_input(fixture: &mut Fixture, name: &str, data: &str) {
    fixture
        .base
        .apt
        .insert(name.to_owned(), base::Entry::File(hash(data.as_bytes())));
    fixture.files.insert(name.to_owned(), node(b'0', data));
}

#[test]
fn stopped_export_checks_apt_includes_before_apt_exec() {
    const FRAGMENT: &str = "etc/apt/apt.conf.d/90fixture";
    for (label, data) in [
        ("unknown-include", "#include \"/etc/apt/other\";"),
        ("relative-include", "#include \"other\";"),
        (
            "include-cycle",
            "#include \"/etc/apt/apt.conf.d/90fixture\";",
        ),
        ("include-directory", "#include \"/etc/apt/apt.conf.d/\";"),
        ("apt-clear-main", "#clear Dir::Etc::main;"),
        ("apt-redirect-main", "Dir::Etc::main \"/etc/other\";"),
        ("apt-redirect-root", "RootDir \"/other\";"),
        ("apt-redirect-dir", "Dir \"/other\";"),
        ("apt-field-nul", "Acquire::Retries \"0\";\0"),
        ("apt-unclosed-comment", "/*"),
        ("apt-unclosed-string", "Acquire::Retries \"0"),
        (
            "apt-malformed-directive",
            "#include\"/etc/apt/fixture-include\";",
        ),
        ("apt-unknown-directive", "#unknown x;"),
    ] {
        let mut fixture = Fixture::new();
        apt_input(&mut fixture, FRAGMENT, data);
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base APT configuration input"),
            EXPORT,
            1,
        );
    }
    let mut fixture = Fixture::new();
    apt_input(
        &mut fixture,
        FRAGMENT,
        "# reviewed fragment\n#include \"/etc/apt/fixture-include\";",
    );
    apt_input(
        &mut fixture,
        "etc/apt/fixture-include",
        "Dir::Cache::pkgcache \"\"; // /etc/apt\n",
    );
    let (result, _, _) = replay("apt-reviewed-include", &fixture, script(&fixture, &[]));
    assert!(result.is_ok());
}

#[test]
fn stopped_export_binds_actual_cp_helper_and_https_lookup() {
    use base::Entry as Want;
    for (label, role, path) in [
        ("cp-selects-other", "cp", "usr/bin/cp"),
        ("helper-selects-other", "cat", "usr/bin/cat"),
        (
            "https-selects-other",
            "apt-https",
            "usr/lib/apt/methods/http",
        ),
    ] {
        let mut fixture = Fixture::new();
        let tool = fixture.base.tools.get_mut(role).unwrap();
        let original = fixture.files.remove(path).unwrap();
        tool.path = format!("{path}.approved");
        fixture.files.insert(tool.path.clone(), original);
        fixture
            .base
            .lookups
            .insert(path.to_owned(), Want::File(hash(b"other resolved program")));
        fixture
            .files
            .insert(path.to_owned(), node(b'0', "other resolved program"));
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base command selection"),
            EXPORT,
            1,
        );
    }
    let mut fixture = Fixture::new();
    fixture.base.lookups.remove("usr/sbin/cat");
    refusal(
        "helper-absence-unreviewed",
        &fixture,
        &[],
        Refusal::Reject("base lookup resolution"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    fixture
        .files
        .insert("usr/sbin/cat".to_owned(), node(b'0', "unexpected shadow"));
    refusal(
        "helper-shadow",
        &fixture,
        &[],
        Refusal::Reject("base lookup"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    fixture
        .files
        .insert("usr/lib/apt/methods/https".to_owned(), link("other"));
    refusal(
        "unexpected-method-link",
        &fixture,
        &[],
        Refusal::Reject("base lookup"),
        EXPORT,
        1,
    );
}

fn https_link(fixture: &mut Fixture, path: &str, target: &str) {
    let path = format!("usr/lib/apt/methods/{path}");
    fixture.files.insert(path.clone(), link(target));
    fixture
        .base
        .lookups
        .insert(path, base::Entry::Symlink(target.to_owned()));
}

#[test]
fn stopped_export_resolves_reviewed_relative_links_only() {
    let mut fixture = Fixture::new();
    https_link(&mut fixture, "https", "other");
    fixture
        .base
        .lookups
        .insert("usr/lib/apt/methods/other".to_owned(), base::Entry::Absent);
    refusal(
        "dangling-method",
        &fixture,
        &[],
        Refusal::Reject("base lookup target"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    https_link(&mut fixture, "https", "../../../../../usr/bin/cp");
    refusal(
        "method-link-escapes-root",
        &fixture,
        &[],
        Refusal::Reject("base lookup resolution"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    https_link(&mut fixture, "https", "https");
    refusal(
        "method-link-cycle",
        &fixture,
        &[],
        Refusal::Reject("base lookup link limit"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    https_link(&mut fixture, "https", "step0");
    for index in 0..15 {
        let target = if index == 14 {
            "http".to_owned()
        } else {
            format!("step{}", index + 1)
        };
        https_link(&mut fixture, &format!("step{index}"), &target);
    }
    let (result, _, _) = replay("method-sixteen-links", &fixture, script(&fixture, &[]));
    assert!(result.is_ok());
    https_link(&mut fixture, "step14", "step15");
    https_link(&mut fixture, "step15", "http");
    refusal(
        "method-seventeen-links",
        &fixture,
        &[],
        Refusal::Reject("base lookup link limit"),
        EXPORT,
        1,
    );
}

#[test]
fn verifier_accepts_omitted_null_and_empty_tmpfs() {
    let image = image_id();
    for (phase, running) in [(PRE, false), (POST, true)] {
        let valid = verifier_json(&image, running);
        for (label, binds) in [
            ("omitted", r#""Binds":null"#),
            ("null", r#""Binds":null,"Tmpfs":null"#),
            ("empty", r#""Binds":[],"Tmpfs":{}"#),
        ] {
            let mut run = FakeRun::strict();
            let output = valid.replacen(r#""Binds":null"#, binds, 1);
            run.script(phase, ok(output.as_bytes()));
            assert_eq!(
                inspect_verifier(
                    &mut run,
                    VERIFIER,
                    &image,
                    "/usr/bin/dash",
                    running,
                    |_, _, _| { panic!("a clean inspect reported a mismatch") }
                ),
                Ok(()),
                "{phase}, {label}"
            );
        }
    }
}

#[test]
fn verifier_refuses_modified_isolation_before_and_after_start() {
    let fixture = Fixture::new();
    let image = image_id();
    for (phase, running) in [(PRE, false), (POST, true)] {
        let valid = verifier_json(&image, running);
        let state = if running {
            r#""Status":"running""#
        } else {
            r#""Status":"created""#
        };
        let running_flag = if running {
            r#""Running":true"#
        } else {
            r#""Running":false"#
        };
        let wrong_flag = if running {
            r#""Running":false"#
        } else {
            r#""Running":true"#
        };
        verifier_changes(
            &fixture,
            phase,
            running,
            &valid,
            &[
                ("verifier-id", VERIFIER, VIEW, "verifier identity"),
                (
                    "verifier-image",
                    image.as_str(),
                    "sha256:other",
                    "verifier identity",
                ),
                (
                    "verifier-state",
                    state,
                    r#""Status":"exited""#,
                    "verifier isolation",
                ),
                (
                    "verifier-running",
                    running_flag,
                    wrong_flag,
                    "verifier isolation",
                ),
                (
                    "verifier-network",
                    r#""NetworkMode":"none""#,
                    r#""NetworkMode":"bridge""#,
                    "verifier isolation",
                ),
                (
                    "verifier-mounts",
                    r#""Mounts":[]"#,
                    r#""Mounts":[{}]"#,
                    "verifier isolation",
                ),
                (
                    "verifier-binds",
                    r#""Binds":null"#,
                    r#""Binds":["/bad"]"#,
                    "verifier isolation",
                ),
                (
                    "verifier-tmpfs",
                    r#""Binds":null"#,
                    r#""Binds":null,"Tmpfs":{"/bad":""}"#,
                    "verifier isolation",
                ),
                (
                    "verifier-restart",
                    r#""Name":"no""#,
                    r#""Name":"always""#,
                    "verifier isolation",
                ),
                (
                    "verifier-retries",
                    r#""MaximumRetryCount":0"#,
                    r#""MaximumRetryCount":1"#,
                    "verifier isolation",
                ),
                (
                    "verifier-remove",
                    r#""AutoRemove":false"#,
                    r#""AutoRemove":true"#,
                    "verifier isolation",
                ),
            ],
        );
    }
}

#[test]
fn verifier_requires_well_formed_host_config_before_and_after_start() {
    let fixture = Fixture::new();
    let image = image_id();
    let host = r#""HostConfig":{"NetworkMode":"none","Binds":null,"RestartPolicy":{"Name":"no","MaximumRetryCount":0},"AutoRemove":false},"#;
    for (phase, running) in [(PRE, false), (POST, true)] {
        verifier_changes(
            &fixture,
            phase,
            running,
            &verifier_json(&image, running),
            &[
                (
                    "verifier-missing-binds",
                    r#""Binds":null,"#,
                    "",
                    "verifier isolation",
                ),
                (
                    "verifier-malformed-binds",
                    r#""Binds":null"#,
                    r#""Binds":{}"#,
                    "verifier isolation",
                ),
                (
                    "verifier-host-config",
                    host,
                    r#""HostConfig":null,"#,
                    "verifier isolation",
                ),
                (
                    "verifier-missing-host-config",
                    host,
                    "",
                    "verifier isolation",
                ),
                (
                    "verifier-tmpfs-list",
                    r#""Binds":null"#,
                    r#""Binds":null,"Tmpfs":[]"#,
                    "verifier isolation",
                ),
                (
                    "verifier-tmpfs-scalar",
                    r#""Binds":null"#,
                    r#""Binds":null,"Tmpfs":false"#,
                    "verifier isolation",
                ),
                (
                    "verifier-missing-restart",
                    r#""RestartPolicy":{"Name":"no","MaximumRetryCount":0},"#,
                    "",
                    "verifier isolation",
                ),
                (
                    "verifier-malformed-restart",
                    r#""RestartPolicy":{"Name":"no","MaximumRetryCount":0}"#,
                    r#""RestartPolicy":[]"#,
                    "verifier isolation",
                ),
                (
                    "verifier-missing-remove",
                    r#","AutoRemove":false"#,
                    "",
                    "verifier isolation",
                ),
                (
                    "verifier-malformed-remove",
                    r#""AutoRemove":false"#,
                    r#""AutoRemove":0"#,
                    "verifier isolation",
                ),
            ],
        );
    }
}

#[test]
fn verifier_diagnostic_lists_all_failed_stopped_predicates_in_order() {
    all_failed_verifier_predicates(false);
}

#[test]
fn verifier_diagnostic_lists_all_failed_running_predicates_in_order() {
    all_failed_verifier_predicates(true);
}

#[track_caller]
fn all_failed_verifier_predicates(running: bool) {
    let (phase, stage) = if running {
        (POST, "running")
    } else {
        (PRE, "stopped")
    };
    let inspect = verifier_json(&image_id(), running)
        .replace(
            r#""Path":"/usr/bin/dash""#,
            r#""Path":"fixture-untrusted-path""#,
        )
        .replace(
            r#""Args":["-c","IFS= read -r ignored"]"#,
            r#""Args":["-c",null]"#,
        )
        .replace(
            r#""Entrypoint":["/usr/bin/dash"]"#,
            r#""Entrypoint":[false]"#,
        )
        .replace(
            r#""Cmd":["-c","IFS= read -r ignored"]"#,
            r#""Cmd":["-c",0]"#,
        )
        .replace(r#""User":"0""#, r#""User":"fixture-untrusted-user""#)
        .replace(
            r#""WorkingDir":"/""#,
            r#""WorkingDir":"fixture-untrusted-workdir""#,
        )
        .replace(r#""OpenStdin":true"#, r#""OpenStdin":false"#)
        .replace(r#""StdinOnce":true"#, r#""StdinOnce":false"#)
        .replace(r#""Tty":false"#, r#""Tty":true"#)
        .replace(&verifier_env_fixture(), r#"["fixture-untrusted-env"]"#);
    assert_verifier_diagnostic(
        &format!("pid1-all-{stage}"),
        phase,
        ok(inspect.as_bytes()),
        Refusal::Reject("verifier configuration"),
        Some(&format!(
            "{stage} Path,Args,Entrypoint,Cmd,User,WorkingDir,OpenStdin,StdinOnce,Tty,Env.count,Env.PATH,Env.LC_ALL,Env.DEBIAN_FRONTEND"
        )),
        (!running).then_some("false"),
    );
}

#[test]
fn verifier_diagnostic_classifies_only_stopped_stdin_once() {
    for (name, member, shape) in [
        ("false", r#""StdinOnce":false,"#, "false"),
        ("absent", "", "absent"),
        ("null", r#""StdinOnce":null,"#, "null"),
        (
            "marked-string",
            r#""StdinOnce":"fixture-untrusted","#,
            "other-type",
        ),
        ("string-false", r#""StdinOnce":"false","#, "other-type"),
        ("string-true", r#""StdinOnce":"true","#, "other-type"),
        ("number-zero", r#""StdinOnce":0,"#, "other-type"),
        (
            "marked-array",
            r#""StdinOnce":["fixture-untrusted"],"#,
            "other-type",
        ),
        (
            "marked-object",
            r#""StdinOnce":{"fixture-untrusted":"fixture-untrusted"},"#,
            "other-type",
        ),
    ] {
        for (phase, running, mismatch) in [
            (PRE, false, "stopped StdinOnce"),
            (POST, true, "running StdinOnce"),
        ] {
            let valid = verifier_json(&image_id(), running);
            let inspect = valid.replace(r#""StdinOnce":true,"#, member);
            assert_ne!(valid, inspect, "{name}");
            assert_verifier_diagnostic(
                &format!("{name}-{running}"),
                phase,
                ok(inspect.as_bytes()),
                Refusal::Reject("verifier configuration"),
                Some(mismatch),
                (!running).then_some(shape),
            );
        }
    }
}

#[test]
fn verifier_diagnostic_distinguishes_config_env_and_membership_failures() {
    let valid = verifier_json(&image_id(), false);
    let env = verifier_env_fixture();
    let (_, rest) = valid.split_once(r#""Config":"#).unwrap();
    let (config, _) = rest.split_once(r#","Path":"#).unwrap();
    let config_member = format!(r#""Config":{config},"#);
    let env_member = format!(r#","Env":{env}"#);
    for (name, inspect, expected) in [
        (
            "missing-config",
            valid.replace(&config_member, r#""StdinOnce":false,"#),
            "stopped Config",
        ),
        (
            "null-config",
            valid.replace(&config_member, r#""Config":null,"StdinOnce":false,"#),
            "stopped Config",
        ),
        (
            "invalid-config",
            valid
                .replace(
                    &config_member,
                    r#""Config":["fixture-untrusted"],"StdinOnce":false,"#,
                )
                .replace(r#""Path":"/usr/bin/dash""#, r#""Path":null"#),
            "stopped Path,Config",
        ),
        (
            "wrong-user",
            valid.replace(r#""User":"0""#, r#""User":"fixture-untrusted""#),
            "stopped User",
        ),
        ("missing-env", valid.replace(&env_member, ""), "stopped Env"),
        ("invalid-env", valid.replace(&env, "false"), "stopped Env"),
        (
            "extra-env-row",
            valid.replace(&env, &env.replace(']', r#","fixture-untrusted-extra"]"#)),
            "stopped Env.count",
        ),
        (
            "wrong-env-row",
            valid.replace(r#""LC_ALL=C""#, r#""LC_ALL=fixture-untrusted""#),
            "stopped Env.LC_ALL",
        ),
        (
            "non-string-env-row",
            valid.replace(r#""LC_ALL=C""#, "null"),
            "stopped Env.LC_ALL",
        ),
        (
            "duplicate-env-row",
            valid.replace(r#""LC_ALL=C""#, r#""DEBIAN_FRONTEND=noninteractive""#),
            "stopped Env.LC_ALL",
        ),
    ] {
        assert_ne!(valid, inspect, "{name}");
        assert_verifier_diagnostic(
            name,
            PRE,
            ok(inspect.as_bytes()),
            Refusal::Reject("verifier configuration"),
            Some(expected),
            None,
        );
    }
}

#[test]
fn verifier_diagnostic_is_absent_on_earlier_inspection_refusals() {
    for (phase, running) in [(PRE, false), (POST, true)] {
        let image = image_id();
        let wrong_config = verifier_json(&image, running)
            .replace(r#""StdinOnce":true"#, r#""StdinOnce":"fixture-untrusted""#);
        for (name, inspect, refusal) in [
            ("bad-json", ok(b"{"), Refusal::Reject(phase)),
            (
                "duplicate-stdin-once",
                ok(wrong_config
                    .replace(r#""StdinOnce":"#, r#""StdinOnce":true,"StdinOnce":"#)
                    .as_bytes()),
                Refusal::Reject(phase),
            ),
            (
                "wrong-id",
                ok(wrong_config.replace(VERIFIER, VIEW).as_bytes()),
                Refusal::Reject("verifier identity"),
            ),
            (
                "wrong-image",
                ok(wrong_config.replace(&image, VIEW).as_bytes()),
                Refusal::Reject("verifier identity"),
            ),
            (
                "wrong-isolation",
                ok(wrong_config
                    .replace(r#""NetworkMode":"none""#, r#""NetworkMode":"bridge""#)
                    .as_bytes()),
                Refusal::Reject("verifier isolation"),
            ),
        ] {
            assert_verifier_diagnostic(
                &format!("{name}-{running}"),
                phase,
                inspect,
                refusal,
                None,
                None,
            );
        }
    }
    assert_verifier_diagnostic(
        "unsuccessful-stopped-inspect",
        PRE,
        failed(1, b"fixture inspect error"),
        Refusal::Missing(PRE),
        None,
        None,
    );
}

#[test]
fn verifier_diagnostic_is_absent_with_the_expected_environment_in_any_order() {
    let fixture = Fixture::new();
    let image = image_id();
    let env = verifier_env_fixture();
    let reordered =
        format!(r#"["LC_ALL=C","DEBIAN_FRONTEND=noninteractive","PATH={REVIEWED_PATH}"]"#);
    let changed = [(PRE, false), (POST, true)].map(|(phase, running)| {
        (
            phase,
            ok(verifier_json(&image, running)
                .replace(&env, &reordered)
                .as_bytes()),
        )
    });
    let (result, _, frame) = replay("pid1-reordered-env", &fixture, script(&fixture, &changed));
    assert_eq!(result.map(|_| ()), Ok(()));
    assert!(frame.contains("base_verifier=checked stopped then running\n"));
    assert_verifier_rows("pid1-reordered-env", &frame, None, None);
}

fn verifier_env_fixture() -> String {
    format!(r#"["PATH={REVIEWED_PATH}","LC_ALL=C","DEBIAN_FRONTEND=noninteractive"]"#)
}

#[test]
fn verifier_diagnostic_stops_on_first_report_failure() {
    assert_verifier_report_failure("pid1-first-report-failure", true);
}

#[test]
fn verifier_diagnostic_propagates_second_report_failure() {
    assert_verifier_report_failure("pid1-second-report-failure", false);
}

#[track_caller]
fn assert_verifier_report_failure(name: &str, closed: bool) {
    let image = image_id();
    let value = verifier_json(&image, false).replace(r#""StdinOnce":true"#, r#""StdinOnce":false"#);
    let mut reports = Vec::new();
    let mut run = FakeRun::strict();
    run.script(PRE, ok(value.as_bytes()));
    let ((), frame) = trace_evidence(name, Engine::Docker, run, |trace| {
        if closed {
            assert_eq!(
                trace.output.note_sanitized("invalid-key", "fixture"),
                Err(missing("invalid evidence record"))
            );
        }
        // Independently replay the inspect so its ordinary command note
        // cannot mask a failure writing the configuration record.
        let result = inspect_verifier(
            &mut trace.run,
            VERIFIER,
            &image,
            "/usr/bin/dash",
            false,
            |_, key, diagnostic| {
                reports.push(format!("{key}={diagnostic}"));
                if !closed && reports.len() == 2 {
                    // Close the recorder at the second-write seam.
                    assert_eq!(
                        trace.output.note_sanitized("invalid-key", "fixture"),
                        Err(missing("invalid evidence record"))
                    );
                }
                input_note(&mut trace.output, key, diagnostic)
            },
        );
        assert_eq!(result, Err(Refusal::Missing("identity evidence")));
        assert_eq!(trace.run.names(), [PRE]);
        assert_eq!(
            trace.output.finish(Decision::Qualify),
            Err(missing("evidence closed"))
        );
    });
    let mut expected = vec!["base_verifier_config_mismatch=stopped StdinOnce"];
    if !closed {
        expected.push("base_verifier_stdin_once=false");
    }
    assert_eq!(reports, expected);
    assert!(frame.starts_with("evidence-begin "));
    assert_eq!(
        frame.lines().skip(1).collect::<Vec<_>>(),
        (!closed)
            .then_some("base_verifier_config_mismatch=stopped StdinOnce")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[track_caller]
fn assert_verifier_diagnostic(
    name: &str,
    phase: &'static str,
    inspect: Ran,
    expected: Refusal,
    mismatch: Option<&str>,
    classification: Option<&str>,
) {
    let frame = refusal(
        name,
        &Fixture::new(),
        &[(phase, inspect)],
        expected,
        phase,
        2,
    );
    assert_verifier_rows(name, &frame, mismatch, classification);
    assert_eq!(
        frame.contains("command=\"start base verifier\""),
        phase == POST,
        "{name}"
    );
    assert!(
        !frame.contains("command=\"read effective APT selectors\""),
        "{name}"
    );
    assert!(!frame.contains("fixture-untrusted"), "{name}");
}

#[track_caller]
pub(in crate::cell::measurement::first_push) fn assert_verifier_rows(
    name: &str,
    frame: &str,
    mismatch: Option<&str>,
    classification: Option<&str>,
) {
    let rows: Vec<_> = frame
        .lines()
        .filter(|line| {
            line.starts_with("base_verifier_config_mismatch=")
                || line.starts_with("base_verifier_stdin_once=")
        })
        .collect();
    let expected: Vec<_> = mismatch
        .map(|value| format!("base_verifier_config_mismatch={value}"))
        .into_iter()
        .chain(classification.map(|value| format!("base_verifier_stdin_once={value}")))
        .collect();
    assert_eq!(rows, expected, "{name}");
}

#[test]
fn verifier_refuses_modified_pid1_before_and_after_start() {
    let fixture = Fixture::new();
    let image = image_id();
    for (phase, running) in [(PRE, false), (POST, true)] {
        let valid = verifier_json(&image, running);
        verifier_changes(
            &fixture,
            phase,
            running,
            &valid,
            &[
                (
                    "verifier-missing-config",
                    r#""Config":"#,
                    r#""OtherConfig":"#,
                    "verifier configuration",
                ),
                (
                    "verifier-path",
                    r#""Path":"/usr/bin/dash""#,
                    r#""Path":"/usr/bin/sleep""#,
                    "verifier configuration",
                ),
                (
                    "verifier-args",
                    r#""Args":["-c","IFS= read -r ignored"]"#,
                    r#""Args":["-c","sleep infinity"]"#,
                    "verifier configuration",
                ),
                (
                    "verifier-entrypoint",
                    r#""Entrypoint":["/usr/bin/dash"]"#,
                    r#""Entrypoint":["/usr/bin/sleep"]"#,
                    "verifier configuration",
                ),
                (
                    "verifier-cmd",
                    r#""Cmd":["-c","IFS= read -r ignored"]"#,
                    r#""Cmd":["-c","sleep infinity"]"#,
                    "verifier configuration",
                ),
                (
                    "verifier-user",
                    r#""User":"0""#,
                    r#""User":"1000""#,
                    "verifier configuration",
                ),
                (
                    "verifier-workdir",
                    r#""WorkingDir":"/""#,
                    r#""WorkingDir":"/tmp""#,
                    "verifier configuration",
                ),
                (
                    "verifier-stdin",
                    r#""OpenStdin":true"#,
                    r#""OpenStdin":false"#,
                    "verifier configuration",
                ),
                (
                    "verifier-stdin-once",
                    r#""StdinOnce":true"#,
                    r#""StdinOnce":false"#,
                    "verifier configuration",
                ),
                (
                    "verifier-tty",
                    r#""Tty":false"#,
                    r#""Tty":true"#,
                    "verifier configuration",
                ),
                (
                    "verifier-env",
                    r#""LC_ALL=C""#,
                    r#""ENV=/tmp/startup""#,
                    "verifier configuration",
                ),
                (
                    "verifier-env-extra",
                    r#""LC_ALL=C""#,
                    r#""LC_ALL=C","LD_PRELOAD=/tmp/loader""#,
                    "verifier configuration",
                ),
                (
                    "verifier-duplicate",
                    r#""Tty":false"#,
                    r#""Tty":false,"\u0054ty":false"#,
                    phase,
                ),
            ],
        );
    }
}

fn verifier_changes(
    fixture: &Fixture,
    phase: &'static str,
    running: bool,
    valid: &str,
    cases: &[(&str, &str, &str, &'static str)],
) {
    for &(label, from, to, reason) in cases {
        let changed = valid.replacen(from, to, 1);
        assert_ne!(valid, changed, "{label}");
        let pass = if running { "after" } else { "before" };
        refusal(
            &format!("{label}-{pass}"),
            fixture,
            &[(phase, ok(changed.as_bytes()))],
            Refusal::Reject(reason),
            phase,
            2,
        );
    }
}

fn failed_with_output(output: &[u8]) -> Ran {
    Ran {
        stdout: output.to_vec(),
        ..failed(1, b"")
    }
}

#[test]
fn verifier_command_failures_are_cleaned_without_a_later_exec() {
    let fixture = Fixture::new();
    for (label, step, response, reason) in [
        (
            "failed-create",
            CREATE,
            failed(1, b"unavailable"),
            Refusal::Missing(CREATE),
        ),
        (
            "malformed-create",
            CREATE,
            ok(b"bad ID"),
            Refusal::Reject("verifier ID"),
        ),
        (
            "failed-start",
            START,
            failed(1, b"unavailable"),
            Refusal::Missing(START),
        ),
        (
            "failed-apt",
            APT_STEP,
            failed_with_output(APT.as_bytes()),
            Refusal::Reject(APT_STEP),
        ),
        (
            "failed-stage",
            PREPARE,
            failed_with_output(SCRATCH_OUTPUT.as_bytes()),
            Refusal::Reject(PREPARE),
        ),
        (
            "failed-query",
            QUERY_STEP,
            failed_with_output(fixture.query_output().as_bytes()),
            Refusal::Reject(QUERY_STEP),
        ),
    ] {
        refusal(label, &fixture, &[(step, response)], reason, step, 2);
    }
}

#[test]
fn changed_effective_apt_selectors_stop_before_query_staging() {
    let fixture = Fixture::new();
    for (label, dump) in [
        (
            "method-overridden",
            APT.replace("/usr/lib/apt/methods", "/elsewhere"),
        ),
        (
            "method-missing",
            APT.replace("Dir::Bin::Methods \"/usr/lib/apt/methods\";\n", ""),
        ),
        (
            "method-duplicate",
            format!("{APT}dir::bin::methods \"/usr/lib/apt/methods\";\n"),
        ),
        (
            "method-binary-get",
            format!("{APT}Binary::apt-get::Dir::Bin::methods \"/elsewhere\";\n"),
        ),
        (
            "method-binary-helper",
            format!("{APT}Binary::apt-helper::Dir::Bin::methods \"/elsewhere\";\n"),
        ),
        (
            "method-dir-scope",
            format!("{APT}RootDir \"/elsewhere\";\n"),
        ),
        (
            "source-package-cache",
            APT.replace("srcpkgcache \"\"", "srcpkgcache \"/outside/cache.bin\""),
        ),
        (
            "method-bad-main",
            APT.replace("\"apt.conf\"", "\"apt.conf/\""),
        ),
        (
            "method-bad-parts",
            APT.replace("\"apt.conf.d\"", "\"another.d\""),
        ),
        ("method-bad-format", format!("{APT}unparsed\n")),
    ] {
        refusal(
            label,
            &fixture,
            &[(APT_STEP, ok(dump.as_bytes()))],
            Refusal::Reject("base APT selectors"),
            APT_STEP,
            2,
        );
    }
    for (label, output) in [
        ("scratch-no-line", "/tmp/ironafs-query.Abc123xyz9"),
        ("scratch-wrong-prefix", "/other/ironafs-query.Abc123xyz9\n"),
        ("scratch-short-token", "/tmp/ironafs-query.Abc123xyz\n"),
        ("scratch-unsafe-token", "/tmp/ironafs-query.Abc/23xyz9\n"),
        (
            "scratch-extra-line",
            "/tmp/ironafs-query.Abc123xyz9\nsecond-line\n",
        ),
    ] {
        refusal(
            label,
            &fixture,
            &[(PREPARE, ok(output.as_bytes()))],
            Refusal::Reject("base query scratch"),
            PREPARE,
            2,
        );
    }
}

#[test]
fn base_query_requires_clean_bounded_output_with_exact_four_fields() {
    let fixture = Fixture::new();
    let output = fixture.query_output();
    let row = output.lines().next().unwrap();
    let mut dirty = ok(output.as_bytes());
    dirty.stderr = b"diagnostic".to_vec();
    for (label, response, error) in [
        ("query-stderr", dirty, QUERY_STEP),
        (
            "query-over-limit",
            ok(&vec![b'a'; EXEC_LIMIT + 1]),
            QUERY_STEP,
        ),
        ("query-not-utf8", ok(b"\xff\n"), QUERY_STEP),
        (
            "query-no-final-record-separator",
            ok(output.trim_end_matches('\n').as_bytes()),
            "base query row framing",
        ),
        (
            "query-carries-crlf",
            ok(output.replace('\n', "\r\n").as_bytes()),
            "base query row framing",
        ),
        (
            "query-three-fields",
            ok(b"pkg\tamd64\t1\n"),
            "base query rows",
        ),
        (
            "query-five-fields",
            ok(b"pkg\tamd64\t1\tinstall ok installed\textra\n"),
            "base query rows",
        ),
        (
            "query-duplicate",
            ok(format!("{output}{row}\n").as_bytes()),
            "base query rows",
        ),
        (
            "query-missing-row",
            ok(output.split_once('\n').unwrap().1.as_bytes()),
            "base package rows",
        ),
        (
            "query-extra-row",
            ok(format!("{output}extra\tall\t1\tinstall ok installed\n").as_bytes()),
            "base package rows",
        ),
        (
            "query-version",
            ok(output.replacen("1.3.0-3+b2", "1.3.0-3+b1", 1).as_bytes()),
            "base package rows",
        ),
        (
            "query-status",
            ok(output
                .replacen("install ok installed", "deinstall ok config-files", 1)
                .as_bytes()),
            "base package rows",
        ),
        (
            "query-arch",
            ok(output.replacen("sqv\tamd64", "sqv\tarm64", 1).as_bytes()),
            "base package rows",
        ),
    ] {
        refusal(
            label,
            &fixture,
            &[(QUERY_STEP, response)],
            Refusal::Reject(error),
            QUERY_STEP,
            2,
        );
    }
}

#[test]
fn base_query_independently_corroborates_sqv_and_keyring_packages() {
    for (label, name, arch, field) in [
        ("sqv-stale-pin", "sqv", "amd64", "version"),
        (
            "keyring-stale-pin",
            "debian-archive-keyring",
            "all",
            "version",
        ),
        ("sqv-residual-pin", "sqv", "amd64", "status"),
        (
            "keyring-residual-pin",
            "debian-archive-keyring",
            "all",
            "status",
        ),
        (
            "keyring-wrong-architecture",
            "debian-archive-keyring",
            "all",
            "arch",
        ),
    ] {
        let mut fixture = Fixture::new();
        let key = (name.to_owned(), arch.to_owned());
        let (mut version, mut status) = fixture.base.rows.remove(&key).unwrap();
        match field {
            "version" => version = "1".to_owned(),
            "status" => status = "deinstall ok config-files".to_owned(),
            _ => (),
        }
        let arch = if field == "arch" { "amd64" } else { arch };
        fixture
            .base
            .rows
            .insert((name.to_owned(), arch.to_owned()), (version, status));
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base package identities"),
            QUERY_STEP,
            2,
        );
    }
}

#[test]
fn stopped_export_rejects_unavailable_or_malformed_host_hashes() {
    let fixture = Fixture::new();
    for (label, error, refusal) in [
        (
            "hash-missing",
            "missing",
            Refusal::Missing("base host hash"),
        ),
        (
            "hash-malformed",
            "malformed",
            Refusal::Reject("base host hash"),
        ),
    ] {
        let (result, steps, _) =
            replay_with_hash(label, &fixture, script(&fixture, &[]), |bytes| {
                if bytes == b"executable fixture cp" {
                    Err(error)
                } else {
                    Ok(hash(bytes))
                }
            });
        assert_eq!(result.map(|_| ()), Err(refusal), "{label}");
        assert_eq!(steps[steps.len() - 3].name, EXPORT);
        assert_eq!(steps[steps.len() - 2].name, "remove container");
        assert_eq!(steps.last().unwrap().name, "remove image");
    }
}

fn run_base(
    label: &str,
    manifest: &str,
    run: FakeRun,
) -> (Checked<Option<CheckedBase>>, Vec<Step>) {
    trace_evidence(label, Engine::Docker, run, |trace| {
        let (path, dir) = identity_tests::scratch(label);
        let request = Request {
            manifest: manifest.as_bytes(),
            expected: hash(manifest.as_bytes()),
            pins: PINS,
            venue: "ubuntu-24.04",
            native: Arch::Amd64,
        };
        let result = measure_base(trace, &dir, &request, |b| Ok(hash(b)), || Ok(hash(b"abc")));
        assert!(!dir.root.exists());
        fs::remove_dir_all(path).unwrap();
        (result, trace.run.steps.clone())
    })
    .0
}

#[test]
fn fresh_preflight_refuses_image_environment_and_entire_path_before_engine() {
    let saved = identity_tests::clean_saves_for_config(&mut FakeRun::strict(), &fresh_config());
    let approved = manifest(REVIEWED_PATH, saved);
    for (label, env, reason) in [
        (
            "extra-env",
            format!(r#"["PATH={REVIEWED_PATH}","LD_PRELOAD=/tmp/loader"]"#),
            "acquisition environment",
        ),
        (
            "extra-only",
            r#"["LC_ALL=C"]"#.to_owned(),
            "acquisition environment",
        ),
        ("empty-env", "[]".to_owned(), "acquisition environment"),
        ("empty-path", r#"["PATH="]"#.to_owned(), "base command PATH"),
        (
            "relative-path",
            r#"["PATH=usr/bin"]"#.to_owned(),
            "base command PATH",
        ),
        (
            "trailing-colon",
            format!(r#"["PATH={REVIEWED_PATH}:"]"#),
            "base command PATH",
        ),
        (
            "trailing-dot",
            format!(r#"["PATH={REVIEWED_PATH}:."]"#),
            "base command PATH",
        ),
        (
            "trailing-dot-parent",
            format!(r#"["PATH={REVIEWED_PATH}:/usr/../evil"]"#),
            "base command PATH",
        ),
        (
            "trailing-dot-self",
            format!(r#"["PATH={REVIEWED_PATH}:/usr/./bin"]"#),
            "base command PATH",
        ),
    ] {
        let changed = approved.replacen(&format!(r#"["PATH={REVIEWED_PATH}"]"#), &env, 1);
        let (result, steps) = run_base(label, &changed, FakeRun::default());
        assert_eq!(result.map(|_| ()), Err(Refusal::Reject(reason)), "{label}");
        assert_eq!(steps, [], "{label}");
    }
}

#[test]
fn absent_lookup_rejects_orphans_below_its_exact_path() {
    for (label, path) in [
        ("absent-shadow", "usr/local/bin/cp"),
        ("absent-deep-shadow", "usr/local/bin/nested/cp"),
    ] {
        let mut fixture = Fixture::new();
        fixture.files.insert(path.to_owned(), node(b'0', "shadow"));
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base export"),
            EXPORT,
            1,
        );
    }
}

#[test]
fn later_path_candidates_have_to_be_reviewed() {
    let mut fixture = Fixture::new();
    fixture.base.lookups.remove("usr/sbin/cp");
    // Force an earlier approved match, but an unresolved later directory
    // alias. Both /bin and /sbin are part of the reviewed PATH.
    fixture.files.insert("sbin".to_owned(), link("usr/missing"));
    fixture.base.lookups.insert(
        "sbin".to_owned(),
        base::Entry::Symlink("usr/missing".to_owned()),
    );
    fixture
        .base
        .lookups
        .insert("usr/missing".to_owned(), base::Entry::Absent);
    fixture
        .base
        .lookups
        .insert("usr/sbin/cp".to_owned(), base::Entry::Absent);
    refusal(
        "late-path",
        &fixture,
        &[],
        Refusal::Reject("base lookup target"),
        EXPORT,
        1,
    );
}

#[test]
fn stopped_view_checks_all_fields_before_export() {
    let fixture = Fixture::new();
    let valid = stopped_json(&image_id());
    let phase = "inspect verified stopped view";
    for (label, from, to, reason) in [
        ("view-id", VIEW, VERIFIER, "container ID"),
        (
            "view-state",
            r#""Status":"created""#,
            r#""Status":"exited""#,
            "container isolation",
        ),
        (
            "view-running",
            r#""Running":false"#,
            r#""Running":true"#,
            "container isolation",
        ),
        (
            "view-network",
            r#""NetworkMode":"none""#,
            r#""NetworkMode":"bridge""#,
            "container isolation",
        ),
        (
            "view-mounts",
            r#""Mounts":[]"#,
            r#""Mounts":[{}]"#,
            "container isolation",
        ),
        (
            "view-binds",
            r#""Binds":null"#,
            r#""Binds":["/bad"]"#,
            "container isolation",
        ),
        (
            "view-tmpfs",
            r#""Binds":null"#,
            r#""Binds":null,"Tmpfs":{"/bad":""}"#,
            "container isolation",
        ),
        (
            "view-duplicate",
            r#""Running":false"#,
            r#""Running":false,"\u0052unning":false"#,
            phase,
        ),
    ] {
        let altered = valid.replacen(from, to, 1);
        assert_ne!(valid, altered);
        refusal(
            label,
            &fixture,
            &[(phase, ok(altered.as_bytes()))],
            Refusal::Reject(reason),
            phase,
            1,
        );
    }
    let create = "create verified stopped view";
    for (label, response, error) in [
        (
            "view-create-failed",
            failed_with_output(VIEW.as_bytes()),
            Refusal::Missing(create),
        ),
        (
            "view-create-malformed",
            ok(b"not an ID"),
            Refusal::Reject("container ID"),
        ),
    ] {
        refusal(label, &fixture, &[(create, response)], error, create, 1);
    }
}

#[test]
fn apt_input_rejects_ambiguous_line_and_key_syntax() {
    for (label, entry) in [
        ("quoted-main", r#""Dir::Etc::main" "/tmp/other";"#),
        ("quoted-parts", r#""Dir::Etc::parts" "/tmp/other";"#),
        ("quoted-root", r#""RootDir" "/tmp/other";"#),
        ("quoted-dir", r#""Dir" "/tmp/other";"#),
        (
            "quoted-in-scope",
            r#"Binary::apt-config { "Dir" "/tmp/other"; };"#,
        ),
        ("quoted-clear", r#"#clear "Dir::Etc::parts";"#),
        ("quoted-component", r#"Dir::"Etc"::parts "/tmp/other";"#),
        ("trailing-qualifier", "#clear Dir::;"),
        ("escaped-quote", "A \"x\\\";\n#include \"/tmp/other\";\n\""),
        ("multiline-value", "A \"before\nafter\";"),
        ("etc-redirect", r#"Dir::Etc "/tmp/other";"#),
        ("parts-redirect", r#"DIR::Etc::Parts "/tmp/other";"#),
        ("parts-clear", "#clear Dir::Etc::Parts;"),
        ("unquoted-include", "#include /etc/apt/absent;"),
        ("unterminated-include", r#"#include "/etc/apt/absent""#),
        ("parent-in-include", r#"#include "/etc/apt/../apt/absent";"#),
        ("nested-include", "APT {\n#include \"/etc/apt/absent\";\n};"),
    ] {
        let mut fixture = Fixture::new();
        apt_input(&mut fixture, "etc/apt/apt.conf.d/90fixture", entry);
        apt_input(&mut fixture, "etc/apt/absent", r#"APT::Quiet "1";"#);
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base APT configuration input"),
            EXPORT,
            1,
        );
    }
}

#[test]
fn apt_input_checks_include_graph_and_present_regular_members() {
    const ROOT: &str = "etc/apt/apt.conf.d/90fixture";
    for (label, a, b, extra) in [
        (
            "slashless-directory",
            r#"#include "/etc/apt/apt.conf.d";"#,
            "",
            "",
        ),
        ("include-absent", r#"#include "/etc/apt/optional";"#, "", ""),
        (
            "include-repeat",
            "#include \"/etc/apt/b\";\n#include \"/etc/apt/b\";",
            "",
            "",
        ),
        (
            "include-diamond",
            "#include \"/etc/apt/b\";\n#include \"/etc/apt/c\";",
            r#"#include "/etc/apt/d";"#,
            r#"#include "/etc/apt/d";"#,
        ),
        (
            "include-invalid-child",
            r#"#include "/etc/apt/b";"#,
            r#""RootDir" "/tmp/other";"#,
            "",
        ),
        (
            "include-child-reads-unreviewed",
            r#"#include "/etc/apt/b";"#,
            r#"#include "/tmp/other";"#,
            "",
        ),
    ] {
        let mut fixture = Fixture::new();
        apt_input(&mut fixture, ROOT, a);
        apt_input(&mut fixture, "etc/apt/b", b);
        apt_input(&mut fixture, "etc/apt/c", extra);
        apt_input(&mut fixture, "etc/apt/d", "");
        fixture
            .base
            .apt
            .insert("etc/apt/optional".to_owned(), base::Entry::Absent);
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base APT configuration input"),
            EXPORT,
            1,
        );
    }
    let mut fixture = Fixture::new();
    apt_input(&mut fixture, ROOT, r#"#include "/etc/apt/level0";"#);
    for index in 0..17 {
        apt_input(
            &mut fixture,
            &format!("etc/apt/level{index}"),
            &if index == 16 {
                String::new()
            } else {
                format!("#include \"/etc/apt/level{}\";", index + 1)
            },
        );
    }
    refusal(
        "include-depth",
        &fixture,
        &[],
        Refusal::Reject("base APT configuration input"),
        EXPORT,
        1,
    );
}

#[test]
fn apt_parts_and_raw_bytes_are_checked_before_verifier() {
    let mut fixture = Fixture::new();
    let name = "etc/apt/apt.conf.d/90fixture";
    apt_input(&mut fixture, name, "unique-payload");
    let mut archive = fixture.bytes();
    let offset = archive
        .windows(14)
        .position(|bytes| bytes == b"unique-payload")
        .unwrap();
    archive[offset] = 0xff;
    fixture.base.apt.insert(
        name.to_owned(),
        base::Entry::File(hash(&archive[offset..offset + 14])),
    );
    refusal(
        "apt-not-utf8",
        &fixture,
        &[(EXPORT, ok(&archive))],
        Refusal::Reject("base APT configuration input"),
        EXPORT,
        1,
    );
}

#[test]
fn apt_effective_methods_refuses_subkeys_and_runtime_capture_failures() {
    let fixture = Fixture::new();
    let dump = format!("{APT}Dir::Bin::Methods::https \"/tmp/other\";\n");
    refusal(
        "apt-method-child",
        &fixture,
        &[(APT_STEP, ok(dump.as_bytes()))],
        Refusal::Reject("base APT selectors"),
        APT_STEP,
        2,
    );
    for (label, phase) in [("pre-inspect-failed", PRE), ("post-inspect-failed", POST)] {
        let projection = verifier_json(&image_id(), phase == POST);
        refusal(
            label,
            &fixture,
            &[(phase, failed_with_output(projection.as_bytes()))],
            Refusal::Missing(phase),
            phase,
            2,
        );
    }
    for (phase, output, prefix) in [(APT_STEP, APT, "apt"), (PREPARE, SCRATCH_OUTPUT, "scratch")] {
        let mut dirty = ok(output.as_bytes());
        dirty.stderr = b"warning".to_vec();
        for (name, response) in [
            ("stderr", dirty),
            ("oversize", ok(&vec![b'x'; EXEC_LIMIT + 1])),
            ("utf8", ok(b"\xff\n")),
        ] {
            refusal(
                &format!("{prefix}-{name}"),
                &fixture,
                &[(phase, response)],
                Refusal::Reject(phase),
                phase,
                2,
            );
        }
    }
    refusal(
        "query-empty",
        &fixture,
        &[(QUERY_STEP, ok(b""))],
        Refusal::Reject("base query row framing"),
        QUERY_STEP,
        2,
    );
}

#[test]
fn sqv_has_to_match_its_independently_reviewed_architecture() {
    let mut fixture = Fixture::new();
    let row = fixture
        .base
        .rows
        .remove(&("sqv".to_owned(), "amd64".to_owned()))
        .unwrap();
    fixture
        .base
        .rows
        .insert(("sqv".to_owned(), "all".to_owned()), row);
    refusal(
        "sqv-wrong-architecture",
        &fixture,
        &[],
        Refusal::Reject("base package identities"),
        QUERY_STEP,
        2,
    );
}

fn inventory_json(inventory: &base::Inventory) -> String {
    let records = inventory
        .iter()
        .map(|(path, entry)| match entry {
            base::Entry::Directory => format!(r#"{{"path":{path:?},"kind":"directory"}}"#),
            base::Entry::Absent => format!(r#"{{"path":{path:?},"kind":"absent"}}"#),
            base::Entry::File(sha) => {
                format!(r#"{{"path":{path:?},"kind":"file","sha256":"{sha}"}}"#)
            }
            base::Entry::Symlink(target) => {
                format!(r#"{{"path":{path:?},"kind":"symlink","target":{target:?}}}"#)
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{records}]")
}

fn full_manifest(fixture: &Fixture) -> String {
    let config = fresh_config();
    let saved = identity_tests::clean_saves_for_config(&mut FakeRun::strict(), &config);
    let original = manifest(REVIEWED_PATH, saved);
    let (before, images) = original.split_once(r#""images":["#).unwrap();
    let (_, after) = images.split_once(r#",{"platform":"linux/arm64""#).unwrap();
    let base = &fixture.base;
    let roles = |want_helpers| {
        base.tools
            .iter()
            .filter(|(role, _)| matches!(**role, "cat" | "env" | "mktemp" | "rm") == want_helpers)
            .map(|(role, tool)| {
                format!(
                    r#"{{"role":{role:?},"path":{:?},"sha256":"{}"}}"#,
                    tool.path, tool.digest
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    let rows = base.rows.iter().map(|((name, arch), (version, status))| {
        format!(r#"{{"name":{name:?},"architecture":{arch:?},"version":{version:?},"status":{status:?}}}"#)
    }).collect::<Vec<_>>().join(",");
    let pending = base
        .pending
        .iter()
        .map(|(path, file)| match file {
            Some(file) => {
                let digest = file
                    .digest
                    .map_or_else(String::new, |d| format!(r#","sha256":"{d}""#));
                format!(
                    r#"{{"path":{path:?},"kind":"file","bytes":{}{digest}}}"#,
                    file.bytes
                )
            }
            None => format!(r#"{{"path":{path:?},"kind":"directory"}}"#),
        })
        .collect::<Vec<_>>()
        .join(",");
    let hash = hash(config.as_bytes());
    let bytes = config.len();
    let platform = identity_tests::PLATFORM;
    let tools = roles(false);
    let helpers = roles(true);
    let lookups = inventory_json(&base.lookups);
    let apt = inventory_json(&base.apt);
    let keyrings = inventory_json(&base.keyrings);
    let status_bytes = base.status.bytes;
    let status_sha = base.status.digest.unwrap();
    format!(
        r#"{before}"images":[{{"platform":"linux/amd64","manifest_digest":"{platform}","config_digest":"{hash}","config_bytes":{bytes},"config":{{"entrypoint":[],"cmd":["bash"],"env":["PATH={REVIEWED_PATH}"],"user":"0","working_dir":"","volumes":[]}},"tools":[{tools}],"helpers":[{helpers}],"lookups":{lookups},"apt_inputs":{apt},"keyrings":{keyrings},"status":{{"bytes":{status_bytes},"sha256":"{status_sha}"}},"pending":[{pending}],"base_rows":[{rows}]}},{{"platform":"linux/arm64"{after}"#
    )
}

#[test]
fn full_measurement_uses_reviewed_manifest_and_returns_all_base_rows() {
    let fixture = Fixture::new();
    let (result, steps) = run_base(
        "fresh-reviewed-wrapper",
        &full_manifest(&fixture),
        script(&fixture, &[]),
    );
    assert_eq!(result.unwrap().unwrap().rows, fixture.base.rows);
    assert_eq!(steps.iter().filter(|step| step.name == START).count(), 1);
    assert_eq!(steps.last().unwrap().name, "remove image");
}

#[test]
fn fresh_preflight_requires_both_apt_roots_before_engine() {
    for path in ["etc/apt/apt.conf", "etc/apt/apt.conf.d"] {
        let mut fixture = Fixture::new();
        fixture.base.apt.remove(path);
        let (result, steps) = run_base(
            "fresh-apt-root",
            &full_manifest(&fixture),
            FakeRun::default(),
        );
        assert_eq!(
            result.map(|_| ()),
            Err(Refusal::Reject("base APT roots")),
            "{path}"
        );
        assert_eq!(steps, [], "{path}");
    }
}

#[test]
fn direct_export_requires_both_apt_roots_before_engine() {
    let outcomes = [
        ("fresh-export-no-apt-main", "etc/apt/apt.conf"),
        ("fresh-export-no-apt-parts", "etc/apt/apt.conf.d"),
    ]
    .map(|(label, root)| {
        let mut fixture = Fixture::new();
        let outside_root = |path: &String| {
            path != root
                && !path
                    .strip_prefix(root)
                    .is_some_and(|tail| tail.starts_with('/'))
        };
        fixture.base.apt.retain(|path, _| outside_root(path));
        fixture.files.retain(|path, _| outside_root(path));
        let mut run = FakeRun::strict();
        run.script(EXPORT, ok(&fixture.bytes()));
        trace_evidence(label, Engine::Docker, run, |trace| {
            let stopped = StoppedExport {
                id: VIEW.to_owned(),
                expected: &fixture.base,
                hardlinks: Hardlinks::Global,
            };
            let result = fresh::export(trace, &stopped, &|bytes| Ok(hash(bytes)));
            (result.map(|_| ()), trace.run.steps.len())
        })
        .0
    });
    assert_eq!(
        outcomes,
        [
            (Err(Refusal::Reject("base APT roots")), 0),
            (Err(Refusal::Reject("base APT roots")), 0),
        ]
    );
}

#[test]
fn lookup_rejects_absolute_links_and_file_valued_intermediate_targets() {
    let mut fixture = Fixture::new();
    https_link(&mut fixture, "https", "/usr/lib/apt/methods/http");
    refusal(
        "absolute-link",
        &fixture,
        &[],
        Refusal::Reject("base lookup absolute target"),
        EXPORT,
        1,
    );
    let mut fixture = Fixture::new();
    fixture.files.insert("sbin".to_owned(), link("usr/bin/cp"));
    fixture.base.lookups.insert(
        "sbin".to_owned(),
        base::Entry::Symlink("usr/bin/cp".to_owned()),
    );
    for role in fixture.base.tools.keys() {
        fixture
            .base
            .lookups
            .insert(format!("usr/bin/cp/{role}"), base::Entry::Absent);
    }
    refusal(
        "file-valued-intermediate",
        &fixture,
        &[],
        Refusal::Reject("base lookup resolution"),
        EXPORT,
        1,
    );
}

#[test]
fn common_path_detects_tool_and_helper_shadows() {
    for (label, dir, role) in [
        ("usr-sbin-sqv", "usr/sbin", "sqv"),
        ("usr-local-bin-cat", "usr/local/bin", "cat"),
    ] {
        let mut fixture = Fixture::new();
        fixture.files.insert(dir.to_owned(), node(b'5', ""));
        fixture
            .base
            .lookups
            .insert(dir.to_owned(), base::Entry::Directory);
        for role in fixture.base.tools.keys() {
            fixture
                .base
                .lookups
                .insert(format!("{dir}/{role}"), base::Entry::Absent);
        }
        let name = format!("{dir}/{role}");
        fixture
            .files
            .insert(name.clone(), node(b'0', "reviewed nonwinning executable"));
        fixture.base.lookups.insert(
            name,
            base::Entry::File(hash(b"reviewed nonwinning executable")),
        );
        refusal(
            label,
            &fixture,
            &[],
            Refusal::Reject("base command selection"),
            EXPORT,
            1,
        );
    }
}
