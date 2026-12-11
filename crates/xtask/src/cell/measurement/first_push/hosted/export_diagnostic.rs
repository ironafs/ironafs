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
    let (result, preserve) = run_probe(job, &scratch);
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

fn run_probe(job: &Job<'_>, scratch: &Path) -> (Checked<String>, bool) {
    let host_hash = host_tools::HostHash::resolve();
    let hash = |bytes: &[u8]| host_hash.as_ref().ok_or("missing")?.hash(bytes);
    let prepared = (|| {
        if !matches!(job.venue.as_str(), AMD64 | ARM64)
            || !host::local_connection(Engine::Docker)
            || !check::in_path(Engine::Docker.program())
        {
            return Err(Refusal::Missing("local Docker venue"));
        }
        let capture =
            private_file(&scratch.join("trace")).map_err(|_| Refusal::Missing("trace"))?;
        let mut output = Evidence::begin(capture, &job.revision, &job.venue, job.paths())
            .map_err(|_| Refusal::Missing("trace"))?;
        let packet = check_packet(
            &mut output,
            job.expected,
            &hash,
            || {
                host_hash
                    .as_ref()
                    .ok_or("missing")?
                    .inherited_control(scratch)
            },
            || read_inputs(job.root),
        )?;
        let arch = native_arch().ok_or(Refusal::Missing("native pinned platform"))?;
        let dir = RunDir::create_new(scratch, std::process::id())
            .map_err(|_| Refusal::Missing("identity journal"))?;
        let engine = EngineRun::new(Engine::Docker, scratch)
            .map_err(|_| Refusal::Missing("engine scratch"))?;
        Ok((output, packet, arch, dir, engine))
    })();
    let (mut output, packet, arch, dir, engine) = match prepared {
        Ok(value) => value,
        Err(refusal) => return (Err(refusal), false),
    };
    let (venue, image) = match launch_plan(&mut output, &packet, &job.venue, arch, fresh::preflight)
    {
        Ok(value) => value,
        Err(refusal) => return (Err(refusal), false),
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
    let result = with_identity(&mut run, &dir, |run, state| {
        let image = verify_image(run, &dir, state, venue, image, &hash)?
            .ok_or(Refusal::Missing("save-only venue"))?;
        let view = image.create_stopped(run, &dir, state)?;
        let headers = collect_headers(run, &view)?;
        Ok(complete(job, arch, venue, &image.id, &headers))
    });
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
