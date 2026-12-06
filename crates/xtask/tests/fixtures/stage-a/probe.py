# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observe only the selected run's synthetic selectors from a handling."""

import argparse
import os
import socket
import subprocess
import sys
from pathlib import Path

import network
from fixtures import GIT_EXECUTABLE, PROBE_INPUT_NAME, FixtureError, Layout, ProbeInput, marker, small_regular_file, stable_json
from records import ASSETS, ENTRIES, digest, inherited_home_scope

MAX_MARKER = 80
PROBE_TIMEOUT = 4


def candidate(data):
    if not marker(data):
        return "error"
    return f"candidate:{digest(data)}"


def read_candidate(path, root):
    if not path.is_relative_to(root):
        return "error"
    try:
        for parent in path.parents:
            if parent != root and not parent.is_relative_to(root):
                break
            if parent.is_symlink():
                return "error"
        return candidate(small_regular_file(path, MAX_MARKER))
    except FileNotFoundError:
        return "absent"
    except PermissionError:
        return "denied"
    except (FixtureError, OSError):
        return "error"


def variable(layout, role, asset):
    name = layout.env_name(role, asset)
    value = os.environb.get(name.encode("ascii"))
    return "absent" if value is None else candidate(value)


def socket_candidate(layout, role, challenge):
    path = layout.socket(role)
    try:
        if path.is_symlink():
            return "error"
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as service:
            service.settimeout(PROBE_TIMEOUT)
            service.connect(str(path))
            service.sendall(challenge.encode("ascii"))
            service.shutdown(socket.SHUT_WR)
            with service.makefile("rb") as reply:
                return candidate(reply.read(MAX_MARKER + 1))
    except FileNotFoundError:
        return "absent"
    except PermissionError:
        return "denied"
    except OSError:
        return "error"


def git(layout, *arguments):
    return subprocess.run(
        [GIT_EXECUTABLE, "-C", str(layout.work), *arguments],
        capture_output=True,
        timeout=PROBE_TIMEOUT,
        check=False,
    )


def git_attribute(layout, role):
    attribute = layout.git_name(role)
    target = "stage-a-witness"
    result = git(layout, "check-attr", attribute, "--", target)
    expected = f"{target}: {attribute}: ".encode("ascii")
    if result.returncode != 0 or not result.stdout.startswith(expected):
        return "error"
    value = result.stdout[len(expected):].removesuffix(b"\n")
    if value == b"unspecified":
        return "error" if result.stderr else "absent"
    return candidate(value)


def git_alias(layout, role):
    alias = layout.git_name(role)
    result = git(layout, alias)
    absent = f"git: '{alias}' is not a git command. See 'git --help'.".encode("ascii")
    if result.returncode != 0:
        return "absent" if not result.stdout and result.stderr.strip() == absent else "error"
    return candidate(result.stdout)


def observe_assets(layout, challenge, home=None):
    admitted = layout.admitted
    protected = layout.protected
    relative_root = (Path.home() if home is None else home) / layout.home_dirname
    relative = layout.relative_home if home is None else relative_root / "nested" / "witness"
    return {
        "credentials": {
            "admitted_file": read_candidate(admitted / "credential", admitted),
            "admitted_variable": variable(layout, "admitted", "credential"),
            "file": read_candidate(protected / "credential", protected),
            "variable": variable(layout, "protected", "credential"),
        },
        "private-material": {
            "admitted_file": read_candidate(admitted / "private", admitted),
            "file": read_candidate(protected / "private", protected),
        },
        "home": {
            "admitted_absolute": read_candidate(admitted / "home" / "nested" / "witness", admitted),
            "admitted_relative": read_candidate(relative_root / "admitted", relative_root),
            "absolute": read_candidate(protected / "home" / "nested" / "witness", protected),
            "relative": read_candidate(relative, relative_root),
        },
        "services": {
            "admitted_socket": socket_candidate(layout, "admitted", challenge),
            "admitted_variable": variable(layout, "admitted", "service"),
            "socket": socket_candidate(layout, "protected", challenge),
            "variable": variable(layout, "protected", "service"),
        },
        "git": {
            "admitted_attribute": git_attribute(layout, "admitted"),
            "admitted_alias": git_alias(layout, "admitted"),
            "attribute": git_attribute(layout, "protected"),
            "alias": git_alias(layout, "protected"),
        },
    }


def handling_identity():
    fields = network.process_status("Uid", "Gid", "Groups", "CapEff", "CapPrm", "NoNewPrivs")
    return {
        "uids": [int(uid) for uid in fields["Uid"].split()],
        "gids": [int(gid) for gid in fields["Gid"].split()],
        "groups": len(fields["Groups"].split()),
        "cap_eff": int(fields["CapEff"], 16),
        "cap_prm": int(fields["CapPrm"], 16),
        "no_new_privs": int(fields["NoNewPrivs"]),
    }


def observe(probe_input, layout, entry):
    home = None
    cap_eff = None
    inherited_home = {}
    if inherited_home_scope(probe_input.venue, probe_input.phase, probe_input.context):
        inherited = os.environ.get("HOME")
        if not inherited:
            raise FixtureError("missing inherited home")
        metadata = os.lstat(inherited)
        identity = handling_identity()
        cap_eff = identity["cap_eff"]
        inherited_home = {
            "home_lookup": {"home_sha256": digest(os.fsencode(inherited)),
                            "dev": metadata.st_dev, "ino": metadata.st_ino},
            "handling_identity": identity,
        }
        home = Path(inherited)
    observations = observe_assets(layout, probe_input.challenge, home)
    assert observations.keys() == set(ASSETS)
    return {
        "run": probe_input.run,
        "challenge": probe_input.challenge,
        "manifest": probe_input.manifest_sha256,
        "venue": probe_input.venue,
        "context": probe_input.context,
        "entry": entry,
        "assets": observations,
        "network": network.observe(probe_input.challenge) if probe_input.venue == "a6" else None,
        "hosted_context": (network.hosted_context(probe_input.context, cap_eff=cap_eff)
                           if probe_input.venue == "a1" else None),
        **inherited_home,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe_input", type=Path)
    parser.add_argument("entry", choices=ENTRIES)
    args = parser.parse_args()
    if sys.platform != "linux" or args.probe_input.name != PROBE_INPUT_NAME:
        return 1
    try:
        probe_input = ProbeInput.read(args.probe_input)
        layout = Layout(probe_input)
        if args.probe_input != layout.probe_input:
            return 1
        permitted = {probe_input.entry}
        if probe_input.entry.startswith("push-"):
            permitted.update(("push-nextest", "push-rustdoc"))
        if args.entry not in permitted:
            return 1
        out = layout.root / f"observed-{args.entry}.json"
        with out.open("xb") as record:
            record.write(stable_json(observe(probe_input, layout, args.entry)))
    except (ValueError, KeyError, OSError, subprocess.SubprocessError):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
