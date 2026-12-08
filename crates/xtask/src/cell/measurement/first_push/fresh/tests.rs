// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::{
    inputs::tests::{EXPECTED, MANIFEST, PINS, base_fixture, hash},
    tests as identity_tests,
};
use super::*;
use crate::cell::{
    measurement::{readback::tests::tar, tests::trace_evidence},
    runtime::tests::{FakeRun, failed, ok, os},
};

const VIEW: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const VERIFIER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const STATUS_BYTES: &str = "verified synthetic package status\n";
const APT: &str = concat!(
    "Dir \"/\";\n",
    "Dir::State \"var/lib/apt\";\n",
    "Dir::State::lists \"lists/\";\n",
    "Dir::Cache \"var/cache/apt\";\n",
    "Dir::Cache::archives \"archives/\";\n",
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
        for role in ["env", "mktemp", "cat", "rm", "cp"] {
            base.lookups
                .insert(format!("usr/sbin/{role}"), Want::Absent);
        }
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
            record[148..156].fill(b' ');
            let sum: u32 = record[..512].iter().copied().map(u32::from).sum();
            record[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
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

fn verifier_json(image: &str, running: bool) -> String {
    let state = if running { "running" } else { "created" };
    format!(
        concat!(
            r#"{{"Id":"{id}","Image":"{image}","State":{{"Status":"{state}","Running":{running}}},"#,
            r#""NetworkMode":"none","Mounts":[],"Binds":null,"Tmpfs":{{}},"#,
            r#""Config":{{"User":"0","WorkingDir":"/","OpenStdin":true,"StdinOnce":false,"Tty":false,"#,
            r#""Entrypoint":["/usr/bin/dash"],"Cmd":["-c","{idle}"],"#,
            r#""Env":["PATH=/usr/sbin:/usr/bin:/sbin:/bin","LC_ALL=C","DEBIAN_FRONTEND=noninteractive"]}},"#,
            r#""Path":"/usr/bin/dash","Args":["-c","{idle}"],"#,
            r#""Restart":{{"Name":"no","MaximumRetryCount":0}},"AutoRemove":false}}"#,
        ),
        id = VERIFIER,
        image = image,
        state = state,
        running = running,
        idle = IDLE
    )
}

fn image_id() -> String {
    // The checked image's digest is read from the frozen synthetic fixture.
    let inputs = inputs::load(
        MANIFEST.as_bytes(),
        Digest::parse_hex(EXPECTED).unwrap(),
        PINS,
        |b| Ok(hash(b)),
    )
    .unwrap();
    format!(
        "sha256:{}",
        inputs
            .select("ubuntu-24.04", Arch::Amd64)
            .unwrap()
            .1
            .config_digest
    )
}

fn script(fixture: &Fixture, changed: &[(&str, Ran)]) -> FakeRun {
    let image = image_id();
    let view = format!(
        r#"{{"Id":"{VIEW}","Image":"{image}","State":{{"Status":"created","Running":false}},"NetworkMode":"none","Mounts":[],"Binds":null,"Tmpfs":null}}"#
    );
    let mut run = identity_tests::store();
    identity_tests::clean_saves(&mut run);
    for (step, default) in [
        ("create verified stopped view", ok(VIEW.as_bytes())),
        ("inspect verified stopped view", ok(view.as_bytes())),
        (EXPORT, ok(&fixture.bytes())),
        (CREATE, ok(VERIFIER.as_bytes())),
        (PRE, ok(verifier_json(&image, false).as_bytes())),
        (START, ok(VERIFIER.as_bytes())),
        (POST, ok(verifier_json(&image, true).as_bytes())),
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

fn replay(
    name: &str,
    fixture: &Fixture,
    run: FakeRun,
) -> (Checked<CheckedBase>, Vec<Step>, String) {
    let ((result, steps), frame) = trace_evidence(name, Engine::Docker, ExportRun(run), |trace| {
        let (path, dir) = identity_tests::scratch(name);
        let manifest = identity_tests::manifest_for_base();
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
        let result = qualify(trace, &dir, &mut state, &checked, &|b| Ok(hash(b)));
        state::teardown(trace, &dir, &state).unwrap();
        assert!(!dir.root.exists());
        fs::remove_dir_all(path).unwrap();
        (result, trace.run.0.steps.clone())
    });
    (result, steps, frame)
}

struct ExportRun(FakeRun);

impl Run for ExportRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        self.0.run(step)
    }

    fn stream(
        &mut self,
        step: &Step,
        read: impl FnOnce(&mut dyn std::io::Read) -> std::io::Result<()> + Send,
    ) -> Result<Ran, Failure> {
        if step.name != EXPORT {
            return self.0.stream(step, read);
        }
        let mut result = self.run(step)?;
        // The real reader can complete before engine exit, even on failure.
        read(&mut result.stdout.as_slice())
            .map_err(Failure::io("read export replay", Path::new(step.name)))?;
        result.stdout.clear();
        Ok(result)
    }
}

fn refusal(
    label: &str,
    fixture: &Fixture,
    changed: &[(&str, Ran)],
    expected: Refusal,
    last: &str,
    removals: usize,
) {
    let (result, steps, _) = replay(label, fixture, script(fixture, changed));
    assert_eq!(result.map(|_| ()), Err(expected), "{label}");
    let (work, teardown) = steps.split_at(steps.len() - removals - 1);
    assert_eq!(work.last().unwrap().name, last, "{label}");
    assert_eq!(
        teardown.iter().map(|step| step.name).collect::<Vec<_>>(),
        [vec!["remove container"; removals], vec!["remove image"]].concat()
    );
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
            "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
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
        "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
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
    assert_eq!(frame.matches("\nbase_package=").count(), 78);
    assert_eq!(frame.matches("\nbase_tool=").count(), 17);
    assert_eq!(frame.matches("\nbase_keyring=").count(), 35);
    assert!(frame.contains("base_package=sqv amd64 1.3.0-3+b2 install ok installed\n"));
    assert!(!frame.contains("private-dump-fixture") && !frame.contains("Abc123xyz9"));
}

#[test]
fn stopped_view_identity_and_export_capture_fail_before_create() {
    let fixture = Fixture::new();
    let wrong_view = format!(
        r#"{{"Id":"{VIEW}","Image":"sha256:{VIEW}","State":{{"Status":"created","Running":false}},"NetworkMode":"none","Mounts":[],"Binds":null,"Tmpfs":null}}"#
    );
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
    fixture.base.apt.remove("etc/apt/apt.conf");
    refusal(
        "apt-root-unreviewed",
        &fixture,
        &[],
        Refusal::Reject("base APT roots"),
        EXPORT,
        1,
    );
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
        "#include \"/etc/apt/fixture-include\";",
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
                    r#""Tmpfs":{}"#,
                    r#""Tmpfs":{"/bad":""}"#,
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
                    r#""StdinOnce":false"#,
                    r#""StdinOnce":true"#,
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

fn export_only(
    label: &str,
    fixture: &Fixture,
    path: &str,
    hasher: impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<()> {
    let mut run = FakeRun::strict();
    run.script(EXPORT, ok(&fixture.bytes()));
    trace_evidence(label, Engine::Docker, run, |trace| {
        fresh::export(trace, VIEW, &fixture.base, path, &hasher).map(|_| ())
    })
    .0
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
        assert_eq!(
            export_only(label, &fixture, "/usr/bin", |bytes| {
                if bytes == b"executable fixture cp" {
                    Err(error)
                } else {
                    Ok(hash(bytes))
                }
            }),
            Err(refusal),
            "{label}"
        );
    }
}

#[test]
fn stopped_export_rejects_ambiguous_path_and_missing_command() {
    let fixture = Fixture::new();
    for (label, path) in [
        ("relative-path", "usr/bin"),
        ("empty-path", ":/usr/bin"),
        ("dot-path", "/usr/../bin"),
    ] {
        assert_eq!(
            export_only(label, &fixture, path, |b| Ok(hash(b))),
            Err(Refusal::Reject("base command PATH")),
            "{label}"
        );
    }
    let mut fixture = Fixture::new();
    for role in fixture.base.tools.keys() {
        fixture
            .base
            .lookups
            .insert(format!("usr/sbin/{role}"), base::Entry::Absent);
    }
    assert_eq!(
        export_only("no-command", &fixture, "/usr/sbin", |b| Ok(hash(b))),
        Err(Refusal::Reject("base command selection")),
        "no-command"
    );
}

#[test]
fn acquisition_selection_requires_the_reviewed_path_as_the_only_image_environment() {
    for environment in [
        r#"["PATH=/usr/bin","LD_PRELOAD=/tmp/loader"]"#,
        r#"["LANG=C"]"#,
    ] {
        let raw = format!(r#"{{"Env":{environment},"Cmd":["bash"]}}"#);
        let config = inputs::Config::observed(&identity::unique_json(&raw).unwrap()).unwrap();
        assert_eq!(config.acquisition_path(), Err("acquisition environment"));
    }
}
