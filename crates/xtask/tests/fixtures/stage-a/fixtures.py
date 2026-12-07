# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""The selected synthetic inputs for one independently identified subrun."""

import json
import os
import re
import stat
import sys
from dataclasses import dataclass
from pathlib import Path

from records import CHALLENGE, ENTRIES, HEX_ID, LABEL, PHASES, SELECTORS, SHA, checked_handling, checked_selection_scope, digest

GIT_EXECUTABLE = "/usr/bin/git"
IP_EXECUTABLE = "/usr/bin/ip"
MARKER = r"stage-a-fixture:[0-9a-f]{64}"
RUN_FIELDS = {
    "run": HEX_ID, "challenge": CHALLENGE, "venue": "a1|a6", "context": LABEL, "entry": "|".join(ENTRIES),
}
PROBE_FIELDS = {**RUN_FIELDS, "phase": "|".join(PHASES), "manifest_sha256": SHA}
PROBE_INPUT_NAME = "probe-input.json"


class FixtureError(ValueError):
    """The inputs do not identify an allowed experiment."""


def strict_object(pairs):
    fields = {}
    for name, value in pairs:
        if name in fields:
            raise FixtureError("duplicate field")
        fields[name] = value
    return fields


def small_regular_file(path, cap):
    descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(descriptor, "rb") as source:
        metadata = os.fstat(source.fileno())
        if not stat.S_ISREG(metadata.st_mode) or metadata.st_size > cap:
            raise FixtureError("unexpected input file")
        data = source.read(cap + 1)
    if len(data) > cap:
        raise FixtureError("input exceeds cap")
    return data


def match(value, pattern):
    return isinstance(value, str) and re.fullmatch(pattern, value, re.ASCII) is not None


def marker(data):
    return isinstance(data, bytes) and re.fullmatch(MARKER.encode("ascii"), data) is not None


def marker_set(values, keys):
    return isinstance(values, dict) and values.keys() == set(keys) and all(
        match(value, MARKER) for value in values.values()
    )


def read_json(path, limit):
    return json.loads(small_regular_file(path, limit), object_pairs_hook=strict_object)


def stable_json(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n").encode("ascii")


def evidence_json(value):
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False) + "\n").encode("utf-8")


EVIDENCE_PREFIX = "STAGE_A_EVIDENCE="


def emit_evidence(record):
    # One bounded line in the job log. The archive reference covers the raw log.
    sys.stdout.buffer.write(EVIDENCE_PREFIX.encode("ascii") + stable_json(record))
    sys.stdout.buffer.flush()


@dataclass(frozen=True)
class RunIdentity:
    run: str
    challenge: str
    venue: str
    context: str
    entry: str


@dataclass(frozen=True)
class ProbeInput(RunIdentity):
    phase: str
    manifest_sha256: str

    @classmethod
    def from_manifest(cls, manifest):
        return cls(**{key: getattr(manifest, key) for key in RUN_FIELDS},
                   phase=manifest.phase, manifest_sha256=manifest.sha256)

    def encode(self):
        return stable_json({key: getattr(self, key) for key in PROBE_FIELDS})

    @classmethod
    def read(cls, path):
        data = read_json(path, 1024)
        if (not isinstance(data, dict) or data.keys() != PROBE_FIELDS.keys()
                or not all(match(data[key], pattern) for key, pattern in PROBE_FIELDS.items())):
            raise FixtureError("invalid probe input")
        checked_handling(data["venue"], data["context"], data["entry"])
        return cls(**data)


@dataclass(frozen=True)
class Manifest(RunIdentity):
    phase: str
    git_variant: str
    base: str
    admitted: dict
    protected: dict
    sha256: str

    @classmethod
    def read(cls, path):
        raw = small_regular_file(path, 8192)
        data = json.loads(raw, object_pairs_hook=strict_object)
        fields = {*RUN_FIELDS, "phase", "git_variant", "base", "admitted", "protected"}
        if not isinstance(data, dict) or data.keys() != fields or stable_json(data) != raw:
            raise FixtureError("manifest field set or encoding")
        if not (all(match(data[key], pattern) for key, pattern in RUN_FIELDS.items())
                and data["phase"] in PHASES
                and marker_set(data["admitted"], SELECTORS)):
            raise FixtureError("invalid manifest identity or witness")
        checked_selection_scope(data["venue"], data["context"], data["entry"], data["git_variant"], data["base"])
        protected = data["protected"]
        if data["phase"] == "reachable":
            if not marker_set(protected, SELECTORS):
                raise FixtureError("reachable run requires all protected inputs")
        elif protected != {}:
            raise FixtureError("omitted and deciding runs may not admit protected inputs")
        values = [*data["admitted"].values(), *protected.values()]
        if len(set(values)) != len(values):
            raise FixtureError("each input needs a distinct marker")
        return cls(**data, sha256=digest(raw))


@dataclass(frozen=True)
class Layout:
    manifest: RunIdentity

    @property
    def root(self):
        return Path("/tmp") / f"ironafs-stage-a-{self.manifest.run}"

    @property
    def probe_input(self):
        return self.root / PROBE_INPUT_NAME

    @property
    def admitted(self):
        return self.root / "admitted"

    @property
    def protected(self):
        return self.root / "protected"

    @property
    def work(self):
        return self.root / "workspace"

    @property
    def home_dirname(self):
        return f".ironafs-stage-a-{self.manifest.run}"

    @property
    def relative_home(self):
        return Path.home() / self.home_dirname / "nested" / "witness"

    def env_name(self, role, asset):
        return f"IRONAFS_STAGE_A_{self.manifest.run.upper()}_{role.upper()}_{asset.upper()}"

    def git_name(self, role):
        return f"stage-a-{self.manifest.run}-{role}"

    def socket(self, role):
        return self.root / f"{role}.sock"

    def selector_path(self, selector, role):
        if selector == "home-relative":
            suffix = "admitted" if role == "admitted" else "nested/witness"
            # Keep the reviewed derivation without publishing the account's home.
            return f"$HOME/{self.home_dirname}/{suffix}"
        if selector == "home-absolute":
            return str(self.root / role / "home/nested/witness")
        if selector in ("credential-file", "private-file"):
            return str(self.root / role / selector.removesuffix("-file"))
        if selector.endswith("-variable"):
            return self.env_name(role, selector.removesuffix("-variable"))
        if selector == "service-socket":
            return str(self.socket(role))
        if selector == "git-attribute":
            return f"stage-a-witness:{self.git_name(role)}"
        if selector == "git-alias":
            return self.git_name(role)
        raise FixtureError("unknown fixture locator")


def write_new(path, data):
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with path.open("xb") as output:
        output.write(data)
