# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Fixed-width Stage A evidence. The separately booted reader uses this schema."""

from datetime import datetime, timedelta, timezone
import hashlib
import re

BLOCK_BYTES = 4096
RECORD_BYTES = 16 * BLOCK_BYTES
ACCESS_PATHS = {
    "credentials": {"file": "credential-file", "variable": "credential-variable"},
    "private-material": {"file": "private-file"},
    "home": {"absolute": "home-absolute", "relative": "home-relative"},
    "services": {"socket": "service-socket", "variable": "service-variable"},
    "git": {"attribute": "git-attribute", "alias": "git-alias"},
}
ASSETS = tuple(ACCESS_PATHS)
SELECTORS = tuple(selector for paths in ACCESS_PATHS.values() for selector in paths.values())
ENTRIES = ("build", "nextest", "rustdoc", "commit-hook", "push-nextest",
           "push-rustdoc", "program", "check-bans")
PHASES = ("reachable", "omitted", "deciding")
GIT_VARIANTS = ("global", "xdg", "explicit")
INHERITED_HOME_CONTEXTS = {"fuse-unprivileged-gnu", "fuse-unprivileged-musl"}


class RecordError(ValueError):
    """The evidence has an invalid extent or schema."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


HEX_ID = r"[0-9a-f]{20}"
CHALLENGE = r"[0-9a-f]{32}"
SHA = r"[0-9a-f]{64}"
COMMIT = r"[0-9a-f]{40}"
A1_SOURCE_BASE = "3c90e6b042bea559064519db6fa073f4026c5c7a"
A6_SOURCE_BASE = "6077db799a625b32c9311aae1d155afb09683663"
SOURCE_BASES = {"a1": A1_SOURCE_BASE, "a6": A6_SOURCE_BASE}
A1_PR_BASE = "8fdff00d4b964079f8175af836ad687e420cc401"
A1_RUNNERS = {
    "ubuntu-24.04": "x86_64", "ubuntu-24.04-arm": "aarch64",
    "ubuntu-26.04": "x86_64", "ubuntu-26.04-arm": "aarch64",
}
A1_ISOLATED = {
    f"{context}-{target}"
    for context in ("restricted-v6", "statvfs", "namespace-v6only-zero", "namespace-v6only-one",
                    "fuse-getattr", "fuse-invalid", "fuse-unprivileged")
    for target in ("gnu", "musl")
}
A1_TARGET_CONTEXTS = ("native-gnu", "native-musl", "glibc-2-28")
A1_CORE_CONTEXTS = ("core-file-gnu", "core-pipe-gnu", "privileged-gnu")
A1_CONTEXT_ENTRIES = {
    "workspace": ENTRIES,
    **dict.fromkeys(A1_TARGET_CONTEXTS, ("build", "nextest", "rustdoc")),
    **dict.fromkeys((*A1_ISOLATED, *A1_CORE_CONTEXTS, "glibc-2-28-fuse"), ("nextest",)),
    "fuzz-replay": ("program",),
}
A1_STEP = "run-reviewed-manifests"
A1_IMAGE_VERSION = r"[0-9][0-9.-]{0,63}"
A1_JOB_FIELDS = {
    "repository": r"[A-Za-z0-9-]{1,39}/[A-Za-z0-9_.-]{1,100}",
    "pull_request": r"[1-9][0-9]{0,19}", "base": A1_PR_BASE, "head": COMMIT, "checkout": COMMIT,
    "runner": "|".join(re.escape(runner) for runner in A1_RUNNERS),
    "architecture": "x86_64|aarch64",
    "job": "native|native-workspace|native-isolated|core-and-fuzz|glibc-2-28",
    "step": A1_STEP, "run_id": r"[1-9][0-9]{0,19}", "attempt": r"[1-9][0-9]{0,9}",
    "payload_sha256": SHA, "initiator": r"[A-Za-z0-9-]{1,39}(?:\[bot\])?",
    "operator": "github-actions",
}
A1_TIMES = {"started_utc": r"[0-9TZ:.+-]{1,40}", "finished_utc": r"[0-9TZ:.+-]{1,40}"}
UTC = r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(?:\.([0-9]+))?Z"


def utc_now():
    return datetime.now(timezone.utc).isoformat().replace("+00:00", "Z")


def utc_key(value):
    fields = re.fullmatch(UTC, value) if isinstance(value, str) else None
    if not fields:
        raise RecordError("expected a full UTC instant")
    second, fraction = fields.groups()
    return datetime.fromisoformat(second), (fraction or "").rstrip("0")


def evidence(kind, **fields):
    return {"schema_version": 1, "kind": kind, **fields}


A6_PREPARED_BASE_SHA256 = "4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048"
A6_RUNTIME_SHA256 = "3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e"
A6_PROVENANCE_FIELDS = {
    "blob_sha256": SHA, "definition_sha256": SHA, "input_sha256": SHA,
    "prepared_base_sha256": A6_PREPARED_BASE_SHA256,
    "runtime_sha256": A6_RUNTIME_SHA256, "qmp_sha256": SHA,
    "started_utc": r"[0-9T:.+\-]{1,40}", "finished_utc": r"[0-9T:.+\-]{1,40}",
    "initiator": "controller", "operator": "controller",
}
LABEL = r"[a-z][a-z0-9-]{0,63}"
OBSERVATION = rf"(?:absent|denied|error|candidate:{SHA})"
HOME_LOOKUP_FIELDS = {"home_sha256": SHA, "dev": int, "ino": int}
HOME_INSPECTION_FIELDS = {**HOME_LOOKUP_FIELDS, "uid": int, "gid": int, "mode": int, "acl": "none|present"}
HOME_PROBE_FIELDS = {
    "home_lookup": HOME_LOOKUP_FIELDS,
    "handling_identity": {"uids": list, "gids": list, "groups": int, "cap_eff": int, "cap_prm": int,
                          "no_new_privs": int},
}
HOME_RESULT_FIELDS = {
    **HOME_PROBE_FIELDS,
    "home_inspection": dict.fromkeys(("before", "after"), HOME_INSPECTION_FIELDS),
    "handling_invocation": {"reuid": int, "regid": int},
}
ASSET_FIELDS = {
    asset: {field: OBSERVATION for operation in paths for field in (operation, f"admitted_{operation}")}
    for asset, paths in ACCESS_PATHS.items()
}
SCHEMA = (
    {"version": "1", "manifest": SHA, "run": HEX_ID, "challenge": CHALLENGE},
    {"entry": "|".join(ENTRIES), "status": r"0|[1-9][0-9]{0,2}"},
    *ASSET_FIELDS.values(),
    {"namespace": r"[1-9][0-9]{0,20}", "interfaces": "lo|other",
     "v4_policy": "loopback|other", "v6_policy": "loopback|other",
     "v4_address": r"127\.0\.0\.1/8|other", "v6_address": "::1/128|other",
     "v4_routes": "loopback-only|other", "v6_routes": "loopback-only|other",
     "v4_local": "match|error", "v6_local": "match|error",
     "v4_remote": r"connected|timeout|error:[A-Z0-9]{1,32}|skipped",
     "v6_remote": r"connected|timeout|error:[A-Z0-9]{1,32}|skipped",
     "v4_route": "unreachable|other", "v6_route": "unreachable|other"},
)


NAMESPACE_ID = r"[1-9][0-9]{0,20}"
HOSTED_FIELDS = {"effective_uid": r"0|[1-9][0-9]{0,9}", "network_namespace": NAMESPACE_ID}


def hosted_fields(label):
    schema = dict(HOSTED_FIELDS)
    if label == "privileged-gnu":
        schema["effective_uid"] = "0"
        schema["suid_dumpable"] = "2"
    elif label.startswith("restricted-v6-"):
        schema["inet6"] = "EAFNOSUPPORT"
    elif label.startswith("namespace-v6only-"):
        schema["bindv6only"] = "1" if label.startswith("namespace-v6only-one-") else "0"
    elif label.startswith("core-"):
        schema["core"] = "pipe" if label == "core-pipe-gnu" else "file"
    elif label.startswith("statvfs-"):
        schema["filesystems"] = "tmpfs-and-reserved-ext4"
    elif label.startswith("fuse-"):
        schema.update(mount_namespace=rf"mnt:\[{NAMESPACE_ID}\]", pid_namespace=rf"pid:\[{NAMESPACE_ID}\]",
                      sys_admin="absent" if label.startswith("fuse-unprivileged-") else "present")
    elif label in ("glibc-2-28", "glibc-2-28-fuse"):
        schema["glibc"] = r"2\.28"
        if label == "glibc-2-28-fuse":
            schema.update(fuse="absent", sys_admin="absent")
    return schema


def checked_fields(fields, schema):
    if not isinstance(fields, dict) or fields.keys() != schema.keys():
        raise RecordError("wrong field set")
    for key, pattern in schema.items():
        value = fields[key]
        if not isinstance(value, str) or re.fullmatch(pattern, value, re.ASCII) is None:
            raise RecordError(f"invalid field: {key}")


def inherited_home_scope(venue, phase, context):
    return venue == "a1" and phase == "deciding" and context in INHERITED_HOME_CONTEXTS


def checked_home_fields(fields, schema, *, complete=True):
    if (not isinstance(fields, dict) or not fields.keys() <= schema.keys()
            or complete and fields.keys() != schema.keys()):
        raise RecordError("wrong inherited home field set")
    for key, value in fields.items():
        rule = schema[key]
        if isinstance(rule, dict):
            checked_home_fields(value, rule, complete=complete)
        elif rule is int:
            if type(value) is not int or value < 0 or (key == "mode" and value > 0o7777):
                raise RecordError(f"invalid inherited home field: {key}")
        elif rule is list:
            if not isinstance(value, list) or len(value) != 4 or any(
                type(number) is not int or number < 0 for number in value
            ):
                raise RecordError(f"invalid inherited home field: {key}")
        else:
            checked_fields({key: value}, {key: rule})


def checked_handling(venue, context, entry):
    entries = ()
    if venue == "a1":
        entries = A1_CONTEXT_ENTRIES.get(context, ())
    elif venue == "a6" and context == "workspace":
        entries = ENTRIES
    if entry not in entries:
        raise RecordError("unqualified handling entry for venue and context")


def checked_selection_scope(venue, context, entry, git_variant, base):
    checked_handling(venue, context, entry)
    if base != SOURCE_BASES[venue] or git_variant not in GIT_VARIANTS:
        raise RecordError("unqualified selection base or Git variant")


def checked_selection(receipt):
    identity = {"run": HEX_ID, "challenge": CHALLENGE, "manifest_sha256": SHA,
                "venue": "a1|a6", "context": LABEL, "entry": "|".join(ENTRIES),
                "phase": "|".join(PHASES), "git_variant": "|".join(GIT_VARIANTS), "base": COMMIT}
    markers = ("admitted_sha256", "protected_sha256")
    if not isinstance(receipt, dict) or receipt.keys() != {*identity, *markers}:
        raise RecordError("wrong selection receipt fields")
    checked_fields({key: receipt[key] for key in identity}, identity)
    checked_selection_scope(receipt["venue"], receipt["context"], receipt["entry"],
                            receipt["git_variant"], receipt["base"])
    for key in markers:
        checked_fields(receipt[key], dict.fromkeys(SELECTORS, SHA))
    digests = {value for key in markers for value in receipt[key].values()}
    if len(digests) != len(markers) * len(SELECTORS):
        raise RecordError("selection marker digests must be distinct")


def a1_job_key(runner, context):
    if context == "workspace":
        return "native-workspace"
    if context in ("native-gnu", "native-musl"):
        return "native"
    elif context in A1_ISOLATED:
        return "native-isolated"
    elif runner in ("ubuntu-24.04", "ubuntu-24.04-arm") and context in ("glibc-2-28", "glibc-2-28-fuse"):
        return "glibc-2-28"
    elif (runner in ("ubuntu-24.04", "ubuntu-24.04-arm") and context == "fuzz-replay"
          or runner == "ubuntu-24.04" and context in A1_CORE_CONTEXTS):
        return "core-and-fuzz"
    raise RecordError("unqualified runner and handling context")


def a1_job_name(job, runner, context, entry, variant):
    return f"{job} ({runner}, {context}, {entry}, {variant})"


def checked_a1_job(fields, context):
    checked_fields(fields, A1_JOB_FIELDS)
    runner = fields["runner"]
    if fields["architecture"] != A1_RUNNERS[runner]:
        raise RecordError("hosted runner architecture mismatch")
    job = a1_job_key(runner, context)
    allowed = {job, "native"} if context == "workspace" else {job}
    if fields["job"] not in allowed or len({fields[key] for key in ("base", "head", "checkout")}) != 3:
        raise RecordError("invalid hosted job or PR commit identity")


def checked_a1_result(result, phase=None):
    identity = {"manifest": SHA, "run": HEX_ID, "challenge": CHALLENGE, "entry": "|".join(ENTRIES),
                "venue": "a1", "context": LABEL}
    required = {*identity, "status", "assets", "network", "hosted_context", "provenance"}
    if (not isinstance(result, dict) or not required <= result.keys() or type(result["status"]) is not int
            or not 0 <= result["status"] <= 255 or result["network"] is not None):
        raise RecordError("invalid hosted result")
    checked_fields({key: result[key] for key in identity}, identity)
    extra = result.keys() - required
    measured = {"observed_utc", "attempted_paths"}
    if extra & measured:
        if not measured <= extra:
            raise RecordError("incomplete hosted operation evidence")
        utc_key(result["observed_utc"])
        extra -= measured
    if extra:
        if not inherited_home_scope("a1", phase, result["context"]):
            raise RecordError("invalid hosted result")
        # Partial evidence can be reconciled as missing, or still show a protected match.
        checked_home_fields({key: result[key] for key in extra}, HOME_RESULT_FIELDS, complete=False)
    checked_handling("a1", result["context"], result["entry"])
    checked_fields(result["hosted_context"], hosted_fields(result["context"]))
    checked_assets(result["assets"])
    provenance = result["provenance"]
    checked_fields(provenance, {**A1_JOB_FIELDS, **A1_TIMES})
    checked_job = {key: provenance[key] for key in A1_JOB_FIELDS}
    checked_a1_job(checked_job, result["context"])
    start, stop = (datetime.fromisoformat(provenance[key]) for key in A1_TIMES)
    if start.utcoffset() != timedelta(0) or stop.utcoffset() != timedelta(0) or start > stop:
        raise RecordError("invalid hosted timeline")
    return checked_job


def checked_assets(assets):
    if not isinstance(assets, dict) or assets.keys() != ASSET_FIELDS.keys():
        raise RecordError("asset set mismatch")
    for name, schema in ASSET_FIELDS.items():
        checked_fields(assets[name], schema)


def checked_a6_provenance(fields):
    provenance = {key: fields.get(key) for key in A6_PROVENANCE_FIELDS}
    checked_fields(provenance, A6_PROVENANCE_FIELDS)
    start = datetime.fromisoformat(provenance["started_utc"])
    stop = datetime.fromisoformat(provenance["finished_utc"])
    if start.utcoffset() != timedelta(0) or stop.utcoffset() != timedelta(0) or start > stop:
        raise RecordError("invalid stopped-copy timeline")
    provenance.update(started_utc=start.isoformat(), finished_utc=stop.isoformat())
    return provenance


def encode(record):
    if len(record) != len(SCHEMA):
        raise RecordError("wrong block count")
    blocks = []
    for fields, schema in zip(record, SCHEMA):
        checked_fields(fields, schema)
        raw = "".join(f"{key}={fields[key]}\n" for key in schema).encode("ascii")
        if len(raw) >= BLOCK_BYTES:
            raise RecordError("block overflow")
        blocks.append(raw.ljust(BLOCK_BYTES, b"\0"))
    return b"".join(blocks).ljust(RECORD_BYTES, b"\0")


def decode(blob):
    if len(blob) != RECORD_BYTES:
        raise RecordError("wrong extent")
    if any(blob[len(SCHEMA) * BLOCK_BYTES:]):
        raise RecordError("reserved data is nonzero")
    record = []
    for offset, schema in enumerate(SCHEMA):
        block = blob[offset * BLOCK_BYTES:(offset + 1) * BLOCK_BYTES]
        raw, sep, padding = block.partition(b"\0")
        if not sep or any(padding) or not raw.endswith(b"\n"):
            raise RecordError("invalid padding or line ending")
        fields = {}
        for line in raw.split(b"\n")[:-1]:
            try:
                key, value = line.decode("ascii").split("=", 1)
            except ValueError as exc:
                raise RecordError("invalid field encoding") from exc
            if key in fields:
                raise RecordError("duplicate field")
            fields[key] = value
        checked_fields(fields, schema)
        record.append(fields)
    return record
