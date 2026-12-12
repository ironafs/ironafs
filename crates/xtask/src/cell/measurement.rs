// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Disposable install-isolation measurements. The ignored test is the entry point.

mod evidence;
mod first_push;
mod host;
mod host_tools;
mod identity;
mod installer;
mod quota;
mod quota_evidence;
mod quota_policy;
mod quota_snapshot;
mod readback;
mod redirects;
mod sha256;
mod tests;

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use crate::cell::archive::{measure_bytes, measure_one};
use crate::cell::definition::{self, Arch, Definition, Digest, PackagePin};
use crate::cell::install::{self, PACKAGE_STAGE};
use crate::cell::runtime::{Engine, EngineRun, Ran, Run, Step, run_bytes, run_step};
use crate::cell::state::{self, Object, RunDir, State};
use crate::cell::{Failure, pin};
use crate::{check, files, json};

use self::evidence::{Evidence, Sanitizer};

const INPUT: &str = "/ironafs-cell-input";
const WORK: &str = "/ironafs-cell-work";
const PROBE_DEB: &str = "ironafs-isolation-probe_1_all.deb";
const PORT: &str = "32469";
const MARKERS: [&str; 3] = ["pre", "isolated", "post"];
const STREAM_LIMIT: u64 = 1 << 30;
const PRISTINE_REVISION: &str = "67a11eb7";
const ENV: [&str; 5] = [
    "env",
    "-i",
    "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
    "LC_ALL=C",
    "DEBIAN_FRONTEND=noninteractive",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Observation {
    Pass,
    Reject,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Qualify,
    Reject,
    Inconclusive,
}

impl Decision {
    const fn text(self) -> &'static str {
        match self {
            Self::Qualify => "qualify",
            Self::Reject => "reject",
            Self::Inconclusive => "inconclusive",
        }
    }
}

fn classify(evidence: &[Observation]) -> Decision {
    if evidence.contains(&Observation::Reject) {
        Decision::Reject
    } else if evidence.is_empty() || evidence.contains(&Observation::Missing) {
        Decision::Inconclusive
    } else {
        Decision::Qualify
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Probe {
    Connected,
    Refused,
    Missing,
}

fn probe_receipts(
    run: &mut impl Run,
    peer: &str,
    namespace: &str,
    probe: [Probe; 3],
) -> Result<(Observation, Vec<&'static str>), Failure> {
    let logs = run_step(run, &Step::new("read listener receipts", ["logs", peer]))?;
    Ok(receipts(&logs, namespace, probe))
}

fn receipts(log: &str, namespace: &str, probe: [Probe; 3]) -> (Observation, Vec<&'static str>) {
    let [pre, isolated, post] = probe;
    let mut lines = log.lines();
    let same = lines.next() == Some(namespace);
    let markers: Vec<_> = lines.collect();
    let observation = if isolated == Probe::Connected || markers.contains(&"isolated") {
        Observation::Reject
    } else if same
        && markers == ["pre", "post"]
        && (pre, isolated, post) == (Probe::Connected, Probe::Refused, Probe::Connected)
    {
        Observation::Pass
    } else {
        Observation::Missing
    };
    let allowlisted = markers
        .into_iter()
        .filter_map(|marker| MARKERS.into_iter().find(|expected| *expected == marker))
        .collect();
    (observation, allowlisted)
}

/// Emits selected observations, command arguments and first-push diagnostics.
struct Trace<R> {
    run: R,
    engine: Engine,
    output: Evidence,
    handoff: Option<PathBuf>,
    pulls: usize,
    image_measure: Option<identity::ImageMeasure>,
    verified_release: Option<Vec<u8>>,
    observations: Vec<Observation>,
    engine_diagnostics: Option<EngineDiagnostics>,
}

#[derive(Default)]
struct EngineDiagnostics {
    sequence: usize,
    failed: bool,
    successful: Vec<EngineDiagnostic>,
}

struct EngineDiagnostic {
    key: String,
    exit: Option<i32>,
    stdout_bytes: Option<usize>,
    stderr_bytes: Option<usize>,
    stderr_lines: Option<usize>,
    stderr: &'static str,
    secret: bool,
}

impl EngineDiagnostic {
    const WITHHELD: &str = "<withheld>";
    const UNAVAILABLE: &str = "<unavailable>";
    const EMPTY: &str = "<empty>";
    const NONEMPTY: &str = "<nonempty>";

    fn capture(key: String, step: &Step, ran: Option<&Ran>, streamed_bytes: Option<usize>) -> Self {
        let public = ran.filter(|_| !step.secret);
        let stderr = public.map(|ran| ran.stderr.as_slice());
        Self {
            key,
            exit: ran.and_then(|ran| ran.code),
            stdout_bytes: if step.secret {
                None
            } else {
                streamed_bytes.or_else(|| public.map(|ran| ran.stdout.len()))
            },
            stderr_bytes: stderr.map(<[u8]>::len),
            stderr_lines: stderr.map(|bytes| bytes.split_inclusive(|byte| *byte == b'\n').count()),
            stderr: match stderr {
                _ if step.secret => Self::WITHHELD,
                None => Self::UNAVAILABLE,
                Some([]) => Self::EMPTY,
                Some(_) => Self::NONEMPTY,
            },
            secret: step.secret,
        }
    }

    fn record(&self, output: &mut Evidence) -> Result<(), Failure> {
        let key = &self.key;
        let count = |value: Option<usize>| {
            value.map_or_else(
                || {
                    if self.secret {
                        "withheld"
                    } else {
                        "unavailable"
                    }
                    .to_owned()
                },
                |value| value.to_string(),
            )
        };
        output.note(&format!("{key}_exit"), format_args!("{:?}", self.exit))?;
        output.note(&format!("{key}_stdout_bytes"), count(self.stdout_bytes))?;
        output.note(&format!("{key}_stderr_bytes"), count(self.stderr_bytes))?;
        output.note(&format!("{key}_stderr_lines"), count(self.stderr_lines))?;
        output.note_sanitized(&format!("{key}_stderr"), self.stderr)
    }
}

impl<R> Trace<R> {
    fn note(&mut self, key: &str, value: impl std::fmt::Display) -> Result<(), Failure> {
        self.output.note(key, value)
    }

    fn observe(&mut self, key: &str, value: Observation) -> Result<(), Failure> {
        self.observations.push(value);
        self.note(key, format_args!("{value:?}"))
    }

    fn result(&mut self, key: &str, result: Result<Observation, Failure>) -> Result<(), Failure> {
        match result {
            Ok(value) => self.observe(key, value),
            Err(failure) => {
                self.note("missing", failure_kind(&failure))?;
                self.observe(key, Observation::Missing)
            }
        }
    }

    fn command_result(
        &mut self,
        step: &Step,
        result: &Result<Ran, Failure>,
    ) -> Result<(), Failure> {
        let args: Vec<_> = if step.secret {
            vec!["<withheld>".to_owned(); step.args.len()]
        } else {
            step.args
                .iter()
                .enumerate()
                .map(|(index, arg)| match step.object_id_label {
                    Some((position, role)) if index == position => role.to_owned(),
                    _ => self.output.sanitizer.redact(&arg.to_string_lossy()),
                })
                .collect()
        };
        let status = result.as_ref().ok().and_then(|ran| ran.code);
        self.note(
            "command",
            format_args!("{:?} argv={args:?} exit={status:?}", step.name),
        )
    }

    fn record_engine_result(
        &mut self,
        step: &Step,
        result: &Result<Ran, Failure>,
        fixed_key: Option<&str>,
        streamed_bytes: Option<usize>,
    ) -> Result<(), Failure> {
        let numbered_key = if let Some(trace) = &mut self.engine_diagnostics {
            trace.sequence = trace
                .sequence
                .checked_add(1)
                .ok_or_else(|| missing("engine diagnostics"))?;
            let slug: String = step
                .name
                .bytes()
                .map(|byte| {
                    if byte.is_ascii_alphanumeric() {
                        char::from(byte.to_ascii_lowercase())
                    } else {
                        '_'
                    }
                })
                .collect();
            Some(format!("engine_{}_{slug}", trace.sequence))
        } else {
            None
        };
        let Some(key) = fixed_key.map(str::to_owned).or(numbered_key) else {
            return Ok(());
        };
        let ran = result.as_ref().ok();
        let diagnostic = EngineDiagnostic::capture(key, step, ran, streamed_bytes);
        if let Some(trace) = &mut self.engine_diagnostics
            && fixed_key.is_none()
        {
            if ran.is_some_and(|ran| ran.success && ran.code == Some(0)) {
                // A check can refuse a join over several successful commands.
                trace.successful.push(diagnostic);
                return Ok(());
            }
            trace.failed = true;
        }
        diagnostic.record(&mut self.output)
    }
}

impl<R: Run> Trace<R> {
    /// Returns evidence failures separately from the runner's result.
    fn run_command(
        &mut self,
        step: &Step,
        diagnostic_key: Option<&str>,
    ) -> Result<Result<Ran, Failure>, Failure> {
        let result = self.run.run(step);
        if step.name == "pull image" && result.as_ref().is_ok_and(|ran| ran.success) {
            self.pulls += 1;
        }
        if step.name == "verify release" {
            self.verified_release = result
                .as_ref()
                .ok()
                .filter(|ran| ran.success && crate::cell::index::signers(&ran.stderr).is_ok())
                .map(|ran| ran.stdout.clone());
        }
        self.command_result(step, &result)?;
        self.record_engine_result(step, &result, diagnostic_key, None)?;
        Ok(result)
    }
}

impl<R: Run> Run for Trace<R> {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        self.run_command(step, None)?
    }

    fn stream(
        &mut self,
        step: &Step,
        read: impl FnOnce(&mut dyn Read) -> bool + Send,
    ) -> Result<Ran, Failure> {
        let mut bytes = None;
        let result = self.run.stream(step, |reader| {
            let mut reader = reader.take(u64::MAX);
            let result = read(&mut reader);
            bytes = usize::try_from(u64::MAX - reader.limit()).ok();
            result
        });
        self.command_result(step, &result)?;
        self.record_engine_result(step, &result, None, bytes)?;
        result
    }
}

fn failure_kind(failure: &Failure) -> &'static str {
    match failure {
        Failure::Step { name, .. } => name,
        Failure::UnexpectedOutput { step, .. }
        | Failure::OutputLimit { step, .. }
        | Failure::AptReported { step, .. }
        | Failure::Stderr { step, .. } => step,
        Failure::Io { operation, .. } => operation,
        Failure::EngineNotFound(_) => "engine unavailable",
        Failure::Definition(_) => "pin definition",
        Failure::Install(_) => "checked package acquisition",
        Failure::Teardown(_) | Failure::AndTeardown { .. } => "teardown",
        _ => "pinned acquisition prerequisite",
    }
}

fn missing(step: &'static str) -> Failure {
    Failure::UnexpectedOutput { step, line: 1 }
}

fn exec(container: &str, name: &'static str, args: &[&str]) -> Step {
    let mut step = Step::new(name, ["exec", container]);
    step.args.extend(ENV.map(OsString::from));
    step.args.extend(args.iter().map(OsString::from));
    step
}

fn inspect(
    run: &mut impl Run,
    name: &'static str,
    kind: &str,
    object: &str,
    template: &str,
) -> Result<String, Failure> {
    run_step(
        run,
        &Step::new(name, [kind, "inspect", "--format", template, object]),
    )
}

fn object_id(text: &str) -> Option<&str> {
    let id = text.trim();
    Digest::parse_hex(id.strip_prefix("sha256:").unwrap_or(id)).map(|_| id)
}

fn native_arch() -> Option<Arch> {
    match std::env::consts::ARCH {
        "x86_64" => Some(Arch::Amd64),
        "aarch64" => Some(Arch::Arm64),
        _ => None,
    }
}

/// The anonymous pinned image and its projected config fields.
struct Base {
    id: String,
    cmd: String,
    config: String,
}

impl Base {
    const CONFIG: &str = concat!(
        "{{json .Config.Entrypoint}}\n{{json .Config.Cmd}}\n{{json .Config.User}}\n",
        "{{json .Config.WorkingDir}}\n{{len .Config.Volumes}}\n{{len .Config.Env}}",
        "{{range .Config.Env}}{{if eq . ",
        "\"PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\"",
        "}} PATH{{else}} unknown{{end}}{{end}}",
    );

    fn inspect<R: Run>(run: &mut Trace<R>, reference: &str, arch: Arch) -> Result<Self, Failure> {
        let fields = inspect(
            run,
            "inspect pinned base fields",
            "image",
            reference,
            "{{.Id}} {{.Os}} {{.Architecture}}",
        )?;
        let mut parts = fields.split_ascii_whitespace();
        let id = parts
            .next()
            .and_then(object_id)
            .ok_or_else(|| missing("base image id"))?;
        if parts.next() != Some("linux")
            || parts.next() != Some(arch.debian())
            || parts.next().is_some()
        {
            return Err(missing("base image platform"));
        }
        let config = inspect(run, "inspect pinned base config", "image", id, Self::CONFIG)?;
        let mut lines = config.lines();
        if !matches!(lines.next(), Some("null" | "[]")) {
            return Err(missing("base image entrypoint"));
        }
        let Some(cmd @ ("[\"bash\"]" | "[\"/bin/bash\"]")) = lines.next() else {
            return Err(missing("base image command"));
        };
        if !matches!(lines.next(), Some("\"\"" | "\"0\""))
            || lines.next() != Some("\"\"")
            || lines.next() != Some("0")
            || lines.next() != Some("1 PATH")
            || lines.next().is_some()
        {
            return Err(missing("base image config"));
        }
        run.note("base_image", format_args!("{id} linux/{}", arch.debian()))?;
        run.note(
            "base_config",
            "pinned command, root user, default workdir, no volumes, only base PATH",
        )?;
        Ok(Self {
            id: id.to_owned(),
            cmd: cmd.to_owned(),
            config,
        })
    }
}

fn write_package(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), Failure> {
    let path = dir.join(name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(Failure::io("write create-new handoff archive", &path))
}

struct Package {
    name: String,
    bytes: u64,
    digest: Digest,
}

impl Package {
    fn verify(&self, run: &mut impl Run, container: &str) -> Result<(), Failure> {
        let path = format!("{INPUT}/{}", self.name);
        let actual = measure_one(run, "verify installer input", container, &path)?;
        if actual.size != self.bytes || actual.sha256 != self.digest {
            return Err(missing("handoff size or digest mismatch"));
        }
        Ok(())
    }
}

struct Prepared {
    base: Base,
    definition: Definition,
    packages: Vec<Package>,
    probe: Package,
}

fn transfer_packages<R: Run>(
    run: &mut Trace<R>,
    acquisition: &str,
    handoff: &Path,
    checked: Vec<(&PackagePin, u64)>,
) -> Result<Vec<Package>, Failure> {
    let mut packages = Vec::new();
    for (pin, size) in checked {
        let name = pin.local_file();
        let path = format!("{PACKAGE_STAGE}/{name}");
        let mut step = Step::new(
            "transfer checked package",
            ["exec", acquisition, "cat", "--", &path],
        );
        step.limit = usize::try_from(size).map_err(|_| missing("handoff size"))?;
        let bytes = run_bytes(run, &step)?;
        if u64::try_from(bytes.len()).ok() != Some(size) {
            return Err(missing("handoff byte count"));
        }
        write_package(handoff, &name, &bytes)?;
        run.note(
            "checked_archive",
            format_args!("{name} {size} {}", pin.sha256),
        )?;
        packages.push(Package {
            name,
            bytes: size,
            digest: pin.sha256,
        });
    }
    Ok(packages)
}

fn check_other_platform<R: Run>(
    run: &mut Trace<R>,
    reference: &str,
    arch: Arch,
) -> Result<(), Failure> {
    let wrong_arch = match arch {
        Arch::Amd64 => Arch::Arm64,
        Arch::Arm64 => Arch::Amd64,
    };
    let refused = crate::cell::archive::wrong_platform_refused(run, reference, wrong_arch);
    run.result(
        "wrong_platform_refusal",
        refused.map(|refused| {
            if refused {
                Observation::Pass
            } else {
                Observation::Missing
            }
        }),
    )
}

fn prepare<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    arch: Arch,
    handoff: &Path,
    owner: &str,
) -> Result<Prepared, Failure> {
    host::guard(handoff, owner)?;
    let (original, definition) = definition::load(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .as_path(),
    )?;
    let reference = identity::begin(run, &definition, arch, &dir.root)?;
    let pins = pin::resolve_arch(run, &definition, dir, state, arch);
    let builder = format!("ironafs-cell-{}-pin-{}", dir.id, arch.debian());
    identity::note_acquisition(run, "cold", &reference, &builder)?;
    let pins = pins?;
    redirects::measure(run, &definition, arch, &builder)?;
    let base = Base::inspect(run, &reference, arch)?;
    run.observe(
        "cold_pull",
        if run.pulls == 1 {
            Observation::Pass
        } else {
            Observation::Missing
        },
    )?;
    let saved = readback::image_save(
        run,
        &base,
        arch,
        &builder,
        "save base after first acquisition",
    );
    run.result("first_image_save", saved)?;
    check_other_platform(run, &reference, arch)?;
    let original_digest = measure_bytes(run, "hash original pins", &builder, original.as_bytes())?;
    run.note("original_pin_digest", original_digest)?;
    let packages: Vec<_> = definition
        .packages
        .into_iter()
        .filter(|pin| pin.arch != arch)
        .chain(pins.into_iter().map(|p| PackagePin {
            arch,
            name: p.name,
            version: p.version,
            sha256: p.sha256,
            filename: p.filename,
        }))
        .collect();
    let derived = pin::render(&original, &packages);
    let derived_digest = measure_bytes(run, "hash derived pins", &builder, derived.as_bytes())?;
    run.note("derived_pin_digest", derived_digest)?;
    for pin in packages.iter().filter(|pin| pin.arch == arch) {
        run.note(
            "derived_pin",
            format_args!(
                "{} {} {} {}",
                pin.arch.debian(),
                pin.name,
                pin.version,
                pin.sha256
            ),
        )?;
    }
    let definition = definition::parse(&derived).map_err(Failure::Definition)?;
    host::guard(handoff, owner)?;
    let acquisition = format!("ironafs-cell-{}-builder", dir.id);
    let checked = install::acquire(run, &definition, arch, dir, state, &acquisition);
    identity::note_acquisition(run, "warm", &reference, &acquisition)?;
    let checked = checked?;
    run.observe(
        "warm_inspect",
        if run.pulls == 1 {
            Observation::Pass
        } else {
            Observation::Missing
        },
    )?;
    let saved = readback::image_save(
        run,
        &base,
        arch,
        &builder,
        "save base after warm acquisition",
    );
    run.result("warm_image_save", saved)?;
    let packages = transfer_packages(run, &acquisition, handoff, checked.expected)?;
    let probe = installer::build_probe(run, &acquisition, handoff)?;
    for container in [&builder, &acquisition] {
        run_step(
            run,
            &Step::new("end acquisition", ["stop", "--time", "5", container]),
        )?;
    }
    Ok(Prepared {
        base,
        definition,
        packages,
        probe,
    })
}

fn run_cases<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    arch: Arch,
    handoff: &Path,
    owner: &str,
) -> Result<(), Failure> {
    let prepared = prepare(run, dir, state, arch, handoff, owner)?;
    host::guard(handoff, owner)?;
    let quota = quota::measure(run, dir, state, &prepared.base.id);
    run.result("quota_cases", quota)?;
    installer::measure(run, dir, state, &prepared, arch, handoff)?;
    if let Err(error) = quota_snapshot::measure(run, dir, &prepared, arch) {
        run.note(
            "tmpfs_boundary",
            format_args!("missing reason={}", failure_kind(&error)),
        )?;
    }
    Ok(())
}

#[test]
#[ignore = "disposable engine measurement; requires a provisioned dedicated venue"]
fn measure_isolation() {
    let evidence = std::env::var_os("IRONAFS_CELL_MEASUREMENT_EVIDENCE").map_or_else(
        || PathBuf::from("cell-isolation-evidence.txt"),
        PathBuf::from,
    );
    let target = std::env::var_os("IRONAFS_CELL_MEASUREMENT_TARGET").map(PathBuf::from);
    let sanitizer = Sanitizer::host(target.as_deref());
    let decision =
        host::measure(&evidence, target.as_deref(), sanitizer.clone()).unwrap_or_else(|failure| {
            let message = format!(
                "could not write measurement evidence ({})",
                failure_kind(&failure)
            );
            panic!("{}", sanitizer.single_line(&message));
        });
    assert!(
        decision == Decision::Qualify,
        "{}",
        sanitizer.single_line(&format!(
            "measurement {}; see the cell isolation evidence",
            decision.text()
        ))
    );
}
