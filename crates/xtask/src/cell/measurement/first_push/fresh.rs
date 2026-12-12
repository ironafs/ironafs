// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run the fresh-base query only after stopped and running verifications.

#[cfg(test)]
pub(super) mod tests;

use std::collections::BTreeMap;

use super::*;
use evidence::first_push::{
    ARGS_LABEL, CMD_LABEL, CONFIG_LABEL, ENTRYPOINT_LABEL, ENV_COUNT_LABEL, ENV_FRONTEND_LABEL,
    ENV_LABEL, ENV_LC_ALL_LABEL, ENV_PATH_LABEL, OPEN_STDIN_LABEL, PATH_LABEL, STDIN_ONCE_ABSENT,
    STDIN_ONCE_FALSE, STDIN_ONCE_KEY, STDIN_ONCE_LABEL, STDIN_ONCE_NULL, STDIN_ONCE_OTHER_TYPE,
    TTY_LABEL, USER_LABEL, VERIFIER_CONFIG_MISMATCH_KEY, VERIFIER_CONFIGURATION, VERIFIER_CREATE,
    VERIFIER_ID, VERIFIER_IDENTITY, VERIFIER_ISOLATION, VERIFIER_JOURNAL, VERIFIER_RUNNING,
    VERIFIER_START, VERIFIER_STOPPED, WORKING_DIR_LABEL, base_inventory,
};
use inputs::Hardlinks;
use inputs::base;
use readback::{
    Rows,
    fresh::{self, Fresh, METHODS, REVIEWED_PATH},
};

const IDLE: &str = "IFS= read -r ignored";
const VERIFIER_ID_LABEL: &str = "<verifier-id>";
const VERIFIER_INSPECT: &str = concat!(
    r#"{"Id":{{json .Id}},"Image":{{json .Image}},"State":{{json .State}},"#,
    r#""Mounts":{{json .Mounts}},"HostConfig":{{json .HostConfig}},"#,
    r#""Config":{{json .Config}},"Path":{{json .Path}},"Args":{{json .Args}}}"#,
);
const SCRATCH: &str = "/tmp/ironafs-query.";
const QUERY: &str = r#"set -eu
umask 077
trap '"$2" -rf -- "$TMPDIR"' EXIT
"$1" > "$TMPDIR/status"
"$3" --admindir="$TMPDIR" -W -f='${Package}\t${Architecture}\t${Version}\t${Status}\n'
"$2" -rf -- "$TMPDIR"
trap - EXIT
"#;
const EXEC_LIMIT: usize = 128 << 10;

#[derive(Debug)]
pub(super) struct CheckedBase {
    pub(super) tools: BTreeMap<&'static str, base::Tool>,
    pub(super) keyrings: base::Inventory,
    pub(super) rows: Rows,
    pub(super) measured_pair: bool,
}

pub(super) struct Qualification<'a> {
    venue: &'a Venue,
    image: &'a Image,
    hardlinks: Hardlinks,
}

impl<'a> Qualification<'a> {
    pub(super) fn select(
        output: &mut Evidence,
        inputs: &'a inputs::Inputs,
        name: &str,
        native: Arch,
    ) -> Checked<Self> {
        let (venue, image) = launch_plan(output, inputs, name, native, preflight)?;
        let hardlinks = inputs.export_hardlinks(venue);
        if hardlinks == Hardlinks::MeasuredPerlPair {
            fresh::check_pair_preflight(&image.base)?;
        }
        Ok(Self {
            venue,
            image,
            hardlinks,
        })
    }

    pub(super) fn measure(
        self,
        run: &mut Trace<impl Run>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
        hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
    ) -> Checked<Option<CheckedBase>> {
        verify_image(run, dir, state, self.venue, self.image, hash)?
            .map(|image| qualify(run, dir, state, &image, self.hardlinks, hash))
            .transpose()
    }
}

pub(in crate::cell::measurement) struct StoppedExport<'a> {
    id: String,
    expected: &'a base::Base,
    hardlinks: Hardlinks,
}

impl<'a> StoppedExport<'a> {
    pub(in crate::cell::measurement) fn id(&self) -> &str {
        &self.id
    }

    pub(in crate::cell::measurement) fn expected(&self) -> &'a base::Base {
        self.expected
    }

    pub(in crate::cell::measurement) fn observes_pair(&self) -> bool {
        self.hardlinks == Hardlinks::MeasuredPerlPair
    }
}

pub(super) fn measure_base(
    run: &mut Trace<impl Run>,
    dir: &RunDir,
    request: &Request<'_>,
    hash: impl Fn(&[u8]) -> identity::Field<Digest>,
    inherited: impl FnOnce() -> identity::Field<Digest>,
) -> Checked<Option<CheckedBase>> {
    measure_checked(
        run,
        dir,
        request,
        &hash,
        inherited,
        |run, dir, state, inputs| {
            Qualification::select(&mut run.output, inputs, request.venue, request.native)?
                .measure(run, dir, state, &hash)
        },
    )
}

pub(super) fn preflight(image: &Image) -> Checked<()> {
    if image.config.acquisition_path().map_err(Refusal::Reject)? != REVIEWED_PATH {
        return Err(Refusal::Reject("base command PATH"));
    }
    fresh::check_apt_roots(&image.base)
}

fn verifier_env() -> [String; 3] {
    let [_, _, _, locale, frontend] = ENV;
    [
        format!("PATH={REVIEWED_PATH}"),
        locale.to_owned(),
        frontend.to_owned(),
    ]
}

fn qualify(
    run: &mut Trace<impl Run>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    image: &VerifiedImage<'_>,
    hardlinks: Hardlinks,
    hash: &impl Fn(&[u8]) -> identity::Field<Digest>,
) -> Checked<CheckedBase> {
    let id = image.create_stopped(run, dir, state)?;
    let expected = &image.expected.base;
    let stopped = StoppedExport {
        id,
        expected,
        hardlinks,
    };
    let mut checked = fresh::export(run, &stopped, hash)?;
    let status = checked.take_status()?;
    note(run, "base_export", "verified")?;
    note(
        run,
        "base_status",
        format_args!(
            "{} bytes {}",
            expected.status.bytes,
            expected
                .status
                .digest
                .ok_or(Refusal::Reject("base status digest"))?
        ),
    )?;
    note(
        run,
        "base_pending",
        format_args!("verified {} paths", expected.pending.len()),
    )?;
    note(run, "base_cp_selection", "verified image PATH cp -P")?;

    let verifier = start(run, dir, state, &image.id, &checked)?;
    let apt_config = absolute(checked.tool("apt-config")?);
    let dump = exec(
        run,
        &verifier,
        &checked,
        "read effective APT selectors",
        &[&apt_config, "dump"],
        None,
    )?;
    let methods = apt_methods(&dump)?;
    checked.https(methods)?;
    note(
        run,
        "base_https_selection",
        "verified apt-get and apt-helper methods",
    )?;

    let rows = query(run, &verifier, &checked, status)?;
    compare_rows(&rows, &expected.rows, image.expected.arch)?;
    let result = CheckedBase {
        tools: expected.tools.clone(),
        keyrings: expected.keyrings.clone(),
        rows,
        measured_pair: checked.measured_pair(),
    };
    result.record(run)?;
    Ok(result)
}

impl CheckedBase {
    fn record(&self, run: &mut Trace<impl Run>) -> Checked<()> {
        for (key, values) in base_inventory(&self.tools, &self.keyrings, &self.rows) {
            for value in values {
                note(run, key, value)?;
            }
        }
        Ok(())
    }
}

fn absolute(tool: &base::Tool) -> String {
    format!("/{}", tool.path)
}

/// Start without attaching to PID 1. Its idle read needs open, unwritten stdin
/// throughout the run on the dedicated venue. Only the exec process receives query input.
fn start(
    run: &mut Trace<impl Run>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    image: &str,
    checked: &Fresh<'_>,
) -> Checked<String> {
    let name = format!("ironafs-cell-{}-base-verifier", dir.id);
    let shell = absolute(checked.tool("sh")?);
    state
        .record(dir, Object::Container(name.clone()))
        .map_err(|_| Refusal::Missing(VERIFIER_JOURNAL))?;
    let mut create = Step::new(
        VERIFIER_CREATE,
        [
            "create",
            "--name",
            &name,
            "--pull=never",
            "--network=none",
            "--restart=no",
            "--user=0",
            "--workdir=/",
            "--interactive",
            "--entrypoint",
            &shell,
        ],
    );
    for setting in verifier_env() {
        create
            .args
            .extend([OsString::from("--env"), setting.into()]);
    }
    create.args.extend([image, "-c", IDLE].map(OsString::from));
    let created = engine_text(run, create)?;
    let id = object_id(&created).ok_or(Refusal::Reject(VERIFIER_ID))?;
    inspect_verifier(run, id, image, &shell, false, note)?;
    engine_text(
        run,
        Step::new(VERIFIER_START, ["start"]).with_object_id(id, VERIFIER_ID_LABEL),
    )?;
    inspect_verifier(run, id, image, &shell, true, note)?;
    note(run, "base_verifier", "checked stopped then running")?;
    Ok(id.to_owned())
}

fn inspect_verifier<R: Run>(
    run: &mut R,
    id: &str,
    image: &str,
    shell: &str,
    running: bool,
    mut report: impl FnMut(&mut R, &'static str, String) -> Checked<()>,
) -> Checked<()> {
    let (phase, stage) = if running {
        (VERIFIER_RUNNING, "running")
    } else {
        (VERIFIER_STOPPED, "stopped")
    };
    let value = inspect_json(
        run,
        Step::new(
            phase,
            ["container", "inspect", "--format", VERIFIER_INSPECT],
        )
        .with_object_id(id, VERIFIER_ID_LABEL),
    )?;
    if identity::string(&value, "Id") != Ok(id) || identity::string(&value, "Image") != Ok(image) {
        return Err(Refusal::Reject(VERIFIER_IDENTITY));
    }
    if !isolated(&value, running) {
        return Err(Refusal::Reject(VERIFIER_ISOLATION));
    }
    let (failed, stdin_once) = configuration_mismatches(&value, shell);
    if !failed.is_empty() {
        report(
            run,
            VERIFIER_CONFIG_MISMATCH_KEY,
            format!("{stage} {}", failed.join(",")),
        )?;
        if !running && let Some(shape) = stdin_once {
            report(run, STDIN_ONCE_KEY, shape.to_owned())?;
        }
        return Err(Refusal::Reject(VERIFIER_CONFIGURATION));
    }
    Ok(())
}

/// Returns fixed labels for failed predicates and a fixed shape when an
/// object `Config` has a `StdinOnce` mismatch.
fn configuration_mismatches(
    value: &Value,
    shell: &str,
) -> (Vec<&'static str>, Option<&'static str>) {
    let mut failed = Vec::new();
    let mut check = |label: &'static str, matches: bool| {
        if !matches {
            failed.push(label);
        }
    };
    check(PATH_LABEL, identity::string(value, PATH_LABEL) == Ok(shell));
    check(ARGS_LABEL, arguments(value, ARGS_LABEL, &["-c", IDLE]));
    let Ok(config) = identity::member(value, CONFIG_LABEL).and_then(identity::object) else {
        failed.push(CONFIG_LABEL);
        return (failed, None);
    };
    check(
        ENTRYPOINT_LABEL,
        arguments(config, ENTRYPOINT_LABEL, &[shell]),
    );
    check(CMD_LABEL, arguments(config, CMD_LABEL, &["-c", IDLE]));
    check(USER_LABEL, identity::string(config, USER_LABEL) == Ok("0"));
    check(
        WORKING_DIR_LABEL,
        identity::string(config, WORKING_DIR_LABEL) == Ok("/"),
    );
    check(
        OPEN_STDIN_LABEL,
        config.get(OPEN_STDIN_LABEL) == Some(&Value::Bool(true)),
    );
    let stdin_once = match config.get(STDIN_ONCE_LABEL) {
        Some(Value::Bool(true)) => None,
        Some(Value::Bool(false)) => Some((STDIN_ONCE_LABEL, STDIN_ONCE_FALSE)),
        None => Some((STDIN_ONCE_LABEL, STDIN_ONCE_ABSENT)),
        Some(Value::Null) => Some((STDIN_ONCE_LABEL, STDIN_ONCE_NULL)),
        Some(_) => Some((STDIN_ONCE_LABEL, STDIN_ONCE_OTHER_TYPE)),
    };
    if let Some((label, _)) = stdin_once {
        check(label, false);
    }
    check(
        TTY_LABEL,
        config.get(TTY_LABEL) == Some(&Value::Bool(false)),
    );
    environment_mismatches(config, &mut failed);
    (failed, stdin_once.map(|(_, shape)| shape))
}

fn isolated(value: &Value, running: bool) -> bool {
    let Some(state) = value.get("State") else {
        return false;
    };
    let Some(host) = isolated_host_config(value) else {
        return false;
    };
    let Some(restart) = host.get("RestartPolicy") else {
        return false;
    };
    let status = if running { "running" } else { "created" };
    identity::string(state, "Status") == Ok(status)
        && state.get("Running") == Some(&Value::Bool(running))
        && identity::string(restart, "Name") == Ok("no")
        && restart
            .get("MaximumRetryCount")
            .is_some_and(|n| matches!(n, Value::Number(n) if n == "0"))
        && host.get("AutoRemove") == Some(&Value::Bool(false))
}

fn arguments(value: &Value, key: &str, expected: &[&str]) -> bool {
    value
        .get(key)
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .map(Value::as_str)
                .eq(expected.iter().copied().map(Some))
        })
}

fn environment_mismatches(config: &Value, failed: &mut Vec<&'static str>) {
    let Some(env) = config.get(ENV_LABEL).and_then(Value::as_array) else {
        failed.push(ENV_LABEL);
        return;
    };
    let expected = verifier_env();
    if env.len() != expected.len() {
        failed.push(ENV_COUNT_LABEL);
    }
    for (label, entry) in [ENV_PATH_LABEL, ENV_LC_ALL_LABEL, ENV_FRONTEND_LABEL]
        .into_iter()
        .zip(expected)
    {
        if !env.iter().any(|row| row.as_str() == Some(entry.as_str())) {
            failed.push(label);
        }
    }
}

fn apt_methods(dump: &str) -> Checked<&str> {
    const REQUIRED: [(&str, &str); 3] = [
        ("Dir::Etc::main", "apt.conf"),
        ("Dir::Etc::parts", "apt.conf.d"),
        ("Dir::Bin::methods", METHODS),
    ];
    crate::cell::archive::check_apt_config("effective APT selection", dump)
        .map_err(|_| Refusal::Reject("base APT selectors"))?;
    let mut found = [false; REQUIRED.len()];
    let mut methods = None;
    for line in dump.lines() {
        let (key, value) = line
            .strip_suffix("\";")
            .and_then(|s| s.split_once(" \""))
            .ok_or(Refusal::Reject("base APT selectors"))?;
        if key.to_ascii_lowercase().starts_with("dir::bin::methods::") {
            return Err(Refusal::Reject("base APT selectors"));
        }
        for ((name, approved), seen) in REQUIRED.iter().zip(&mut found) {
            if key.eq_ignore_ascii_case(name) {
                if *name == "Dir::Bin::methods" {
                    let path = value
                        .strip_prefix('/')
                        .ok_or(Refusal::Reject("base APT selectors"))?;
                    methods = Some(path.strip_suffix('/').unwrap_or(path));
                }
                if *seen
                    || methods
                        .filter(|_| *name == "Dir::Bin::methods")
                        .unwrap_or(value)
                        != *approved
                {
                    return Err(Refusal::Reject("base APT selectors"));
                }
                *seen = true;
            }
        }
    }
    if found.into_iter().all(|seen| seen) {
        methods.ok_or(Refusal::Reject("base APT selectors"))
    } else {
        Err(Refusal::Reject("base APT selectors"))
    }
}

fn scratch_path(output: &str) -> Checked<&str> {
    let path = output
        .strip_suffix('\n')
        .ok_or(Refusal::Reject("base query scratch"))?;
    let token = path
        .strip_prefix(SCRATCH)
        .ok_or(Refusal::Reject("base query scratch"))?;
    if token.len() != 10 || !token.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(Refusal::Reject("base query scratch"));
    }
    Ok(path)
}

fn query(
    run: &mut Trace<impl Run>,
    id: &str,
    checked: &Fresh<'_>,
    status: Vec<u8>,
) -> Checked<Rows> {
    let mktemp = absolute(checked.tool("mktemp")?);
    let output = exec(
        run,
        id,
        checked,
        "create private base query directory",
        &[&mktemp, "-d", &format!("{SCRATCH}XXXXXXXXXX")],
        None,
    )?;
    let scratch = scratch_path(&output)?;
    let tmp = format!("TMPDIR={scratch}");
    let shell = absolute(checked.tool("sh")?);
    let cat = absolute(checked.tool("cat")?);
    let rm = absolute(checked.tool("rm")?);
    let dpkg = absolute(checked.tool("dpkg-query")?);
    let output = exec(
        run,
        id,
        checked,
        "query verified base packages",
        &[&tmp, &shell, "-c", QUERY, "query", &cat, &rm, &dpkg],
        Some(status),
    )?;
    if !output.ends_with('\n') || output.contains('\r') {
        return Err(Refusal::Reject("base query row framing"));
    }
    readback::package_rows(&output).map_err(|_| Refusal::Reject("base query rows"))
}

fn compare_rows(rows: &Rows, expected: &Rows, arch: Arch) -> Checked<()> {
    if rows != expected {
        return Err(Refusal::Reject("base package rows"));
    }
    for (name, arch, version) in [
        ("sqv", arch.debian(), "1.3.0-3+b2"),
        ("debian-archive-keyring", "all", "2025.1"),
    ] {
        if rows
            .get(&(name.to_owned(), arch.to_owned()))
            .is_none_or(|(v, status)| v != version || status != "install ok installed")
        {
            return Err(Refusal::Reject("base package identities"));
        }
    }
    Ok(())
}

fn exec(
    run: &mut Trace<impl Run>,
    id: &str,
    checked: &Fresh<'_>,
    phase: &'static str,
    args: &[&str],
    stdin: Option<Vec<u8>>,
) -> Checked<String> {
    let mut step = Step::new(phase, ["exec"]);
    if stdin.is_some() {
        step.args.push("-i".into());
    }
    step.args
        .extend([OsString::from(id), absolute(checked.tool("env")?).into()]);
    step.args.push("-i".into());
    step.args.extend(verifier_env().map(OsString::from));
    step.args.extend(args.iter().map(OsString::from));
    step.stdin = stdin;
    step.limit = EXEC_LIMIT;
    step.secret = true;
    crate::cell::runtime::checked_output(run, &step).map_err(|err| match err {
        Failure::Step { .. }
        | Failure::Stderr { .. }
        | Failure::UnexpectedOutput { .. }
        | Failure::OutputLimit { .. } => Refusal::Reject(phase),
        _ => Refusal::Missing(phase),
    })
}
