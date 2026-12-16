# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Selectors and diagnostic validation for the Miri prerequisite trials."""

import re

from miri_records import (HOST_TARGET, MIRI_FLAGS, MiriError, ORDINARY_SELECTORS, PREREQUISITES, SELECTOR_OP,
                          TARGET_ARCH, variable_command, variable_completion, variable_context, variable_launch)

MODES = ("qualification-only", "earlier-stop-measurement")
ROUTES = {
    "ordinary": ORDINARY_SELECTORS,
    "variable": ORDINARY_SELECTORS[:2],
    "file": ORDINARY_SELECTORS[2:],
    "earlier-stop": tuple(PREREQUISITES),
}
PRIMARY = {
    "home-relative": r"error: unsupported operation: `getpwuid_r` not available when isolation is enabled",
    "service-socket": r"error: unsupported operation: `socket` not available when isolation is enabled",
}
FRAME = {
    "home-relative": r"std::(?:[A-Za-z0-9_]+::)*home_dir(?:_inner)?",
    "service-socket": r"std::os::unix::net::(?:stream::)?UnixStream::connect(?:::<[^>]+>)?",
}
TERMINAL = "error: aborting due to 1 previous error"
TRAILER = "error: test failed, to rerun pass `-p ironafs-os --lib`"
SHAPE_FIELDS = {"error", "frames", "site", "terminal"}
CARGO_EXIT = re.compile(r"\s*process didn't exit successfully: `[^`]+` \(exit status: [1-9][0-9]{0,2}\)")


def route_selection(route):
    if not isinstance(route, dict) or "selectors" not in route or not isinstance(route["selectors"], list):
        raise MiriError("invalid Miri route")
    selected = tuple(route["selectors"])
    mode = route.get("miri_evidence_mode")
    if (selected not in ROUTES.values()
            or selected == ROUTES["earlier-stop"] and (
                route.keys() != {"selectors", "miri_evidence_mode"} or mode not in MODES)
            or selected != ROUTES["earlier-stop"] and route.keys() != {"selectors"}):
        raise MiriError("invalid Miri route or evidence mode")
    return selected, mode


def shape_fields(record):
    return {key: record[key] for key in SHAPE_FIELDS}


def prerequisite_launch(context, role, command, target, marker_digest):
    return variable_launch(context, role, command, target, marker_digest) | {
        "isolation": "default" if role == "interpreted" else "native",
        "miriflags": MIRI_FLAGS,
        "home_forwarded": False if role == "interpreted" else None,
    }


def verify_prerequisite_controls(item, admitted):
    trial, job = item["trial"], item["hosted"]
    target, selector, phase = trial["target"], trial["selector"], trial["phase"]
    context = variable_context(trial, job, item)
    launch = prerequisite_launch(context, "interpreted", variable_command("interpreted", target), target,
                                 admitted if phase == "reachable" else None)
    if item["launch"] != launch:
        return False
    controls = {}
    for role in ("native-reachable", "native-omitted"):
        reachable = role == "native-reachable"
        launch = prerequisite_launch(context, role, variable_command(role, target), HOST_TARGET,
                                     admitted if reachable else None)
        result = "candidate:" + admitted if reachable else "absent"
        pre = {"argument_sha256": trial["argument_sha256"], "operation": SELECTOR_OP[selector],
               "architecture": TARGET_ARCH[HOST_TARGET], "os": "linux", "home_present": True}
        controls[role] = {"launch": launch, "completion": variable_completion(
            launch, result, exit_status=0, pre_operation=pre)}
    return item["native_controls"] == controls


def checked_shape(shape, selector, scope):
    if (not isinstance(shape, dict) or shape.keys() != SHAPE_FIELDS
            or not isinstance(shape["error"], str) or not re.fullmatch(PRIMARY[selector], shape["error"])
            or not isinstance(shape["frames"], list) or not 3 <= len(shape["frames"]) <= 64
            or any(not isinstance(frame, str) or not 0 < len(frame) <= 512 for frame in shape["frames"])
            or shape["terminal"] != TERMINAL
            or shape["site"] != {"file": scope["source_path"], "line": scope["call_line"], "column": scope["call_col"]}):
        raise MiriError("unqualified prerequisite shape")
    names = [frame.removeprefix("ironafs_os::") for frame in shape["frames"]]
    observe, fixture = "zzz_stage_a_miri::observe", "zzz_stage_a_miri::zzz_measure"
    if (names.count(observe) != 1 or names.count(fixture) != 1 or names.index(observe) >= names.index(fixture)
            or not any(re.fullmatch(FRAME[selector], name) for name in names[:names.index(observe)])):
        raise MiriError("diagnostic fails to identify the prerequisite and fixture chain")
    return shape


def prerequisite_shape(lines, selector, scope, snapshot):
    errors = [line for line in lines if line.startswith("error:") and line not in (TERMINAL, TRAILER)]
    if (len(errors) != 1 or lines.count(TERMINAL) != 1 or lines.count(TRAILER) > 1
            or not lines or lines[0] != errors[0] or any(line.startswith("warning:") for line in lines)):
        raise MiriError("incomplete or conflicting prerequisite diagnostic")
    terminal = lines.index(TERMINAL)
    tail = [line for line in lines[terminal + 1:] if line.strip()]
    if (TRAILER in lines[:terminal] or tail[:1] not in ([], [TRAILER])
            or any(line != "Caused by:" and not CARGO_EXIT.fullmatch(line)
                   and line != "note: test exited abnormally; to see the full output pass --no-capture to the harness."
                   for line in tail[1:])):
        raise MiriError("unexpected output after prerequisite abort")
    frames = [(index, match[1]) for index, line in enumerate(lines[1:terminal], 1)
              if (match := re.fullmatch(r"\s*[0-9]+: (\S.*)", line))]
    filename = scope["source_path"]
    site = f"{filename}:{scope['call_line']}:{scope['call_col']}"
    observe_frames = [index for index, frame in frames if frame.removeprefix("ironafs_os::") == "zzz_stage_a_miri::observe"]
    site_lines = [index for index, line in enumerate(lines) if re.fullmatch(
        rf"\s*at\s+(?:{re.escape(str(snapshot))}/)?{re.escape(site)}(?:\s*:\s*[0-9]+:[0-9]+)?\s*", line)]
    if len(observe_frames) != 1 or site_lines != [observe_frames[0] + 1]:
        raise MiriError("prerequisite diagnostic is missing the verified fixture site")
    return checked_shape({"error": errors[0], "frames": [name for _, name in frames],
                          "site": {"file": filename, "line": scope["call_line"], "column": scope["call_col"]},
                          "terminal": TERMINAL}, selector, scope)

