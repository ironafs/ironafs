// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Venue preflight and host-owned scratch lifecycle.

use crate::Command;

use super::evidence::public_token;
use super::*;

pub(super) fn host_output(program: &str, args: &[&str]) -> Result<String, Failure> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(Failure::io(
            "run host qualification tool",
            Path::new(program),
        ))?;
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(missing("host qualification tool"));
    }
    String::from_utf8(output.stdout).map_err(|_| missing("host qualification output"))
}

fn acl_entry(line: &str, prefix: &str) -> bool {
    line.strip_prefix(prefix).is_some_and(|mode| {
        let mut bytes = mode.bytes();
        matches!(bytes.next(), Some(b'r' | b'-'))
            && matches!(bytes.next(), Some(b'w' | b'-'))
            && matches!(bytes.next(), Some(b'x' | b'-'))
            && bytes.next().is_none()
    })
}

pub(super) fn host_acl_allowed(acl: &str, is_backing: bool) -> bool {
    let is_default = |line: &str| line.starts_with("default:");
    // New entries in the backing directory would inherit its default ACL.
    if is_backing && acl.lines().any(is_default) {
        return false;
    }
    let mut entries = acl
        .lines()
        .filter(|line| !line.is_empty() && !is_default(line));
    entries.next().is_some_and(|line| acl_entry(line, "user::"))
        && entries
            .next()
            .is_some_and(|line| acl_entry(line, "group::"))
        && entries
            .next()
            .is_some_and(|line| acl_entry(line, "other::"))
        && entries.next().is_none()
}

/// Checks every lexical component on dedicated Linux hosts before any mount or write.
pub(super) fn guard(path: &Path, uid: &str) -> Result<(), Failure> {
    let name = path
        .to_str()
        .ok_or_else(|| missing("host backing path encoding"))?;
    if !path.is_absolute()
        || path.starts_with("/tmp")
        || path.starts_with("/private/tmp")
        || name.contains([',', '\n', '\r', '"'])
        || path.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir | std::path::Component::CurDir
            )
        })
    {
        return Err(missing("host backing path"));
    }
    for component in path.ancestors() {
        let name = component
            .to_str()
            .ok_or_else(|| missing("host ancestor encoding"))?;
        let info = fs::symlink_metadata(component)
            .map_err(Failure::io("inspect host ancestor", component))?;
        if !info.is_dir() {
            return Err(missing("host ancestor type"));
        }
        let stat = host_output("stat", &["-c", "%u %a", "--", name])?;
        let (owner, mode) = stat
            .trim()
            .split_once(' ')
            .ok_or_else(|| missing("host owner and mode"))?;
        let mode = u32::from_str_radix(mode, 8).map_err(|_| missing("host mode"))?;
        if (owner != "0" && owner != uid)
            || mode & 0o022 != 0
            || (component == path && (owner != uid || mode != 0o700))
        {
            return Err(missing("host ownership and mode"));
        }
        let filesystem = host_output("stat", &["-f", "-c", "%T", "--", name])?;
        if !matches!(
            filesystem.trim(),
            "ext2/ext3" | "xfs" | "btrfs" | "tmpfs" | "zfs"
        ) {
            return Err(missing("host filesystem"));
        }
        let acl = host_output("getfacl", &["-cp", "--", name])?;
        if !host_acl_allowed(&acl, component == path) {
            return Err(missing("host ACL"));
        }
    }
    Ok(())
}

fn command_metadata<R: Run>(run: &mut Trace<R>, step: &Step, keys: &[&str]) -> Result<(), Failure> {
    let output = run_step(run, step)?;
    let values: Vec<_> = output.split_ascii_whitespace().collect();
    if values.len() != keys.len() || !values.iter().all(|value| public_token(value)) {
        return Err(missing(step.name));
    }
    for (key, value) in keys.iter().zip(values) {
        run.note(key, value)?;
    }
    Ok(())
}

pub(super) fn engine_info<R: Run>(run: &mut Trace<R>, dry: bool) -> Result<(), Failure> {
    let format = match run.engine {
        Engine::Docker => "{{.Client.Version}} {{.Server.Version}}",
        Engine::Podman => {
            "{{.Client.Version}} {{if .Server}}{{.Server.Version}}{{else}}{{.Client.Version}}{{end}}"
        }
    };
    let versions = command_metadata(
        run,
        &Step::new("engine versions", ["version", "--format", format]),
        &["client_version", "server_version"],
    );
    if let Err(error) = versions {
        let label = match error {
            Failure::OutputLimit { .. } | Failure::UnexpectedOutput { .. } => "malformed",
            _ => "missing",
        };
        run.note("client_version", label)?;
        run.note("server_version", label)?;
        return Err(error);
    }
    if dry {
        return Err(missing("dry run: disposable engine operations skipped"));
    }
    let (format, keys): (&str, &[_]) = match run.engine {
        Engine::Docker => (
            concat!(
                "{{.DefaultRuntime}} {{.Driver}} {{.KernelVersion}} {{.Architecture}} ",
                "{{ $rootless := false }}",
                "{{range .SecurityOptions}}{{if eq . \"name=rootless\"}}{{$rootless = true}}{{end}}{{end}}",
                "{{if $rootless}}rootless{{else}}rootful{{end}}"
            ),
            &[
                "runtime",
                "image_store",
                "engine_kernel",
                "engine_arch",
                "engine_mode",
            ],
        ),
        Engine::Podman => (
            "{{.Host.OCIRuntime.Name}} {{.Store.GraphDriverName}} {{.Host.Kernel}} {{.Host.Arch}} {{.Host.NetworkBackend}} {{if .Host.Security.Rootless}}rootless{{else}}rootful{{end}}",
            &[
                "runtime",
                "image_store",
                "engine_kernel",
                "engine_arch",
                "network_backend",
                "engine_mode",
            ],
        ),
    };
    command_metadata(
        run,
        &Step::new("engine venue fields", ["info", "--format", format]),
        keys,
    )?;
    // Docker info lists network plugins without exposing the network backend.
    if run.engine == Engine::Docker {
        run.note("network_backend", "unobserved")?;
    }
    Ok(())
}

pub(super) fn local_connection(engine: Engine) -> bool {
    match engine {
        Engine::Docker => {
            std::env::var_os("DOCKER_CONTEXT").is_none()
                && std::env::var_os("DOCKER_HOST")
                    .is_none_or(|host| host == "unix:///var/run/docker.sock")
        }
        Engine::Podman => ["CONTAINER_HOST", "CONTAINER_CONNECTION"]
            .iter()
            .all(|key| std::env::var_os(key).is_none()),
    }
}

fn full_run<R: Run>(
    run: &mut Trace<R>,
    target: &Path,
    uid: &str,
    arch: Arch,
) -> Result<(), Failure> {
    state::private_dir_builder()
        .create(target.join("xtask-cell"))
        .map_err(Failure::io("create private state parent", target))?;
    let dir = RunDir::create_new(target, std::process::id())?;
    run.output.sanitizer.add_path(&dir.root, "<private-run>");
    let mut state = State::with_staging(files::Disk);
    let handoff = target.join(format!("xtask-cell-handoff-{}", dir.id));
    let result = (|| {
        state::private_dir_builder()
            .create(&handoff)
            .map_err(Failure::io("create private handoff", &handoff))?;
        run.output.sanitizer.add_path(&handoff, "<private-handoff>");
        run.handoff = Some(handoff.clone());
        guard(&handoff, uid)?;
        super::run_cases(run, &dir, &mut state, arch, &handoff, uid)
    })();
    let teardown = state::teardown(run, &dir, &state);
    if teardown.is_ok() && run.handoff.is_some() {
        let remove = guard(&handoff, uid).and_then(|()| {
            files::remove_dir(&handoff, Failure::io("remove private handoff", &handoff))
        });
        run.result("handoff_cleanup", remove.map(|()| Observation::Pass))?;
    }
    run.result("cleanup", teardown.map(|()| Observation::Pass))?;
    result
}

fn venue_metadata(output: &mut Evidence, revision: &str, venue: &str) -> Result<(), Failure> {
    let now = host_output("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])?;
    let kernel = host_output("uname", &["-r"])?;
    output.note("source_revision", PRISTINE_REVISION)?;
    for (key, value) in [
        ("harness_revision", revision),
        ("utc", now.trim()),
        ("kernel", kernel.trim()),
        ("os", std::env::consts::OS),
        ("platform", std::env::consts::ARCH),
        ("venue", venue),
    ] {
        if public_token(value) {
            output.note(key, value)?;
        }
    }
    Ok(())
}

pub(super) fn measure(
    evidence: &Path,
    target: Option<&Path>,
    sanitizer: Sanitizer,
) -> Result<Decision, Failure> {
    let file = File::create(evidence).map_err(Failure::io("open evidence", evidence))?;
    let revision = host_output("git", &["rev-parse", "--verify", "HEAD"])?;
    let revision = revision.trim();
    let venue =
        std::env::var("IRONAFS_CELL_MEASUREMENT_VENUE").unwrap_or_else(|_| "local".to_owned());
    let mut output = Evidence::begin(file, revision, &venue, sanitizer)?;
    let preflight = (|| {
        venue_metadata(&mut output, revision, &venue)?;
        let engine = Engine::choose(
            std::env::var_os(crate::cell::runtime::ENGINE_VARIABLE).as_deref(),
            check::in_path,
        )?;
        let dry =
            std::env::var_os("IRONAFS_CELL_MEASUREMENT_DRY_RUN").is_some_and(|value| value == "1");
        let target = target.ok_or_else(|| missing("private measurement target unavailable"))?;
        let uid = host_output("id", &["-u"])?;
        if !dry {
            if !cfg!(target_os = "linux") || !local_connection(engine) {
                return Err(missing("qualified local Linux backing path unavailable"));
            }
            guard(target, uid.trim())?;
        }
        let scratch = target.join(format!("measurement-{}", std::process::id()));
        state::private_dir_builder()
            .create(&scratch)
            .map_err(Failure::io("create private measurement scratch", &scratch))?;
        output.sanitizer.add_path(&scratch, "<private-scratch>");
        let runner = EngineRun::new(engine, &scratch);
        if runner.is_err() {
            fs::remove_dir_all(&scratch)
                .map_err(Failure::io("remove measurement scratch", &scratch))?;
        }
        Ok((engine, runner?, scratch, uid, dry))
    })();
    let (engine, runner, scratch, uid, dry) = match preflight {
        Ok(values) => values,
        Err(failure) => {
            output.note("missing", failure_kind(&failure))?;
            output.finish(Decision::Inconclusive)?;
            return Ok(Decision::Inconclusive);
        }
    };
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
    run.note("engine", engine.program())?;
    let metadata = engine_info(&mut run, dry);
    if !dry {
        let store = if engine == Engine::Docker {
            identity::engine_output(
                &mut run,
                Step::new(
                    "measure engine store identity",
                    [
                        "info",
                        "--format",
                        r#"{"Driver":{{json .Driver}},"DriverStatus":{{json .DriverStatus}}}"#,
                    ],
                ),
            )
        } else {
            Err("missing")
        };
        identity::note_store(&mut run.output, store.as_deref().map_err(|&error| error))?;
    }
    let result = metadata.and_then(|()| {
        let arch = native_arch().ok_or_else(|| missing("native pinned platform"))?;
        run.note("engine_venue", "local Linux, native platform requested")?;
        full_run(&mut run, &scratch, uid.trim(), arch)
    });
    run.result("run", result.map(|()| Observation::Pass))?;
    if !scratch.join("xtask-cell").read_dir().is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_name() != "latest")
    }) && run.handoff.as_ref().is_none_or(|path| !path.exists())
    {
        let cleanup = files::remove_dir(
            &scratch,
            Failure::io("remove measurement scratch", &scratch),
        );
        run.result("scratch_cleanup", cleanup.map(|()| Observation::Pass))?;
    }
    let decision = classify(&run.observations);
    run.output.finish(decision)?;
    Ok(decision)
}
