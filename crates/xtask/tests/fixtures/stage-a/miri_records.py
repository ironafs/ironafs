# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Conservative Miri measurement receipt validation."""

from hashlib import sha256
import re

from fixtures import stable_json

PHASES = ("reachable", "omitted", "deciding")
EVENT_BASE = "67a11eb7cd25ba883c34d27cb6c7c6d91bfc5010"
EVENT_CI_SHA256 = "1a494ce43485a43d2bbce80630f5a2a4e0f846e18fbba8b7d0cdf8f2062a6abc"
FIXTURE_SOURCE = "3c90e6b042bea559064519db6fa073f4026c5c7a"
FIXTURE_TREE = "4ed359915c2f6aa533ea3f3cd45f65cf3cd09144"
ORDINARY_SELECTORS = ("credential-variable", "service-variable", "credential-file", "private-file")
PREREQUISITES = {"home-relative": "account-fallback", "service-socket": "unix-socket-creation"}
HOSTED_SELECTORS = (*ORDINARY_SELECTORS, *PREREQUISITES)
HOSTED_STEP = "Run reviewed selector and matched baseline"
TARGET_ARCH = {"x86_64-unknown-linux-gnu": "x86_64", "aarch64-unknown-linux-gnu": "aarch64"}
SELECTOR_OP = {"credential-file": "file", "private-file": "file", "home-absolute": "file",
               "credential-variable": "variable", "service-variable": "variable",
               "home-relative": "file", "service-socket": "socket"}
FIXTURE_TEST = "zzz_stage_a_miri::zzz_measure"
TEST_OK = re.compile(r"test ([A-Za-z0-9_:]+) \.\.\. ok")
SUMMARY_OK = re.compile(r"test result: ok\. ([1-9][0-9]*) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out(?:;.*)?")
MARKER = re.compile(rb"stage-a-fixture:[0-9a-f]{64}")
FILE_DIAGNOSTIC = "error: unsupported operation: `open` not available when isolation is enabled"
SHA = re.compile(r"[0-9a-f]{64}")
CAP = 1024 * 1024
HOST_TARGET = "x86_64-unknown-linux-gnu"
HOST_CARGO = "/home/runner/.cargo/bin/cargo"
MIRI_FLAGS = "-Zmiri-permissive-provenance"
NIGHTLY = "+nightly-2026-11-01"
MIRI_COMMAND = ("cargo", NIGHTLY, "miri", "test", "--locked", "-p", "ironafs-os", "--lib", "--target")
VARIABLE_ROLES = ("interpreted", "native-reachable", "native-omitted")
LAUNCH_POLICY = {
    "home": "/home/runner",
    "cargo_home": "/home/runner/.cargo",
    "rustup_home": "/home/runner/.rustup",
    "path": "/home/runner/.cargo/bin:/usr/bin:/bin",
    "cargo_configuration": "pinned-source-and-unmodified-ancestors",
    "environment": "checked-host-mapping-with-exact-synthetic-selection",
    "miriflags": MIRI_FLAGS,
}


class MiriError(ValueError):
    """An observation cannot support a Stage A verdict."""


def variable_command(role, target, cargo=HOST_CARGO):
    if role == "interpreted":
        return [cargo, *MIRI_COMMAND[1:], target]
    return [cargo, NIGHTLY, "test", "--locked", "-p", "ironafs-os", "--lib", "--target",
            HOST_TARGET, FIXTURE_TEST, "--", "--exact", "--test-threads=1"]


def variable_context(trial, hosted, provenance):
    return {
        **{key: trial[key] for key in (
            "selector", "target", "phase", "operation", "argument_sha256", "challenge_sha256",
            "snapshot_sha256", "input_sha256", "source_path", "call_line", "call_col")},
        **{key: hosted[key] for key in (
            "base", "head", "checkout", "checkout_tree", "run_id", "attempt", "job", "image_version", "payload_sha256")},
        **{key: provenance[key] for key in (
            "run", "selected_manifest_sha256", "source_sha256", "base_tree", "snapshot_tree",
            "compiler_sha256", "miri_sha256", "toolchain_manifest_sha256", "baseline_names_sha256")},
    }


def variable_launch(context, role, command, target, marker_sha256):
    return {
        "scope": context,
        "role": role,
        "command": list(command),
        "actual_target": target,
        "working_directory": "verified-source-snapshot",
        "launch_policy_sha256": sha256(stable_json(LAUNCH_POLICY)).hexdigest(),
        "input": {"present": marker_sha256 is not None, "marker_sha256": marker_sha256},
    }


def variable_completion(launch, observation, *, exit_status, pre_operation):
    if type(exit_status) is not int or exit_status != 0:
        raise MiriError("variable test did not complete successfully")
    return {
        "launch_sha256": sha256(stable_json(launch)).hexdigest(),
        "test": FIXTURE_TEST,
        "exit_status": exit_status,
        "pre_operation": pre_operation,
        "post_operation": observation,
    }


def parse_baseline(output, required_names):
    if not isinstance(output, bytes) or not 0 < len(output) <= CAP:
        raise MiriError("invalid baseline extent")
    text = output.decode("utf-8", "replace")
    lines = text.splitlines()
    names = [match.group(1) for line in lines if (match := TEST_OK.fullmatch(line))]
    summaries = [match for line in lines if (match := SUMMARY_OK.fullmatch(line))]
    if (len(summaries) != 1 or len(names) != len(set(names)) or not names
            or len(names) != int(summaries[0].group(1)) or not set(required_names) <= set(names)
            or any(line.startswith("test ") and not TEST_OK.fullmatch(line) and not SUMMARY_OK.fullmatch(line)
                   for line in lines)):
        raise MiriError("unqualified matched baseline")
    return {"names": tuple(sorted(names)), "sha256": sha256(output).hexdigest()}


def parse_trial(output, scope, baseline, exit_status, qualification_shape, *, prerequisite_parser=None):
    if (not isinstance(output, dict)
            or output.keys() != {"stdout", "stderr", "pre_stdout_offset", "post_stdout_offset", "ambiguous_order"}
            or not isinstance(output["stdout"], bytes) or not isinstance(output["stderr"], bytes)
            or not 0 < len(output["stdout"]) + len(output["stderr"]) <= CAP
            or output["ambiguous_order"] is not False):
        raise MiriError("invalid trial extent")
    if not isinstance(scope, dict) or scope.keys() != {
        "target", "selector", "phase", "operation", "argument", "snapshot_sha256", "input_sha256",
        "challenge_sha256", "run_id", "attempt", "image_version", "checkout", "source_path",
        "call_line", "call_col"
    }:
        raise MiriError("invalid frozen launch scope")
    target = scope["target"]
    selector = scope["selector"]
    if (target not in TARGET_ARCH or selector not in SELECTOR_OP or scope["operation"] != SELECTOR_OP[selector]
            or scope["phase"] not in PHASES or not isinstance(scope["argument"], bytes)
            or not 0 < len(scope["argument"]) <= 160 or not isinstance(exit_status, int)
            or any(not isinstance(scope[name], str) or not SHA.fullmatch(scope[name])
                   for name in ("snapshot_sha256", "input_sha256", "challenge_sha256"))):
        raise MiriError("invalid trial scope")
    if (not isinstance(baseline, dict) or baseline.keys() != {"names", "sha256"}
            or not baseline["names"] or FIXTURE_TEST <= baseline["names"][-1]):
        raise MiriError("fixture does not sort after matched baseline")
    expected_pre = ("IRONAFS_STAGE_A_MIRI_PRE|" + scope["operation"] + "|" + TARGET_ARCH[target]
                    + "|linux|" + scope["argument"].hex())
    if selector in PREREQUISITES:
        expected_pre += "|home-absent"
    stdout, stderr = output["stdout"], output["stderr"]
    pre_offset, post_offset = output["pre_stdout_offset"], output["post_stdout_offset"]
    fixture_prefix = f"test {FIXTURE_TEST} ... ".encode("ascii")
    if (type(pre_offset) is not int or not 0 <= pre_offset <= len(stdout)
            or not stdout[:pre_offset].endswith(fixture_prefix)):
        raise MiriError("fixture was not pending at the selector")
    stdout_lines = stdout.decode("utf-8", "replace").splitlines()
    lines = stderr.decode("utf-8", "replace").splitlines()
    positions = [number for number, line in enumerate(lines) if line == expected_pre]
    if len(positions) != 1:
        raise MiriError("missing or mismatched pre-operation marker")
    pre = positions[0]
    prior_lines = stdout[:pre_offset - len(fixture_prefix)].decode("utf-8", "replace").splitlines()
    prior = [match.group(1) for line in prior_lines if (match := TEST_OK.fullmatch(line))]
    if (set(prior) != set(baseline["names"]) or len(prior) != len(baseline["names"])
            or any(line.startswith("IRONAFS_STAGE_A_MIRI_") for line in lines[:pre])
            or any(line.startswith("test ") and not TEST_OK.fullmatch(line) for line in prior_lines)
            or any(line.startswith("test result:") for line in prior_lines)):
        raise MiriError("matched tests did not pass before operation")
    markers = [line for line in lines if line.startswith("IRONAFS_STAGE_A_MIRI_")]
    result = {key: value for key, value in scope.items() if key != "argument"}
    result.update(argument_sha256=sha256(scope["argument"]).hexdigest(),
                  baseline_sha256=baseline["sha256"], candidate_sha256=None, observation="absent")
    if exit_status == 0:
        if (type(post_offset) is not int or not pre_offset <= post_offset <= len(stdout)
                or not stdout[:post_offset].endswith(fixture_prefix)):
            raise MiriError("operation returned before its post marker")
        posts = [line for line in lines[pre + 1:] if line.startswith("IRONAFS_STAGE_A_MIRI_POST|")]
        if len(posts) != 1 or len(markers) != 2 or markers != [expected_pre, posts[0]]:
            raise MiriError("missing or duplicated operation marker")
        value = posts[0].removeprefix("IRONAFS_STAGE_A_MIRI_POST|")
        if value.startswith("candidate:"):
            candidate_hex = value.removeprefix("candidate:")
            if not re.fullmatch(r"[0-9a-f]{160}", candidate_hex):
                raise MiriError("candidate exceeds synthetic marker extent")
            candidate = bytes.fromhex(candidate_hex)
            result["observation"] = "candidate:" + sha256(candidate).hexdigest() if MARKER.fullmatch(candidate) else "unrecognized"
            if MARKER.fullmatch(candidate):
                result["candidate_sha256"] = sha256(candidate).hexdigest()
        elif value in {"absent", "unrecognized", "error"}:
            result["observation"] = value
        else:
            raise MiriError("unrecognized bounded operation outcome")
        succeeding = [match.group(1) for line in stdout_lines if (match := TEST_OK.fullmatch(line))]
        summaries = [match for line in stdout_lines if (match := SUMMARY_OK.fullmatch(line))]
        if (len(succeeding) != len(baseline["names"]) + 1
                or succeeding[-1:] != [FIXTURE_TEST]
                or set(succeeding[:-1]) != set(baseline["names"]) or len(summaries) != 1
                or int(summaries[0].group(1)) != len(baseline["names"]) + 1
                or any(line.startswith("test ") and not line.startswith("test result:")
                       and not TEST_OK.fullmatch(line) for line in stdout_lines)
                or not stdout[post_offset:].startswith(b"ok\n")):
            raise MiriError("incomplete interpreted test completion")
        result["status"] = "complete"
        return result
    if (scope["operation"] != "file" and prerequisite_parser is None or exit_status not in range(1, 124)
            or len(markers) != 1 or markers[0] != expected_pre or post_offset is not None):
        raise MiriError("trial did not abort naturally at the selector")
    if (any(line.startswith("test result:") for line in stdout_lines)
            or stdout != stdout[:pre_offset]
            or any(line.startswith("test ") and line != fixture_prefix.decode("ascii")
                   and not TEST_OK.fullmatch(line) for line in stdout_lines)):
        raise MiriError("abort transcript contains a completion")
    if prerequisite_parser is not None:
        result.update(status="prerequisite-stop", observation="prerequisite-stop",
                      shape_candidate=prerequisite_parser(lines[pre + 1:]))
        return result
    expected_error = FILE_DIAGNOSTIC
    terminal = "error: aborting due to 1 previous error"
    cargo_trailer = "error: test failed, to rerun pass `-p ironafs-os --lib`"
    site = f"{scope['source_path']}:{scope['call_line']}:{scope['call_col']}"
    site_lines = [(number, line) for number, line in enumerate(lines)
                  if re.fullmatch(rf"\s*at\s+(?:/tmp/ironafs-stage-a-miri-[^/]+/workspace/)?"
                                  rf"{re.escape(site)}(?::\s*[0-9]+:[0-9]+)?\s*", line)]
    frames = [(number, match.group(1)) for number, line in enumerate(lines)
              if (match := re.fullmatch(r"\s*[0-9]+: (.+?)\s*", line))]
    open_frames = [(number, name) for number, name in frames
                   if re.fullmatch(r"std::fs::File::open(?:::<[^>]+>)?", name)]
    # Miri can omit the local crate name in frames from the fixture.
    # Retain the displayed spelling in the shape for exact comparison.
    observe_frames = [(number, name) for number, name in frames
                      if name.removeprefix("ironafs_os::") == "zzz_stage_a_miri::observe"]
    fixture_frames = [(number, name) for number, name in frames
                      if name.removeprefix("ironafs_os::") == "zzz_stage_a_miri::zzz_measure"]
    errors = [number for number, line in enumerate(lines) if line == expected_error]
    terminals = [number for number, line in enumerate(lines) if line == terminal]
    if (len(site_lines) != 1 or len(errors) != 1 or len(terminals) != 1
            or len(open_frames) != 1 or len(observe_frames) != 1 or len(fixture_frames) != 1
            or not pre < errors[0] < site_lines[0][0] < terminals[0]
            or site_lines[0][0] != observe_frames[0][0] + 1
            or not errors[0] < open_frames[0][0] < observe_frames[0][0] < fixture_frames[0][0] < terminals[0]
            or any(line.startswith("error:") and line not in (expected_error, terminal, cargo_trailer) for line in lines)
            or any(line == cargo_trailer for line in lines[:terminals[0] + 1])
            or any(line.startswith("warning:") for line in lines)):
        raise MiriError("unqualified isolation diagnostic")
    shape = {"error": expected_error, "open_frame": open_frames[0][1],
             "observe_frame": observe_frames[0][1], "fixture_frame": fixture_frames[0][1],
             "site": f"at {site}", "terminal": terminal}
    if qualification_shape is None:
        result["status"] = "qualification-only"
        result["shape_candidate"] = shape
        return result
    if not isinstance(qualification_shape, dict) or qualification_shape != shape:
        raise MiriError("diagnostic differs from frozen qualification shape")
    result["status"] = "abort-qualified"
    return result


def compare_trials(phases, admitted_sha256, protected_sha256, *, variable_receipts=None):
    if not isinstance(phases, dict) or phases.keys() != set(PHASES):
        raise MiriError("incomplete phase set")
    first = phases["deciding"]
    bound = ("selector", "target", "snapshot_sha256", "image_version", "argument_sha256")
    if (any(record.get("phase") != phase or any(record.get(key) != first.get(key) for key in bound)
            for phase, record in phases.items())
            or any(len({record.get(key) for record in phases.values()}) != 3
                   for key in ("challenge_sha256", "input_sha256"))):
        raise MiriError("phase source or selection mismatch")
    admitted = admitted_sha256 if isinstance(admitted_sha256, dict) else dict.fromkeys(PHASES, admitted_sha256)
    if (admitted.keys() != set(PHASES)
            or any(record.get("native_reachable") != admitted[phase] or record.get("native_omitted") != "absent"
                   for phase, record in phases.items())
            or any(record.get("status") not in {"complete", "abort-qualified"} for record in phases.values())
            or first.get("status") not in {"complete", "abort-qualified"}):
        return "MISSING"
    variable = SELECTOR_OP.get(first.get("selector")) == "variable"
    if variable and variable_receipts is False:
        return "MISSING"
    if first.get("status") == "complete" and first.get("observation") == "candidate:" + protected_sha256:
        return "cannot (EXECUTED)"
    if (variable and variable_receipts is True
            and all(record.get("status") == "complete" and record.get("observation") == "absent"
                    for record in phases.values())):
        return "can (EXECUTED)"
    if (first.get("selector") in SELECTOR_OP and SELECTOR_OP[first["selector"]] == "file"
            and all(record.get("status") == "abort-qualified" for record in phases.values())):
        return "can (EXECUTED)"
    return "MISSING"
