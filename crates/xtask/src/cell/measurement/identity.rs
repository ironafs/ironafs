// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Advisory engine, acquired image and launch identities.

use std::collections::BTreeSet;

use super::evidence::public_token;
use super::host_tools::HostHash;
use super::*;

pub(super) type Field<T> = Result<T, &'static str>;
pub(super) const IDENTITY_LIMIT: usize = 32 << 10;

pub(super) fn field_text(value: Field<impl ToString>) -> String {
    value.map_or_else(str::to_owned, |value| value.to_string())
}

pub(super) fn unique_json(text: &str) -> Field<json::Value> {
    fn unique(value: &json::Value) -> bool {
        match value {
            json::Value::Object(members) => {
                let mut names = BTreeSet::new();
                members
                    .iter()
                    .all(|(key, value)| names.insert(key) && unique(value))
            }
            json::Value::Array(values) => values.iter().all(unique),
            _ => true,
        }
    }

    let value = json::parse(text).map_err(|_| "malformed")?;
    if unique(&value) {
        Ok(value)
    } else {
        Err("malformed")
    }
}

pub(super) fn object(value: &json::Value) -> Field<&json::Value> {
    match value {
        json::Value::Object(_) => Ok(value),
        _ => Err("malformed"),
    }
}

pub(super) fn member<'a>(value: &'a json::Value, key: &str) -> Field<&'a json::Value> {
    object(value)?.get(key).ok_or("missing")
}

pub(super) fn string<'a>(value: &'a json::Value, key: &str) -> Field<&'a str> {
    member(value, key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("malformed")
}

fn token<'a>(value: &'a json::Value, key: &str) -> Field<&'a str> {
    string(value, key).and_then(|s| public_token(s).then_some(s).ok_or("malformed"))
}

pub(super) fn engine_output(run: &mut impl Run, step: Step) -> Field<String> {
    let step = Step {
        limit: IDENTITY_LIMIT,
        ..step
    };
    let ran = run.run(&step).map_err(|error| match error {
        Failure::OutputLimit { .. } => "malformed",
        _ => "missing",
    })?;
    if !ran.success {
        return Err("missing");
    }
    if !ran.stderr.is_empty() {
        return Err("malformed");
    }
    String::from_utf8(ran.stdout).map_err(|_| "malformed")
}

fn driver_status(value: &json::Value) -> Field<Vec<[&str; 2]>> {
    let status = member(value, "DriverStatus")?;
    if matches!(status, json::Value::Null) {
        return Err("missing");
    }
    let mut keys = BTreeSet::new();
    status
        .as_array()
        .ok_or("malformed")?
        .iter()
        .map(|row| {
            let Some([key, val]) = row.as_array() else {
                return Err("malformed");
            };
            let key = key
                .as_str()
                .filter(|key| !key.is_empty())
                .ok_or("malformed")?;
            let val = val.as_str().ok_or("malformed")?;
            if !keys.insert(key) {
                return Err("malformed");
            }
            Ok([key, val])
        })
        .collect()
}

pub(super) fn note_store(output: &mut Evidence, text: Field<&str>) -> Result<(), Failure> {
    let json = text.and_then(unique_json);
    let driver = json
        .as_ref()
        .map_err(|&error| error)
        .and_then(|v| token(v, "Driver"));
    output.note("engine_driver", field_text(driver))?;
    let status = json
        .as_ref()
        .map_err(|&error| error)
        .and_then(driver_status);
    output.note(
        "engine_driver_status",
        field_text(
            status
                .as_ref()
                .map_err(|&error| error)
                .map(|rows| format!("{rows:?}")),
        ),
    )?;
    let discriminator = status.and_then(|rows| {
        rows.into_iter()
            .find(|[key, _]| *key == "driver-type")
            .map(|[key, value]| format!("{key}={value}"))
            .ok_or("missing")
    });
    output.note("engine_store_discriminator", field_text(discriminator))
}

pub(super) fn repo_digests(value: &json::Value) -> Field<Vec<&str>> {
    let list = member(value, "RepoDigests")?;
    if matches!(list, json::Value::Null) {
        return Err("missing");
    }
    list.as_array()
        .ok_or("malformed")?
        .iter()
        .map(|item| {
            let text = item.as_str().ok_or("malformed")?;
            let (repository, digest) = text.split_once("@sha256:").ok_or("malformed")?;
            if repository.is_empty()
                || !repository
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._/:".contains(&b))
                || Digest::parse_hex(digest).is_none()
            {
                return Err("malformed");
            }
            Ok(text)
        })
        .collect()
}

fn image_id(id: &str) -> Field<Digest> {
    Digest::parse_hex(id.strip_prefix("sha256:").unwrap_or(id)).ok_or("malformed")
}

pub(super) fn id_mode(id: &str, manifest: Digest, index: Digest) -> Field<&'static str> {
    let id = image_id(id)?;
    Ok(if id == manifest {
        "manifest"
    } else if id == index {
        "index"
    } else {
        "neither"
    })
}

pub(super) fn saved_descriptor(index: &json::Value) -> Field<&json::Value> {
    match member(index, "manifests")?.as_array() {
        Some([descriptor]) => object(descriptor),
        Some([]) => Err("missing"),
        _ => Err("malformed"),
    }
}

pub(super) fn descriptor_platform(descriptor: &json::Value) -> Field<String> {
    let platform = member(descriptor, "platform")?;
    let os = token(platform, "os")?;
    let arch = token(platform, "architecture")?;
    let mut result = format!("{os}/{arch}");
    if platform.get("variant").is_some() {
        let variant = token(platform, "variant")?;
        result.push('/');
        result.push_str(variant);
    }
    Ok(result)
}

pub(super) fn config_member_digest(path: &str) -> Field<Digest> {
    path.strip_prefix("blobs/sha256/")
        .or_else(|| path.strip_suffix(".json"))
        .and_then(Digest::parse_hex)
        .ok_or("malformed")
}

pub(super) fn config_matches(path: &str, digest: Digest) -> bool {
    config_member_digest(path) == Ok(digest)
}

pub(super) fn launch_match(actual: &str, expected: &str) -> Field<bool> {
    Ok(image_id(actual)? == image_id(expected)?)
}

pub(super) struct ImageMeasure {
    pub(super) phase: &'static str,
    pub(super) manifest: Digest,
    pub(super) index: Digest,
    pub(super) hash: Option<HostHash>,
    pub(super) inspected_id: Option<String>,
}

impl ImageMeasure {
    pub(super) fn note(
        &self,
        output: &mut Evidence,
        key: &str,
        value: Field<impl ToString>,
    ) -> Result<(), Failure> {
        output.note(&format!("{}_{key}", self.phase), field_text(value))
    }
}

pub(super) fn begin<R: Run>(
    run: &mut Trace<R>,
    definition: &Definition,
    arch: Arch,
    scratch: &Path,
) -> Result<String, Failure> {
    let manifest = definition
        .image
        .platforms
        .iter()
        .find(|(platform, _)| *platform == arch)
        .map(|(_, digest)| *digest)
        .ok_or_else(|| missing("pinned manifest"))?;
    let reference = format!("{}@sha256:{manifest}", definition.image.repository);
    run.note("input_manifest", &reference)?;
    let hash = HostHash::measure(&mut run.output, scratch)?;
    run.note("pinned_index_digest", definition.image.index)?;
    // There is no independently approved config digest in the pin file.
    run.note("pinned_config_digest", "missing")?;
    run.image_measure = Some(ImageMeasure {
        phase: "cold",
        manifest,
        index: definition.image.index,
        hash,
        inspected_id: None,
    });
    super::redirects::measure(&mut run.output, definition, arch)?;
    Ok(reference)
}

pub(super) fn note_acquisition<R: Run>(
    run: &mut Trace<R>,
    phase: &'static str,
    reference: &str,
    container: &str,
) -> Result<(), Failure> {
    if let Some(image) = &mut run.image_measure {
        image.phase = phase;
    }
    let id = note_inspect(run, reference)?;
    note_launch(run, phase, container, id.as_deref())?;
    if let Some(image) = &mut run.image_measure {
        image.inspected_id = id;
    }
    Ok(())
}

fn note_inspect<R: Run>(run: &mut Trace<R>, reference: &str) -> Result<Option<String>, Failure> {
    let result = engine_output(run, Step::new("measure acquired image identity", [
        "image", "inspect", "--format",
        concat!(
            r#"{"Id":{{json .Id}},"Os":{{json .Os}},"Architecture":{{json .Architecture}},"#,
            r#""RepoDigests":{{json .RepoDigests}}}"#,
        ),
        reference,
    ])).and_then(|text| unique_json(&text));
    let Some(image) = &run.image_measure else {
        return Ok(None);
    };
    let value = result.as_ref().map_err(|&error| error);
    let id = value
        .and_then(|v| string(v, "Id"))
        .and_then(|id| image_id(id).map(|_| id));
    let repos = value
        .and_then(repo_digests)
        .map(|repos| format!("{repos:?}"));
    image.note(&mut run.output, "repo_digests", repos)?;
    image.note(&mut run.output, "inspect_id", id)?;
    image.note(
        &mut run.output,
        "inspect_os",
        value.and_then(|v| token(v, "Os")),
    )?;
    image.note(
        &mut run.output,
        "inspect_arch",
        value.and_then(|v| token(v, "Architecture")),
    )?;
    image.note(
        &mut run.output,
        "inspect_id_relation",
        id.and_then(|id| id_mode(id, image.manifest, image.index)),
    )?;
    Ok(id.ok().map(str::to_owned))
}

pub(super) fn note_launch<R: Run>(
    run: &mut Trace<R>,
    phase: &str,
    container: &str,
    expected: Option<&str>,
) -> Result<(), Failure> {
    let found = engine_output(
        run,
        Step::new(
            "measure launched image identity",
            [
                "container",
                "inspect",
                "--format",
                "{{json .Image}}",
                container,
            ],
        ),
    )
    .and_then(|text| {
        let value = unique_json(&text)?;
        let value = value.as_str().ok_or("malformed")?;
        image_id(value).map(|_| value.to_owned())
    });
    let actual = found.as_deref().map_err(|&error| error);
    let matches = actual.and_then(|id| launch_match(id, expected.ok_or("missing")?));
    run.note(&format!("{phase}_launched_image"), field_text(actual))?;
    run.note(
        &format!("{phase}_launched_image_matches_inspect"),
        field_text(matches),
    )
}
