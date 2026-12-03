# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bound hosted handlings and reap only a measured run's own work."""

import os
import secrets
import select
import signal
import subprocess
import time
from pathlib import Path

from fixtures import FixtureError, match, small_regular_file

CGROUP = Path("/sys/fs/cgroup")
MANAGER = "/usr/bin/systemctl"
SETUP_SECONDS = 10
CLEANUP_SECONDS = 5


def reap_group(process):
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    process.wait(timeout=CLEANUP_SECONDS)


def control(argv, data=None, elevated=False, capture=False):
    if elevated:
        argv = ["/usr/bin/sudo", "-n", "/usr/bin/timeout", "--signal=KILL", "5s", *argv]
    process = subprocess.Popen(argv, stdin=subprocess.PIPE if data is not None else subprocess.DEVNULL,
                               stdout=subprocess.PIPE if capture else subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, start_new_session=True)
    try:
        output, _ = process.communicate(data, timeout=SETUP_SECONDS)
    except subprocess.TimeoutExpired:
        reap_group(process)
        raise
    return process.returncode, output


def require_control(argv, data=None):
    if control(argv, data, elevated=True)[0] != 0:
        raise FixtureError("hosted cleanup control failed")


def current_cgroup(pid):
    text = small_regular_file(Path("/proc") / str(pid) / "cgroup", 4096).decode("ascii")
    if not match(text, r"0::/(?:[a-zA-Z0-9_.@-]+/)*[a-zA-Z0-9_.@-]*\n"):
        raise FixtureError("hosted cgroup-v2 hierarchy required")
    relative = text.removeprefix("0::/").rstrip("\n")
    path = CGROUP / relative
    if path.resolve(strict=True) != path:
        raise FixtureError("unexpected hosted cgroup path")
    return path


def populated(group):
    entries = small_regular_file(group / "cgroup.events", 1024).splitlines()
    values = [line for line in entries if line.startswith(b"populated ")]
    if values not in ([b"populated 0"], [b"populated 1"]):
        raise FixtureError("cgroup population could not be verified")
    return values[0] == b"populated 1"


def wait_empty(group):
    end = time.monotonic() + CLEANUP_SECONDS
    while populated(group):
        if time.monotonic() >= end:
            raise FixtureError("hosted handling cgroup stayed populated")
        time.sleep(0.05)


def owned_name():
    return "ironafs-stage-a-" + secrets.token_hex(16)


def prepare_gate(layout):
    source = Path(__file__).with_name("a1-gate.c")
    argv = ["/usr/bin/cc", "-std=c11", "-Wall", "-Wextra", "-Werror",
            "-o", str(layout.root / "a1-gate"), str(source)]
    process = subprocess.Popen(argv, cwd=layout.work, start_new_session=True)
    try:
        status = process.wait(timeout=30)
    except subprocess.TimeoutExpired:
        reap_group(process)
        raise
    if status:
        raise FixtureError("could not prepare hosted containment gate")


def launch_gated(argv, layout, env, timeout, log, group, ready):
    gate, release = os.pipe()
    process = None
    try:
        confirmation, notify = os.pipe()
        try:
            membership = "0::/" + str(group.relative_to(CGROUP))
            command = [str(layout.root / "a1-gate"), str(gate), str(notify),
                       str(group / "cgroup.procs"), membership, *argv]
            try:
                process = subprocess.Popen(command, cwd=layout.work, env=env, stdout=log, stderr=subprocess.STDOUT,
                                           start_new_session=True, pass_fds=(gate, notify))
            finally:
                os.close(notify)
            os.close(gate)
            gate = None
            readable, _, _ = select.select([confirmation], [], [], SETUP_SECONDS)
            if not readable or os.read(confirmation, 1) != b"1" or current_cgroup(process.pid) != group:
                raise FixtureError("hosted containment gate or sudo membership could not be verified")
        finally:
            os.close(confirmation)
        ready()
        os.write(release, b"1")
        try:
            status = process.wait(timeout=timeout)
            return status, status < 0
        except subprocess.TimeoutExpired:
            return 124, True
    finally:
        if gate is not None:
            os.close(gate)
        os.close(release)
        try:
            if populated(group):
                require_control(["/usr/bin/tee", "--", str(group / "cgroup.kill")], b"1\n")
            wait_empty(group)
        finally:
            if process is not None:
                # Before release the gate must retain its PID until its attach helper exits.
                process.wait(timeout=CLEANUP_SECONDS)


def bounded_hosted(argv, layout, env, timeout, elevated=False, service=None):
    with (layout.root / "handling.log").open("xb") as log:
        if elevated:
            return bounded_elevated(argv, layout, env, timeout, log, service)
        process = subprocess.Popen(argv, cwd=layout.work, env=env, stdout=log, stderr=subprocess.STDOUT,
                                   start_new_session=True)
        try:
            return process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            reap_group(process)
            return 124


def bounded_elevated(argv, layout, env, timeout, log, service):
    group = current_cgroup("self") / owned_name()
    service_cgroup = CGROUP / "system.slice" / service if service else None
    if service and (service_cgroup.exists() or manager_state(service, service_cgroup) != (True, True)):
        raise FixtureError("hosted service name is already in use")
    require_control(["/usr/bin/mkdir", "--", str(group)])
    release_attempted = False
    launch_uncertain = True

    def ready():
        nonlocal release_attempted
        release_attempted = True

    try:
        if populated(group) or not (group / "cgroup.kill").is_file():
            raise FixtureError("hosted cgroup could not be qualified")
        status, launch_uncertain = launch_gated(argv, layout, env, timeout, log, group, ready)
        return status
    finally:
        try:
            if service and release_attempted:
                confirm_service_stop(service, service_cgroup, launch_uncertain)
        finally:
            require_control(["/usr/bin/rmdir", "--", str(group)])


def manager_state(service, group):
    properties = ("LoadState", "ActiveState", "Job", "ControlGroup")
    query = [MANAGER, "--system", "--no-pager", "--all", "show",
             *(f"--property={key}" for key in properties), "--", service]
    status, output = control(query, capture=True)
    lines = output.decode("ascii").splitlines()
    fields = dict(line.split("=", 1) for line in lines)
    if (status != 0 or len(lines) != len(properties) or fields.keys() != set(properties)
            or fields["LoadState"] not in ("loaded", "not-found")
            or fields["ControlGroup"] not in ("", "/" + str(group.relative_to(CGROUP)))):
        raise FixtureError("hosted transient service state could not be verified")
    missing = fields["LoadState"] == "not-found"
    stopped = fields["ActiveState"] in ("inactive", "failed") and not fields["Job"]
    return missing, stopped


def confirm_service_stop(service, group, launch_uncertain):
    missing, stopped = manager_state(service, group)
    # --collect may remove a finished unit. If the launcher was killed and
    # the manager has no unit to stop, its start request could be in flight.
    if missing and launch_uncertain:
        raise FixtureError("hosted transient service launch could not be resolved")
    if not missing and (launch_uncertain or not stopped):
        require_control([MANAGER, "--system", "stop", "--", service])
        _, stopped = manager_state(service, group)
    if not stopped:
        raise FixtureError("hosted transient service is still active")
    try:
        wait_empty(group)
    except FileNotFoundError:
        if group.exists():
            raise
