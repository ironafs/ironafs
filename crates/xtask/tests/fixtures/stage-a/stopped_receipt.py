# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Tie the independently retained input manifest to the host copy receipt."""

import argparse
from datetime import datetime
from pathlib import Path

from fixtures import FixtureError, Manifest, match, small_regular_file, stable_json
from records import SHA

FIELDS = {
    "mode", "input_sha256", "prepared_base_sha256", "definition_sha256", "start_utc",
    "pid", "stop_utc", "backing_handles_released", "copy_offset", "copy_bytes",
    "copy_sha256", "result",
}


def convert(host_receipt, manifest_path, planned_input):
    fields = {}
    for line in small_regular_file(host_receipt, 4096).decode("ascii").splitlines():
        key, value = line.split("=", 1)
        if key in fields:
            raise FixtureError("duplicate host receipt field")
        fields[key] = value
    if (
        fields.keys() != FIELDS or fields["mode"] != "measurement"
        or fields["result"] != "copied" or fields["backing_handles_released"] != "true"
        or fields["copy_offset"] != "0" or fields["copy_bytes"] != "65536"
    ):
        raise FixtureError("host has no complete stopped-copy receipt")
    manifest = Manifest.read(manifest_path)
    if manifest.venue != "a6":
        raise FixtureError("the retained manifest is not an A6 input")
    hashes = {
        "blob_sha256": fields["copy_sha256"].lower(),
        "definition_sha256": fields["definition_sha256"].lower(),
        "input_sha256": fields["input_sha256"].lower(),
    }
    if hashes["input_sha256"] != planned_input or not all(match(value, SHA) for value in hashes.values()):
        raise FixtureError("malformed host digest")
    start = datetime.fromisoformat(fields["start_utc"].replace("Z", "+00:00"))
    stop = datetime.fromisoformat(fields["stop_utc"].replace("Z", "+00:00"))
    if start.utcoffset() is None or stop.utcoffset() is None or start > stop:
        raise FixtureError("invalid stopped-copy timeline")
    return {
        **hashes, "extent": 65536, "offset": 0, "shutdown": True, "handles_released": True,
        "run": manifest.run, "challenge": manifest.challenge, "entry": manifest.entry,
        "manifest_sha256": manifest.sha256,
        "started_utc": start.isoformat(), "finished_utc": stop.isoformat(),
        "initiator": "controller", "operator": "controller",
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("host_receipt", type=Path)
    p.add_argument("manifest", type=Path)
    p.add_argument("planned_input_sha256")
    args = p.parse_args()
    print(stable_json(convert(args.host_receipt, args.manifest, args.planned_input_sha256)).decode("ascii"), end="")
