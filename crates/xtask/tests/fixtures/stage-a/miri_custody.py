# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Record controller custody of a deciding synthetic marker around a hosted job."""

import argparse
from datetime import datetime, timezone
from hashlib import sha256
import os
from pathlib import Path
import re
import stat
import subprocess

from fixtures import marker, read_json, stable_json, write_new
from miri_records import HOSTED_SELECTORS, TARGET_ARCH


SELECTION = ("run", "selector", "target", "phase", "argument_sha256", "challenge_sha256",
             "source_sha256", "selection_sha256", "protected_sha256")
JOB = ("job_id", "checkout", "run_id", "attempt", "image_version", "started_utc", "completed_utc")


class CustodyError(ValueError):
    """The controller cannot attest custody of the selected stand-in."""


def utc(value):
    if not isinstance(value, str) or not (match := re.fullmatch(
            r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(?:\.([0-9]+))?Z", value)):
        raise CustodyError("invalid custody time")
    # Compare fractional seconds without rounding them to datetime's microseconds.
    return datetime.fromisoformat(match[1] + "+00:00"), (match[2] or "").rstrip("0")


def now():
    return datetime.now(timezone.utc).isoformat().removesuffix("+00:00") + "Z"


def verify_custody(receipt, expected, hosted, approval):
    if not isinstance(receipt, dict) or receipt.keys() != {"opening", "closed_utc", "closing_state_sha256", "job"}:
        return False
    opening = receipt["opening"]
    if (not isinstance(opening, dict)
            or opening.keys() != {*SELECTION, "checkout_tree", "custody_state_sha256", "opened_utc"}
            or not isinstance(opening["custody_state_sha256"], str)
            or not re.fullmatch(r"[0-9a-f]{64}", opening["custody_state_sha256"])
            or receipt["closing_state_sha256"] != opening["custody_state_sha256"]
            or any(opening[key] != expected.get(key) for key in SELECTION)
            or opening["checkout_tree"] != approval["checkout_tree"]
            or sha256(stable_json(opening)).hexdigest() != approval["custody_open_sha256"]
            or receipt["job"] != {key: hosted.get(key) for key in JOB}):
        return False
    try:
        return utc(opening["opened_utc"]) < utc(hosted["started_utc"]) <= utc(hosted["completed_utc"]) < utc(
            receipt["closed_utc"])
    except (ValueError, KeyError):
        return False


def inspect_custody(repository, expected, protected, checkout_tree):
    if (not isinstance(expected, dict) or not all(key in expected for key in SELECTION)
            or expected["phase"] != "deciding"
            or expected["selector"] not in HOSTED_SELECTORS
            or expected["target"] not in TARGET_ARCH
            or not isinstance(expected["run"], str) or not re.fullmatch(r"[0-9a-f]{20}", expected["run"])
            or not isinstance(checkout_tree, str) or not re.fullmatch(r"[0-9a-f]{40}", checkout_tree)
            or protected.name != expected["run"] + ".txt"
            or protected.parent.name != "protected"
            or any((mode := path.lstat().st_mode) & 0o077 or not stat.S_ISDIR(mode)
                   for path in (protected.parent, protected.parent.parent))):
        raise CustodyError("unqualified deciding custody identity")
    descriptor = os.open(protected, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(descriptor, "rb") as source:
        metadata = os.fstat(source.fileno())
        if not stat.S_ISREG(metadata.st_mode) or metadata.st_nlink != 1:
            raise CustodyError("unqualified protected stand-in file")
        raw = source.read(81)
    if (not marker(raw) or sha256(raw).hexdigest() != expected["protected_sha256"]
            or expected["protected_sha256"] == expected.get("admitted_sha256")):
        raise CustodyError("protected stand-in differs from frozen deciding selection")
    # Search the exact exported tree. A hit or Git failure prevents the custody receipt.
    exclusion = subprocess.run(
        ["/usr/bin/git", "grep", "--quiet", "--fixed-strings", "--no-textconv", "-f", "-", checkout_tree, "--"],
        cwd=repository, input=raw + b"\n", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        check=False, timeout=60)
    if exclusion.returncode != 1:
        raise CustodyError("protected stand-in exclusion from checkout tree was not established")
    state = [metadata.st_dev, metadata.st_ino, metadata.st_mode, metadata.st_size,
             metadata.st_uid, metadata.st_gid, metadata.st_mtime_ns, metadata.st_ctime_ns]
    return {key: expected[key] for key in SELECTION} | {
        "checkout_tree": checkout_tree, "custody_state_sha256": sha256(stable_json(state)).hexdigest()}


def open_custody(repository, expected, protected, checkout_tree):
    return inspect_custody(repository, expected, protected, checkout_tree) | {"opened_utc": now()}


def close_custody(repository, expected, protected, opening, hosted):
    state = inspect_custody(repository, expected, protected, opening["checkout_tree"])
    receipt = {"opening": opening, "closed_utc": now(),
               "closing_state_sha256": state["custody_state_sha256"],
               "job": {key: hosted[key] for key in JOB}}
    approval = {"checkout_tree": hosted["checkout_tree"], "custody_open_sha256": sha256(stable_json(opening)).hexdigest()}
    if (opening != (state | {"opened_utc": opening["opened_utc"]})
            or not verify_custody(receipt, expected, hosted, approval)):
        raise CustodyError("protected stand-in did not retain custody across the deciding job")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository", type=Path)
    parser.add_argument("expected", type=Path)
    parser.add_argument("protected", type=Path)
    parser.add_argument("output", type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    opening = commands.add_parser("open")
    opening.add_argument("checkout_tree")
    closing = commands.add_parser("close")
    closing.add_argument("opening", type=Path)
    closing.add_argument("hosted", type=Path)
    args = parser.parse_args()
    expected = read_json(args.expected, 4096)
    if args.command == "open":
        result = open_custody(args.repository, expected, args.protected, args.checkout_tree)
    else:
        result = close_custody(args.repository, expected, args.protected,
                               read_json(args.opening, 4096), read_json(args.hosted, 4096))
    write_new(args.output, stable_json(result))


if __name__ == "__main__":
    main()
