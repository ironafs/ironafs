// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dedicated hosted entry and publication check for native base measurements.

use super::*;
use crate::{check, files::Staging};

#[cfg(test)]
mod tests;

const MANIFEST: &str = "crates/xtask/cell/measurement-first-push/manifest.json";
const PINS: &str = "crates/xtask/cell/pins.txt";
const PIN: &str = "482bcc58dc8033dfa99f49981d5830f2f48d17d6b7db8b86b2c90f73e13592af";
const CAPTURE: &str = "cell-first-push-evidence.txt";
const STAGE: &str = "ironafs-cell-first-push";
const VERIFIED: &str = "verified-frame";

struct Job<'a> {
    root: &'a Path,
    stage: PathBuf,
    revision: String,
    venue: String,
    expected: Digest,
}

fn checkout_root() -> Result<&'static Path, &'static str> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root")
}

impl Job<'_> {
    fn new() -> Result<Self, &'static str> {
        let root = checkout_root()?;
        let home = std::env::var_os("HOME").ok_or("job home")?;
        let stage = stage_path(Path::new(&home))?;
        let revision = std::env::var("GITHUB_SHA").map_err(|_| "job revision")?;
        let venue = std::env::var("IRONAFS_CELL_MEASUREMENT_VENUE").map_err(|_| "job venue")?;
        if !evidence::first_push::lowercase_revision(&revision)
            || !inputs::VENUES.iter().any(|(name, _)| *name == venue)
        {
            return Err("job identity");
        }
        let root_text = root.to_str().ok_or("checkout encoding")?;
        let head = host::host_output("git", &["-C", root_text, "rev-parse", "--verify", "HEAD"])
            .map_err(|_| "checkout revision")?;
        if head.strip_suffix('\n') != Some(&revision) {
            return Err("checkout revision");
        }
        let expected = Digest::parse_hex(PIN).ok_or("compiled manifest pin")?;
        Ok(Self {
            root,
            stage,
            revision,
            venue,
            expected,
        })
    }

    fn paths(&self) -> Sanitizer {
        let mut paths = Sanitizer::host(Some(&self.stage));
        paths.add_path(self.root, "<private-workspace>");
        paths.add_path(&self.root.join(CAPTURE), "<private-evidence>");
        if let Some(path) = std::env::var_os("RUNNER_TEMP") {
            paths.add_path(Path::new(&path), "<private-temp>");
        }
        paths
    }
}

fn stage_path(home: &Path) -> Result<PathBuf, &'static str> {
    if !home.is_absolute() {
        return Err("job home");
    }
    Ok(home.join(STAGE))
}

#[test]
#[ignore = "first-push native measurement; requires a dedicated hosted venue"]
fn measure_first_push() {
    assert!(
        Job::new()
            .and_then(|job| measure_job(&job))
            .is_ok_and(|result| result == Decision::Qualify),
        "first-push measurement did not qualify"
    );
}

#[test]
#[ignore = "first-push job publication; requires its capture file"]
fn validate_first_push_frame() {
    assert!(
        Job::new()
            .and_then(|job| {
                let pin = std::env::var("IRONAFS_FIRST_PUSH_FRAME_PIN")
                    .map_err(|_| "publication manifest pin")?;
                publish(&job, &pin)
            })
            .is_ok(),
        "first-push frame unavailable or invalid"
    );
}

#[test]
#[ignore = "offline replay of an archived first-push frame"]
fn replay_first_push_frame() -> Result<(), &'static str> {
    let file = std::env::var_os("IRONAFS_FIRST_PUSH_FRAME");
    let expectation = std::env::var("IRONAFS_FIRST_PUSH_FRAME_EXPECT")
        .map_err(|_| "missing IRONAFS_FIRST_PUSH_FRAME_EXPECT")?;
    replay_frame(file.as_deref().map(Path::new), &expectation)
}

fn replay_frame(file: Option<&Path>, expectation: &str) -> Result<(), &'static str> {
    let replay = || {
        let file = file.ok_or("frame file")?;
        let revision =
            std::env::var("IRONAFS_FIRST_PUSH_FRAME_REVISION").map_err(|_| "frame revision")?;
        let venue = std::env::var("IRONAFS_CELL_MEASUREMENT_VENUE").map_err(|_| "frame venue")?;
        let expected = std::env::var("IRONAFS_FIRST_PUSH_FRAME_PIN")
            .ok()
            .and_then(|pin| Digest::parse_hex(&pin))
            .ok_or("publication manifest pin")?;
        let paths = match std::env::var("IRONAFS_FIRST_PUSH_SANITIZER").as_deref() {
            Ok("empty") => Sanitizer::default(),
            Ok("hosted") => {
                let workspace = std::env::var_os("GITHUB_WORKSPACE").ok_or("job workspace")?;
                let stage = std::env::var_os("IRONAFS_FIRST_PUSH_STAGE").ok_or("job stage")?;
                std::env::var_os("RUNNER_TEMP").ok_or("job temp")?;
                let job = Job {
                    root: Path::new(&workspace),
                    stage: PathBuf::from(stage),
                    revision: revision.clone(),
                    venue: venue.clone(),
                    expected,
                };
                let mut paths = job.paths();
                // The hosted stage is a direct child of the original job home.
                paths.add_path(job.stage.parent().ok_or("job home")?, "<private-home>");
                paths
            }
            _ => return Err("frame sanitizer"),
        };
        validate_file(file, &revision, &venue, expected, &paths, checkout_root()?)
    };
    let outcome = match replay()?.decision {
        Ok(decision) => {
            println!("{decision:?}");
            format!("{decision:?}")
        }
        Err(error) => {
            println!("{error}");
            format!("error:{error}")
        }
    };
    if expectation != outcome {
        return Err("mismatched IRONAFS_FIRST_PUSH_FRAME_EXPECT");
    }
    Ok(())
}

fn publish(job: &Job<'_>, comparison_pin: &str) -> Result<(), &'static str> {
    if Digest::parse_hex(comparison_pin) != Some(job.expected) {
        return Err("publication manifest pin");
    }
    let frame = validate_file(
        &job.root.join(CAPTURE),
        &job.revision,
        &job.venue,
        job.expected,
        &job.paths(),
        job.root,
    )?;
    frame.decision?;
    private_file(&job.stage.join(VERIFIED))
        .and_then(|mut file| file.write_all(&frame.bytes))
        .map_err(|_| "verified frame file")
}

/// Only a decision or a validation error can satisfy a replay expectation.
struct Frame {
    bytes: Vec<u8>,
    decision: Result<Decision, &'static str>,
}

/// Replay uses the archived job layout for redaction and the local checkout
/// for the pinned inputs. Publication uses the same checkout for both.
fn validate_file(
    file: &Path,
    revision: &str,
    venue: &str,
    expected: Digest,
    paths: &Sanitizer,
    root: &Path,
) -> Result<Frame, &'static str> {
    let bytes = bounded_file(file, evidence::first_push::LIMIT).map_err(|_| "frame file")?;
    let load = || {
        let (manifest, pins) = read_inputs(root).map_err(|_| "publication input files")?;
        let hasher = host_tools::HostHash::resolve().ok_or("publication host hash")?;
        inputs::load(&manifest, expected, &pins, |bytes| hasher.hash(bytes))
    };
    // Only some frames need the pinned inputs. If requested, they must load.
    let mut setup = Ok(());
    let decision = evidence::first_push::validate(&bytes, revision, venue, expected, paths, || {
        load().inspect_err(|&error| setup = Err(error))
    });
    setup?;
    Ok(Frame { bytes, decision })
}

fn private_file(path: &Path) -> io::Result<File> {
    let file = files::Disk.create_new(path)?;
    files::Disk.make_readable(&file)?;
    Ok(file)
}

fn bounded_file(path: &Path, limit: usize) -> Checked<Vec<u8>> {
    let missing = |_| Refusal::Missing("bounded input file");
    let file = open_no_follow(path).map_err(missing)?;
    if !regular_file(&file.metadata().map_err(missing)?) {
        return Err(Refusal::Missing("bounded input file"));
    }
    let mut bytes = Vec::new();
    file.take((limit as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(missing)?;
    if bytes.len() > limit {
        return Err(Refusal::Reject("bounded input length"));
    }
    Ok(bytes)
}

#[cfg(any(
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
fn open_no_follow(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;

    // O_NOFOLLOW protects the final component. O_NONBLOCK makes opening a
    // substituted FIFO safe before checking the open descriptor's type.
    #[cfg(target_os = "macos")]
    let (no_follow, nonblock) = (0x100, 0x4);
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let (no_follow, nonblock) = (0x2_0000, 0x800);
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let (no_follow, nonblock) = (0x8000, 0x800);
    OpenOptions::new()
        .read(true)
        .custom_flags(no_follow | nonblock)
        .open(path)
}

#[cfg(windows)]
fn open_no_follow(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;

    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
)))]
fn open_no_follow(_path: &Path) -> io::Result<File> {
    Err(io::ErrorKind::Unsupported.into())
}

fn regular_file(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;

        const REPARSE_POINT: u32 = 0x0000_0400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    metadata.is_file()
}

fn read_inputs(root: &Path) -> Checked<(Vec<u8>, Vec<u8>)> {
    Ok((
        bounded_file(&root.join(MANIFEST), inputs::MANIFEST_LIMIT)?,
        bounded_file(&root.join(PINS), inputs::PINS_LIMIT)?,
    ))
}

fn scratch(job: &Job<'_>) -> Checked<PathBuf> {
    if !cfg!(target_os = "linux") {
        return Err(Refusal::Missing("native Linux measurement"));
    }
    let uid = host::host_output("id", &["-u"]).map_err(|_| Refusal::Missing("host uid"))?;
    host::guard(&job.stage, uid.trim())
        .map_err(|_| Refusal::Missing("private measurement target"))?;
    let scratch = job.stage.join("measurement");
    state::private_dir_builder()
        .create(&scratch)
        .map_err(|_| Refusal::Missing("measurement scratch"))?;
    Ok(scratch)
}

fn measure_job(job: &Job<'_>) -> Result<Decision, &'static str> {
    let capture = private_file(&job.root.join(CAPTURE)).map_err(|_| "create evidence")?;
    let mut output = Evidence::begin(capture, &job.revision, &job.venue, job.paths())
        .map_err(|_| "begin evidence")?;
    announce(&mut output, job.expected).map_err(|_| "announce input")?;
    let scratch = match scratch(job) {
        Ok(scratch) => scratch,
        Err(refusal) => {
            record_packet(&mut output, "not_checked", None)
                .map_err(|_| "record unchecked input")?;
            return finish(output, Err(refusal), "not_checked");
        }
    };
    let host_hash = host_tools::HostHash::resolve();
    let hash = |bytes: &[u8]| host_hash.as_ref().ok_or("missing")?.hash(bytes);
    let inherited = || {
        host_hash
            .as_ref()
            .ok_or("missing")?
            .inherited_control(&scratch)
    };
    let connect = || {
        let engine = Engine::Docker;
        if !host::local_connection(engine) || !check::in_path(engine.program()) {
            return Err(Refusal::Missing("local Docker engine"));
        }
        EngineRun::new(engine, &scratch).map_err(|_| Refusal::Missing("engine scratch"))
    };
    let (output, result, preserve) = run_packet(
        output,
        job,
        &scratch,
        &hash,
        inherited,
        (native_arch(), || read_inputs(job.root)),
        connect,
    );
    finish(output, result, clean_scratch(&scratch, preserve))
}

fn clean_scratch(scratch: &Path, preserve: bool) -> &'static str {
    if !preserve && fs::remove_dir_all(scratch).is_ok() {
        "pass"
    } else {
        "missing"
    }
}

fn run_packet<R: Run, M: AsRef<[u8]>, P: AsRef<[u8]>>(
    mut output: Evidence,
    job: &Job<'_>,
    scratch: &Path,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    source: (Option<Arch>, impl FnOnce() -> Checked<(M, P)>),
    connect: impl FnOnce() -> Checked<R>,
) -> (Evidence, Checked<Option<fresh::CheckedBase>>, bool) {
    let packet = (|| {
        let (native, read) = source;
        let inputs = check_packet(&mut output, job.expected, hash, inherited, read)?;
        let arch = native.ok_or(Refusal::Missing("native pinned platform"))?;
        Ok((inputs, arch))
    })();
    let (packet, arch) = match packet {
        Ok(packet) => packet,
        Err(refusal) => return (output, Err(refusal), false),
    };
    let engine = Engine::Docker;
    let prepared = (|| {
        let plan = fresh::Qualification::select(&mut output, &packet, &job.venue, arch)?;
        let runner = connect()?;
        input_note(&mut output, "engine", engine.program())?;
        let dir = RunDir::create_new(scratch, std::process::id())
            .map_err(|_| Refusal::Missing("identity journal"))?;
        Ok((plan, runner, dir))
    })();
    let (plan, runner, dir) = match prepared {
        Ok(ready) => ready,
        Err(refusal) => return (output, Err(refusal), false),
    };
    output.sanitizer.add_path(&dir.root, "<private-run>");
    let mut run = Trace {
        run: runner,
        engine,
        output,
        handoff: None,
        pulls: 0,
        image_measure: None,
        verified_release: None,
        observations: Vec::new(),
        engine_diagnostics: None,
    };
    let result = with_identity(&mut run, &dir, |run, state| {
        plan.measure(run, &dir, state, hash)
    });
    // A retained run directory contains the ownership journal for a
    // failed teardown. Removing its parent would lose that record.
    let preserve = !matches!(dir.root.try_exists(), Ok(false));
    (run.output, result, preserve)
}

fn finish(
    mut output: Evidence,
    result: Checked<Option<fresh::CheckedBase>>,
    cleanup: &str,
) -> Result<Decision, &'static str> {
    output
        .note("scratch_cleanup", cleanup)
        .map_err(|_| "record cleanup")?;
    let (kind, decision) = match result {
        Err(refusal) => {
            note_refusal(&mut output, &refusal).map_err(|_| "record refusal")?;
            let decision = if matches!(refusal, Refusal::Reject(_)) {
                Decision::Reject
            } else {
                Decision::Inconclusive
            };
            ("refused", decision)
        }
        Ok(_) if cleanup != "pass" => {
            note_refusal(
                &mut output,
                &Refusal::Missing("measurement scratch cleanup"),
            )
            .map_err(|_| "record refusal")?;
            ("refused", Decision::Inconclusive)
        }
        Ok(Some(base)) => {
            if base.measured_pair {
                output
                    .note(
                        evidence::first_push::HARDLINK_KEY,
                        evidence::first_push::HARDLINK_VALUE,
                    )
                    .map_err(|_| "record hard-link observation")?;
            }
            ("base", Decision::Qualify)
        }
        Ok(None) => ("save_only", Decision::Inconclusive),
    };
    output
        .note("first_push_result", kind)
        .map_err(|_| "record result")?;
    output.finish(decision).map_err(|_| "finish evidence")?;
    Ok(decision)
}
