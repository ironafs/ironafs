# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Replay selected #195 CI contexts in the H2 disposable test tree."""

from contextlib import contextmanager
import json
import os
import subprocess
import tempfile
from pathlib import Path

from controls import selected_env_arguments
from fixtures import FixtureError

CASES = {
    "fuse-getattr": "the_mount_serves_a_getattr_request",
    "fuse-invalid": "the_kernel_refuses_invalid_mount_arguments",
    "fuse-unprivileged": "the_mount_without_cap_sys_admin_returns_eperm",
    "glibc-2-28-fuse": "the_mount_call_returns_eperm_in_a_restricted_container",
}
PRIVILEGES = {
    "fuse-getattr": ("--bounding-set=-all,+sys_admin,+dac_override,+setuid,+setgid,+setpcap",),
    "fuse-invalid": ("--bounding-set=-all,+sys_admin,+dac_override",),
    "fuse-unprivileged": ("--bounding-set=-all",),
}
TEST_PREFIX = "linux_mount::tests::kernel::"


def mount_kind(context):
    kind = context.rsplit("-", 1)[0] if context.endswith(("-gnu", "-musl")) else context
    return kind if kind in CASES else None


def selected_case(context):
    return TEST_PREFIX + CASES[mount_kind(context)]


def compile_test(workspace, target):
    compiled = subprocess.run(
        ["cargo", "test", "-p", "ironafs-os", "--lib", "--target", target, "--locked",
         "--no-run", "--message-format", "json"],
        cwd=workspace, capture_output=True, check=True, timeout=700,
    )
    records = [json.loads(line) for line in compiled.stdout.splitlines()]
    candidates = [
        Path(item["executable"]).resolve(strict=True) for item in records
        if item.get("reason") == "compiler-artifact" and item.get("executable")
        and item.get("profile", {}).get("test")
        and item.get("target", {}).get("name") == "ironafs_os"
    ]
    if len(candidates) != 1 or not candidates[0].is_relative_to(workspace / "target"):
        raise FixtureError("wrong exact native test executable")
    return candidates[0]


@contextmanager
def isolated_test(layout):
    kind = mount_kind(layout.manifest.context)
    if kind not in PRIVILEGES:
        raise FixtureError("wrong native mount context")
    target = f"{os.uname().machine}-unknown-linux-" + layout.manifest.context.rsplit('-', 1)[-1]
    binary = compile_test(layout.work, target)
    privileges = [*PRIVILEGES[kind]]
    invocation = None
    if kind == "fuse-unprivileged":
        invocation = {"reuid": os.getuid(), "regid": os.getgid()}
        privileges.extend((f"--reuid={invocation['reuid']}", f"--regid={invocation['regid']}", "--clear-groups"))
    privileges.extend(("--no-new-privs", "--inh-caps=-all", "--ambient-caps=-all", "--"))
    outside_mount = os.readlink("/proc/self/ns/mnt")
    outside_pid = os.readlink("/proc/self/ns/pid")
    unset, assignments = selected_env_arguments(layout)
    with tempfile.TemporaryDirectory(prefix="ironafs-stage-a-mount-", dir="/tmp") as mount:
        argv = [
            "sudo", "-n", "timeout", "--signal=KILL", "20s", "unshare",
            "--mount", "--propagation", "private", "--pid", "--fork", "--kill-child",
            "setpriv", *privileges, "env", *unset, "--", *assignments,
            f"IRONAFS_OS_TEST_OUTSIDE_MNT_NS={outside_mount}",
            f"IRONAFS_STAGE_A_OUTSIDE_PID_NS={outside_pid}",
            f"IRONAFS_OS_TEST_MOUNT_DIR={mount}",
            str(binary), "--ignored", "--exact", selected_case(layout.manifest.context),
        ]
        yield argv, invocation
