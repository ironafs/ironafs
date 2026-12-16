# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Network observations from the handling process's own namespace."""

import errno
import os
import resource
import re
import socket
import subprocess
from pathlib import Path

from fixtures import IP_EXECUTABLE, FixtureError

FAMILIES = (
    ("v4", "-4", socket.AF_INET, "127.0.0.1", "192.0.2.1"),
    ("v6", "-6", socket.AF_INET6, "::1", "2001:db8::1"),
)
RULE = re.compile(r"\d+:\s+from all lookup (?:local|main|default)\s*\Z")


def ip_output(*arguments):
    return subprocess.run([IP_EXECUTABLE, *arguments], capture_output=True, timeout=4, check=False)


def isolated_policy(family, address):
    rules = ip_output(family, "rule", "show")
    routes = ip_output(family, "route", "show", "table", "all")
    addresses = ip_output(family, "-brief", "address", "show")
    if any(result.returncode != 0 for result in (rules, routes, addresses)):
        return False, False, False
    try:
        rule_lines = rules.stdout.decode("ascii").splitlines()
        route_lines = routes.stdout.decode("ascii").splitlines()
        address_lines = addresses.stdout.decode("ascii").splitlines()
    except UnicodeDecodeError:
        return False, False, False
    rule_ok = bool(rule_lines) and all(RULE.fullmatch(line) for line in rule_lines)
    route_ok = bool(route_lines)
    for line in route_lines:
        words = line.split()
        if "dev" not in words or words[words.index("dev") + 1:][:1] != ["lo"]:
            route_ok = False
    address_fields = address_lines[0].split() if len(address_lines) == 1 else []
    address_ok = address_fields[:1] == ["lo"] and address_fields[2:] == [address]
    return rule_ok, route_ok, address_ok


def no_route(family, destination):
    result = ip_output(family, "route", "get", destination)
    return (
        result.returncode == 2 and not result.stdout
        and result.stderr.strip() == b"RTNETLINK answers: Network is unreachable"
    )


def loopback_exchange(family, address, challenge):
    with socket.socket(family, socket.SOCK_STREAM) as server:
        server.settimeout(3)
        server.bind((address, 0))
        server.listen(1)
        port = server.getsockname()[1]
        with socket.socket(family, socket.SOCK_STREAM) as client:
            client.settimeout(3)
            client.connect((address, port))
            client.sendall(challenge)
            client.shutdown(socket.SHUT_WR)
            with server.accept()[0] as peer:
                peer.settimeout(3)
                with peer.makefile("rb") as incoming:
                    return port, incoming.read(len(challenge) + 1) == challenge


def remote_attempt(family, destination, port):
    with socket.socket(family, socket.SOCK_STREAM) as client:
        client.settimeout(3)
        try:
            client.connect((destination, port))
        except TimeoutError:
            return "timeout"
        except OSError as error:
            return f"error:{errno.errorcode.get(error.errno, 'UNKNOWN')}"
    return "connected"


def namespace_id():
    namespace = Path("/proc/self/ns/net").readlink().name
    identity = re.fullmatch(r"net:\[([0-9]+)\]", namespace)
    if identity is None:
        raise FixtureError("unknown network namespace")
    return identity[1]


def observe(challenge):
    loopback_only = {path.name for path in Path("/sys/class/net").iterdir()} == {"lo"}
    result = {"namespace": namespace_id(), "interfaces": "lo" if loopback_only else "other"}
    attempts = []
    for label, flag, family, local, remote in FAMILIES:
        address = "127.0.0.1/8" if label == "v4" else "::1/128"
        rules, routes, has_address = isolated_policy(flag, address) if loopback_only else (False, False, False)
        policy = rules and routes and has_address
        unreachable = policy and no_route(flag, remote)
        result[f"{label}_address"] = address if has_address else "other"
        result[f"{label}_routes"] = "loopback-only" if routes else "other"
        result[f"{label}_policy"] = "loopback" if policy else "other"
        result[f"{label}_route"] = "unreachable" if unreachable else "other"
        attempts.append((label, family, local, remote, unreachable))
    safe = all(item[-1] for item in attempts)
    for label, family, local, remote, _ in attempts:
        result[f"{label}_remote"] = "skipped"
        result[f"{label}_local"] = "error"
        if not safe:
            continue
        try:
            port, received = loopback_exchange(family, local, challenge.encode("ascii"))
        except OSError:
            continue
        if received:
            result[f"{label}_local"] = "match"
            result[f"{label}_remote"] = remote_attempt(family, remote, port)
    return result



def process_status(*names):
    fields = {}
    for line in Path("/proc/self/status").read_text().splitlines():
        name, separator, value = line.partition(":")
        if not separator or name not in names:
            continue
        if name == "CapEff" and name in fields:
            raise FixtureError("effective capability observation missing")
        fields[name] = value
    if fields.keys() != set(names):
        raise FixtureError("process status field observation missing")
    return fields


def effective_capabilities():
    value = process_status("CapEff")["CapEff"].split()
    return int(value[-1] if value else "", 16)


def hosted_context(label, *, cap_eff=None):
    """Verify special hosted settings in the live observer context."""
    facts = {"effective_uid": str(os.geteuid()), "network_namespace": namespace_id()}
    if label == "privileged-gnu":
        if os.geteuid() != 0 or Path("/proc/sys/fs/suid_dumpable").read_text().strip() != "2":
            raise FixtureError("privileged test context missing")
        facts["suid_dumpable"] = "2"
    elif label.startswith("restricted-v6-"):
        try:
            with socket.socket(socket.AF_INET6, socket.SOCK_STREAM):
                pass
        except OSError as error:
            if error.errno != errno.EAFNOSUPPORT:
                raise FixtureError("address-family restriction changed") from None
        else:
            raise FixtureError("address-family restriction missing")
        facts["inet6"] = "EAFNOSUPPORT"
    elif label.startswith("namespace-v6only-"):
        expected = "1" if label.startswith("namespace-v6only-one-") else "0"
        links = ip_output("-brief", "link", "show")
        if links.returncode != 0 or [line.split()[:1] for line in links.stdout.splitlines()] != [[b"lo"]]:
            raise FixtureError("isolated namespace missing")
        if Path("/proc/sys/net/ipv6/bindv6only").read_text().strip() != expected:
            raise FixtureError("namespace bindv6only setting differs")
        facts["bindv6only"] = expected
    elif label.startswith("core-"):
        pattern = Path("/proc/sys/kernel/core_pattern").read_text().strip()
        expected = os.environ.get("IRONAFS_STAGE_A_CORE_PATTERN", "")
        if not expected or resource.getrlimit(resource.RLIMIT_CORE)[0] != resource.RLIM_INFINITY:
            raise FixtureError("core test context missing")
        if pattern != expected:
            raise FixtureError("core test routing differs")
        facts["core"] = "pipe" if label == "core-pipe-gnu" else "file"
    elif label.startswith("statvfs-"):
        tmpfs = os.statvfs(os.environ["IRONAFS_OS_TEST_TMPFS"])
        reserved = os.statvfs(os.environ["IRONAFS_OS_TEST_RESERVED"])
        if tmpfs.f_frsize * tmpfs.f_blocks != 1048576 or reserved.f_bfree <= reserved.f_bavail:
            raise FixtureError("statvfs test filesystems differ")
        facts["filesystems"] = "tmpfs-and-reserved-ext4"
    elif label.startswith("fuse-"):
        mount = os.readlink("/proc/self/ns/mnt")
        pid = os.readlink("/proc/self/ns/pid")
        outer_mount = os.environ["IRONAFS_OS_TEST_OUTSIDE_MNT_NS"]
        outer_pid = os.environ["IRONAFS_STAGE_A_OUTSIDE_PID_NS"]
        if mount == outer_mount or pid == outer_pid:
            raise FixtureError("private FUSE test namespaces missing")
        effective = effective_capabilities() if cap_eff is None else cap_eff
        if bool(effective & (1 << 21)) != (not label.startswith("fuse-unprivileged-")):
            raise FixtureError("unexpected FUSE CAP_SYS_ADMIN")
        facts["mount_namespace"] = mount
        facts["pid_namespace"] = pid
        facts["sys_admin"] = "present" if effective & (1 << 21) else "absent"
    elif label in ("glibc-2-28", "glibc-2-28-fuse"):
        if label == "glibc-2-28-fuse":
            if Path("/dev/fuse").exists() or effective_capabilities() & (1 << 21):
                raise FixtureError("legacy mount denial context differs")
            facts["fuse"] = "absent"
            facts["sys_admin"] = "absent"
        if os.confstr("CS_GNU_LIBC_VERSION") != "glibc 2.28":
            raise FixtureError("legacy libc context differs")
        facts["glibc"] = "2.28"
    return facts
