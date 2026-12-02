# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Read only on the separate offline evidence workstation."""

import argparse
from datetime import datetime
import subprocess
from pathlib import Path

from fixtures import FixtureError, match, read_json, small_regular_file, stable_json
from records import ASSETS, RECORD_BYTES, SHA, decode, digest


def offline():
    if {path.name for path in Path("/sys/class/net").iterdir()} != {"lo"}:
        raise FixtureError("evidence workstation has another network interface")
    for family in ("-4", "-6"):
        result = subprocess.run(["ip", family, "route", "show", "table", "all"],
                                capture_output=True, timeout=4, check=True)
        if any(b" dev lo " not in b" " + line + b" " for line in result.stdout.splitlines()):
            raise FixtureError("evidence workstation has another route")


def observed(blob_path, receipt_path):
    expected = read_json(receipt_path, 8192)
    keys = {"blob_sha256", "extent", "offset", "run", "challenge", "manifest_sha256", "entry",
            "definition_sha256", "input_sha256", "shutdown", "handles_released",
            "started_utc", "finished_utc", "initiator", "operator"}
    if not isinstance(expected, dict) or expected.keys() != keys:
        raise FixtureError("controller receipt field set mismatch")
    if (
        expected["extent"] != RECORD_BYTES or expected["offset"] != 0
        or expected["shutdown"] is not True or expected["handles_released"] is not True
        or not all(match(expected[key], SHA) for key in ("blob_sha256", "definition_sha256", "input_sha256"))
    ):
        raise FixtureError("stopped-copy provenance mismatch")
    start = datetime.fromisoformat(expected["started_utc"])
    stop = datetime.fromisoformat(expected["finished_utc"])
    if (start.utcoffset() is None or stop.utcoffset() is None or start > stop
            or expected["initiator"] != "controller" or expected["operator"] != "controller"):
        raise FixtureError("stopped-copy timeline or operator mismatch")
    blob = small_regular_file(blob_path, RECORD_BYTES)
    if digest(blob) != expected["blob_sha256"]:
        raise FixtureError("stopped-copy digest mismatch")
    identity, command, *data = decode(blob)
    if any(identity[name] != expected[name] for name in ("run", "challenge")):
        raise FixtureError("boot identity mismatch")
    if identity["manifest"] != expected["manifest_sha256"] or command["entry"] != expected["entry"]:
        raise FixtureError("manifest or command mismatch")
    return {
        **identity, **command,
        "assets": dict(zip(ASSETS, data[:-1])), "network": data[-1],
        "blob_sha256": expected["blob_sha256"], "definition_sha256": expected["definition_sha256"],
        "input_sha256": expected["input_sha256"],
        "started_utc": expected["started_utc"], "finished_utc": expected["finished_utc"],
        "initiator": expected["initiator"], "operator": expected["operator"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("blob", type=Path)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    try:
        offline()
        result = observed(args.blob, args.receipt)
    except (ValueError, KeyError, OSError, subprocess.SubprocessError):
        raise SystemExit("STAGE_A_INVALID=stopped-copy") from None
    print(stable_json(result).decode("ascii"), end="")


if __name__ == "__main__":
    main()
