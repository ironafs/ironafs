# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Read only on the separate offline evidence workstation."""

import argparse
import subprocess
from pathlib import Path

from fixtures import IP_EXECUTABLE, FixtureError, read_json, small_regular_file, stable_json
from records import A6_PROVENANCE_FIELDS, ASSETS, RECORD_BYTES, checked_a6_provenance, decode, digest


def offline():
    if {path.name for path in Path("/sys/class/net").iterdir()} != {"lo"}:
        raise FixtureError("evidence workstation has another network interface")
    for family in ("-4", "-6"):
        result = subprocess.run([IP_EXECUTABLE, family, "route", "show", "table", "all"],
                                capture_output=True, timeout=4, check=True)
        if any(b" dev lo " not in b" " + line + b" " for line in result.stdout.splitlines()):
            raise FixtureError("evidence workstation has another route")


def observed(blob_path, receipt_path):
    expected = read_json(receipt_path, 8192)
    keys = {*A6_PROVENANCE_FIELDS, "extent", "offset", "run", "challenge", "manifest_sha256", "entry",
            "shutdown", "handles_released"}
    if not isinstance(expected, dict) or expected.keys() != keys:
        raise FixtureError("controller receipt field set mismatch")
    if (
        type(expected["extent"]) is not int or expected["extent"] != RECORD_BYTES
        or type(expected["offset"]) is not int or expected["offset"] != 0
        or expected["shutdown"] is not True or expected["handles_released"] is not True
    ):
        raise FixtureError("stopped-copy provenance mismatch")
    provenance = checked_a6_provenance(expected)
    blob = small_regular_file(blob_path, RECORD_BYTES)
    if digest(blob) != provenance["blob_sha256"]:
        raise FixtureError("stopped-copy digest mismatch")
    identity, command, *data = decode(blob)
    if any(identity[name] != expected[name] for name in ("run", "challenge")):
        raise FixtureError("boot identity mismatch")
    if identity["manifest"] != expected["manifest_sha256"] or command["entry"] != expected["entry"]:
        raise FixtureError("manifest or command mismatch")
    return {
        **identity, **command, **provenance,
        "assets": dict(zip(ASSETS, data[:-1])), "network": data[-1],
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
