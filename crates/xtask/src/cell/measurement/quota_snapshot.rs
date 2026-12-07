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
    should_fail: bool,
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
        format!(
            "venue={} arch={} case={}",
            self.venue,
            self.arch.debian(),
            self.case.name
        )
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
                &["sh", "-c", quota::LIMITS, "sh", WORK],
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
        self.enospc = stderr.lines().any(|line| {
            line.contains("No space left on device")
                && ["E: ", "W: ", "Err:"]
                    .iter()
                    .any(|prefix| line.starts_with(prefix))
        });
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
    ledger_parent: &'a Path,
    deadline: u64,
    venue: &'a str,
    arch: Arch,
    base: &'a str,
}

impl Snapshot<'_> {
    fn ledger(&self, case: &str) -> Result<RunDir, Failure> {
        let id = format!("{}-quota-{case}", self.parent.id);
        let root = self.ledger_parent.join(format!("ironafs-cell-{id}"));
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
    ) -> Result<Option<Peaks>, Failure> {
        let dir = self.ledger(case.name)?;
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
        let recorded = replay.finish(&acquired, demand);
        let cleanup = state::teardown(&mut replay, &dir, &state);
        let cleanup_label = cleanup
            .as_ref()
            .map_or_else(|error| failure_kind(error), |()| "removed");
        let label = replay.label();
        run_note_cleanup(&mut replay, &label, cleanup_label)?;
        recorded?;
        Ok(replay.peaks.filter(|_| acquired.is_ok()))
    }

    fn measure<R: Run>(&self, run: &mut Trace<R>) -> Result<(), Failure> {
        let label = format!("venue={} arch={}", self.venue, self.arch.debian());
        let one = self.ledger("one-index").and_then(|dir| {
            let mut state = State::with_staging(files::Disk);
            let result = quota::one_index(run, &dir, &mut state, self.base);
            let cleanup = state::teardown(run, &dir, &state);
            run.note(
                "tmpfs_cleanup",
                format_args!(
                    "{label} case=one_index teardown={}",
                    cleanup
                        .as_ref()
                        .map_or_else(|error| failure_kind(error), |()| "removed")
                ),
            )?;
            result
        });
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
            should_fail: false,
        };
        let measured = self.observe(run, &base, None);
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
        let Some([(bp, bf), (ip, inf)]) = brackets(demand.0, demand.1, peaks.initial.block_size)
        else {
            return run.note(
                "tmpfs_boundary",
                format_args!("{label} case=snapshot_brackets missing reason=no_valid_bracket"),
            );
        };
        for (name, axis, limits, should_fail) in [
            ("bytes_pass", "bytes", bp, false),
            ("bytes_fail", "bytes", bf, true),
            ("inodes_pass", "inodes", ip, false),
            ("inodes_fail", "inodes", inf, true),
        ] {
            let case = Case {
                name,
                limits,
                axis,
                should_fail,
            };
            if let Err(error) = self.observe(run, &case, Some(demand)) {
                run.note(
                    "tmpfs_boundary",
                    format_args!(
                        "{label} case={name} missing reason={}",
                        failure_kind(&error)
                    ),
                )?;
            }
        }
        Ok(())
    }
}

fn run_note_cleanup<R: Run>(
    replay: &mut Replay<'_, R>,
    label: &str,
    status: &str,
) -> Result<(), Failure> {
    replay
        .run
        .note("tmpfs_cleanup", format_args!("{label} teardown={status}"))
}

impl<R: Run> Replay<'_, R> {
    fn finish(
        &mut self,
        acquired: &Result<crate::cell::index::Index, Failure>,
        demand: Option<(u64, u64)>,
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
        let used = if case.should_fail {
            self.release_used || self.index_used
        } else {
            verified
        };
        let expected = if case.should_fail {
            Expected::Exhaustion
        } else {
            Expected::Fit
        };
        let files_within_limit = self
            .max_retained_file
            .is_some_and(|size| size <= FILE_BYTES);
        let mut verdict = boundary_result(expected, self.exit, self.enospc, used, exhausted);
        if verdict == Observation::Pass && (!files_within_limit || self.peaks.is_none()) {
            verdict = Observation::Missing;
        }
        self.run.note(
            "tmpfs_policy",
            format_args!(
                "{label} signed_release_and_index_verified={verified} failure_stage={reason}"
            ),
        )?;
        self.run.note("tmpfs_boundary", format_args!(
            "{label} axis={} capacity_kib={} capacity_inodes={} demand_bytes_and_inodes={demand:?} pressure=capacity_bracket expected_failure={} apt_exit={:?} enospc={} sampled_axis_exhausted={exhausted} retained_files_within_limit={files_within_limit} retained_max_file_bytes={:?} release_step={} index_step={} commit_step=false result={verdict:?}",
            case.axis, case.limits.0, case.limits.1, case.should_fail, self.exit, self.enospc, self.max_retained_file, self.release_used, self.index_used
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
    // The main measurement removes its scratch directory even if advisory
    // cleanup fails. Keep these separate ledgers in the qualified target.
    let ledger_parent = parent
        .root
        .ancestors()
        .nth(3)
        .ok_or_else(|| missing("quota ledger parent"))?;
    let deadline = host_uptime()
        .and_then(|now| now.checked_add(SNAPSHOT_BUDGET))
        .ok_or_else(|| missing("quota monotonic clock"))?;
    Snapshot {
        definition: &prepared.definition,
        parent,
        ledger_parent,
        deadline,
        venue: &venue,
        arch,
        base: &prepared.base.id,
    }
    .measure(run)
}
