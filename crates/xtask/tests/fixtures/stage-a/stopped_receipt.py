# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Tie the independently retained input manifest to the host copy receipt."""

import argparse
from pathlib import Path

from fixtures import FixtureError, Manifest, match, small_regular_file, stable_json
from records import RECORD_BYTES, checked_a6_provenance, digest

FIELDS = {
    "mode", "input_sha256", "prepared_base_sha256", "runtime_sha256", "definition_sha256", "qmp_sha256", "start_utc",
    "pid", "stop_utc", "backing_handles_released", "copy_offset", "copy_bytes",
    "copy_sha256", "result",
}


def convert(host_receipt, manifest_path, planned_input, qmp_path):
    fields = {}
    for line in small_regular_file(host_receipt, 4096).decode("ascii").splitlines():
        key, value = line.split("=", 1)
        if key in fields:
            raise FixtureError("duplicate host receipt field")
        fields[key] = value
    if (
        fields.keys() != FIELDS or fields["mode"] != "measurement"
        or fields["result"] != "copied" or fields["backing_handles_released"] != "true"
        or fields["copy_offset"] != "0" or fields["copy_bytes"] != str(RECORD_BYTES)
        or not match(fields["pid"], r"[1-9][0-9]{0,9}")
    ):
        raise FixtureError("host has no complete stopped-copy receipt")
    manifest = Manifest.read(manifest_path)
    if manifest.venue != "a6":
        raise FixtureError("the retained manifest is not an A6 input")
    provenance = checked_a6_provenance({
        "blob_sha256": fields["copy_sha256"].lower(),
        "definition_sha256": fields["definition_sha256"].lower(),
        "input_sha256": fields["input_sha256"].lower(),
        "prepared_base_sha256": fields["prepared_base_sha256"].lower(),
        "runtime_sha256": fields["runtime_sha256"].lower(),
        "qmp_sha256": fields["qmp_sha256"].lower(),
        "started_utc": fields["start_utc"].replace("Z", "+00:00"),
        "finished_utc": fields["stop_utc"].replace("Z", "+00:00"),
        "initiator": "controller", "operator": "controller",
    })
    if provenance["input_sha256"] != planned_input:
        raise FixtureError("host input digest differs from planned input")
    if digest(small_regular_file(qmp_path, 1048576)) != provenance["qmp_sha256"]:
        raise FixtureError("host QMP trace digest mismatch")
    return {
        **provenance, "extent": RECORD_BYTES, "offset": 0, "shutdown": True, "handles_released": True,
        "run": manifest.run, "challenge": manifest.challenge, "entry": manifest.entry,
        "manifest_sha256": manifest.sha256,
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("host_receipt", type=Path)
    p.add_argument("manifest", type=Path)
    p.add_argument("planned_input_sha256")
    p.add_argument("host_qmp_trace", type=Path)
    args = p.parse_args()
    receipt = convert(args.host_receipt, args.manifest, args.planned_input_sha256, args.host_qmp_trace)
    print(stable_json(receipt).decode("ascii"), end="")
