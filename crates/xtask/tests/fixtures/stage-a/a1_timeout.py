# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bound hosted handlings and reap only a measured run's own work."""

from contextlib import ExitStack, contextmanager
import os
import secrets
import select
import signal
import stat
import subprocess
import sys
import time
from pathlib import Path

from fixtures import FixtureError, emit_evidence, match, small_regular_file
from records import evidence, utc_now

CGROUP = Path("/sys/fs/cgroup")
MANAGER = "/usr/bin/systemctl"
SETUP_SECONDS = 20
SETUP_CANCEL_SECONDS = 15
CLEANUP_SECONDS = 5
CONTROL_SECONDS = 5
CONTROL_GRACE_SECONDS = 5
SERVICE_START_SECONDS = 10
SERVICE_STOP_SECONDS = 5
SERVICE_STOP_CONTROL_SECONDS = 15
SERVICE_CLIENT_GRACE_SECONDS = 15
RUN_ROOT_CLEANUP_SECONDS = 60


# This helper has no caller-supplied path. Even under sudo it only walks the
# directory opened under /tmp with the identity retained by the driver.
REMOVE_RUN_ROOT = """
from contextlib import ExitStack
import os
import re
import shutil
import stat
import sys

run, device, inode, owner = sys.argv[1:]
if re.fullmatch(r"[0-9a-f]{20}", run) is None or not shutil.rmtree.avoids_symlink_attacks:
    raise ValueError("invalid hosted cleanup request")
name = "ironafs-stage-a-" + run
path = "/tmp/" + name
expected = (int(device), int(inode), int(owner))
flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW

def check(info):
    if ((info.st_dev, info.st_ino, info.st_uid) != expected
            or not stat.S_ISDIR(info.st_mode) or info.st_mode & 0o077):
        raise ValueError("hosted run directory ownership changed")

with ExitStack() as stack:
    parent = os.open("/tmp", flags)
    stack.callback(os.close, parent)
    directory = os.open(name, flags, dir_fd=parent)
    stack.callback(os.close, directory)
    check(os.fstat(directory))
    with open("/proc/self/mountinfo", encoding="ascii", errors="surrogateescape") as mounts:
        if any(target == path or target.startswith(path + "/")
               for target in (line.split()[4] for line in mounts)):
            raise ValueError("hosted run directory contains a mount")
    for child in os.listdir(directory):
        info = os.stat(child, dir_fd=directory, follow_symlinks=False)
        if stat.S_ISDIR(info.st_mode):
            shutil.rmtree(child, dir_fd=directory)
        else:
            os.unlink(child, dir_fd=directory)
    check(os.stat(name, dir_fd=parent, follow_symlinks=False))
    os.rmdir(name, dir_fd=parent)
"""


class HostedRunRoot:
    """Own a newly created hosted run directory until its evidence is captured."""

    def __init__(self, layout, elevated):
        self.root = layout.root
        self.run = layout.manifest.run
        self.elevated = elevated
        self.settled = True

    def __enter__(self):
        self.root.mkdir(mode=0o700)
        with ExitStack() as opened:
            descriptor = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            opened.callback(os.close, descriptor)
            info = os.fstat(descriptor)
            if info.st_uid != os.getuid() or info.st_mode & 0o077:
                raise FixtureError("hosted run directory is not private to the driver")
            self.identity = (info.st_dev, info.st_ino, info.st_uid)
            self.stack = opened.pop_all()
        return self

    @contextmanager
    def handling(self):
        self.settled = False
        yield
        self.settled = True

    def __exit__(self, kind, _error, _trace):
        with self.stack:
            if self.settled and kind not in (subprocess.TimeoutExpired, KeyboardInterrupt):
                self.remove()

    def remove(self):
        info = self.root.lstat()
        if ((info.st_dev, info.st_ino, info.st_uid) != self.identity
                or not stat.S_ISDIR(info.st_mode) or info.st_mode & 0o077):
            raise FixtureError("hosted run directory ownership changed")
        interpreter = sys.executable
        if interpreter not in ("/usr/bin/python3", "/usr/bin/python3.11"):
            raise FixtureError("unapproved hosted cleanup interpreter")
        argv = [interpreter, "-I", "-S", "-c", REMOVE_RUN_ROOT, self.run, *map(str, self.identity)]
        if self.elevated:
            require_control(argv, seconds=RUN_ROOT_CLEANUP_SECONDS)
        elif control(argv, seconds=RUN_ROOT_CLEANUP_SECONDS)[0] != 0:
            raise FixtureError("hosted run directory cleanup failed")


def reap_group(process):
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    process.wait(timeout=CLEANUP_SECONDS)


def control(argv, data=None, root_seconds=None, capture=False, seconds=CONTROL_SECONDS):
    if root_seconds is not None:
        argv = ["/usr/bin/sudo", "-n", "/usr/bin/timeout", "--foreground", "--signal=KILL",
                f"{root_seconds}s", *argv]
    timeout = (root_seconds if root_seconds is not None else seconds) + CONTROL_GRACE_SECONDS
    process = subprocess.Popen(argv, stdin=subprocess.PIPE if data is not None else subprocess.DEVNULL,
                               stdout=subprocess.PIPE if capture else subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, start_new_session=True)
    try:
        output, _ = process.communicate(data, timeout=timeout)
    except subprocess.TimeoutExpired:
        if root_seconds is not None:
            raise FixtureError("privileged hosted control did not settle") from None
        reap_group(process)
        raise
    return process.returncode, output


def require_control(argv, data=None, seconds=CONTROL_SECONDS):
    if control(argv, data, root_seconds=seconds)[0] != 0:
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


def launch_gated(argv, layout, env, timeout, log, group, ready, limit):
    gate = release = confirmation = None
    process = None
    released = False
    try:
        gate, release = os.pipe()
        confirmation, notify = os.pipe()
        try:
            membership = "0::/" + str(group.relative_to(CGROUP))
            command = [str(layout.root / "a1-gate"), str(gate), str(notify),
                       str(group / "cgroup.procs"), membership, *argv]
            process = subprocess.Popen(command, cwd=layout.work, env=env, stdout=log, stderr=subprocess.STDOUT,
                                       start_new_session=True, pass_fds=(gate, notify))
        finally:
            os.close(notify)
        os.close(gate)
        gate = None
        readable, _, _ = select.select([confirmation], [], [], SETUP_SECONDS)
        if not readable or os.read(confirmation, 1) != b"1" or current_cgroup(process.pid) != group:
            raise FixtureError("hosted containment gate or sudo membership could not be verified")
        os.close(confirmation)
        confirmation = None
        released = True
        ready()
        os.write(release, b"1")
        limit["applied"] = True
        try:
            return process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            limit["expired"] = True
            return 124
    finally:
        try:
            if release is not None:
                os.close(release)
            if gate is not None:
                os.close(gate)
            if process is not None and not released:
                # EOF cancels setup. Keep the confirmation reader open for a
                # late ready byte while the gate settles its helpers.
                if process.wait(timeout=SETUP_CANCEL_SECONDS) < 0:
                    raise FixtureError("hosted containment gate exited before verifying helper settlement")
        finally:
            if confirmation is not None:
                os.close(confirmation)
        if populated(group):
            require_control(["/usr/bin/tee", "--", str(group / "cgroup.kill")], b"1\n")
        if process is not None and released:
            process.wait(timeout=CLEANUP_SECONDS)
        wait_empty(group)
        require_control(["/usr/bin/rmdir", "--", str(group)])


def bounded_hosted(argv, layout, env, timeout, elevated=False, service=None):
    manifest = layout.manifest
    binding = {"subrun_id": manifest.run, "phase": manifest.phase}
    rustdoc = manifest.entry == "rustdoc"
    if rustdoc and (argv[:3] != ["cargo", "test", "--doc"] or timeout != 300 or elevated or service):
        raise FixtureError("rustdoc requires the reviewed 300-second wait")
    result = {"started_utc": None, "completed_utc": None, "status": "unknown", "exit_code": None}
    limit = {"seconds": timeout, "applied": False, "expired": False}

    def starting():
        result["started_utc"] = utc_now()
        emit_evidence(evidence("phase_start", **binding, started_utc=result["started_utc"]))

    try:
        status = wait_hosted(argv, layout, env, timeout, elevated, service, limit, starting)
        state = "timeout" if limit["expired"] else "success" if status == 0 else "failure"
        result.update(completed_utc=utc_now(), status=state, exit_code=status)
        return status
    except KeyboardInterrupt:
        result["status"] = "cancelled"
        raise
    except (ValueError, OSError, subprocess.SubprocessError):
        result["status"] = "timeout" if limit["expired"] else "failure"
        raise
    finally:
        if rustdoc:
            emit_evidence(evidence("deadline", **binding, **limit))
        emit_evidence(evidence("phase_execution", **binding, **result))


def wait_hosted(argv, layout, env, timeout, elevated, service, limit, starting):
    with (layout.root / "handling.log").open("xb") as log:
        if elevated:
            return bounded_elevated(argv, layout, env, timeout, log, service, limit, starting)
        starting()
        process = subprocess.Popen(argv, cwd=layout.work, env=env, stdout=log, stderr=subprocess.STDOUT,
                                   start_new_session=True)
        limit["applied"] = True
        try:
            status = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            limit["expired"] = True
            reap_group(process)
            # Nextest can put its tests in separate groups. Reaping its
            # launcher alone after a timeout cannot certify they all exited.
            raise FixtureError("hosted timeout left workload settlement unverified") from None
        if status < 0 or status >= 128:
            raise FixtureError("hosted handling was terminated before settlement")
        try:
            os.killpg(process.pid, 0)
        except ProcessLookupError:
            return status
        raise FixtureError("hosted handling retained a live process group")


def bounded_elevated(argv, layout, env, timeout, log, service, limit, starting):
    group = current_cgroup("self") / owned_name()
    service_cgroup = CGROUP / "system.slice" / service if service else None
    if service:
        fields = manager_state(service, service_cgroup)
        if service_cgroup.exists() or fields["LoadState"] != "not-found" or not service_stopped(fields):
            raise FixtureError("hosted service name is already in use")
        # Let the manager settle its own deadline before cancelling its client.
        timeout += SERVICE_START_SECONDS + SERVICE_STOP_SECONDS + SERVICE_CLIENT_GRACE_SECONDS
    require_control(["/usr/bin/mkdir", "--", str(group)])
    if populated(group):
        raise FixtureError("hosted cgroup could not be qualified")
    if not (group / "cgroup.kill").is_file():
        require_control(["/usr/bin/rmdir", "--", str(group)])
        raise FixtureError("hosted cgroup does not support group termination")
    release_attempted = False
    status = None

    def ready():
        nonlocal release_attempted
        release_attempted = True
        starting()

    try:
        status = launch_gated(argv, layout, env, timeout, log, group, ready, limit)
    finally:
        if service and release_attempted:
            status = confirm_service_stop(service, service_cgroup, status)
            if status == 124:
                limit["expired"] = True
    return status


def manager_state(service, group):
    properties = ("LoadState", "ActiveState", "Job", "ControlGroup", "Result")
    query = [MANAGER, "--system", "--no-pager", "--all", "show",
             *(f"--property={key}" for key in properties), "--", service]
    status, output = control(query, capture=True)
    lines = output.decode("ascii").splitlines()
    fields = dict(line.split("=", 1) for line in lines)
    if (status != 0 or len(lines) != len(properties) or fields.keys() != set(properties)
            or fields["LoadState"] not in ("loaded", "not-found")
            or fields["ControlGroup"] not in ("", "/" + str(group.relative_to(CGROUP)))):
        raise FixtureError("hosted transient service state could not be verified")
    return fields


def service_stopped(fields):
    return fields["ActiveState"] in ("inactive", "failed") and not fields["Job"]


def confirm_service_stop(service, group, status):
    fields = manager_state(service, group)
    missing = fields["LoadState"] == "not-found"
    if missing and status != 0:
        # A successful --wait may be collected. An absent unit after an
        # interrupted or failed client may still have a start in flight.
        raise FixtureError("hosted transient service launch could not be resolved")
    result = fields["Result"]
    pending = not service_stopped(fields)
    if not missing and pending:
        require_control([MANAGER, "--system", "--no-pager", "--no-ask-password", "stop", "--", service],
                        seconds=SERVICE_STOP_CONTROL_SECONDS)
        fields = manager_state(service, group)
    if not service_stopped(fields):
        raise FixtureError("hosted transient service is still active")
    try:
        wait_empty(group)
    except FileNotFoundError:
        if group.exists():
            raise
    if fields["ActiveState"] == "failed":
        require_control([MANAGER, "--system", "--no-pager", "--no-ask-password", "reset-failed", "--", service])
    if pending and status == 0:
        raise FixtureError("hosted transient service client returned before the service stopped")
    return 124 if result == "timeout" else status
