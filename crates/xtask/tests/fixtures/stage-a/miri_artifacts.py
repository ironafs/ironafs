# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Write original bounded runner evidence with archive-relative references."""

from hashlib import sha256
import json
from pathlib import Path
import re

from fixtures import write_new
from miri_records import MiriError

RUNNER_STEP_NUMBER = 7


def evidence_bytes(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False, indent=2) + "\n").encode("utf-8")


def envelope(kind, **fields):
    return {"schema_version": 1, "kind": kind, **fields}


def write_evidence(root, path, raw):
    write_new(root / path, raw)
    return {"path": path, "member": "", "locator": "", "sha256": sha256(raw).hexdigest()}


class RunnerEvidence:
    def __init__(self, environ):
        fields = [environ["GITHUB_RUN_ID"], environ["GITHUB_RUN_ATTEMPT"], environ["IRONAFS_STAGE_A_MIRI_JOB_ID"]]
        if any(not re.fullmatch(r"[1-9][0-9]*", value) for value in fields) or fields[1] != "1":
            raise MiriError("unbound hosted evidence identity")
        self.run_id, self.attempt, self.job_id = map(int, fields)
        self.prefix = f"archive/runs/{self.run_id}/attempt-{self.attempt}/miri/{self.job_id}"
        self.root = Path(environ["RUNNER_TEMP"]).resolve(strict=True) / "stage-a-miri-evidence"
        self.root.mkdir(mode=0o700, exist_ok=False)

    def phase_key(self, selected):
        return {"repository": "ironafs/ironafs", "workflow": "miri", "run_id": self.run_id,
                "attempt": self.attempt, "job_id": self.job_id, "step_number": RUNNER_STEP_NUMBER,
                "phase": selected["phase"], "subrun_id": selected["run"]}

    def write(self, name, value):
        raw = value if isinstance(value, bytes) else evidence_bytes(value)
        return write_evidence(self.root, self.prefix + "/" + name + ".json", raw)
