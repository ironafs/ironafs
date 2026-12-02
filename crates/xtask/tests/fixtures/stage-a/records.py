# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Fixed-width Stage A evidence. The separately booted reader uses this schema."""

from datetime import datetime, timedelta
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


class RecordError(ValueError):
    """The evidence has an invalid extent or schema."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


HEX_ID = r"[0-9a-f]{20}"
CHALLENGE = r"[0-9a-f]{32}"
SHA = r"[0-9a-f]{64}"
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
        schema["suid_dumpable"] = "2"
    elif label.startswith("restricted-v6-"):
        schema["inet6"] = "EAFNOSUPPORT"
    elif label.startswith("namespace-v6only-"):
        schema["bindv6only"] = "0|1"
    elif label.startswith("core-"):
        schema["core"] = "pipe|file"
    elif label.startswith("statvfs-"):
        schema["filesystems"] = "tmpfs-and-reserved-ext4"
    elif label.startswith("fuse-"):
        schema.update(mount_namespace=rf"mnt:\[{NAMESPACE_ID}\]", pid_namespace=rf"pid:\[{NAMESPACE_ID}\]",
                      sys_admin="present|absent")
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
