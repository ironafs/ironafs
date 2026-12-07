// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Advisory quota measurements of the signed snapshot on a fresh work mount.

use crate::cell::{archive, ca};

use super::identity::{Field, field_text};
use super::quota_evidence::{
    Expected, FILE_BYTES, Limits, NORMAL, Peaks, boundary_result, brackets, counter_delta,
    effective_settings, fetches, materialized, package_compression, samples, trace_event,
    uptime_seconds, verifier_samples,
};
use super::quota_policy::{RESIDUE, SETUP, UPDATE_SCRIPT, VERIFY_MONITOR, policy, sample_script};
use super::*;

fn payload_digest(bytes: &[u8]) -> Digest {
    let mut digest = sha256::Sha256::new();
    digest.update(bytes);
    digest.finish()
}

struct Case {
    name: &'static str,
    limits: Limits,
    axis: &'static str,
    kind: CaseKind,
}

#[derive(Clone, Copy)]
enum CaseKind {
    Boundary(Expected),
    Rung { mib: u32, repeat: u8 },
}

impl Case {
    fn label(&self, venue: &str, arch: Arch) -> String {
        let label = format!("venue={venue} arch={} case={}", arch.debian(), self.name);
        match self.kind {
            CaseKind::Boundary(_) => label,
            CaseKind::Rung { mib, repeat } => format!("{label} rung_mib={mib} repeat={repeat}"),
        }
    }

    fn ledger_name(&self) -> String {
        match self.kind {
            CaseKind::Boundary(_) => self.name.to_owned(),
            CaseKind::Rung { mib, repeat } => format!("{}-{mib}-{repeat}", self.name),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LadderOutcome {
    Pass,
    Fail,
    Missing,
}

const BYTE_LADDER_MIB: [u32; 4] = [64, 80, 96, 128];
type ByteLadder = [[LadderOutcome; 2]; BYTE_LADDER_MIB.len()];

fn byte_ladder_cases() -> impl Iterator<Item = (u32, u8, Limits)> {
    BYTE_LADDER_MIB
        .into_iter()
        .flat_map(|mib| [1, 2].map(move |repeat| (mib, repeat, (mib * 1024, NORMAL.1))))
}

fn ladder_summary(outcomes: ByteLadder) -> (Option<u32>, bool) {
    use LadderOutcome::{Fail, Pass};

    let mut lowest_passing = None;
    let mut consistent = true;
    for (mib, repeats) in BYTE_LADDER_MIB.into_iter().zip(outcomes) {
        match repeats {
            [Pass, Pass] => {
                lowest_passing.get_or_insert(mib);
            }
            [Fail, Fail] if lowest_passing.is_none() => {}
            _ => consistent = false,
        }
    }
    (lowest_passing, consistent)
}

#[derive(Clone, Copy)]
struct ReplayEvidence {
    has_peaks: bool,
    exhausted: bool,
    max_retained_file: Option<u64>,
}

impl ReplayEvidence {
    fn files_within_limit(&self) -> bool {
        self.max_retained_file
            .is_some_and(|size| size <= FILE_BYTES)
    }

    fn complete(&self) -> bool {
        self.has_peaks && self.files_within_limit()
    }
}

fn ladder_outcome(
    exit: Option<i32>,
    enospc: bool,
    verified: bool,
    downstream: bool,
    evidence: ReplayEvidence,
) -> LadderOutcome {
    if !evidence.complete() {
        return LadderOutcome::Missing;
    }
    match (exit, enospc, verified, downstream, evidence.exhausted) {
        (Some(0), false, true, _, _) => LadderOutcome::Pass,
        (Some(100), true, false, false, true) => LadderOutcome::Fail,
        _ => LadderOutcome::Missing,
    }
}

const SNAPSHOT_BUDGET: u64 = 7 * 60;

fn host_uptime() -> Option<u64> {
    uptime_seconds(&fs::read_to_string("/proc/uptime").ok()?)
}

struct Replay<'a, R> {
    run: &'a mut Trace<R>,
    def: &'a Definition,
    venue: &'a str,
    arch: Arch,
    name: &'a str,
    base: &'a str,
    case: &'a Case,
    deadline: u64,
    baseline: String,
    peaks: Option<Peaks>,
    exit: Option<i32>,
    enospc: bool,
    release_used: bool,
    index_used: bool,
    max_retained_file: Option<u64>,
}

impl<R: Run> Replay<'_, R> {
    fn label(&self) -> String {
        self.case.label(self.venue, self.arch)
    }

    fn launch(&mut self) -> Result<Ran, Failure> {
        let (kib, inodes) = self.case.limits;
        let mount = quota::mount_arg(kib, inodes);
        let platform = format!("linux/{}", self.arch.debian());
        let launched = self.run.run(&Step::new(
            "launch signed quota fixture",
            [
                "run",
                "-d",
                "--name",
                self.name,
                "--pull=never",
                "--network=bridge",
                "--platform",
                &platform,
                "--tmpfs",
                &mount,
                self.base,
                "sleep",
                "infinity",
            ],
        ))?;
        if !launched.success {
            return Ok(launched);
        }
        let output = run_step(
            self.run,
            &exec(
                self.name,
                "inspect signed quota mount",
                &["sh", "-c", &quota::rooted_limits(), "sh", WORK],
            ),
        )?;
        let mount = quota::mount_fields(&output, kib, inodes)
            .map_err(|_| missing("signed quota mount identity"))?;
        let script = sample_script("sample baseline");
        self.baseline = run_step(
            self.run,
            &exec(
                self.name,
                "read clean quota baseline",
                &["sh", "-c", &script, "sh", WORK],
            ),
        )?;
        self.run.note(
            "tmpfs_policy",
            format_args!(
                "{} {mount} image={} snapshot={} release={}",
                self.label(),
                self.base,
                self.def.snapshot.url(),
                self.def.snapshot.release
            ),
        )?;
        Ok(launched)
    }

    fn setup(&mut self) -> Result<Ran, Failure> {
        let (config, source) = policy(self.def, self.arch);
        let mut setup = exec(
            self.name,
            "render snapshot quota policy",
            &["sh", "-c", SETUP, "sh", WORK],
        );
        setup.args.insert(1, "-i".into());
        setup.stdin = Some(config.as_bytes().to_vec());
        let writable = identity::engine_output(self.run, setup)
            .map_err(|_| missing("snapshot quota policy setup"))?;
        let label = self.label();
        let config_digest = payload_digest(config.as_bytes());
        let source_digest = payload_digest(source.as_bytes());
        self.run.note("tmpfs_policy", format_args!(
            "{label} policy_format=1 empty_store=checked config_sha256={config_digest} source_sha256={source_digest} env=cleared locale=C tmpdir={WORK}/tmp fsize={FILE_BYTES} retries=0 languages=none pdiffs=false by_hash=true tls=peer_and_host error_mode=any",
        ))?;
        for line in writable
            .lines()
            .filter(|line| line.starts_with("writable "))
        {
            self.run
                .note("tmpfs_policy", format_args!("{label} {line}"))?;
        }
        let mut write = exec(
            self.name,
            "write quota source",
            &[
                "sh",
                "-c",
                "cat > \"$1/etc/sources.list.d/cell.sources\"",
                "sh",
                WORK,
            ],
        );
        write.args.insert(1, "-i".into());
        write.stdin = Some(source.into_bytes());
        self.run.run(&write)
    }

    fn update(&mut self, step: &Step) -> Result<Ran, Failure> {
        let script = sample_script(UPDATE_SCRIPT);
        let mut call = exec(
            self.name,
            "measure signed quota update",
            &["sh", "-c", &script, "sh", WORK],
        );
        call.limit = 4 << 20;
        call.args.extend(remap(step).args.into_iter().skip(2));
        let ran = self.run.run(&call)?;
        self.exit = ran.code;
        let stderr = std::str::from_utf8(&ran.stderr).unwrap_or("");
        self.enospc = apt_enospc(stderr);
        let stdout = std::str::from_utf8(&ran.stdout).unwrap_or("");
        let text = format!("{}{stdout}", self.baseline);
        self.peaks = samples(&text).ok();
        self.note_payload(stdout, stderr)?;
        Ok(ran)
    }

    fn note_payload(&mut self, stdout: &str, stderr: &str) -> Result<(), Failure> {
        let label = self.label();
        let coverage = "poll_250ms_lower_bound";
        if let Some(peak) = &self.peaks {
            let origin = peak.initial.ms;
            for (phase, sample) in [
                ("baseline", peak.initial),
                ("bytes_peak", peak.bytes),
                ("inode_peak", peak.inodes),
                ("terminal", peak.terminal),
            ] {
                self.run.note(
                    "tmpfs_peak",
                    format_args!(
                        "{label} phase={phase} {} coverage={coverage}",
                        sample.line(origin)
                    ),
                )?;
            }
            if let Some(rx) = counter_delta(stdout, "net", "setup", "terminal") {
                self.run.note(
                    "tmpfs_peak",
                    format_args!(
                        "{label} interface_rx_bytes={rx} coverage=non_loopback_interface_total"
                    ),
                )?;
            }
        } else {
            self.run.note(
                "tmpfs_peak",
                format_args!("{label} missing coverage={coverage}"),
            )?;
        }
        self.note_activity(stdout, stderr, &label)
    }

    fn note_activity(&mut self, stdout: &str, stderr: &str, label: &str) -> Result<(), Failure> {
        let origin = self.def.snapshot.url();
        let file_records = stdout
            .lines()
            .filter_map(|line| line.strip_prefix("file "))
            .map(materialized)
            .collect::<Field<Vec<_>>>();
        self.max_retained_file = file_records
            .as_ref()
            .ok()
            .filter(|_| stdout.lines().any(|line| line.starts_with("exit ")))
            .map(|records| records.iter().map(|(_, size)| *size).max().unwrap_or(0));
        if file_records.is_err() {
            self.run.note(
                "tmpfs_fetch",
                format_args!("{label} event=retained malformed"),
            )?;
        }
        for (path, bytes) in file_records.unwrap_or_default() {
            self.run.note(
                "tmpfs_fetch",
                format_args!("{label} event=retained local={path} bytes={bytes}"),
            )?;
        }
        for line in stdout.lines() {
            if let Some(value) = line
                .strip_prefix("apt_version ")
                .filter(|value| value.len() <= 100)
            {
                self.run.note(
                    "tmpfs_policy",
                    format_args!("{label} apt_version={value:?}"),
                )?;
            } else if line.starts_with("ambient ")
                || line.starts_with("trace ")
                || line.starts_with("outside setup ")
                || line.starts_with("outside terminal ")
            {
                self.run.note(
                    "tmpfs_spill",
                    format_args!("{label} {line} coverage=lower_bound"),
                )?;
            }
        }
        match effective_settings(stderr) {
            Ok(settings) => {
                for (name, value) in settings {
                    self.run.note(
                        "tmpfs_policy",
                        format_args!("{label} apt_worker_setting={name} value={value:?}"),
                    )?;
                }
            }
            Err(error) => self.run.note(
                "tmpfs_policy",
                format_args!("{label} apt_worker_settings={error}"),
            )?,
        }
        self.note_fetches(stderr, &origin, label)?;
        self.note_spill_samples(stdout, stderr, label)
    }

    fn note_fetches(&mut self, stderr: &str, root: &str, label: &str) -> Result<(), Failure> {
        let events = match fetches(stderr, root) {
            Ok(events) => events,
            Err(error) => {
                return self.run.note(
                    "tmpfs_fetch",
                    format_args!("{label} {error} coverage=apt_worker"),
                );
            }
        };
        let suite = &self.def.snapshot.suite;
        let component = &self.def.snapshot.component;
        let index = format!("{component}/binary-{}", self.arch.debian());
        let directory = format!("/dists/{suite}/{index}/");
        let release = format!("/dists/{suite}/InRelease");
        let signed = self
            .run
            .verified_release
            .as_deref()
            .filter(|bytes| payload_digest(bytes) == self.def.snapshot.release);
        for event in events {
            let selection = if event.path.contains("/by-hash/") {
                "by_hash"
            } else {
                "canonical_or_redirect"
            };
            let compression = signed.and_then(|release| {
                let name = event.path.strip_prefix(&directory)?;
                package_compression(release, suite, &index, name)
            });
            let allowed = event.origin
                && (event.path.strip_prefix('/') == Some(self.def.ca.filename.as_str())
                    || event.path == release
                    || compression.is_some());
            let compression = compression.unwrap_or("missing");
            let target_arch = event
                .path
                .split('/')
                .find_map(|part| part.strip_prefix("binary-"))
                .unwrap_or("missing");
            let bytes = event
                .bytes
                .map_or_else(|| "missing".into(), |bytes| bytes.to_string());
            let local = event.local.unwrap_or("missing");
            self.run.output.note("tmpfs_fetch", format_args!(
                "{label} event={} path={} selection={selection} target_arch={target_arch} compression={compression} target_allowed={allowed} apt_size={bytes} local={local}",
                event.event, event.path
            ))?;
        }
        Ok(())
    }

    fn note_spill_samples(
        &mut self,
        stdout: &str,
        stderr: &str,
        label: &str,
    ) -> Result<(), Failure> {
        let outside: Vec<_> = stdout
            .lines()
            .filter(|line| line.starts_with("outside "))
            .collect();
        if let Some(baseline) = outside
            .first()
            .and_then(|line| line.strip_prefix("outside setup "))
        {
            let changed = outside
                .iter()
                .skip(1)
                .filter_map(|line| {
                    line.split_once(' ')?
                        .1
                        .split_once(' ')
                        .map(|(_, values)| values)
                })
                .filter(|values| *values != baseline)
                .count();
            self.run.note("tmpfs_spill", format_args!("{label} mount_samples={} changed_samples={changed} coverage=statfs_lower_bound", outside.len()))?;
        }
        let path_samples = stdout
            .lines()
            .filter(|line| line.starts_with("outside_paths "))
            .count();
        let path_changed = stdout
            .lines()
            .filter(|line| *line == "outside_paths changed")
            .count();
        self.run.note("tmpfs_spill", format_args!("{label} path_samples={path_samples} changed_path_samples={path_changed} coverage=metadata_lower_bound"))?;
        if stdout.lines().any(|line| line == "trace qualified") {
            note_trace(self.run, label, stderr)?;
        }
        Ok(())
    }
}

fn note_trace<R: Run>(run: &mut Trace<R>, label: &str, stderr: &str) -> Result<(), Failure> {
    for (index, (op, zone, paths, outcome)) in stderr
        .lines()
        .map(str::trim)
        .filter_map(trace_event)
        .enumerate()
    {
        if index >= 512 {
            return run.note("tmpfs_spill", format_args!("{label} trace_capped=true"));
        }
        run.note("tmpfs_spill", format_args!("{label} event={op} scope={zone} paths={paths:?} outcome={outcome} coverage=strace_selected"))?;
    }
    Ok(())
}

fn remap(step: &Step) -> Step {
    let mut step = step.clone();
    for arg in &mut step.args {
        for (original, relative) in [
            (ca::DOWNLOADS, "ca-downloads"),
            (ca::STAGE, "ca-stage"),
            (ca::TRUST_DIR, "ca-trust"),
            (archive::apt_lists!(), "lists"),
        ] {
            if let Some(text) = arg.to_str().filter(|text| text.contains(original)) {
                *arg = text.replace(original, &format!("{WORK}/{relative}")).into();
            }
        }
    }
    step
}

impl<R: Run> Run for Replay<'_, R> {
    fn run(&mut self, original: &Step) -> Result<Ran, Failure> {
        if original.name != "remove container" {
            let remaining = host_uptime()
                .and_then(|now| self.deadline.checked_sub(now))
                .unwrap_or(0);
            let reserve = if original.name == "apt-get update" {
                55
            } else {
                20
            };
            if remaining < reserve {
                return Err(missing("signed quota time budget"));
            }
        }
        match original.name {
            "pull image" | "remove image" => {
                return Err(missing("quota replay requires held image"));
            }
            "start builder" => return self.launch(),
            "write sources" => return self.setup(),
            "apt-get update" => return self.update(original),
            "verify release" => self.release_used = true,
            "read index" => self.index_used = true,
            _ => {}
        }
        let mut step = remap(original);
        if original.name == "list sources" {
            for arg in &mut step.args {
                if let Some(text) = arg
                    .to_str()
                    .filter(|text| text.starts_with("etc=/etc/apt\n"))
                {
                    *arg = text.replacen("/etc/apt", &format!("{WORK}/etc"), 1).into();
                }
            }
        }
        let offset = match step.args.as_slice() {
            [exec, interactive, _, ..] if exec == "exec" && interactive == "-i" => Some(3),
            [exec, _, ..] if exec == "exec" => Some(2),
            _ => None,
        };
        if let Some(offset) = offset {
            let mut env = ENV.map(OsString::from).to_vec();
            env.push(format!("TMPDIR={WORK}/tmp").into());
            if original.name == "fetch ca package" {
                env.push(format!("APT_CONFIG={WORK}/apt.conf").into());
            }
            if original.name == "verify release" {
                step.name = "measure quota release verifier";
                env.extend(["sh", "-c", VERIFY_MONITOR, "sh", WORK].map(OsString::from));
            }
            env.extend(["timeout", "-k", "2s", "18s"].map(OsString::from));
            step.args.splice(offset..offset, env);
        }
        let mut ran = self.run.run(&step)?;
        if original.name == "verify release" {
            let (signers, measured) = verifier_samples(&ran.stderr);
            ran.stderr = signers;
            let label = self.label();
            match measured {
                Ok(peaks) => {
                    for (phase, sample) in [
                        ("baseline", peaks.initial),
                        ("bytes_peak", peaks.bytes),
                        ("inode_peak", peaks.inodes),
                        ("terminal", peaks.terminal),
                    ] {
                        self.run.note(
                            "tmpfs_peak",
                            format_args!(
                                "{label} phase=verifier_{phase} {} coverage=poll_25ms_lower_bound",
                                sample.line(peaks.initial.ms)
                            ),
                        )?;
                    }
                }
                Err(error) => self
                    .run
                    .note("tmpfs_peak", format_args!("{label} phase=verifier {error}"))?,
            }
        }
        if original.name == "fetch ca package" {
            let label = format!("{} phase=ca_bootstrap", self.label());
            let stderr = std::str::from_utf8(&ran.stderr).unwrap_or("");
            self.note_fetches(stderr, &self.def.snapshot.url(), &label)?;
        }
        Ok(ran)
    }
}

struct Snapshot<'a> {
    definition: &'a Definition,
    parent: &'a RunDir,
    deadline: u64,
    venue: &'a str,
    arch: Arch,
    base: &'a str,
}

impl Snapshot<'_> {
    fn ledger(&self, case: &str) -> Result<RunDir, Failure> {
        let id = format!("{}-quota-{}", self.parent.id, case.replace('_', "-"));
        let root = self
            .parent
            .root
            .parent()
            .ok_or_else(|| missing("quota ledger parent"))?
            .join(&id);
        state::private_dir_builder()
            .create(&root)
            .map_err(Failure::io("create quota ledger", &root))?;
        Ok(RunDir { root, id })
    }

    fn observe<R: Run>(
        &self,
        run: &mut Trace<R>,
        case: &Case,
        demand: Option<(u64, u64)>,
        outcome: Option<&mut LadderOutcome>,
    ) -> Result<Option<Peaks>, Failure> {
        let dir = self.ledger(&case.ledger_name())?;
        let mut state = State::with_staging(files::Disk);
        let name = format!("ironafs-cell-{}", dir.id);
        let mut replay = Replay {
            run,
            def: self.definition,
            venue: self.venue,
            arch: self.arch,
            name: &name,
            base: self.base,
            case,
            deadline: self.deadline,
            baseline: String::new(),
            peaks: None,
            exit: None,
            enospc: false,
            release_used: false,
            index_used: false,
            max_retained_file: None,
        };
        let acquired = archive::prepare(
            &mut replay,
            self.definition,
            self.arch,
            &dir,
            &mut state,
            &name,
        );
        let recorded = replay.finish(&acquired, demand, outcome);
        let cleanup = state::teardown(&mut replay, &dir, &state);
        let label = replay.label();
        note_cleanup(replay.run, &dir, &label, cleanup)?;
        recorded?;
        Ok(replay.peaks.filter(|_| acquired.is_ok()))
    }

    fn measure<R: Run>(&self, run: &mut Trace<R>) -> Result<(), Failure> {
        let mut outcomes = [[LadderOutcome::Missing; 2]; BYTE_LADDER_MIB.len()];
        let measured = self.measure_cases(run, &mut outcomes);
        let (lowest_passing, consistent) = ladder_summary(outcomes);
        let lowest = lowest_passing.map_or_else(|| "none".to_owned(), |mib| mib.to_string());
        run.note("tmpfs_boundary", format_args!(
            "venue={} arch={} case=bytes_ladder lowest_passing_rung_mib={lowest} consistent={consistent}",
            self.venue, self.arch.debian(),
        ))?;
        measured
    }

    fn measure_cases<R: Run>(
        &self,
        run: &mut Trace<R>,
        outcomes: &mut ByteLadder,
    ) -> Result<(), Failure> {
        let label = format!("venue={} arch={}", self.venue, self.arch.debian());
        let one = match self.ledger("one-index") {
            Ok(dir) => {
                let mut state = State::with_staging(files::Disk);
                let result = quota::one_index(run, &dir, &mut state, self.base, &label);
                let cleanup = state::teardown(run, &dir, &state);
                note_cleanup(run, &dir, &format!("{label} case=one_index"), cleanup)?;
                result
            }
            Err(error) => Err(error),
        };
        run.note(
            "tmpfs_boundary",
            format_args!(
                "{label} case=one_index kib=128 index_bytes=96200 result={}",
                one.map_or_else(|_| "missing".into(), |result| format!("{result:?}"))
            ),
        )?;
        run.note(
            "tmpfs_hostile",
            format_args!(
                "{label} case=local_https missing reason=bridge_tls_signing_preflight_unqualified"
            ),
        )?;
        let base = Case {
            name: "snapshot",
            limits: NORMAL,
            axis: "baseline",
            kind: CaseKind::Boundary(Expected::Fit),
        };
        let measured = match self.observe(run, &base, None, None) {
            Err(error @ Failure::Teardown(_)) => return Err(error),
            measured => measured,
        };
        if let Err(error) = &measured {
            run.note(
                "tmpfs_boundary",
                format_args!(
                    "{label} case=snapshot missing reason={}",
                    failure_kind(error)
                ),
            )?;
        }
        let Some(peaks) = measured.ok().flatten() else {
            return run.note(
                "tmpfs_boundary",
                format_args!("{label} case=snapshot_brackets missing reason=no_verified_baseline"),
            );
        };
        let demand = (peaks.bytes.bytes, peaks.inodes.inodes);
        if let Some([(_, bf), (ip, inf)]) = brackets(demand.0, demand.1, peaks.initial.block_size) {
            for (name, axis, limits, expected) in [
                ("bytes_fail", "bytes", bf, Expected::Exhaustion),
                ("inodes_pass", "inodes", ip, Expected::Fit),
                ("inodes_fail", "inodes", inf, Expected::Exhaustion),
            ] {
                let case = Case {
                    name,
                    axis,
                    limits,
                    kind: CaseKind::Boundary(expected),
                };
                self.measure_boundary(run, &case, demand, None)?;
            }
        } else {
            run.note(
                "tmpfs_boundary",
                format_args!("{label} case=snapshot_brackets missing reason=no_valid_bracket"),
            )?;
        }
        for ((mib, repeat, limits), outcome) in
            byte_ladder_cases().zip(outcomes.iter_mut().flatten())
        {
            let case = Case {
                name: "bytes_ladder",
                axis: "bytes",
                limits,
                kind: CaseKind::Rung { mib, repeat },
            };
            self.measure_boundary(run, &case, demand, Some(outcome))?;
        }
        Ok(())
    }

    fn measure_boundary<R: Run>(
        &self,
        run: &mut Trace<R>,
        case: &Case,
        demand: (u64, u64),
        outcome: Option<&mut LadderOutcome>,
    ) -> Result<(), Failure> {
        if let Err(error) = self.observe(run, case, Some(demand), outcome) {
            if matches!(error, Failure::Teardown(_)) {
                return Err(error);
            }
            let label = case.label(self.venue, self.arch);
            run.note(
                "tmpfs_boundary",
                format_args!("{label} missing reason={}", failure_kind(&error)),
            )?;
        }
        Ok(())
    }
}

fn note_cleanup<R>(
    run: &mut Trace<R>,
    dir: &RunDir,
    label: &str,
    cleanup: Result<(), Failure>,
) -> Result<(), Failure> {
    if let Err(error) = cleanup {
        // Keep the isolation run's latest marker until a replay needs recovery.
        let publish = dir
            .root
            .parent()
            .ok_or_else(|| missing("quota ledger parent"))
            .and_then(|parent| {
                files::replace_staged(
                    &files::Disk,
                    &parent.join("latest"),
                    dir.id.as_bytes(),
                    |operation, path, error| Failure::io(operation, path)(error),
                )
            });
        let recovery = publish
            .as_ref()
            .map_or_else(|error| failure_kind(error), |()| "latest");
        run.note(
            "tmpfs_cleanup",
            format_args!(
                "{label} teardown={} ledger={} recovery_marker={recovery}",
                failure_kind(&error),
                dir.id,
            ),
        )?;
        return Err(error);
    }
    run.note("tmpfs_cleanup", format_args!("{label} teardown=removed"))
}

impl<R: Run> Replay<'_, R> {
    fn finish(
        &mut self,
        acquired: &Result<crate::cell::index::Index, Failure>,
        demand: Option<(u64, u64)>,
        outcome: Option<&mut LadderOutcome>,
    ) -> Result<(), Failure> {
        let label = self.label();
        let case = self.case;
        let verified = acquired.is_ok();
        let reason = acquired
            .as_ref()
            .map_or_else(|error| failure_kind(error), |_| "none");
        let exhausted = self.peaks.as_ref().is_some_and(|peak| match case.axis {
            "bytes" => peak.bytes.free_blocks == 0 && peak.bytes.free_inodes > 0,
            "inodes" => peak.inodes.free_inodes == 0 && peak.inodes.free_blocks > 0,
            _ => false,
        });
        let downstream = self.release_used || self.index_used;
        let evidence = ReplayEvidence {
            has_peaks: self.peaks.is_some(),
            exhausted,
            max_retained_file: self.max_retained_file,
        };
        let files_within_limit = evidence.files_within_limit();
        let (pressure, expected_failure, verdict) = match case.kind {
            CaseKind::Boundary(expected) => {
                let should_fail = expected == Expected::Exhaustion;
                let used = if should_fail { downstream } else { verified };
                let mut verdict =
                    boundary_result(expected, self.exit, self.enospc, used, exhausted);
                if verdict == Observation::Pass && !evidence.complete() {
                    verdict = Observation::Missing;
                }
                (
                    "capacity_bracket",
                    if should_fail { "true" } else { "false" },
                    format!("{verdict:?}"),
                )
            }
            CaseKind::Rung { .. } => {
                let measured =
                    ladder_outcome(self.exit, self.enospc, verified, downstream, evidence);
                if let Some(outcome) = outcome {
                    *outcome = measured;
                }
                ("capacity_ladder", "unknown", format!("{measured:?}"))
            }
        };
        self.run.note(
            "tmpfs_policy",
            format_args!(
                "{label} signed_release_and_index_verified={verified} failure_stage={reason}"
            ),
        )?;
        self.run.note("tmpfs_boundary", format_args!(
            "{label} axis={} capacity_kib={} capacity_inodes={} demand_bytes_and_inodes={demand:?} pressure={pressure} expected_failure={expected_failure} apt_exit={:?} enospc={} sampled_axis_exhausted={exhausted} retained_files_within_limit={files_within_limit} retained_max_file_bytes={:?} release_step={} index_step={} commit_step=false result={verdict}",
            case.axis, case.limits.0, case.limits.1, self.exit, self.enospc, self.max_retained_file, self.release_used, self.index_used
        ))?;
        if case.name == "snapshot" {
            if self.peaks.is_some() {
                quota::measure_file_limit(self.run, self.name, &label)?;
            } else {
                self.run.note(
                    "tmpfs_boundary",
                    format_args!(
                        "{label} axis=individual_file missing reason=no_checked_update_mount"
                    ),
                )?;
            }
        }
        let workers = identity::engine_output(
            self.run,
            Step::new(
                "inspect signed quota workers",
                ["top", self.name, "-eo", "comm"],
            ),
        )
        .map(|text| {
            if text.split_ascii_whitespace().eq(["COMMAND", "sleep"]) {
                "none"
            } else {
                "present_or_unrecognized"
            }
        });
        let pending = identity::engine_output(
            self.run,
            exec(
                self.name,
                "count signed quota residue",
                &["sh", "-c", RESIDUE, "sh", WORK],
            ),
        )
        .and_then(|text| text.trim().parse::<u64>().map_err(|_| "malformed"));
        self.run.note(
            "tmpfs_cleanup",
            format_args!(
                "{label} workers={} remaining_temporary_entries={}",
                field_text(workers),
                field_text(pending)
            ),
        )
    }
}

pub(super) fn measure<R: Run>(
    run: &mut Trace<R>,
    parent: &RunDir,
    prepared: &Prepared,
    arch: Arch,
) -> Result<(), Failure> {
    let venue = std::env::var("IRONAFS_CELL_MEASUREMENT_VENUE")
        .ok()
        .filter(|value| evidence::public_token(value))
        .unwrap_or_else(|| "local".to_owned());
    let deadline = host_uptime()
        .and_then(|now| now.checked_add(SNAPSHOT_BUDGET))
        .ok_or_else(|| missing("quota monotonic clock"))?;
    Snapshot {
        definition: &prepared.definition,
        parent,
        deadline,
        venue: &venue,
        arch,
        base: &prepared.base.id,
    }
    .measure(run)
}

pub(super) fn apt_enospc(stderr: &str) -> bool {
    let mut apt_error = false;
    stderr.lines().any(|line| {
        if line.trim().is_empty() {
            apt_error = false;
            return false;
        }
        if line.starts_with([' ', '\t']) {
            return apt_error && line.contains("No space left on device");
        }
        apt_error = line
            .strip_prefix("Err:")
            .filter(|rest| rest.as_bytes().first().is_some_and(u8::is_ascii_digit))
            .and_then(|rest| rest.split_ascii_whitespace().next())
            .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
        (apt_error || line.starts_with("E: ") || line.starts_with("W: "))
            && line.contains("No space left on device")
    })
}

#[cfg(test)]
mod tests {
    use crate::cell::runtime::tests::{FakeRun, failed, ok};

    use super::*;

    #[test]
    fn byte_ladder_runs_each_fixed_capacity_twice_with_inode_slack() {
        assert_eq!(
            byte_ladder_cases().collect::<Vec<_>>(),
            [
                (64, 1, (65_536, 8192)),
                (64, 2, (65_536, 8192)),
                (80, 1, (81_920, 8192)),
                (80, 2, (81_920, 8192)),
                (96, 1, (98_304, 8192)),
                (96, 2, (98_304, 8192)),
                (128, 1, (131_072, 8192)),
                (128, 2, (131_072, 8192)),
            ]
        );
    }

    #[test]
    fn byte_ladder_summary_requires_agreement_and_monotonic_passes() {
        use LadderOutcome::{Fail, Missing, Pass};

        assert_eq!(
            ladder_summary([[Fail; 2], [Pass; 2], [Pass; 2], [Pass; 2]]),
            (Some(80), true)
        );
        assert_eq!(ladder_summary([[Fail; 2]; 4]), (None, true));
        assert_eq!(ladder_summary([[Pass; 2]; 4]), (Some(64), true));
        assert_eq!(
            ladder_summary([[Fail; 2], [Pass, Fail], [Pass; 2], [Pass; 2]]),
            (Some(96), false)
        );
        assert_eq!(
            ladder_summary([[Pass; 2], [Fail; 2], [Pass; 2], [Pass; 2]]),
            (Some(64), false)
        );
        assert_eq!(
            ladder_summary([[Fail; 2], [Missing; 2], [Pass; 2], [Pass; 2]]),
            (Some(96), false)
        );
    }

    #[test]
    fn byte_ladder_distinguishes_verified_fit_enospc_and_incomplete_updates() {
        use LadderOutcome::{Fail, Missing, Pass};

        let evidence = ReplayEvidence {
            has_peaks: true,
            exhausted: true,
            max_retained_file: Some(FILE_BYTES),
        };
        assert_eq!(ladder_outcome(Some(0), false, true, true, evidence), Pass);
        assert_eq!(
            ladder_outcome(Some(100), true, false, false, evidence),
            Fail
        );
        assert_eq!(
            ladder_outcome(Some(100), false, false, false, evidence),
            Missing
        );
        assert_eq!(
            ladder_outcome(Some(100), true, false, true, evidence),
            Missing
        );
        assert_eq!(
            ladder_outcome(Some(0), false, false, true, evidence),
            Missing
        );
        assert_eq!(ladder_outcome(None, false, false, false, evidence), Missing);
    }

    #[test]
    fn byte_ladder_requires_sampled_exhaustion_for_a_verified_failure() {
        use LadderOutcome::{Missing, Pass};

        let evidence = ReplayEvidence {
            has_peaks: true,
            exhausted: false,
            max_retained_file: Some(FILE_BYTES),
        };
        let unverified = ladder_outcome(Some(100), true, false, false, evidence);
        assert_eq!(unverified, Missing);
        assert_eq!(ladder_outcome(Some(0), false, true, true, evidence), Pass);
        assert_eq!(
            ladder_summary([[unverified; 2], [Pass; 2], [Pass; 2], [Pass; 2]]),
            (Some(80), false)
        );
    }

    #[test]
    fn byte_ladder_requires_peaks_and_retained_files_within_limit() {
        for (has_peaks, max_retained_file) in
            [(false, Some(0)), (true, None), (true, Some(FILE_BYTES + 1))]
        {
            let evidence = ReplayEvidence {
                has_peaks,
                exhausted: true,
                max_retained_file,
            };
            assert_eq!(
                ladder_outcome(Some(0), false, true, true, evidence),
                LadderOutcome::Missing
            );
            assert_eq!(
                ladder_outcome(Some(100), true, false, false, evidence),
                LadderOutcome::Missing
            );
        }
    }

    #[test]
    fn quota_last_failed_teardown_stops_replay_and_leaves_a_recoverable_ledger() {
        let target = crate::fixture::test_dir("cell-measure-replay-recovery").unwrap();
        let parent = RunDir::create(&target, "isolation".into()).unwrap();
        let definition = definition::parse(include_str!("../../../cell/pins.txt")).unwrap();
        let snapshot = Snapshot {
            definition: &definition,
            parent: &parent,
            deadline: 0,
            venue: "test",
            arch: Arch::Amd64,
            base: "held-image",
        };
        let mut fake = FakeRun::strict();
        fake.script_ok(&["launch quota fixture"]);
        fake.script("inspect effective tmpfs", ok(b"0:55 rw,nosuid,nodev,noexec tmpfs rw,size=128k,nr_inodes=128\n4096 32 128\n0 0 755\n"));
        fake.script(
            "measure real apt update",
            ok(b"96200\n0\nboundary=none\napt=0\nspill=no\nfree_blocks=3 free_inodes=20\n"),
        );
        fake.script("remove container", failed(1, b"fixture teardown refused"));
        fake.script_ok(&["inspect signed quota workers", "count signed quota residue"]);
        let ((result, steps), evidence) =
            super::super::tests::trace_evidence("quota-recovery", Engine::Docker, fake, |run| {
                (snapshot.measure(run), run.run.names())
            });
        assert!(matches!(result, Err(Failure::Teardown(_))));
        assert_eq!(
            steps,
            [
                "launch quota fixture",
                "inspect effective tmpfs",
                "measure real apt update",
                "remove container"
            ]
        );
        assert!(evidence.contains("case=one_index teardown=teardown"));
        assert_eq!(
            evidence
                .matches("case=bytes_ladder lowest_passing_rung_mib=none consistent=false")
                .count(),
            1
        );
        assert!(evidence.contains("case=one_index device=0:55"));
        assert!(evidence.contains("uid=0 gid=0 mode=0755"));
        let ledger = RunDir::latest(&target).unwrap().unwrap();
        assert_eq!(ledger.id, "isolation-quota-one-index");
        assert_eq!(ledger.root.parent(), parent.root.parent());
        let mut retry = FakeRun::strict();
        retry.script_ok(&["remove container"]);
        assert_eq!(
            state::down(&mut retry, &target, state::Unknown::Keep),
            Ok(Some(ledger.id))
        );
        assert_eq!(
            retry.removals(),
            [vec![
                OsString::from("rm"),
                OsString::from("-f"),
                OsString::from("ironafs-cell-isolation-quota-one-index-quota-one_index"),
            ]]
        );
    }
}
