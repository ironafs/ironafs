// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosted stopped-base archive header observation.

use super::*;
use readback::export_headers::{self, Headers, ScanError};

const EXPORT: &str = "export stopped base diagnostic";
const RESULT: &str = "header-diagnostic.txt";
const AMD64: &str = "ubuntu-26.04";
const ARM64: &str = "ubuntu-26.04-arm";

#[test]
#[ignore = "stopped-base header observation; requires its dedicated native Docker venue"]
fn measure_base_export_headers() {
    assert!(
        Job::new().and_then(|job| measure(&job)).is_ok(),
        "stopped-base header observation failed"
    );
}

fn measure(job: &Job<'_>) -> Result<(), &'static str> {
    let scratch = scratch(job).map_err(|_| "private stage")?;
    let host_hash = host_tools::HostHash::resolve();
    let (result, preserve) = run_probe(
        job,
        &scratch,
        native_arch(),
        &|bytes| host_hash.as_ref().ok_or("missing")?.hash(bytes),
        || {
            host_hash
                .as_ref()
                .ok_or("missing")?
                .inherited_control(&scratch)
        },
        || {
            if !host::local_connection(Engine::Docker) || !check::in_path(Engine::Docker.program())
            {
                return Err(Refusal::Missing("local Docker engine"));
            }
            EngineRun::new(Engine::Docker, &scratch).map_err(|_| Refusal::Missing("engine scratch"))
        },
    );
    let cleanup = clean_scratch(&scratch, preserve);
    match (result, cleanup) {
        (Ok(frame), "pass") => writeln!(
            private_file(&job.stage.join(RESULT)).map_err(|_| "result file")?,
            "{frame}"
        )
        .map_err(|_| "result write"),
        (error, cleanup) => {
            writeln!(
                private_file(&job.stage.join(RESULT)).map_err(|_| "result file")?,
                "{}",
                failed_record(error.as_ref().err(), cleanup),
            )
            .map_err(|_| "result write")?;
            Err("diagnostic incomplete")
        }
    }
}

fn failed_record(error: Option<&Refusal>, cleanup: &str) -> String {
    let label = match error {
        None | Some(Refusal::Missing("identity cleanup")) => "cleanup",
        Some(Refusal::Reject("malformed_archive")) => "malformed_archive",
        Some(Refusal::Reject("unsupported_tar")) => "unsupported_tar",
        Some(Refusal::Reject("archive_limit")) => "archive_limit",
        Some(Refusal::Missing("engine_exit")) => "engine_exit",
        Some(_) => "venue_identity",
    };
    format!("status=diagnostic_failed label={label} cleanup={cleanup}")
}

fn run_probe<R: Run>(
    job: &Job<'_>,
    scratch: &Path,
    arch: Option<Arch>,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    connect: impl FnOnce() -> Checked<R>,
) -> (Checked<String>, bool) {
    let prepared = (|| {
        if !matches!(job.venue.as_str(), AMD64 | ARM64) {
            return Err(Refusal::Missing("local Docker venue"));
        }
        let capture =
            private_file(&scratch.join("trace")).map_err(|_| Refusal::Missing("trace"))?;
        let mut output = Evidence::begin(capture, &job.revision, &job.venue, job.paths())
            .map_err(|_| Refusal::Missing("trace"))?;
        let packet = check_packet(&mut output, job.expected, hash, inherited, || {
            read_inputs(job.root)
        })?;
        let arch = arch.ok_or(Refusal::Missing("native pinned platform"))?;
        Ok((output, packet, arch))
    })();
    let (mut output, packet, arch) = match prepared {
        Ok(value) => value,
        Err(refusal) => return (Err(refusal), false),
    };
    let (venue, image) = match launch_plan(&mut output, &packet, &job.venue, arch, fresh::preflight)
    {
        Ok(value) => value,
        Err(refusal) => return (Err(refusal), false),
    };
    let engine = match connect() {
        Ok(engine) => engine,
        Err(refusal) => return (Err(refusal), false),
    };
    let Ok(dir) = RunDir::create_new(scratch, std::process::id()) else {
        return (Err(Refusal::Missing("identity journal")), false);
    };
    output.sanitizer.add_path(&dir.root, "<private-run>");
    let mut run = Trace {
        run: engine,
        engine: Engine::Docker,
        output,
        handoff: None,
        pulls: 0,
        image_measure: None,
        verified_release: None,
        observations: Vec::new(),
        engine_diagnostics: None,
    };
    owned_probe(&mut run, &dir, |run, state| {
        let image = verify_image(run, &dir, state, venue, image, hash)?
            .ok_or(Refusal::Missing("save-only venue"))?;
        let view = image.create_stopped(run, &dir, state)?;
        let headers = collect_headers(run, &view)?;
        Ok(complete(job, arch, venue, &image.id, &headers))
    })
}

fn owned_probe<R: Run, T>(
    run: &mut Trace<R>,
    dir: &RunDir,
    capture: impl FnOnce(&mut Trace<R>, &mut State<files::Disk>) -> Checked<T>,
) -> (Checked<T>, bool) {
    let result = with_identity(run, dir, capture);
    (result, !matches!(dir.root.try_exists(), Ok(false)))
}

fn collect_headers(run: &mut Trace<impl Run>, view: &str) -> Checked<Headers> {
    let mut result = None;
    let command = run.stream(&Step::new(EXPORT, ["export", view]), |reader| {
        let parsed = export_headers::observe(reader);
        // EOF has already drained stdout. Let the engine report its exit
        // so a transport failure stays distinct from a clean short archive.
        let drained = matches!(parsed, Ok(_) | Err(ScanError::Truncated));
        result = Some(parsed);
        drained
    });
    let observed = match result {
        Some(result @ (Ok(_) | Err(ScanError::Truncated))) => result,
        Some(Err(ScanError::Malformed)) => return Err(Refusal::Reject("malformed_archive")),
        Some(Err(ScanError::Unsupported)) => return Err(Refusal::Reject("unsupported_tar")),
        Some(Err(ScanError::Limit)) => return Err(Refusal::Reject("archive_limit")),
        None => return Err(Refusal::Missing("engine_exit")),
    };
    let command = command.map_err(|_| Refusal::Missing("engine_exit"))?;
    if !command.success || !command.stderr.is_empty() {
        return Err(Refusal::Missing("engine_exit"));
    }
    observed.map_err(|_| Refusal::Reject("malformed_archive"))
}

fn complete(job: &Job<'_>, arch: Arch, venue: &Venue, image: &str, headers: &Headers) -> String {
    let offset = headers
        .first_offset
        .map_or_else(|| "none".to_owned(), |value| value.to_string());
    let [perl, versioned] = headers.perl;
    format!(
        concat!(
            "status=diagnostic_complete revision={} manifest_sha256={} venue={} platform=linux/{} ",
            "client_version={} server_version={} driver={} store={} image_id={} ",
            "archive_sha256={} bytes={} hardlinks={} first_offset={} ",
            "perl={} perl5_40_1={} cleanup=pass"
        ),
        job.revision,
        job.expected,
        job.venue,
        arch.debian(),
        venue.client,
        venue.server,
        venue.driver,
        venue.discriminator.as_deref().unwrap_or("absent"),
        image,
        headers.digest,
        headers.bytes,
        headers.hardlinks,
        offset,
        perl,
        versioned,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::{
        measurement::{readback::tests::tar, tests::trace_evidence},
        runtime::tests::{FakeRun, failed, ok},
    };

    use super::super::super::inputs::tests::hash;
    use super::super::super::tests as identity_tests;
    use crate::cell::runtime::tests::no_such_image;

    fn test_job<'a>(root: &'a Path, venue: &str) -> Job<'a> {
        Job {
            root,
            stage: root.join("stage"),
            revision: "a".repeat(40),
            venue: venue.to_owned(),
            expected: Digest::parse_hex(PIN).unwrap(),
        }
    }

    fn prepare(job: &Job<'_>) -> PathBuf {
        let cell = job.root.join("crates/xtask/cell");
        fs::create_dir_all(cell.join("measurement-first-push")).unwrap();
        fs::write(
            job.root.join(MANIFEST),
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/cell/measurement-first-push/manifest.json"
            )),
        )
        .unwrap();
        fs::write(
            job.root.join(PINS),
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/cell/pins.txt")),
        )
        .unwrap();
        fs::create_dir(&job.stage).unwrap();
        let scratch = job.stage.join("measurement");
        fs::create_dir(&scratch).unwrap();
        scratch
    }

    #[test]
    fn probe_refuses_save_only_and_wrong_platform_before_connecting() {
        for (name, venue, arch) in [
            ("save-only", "ubuntu-24.04", Arch::Amd64),
            ("other-platform", AMD64, Arch::Arm64),
        ] {
            let root = crate::fixture::test_dir(name).unwrap();
            let job = test_job(&root, venue);
            let scratch = prepare(&job);
            let (result, preserve) = run_probe(
                &job,
                &scratch,
                Some(arch),
                &|b| Ok(hash(b)),
                || Ok(hash(b"abc")),
                || -> Checked<FakeRun> { panic!("unexpected Docker connection") },
            );
            assert!(result.is_err());
            assert_eq!(clean_scratch(&scratch, preserve), "pass");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn probe_refuses_wrong_store_and_image_id() {
        for (name, wrong_id, expected) in [
            ("other-store", false, Refusal::Missing("store selector")),
            ("other-image", true, Refusal::Reject("image ID")),
        ] {
            let root = crate::fixture::test_dir(name).unwrap();
            let job = test_job(&root, AMD64);
            let scratch = prepare(&job);
            let (result, preserve) = run_probe(
                &job,
                &scratch,
                Some(Arch::Amd64),
                &|b| Ok(hash(b)),
                || Ok(hash(b"abc")),
                || {
                    if !wrong_id {
                        return Ok(identity_tests::store());
                    }
                    let mut engine = FakeRun::strict();
                    engine.script(
                        "check engine versions",
                        ok(br#"{"Client":"29.4.2","Server":"29.4.2"}"#),
                    );
                    engine.script("check engine store", ok(br#"{"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"]]}"#));
                    engine.script("check cold presence", no_such_image());
                    engine.script_ok(&["pull image", "remove image"]);
                    engine.script("inspect image for identity", ok(format!(
                        "{{\"Id\":\"sha256:{}\",\"Os\":\"linux\",\"Architecture\":\"amd64\",\"RepoDigests\":[\"debian@sha256:{}\"]}}",
                        "0".repeat(64), identity_tests::PLATFORM,
                    ).as_bytes()));
                    Ok(engine)
                },
            );
            assert_eq!(result, Err(expected));
            assert_eq!(clean_scratch(&scratch, preserve), "pass");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn owned_probe_reaps_and_cleans_on_early_refusal_or_preserves_failed_ledger() {
        for (name, bad_tar, bad_cleanup) in [
            ("early-refusal", true, false),
            ("only-cleanup-fails", false, true),
            ("export-and-cleanup-fail", true, true),
        ] {
            let (scratch, dir) = identity_tests::scratch(name);
            let mut engine = FakeRun::strict();
            let archive = tar(&[("other", if bad_tar { b'x' } else { b'0' }, "", "")]);
            engine.script(EXPORT, ok(&archive));
            engine.script(
                "remove container",
                if bad_cleanup {
                    failed(1, b"private::engine")
                } else {
                    ok(b"")
                },
            );
            let ((result, preserve), _) = trace_evidence(name, Engine::Docker, engine, |run| {
                let (result, preserve) = owned_probe(run, &dir, |run, state| {
                    state
                        .record(&dir, Object::Container("test-owned".to_owned()))
                        .unwrap();
                    collect_headers(run, "test-owned")
                });
                assert_eq!(run.run.names(), [EXPORT, "remove container"]);
                (result, preserve)
            });
            let expected = if bad_tar {
                Refusal::Reject("unsupported_tar")
            } else {
                Refusal::Missing("identity cleanup")
            };
            assert_eq!(result, Err(expected));
            assert_eq!(preserve, bad_cleanup);
            let cleanup = clean_scratch(&scratch, preserve);
            assert_eq!(cleanup, if bad_cleanup { "missing" } else { "pass" });
            assert_eq!(dir.root.exists(), bad_cleanup);
            let line = failed_record(result.as_ref().err(), cleanup);
            assert!(line.starts_with("status=diagnostic_failed "));
            assert!(!line.contains("private::engine"));
            if bad_cleanup {
                assert!(line.ends_with("cleanup=missing"));
                fs::remove_dir_all(scratch).unwrap();
            }
        }
    }

    #[test]
    fn complete_record_uses_fixed_order_and_only_closed_member_forms() {
        let inputs = inputs::load(
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/cell/measurement-first-push/manifest.json"
            )),
            Digest::parse_hex(PIN).unwrap(),
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/cell/pins.txt")),
            |b| Ok(hash(b)),
        )
        .unwrap();
        let (venue, image) = inputs.select(AMD64, Arch::Amd64).unwrap();
        let job = test_job(Path::new("/fixture"), AMD64);
        let image_id = format!("sha256:{}", image.manifest);
        for (members, offset, count, forms) in [
            (
                tar(&[]),
                "none",
                0,
                "perl=missing,none,none,none,none perl5_40_1=missing,none,none,none,none",
            ),
            (
                tar(&[("usr/bin/perl", b'1', "", "./unrelated::private")]),
                "0",
                1,
                "perl=hardlink,bare,other,dot,0 perl5_40_1=missing,none,none,none,none",
            ),
        ] {
            let headers = export_headers::observe(&mut members.as_slice()).unwrap();
            assert_eq!(
                complete(&job, Arch::Amd64, venue, &image_id, &headers),
                format!(
                    "status=diagnostic_complete revision={} manifest_sha256={PIN} venue=ubuntu-26.04 platform=linux/amd64 \
                 client_version=29.4.2 server_version=29.4.2 driver=overlayfs store=io.containerd.snapshotter.v1 \
                 image_id={image_id} archive_sha256={} bytes={} hardlinks={count} first_offset={offset} {forms} cleanup=pass",
                    job.revision,
                    hash(&members),
                    members.len()
                )
            );
        }
    }

    #[test]
    fn complete_archive_requires_clean_engine_exit() {
        let archive = tar(&[("file", b'0', "", "")]);
        let mut dirty = ok(&archive);
        dirty.stderr = b"private engine text".to_vec();
        let mut unsuccessful = failed(1, b"private engine text");
        unsuccessful.stdout = archive;
        for output in [dirty, unsuccessful] {
            let mut engine = FakeRun::strict();
            engine.script(EXPORT, output);
            let (result, _) = trace_evidence("export-header-exit", Engine::Docker, engine, |run| {
                collect_headers(run, "test-view")
            });
            assert_eq!(result, Err(Refusal::Missing("engine_exit")));
        }
    }

    #[test]
    fn archive_refusal_is_kept_when_the_engine_also_fails() {
        let mut output = failed(1, b"private engine text");
        output.stdout = tar(&[("unknown::name", b'x', "", "")]);
        let mut engine = FakeRun::strict();
        engine.script(EXPORT, output);
        let (result, _) =
            trace_evidence("export-header-unsupported", Engine::Docker, engine, |run| {
                collect_headers(run, "test-view")
            });
        assert_eq!(result, Err(Refusal::Reject("unsupported_tar")));
    }

    #[test]
    fn a_failed_engine_owns_empty_or_truncated_streams() {
        for bytes in [b"".as_slice(), &tar(&[("file", b'0', "", "")])[..512]] {
            let mut output = failed(1, b"private engine text");
            output.stdout = bytes.to_vec();
            let mut engine = FakeRun::strict();
            engine.script(EXPORT, output);
            let (result, _) =
                trace_evidence("export-header-truncated", Engine::Docker, engine, |run| {
                    collect_headers(run, "test-view")
                });
            assert_eq!(result, Err(Refusal::Missing("engine_exit")));
        }
    }

    #[test]
    fn a_clean_engine_with_a_short_stream_is_still_refused() {
        let mut engine = FakeRun::strict();
        engine.script(EXPORT, ok(&tar(&[("file", b'0', "", "")])[..1024]));
        let (result, _) = trace_evidence("export-header-short", Engine::Docker, engine, |run| {
            collect_headers(run, "test-view")
        });
        assert_eq!(result, Err(Refusal::Reject("malformed_archive")));
    }

    #[test]
    fn failure_record_keeps_cleanup_state_and_only_closed_labels() {
        assert_eq!(
            failed_record(Some(&Refusal::Reject("unsupported_tar")), "missing"),
            "status=diagnostic_failed label=unsupported_tar cleanup=missing",
        );
        assert_eq!(
            failed_record(Some(&Refusal::Reject("private::text")), "pass"),
            "status=diagnostic_failed label=venue_identity cleanup=pass",
        );
        assert_eq!(
            failed_record(None, "missing"),
            "status=diagnostic_failed label=cleanup cleanup=missing",
        );
    }
}
