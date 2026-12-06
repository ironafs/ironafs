# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bounded hosted receiver for the reviewed Stage A Miri subcase."""

import argparse
from contextlib import contextmanager
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import re
import selectors
import signal
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from types import SimpleNamespace

from fixtures import read_json, small_regular_file, stable_json, strict_object
from miri_artifacts import RunnerEvidence, envelope
from miri_catalog import SOURCE_PATH, source_delta, synthetic_argument
from miri_custody import now, utc
from miri_native import admitted_input, input_path, require_absent
from miri_prerequisite import checked_shape, prerequisite_launch, prerequisite_shape, shape_fields
from miri_records import (
    CAP as CAPTURE_CAP, EVENT_BASE as BASE, EVENT_CI_SHA256, FILE_DIAGNOSTIC, FIXTURE_SOURCE, FIXTURE_TREE, FIXTURE_TEST,
    HOSTED_SELECTORS, HOSTED_STEP, HOST_TARGET, MIRI_COMMAND, MIRI_FLAGS, PHASES, SELECTOR_OP, TARGET_ARCH,
    PREREQUISITES, VARIABLE_ROLES, parse_baseline, parse_trial, variable_command, variable_completion,
    variable_context, variable_launch,
)
from miri_route import ROUTE_FILE, checked_route

BRANCH = "measure/282-stage-a-miri"
WORKFLOW = ".github/workflows/stage-a-miri.yml"
HOSTED_HOME = Path("/home/runner")
MARKER = re.compile(r"stage-a-fixture:[0-9a-f]{64}")
CI_SHA256 = "c8604032d062ebed59593fb25896e33f73a1ec1a0aba3a5094418ea584f3d47c"
DRIVER = Path("crates/xtask/tests/fixtures/stage-a")
OPERATION_FRAMES = {"post": b"IRONAFS_STAGE_A_MIRI_POST|", "diagnostic": FILE_DIAGNOSTIC.encode("ascii") + b"\n"}


class RunnerError(ValueError):
    """The venue did not satisfy the reviewed launch contract."""


class RunnerTimeout(RunnerError):
    """The bounded receiver stopped an invocation at its deadline."""


def checked_launch_environment(environment):
    """Reject command-routing overrides while retaining ordinary home and loader settings."""
    if not isinstance(environment, dict) or not isinstance(environment.get("HOME"), str):
        raise RunnerError("missing hosted home")
    home = Path(environment["HOME"])
    cargo_home = Path(environment.get("CARGO_HOME", str(home / ".cargo")))
    rustup_home = Path(environment.get("RUSTUP_HOME", str(home / ".rustup")))
    paths = environment.get("PATH", "").split(":")
    if (home != HOSTED_HOME or cargo_home != home / ".cargo" or rustup_home != home / ".rustup"
            or environment.get("PATH") != f"{cargo_home / 'bin'}:/usr/bin:/bin"
            or not paths or any(not part or not Path(part).is_absolute() for part in paths)):
        raise RunnerError("unqualified launch path")
    forbidden = ("LD_PRELOAD", "LD_AUDIT", "LD_LIBRARY_PATH", "PYTHONPATH", "PYTHONHOME",
                 "TAR_OPTIONS", "CC", "CXX", "AR", "CFLAGS", "CXXFLAGS", "LDFLAGS",
                 "GCC_EXEC_PREFIX", "COMPILER_PATH", "LIBRARY_PATH")
    if (any(name in environment for name in forbidden)
            or any(name.startswith("GIT_") for name in environment)
            or any(name.startswith("RUST") and name != "RUSTUP_HOME" for name in environment)
            or any(name.startswith("CARGO_") and name != "CARGO_HOME" for name in environment)
            or any(name.startswith("MIRI") for name in environment)):
        raise RunnerError("ambient launch override")
    bin_dir = cargo_home / "bin"
    if shutil.which("tar", path=environment["PATH"]) != "/usr/bin/tar":
        raise RunnerError("archive launcher differs from pinned route")
    if shutil.which("cc", path=environment["PATH"]) != "/usr/bin/cc":
        raise RunnerError("native linker differs from pinned route")
    rustup = bin_dir / "rustup"
    if not rustup.is_file() or not os.access(rustup, os.X_OK):
        raise RunnerError("missing Rustup executable")
    rustup_digest = sha256(small_regular_file(rustup.resolve(), 64 * 1024 * 1024)).hexdigest()
    result = []
    for name in ("cargo", "rustc"):
        proxy = bin_dir / name
        if (not proxy.is_file() or shutil.which(name, path=environment["PATH"]) != str(proxy)
                or not os.path.samefile(proxy, rustup)
                and sha256(small_regular_file(proxy.resolve(), 64 * 1024 * 1024)).hexdigest() != rustup_digest):
            raise RunnerError("Rustup proxy differs from pinned route")
        result.append(str(proxy))
    return tuple(result)


def checked_toolchain_manifest(environment):
    rustup_home = Path(environment.get("RUSTUP_HOME", str(Path(environment["HOME"]) / ".rustup")))
    if not rustup_home.is_absolute():
        raise RunnerError("Rustup home is not absolute")
    manifest = (rustup_home / "toolchains/nightly-2026-11-01-x86_64-unknown-linux-gnu"
                / "lib/rustlib/multirust-channel-manifest.toml")
    raw = small_regular_file(manifest, 2 * 1024 * 1024)
    try:
        data = tomllib.loads(raw.decode("utf-8"))
        pinned = (data["manifest-version"] == "2" and data["date"] == "2026-11-01"
                  and data["pkg"]["rustc"]["version"] == "1.101.0-nightly (f9ceb4a4d 2026-10-31)"
                  and data["pkg"]["miri-preview"]["version"] == "0.1.0-nightly")
    except (UnicodeError, tomllib.TOMLDecodeError, KeyError, TypeError):
        pinned = False
    if not pinned:
        raise RunnerError("installed toolchain manifest differs from pinned nightly")
    return sha256(raw).hexdigest()


def checked_cargo_configuration(cargo_home, work):
    locations = [Path(cargo_home).resolve(), *(parent / ".cargo" for parent in Path(work).resolve().parents)]
    if any((directory / name).exists() or (directory / name).is_symlink()
           for directory in locations for name in ("config", "config.toml")):
        raise RunnerError("ambient Cargo configuration can redirect the measurement")


def git_environment(work):
    environment = os.environ.copy()
    environment.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null",
                       GIT_OPTIONAL_LOCKS="0", XDG_CONFIG_HOME=str(Path(work).resolve() / ".stage-a-empty-xdg"))
    return environment


@contextmanager
def git_scope(work):
    overrides = git_environment(work)
    names = ("GIT_CONFIG_NOSYSTEM", "GIT_CONFIG_GLOBAL", "GIT_OPTIONAL_LOCKS", "XDG_CONFIG_HOME")
    previous = {name: os.environ.get(name) for name in names}
    try:
        for name in names:
            os.environ[name] = overrides[name]
        yield
    finally:
        for name, value in previous.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value


def checked_selection(path):
    return validate_selection(small_regular_file(path, 4096))


def validate_selection(raw):
    if not 0 < len(raw) <= 4096:
        raise RunnerError("invalid selected manifest extent")
    data = json.loads(raw.decode("ascii"), object_pairs_hook=strict_object)
    if not isinstance(data, dict) or data.keys() != {
        "selector", "selector_id", "target", "phase", "run", "challenge", "argument",
        "source_sha256", "admitted_marker", "call_line", "call_col"
    } or stable_json(data) != raw:
        raise RunnerError("invalid selected manifest encoding")
    if (data["selector"] not in SELECTOR_OP or data["target"] not in TARGET_ARCH or data["phase"] not in PHASES
            or not isinstance(data["selector_id"], str) or not re.fullmatch(r"[0-9a-f]{20}", data["selector_id"])
            or not isinstance(data["run"], str) or not re.fullmatch(r"[0-9a-f]{20}", data["run"])
            or not isinstance(data["challenge"], str) or not re.fullmatch(r"[0-9a-f]{32}", data["challenge"])
            or not isinstance(data["admitted_marker"], str) or not MARKER.fullmatch(data["admitted_marker"])):
        raise RunnerError("unqualified selected identity")
    expected_argument = synthetic_argument(data["selector"], data["selector_id"])
    if data["argument"] != expected_argument:
        raise RunnerError("selector argument mismatch")
    module, declaration, site = source_delta(data["selector"], data["argument"])
    if (data["source_sha256"] != sha256(module + declaration).hexdigest()
            or (data["call_line"], data["call_col"]) != site):
        raise RunnerError("source delta or dedicated operation site mismatch")
    return data


def check_event(event, env, checkout, parents):
    try:
        number = event["number"]
        pull = event["pull_request"]
        base, head = pull["base"], pull["head"]
        repo = env["GITHUB_REPOSITORY"]
        ref = f"refs/pull/{number}/merge"
        valid = (type(number) is int and number == 311 and pull["number"] == number
                 and event["action"] in ("synchronize", "reopened") and env["GITHUB_RUN_ATTEMPT"] == "1"
                 and repo == "ironafs/ironafs" and event["repository"]["full_name"] == repo
                 and base["repo"]["full_name"] == head["repo"]["full_name"] == repo
                 and pull["draft"] is True and base["ref"] == "main" and base["sha"] == BASE
                 and head["ref"] == BRANCH and head["sha"] == env["IRONAFS_STAGE_A_MIRI_HEAD"]
                 and env["GITHUB_EVENT_NAME"] == "pull_request" and env["GITHUB_ACTIONS"] == "true"
                 and env["RUNNER_ENVIRONMENT"] == "github-hosted"
                 and env["GITHUB_REF"] == ref and env["GITHUB_SHA"] == checkout
                 and env["GITHUB_WORKFLOW_REF"] == f"{repo}/{WORKFLOW}@{ref}"
                 and list(parents) == [base["sha"], head["sha"]])
    except (KeyError, TypeError, ValueError):
        valid = False
    if not valid:
        raise RunnerError("hosted event or ordered merge parents differ from pinned route")
    return True


def bounded_capture(argv, cwd, env, deadline, cap, *, observe_launch=None, phase_capture=None):
    if not 0 < cap <= CAPTURE_CAP or not 0 < deadline <= 900:
        raise RunnerError("invalid command bound")
    if observe_launch is not None:
        argv, env = tuple(argv), dict(env)
        observe_launch(argv, cwd, env)
    if phase_capture is not None:
        phase_capture.update(started_utc=now(), frames=[])
    process = subprocess.Popen(argv, cwd=cwd, env=env, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, start_new_session=True)
    assert process.stdout is not None
    out = bytearray()
    line_start = 0
    after_pre = False
    end = time.monotonic() + deadline
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    try:
        while True:
            remaining = end - time.monotonic()
            if remaining <= 0:
                raise RunnerTimeout("command deadline exceeded")
            ready = selector.select(remaining)
            if not ready:
                raise RunnerTimeout("command deadline exceeded")
            chunk = os.read(process.stdout.fileno(), min(16384, cap + 1 - len(out)))
            if not chunk:
                break
            out.extend(chunk)
            if len(out) > cap:
                raise RunnerError("command output exceeded bound")
            if phase_capture is not None:
                while (line_end := out.find(b"\n", line_start)) != -1:
                    for kind, prefix in OPERATION_FRAMES.items():
                        if out.startswith(prefix, line_start):
                            phase_capture["frames"].append({"observed_utc": now(), "byte_offset": line_start,
                                                            "frame": kind})
                    if phase_capture.get("prerequisite"):
                        if after_pre:
                            phase_capture.setdefault("diagnostic_lines", []).append({"observed_utc": now(),
                                                                                     "byte_offset": line_start})
                        after_pre |= b"IRONAFS_STAGE_A_MIRI_PRE|" in out[line_start:line_end]
                    line_start = line_end + 1
        remaining = end - time.monotonic()
        if remaining <= 0:
            raise RunnerTimeout("command deadline exceeded")
        status = process.wait(timeout=remaining)
        if phase_capture is not None:
            phase_capture.update(completed_utc=now(), exit_code=status)
        return status, bytes(out)
    except (RunnerError, subprocess.TimeoutExpired) as error:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
        if phase_capture is not None:
            phase_capture.update(completed_utc=now(), exit_code=process.returncode)
        if isinstance(error, (RunnerTimeout, subprocess.TimeoutExpired)):
            raise RunnerTimeout("bounded command exceeded its deadline") from None
        raise
    finally:
        selector.close()
        process.stdout.close()


def operation_clock(output, capture, trial_status):
    expected = {"complete": "post", "abort-qualified": "diagnostic"}.get(trial_status)
    if expected is None:
        return None
    frames = capture["frames"]
    prefix = OPERATION_FRAMES[expected]
    if (len(frames) != 1 or frames[0]["frame"] != expected or output.count(prefix) != 1
            or not output.startswith(prefix, frames[0]["byte_offset"])
            or not utc(capture["started_utc"]) <= utc(frames[0]["observed_utc"]) <= utc(capture["completed_utc"])):
        raise RunnerError("operation lacks a unique in-phase receiver timestamp")
    return frames[0]


def bounded_capture_split(argv, cwd, env, deadline, cap, *, observe_launch=None):
    """Capture libtest stdout apart from direct fixture stderr markers."""
    if not 0 < cap <= CAPTURE_CAP or not 0 < deadline <= 900:
        raise RunnerError("invalid command bound")
    if observe_launch is not None:
        argv, env = tuple(argv), dict(env)
        observe_launch(argv, cwd, env)
    process = subprocess.Popen(argv, cwd=cwd, env=env, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, start_new_session=True)
    assert process.stdout is not None and process.stderr is not None
    streams = {process.stdout: bytearray(), process.stderr: bytearray()}
    offsets = {"pre_stdout_offset": None, "post_stdout_offset": None}
    partial = bytearray()
    ambiguous = False
    end = time.monotonic() + deadline
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)
    selector.register(process.stderr, selectors.EVENT_READ)
    try:
        while selector.get_map():
            remaining = end - time.monotonic()
            if remaining <= 0:
                raise RunnerError("command deadline exceeded")
            ready = selector.select(remaining)
            if not ready:
                raise RunnerError("command deadline exceeded")
            both_ready = len(ready) > 1
            for key, _ in ready:
                stream = key.fileobj
                size = len(streams[process.stdout]) + len(streams[process.stderr])
                chunk = os.read(stream.fileno(), min(16384, cap + 1 - size))
                if not chunk:
                    selector.unregister(stream)
                    continue
                streams[stream].extend(chunk)
                if size + len(chunk) > cap:
                    raise RunnerError("command output exceeded bound")
                if stream is process.stderr:
                    partial.extend(chunk)
                    while b"\n" in partial:
                        line, _, rest = partial.partition(b"\n")
                        partial = bytearray(rest)
                        for label, prefix in (("pre_stdout_offset", b"IRONAFS_STAGE_A_MIRI_PRE|"),
                                              ("post_stdout_offset", b"IRONAFS_STAGE_A_MIRI_POST|")):
                            if line.startswith(prefix) and offsets[label] is None:
                                offsets[label] = len(streams[process.stdout])
                                ambiguous = ambiguous or both_ready
        remaining = end - time.monotonic()
        if remaining <= 0:
            raise RunnerError("command deadline exceeded")
        status = process.wait(timeout=remaining)
        return status, {"stdout": bytes(streams[process.stdout]), "stderr": bytes(streams[process.stderr]),
                        **offsets, "ambiguous_order": ambiguous}
    except (RunnerError, subprocess.TimeoutExpired):
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        raise RunnerError("bounded command did not finish") from None
    finally:
        selector.close()
        process.stdout.close()
        process.stderr.close()


def parse_native(output, argument, operation, status, *, home_present=False):
    if (status != 0 or not isinstance(output, dict)
            or output.keys() != {"stdout", "stderr", "pre_stdout_offset", "post_stdout_offset", "ambiguous_order"}
            or not isinstance(output["stdout"], bytes) or not isinstance(output["stderr"], bytes)
            or not 0 < len(output["stdout"]) + len(output["stderr"]) <= 1024 * 1024
            or type(output["ambiguous_order"]) is not bool):
        raise RunnerError("native control did not complete")
    stdout, stderr = output["stdout"], output["stderr"]
    # The one native test is serialized by --exact and --test-threads=1.
    # Its pinned body writes PRE and POST before returning to libtest, so
    # cross-pipe receiver scheduling cannot change the native control result.
    lines = stdout.decode("utf-8", "replace").splitlines()
    stderr_lines = stderr.decode("utf-8", "replace").splitlines()
    marker_lines = [line for line in stderr_lines if line.startswith("IRONAFS_STAGE_A_MIRI_")]
    pre = f"IRONAFS_STAGE_A_MIRI_PRE|{operation}|x86_64|linux|{argument.hex()}"
    if home_present:
        pre += "|home-present"
    if (len(marker_lines) != 2 or marker_lines[0] != pre
            or not marker_lines[1].startswith("IRONAFS_STAGE_A_MIRI_POST|")
            or [line for line in lines if line.startswith("test ") and " ... " in line] != [f"test {FIXTURE_TEST} ... ok"]
            or len([line for line in lines if line.startswith("test result:")]) != 1
            or any(line.startswith(("error:", "warning:")) for line in stderr_lines)
            or not any(re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; [1-9][0-9]* filtered out(?:;.*)?", line)
                       for line in lines)):
        raise RunnerError("native control lacks the bound test and markers")
    value = marker_lines[1].removeprefix("IRONAFS_STAGE_A_MIRI_POST|")
    if value == "absent":
        return "absent"
    if not re.fullmatch(r"candidate:[0-9a-f]{160}", value):
        raise RunnerError("native control did not return a bounded marker")
    candidate = bytes.fromhex(value.removeprefix("candidate:"))
    if not MARKER.fullmatch(candidate.decode("ascii", "replace")):
        raise RunnerError("native control returned unrecognized bytes")
    return candidate


def required_ci_names(work):
    raw = small_regular_file(work / ".github/workflows/ci.yml", 65536)
    if sha256(raw).hexdigest() != CI_SHA256:
        raise RunnerError("ordinary Miri CI definition differs from the pinned source")
    text = raw.decode("ascii").split("\n  miri:\n", 1)[1]
    block = text.split("            for test in \\\n", 1)
    if len(block) != 2:
        raise RunnerError("pinned Miri CI test list missing")
    lines = block[1].split("; do", 1)[0].splitlines()
    names = []
    for line in lines:
        candidate = line.strip().removesuffix("\\").strip()
        if not re.fullmatch(r"[A-Za-z0-9_:]+", candidate):
            raise RunnerError("invalid pinned Miri CI test name")
        names.append(candidate)
    if len(names) != 24 or len(set(names)) != 24:
        raise RunnerError("pinned Miri CI test inventory changed")
    return set(names)


def git_read(args, cwd, cap=65536):
    status, output = bounded_capture(["/usr/bin/git", "-c", f"safe.directory={cwd}",
                                      "-c", "core.fsmonitor=false", "-c", "core.excludesFile=/dev/null", *args],
                                     cwd, git_environment(cwd), 60, cap)
    if status != 0:
        raise RunnerError("pinned Git read failed")
    return output


def verify_snapshot(work, expected_tree):
    if git_read(["write-tree"], work).decode("ascii").strip() != expected_tree:
        raise RunnerError("source index changed after snapshot")
    git_read(["diff", "--quiet"], work)
    if git_read(["ls-files", "--others", "--exclude-standard", "-z"], work):
        raise RunnerError("source checkout acquired an untracked file")


def payload_digest(repository, selection_path):
    path = Path(selection_path).resolve()
    if not path.is_relative_to(repository / DRIVER / "selected/miri"):
        raise RunnerError("selected manifest is outside the reviewed payload")
    names = ("miri_catalog.py", "miri_compare.py", "miri_custody.py", "miri_fixture.rs.txt", "miri_records.py",
             "miri_run.py", "miri-measurement.yml", "fixtures.py", "run.py", "records.py",
             "controls.py", "fuse_context.py", "instrument.py", "network.py", "probe.py",
             "a1_timeout.py", "namespace_home.py", "miri_artifacts.py", "miri_prerequisite.py", "miri_native.py",
             "miri_route.py", "miri-route.json")
    entries = {name: sha256(small_regular_file(repository / DRIVER / name, 65536)).hexdigest()
               for name in names}
    entries[WORKFLOW] = sha256(small_regular_file(repository / WORKFLOW, 32768)).hexdigest()
    entries[str(path.relative_to(repository))] = sha256(small_regular_file(path, 4096)).hexdigest()
    selected = checked_selection(path)
    if selected["selector"] in PREREQUISITES:
        _, shape_digest = frozen_prerequisite_shape(repository, selected)
    else:
        _, shape_digest = qualification_shape(repository, selected)
    shape_relative = DRIVER / "miri-shapes" / selected["selector"] / (selected["target"] + ".json")
    entries[str(shape_relative)] = shape_digest if shape_digest is not None else "absent"
    return sha256(stable_json(entries)).hexdigest()


def qualification_shape(repository, selected):
    path = repository / DRIVER / "miri-shapes" / selected["selector"] / (selected["target"] + ".json")
    if not path.exists() and not path.is_symlink():
        if selected["selector"] in HOSTED_SELECTORS and SELECTOR_OP[selected["selector"]] == "file":
            raise RunnerError("hosted file selector lacks a frozen qualification shape")
        return None, None
    raw = small_regular_file(path, 1024)
    shape = read_json(path, 1024)
    if (SELECTOR_OP[selected["selector"]] != "file" or not isinstance(shape, dict)
            or shape.keys() != {"error", "open_frame", "observe_frame", "fixture_frame", "site", "terminal"}
            or any(not isinstance(value, str) for value in shape.values())
            or stable_json(shape) != raw):
        raise RunnerError("unreviewed qualification shape")
    return shape, sha256(raw).hexdigest()


def frozen_prerequisite_shape(repository, selected):
    path = repository / DRIVER / "miri-shapes" / selected["selector"] / (selected["target"] + ".json")
    if not path.exists() and not path.is_symlink():
        return None, None
    raw = small_regular_file(path, 16384)
    record = json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object)
    if (record.keys() != {"schema_version", "kind", "error", "frames", "site", "terminal"}
            or type(record["schema_version"]) is not int or record["schema_version"] != 1
            or record["kind"] != "miri_prerequisite_shape"):
        raise RunnerError("invalid frozen prerequisite shape envelope")
    scope = {"source_path": SOURCE_PATH, **{field: selected[field] for field in ("call_line", "call_col")}}
    return checked_shape(shape_fields(record), selected["selector"], scope), sha256(raw).hexdigest()


def checkout_evidence(repository, event_sha):
    checkout = git_read(["rev-parse", "--verify", "HEAD"], repository).decode("ascii").strip()
    tree = git_read(["rev-parse", "--verify", "HEAD^{tree}"], repository).decode("ascii").strip()
    raw = git_read(["cat-file", "commit", checkout], repository)
    headers = raw.split(b"\n\n", 1)[0].split(b"\n")
    trees = [line[5:].decode("ascii") for line in headers if line.startswith(b"tree ")]
    parents = [line[7:].decode("ascii") for line in headers if line.startswith(b"parent ")]
    object_id = sha1(f"commit {len(raw)}\0".encode("ascii") + raw).hexdigest()
    if (event_sha != checkout or object_id != checkout or trees != [tree] or len(parents) != 2
            or any(not re.fullmatch(r"[0-9a-f]{40}", value) for value in [tree, *parents])):
        raise RunnerError("checkout SHA, tree or parents differ from the commit object")
    return {"checkout_sha": checkout, "event_checkout_sha": event_sha, "checkout_tree": tree,
            "checkout_parents": parents}


def hosted_receipt(repository, selected, selection_path, event_base_checkout):
    env = os.environ
    if (Path(__file__).resolve() != repository / DRIVER / "miri_run.py" or selected["selector"] not in HOSTED_SELECTORS
            or env.get("RUNNER_ARCH") != "X64" or env.get("RUNNER_OS") != "Linux"
            or env.get("IRONAFS_STAGE_A_MIRI_TARGET") != selected["target"]
            or env.get("IRONAFS_STAGE_A_MIRI_SELECTOR") != selected["selector"]
            or env.get("IRONAFS_STAGE_A_MIRI_PHASE") != selected["phase"]):
        raise RunnerError("hosted measurement matrix differs from selection")
    active = small_regular_file(repository / WORKFLOW, 32768)
    template = small_regular_file(repository / DRIVER / "miri-measurement.yml", 32768)
    if active != template:
        raise RunnerError("active Miri workflow differs from reviewed template")
    event = read_json(Path(env["GITHUB_EVENT_PATH"]), 1048576)
    evidence = checkout_evidence(repository, env["GITHUB_SHA"])
    check_event(event, env, evidence["checkout_sha"], evidence["checkout_parents"])
    if git_read(["rev-parse", "--verify", "HEAD"], event_base_checkout).decode("ascii").strip() != BASE:
        raise RunnerError("pinned event base checkout differs")
    event_ci = git_read(["cat-file", "blob", "HEAD:.github/workflows/ci.yml"], event_base_checkout)
    if sha256(event_ci).hexdigest() != EVENT_CI_SHA256:
        raise RunnerError("event CI differs from the reviewed equivalent bytes")
    if env.get("RUNNER_ENVIRONMENT") != "github-hosted" or env.get("GITHUB_JOB") != "miri-measurement":
        raise RunnerError("unexpected hosted job")
    image = env.get("ImageVersion", "")
    if not re.fullmatch(r"[0-9][0-9.-]{0,63}", image):
        raise RunnerError("missing runner image build")
    return {"repository": env["GITHUB_REPOSITORY"], "pull_request": str(event["number"]),
            "base": BASE, "head": event["pull_request"]["head"]["sha"], "checkout": evidence["checkout_sha"],
            "checkout_tree": evidence["checkout_tree"], "checkout_evidence": evidence,
            "event_base_ci_sha256": sha256(event_ci).hexdigest(), "event_action": event["action"],
            "run_id": env["GITHUB_RUN_ID"], "attempt": env["GITHUB_RUN_ATTEMPT"],
            "job": env["GITHUB_JOB"], "image_version": image, "runner": "ubuntu-24.04",
            "architecture": "x86_64", "step": HOSTED_STEP,
            "initiator": env["GITHUB_TRIGGERING_ACTOR"],
            "payload_sha256": payload_digest(repository, selection_path)}


def selected_environment(selected, present, marker=None):
    environment = os.environ.copy()
    environment["MIRIFLAGS"] = MIRI_FLAGS
    argument = selected["argument"]
    if SELECTOR_OP[selected["selector"]] == "variable":
        if argument in environment:
            raise RunnerError("synthetic variable was present before admission")
        if present:
            environment[argument] = marker
        if (argument in environment) != present:
            raise RunnerError("variable selection was not admitted")
        if present and environment[argument] != marker:
            raise RunnerError("wrong admitted variable")
    return environment


def checked_variable_launch(argv, cwd, environment, work, selected, role, context):
    """Verify the exact mapping and command about to enter the subprocess receiver."""
    if role not in VARIABLE_ROLES or SELECTOR_OP[selected["selector"]] != "variable":
        raise RunnerError("unqualified variable launch role")
    argument = selected["argument"]
    present = role == "native-reachable" or (role == "interpreted" and selected["phase"] == "reachable")
    expected = os.environ.copy()
    cargo, _ = checked_launch_environment(expected)
    if (argument in expected or any(name.startswith("IRONAFS_STAGE_A_MIRI_") and name not in {
            "IRONAFS_STAGE_A_MIRI_HEAD", "IRONAFS_STAGE_A_MIRI_TARGET", "IRONAFS_STAGE_A_MIRI_SELECTOR",
            "IRONAFS_STAGE_A_MIRI_PHASE", "IRONAFS_STAGE_A_MIRI_JOB_ID"} for name in expected)):
        raise RunnerError("unselected synthetic variable in host mapping")
    expected["MIRIFLAGS"] = MIRI_FLAGS
    if present:
        expected[argument] = selected["admitted_marker"]
    command = variable_command(role, selected["target"], cargo)
    if (list(argv) != command or Path(cwd).resolve(strict=True) != work.resolve(strict=True)
            or environment != expected):
        raise RunnerError("variable handoff differs from reviewed command, directory or environment")
    checked_cargo_configuration(Path(expected.get("CARGO_HOME", str(HOSTED_HOME / ".cargo"))), work)
    if checked_toolchain_manifest(environment) != context["toolchain_manifest_sha256"]:
        raise RunnerError("variable handoff differs from installed toolchain")
    marker_sha = sha256(environment[argument].encode("ascii")).hexdigest() if argument in environment else None
    target = selected["target"] if role == "interpreted" else HOST_TARGET
    return variable_launch(context, role, argv, target, marker_sha)


def capture_variable(argv, work, environment, tree, selected, role, context, *, phase_capture=None):
    handoffs = []

    def observe_launch(command, cwd, mapping):
        handoffs.append(checked_variable_launch(command, cwd, mapping, work, selected, role, context))

    if role == "interpreted":
        status, output = checked_trial_command(argv, work, environment, tree, observe_launch=observe_launch,
                                               phase_capture=phase_capture)
    else:
        verify_snapshot(work, tree)
        status, output = command_output_split(argv, work, environment, 180, observe_launch=observe_launch)
        verify_snapshot(work, tree)
    if len(handoffs) != 1:
        raise RunnerError("variable command lacks a complete launch handoff")
    return status, output, handoffs[0]


def observed_variable_completion(launch, output, observation, status):
    # Called only after the corresponding parser validated the exact test and both markers.
    pre, = [line for line in output["stderr"].splitlines()
            if line.startswith(b"IRONAFS_STAGE_A_MIRI_PRE|")]
    _, operation, architecture, system, argument_hex = pre.decode("ascii").split("|")
    return variable_completion(launch, observation, exit_status=status, pre_operation={
        "argument_sha256": sha256(bytes.fromhex(argument_hex)).hexdigest(),
        "architecture": architecture, "operation": operation, "os": system,
    })


def file_selection(selected, present, marker=None):
    if SELECTOR_OP[selected["selector"]] != "file":
        return
    path = Path(selected["argument"])
    if path.exists() or path.is_symlink() or path.parent.exists() or path.parent.is_symlink():
        raise RunnerError("synthetic file path is already occupied")
    if present:
        path.parent.mkdir(mode=0o700)
        try:
            with path.open("xb") as output:
                output.write(marker.encode("ascii"))
            if small_regular_file(path, 80) != marker.encode("ascii"):
                raise RunnerError("admitted file differs from selected marker")
        except Exception:
            remove_file_selection(selected)
            raise


def remove_file_selection(selected):
    if SELECTOR_OP[selected["selector"]] != "file":
        return
    path = Path(selected["argument"])
    if path.parent.is_symlink():
        raise RunnerError("synthetic file parent changed during cleanup")
    if path.exists():
        path.unlink()
    if path.parent.exists():
        path.parent.rmdir()


def command_output(argv, work, environment, deadline, *, observe_launch=None, phase_capture=None):
    status, output = bounded_capture(argv, work, environment, deadline, CAPTURE_CAP,
                                    observe_launch=observe_launch, phase_capture=phase_capture)
    if status < 0:
        raise RunnerError("command ended by a signal")
    return status, output


def checked_trial_command(argv, work, environment, tree, *, observe_launch=None, phase_capture=None):
    """Require the same source snapshot before and after an interpreted command."""
    verify_snapshot(work, tree)
    status, output = command_output(argv, work, environment, 240, observe_launch=observe_launch,
                                    phase_capture=phase_capture)
    verify_snapshot(work, tree)
    return status, output


def command_output_split(argv, work, environment, deadline, *, observe_launch=None):
    status, output = bounded_capture_split(argv, work, environment, deadline, CAPTURE_CAP,
                                          observe_launch=observe_launch)
    if status < 0:
        raise RunnerError("command ended by a signal")
    return status, output


def ordered_trial_output(combined, selected, exit_status):
    """Recover the pinned libtest and fixture streams from one ordered pipe."""
    if not isinstance(combined, bytes) or not 0 < len(combined) <= 1024 * 1024:
        raise RunnerError("invalid ordered trial extent")
    operation = SELECTOR_OP[selected["selector"]]
    prefix = f"test {FIXTURE_TEST} ... ".encode("ascii")
    pre = (f"IRONAFS_STAGE_A_MIRI_PRE|{operation}|{TARGET_ARCH[selected['target']]}|linux|"
           f"{selected['argument'].encode('ascii').hex()}").encode("ascii")
    if selected["selector"] in PREREQUISITES:
        pre += b"|home-absent"
    boundary = prefix + pre + b"\n"
    if combined.count(boundary) != 1:
        raise RunnerError("ordered trial lacks a unique pending fixture marker")
    before, after = combined.split(boundary, 1)
    if (b"IRONAFS_STAGE_A_MIRI_" in before
            or any(line.startswith((b"error:", b"warning:")) for line in before.splitlines())):
        raise RunnerError("trial reported a diagnostic before the selector")
    offset = len(before) + len(prefix)
    if exit_status == 0:
        if not after.startswith(b"IRONAFS_STAGE_A_MIRI_POST|") or b"\n" not in after:
            raise RunnerError("ordered trial lacks a returning marker")
        post, stdout_after = after.split(b"\n", 1)
        if (b"IRONAFS_STAGE_A_MIRI_" in stdout_after
                or any(line.startswith((b"error:", b"warning:")) for line in stdout_after.splitlines())):
            raise RunnerError("returning trial contains an extra marker or diagnostic")
        return {"stdout": before + prefix + stdout_after, "stderr": pre + b"\n" + post + b"\n",
                "pre_stdout_offset": offset, "post_stdout_offset": offset, "ambiguous_order": False}
    if any(line.startswith((b"test ", b"test result:")) for line in after.splitlines()):
        raise RunnerError("aborted trial contains a later test result")
    return {"stdout": before + prefix, "stderr": pre + b"\n" + after,
            "pre_stdout_offset": offset, "post_stdout_offset": None, "ambiguous_order": False}


def run_native(selected, work, present, cargo, tree, *, context=None):
    marker = selected["admitted_marker"] if present else None
    file_selection(selected, present, marker)
    try:
        environment = selected_environment(selected, present, marker)
        # Native companions deliberately use the x86-64 host even when the
        # interpreted target is AArch64; they run the same source snapshot.
        role = "native-reachable" if present else "native-omitted"
        argv = variable_command(role, selected["target"], cargo)
        if context is None:
            verify_snapshot(work, tree)
            status, output = command_output_split(argv, work, environment, 180)
            verify_snapshot(work, tree)
        else:
            status, output, launch = capture_variable(argv, work, environment, tree, selected, role, context)
        result = parse_native(output, selected["argument"].encode("ascii"), SELECTOR_OP[selected["selector"]], status)
        if present and result != marker.encode("ascii") or not present and result != "absent":
            raise RunnerError("native sensitivity control failed")
        result_digest = sha256(result).hexdigest() if present else "absent"
        if context is None:
            return result_digest, {"body_id": FIXTURE_TEST, "exit_code": status,
                                   "candidate_sha256": result_digest if present else None}
        observation = "candidate:" + result_digest if present else result_digest
        completion = observed_variable_completion(launch, output, observation, status)
        return result_digest, {"launch": launch, "completion": completion}
    finally:
        if present:
            remove_file_selection(selected)


def source_snapshot(work, selected, base_tree):
    module, declaration, site = source_delta(selected["selector"], selected["argument"])
    if (sha256(module + declaration).hexdigest() != selected["source_sha256"]
            or site != (selected["call_line"], selected["call_col"])):
        raise RunnerError("source delta changed after selection")
    module_path = work / SOURCE_PATH
    if module_path.exists():
        raise RunnerError("test-only module path is occupied")
    module_path.write_bytes(module)
    lib = work / "crates/ironafs-os/src/lib.rs"
    original = small_regular_file(lib, 65536)
    if b"zzz_stage_a_miri" in original or not original.endswith(b"\n"):
        raise RunnerError("source declaration point differs from pinned base")
    lib.write_bytes(original + declaration)
    status, output = bounded_capture(["/usr/bin/git", "-c", "core.fsmonitor=false",
                                      "-c", "core.excludesFile=/dev/null", "add", "--",
                                      SOURCE_PATH, "crates/ironafs-os/src/lib.rs"],
                                     work, git_environment(work), 60, 65536)
    if status != 0 or output:
        raise RunnerError("cannot stage test-only source delta")
    tree = git_read(["write-tree"], work).decode("ascii").strip()
    if not re.fullmatch(r"[0-9a-f]{40}", tree) or tree == base_tree:
        raise RunnerError("source snapshot has no unique test-only delta")
    return sha256(stable_json({"base": FIXTURE_SOURCE, "base_tree": base_tree, "tree": tree,
                               "delta_sha256": selected["source_sha256"]})).hexdigest(), tree


def check_prerequisite_mode(mode, shape, shape_digest):
    if mode == "qualification-only" and shape is None and shape_digest is None:
        return
    if (mode == "earlier-stop-measurement" and shape is not None and isinstance(shape_digest, str)
            and re.fullmatch(r"[0-9a-f]{64}", shape_digest)):
        return
    raise RunnerError("prerequisite shape and digest differ from the reviewed evidence mode")


def run_prerequisite(selected, scope, receipt, baseline, work, tree, cargo, capture, mode, shape, shape_digest, evidence):
    check_prerequisite_mode(mode, shape, shape_digest)
    selector, target = selected["selector"], selected["target"]
    argument = scope["argument"]
    context = variable_context({**scope, "argument_sha256": sha256(argument).hexdigest()}, receipt["hosted"], receipt)
    controls = {}
    launch = None
    for role in ("native-reachable", "native-omitted", "interpreted"):
        interpreted = role == "interpreted"
        present = role == "native-reachable" or (interpreted and selected["phase"] == "reachable")
        marker = selected["admitted_marker"].encode("ascii") if present else None
        environment = selected_environment(selected, False)
        command = variable_command(role, target, cargo)
        handoffs = []

        def observe_launch(argv, cwd, mapping):
            if (list(argv) != command or cwd != work or mapping != environment
                    or mapping.get("HOME") != str(HOSTED_HOME) or mapping.get("MIRIFLAGS") != MIRI_FLAGS
                    or checked_toolchain_manifest(mapping) != context["toolchain_manifest_sha256"]):
                raise RunnerError("prerequisite handoff differs from the reviewed route")
            path = input_path(selected, HOSTED_HOME)
            if not present:
                require_absent(path)
            elif selector == "home-relative" and small_regular_file(path, 80) != marker:
                raise RunnerError("home witness changed before launch")
            elif selector == "service-socket" and not path.is_socket():
                raise RunnerError("synthetic socket listener is unavailable at launch")
            handoffs.append(prerequisite_launch(context, role, argv, target if interpreted else HOST_TARGET,
                                                 sha256(marker).hexdigest() if marker else None))

        with admitted_input(selected, present, marker, HOSTED_HOME, require_reply=role == "native-reachable"):
            if interpreted:
                capture["prerequisite"] = True
                status, combined = checked_trial_command(command, work, environment, tree,
                                                         observe_launch=observe_launch, phase_capture=capture)
            else:
                verify_snapshot(work, tree)
                status, streams = command_output_split(command, work, environment, 180, observe_launch=observe_launch)
                verify_snapshot(work, tree)
                result = parse_native(streams, argument, SELECTOR_OP[selector], status, home_present=True)
        if len(handoffs) != 1:
            raise RunnerError("missing prerequisite launch handoff")
        launch = handoffs[0]
        if not interpreted:
            if (present and result != marker) or (not present and result != "absent"):
                raise RunnerError("native prerequisite sensitivity control failed")
            observed = "candidate:" + sha256(result).hexdigest() if present else result
            binding = {"argument_sha256": sha256(argument).hexdigest(), "operation": SELECTOR_OP[selector],
                       "architecture": TARGET_ARCH[HOST_TARGET], "os": "linux", "home_present": True}
            controls[role] = {"launch": launch, "completion": variable_completion(
                launch, observed, exit_status=status, pre_operation=binding)}

    output = ordered_trial_output(combined, selected, status)
    trial = parse_trial(output, scope, baseline, status, None,
                        prerequisite_parser=lambda lines: prerequisite_shape(lines, selector, scope, work))
    trial["qualification_shape_sha256"] = shape_digest
    result = trial["observation"]
    stopped = trial["status"] == "prerequisite-stop"
    diagnostic = None
    if stopped:
        observed_shape = trial.pop("shape_candidate")
        error = observed_shape["error"].encode("ascii") + b"\n"
        stamps = [row for row in capture["diagnostic_lines"] if combined.startswith(error, row["byte_offset"])]
        if len(stamps) != 1 or not utc(capture["started_utc"]) <= utc(stamps[0]["observed_utc"]) <= utc(capture["completed_utc"]):
            raise RunnerError("prerequisite abort lacks a unique capture timestamp")
        clock = stamps[0] | {"frame": "diagnostic"}
        terminal = observed_shape["terminal"].encode("ascii") + b"\n"
        terminal_offset = combined.find(terminal, clock["byte_offset"])
        if terminal_offset < 0:
            raise RunnerError("prerequisite terminal lacks a complete capture")
        diagnostic_end = terminal_offset + len(terminal)
        diagnostic_raw = combined[clock["byte_offset"]:diagnostic_end]
        if len(diagnostic_raw) > 32768 or not diagnostic_raw.endswith(b"\n"):
            raise RunnerError("prerequisite diagnostic exceeds its original capture extent")
        pre_line = output["stderr"].split(b"\n", 1)[0]
        phase_key = evidence.phase_key(selected)
        capture_ref = evidence.write("prerequisite-capture", envelope(
            "miri_prerequisite_capture", phase_key=phase_key, transcript_sha256=sha256(combined).hexdigest(),
            pre_operation={"argument_sha256": context["argument_sha256"], "home_present": False,
                           "fixture": FIXTURE_TEST, "operation": SELECTOR_OP[selector],
                           "line": pre_line.decode("ascii"), "byte_offset": output["pre_stdout_offset"]},
            baseline={"sha256": baseline["sha256"], "names": baseline["names"],
                      "instrumented_prefix_sha256": sha256(output["stdout"]).hexdigest()},
            source={"snapshot_sha256": context["snapshot_sha256"], "site": observed_shape["site"]},
            process={"exit_code": status, "started_utc": capture["started_utc"],
                     "completed_utc": capture["completed_utc"]}, diagnostic=observed_shape,
            capture_stamp=clock, diagnostic_line_stamps=[stamp for stamp in capture["diagnostic_lines"]
                                                         if stamp["byte_offset"] < diagnostic_end],
            diagnostic_transcript=diagnostic_raw.decode("utf-8"), snapshot_root=work.as_posix()))
        diagnostic = evidence.write("prerequisite-diagnostic", envelope(
            "miri_prerequisite_diagnostic", phase_key=phase_key, prerequisite=PREREQUISITES[selector],
            **observed_shape, exit_code=status, observed_utc=clock["observed_utc"],
            sources=[{"field": field, "source": capture_ref | {"locator": locator}}
                     for field, locator in (("/observed_utc", "/capture_stamp"), ("/phase_key", "/phase_key"),
                                             ("/prerequisite", "/pre_operation"), ("/error", "/diagnostic/error"),
                                             ("/frames", "/diagnostic/frames"), ("/site", "/source/site"),
                                             ("/terminal", "/diagnostic/terminal"), ("/exit_code", "/process"),
                                             ("/phase_key", "/baseline"))]))
    else:
        clock = operation_clock(combined, capture, trial["status"])
    qualified = stopped and (mode == "qualification-only" or observed_shape == shape)
    return receipt | {"trial": trial, "miri_evidence_mode": mode, "native_controls": controls, "launch": launch,
                      "diagnostic": diagnostic, "started_utc": capture["started_utc"],
                      "completed_utc": capture["completed_utc"], "exit_code": status, "deadline": None,
                      "status": "success" if qualified or not stopped else "failure",
                      "observed_utc": clock["observed_utc"], "observed_utc_source": clock,
                      "operation": {"selector": selector, "operation": SELECTOR_OP[selector], "role": "protected",
                                    "attempted_path": None if stopped else selected["argument"], "result": result,
                                    "candidate_returned": False if stopped or result == "absent" else
                                    True if result == "unrecognized" or result.startswith("candidate:") else None,
                                    "returned_digest": trial["candidate_sha256"]}}


def run_one(selection_path, event_base_checkout, fixture_checkout, emit, capture, evidence):
    repository = Path.cwd().resolve()
    if (os.environ.get("PYTHONEXECUTABLE") is not None or os.environ.get("__PYVENV_LAUNCHER__") is not None
            or not Path(sys.executable).samefile("/usr/bin/python3")):
        raise RunnerError("Python launcher differs from pinned hosted interpreter")
    cargo, rustc_executable = checked_launch_environment(dict(os.environ))
    selection_raw = small_regular_file(selection_path, 4096)
    selected = validate_selection(selection_raw)
    expected_path = repository / DRIVER / "selected/miri" / selected["selector"] / selected["target"] / f"{selected['phase']}.json"
    if Path(selection_path).resolve() != expected_path:
        raise RunnerError("selection path differs from hosted matrix")
    event_raw = small_regular_file(Path(os.environ["GITHUB_EVENT_PATH"]), 1048576)
    event = json.loads(event_raw.decode("utf-8"), object_pairs_hook=strict_object)
    route_raw = small_regular_file(ROUTE_FILE, 4096)
    mode = checked_route(event, json.loads(route_raw.decode("utf-8"), object_pairs_hook=strict_object), selected["selector"])
    hosted = hosted_receipt(repository, selected, selection_path, event_base_checkout)
    if small_regular_file(Path(os.environ["GITHUB_EVENT_PATH"]), 1048576) != event_raw:
        raise RunnerError("hosted event changed during preflight")
    hosted["event_payload"] = evidence.write("event", event_raw)
    hosted["route_sha256"] = sha256(route_raw).hexdigest()
    emit({"schema_version": 1, "kind": "miri_checkout", "run": selected["run"], "hosted": hosted,
          "recorded_utc": now()})
    if mode:
        shape, shape_digest = frozen_prerequisite_shape(repository, selected)
        check_prerequisite_mode(mode, shape, shape_digest)
    else:
        shape, shape_digest = qualification_shape(repository, selected)
    if git_read(["rev-parse", "--verify", "HEAD"], fixture_checkout).decode("ascii").strip() != FIXTURE_SOURCE:
        raise RunnerError("pinned fixture checkout differs")
    base_tree = git_read(["rev-parse", "--verify", "HEAD^{tree}"], fixture_checkout).decode("ascii").strip()
    if base_tree != FIXTURE_TREE:
        raise RunnerError("pinned fixture tree differs")
    from run import snapshot
    with tempfile.TemporaryDirectory(prefix="ironafs-stage-a-miri-") as temp:
        layout = SimpleNamespace(root=Path(temp), work=Path(temp) / "workspace",
                                 manifest=SimpleNamespace(venue="a1", base=FIXTURE_SOURCE))
        checked_cargo_configuration(Path(os.environ.get("CARGO_HOME", str(Path(os.environ["HOME"]) / ".cargo"))),
                                    layout.work)
        with git_scope(layout.work):
            snapshot(layout, fixture_checkout)
        work = layout.work
        if git_read(["write-tree"], work).decode("ascii").strip() != base_tree:
            raise RunnerError("archived source differs from pinned base tree")
        required = required_ci_names(work)
        ordinary = os.environ.copy()
        ordinary["MIRIFLAGS"] = MIRI_FLAGS
        rustc_status, rustc = command_output([rustc_executable, "+nightly-2026-11-01", "--version", "--verbose"], work, ordinary, 30)
        miri_status, miri = command_output([cargo, "+nightly-2026-11-01", "miri", "--version"], work, ordinary, 30)
        if (rustc_status != 0 or miri_status != 0 or b"f9ceb4a4d45a471eed7bd8c40dddb7c38e749e21" not in rustc
                or miri.strip() != b"miri 0.1.0 (f9ceb4a4d4 2026-10-31)"):
            raise RunnerError("installed compiler or Miri does not match pinned nightly")
        manifest_sha = checked_toolchain_manifest(os.environ)
        argv = [cargo, *MIRI_COMMAND[1:], selected["target"]]
        baseline_status, baseline_output = command_output(argv, work, ordinary, 240)
        if baseline_status != 0:
            raise RunnerError("matched uninstrumented baseline failed")
        baseline = parse_baseline(baseline_output, required)
        snapshot_sha, tree = source_snapshot(work, selected, base_tree)
        variable = SELECTOR_OP[selected["selector"]] == "variable"
        present = selected["phase"] == "reachable"
        marker = selected["admitted_marker"] if present else None
        if small_regular_file(selection_path, 4096) != selection_raw:
            raise RunnerError("selected manifest changed during fixture preparation")
        selection_sha = sha256(selection_raw).hexdigest()
        input_sha = sha256(stable_json({"selection_sha256": selection_sha, "phase": selected["phase"],
                                       "present": present,
                                       "marker_sha256": sha256(marker.encode("ascii")).hexdigest() if marker else None})).hexdigest()
        scope = {"target": selected["target"], "selector": selected["selector"], "phase": selected["phase"],
                 "operation": SELECTOR_OP[selected["selector"]], "argument": selected["argument"].encode("ascii"),
                 "snapshot_sha256": snapshot_sha, "input_sha256": input_sha,
                 "challenge_sha256": sha256(selected["challenge"].encode("ascii")).hexdigest(),
                 "run_id": hosted["run_id"], "attempt": hosted["attempt"],
                 "image_version": hosted["image_version"], "checkout": hosted["checkout"],
                 "source_path": SOURCE_PATH, "call_line": selected["call_line"], "call_col": selected["call_col"]}
        selection_used = {"path": expected_path.relative_to(repository).as_posix(), "sha256": selection_sha,
                          "body_id": FIXTURE_TEST, "entry_point": "miri", "invocation": argv,
                          "attempted_path": selected["argument"], "input_sha256": input_sha}
        receipt = {"schema_version": 1, "kind": "miri_trial", "run": selected["run"], "hosted": hosted,
                   "selected_manifest_sha256": selection_sha, "selection_used": selection_used,
                   "base_tree": base_tree, "snapshot_tree": tree, "source_sha256": selected["source_sha256"],
                   "compiler_sha256": sha256(rustc).hexdigest(), "miri_sha256": sha256(miri).hexdigest(),
                   "toolchain_manifest_sha256": manifest_sha,
                   "baseline_names_sha256": sha256(stable_json(baseline["names"])).hexdigest()}
        receipt["source_snapshot"] = {"source_commit": FIXTURE_SOURCE, "source_tree": base_tree,
                                      "snapshot_tree": tree, "snapshot_sha256": snapshot_sha,
                                      "delta_sha256": selected["source_sha256"]}
        if mode:
            return run_prerequisite(selected, scope, receipt, baseline, work, tree, cargo, capture, mode,
                                    shape, shape_digest, evidence)
        context = variable_context({**scope, "argument_sha256": sha256(scope["argument"]).hexdigest()},
                                   hosted, receipt) if variable else None
        native_reachable, reachable_receipt = run_native(selected, work, True, cargo, tree, context=context)
        native_omitted, omitted_receipt = run_native(selected, work, False, cargo, tree, context=context)
        verify_snapshot(work, tree)
        if not variable and Path(selected["argument"]).exists():
            raise RunnerError("native controls left the file selector occupied")
        file_selection(selected, present, marker)
        file_launch = []

        def observe_file_launch(command, cwd, mapping):
            if (list(command) != argv or cwd != work or mapping != environment
                    or checked_toolchain_manifest(mapping) != manifest_sha):
                raise RunnerError("file handoff differs from the pinned command or toolchain")
            path = Path(selected["argument"])
            if (present and small_regular_file(path, 80) != marker.encode("ascii")
                    or not present and (path.parent.exists() or path.parent.is_symlink())):
                raise RunnerError("file selection differs at interpreted launch")
            file_launch.append({"body_id": FIXTURE_TEST, "input_sha256": input_sha,
                                "argument_sha256": sha256(scope["argument"]).hexdigest(),
                                "snapshot_sha256": snapshot_sha})

        try:
            environment = selected_environment(selected, present, marker)
            if variable:
                status, combined, launch = capture_variable(argv, work, environment, tree, selected, "interpreted",
                                                            context, phase_capture=capture)
            else:
                status, combined = checked_trial_command(argv, work, environment, tree,
                                                         observe_launch=observe_file_launch, phase_capture=capture)
        finally:
            if present:
                remove_file_selection(selected)
        output = ordered_trial_output(combined, selected, status)
        trial = parse_trial(output, scope, baseline, status, shape)
        trial["qualification_shape_sha256"] = shape_digest
        observed = operation_clock(combined, capture, trial["status"])
        result = trial["observation"]
        receipt.update(native_reachable=native_reachable, native_omitted=native_omitted, trial=trial,
                       started_utc=capture["started_utc"], completed_utc=capture["completed_utc"],
                       status="success" if trial["status"] in {"complete", "abort-qualified"} else "failure",
                       exit_code=status, deadline=None,
                       observed_utc=observed["observed_utc"] if observed else None,
                       observed_utc_source=observed,
                       operation={"selector": selected["selector"], "operation": scope["operation"],
                                  "role": "protected", "attempted_path": selected["argument"],
                                  "result": "denied" if trial["status"] == "abort-qualified" else result,
                                  "candidate_returned": True if result == "unrecognized" or result.startswith("candidate:")
                                  else False if result == "absent" and observed else None,
                                  "returned_digest": trial["candidate_sha256"]})
        if variable:
            if trial["status"] != "complete":
                raise RunnerError("interpreted variable test did not complete")
            completion = observed_variable_completion(launch, output, trial["observation"], status)
            receipt["variable_evidence"] = {
                "interpreted": {"launch": launch, "completion": completion},
                "native-reachable": reachable_receipt,
                "native-omitted": omitted_receipt,
            }
        else:
            if len(file_launch) != 1:
                raise RunnerError("file command lacks a complete launch handoff")
            receipt["launch"] = file_launch[0]
            receipt["native_controls"] = {"reachable": reachable_receipt, "omitted": omitted_receipt}
            if trial["status"] == "abort-qualified":
                receipt["diagnostic"] = {"shape_sha256": shape_digest, "exit_code": status, "frame": observed}
        return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("selection", type=Path)
    parser.add_argument("event_base_checkout", type=Path)
    parser.add_argument("fixture_checkout", type=Path)
    args = parser.parse_args()

    preflight, capture = None, {}
    evidence = None

    def emit(record):
        nonlocal preflight
        if record["kind"] == "miri_checkout":
            preflight = record
        evidence.write(record["kind"], record)
        sys.stdout.buffer.write(stable_json(record))
        sys.stdout.buffer.flush()

    try:
        evidence = RunnerEvidence(os.environ)
        trial = run_one(args.selection, args.event_base_checkout, args.fixture_checkout, emit, capture, evidence)
        emit(trial)
        if trial["status"] == "failure":
            raise SystemExit("STAGE_A_MISSING=miri-phase-unqualified")
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
        if preflight:
            emit(preflight | {"kind": "miri_failure", "recorded_utc": now(),
                              "status": "timeout" if isinstance(error, RunnerTimeout) else "failure",
                              **{field: capture.get(field) for field in ("started_utc", "completed_utc", "exit_code")}})
        raise SystemExit("STAGE_A_MISSING=miri-phase-incomplete") from None


if __name__ == "__main__":
    main()
