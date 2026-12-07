# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Run one reviewed handling in a disposable A1 or A6 venue."""

import argparse
from contextlib import nullcontext
import json
import os
import pwd
import shutil
import signal
import subprocess
import sys
from pathlib import Path

from controls import (
    select, selected_env_arguments, selected_environment, selected_fixture_variables, selected_lookup_environment,
)
from fixtures import (
    GIT_EXECUTABLE, FixtureError, Layout, Manifest, ProbeInput, emit_evidence, match, read_json,
    small_regular_file, stable_json, strict_object, write_new,
)
from fuse_context import PRIVILEGES, compile_test, isolated_test, mount_kind, selected_case
from instrument import install
from probe import attempted_paths
from records import (
    A1_PR_BASE, A1_STEP, A1_TARGET_CONTEXTS, ACCESS_PATHS, ASSETS, COMMIT, GIT_VARIANTS, HOME_PROBE_FIELDS, PHASES, SCHEMA,
    checked_a1_job, checked_a1_result, checked_assets, checked_fields, checked_handling, checked_home_fields,
    digest, encode, evidence, hosted_fields, inherited_home_scope, utc_key, utc_now,
)

A6_BASE = Path("/opt/ironafs-a6")
A6_WORKSPACE_TREE = "9448f2121c6f807f37479766512cb4bfe709dcb6"
A6_EVIDENCE = Path("/dev/disk/by-id/virtio-a6-evidence")
PREP_ENV = {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null"}
OS_SUBCASES = {
    "restricted-v6", "statvfs", "namespace-v6only-zero", "namespace-v6only-one",
    "core-file", "core-pipe", "privileged",
}
DRIVER = ("controls.py", "fixtures.py", "fuse_context.py", "instrument.py", "network.py", "probe.py", "records.py", "commit-message.txt")
A1_DRIVER_PATH = Path("crates/xtask/tests/fixtures/stage-a")
A1_WORKFLOW_PATH = ".github/workflows/stage-a.yml"
NAMESPACE_V6ONLY = {"namespace-v6only-zero", "namespace-v6only-one"}
ROOT_WITNESS_KINDS = {"privileged", "fuse-getattr", "fuse-invalid"}
A1_ELEVATED_KINDS = {*PRIVILEGES, *NAMESPACE_V6ONLY, "privileged", "restricted-v6"}


def command(argv, cwd, env=None, capture_output=False, input=None):
    return subprocess.run(argv, cwd=cwd, env=env, capture_output=capture_output, input=input,
                          timeout=60, check=True)


def head(path, revision="HEAD"):
    result = command([GIT_EXECUTABLE, "-c", f"safe.directory={path}", "rev-parse", "--verify", revision],
                     path, capture_output=True)
    return result.stdout.decode("ascii").strip()


def snapshot(layout, base_repository):
    if layout.manifest.venue == "a6":
        shutil.copytree(A6_BASE / "source", layout.work, symlinks=True,
                        ignore=shutil.ignore_patterns("target"))
        tree = command([GIT_EXECUTABLE, "write-tree"], layout.work, capture_output=True).stdout.decode("ascii").strip()
        command([GIT_EXECUTABLE, "diff", "--quiet"], layout.work, capture_output=True)
        untracked = command([GIT_EXECUTABLE, "ls-files", "--others", "-z"], layout.work, capture_output=True).stdout
        if tree != A6_WORKSPACE_TREE or untracked:
            raise FixtureError("unexpected trusted A6 source tree")
        return
    # Archive only the public pinned base. Inert measurement files from the
    # preparation branch are not copied through the default workspace build.
    if head(base_repository) != layout.manifest.base:
        raise FixtureError("public base checkout differs from pinned source")
    layout.work.mkdir(mode=0o700)
    archive = layout.root / "source.tar"
    with archive.open("xb") as output:
        argv = [GIT_EXECUTABLE, "-c", f"safe.directory={base_repository}", "archive", "--format=tar", layout.manifest.base]
        subprocess.run(argv, cwd=base_repository, stdout=output, timeout=60, check=True)
    command(["tar", "-xf", str(archive)], layout.work)
    scratch_git(layout, "init", "--quiet")
    scratch_git(layout, "add", "--all")


def scratch_git(layout, *arguments):
    env = os.environ.copy()
    env.update(PREP_ENV)
    env.update(GIT_DIR=str(layout.work / ".git"), GIT_WORK_TREE=str(layout.work))
    command([GIT_EXECUTABLE, *arguments], layout.work, env=env)


def prepared_drivers(layout, manifest_path):
    raw = small_regular_file(manifest_path, 8192)
    if digest(raw) != layout.manifest.sha256:
        raise FixtureError("selected manifest changed during setup")
    write_new(layout.probe_input, ProbeInput.from_manifest(layout.manifest).encode())
    driver = layout.root / "driver"
    driver.mkdir(mode=0o700)
    sources = Path(__file__).resolve().parent
    for name in DRIVER:
        shutil.copyfile(sources / name, driver / name)


def bounded_process(argv, layout, env, timeout, elevated=False, service=None):
    if layout.manifest.venue == "a1":
        from a1_timeout import bounded_hosted
        return bounded_hosted(argv, layout, env, timeout, elevated, service)
    output = layout.root / "handling.log"
    with output.open("xb") as log:
        with subprocess.Popen(argv, cwd=layout.work, env=env, stdout=log, stderr=subprocess.STDOUT,
                              start_new_session=True) as process:
            try:
                return process.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()
                return 124


def glibc_228():
    return os.confstr("CS_GNU_LIBC_VERSION") == "glibc 2.28"


def nextest_args(manifest):
    args = ["cargo", "nextest", "run"]
    if manifest.context == "workspace":
        args.append("--workspace")
    else:
        target = target_args(manifest.context)
        args.extend(["-p", "ironafs-os", *target])
    if manifest.venue == "a1":
        args.extend(["--profile", "ci", "--locked"])
    options = []
    if context_kind(manifest.context) in OS_SUBCASES:
        options = ["-E", "test(=stage_a_observes_nextest_context)"]
    elif context_kind(manifest.context) == "glibc-2-28-fuse":
        options = ["--run-ignored", "only", "-E", f"test(={selected_case(manifest.context)})"]
    return [*args, "--retries", "0", "--no-tests", "fail", *options]


def context_kind(context):
    if mount_kind(context) is not None:
        return mount_kind(context)
    if context in A1_TARGET_CONTEXTS or context in ("workspace", "fuzz-replay"):
        return context
    kind, sep, variant = context.rpartition("-")
    return kind if sep and variant in ("gnu", "musl") and kind in OS_SUBCASES else None


def target_args(context):
    kind = context_kind(context)
    if kind is None or (kind in ("glibc-2-28", "glibc-2-28-fuse") and not glibc_228()):
        raise FixtureError("unqualified target context")
    suffix = "musl" if context.endswith("-musl") else "gnu"
    return ["--target", f"{os.uname().machine}-unknown-linux-{suffix}"]


def handling(layout):
    manifest = layout.manifest
    entry = manifest.entry
    checked_handling(manifest.venue, manifest.context, entry)
    locked = ["--locked"] if manifest.venue == "a1" else []
    kind = context_kind(manifest.context)
    if kind == "fuzz-replay":
        return ["cargo", "--locked", "xtask", "fuzz"], 1500
    if entry == "build":
        target = [] if manifest.context == "workspace" else target_args(manifest.context)
        return ["cargo", "build", "--workspace", *target, *locked], 900
    if entry == "nextest":
        return nextest_args(manifest), 900
    if entry == "rustdoc":
        crate = (["--workspace"] if manifest.context == "workspace"
                 else ["-p", "ironafs-os", *target_args(manifest.context)])
        return ["cargo", "test", "--doc", *crate, *locked], 300
    if entry == "commit-hook":
        message = layout.root / "driver" / "commit-message.txt"
        return ["cargo", "xtask", "trailers", "commit", str(message)], 300
    if entry in ("push-nextest", "push-rustdoc"):
        return ["cargo", "xtask", "check"], 3900
    if entry == "program":
        return ["cargo", "run", "-p", "xtask", "--example", "stage_a", *locked], 900
    if entry == "check-bans":
        return ["cargo", "xtask", "check-bans"], 360
    raise FixtureError("unknown handling")


def bounded_with_root_witness(argv, layout, env, deadline):
    witness = nullcontext()
    manifest = layout.manifest
    if (manifest.venue == "a1" and manifest.phase == "deciding"
            and context_kind(manifest.context) in ROOT_WITNESS_KINDS):
        from namespace_home import admitted_home_witness

        witness = admitted_home_witness(layout)
    with witness:
        return bounded_process(argv, layout, env, deadline, elevated=True)


def scoped_handling(layout):
    argv, deadline = handling(layout)
    kind = context_kind(layout.manifest.context)
    service = None
    if kind == "privileged":
        unset, assignments = selected_env_arguments(layout)
        runner = ["sudo", "env", *unset, "--", *assignments]
        # Cargo and Nextest split this runner string into words. All words
        # must be fixed options or literal tokens from the selected fixture.
        if any(not match(word, r"[A-Za-z0-9_./:=-]+") for word in runner):
            raise FixtureError("invalid word in the privileged fixture runner")
        names = {"CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER": " ".join(runner)}
        with selected_environment(names):
            return bounded_with_root_witness(argv, layout, None, deadline)
    if kind == "restricted-v6":
        from a1_timeout import SERVICE_START_SECONDS, SERVICE_STOP_SECONDS, owned_name
        binary = compile_test(layout.work, target_args(layout.manifest.context)[1])
        user = command(["id", "-un"], layout.work, capture_output=True).stdout.decode("ascii").strip()
        service = owned_name() + ".service"
        deadline = 300
        # Manifest.read admits only fixed-format synthetic markers. Each explicit
        # assignment is a single argument and the service command follows --.
        variables = [f"--setenv={name}={value}" for name, value in selected_fixture_variables(layout).items()]
        for name, value in selected_lookup_environment(layout).items():
            if value is None:
                variables.extend(("-p", f"UnsetEnvironment={name}"))
            else:
                variables.append(f"--setenv={name}={value}")
        argv = ["sudo", "-n", "systemd-run", "--quiet", "--wait", "--pipe",
                f"--unit={service}", "-p", f"RuntimeMaxSec={deadline}s",
                "-p", f"TimeoutStartSec={SERVICE_START_SECONDS}s", "-p", f"TimeoutStopSec={SERVICE_STOP_SECONDS}s",
                "-p", "KillMode=control-group",
                "-p", f"User={user}", "-p", "RestrictAddressFamilies=~AF_INET6",
                *variables, "--", str(binary), "--exact", "stage_a_observes_nextest_context"]
    elif kind in NAMESPACE_V6ONLY:
        value = "1" if kind.endswith("-one") else "0"
        home = Path.home()
        unset, assignments = selected_env_arguments(layout)
        witness = nullcontext()
        if layout.manifest.phase == "deciding":
            from namespace_home import admitted_home_witness

            witness = admitted_home_witness(layout)
        with witness as home_digest:
            script = 'sysctl -q -w net.ipv6.bindv6only="$IRONAFS_OS_TEST_BINDV6ONLY" && ip link set lo up && exec "$@"'
            arguments = argv
            if home_digest is not None:
                script = '[ "$(printf %s "${HOME-}" | /usr/bin/sha256sum)" = "$1  -" ] && shift && ' + script
                arguments = [home_digest, *argv]
            namespace = [
                "sudo", "-n", "env", *unset, f"PATH={os.environ['PATH']}",
                f"CARGO_HOME={os.environ.get('CARGO_HOME', home / '.cargo')}",
                f"RUSTUP_HOME={os.environ.get('RUSTUP_HOME', home / '.rustup')}",
                f"IRONAFS_OS_TEST_BINDV6ONLY={value}", *assignments, "unshare", "--net", "--", "/bin/sh",
                "-c", script, "--", *arguments,
            ]
            return bounded_process(namespace, layout, None, deadline, elevated=True)
    return bounded_process(argv, layout, None, deadline, elevated=kind in A1_ELEVATED_KINDS, service=service)


def observation(layout, entry):
    data = read_json(layout.root / f"observed-{entry}.json", 16384)
    manifest = layout.manifest
    requirement = {
        "run": manifest.run, "challenge": manifest.challenge, "manifest": manifest.sha256,
        "venue": manifest.venue, "context": manifest.context, "entry": entry,
    }
    home_fields = HOME_PROBE_FIELDS if inherited_home_scope(manifest.venue, manifest.phase, manifest.context) else {}
    hosted = {"observed_utc", "attempted_paths"} if manifest.venue == "a1" else set()
    if data.keys() != {*requirement, "assets", "network", "hosted_context", *home_fields, *hosted} or any(
            data[key] != value for key, value in requirement.items()):
        raise FixtureError("observation identity mismatch")
    if home_fields:
        checked_home_fields({key: data[key] for key in home_fields}, home_fields)
    checked_assets(data["assets"])
    if manifest.venue == "a6":
        checked_fields(data["network"], SCHEMA[-1])
        if data["hosted_context"] is not None:
            raise FixtureError("unexpected hosted context in A6")
    else:
        if data["network"] is not None:
            raise FixtureError("unexpected hosted network probe")
        checked_fields(data["hosted_context"], hosted_fields(manifest.context))
        utc_key(data["observed_utc"])
        if data["attempted_paths"] != attempted_paths(layout):
            raise FixtureError("unexpected synthetic operation path")
    return data


def evidence_device(blob):
    device = A6_EVIDENCE.resolve(strict=True)
    if not device.is_block_device() or not str(device).startswith("/dev/vd"):
        raise FixtureError("invalid evidence device")
    with device.open("r+b", buffering=0) as output:
        if output.write(blob) != len(blob):
            raise FixtureError("short evidence write")
        os.fsync(output.fileno())


def publish_a6(data, status):
    identity = {"version": "1", **{key: data[key] for key in ("manifest", "run", "challenge")}}
    command_record = {"entry": data["entry"], "status": str(status)}
    fields = [identity, command_record, *(data["assets"][asset] for asset in ASSETS), data["network"]]
    evidence_device(encode(fields))


def payload_digest(repository):
    from workflow_matrix import verify_admission

    source = repository / A1_DRIVER_PATH
    names = (*DRIVER, "run.py", "run-a1.sh", "install-nextest.sh", "a1-measurement.yml",
             "a1_timeout.py", "a1-gate.c", "namespace_home.py", "workflow_matrix.py")
    entries = {name: digest(small_regular_file(source / name, 32768)) for name in names}
    active = small_regular_file(repository / A1_WORKFLOW_PATH, 32768)
    verify_admission(active, A1_PR_BASE)
    if digest(active) != entries["a1-measurement.yml"]:
        raise FixtureError("active workflow differs from the reviewed template")
    entries[A1_WORKFLOW_PATH] = digest(active)
    return digest(stable_json(entries))


def checkout_identity(repository, github_sha, base, proposed):
    checkout = head(repository)
    if not match(checkout, COMMIT) or checkout != github_sha:
        raise FixtureError("hosted merge checkout mismatch")
    # A shallow checkout still has the ordered headers of the commit object.
    commit = command(
        [GIT_EXECUTABLE, "--no-replace-objects", "-c", f"safe.directory={repository}", "cat-file", "commit", checkout],
        repository, capture_output=True,
    ).stdout
    headers = commit.split(b"\n\n", 1)[0].splitlines()
    trees = [line[5:].decode("ascii") for line in headers if line.startswith(b"tree ")]
    parents = [line[7:].decode("ascii") for line in headers if line.startswith(b"parent ")]
    if len(trees) != 1 or not match(trees[0], COMMIT):
        raise FixtureError("invalid hosted merge tree")
    if len(parents) != 2 or not all(match(parent, COMMIT) for parent in parents) or parents != [base, proposed]:
        raise FixtureError("hosted merge parents differ from the event base and head")
    return {"github_sha": github_sha, "checkout_sha": checkout, "checkout_tree": trees[0], "checkout_parents": parents}


def hosted_checkout(repository, context):
    env = os.environ
    if (env.get("GITHUB_ACTIONS") != "true" or env.get("GITHUB_EVENT_NAME") != "pull_request"
            or env.get("GITHUB_RUN_ATTEMPT") != "1"
            or env.get("RUNNER_ENVIRONMENT") != "github-hosted"
            or env.get("IRONAFS_STAGE_A_CONTEXT") != context
            or Path(__file__).resolve() != repository / A1_DRIVER_PATH / "run.py"):
        raise FixtureError("expected the named hosted pull_request context")
    raw = small_regular_file(Path(env["GITHUB_EVENT_PATH"]), 1048576)
    event = json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object)
    pull = event["pull_request"]
    number = event["number"]
    base, proposed = pull["base"], pull["head"]
    name = env["GITHUB_REPOSITORY"]
    ref = f"refs/pull/{number}/merge"
    if (type(number) is not int or number != 308 or pull["number"] != number or env["GITHUB_REF"] != ref
            or event["action"] != "reopened"
            or env["GITHUB_WORKFLOW_REF"] != f"{name}/{A1_WORKFLOW_PATH}@{ref}"
            or event["repository"]["full_name"] != name
            or base["repo"]["full_name"] != name or proposed["repo"]["full_name"] != name
            or base["ref"] != "main" or proposed["ref"] != "measure/282-stage-a" or base["sha"] != A1_PR_BASE
            or proposed["sha"] != env["IRONAFS_STAGE_A_HEAD"]):
        raise FixtureError("unexpected hosted pull_request event")
    checkout = checkout_identity(repository, env["GITHUB_SHA"], base["sha"], proposed["sha"])
    architecture = os.uname().machine
    if architecture != {"X64": "x86_64", "ARM64": "aarch64"}.get(env["RUNNER_ARCH"]):
        raise FixtureError("hosted runner and handling architecture differ")
    job = {
        "repository": name, "pull_request": str(number), "base": base["sha"], "head": proposed["sha"],
        "checkout": checkout["checkout_sha"], "runner": env["IRONAFS_STAGE_A_RUNNER"],
        "architecture": architecture, "job": env["GITHUB_JOB"], "run_id": env["GITHUB_RUN_ID"],
        "attempt": env["GITHUB_RUN_ATTEMPT"], "step": A1_STEP, "payload_sha256": payload_digest(repository),
        "initiator": env["GITHUB_TRIGGERING_ACTOR"], "operator": "github-actions",
    }
    checked_a1_job(job, context)
    identity = {"name": "pull_request", "action": event["action"], "repository": name, "pull_request": number,
                "head_ref": proposed["ref"], "base_ref": base["ref"], "head_repository": proposed["repo"]["full_name"],
                "base_repository": base["repo"]["full_name"], "pr_head": proposed["sha"],
                "event_base": base["sha"], "workflow_ref": env["GITHUB_WORKFLOW_REF"]}
    return {"provenance": job, "event": identity, **checkout}, raw


def selected_directory(runner, context, variant, entry):
    return Path("selected") / runner / f"{context}.{variant}" / entry


def capture_event(repository):
    env = os.environ
    runner, context, entry, variant = (env["IRONAFS_STAGE_A_" + name] for name in ("RUNNER", "CONTEXT", "ENTRY", "GIT_VARIANT"))
    if entry not in ("nextest", "rustdoc") or variant not in GIT_VARIANTS:
        raise FixtureError("unexpected hosted H2 matrix axes")
    checkout, raw = hosted_checkout(repository, context)
    source = repository / A1_DRIVER_PATH / selected_directory(runner, context, variant, entry)
    manifests = [Manifest.read(source / f"{phase}.json") for phase in PHASES]
    if (len({item.run for item in manifests}) != len(PHASES)
            or len({item.challenge for item in manifests}) != len(PHASES)
            or any((item.venue, item.context, item.entry, item.git_variant, item.phase) != ("a1", context, entry, variant, phase)
                   for phase, item in zip(PHASES, manifests))):
        raise FixtureError("selected triplet does not match its hosted matrix child")
    # Only the original event file is uploaded. The log binds its bytes without
    # printing the PR body or any other incidental event fields.
    path = Path(env["RUNNER_TEMP"]) / "stage-a-event.json"
    write_new(path, raw)
    with Path(env["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        output.write(f"event_path={path}\n")
    emit_evidence(evidence("driver_checkout", **checkout, event_sha256=digest(raw),
                           matrix={"runner": runner, "context": context, "entry": entry, "git_variant": variant}))
    return 0


def hosted_job(manifest, repository, manifest_path):
    if (manifest.entry != os.environ.get("IRONAFS_STAGE_A_ENTRY")
            or manifest.git_variant != os.environ.get("IRONAFS_STAGE_A_GIT_VARIANT")):
        raise FixtureError("selected manifest does not match its hosted matrix child")
    checkout, raw = hosted_checkout(repository, manifest.context)
    job = checkout["provenance"]
    if raw != small_regular_file(Path(os.environ["RUNNER_TEMP"]) / "stage-a-event.json", 1048576):
        raise FixtureError("event changed after pre-fixture capture")
    emit_evidence(evidence("checkout", subrun_id=manifest.run, phase=manifest.phase, **checkout))
    for selection in selection_used(Layout(manifest), manifest_path, job["runner"]):
        emit_evidence(selection)
    return job


def selection_used(layout, path, runner):
    manifest = layout.manifest
    source = Path(__file__).resolve().parent
    context = manifest.context
    directory = selected_directory(runner, context, manifest.git_variant, manifest.entry)
    if path != source / directory / f"{manifest.phase}.json" or digest(small_regular_file(path, 8192)) != manifest.sha256:
        raise FixtureError("selected input does not match the reviewed manifest")
    baseline = context in (*A1_TARGET_CONTEXTS, "workspace")
    body = {
        "nextest": "stage_a_observes_nextest_context",
        "rustdoc": ("stage_a_observes_rustdoc_context" if context == "workspace"
                    else "stage_a_observes_target_rustdoc_context"),
    }.get(manifest.entry, manifest.entry)
    if mount_kind(context) is not None:
        body = selected_case(context)
    return [evidence(
        "selection_used",
        planned_phase_key={"identity": {"kind": "baseline" if baseline else "isolated",
                                        "key": [runner, context, manifest.entry, manifest.git_variant, asset]},
                           "phase": manifest.phase, "subrun_id": manifest.run},
        entry_point=manifest.entry, body_id=body,
        selected_inputs=[{"role": "manifest", "source": {
            "path": (A1_DRIVER_PATH / directory / path.name).as_posix(), "member": "", "locator": "",
            "sha256": manifest.sha256,
        }}],
        operations=[{"selector": selector, "operation": operation, "role": role,
                     "planned_path": layout.selector_path(selector, lookup)}
                    for operation, selector in paths.items()
                    for role, lookup in (("protected", "protected"), ("witness", "admitted"))],
    ) for asset, paths in ACCESS_PATHS.items()]


def publish_probe(data, phase):
    probe = {key: value for key, value in data.items() if key not in ("home_inspection", "handling_invocation")}
    emit_evidence(evidence("probe_emission", subrun_id=data["run"], phase=phase, observation=probe))


def publish_a1(data, status, job, start, stop, phase):
    provenance = {**job, "started_utc": start, "finished_utc": stop}
    result = {**data, "status": status, "provenance": provenance}
    checked_a1_result(result, phase)
    emit_evidence(evidence("runner_result", subrun_id=data["run"], phase=phase, result=result))


def measure(layout, manifest_path, base_repository, hosted=None):
    manifest = layout.manifest
    inspect_inherited_home = inherited_home_scope(manifest.venue, manifest.phase, manifest.context)
    result = {}
    prepared_drivers(layout, manifest_path)
    snapshot(layout, base_repository)
    install(layout)
    if manifest.entry.startswith("push-"):
        xtask = layout.work / "crates" / "xtask" / "src"
        command(["rustfmt", "--edition", "2024", str(xtask / "lib.rs"), str(xtask / "tests.rs")], layout.work)
    if manifest.entry.startswith("push-") or manifest.entry == "check-bans" or manifest.context == "fuzz-replay":
        scratch_git(layout, "add", "--all")
    if manifest.venue == "a1" and context_kind(manifest.context) in A1_ELEVATED_KINDS:
        from a1_timeout import prepare_gate
        prepare_gate(layout)
    # User= selects the current effective account. Stage the ordinary service's
    # admitted relative witness there without overriding the service's HOME.
    login_home = None
    stage_relative = True
    if manifest.venue == "a1" and manifest.phase == "deciding":
        kind = context_kind(manifest.context)
        if kind == "restricted-v6":
            login_home = Path(pwd.getpwuid(os.geteuid()).pw_dir)
        stage_relative = not inspect_inherited_home and kind not in NAMESPACE_V6ONLY | ROOT_WITNESS_KINDS
    start = utc_now()
    workload = hosted.handling() if hosted is not None else nullcontext()
    with select(layout, login_home=login_home, stage_relative=stage_relative), workload:
        if mount_kind(manifest.context) in PRIVILEGES:
            with isolated_test(layout) as (argv, invocation):
                if inspect_inherited_home:
                    from namespace_home import inspect_home

                    result.update(run=manifest.run, challenge=manifest.challenge, handling_invocation=invocation)
                    result["home_inspection"] = {"before": inspect_home(layout)}
                status = bounded_with_root_witness(argv, layout, None, 25)
                if inspect_inherited_home:
                    result["home_inspection"]["after"] = inspect_home(layout)
        else:
            status = scoped_handling(layout)
    stop = utc_now()
    if status < 0:
        status = 128 - status
    required = {"push-nextest", "push-rustdoc"} if manifest.entry.startswith("push-") else {manifest.entry}
    seen = {path.stem.removeprefix("observed-") for path in layout.root.glob("observed-*.json")}
    if seen != required:
        raise FixtureError("missing or extra handling observation")
    outputs = {entry: observation(layout, entry) for entry in sorted(required)}
    if inspect_inherited_home:
        result.update(outputs[manifest.entry])
        return result, status, start, stop
    return outputs[manifest.entry], status, start, stop


def execute(manifest_path, repository, base_repository):
    manifest = Manifest.read(manifest_path)
    layout = Layout(manifest)
    if manifest.venue == "a1":
        from a1_timeout import HostedRunRoot

        job = hosted_job(manifest, repository, manifest_path)
        elevated = context_kind(manifest.context) in A1_ELEVATED_KINDS
        with HostedRunRoot(layout, elevated) as hosted:
            data, status, start, stop = measure(layout, manifest_path, base_repository, hosted)
            publish_probe(data, manifest.phase)
        publish_a1(data, status, job, start, stop, manifest.phase)
    else:
        if not A6_EVIDENCE.is_block_device():
            raise FixtureError("expected qualified offline guest")
        layout.root.mkdir(mode=0o700)
        data, status, _, _ = measure(layout, manifest_path, base_repository)
        publish_a6(data, status)
    return 0 if status == 0 else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    entry = parser.add_mutually_exclusive_group(required=True)
    entry.add_argument("manifest", type=Path, nargs="?")
    entry.add_argument("--capture-event", action="store_true")
    parser.add_argument("--repository", type=Path, default=Path.cwd())
    parser.add_argument("--base-repository", type=Path, default=Path.cwd())
    args = parser.parse_args()
    if sys.platform != "linux":
        return 1
    try:
        repository = args.repository.resolve(strict=True)
        if args.capture_event:
            return capture_event(repository)
        return execute(args.manifest.resolve(strict=True), repository,
                       args.base_repository.resolve(strict=True))
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError):
        # A failed launch or schema check is a missing observation. No raw
        # command output, environment or exception paths enter a receipt.
        print("STAGE_A_MISSING=setup-or-observation", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
