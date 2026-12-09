// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pre-launch identity checks for the disposable measurement.

mod fresh;
mod hosted;
pub(super) mod inputs;

#[cfg(test)]
mod tests;

use super::*;
use inputs::{IdMode, Image, Venue};
use json::Value;

pub(super) const REPOSITORY: &str = "docker.io/library/debian";
const IMAGE_INSPECT: &str = concat!(
    r#"{"Id":{{json .Id}},"Os":{{json .Os}},"Architecture":{{json .Architecture}},"#,
    r#""RepoDigests":{{json .RepoDigests}},"Config":{{json .Config}}}"#,
);
const VIEW_INSPECT: &str = concat!(
    r#"{"Id":{{json .Id}},"Image":{{json .Image}},"State":{{json .State}},"#,
    r#""NetworkMode":{{json .HostConfig.NetworkMode}},"Mounts":{{json .Mounts}},"#,
    r#""Binds":{{json .HostConfig.Binds}},"Tmpfs":{{json .HostConfig.Tmpfs}}}"#,
);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Reject(&'static str),
    Missing(&'static str),
}

type Checked<T> = Result<T, Refusal>;

#[derive(Debug)]
struct VerifiedImage<'a> {
    id: String,
    expected: &'a Image,
}

impl VerifiedImage<'_> {
    /// Create and inspect a stopped view. Its caller may export it only
    /// after this succeeds. Nothing here starts the container.
    fn create_stopped(
        &self,
        run: &mut Trace<impl Run>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
    ) -> Checked<String> {
        let name = format!("ironafs-cell-{}-first-base-view", dir.id);
        state
            .record(dir, Object::Container(name.clone()))
            .map_err(|_| Refusal::Missing("container journal"))?;
        let created = engine_text(
            run,
            Step::new(
                "create verified stopped view",
                [
                    "create",
                    "--name",
                    &name,
                    "--pull=never",
                    "--network=none",
                    self.id.as_str(),
                ],
            ),
        )?;
        let id = object_id(&created).ok_or(Refusal::Reject("container ID"))?;
        let value = inspect_json(
            run,
            Step::new(
                "inspect verified stopped view",
                ["container", "inspect", "--format", VIEW_INSPECT, id],
            ),
        )?;
        if identity::string(&value, "Id") != Ok(id) {
            return Err(Refusal::Reject("container ID"));
        }
        let image =
            identity::string(&value, "Image").map_err(|_| Refusal::Reject("container image"))?;
        if image != self.id {
            return Err(Refusal::Reject("container image"));
        }
        let state = value
            .get("State")
            .ok_or(Refusal::Reject("container isolation"))?;
        if identity::string(state, "Status") != Ok("created")
            || state.get("Running") != Some(&Value::Bool(false))
            || !isolated_mounts(&value)
        {
            return Err(Refusal::Reject("container isolation"));
        }
        note(run, "image_launch", "verified_stopped")?;
        Ok(id.to_owned())
    }
}

fn isolated_mounts(value: &Value) -> bool {
    identity::string(value, "NetworkMode") == Ok("none")
        && ["Mounts", "Binds"].into_iter().all(|key| {
            matches!(value.get(key), Some(Value::Null))
                || value.get(key).and_then(Value::as_array) == Some(&[])
        })
        && (matches!(value.get("Tmpfs"), Some(Value::Null))
            || matches!(value.get("Tmpfs"), Some(Value::Object(entries)) if entries.is_empty()))
}

struct Request<'a> {
    manifest: &'a [u8],
    expected: Digest,
    pins: &'a [u8],
    venue: &'a str,
    native: Arch,
}

fn measure<R: Run, T>(
    run: &mut Trace<R>,
    dir: &RunDir,
    request: &Request<'_>,
    hash: impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    use_image: impl FnOnce(
        &mut Trace<R>,
        &RunDir,
        &mut State<files::Disk>,
        VerifiedImage<'_>,
    ) -> Checked<T>,
) -> Checked<Option<T>> {
    measure_checked(run, dir, request, hash, inherited, |_| Ok(()), use_image)
}

fn measure_checked<R: Run, T>(
    run: &mut Trace<R>,
    dir: &RunDir,
    request: &Request<'_>,
    hash: impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    preflight: impl FnOnce(&Image) -> Checked<()>,
    use_image: impl FnOnce(
        &mut Trace<R>,
        &RunDir,
        &mut State<files::Disk>,
        VerifiedImage<'_>,
    ) -> Checked<T>,
) -> Checked<Option<T>> {
    let result = with_identity(run, dir, |run, state| {
        announce(&mut run.output, request.expected)?;
        let inputs = check_packet(&mut run.output, request.expected, &hash, inherited, || {
            Ok((request.manifest, request.pins))
        })?;
        let (venue, image) = launch_plan(
            &mut run.output,
            &inputs,
            request.venue,
            request.native,
            preflight,
        )?;
        if let Some(verified) = verify_image(run, dir, state, venue, image, &hash)? {
            use_image(run, dir, state, verified).map(Some)
        } else {
            Ok(None)
        }
    });
    if let Err(refusal) = &result {
        note_refusal(&mut run.output, refusal)?;
    }
    result
}

fn input_note(output: &mut Evidence, key: &str, value: impl std::fmt::Display) -> Checked<()> {
    output
        .note(key, value)
        .map_err(|_| Refusal::Missing("identity evidence"))
}

fn announce(output: &mut Evidence, expected: Digest) -> Checked<()> {
    input_note(output, "measurement_mode", "first_push")?;
    input_note(output, "input_manifest_sha256", expected)
}

fn check_packet<M: AsRef<[u8]>, P: AsRef<[u8]>>(
    output: &mut Evidence,
    expected: Digest,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
    read: impl FnOnce() -> Checked<(M, P)>,
) -> Checked<inputs::Inputs> {
    let mut verdict = "not_checked";
    let result = (|| {
        match host_tools::hash_controls(output, hash, inherited)
            .map_err(|_| Refusal::Missing("identity evidence"))?
        {
            Observation::Pass => (),
            Observation::Missing => return Err(Refusal::Missing("host hash control")),
            Observation::Reject => return Err(Refusal::Reject("host hash control")),
        }
        let (manifest, pins) = read().inspect_err(|err| {
            verdict = if matches!(err, Refusal::Missing(_)) {
                "unavailable"
            } else {
                "invalid"
            };
        })?;
        let inputs =
            inputs::load(manifest.as_ref(), expected, pins.as_ref(), hash).map_err(|err| {
                verdict = match err {
                    "input hash unavailable" => "unavailable",
                    "manifest digest" | "pins digest" => "mismatch",
                    _ => "invalid",
                };
                if verdict == "unavailable" {
                    Refusal::Missing(err)
                } else {
                    Refusal::Reject(err)
                }
            })?;
        verdict = "verified";
        Ok(inputs)
    })();
    record_packet(
        output,
        verdict,
        result.as_ref().ok().map(|inputs| inputs.closure),
    )?;
    result
}

fn record_packet(
    output: &mut Evidence,
    verdict: &str,
    closure: Option<inputs::Closure>,
) -> Checked<()> {
    input_note(output, "input_manifest_check", verdict)?;
    let (status, digest) = closure.map_or_else(
        || ("not_checked", "not_checked".to_owned()),
        |closure| {
            (
                closure.status,
                closure
                    .digest
                    .map_or_else(|| "none".to_owned(), |d| d.to_string()),
            )
        },
    );
    input_note(output, "closure_packet_status", status)?;
    input_note(output, "closure_packet_sha256", digest)
}

fn launch_plan<'a>(
    output: &mut Evidence,
    inputs: &'a inputs::Inputs,
    venue: &str,
    native: Arch,
    preflight: impl FnOnce(&Image) -> Checked<()>,
) -> Checked<(&'a Venue, &'a Image)> {
    let (venue, image) = inputs.select(venue, native).map_err(|err| {
        if err == "approved venue selector" {
            Refusal::Missing(err)
        } else {
            Refusal::Reject(err)
        }
    })?;
    input_note(output, "original_pin_digest", inputs.pins_digest)?;
    input_note(output, "pinned_index_digest", inputs.image_index)?;
    if !venue.save_only {
        preflight(image)?;
    }
    Ok((venue, image))
}

fn with_identity<R: Run, T>(
    run: &mut Trace<R>,
    dir: &RunDir,
    action: impl FnOnce(&mut Trace<R>, &mut State<files::Disk>) -> Checked<T>,
) -> Checked<T> {
    let mut state = State::with_staging(files::Disk);
    let result = action(run, &mut state);
    let cleanup = state::teardown(run, dir, &state);
    note(
        run,
        "identity_cleanup",
        if cleanup.is_ok() { "pass" } else { "missing" },
    )?;
    result.and_then(|value| {
        cleanup.map_err(|_| Refusal::Missing("identity cleanup"))?;
        Ok(value)
    })
}

fn note_refusal(output: &mut Evidence, refusal: &Refusal) -> Checked<()> {
    input_note(
        output,
        "identity_refusal",
        match refusal {
            Refusal::Reject(reason) => format!("reject {reason}"),
            Refusal::Missing(reason) => format!("inconclusive {reason}"),
        },
    )
}

fn note(run: &mut Trace<impl Run>, key: &str, value: impl std::fmt::Display) -> Checked<()> {
    run.note(key, value)
        .map_err(|_| Refusal::Missing("identity evidence"))
}

fn engine_text(run: &mut impl Run, step: Step) -> Checked<String> {
    let name = step.name;
    identity::engine_output(run, step).map_err(|error| {
        if error == "malformed" {
            Refusal::Reject(name)
        } else {
            Refusal::Missing(name)
        }
    })
}

fn inspect_json(run: &mut impl Run, step: Step) -> Checked<Value> {
    let reason = step.name;
    identity::unique_json(&engine_text(run, step)?).map_err(|_| Refusal::Reject(reason))
}

fn check_store(run: &mut Trace<impl Run>, venue: &Venue) -> Checked<()> {
    if run.engine != Engine::Docker {
        return Err(Refusal::Missing("store selector"));
    }
    let versions = inspect_json(
        run,
        Step::new(
            "check engine versions",
            [
                "version",
                "--format",
                r#"{"Client":{{json .Client.Version}},"Server":{{json .Server.Version}}}"#,
            ],
        ),
    )?;
    let version = |key| {
        identity::string(&versions, key)
            .ok()
            .filter(|v| inputs::selector_token(v, true))
            .ok_or(Refusal::Reject("engine version"))
    };
    let (client, server) = (version("Client")?, version("Server")?);
    let info = inspect_json(
        run,
        Step::new(
            "check engine store",
            [
                "info",
                "--format",
                r#"{"Driver":{{json .Driver}},"DriverStatus":{{json .DriverStatus}}}"#,
            ],
        ),
    )?;
    let driver = identity::string(&info, "Driver")
        .ok()
        .filter(|v| inputs::selector_token(v, false))
        .ok_or(Refusal::Reject("engine driver"))?;
    let status = match identity::driver_status(&info) {
        Ok(pairs) => pairs,
        Err("missing") => return Err(Refusal::Missing("store selector")),
        Err(_) => return Err(Refusal::Reject("store status")),
    };
    if status.len() > 64
        || status.iter().any(|[key, value]| {
            !inputs::safe_text(key, 1, 128) || !inputs::safe_text(value, 0, 256)
        })
    {
        return Err(Refusal::Reject("store status"));
    }
    let discriminator = status
        .iter()
        .find_map(|[key, value]| (*key == "driver-type").then_some(*value));
    if (client, server, driver, discriminator)
        != (
            venue.client.as_str(),
            venue.server.as_str(),
            venue.driver.as_str(),
            venue.discriminator.as_deref(),
        )
    {
        return Err(Refusal::Missing("store selector"));
    }
    note(run, "client_version", client)?;
    note(run, "server_version", server)?;
    note(run, "engine_driver", driver)?;
    note(run, "engine_driver_status_shape", "pairs")?;
    note(
        run,
        "engine_store_discriminator",
        discriminator.map_or_else(|| "absent".to_owned(), |value| format!("present {value}")),
    )
}

fn require_cold(run: &mut Trace<impl Run>, reference: &str) -> Checked<()> {
    const STDERR_LIMIT: usize = 256;
    let step = Step::new(
        "check cold presence",
        [
            "image",
            "inspect",
            "--format",
            "{{.Os}}/{{.Architecture}}",
            reference,
        ],
    );
    let result = run.run(&step);
    let response = result.as_ref().ok();
    let code = response.and_then(|ran| ran.code);
    let stderr: &[u8] = response.map_or(&[], |ran| ran.stderr.as_slice());
    let preview = stderr.get(..STDERR_LIMIT).unwrap_or(stderr);
    let first_line = preview
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    note(run, "cold_presence_exit", format_args!("{code:?}"))?;
    note(
        run,
        "cold_presence_stdout_bytes",
        response.map_or(0, |ran| ran.stdout.len()),
    )?;
    note(run, "cold_presence_stderr_bytes", stderr.len())?;
    note(
        run,
        "cold_presence_stderr_lines",
        stderr.split_inclusive(|byte| *byte == b'\n').count(),
    )?;
    note(
        run,
        "cold_presence_stderr",
        String::from_utf8_lossy(first_line),
    )?;
    let ran = result.map_err(|_| Refusal::Missing("cold image presence"))?;
    if ran.success && ran.stderr.is_empty() {
        return Err(Refusal::Missing("preloaded image"));
    }
    // Only the Docker no-image response for this reference is evidence
    // of absence. Other failures must not authorize a pull or removal.
    let familiar = familiar_reference(reference);
    let absent = std::str::from_utf8(&ran.stderr).is_ok_and(|stderr| {
        let message = stderr.strip_suffix('\n').unwrap_or(stderr);
        [
            "Error response from daemon: No such image",
            "Error: No such image",
        ]
        .into_iter()
        .any(|prefix| {
            message == prefix
                || message
                    .strip_prefix(prefix)
                    .and_then(|tail| tail.strip_prefix(": "))
                    .is_some_and(|name| name == reference || name == familiar)
        })
    });
    if ran.code != Some(1)
        || ran.success
        || !matches!(ran.stdout.as_slice(), b"" | b"\n")
        || !absent
    {
        return Err(Refusal::Missing("cold image presence"));
    }
    note(run, "cold_presence", "absent")
}

fn familiar_reference(reference: &str) -> &str {
    let Some(name) = reference.strip_prefix("docker.io/") else {
        return reference;
    };
    let repository = name
        .split_once('@')
        .map_or(name, |(repository, _)| repository);
    let Some((namespace, path)) = repository.split_once('/') else {
        return reference;
    };
    if namespace.is_empty() || registry_like(namespace) || path.split('/').any(str::is_empty) {
        return reference;
    }
    name.strip_prefix("library/")
        .filter(|_| !path.contains('/'))
        .unwrap_or(name)
}

fn verify_image<'a>(
    run: &mut Trace<impl Run>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    venue: &Venue,
    image: &'a Image,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<Option<VerifiedImage<'a>>> {
    check_store(run, venue)?;
    let platform = format!("linux/{}", image.arch.debian());
    let reference = format!("{REPOSITORY}@sha256:{}", image.manifest);
    let id = match venue.id_mode {
        IdMode::Config => image.config_digest,
        IdMode::Manifest => image.manifest,
    };
    let id = format!("sha256:{id}");
    note(run, "input_manifest", &reference)?;
    note(run, "pinned_config_digest", image.config_digest)?;
    note(run, "identity_platform", &platform)?;
    require_cold(run, &reference)?;
    state
        .record(dir, Object::Pulled(reference.clone()))
        .map_err(|_| Refusal::Missing("image journal"))?;
    let pulled = run
        .run(&Step::new(
            "pull image",
            ["pull", "--platform", &platform, &reference],
        ))
        .map_err(|_| Refusal::Missing("image pull"))?;
    if !pulled.success {
        return Err(Refusal::Missing("image pull"));
    }
    note(run, "cold_pull", "pass")?;
    inspect_image(run, &reference, &id, image)?;
    note(run, "cold_repository", "pass")?;
    note(run, "cold_inspect_id", &id)?;
    let cold = readback::save::checked_save(run, &id, "save cold image", venue, image, hash)?;
    note(run, "cold_saved_descriptor_digest", cold)?;
    note(run, "cold_save", "pass")?;
    inspect_image(run, &reference, &id, image)?;
    note(run, "warm_repository", "pass")?;
    note(run, "warm_inspect_id", &id)?;
    let warm = readback::save::checked_save(run, &id, "save warm image", venue, image, hash)?;
    note(run, "warm_saved_descriptor_digest", warm)?;
    if cold != warm {
        return Err(Refusal::Reject("cold and warm saved descriptors"));
    }
    note(run, "warm_reuse", "pass")?;
    note(run, "warm_save", "pass")?;
    if venue.save_only {
        note(run, "image_launch", "save_only")?;
        Ok(None)
    } else {
        Ok(Some(VerifiedImage {
            id,
            expected: image,
        }))
    }
}

fn inspect_image(run: &mut impl Run, reference: &str, id: &str, image: &Image) -> Checked<()> {
    let value = inspect_json(
        run,
        Step::new(
            "inspect image for identity",
            ["image", "inspect", "--format", IMAGE_INSPECT, reference],
        ),
    )?;
    if identity::string(&value, "Os") != Ok("linux")
        || identity::string(&value, "Architecture") != Ok(image.arch.debian())
    {
        return Err(Refusal::Reject("image platform"));
    }
    let entries =
        identity::repo_digests(&value).map_err(|_| Refusal::Reject("repository digest list"))?;
    let wanted = reference.split_once('@').map(|(_, digest)| digest);
    let mut matched = false;
    for entry in entries {
        let (repo, digest) = entry
            .split_once('@')
            .ok_or(Refusal::Reject("repository digest list"))?;
        if !repository_name(repo) {
            return Err(Refusal::Reject("repository digest list"));
        }
        matched |= matches!(repo, REPOSITORY | "debian") && Some(digest) == wanted;
    }
    if !matched {
        return Err(Refusal::Reject("repository association"));
    }

    if identity::string(&value, "Id") != Ok(id) {
        return Err(Refusal::Reject("image ID"));
    }
    if value
        .get("Config")
        .and_then(|config| inputs::Config::observed(config).ok())
        .as_ref()
        != Some(&image.config)
    {
        return Err(Refusal::Reject("inspect config"));
    }
    Ok(())
}

fn repository_name(repo: &str) -> bool {
    if repo.len() > 255 {
        return false;
    }
    let Some((first, rest)) = repo.split_once('/') else {
        return repository_component(repo);
    };
    if registry_like(first) {
        return registry(first) && rest.split('/').all(repository_component);
    }
    repo.split('/').all(repository_component)
}

fn registry_like(name: &str) -> bool {
    name.contains(['.', ':']) || name == "localhost"
}

fn registry(authority: &str) -> bool {
    let host = if let Some((host, port)) = authority.split_once(':') {
        if port.starts_with('0')
            || !port.bytes().all(|b| b.is_ascii_digit())
            || port.parse::<u16>().is_err()
        {
            return false;
        }
        host
    } else {
        authority
    };
    host.split('.').all(|label| {
        label.bytes().next().is_some_and(repository_alphanumeric)
            && label
                .bytes()
                .next_back()
                .is_some_and(repository_alphanumeric)
            && label
                .bytes()
                .all(|b| repository_alphanumeric(b) || b == b'-')
    })
}

fn repository_alphanumeric(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

fn repository_component(mut text: &str) -> bool {
    loop {
        let word =
            text.trim_start_matches(|ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit());
        if word.len() == text.len() {
            return false;
        }
        if word.is_empty() {
            return true;
        }
        text = if let Some(rest) = word
            .strip_prefix("__")
            .or_else(|| word.strip_prefix(['.', '_']))
        {
            rest
        } else if word.starts_with('-') {
            word.trim_start_matches('-')
        } else {
            return false;
        };
    }
}
