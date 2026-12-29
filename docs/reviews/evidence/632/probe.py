#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Measure read interest on a disposable Linux FUSE mount."""

import contextlib
import ctypes
import errno
import itertools
import json
import os
from pathlib import Path
import platform
import queue
import select
import signal
import socket
import stat
import struct
import subprocess
import sys
import tempfile
import threading
import time

MARKER = Path("/run/ironafs-632-throwaway")
ACK = b"ironafs-632 disposable runner\n"
MOMENTS = ("idle", "pending", "withdrawn", "unmount", "abort")
COMPANIONS = ("alone", "udp", "pipe", "both")
LOOKUP_NAME = "probe-lookup"
TIMEOUT_MS = 25
STATE_SECONDS = 2
CASE_SECONDS = 12
POLL_FLAGS = ("POLLIN", "POLLPRI", "POLLOUT", "POLLERR", "POLLHUP", "POLLNVAL")
END_ERRNOS = {errno.ENODEV, errno.ENOTCONN, errno.ECONNABORTED, errno.EIO}

# Protocol facts from register E70/E71/E73 and fuse-codec §§5.1, 5.3, 5.5.
HEADER = struct.Struct("=IIQQIIII")
REPLY = struct.Struct("=IiQ")
INIT_OUT = struct.Struct("=IIIIHHII36x")
INIT = 26
LOOKUP = 1
DESTROY = 38
BUFFER_SIZE = 65536


def decode_request(frame):
    if len(frame) < HEADER.size:
        raise ValueError("short request header")
    length, opcode, unique, *_ = HEADER.unpack_from(frame)
    if length != len(frame):
        raise ValueError("request length mismatch")
    return opcode, unique, frame[HEADER.size:]


def reply(unique, error=0, body=b""):
    return REPLY.pack(REPLY.size + len(body), -error, unique) + body


def init_reply(frame):
    opcode, unique, body = decode_request(frame)
    if opcode != INIT or len(body) not in (16, 64):
        raise ValueError("expected a major-7 INIT offer")
    major, minor = struct.unpack_from("=II", body)
    if major != 7 or minor < 23:
        raise ValueError(f"unsupported offer {major}.{minor}")
    return reply(unique, body=INIT_OUT.pack(7, 23, 0, 0, 0, 0, 4096, 1))


def describe_events(roles, events):
    by_fd = dict(events)
    return {
        role: {
            "mask": by_fd.get(fd, 0),
            "flags": [name for name in POLL_FLAGS
                      if by_fd.get(fd, 0) & getattr(select, name, 0)],
        }
        for role, fd in roles.items()
    }


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def guard():
    require(sys.platform == "linux", "Linux is required")
    require(os.geteuid() == 0, "run as root on a disposable runner")
    fd = os.open(MARKER, os.O_RDONLY | os.O_CLOEXEC | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and info.st_uid == 0
                and info.st_mode & 0o077 == 0, "marker must be a root-only regular file")
        require(os.read(fd, len(ACK) + 1) == ACK, "unexpected disposable-runner marker")
    finally:
        os.close(fd)


def runner_metadata():
    runner = os.uname()
    record = {"machine": runner.machine, "kernel": runner.release, "os_release": None}
    try:
        record["os_release"] = platform.freedesktop_os_release().get("PRETTY_NAME")
    except OSError as error:
        record["os_release_error"] = str(error)
    return record


class RunnerBusy(RuntimeError):
    """The runner has an unrelated FUSE connection."""


def require_empty_controls(controls):
    if any(controls.iterdir()):
        raise RunnerBusy("runner refused: another FUSE connection exists; use a fresh runner")


def observe(roles, timeout_ms=TIMEOUT_MS):
    wait = select.poll()
    for fd in roles.values():
        wait.register(fd, select.POLLIN)
    start = time.monotonic_ns()
    events = wait.poll(timeout_ms)
    return {
        "requested_ms": timeout_ms,
        "elapsed_ns": time.monotonic_ns() - start,
        "reported_descriptors": len(events),
        "roles": describe_events(roles, events),
    }


def await_state(predicate, description):
    end = time.monotonic() + STATE_SECONDS
    while not predicate():
        require(time.monotonic() < end, description)
        time.sleep(0.005)


@contextlib.contextmanager
def companions(kind):
    roles = {}
    with contextlib.ExitStack() as closing:
        if kind in ("udp", "both"):
            receiver = closing.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
            sender = closing.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
            receiver.bind(("127.0.0.1", 0))
            sender.sendto(b"x", receiver.getsockname())
            roles["udp"] = receiver.fileno()
        if kind in ("pipe", "both"):
            read_fd, write_fd = os.pipe2(os.O_NONBLOCK | os.O_CLOEXEC)
            closing.callback(os.close, read_fd)
            closing.callback(os.close, write_fd)
            os.write(write_fd, b"x")
            roles["pipe"] = read_fd
        yield roles


class Mounts:
    # Linux mount namespace and mount(2)/umount2(2) flags.
    CLONE_NEWNS = 0x00020000
    MS_RDONLY = 1
    MS_NOSUID = 2
    MS_NODEV = 4
    MS_NOEXEC = 8
    MS_REC = 1 << 14
    MS_PRIVATE = 1 << 18
    MNT_DETACH = 2

    def __init__(self):
        libc = ctypes.CDLL(None, use_errno=True)
        self._unshare = libc.unshare
        self._unshare.argtypes = [ctypes.c_int]
        self._mount = libc.mount
        self._mount.argtypes = [
            ctypes.c_char_p, ctypes.c_char_p, ctypes.c_char_p,
            ctypes.c_ulong, ctypes.c_char_p,
        ]
        self._unmount = libc.umount2
        self._unmount.argtypes = [ctypes.c_char_p, ctypes.c_int]
        self.checked(self._unshare, self.CLONE_NEWNS)
        self.checked(self._mount, None, b"/", None, self.MS_REC | self.MS_PRIVATE, None)

    @staticmethod
    def checked(call, *args):
        if call(*args) != 0:
            error = ctypes.get_errno()
            raise OSError(error, f"{call.__name__}: {os.strerror(error)}")

    def mount(self, kind, path, flags=0, options=None):
        self.checked(self._mount, kind, os.fsencode(path), kind, flags, options)

    def unmount(self, path, flags=0):
        self.checked(self._unmount, os.fsencode(path), flags)


def read_now(fd):
    """Use nonblocking mode for diagnostic reads, then restore the poll mode."""
    blocking = os.get_blocking(fd)
    if blocking:
        os.set_blocking(fd, False)
    try:
        data = os.read(fd, BUFFER_SIZE)
        return data, {"bytes": len(data)}
    except OSError as error:
        return None, {"errno": error.errno, "name": errno.errorcode.get(error.errno)}
    finally:
        if blocking:
            os.set_blocking(fd, True)


def write_frame(fd, frame):
    require(os.write(fd, frame) == len(frame), "short device write")


def initialize(fd):
    def receive_init():
        data, outcome = read_now(fd)
        if outcome.get("errno") == errno.EAGAIN:
            return False
        require(data is not None, f"INIT read: {outcome}")
        write_frame(fd, init_reply(data))
        return True

    await_state(receive_init, "INIT did not arrive")


@contextlib.contextmanager
def lookup(mountpoint):
    code = (
        "import os, sys\n"
        "try:\n"
        "    os.stat(sys.argv[1])\n"
        "except FileNotFoundError:\n"
        "    sys.exit(0)\n"
        "sys.exit(3)\n"
    )
    child = subprocess.Popen([sys.executable, "-c", code, mountpoint / LOOKUP_NAME])
    try:
        yield child
    finally:
        if child.poll() is None:
            child.kill()
            child.wait(timeout=STATE_SECONDS)


def waiting(control):
    return int((control / "waiting").read_text(encoding="ascii").strip())


def ordinary_unmount(fd, mounts, mountpoint, evidence):
    result = queue.Queue()

    def unmount():
        try:
            mounts.unmount(mountpoint)
        except OSError as error:
            result.put(error)
        else:
            result.put(None)

    threading.Thread(target=unmount, daemon=True).start()
    end = time.monotonic() + STATE_SECONDS
    while True:
        try:
            outcome = result.get(timeout=0.005)
        except queue.Empty:
            require(time.monotonic() < end, "ordinary unmount did not return")
        else:
            if outcome is not None:
                raise outcome
            return

        # If the kernel requests DESTROY during teardown, settle that frame.
        data, _ = read_now(fd)
        if data:
            opcode, unique, body = decode_request(data)
            require(opcode == DESTROY and not body, "unexpected request during unmount")
            write_frame(fd, reply(unique))
            evidence["destroy_answered"] = True


def test_request(fd, mountpoint, control, moment, snapshot, evidence):
    with lookup(mountpoint) as child:
        await_state(lambda: waiting(control) == 1, "no single outstanding lookup")
        require(child.poll() is None, "lookup exited before the report")
        evidence["waiting_before"] = waiting(control)
        if moment == "pending":
            evidence["poll"] = snapshot()
            data, evidence["read"] = read_now(fd)
            require(data is not None, "could not read the pending lookup")
            opcode, unique, body = decode_request(data)
            require(opcode == LOOKUP and body == LOOKUP_NAME.encode("ascii") + b"\0",
                    "pending request did not match the single lookup")
            write_frame(fd, reply(unique, errno.ENOENT))
            require(child.wait(timeout=STATE_SECONDS) == 0, "lookup did not receive ENOENT")
            return

        before = snapshot()
        evidence["before_withdrawal"] = before
        require(before["roles"]["fuse"]["mask"] & select.POLLIN,
                "lookup was never reported readable")
        child.kill()
        evidence["lookup_exit"] = child.wait(timeout=STATE_SECONDS)
        require(evidence["lookup_exit"] == -signal.SIGKILL, "lookup was not killed")
        await_state(lambda: waiting(control) == 0, "lookup did not leave the queue")
        evidence["waiting_after"] = waiting(control)
        evidence["poll"] = snapshot()
        _, evidence["read"] = read_now(fd)
        require(evidence["read"].get("errno") == errno.EAGAIN,
                "withdrawal was not corroborated by an empty live device")


def measure(fd, mounts, mountpoint, control, moment, kind, blocking, evidence):
    initialize(fd)
    await_state(lambda: waiting(control) == 0, "connection did not become quiet after INIT")

    with companions(kind) as ready:
        roles = {"fuse": fd, **ready}
        for role, ready_fd in ready.items():
            observed = observe({role: ready_fd}, timeout_ms=1000)
            require(observed["roles"][role]["mask"] & select.POLLIN, f"{role} not seeded")

        def snapshot():
            require(os.get_blocking(fd) == blocking, "wrong device mode at poll")
            return observe(roles)

        if moment in ("pending", "withdrawn"):
            test_request(fd, mountpoint, control, moment, snapshot, evidence)
        elif moment == "idle":
            _, before = read_now(fd)
            require(before.get("errno") == errno.EAGAIN, f"device not quiet: {before}")
            evidence["poll"] = snapshot()
            _, evidence["read"] = read_now(fd)
            require(evidence["read"].get("errno") == errno.EAGAIN
                    and waiting(control) == 0, "connection ceased to be quiet")
        else:
            if moment == "unmount":
                ordinary_unmount(fd, mounts, mountpoint, evidence)
            else:
                require((control / "abort").write_bytes(b"1\n") == 2, "short abort write")
            evidence["end_action_completed"] = True
            evidence["poll"] = snapshot()
            _, evidence["read"] = read_now(fd)
            require(evidence["read"].get("errno") in END_ERRNOS
                    or evidence["read"].get("bytes") == 0,
                    "connection end was not corroborated by the diagnostic read")

        for role in ready:
            require(evidence["poll"]["roles"][role]["mask"] & select.POLLIN,
                    f"mixed call did not report readable {role}")
            if moment == "withdrawn":
                require(evidence["before_withdrawal"]["roles"][role]["mask"] & select.POLLIN,
                        f"pre-withdrawal call did not report readable {role}")


def base_record(mode, kind, moment):
    return {"mode": mode, "companions": kind, "moment": moment, "reached": False}


def run_case(directory, mode, kind, moment):
    evidence = base_record(mode, kind, moment)
    try:
        guard()
        mounts = Mounts()
        mountpoint = directory / "mount"
        controls = directory / "controls"
        mountpoint.mkdir()
        controls.mkdir()
        with contextlib.ExitStack() as closing:
            mounts.mount(b"fusectl", controls)
            closing.callback(mounts.unmount, controls, Mounts.MNT_DETACH)
            require_empty_controls(controls)
            blocking = mode == "blocking"
            flags = os.O_RDWR | os.O_CLOEXEC | (0 if blocking else os.O_NONBLOCK)
            fd = os.open("/dev/fuse", flags)
            mounted = False
            try:
                options = f"fd={fd},rootmode=40000,user_id=0,group_id=0".encode("ascii")
                flags = Mounts.MS_RDONLY | Mounts.MS_NOSUID | Mounts.MS_NODEV | Mounts.MS_NOEXEC
                mounts.mount(b"fuse", mountpoint, flags, options)
                mounted = True
                entries = list(controls.iterdir())
                if len(entries) > 1:
                    raise RunnerBusy("runner refused: another FUSE connection appeared during setup")
                require(len(entries) == 1 and entries[0].name.isdecimal(),
                        "could not identify the probe's sole FUSE connection")
                measure(fd, mounts, mountpoint, entries[0], moment, kind, blocking, evidence)
            finally:
                os.close(fd)
                unmounted = moment == "unmount" and evidence.get("end_action_completed")
                if mounted and not unmounted:
                    mounts.unmount(mountpoint, Mounts.MNT_DETACH)
    except RunnerBusy as error:
        evidence["runner_refused"] = True
        evidence["error"] = str(error)
    except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as error:
        evidence["error"] = str(error)
    else:
        evidence["reached"] = True
    return evidence


def run_matrix():
    guard()
    print(json.dumps(runner_metadata()), flush=True)
    success = True
    matrix = itertools.product(("blocking", "nonblocking"), COMPANIONS, MOMENTS)
    for mode, kind, moment in matrix:
        with tempfile.TemporaryDirectory(prefix="ironafs-632-") as directory:
            with tempfile.TemporaryFile(mode="w+", encoding="utf-8") as output:
                worker = subprocess.Popen(
                    [sys.executable, __file__, "--case", directory, mode, kind, moment],
                    stdout=output, stderr=output, start_new_session=True,
                )
                evidence = base_record(mode, kind, moment)
                try:
                    status = worker.wait(timeout=CASE_SECONDS)
                    output.seek(0)
                    line = output.read()
                    if status == 0:
                        evidence = json.loads(line)
                    else:
                        evidence["error"] = f"worker exit {status}: {line.strip()}"
                except subprocess.TimeoutExpired:
                    with contextlib.suppress(ProcessLookupError):
                        os.killpg(worker.pid, signal.SIGKILL)
                    evidence["error"] = "worker exceeded the case deadline"
                    try:
                        worker.wait(timeout=STATE_SECONDS)
                    except subprocess.TimeoutExpired:
                        evidence["error"] += "; worker still in kernel after SIGKILL"
                        print(json.dumps(evidence), flush=True)
                        return 1
                except ValueError as error:
                    evidence["error"] = f"worker result: {error}"
                success &= evidence["reached"] and "error" not in evidence
                print(json.dumps(evidence), flush=True)
                if evidence.get("runner_refused"):
                    return 1
    return 0 if success else 1


def main(args):
    try:
        if not args:
            return run_matrix()
        if len(args) == 5 and args[0] == "--case":
            _, directory, mode, kind, moment = args
            require(mode in ("blocking", "nonblocking") and kind in COMPANIONS
                    and moment in MOMENTS, "unknown case")
            print(json.dumps(run_case(Path(directory), mode, kind, moment)), flush=True)
            return 0
        raise RuntimeError("run without arguments to measure the full matrix")
    except (OSError, RuntimeError) as error:
        print(f"probe refused: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
