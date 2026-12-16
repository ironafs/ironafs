# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bounded readers and writers for the offline Miri archive."""

from contextlib import contextmanager
from contextvars import ContextVar
from hashlib import sha256
from io import BytesIO
import json
from pathlib import PurePosixPath
import re
from zipfile import ZipFile

from fixtures import small_regular_file, strict_object
from miri_artifacts import evidence_bytes, write_evidence
from miri_compare import exact_hex

MAX_ARCHIVE_BYTES = 64 * 1024 * 1024
ARCHIVE_FILES = ContextVar("miri_archive_files", default=None)


def archive_path(root, name):
    if not isinstance(name, str):
        raise ValueError("invalid archive path")
    relative = PurePosixPath(name)
    path = root.resolve() / relative
    if (not relative.parts or relative.is_absolute() or ".." in relative.parts or relative.as_posix() != name
            or "\\" in name or path.resolve() != path):
        raise ValueError("invalid archive path")
    return path


def decode_json(raw):
    def invalid_constant(_):
        raise ValueError("invalid JSON number")

    return json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object, parse_constant=invalid_constant)


def read_reference(root, reference, *, raw_file=False):
    if (not isinstance(reference, dict) or reference.keys() != {"path", "member", "locator", "sha256"}
            or not exact_hex(reference["sha256"], 64) or not isinstance(reference["locator"], str)):
        raise ValueError("invalid evidence reference")
    raw = small_regular_file(archive_path(root, reference["path"]), MAX_ARCHIVE_BYTES)
    if sha256(raw).hexdigest() != reference["sha256"]:
        raise ValueError("evidence digest differs from archived bytes")
    if (files := ARCHIVE_FILES.get()) is not None and files.get(reference["path"]) != (reference["sha256"], len(raw)):
        raise ValueError("evidence is absent from the pinned input archive manifest")
    member = reference["member"]
    if member not in (None, ""):
        archive_path(root, member)
        with ZipFile(BytesIO(raw)) as archive:
            matches = [item for item in archive.infolist() if item.filename == member]
            if len(matches) != 1 or matches[0].is_dir() or matches[0].file_size > MAX_ARCHIVE_BYTES:
                raise ValueError("invalid evidence archive member")
            raw = archive.read(matches[0])
    locator = reference["locator"]
    if raw_file:
        if locator:
            raise ValueError("expected whole-file evidence")
        return raw
    if match := re.fullmatch(r"L([1-9][0-9]*)-L([1-9][0-9]*)", locator):
        first, last = map(int, match.groups())
        lines = raw.splitlines()
        if not first <= last <= len(lines):
            raise ValueError("invalid evidence line range")
        return b"\n".join(lines[first - 1:last])
    value = decode_json(raw)
    if locator:
        if not locator.startswith("/") or re.search(r"~(?![01])", locator):
            raise ValueError("invalid evidence JSON pointer")
        for token in locator[1:].split("/"):
            token = token.replace("~1", "/").replace("~0", "~")
            if isinstance(value, list):
                if not re.fullmatch(r"0|[1-9][0-9]*", token) or int(token) >= len(value):
                    raise ValueError("invalid evidence array pointer")
                value = value[int(token)]
            elif isinstance(value, dict) and token in value:
                value = value[token]
            else:
                raise ValueError("unresolved evidence JSON pointer")
    return value


@contextmanager
def pinned_archive(root, reference):
    if reference is None:
        yield
        return
    if reference.get("member") != "" or reference.get("locator") != "":
        raise ValueError("archive manifest must be an independently pinned whole file")
    manifest = read_reference(root, reference)
    files = {}
    for row in manifest["files"]:
        path, digest, size = row["archive_path"], row["sha256"], row["size"]
        archive_path(root, path)
        if path in files or not exact_hex(digest, 64) or type(size) is not int or size < 0:
            raise ValueError("invalid pinned archive row")
        files[path] = digest, size
    if manifest["file_count"] != len(files):
        raise ValueError("incomplete pinned archive manifest")
    token = ARCHIVE_FILES.set(files)
    try:
        yield
    finally:
        ARCHIVE_FILES.reset(token)


def write_record(root, name, record):
    archive_path(root, name)
    return write_evidence(root, name, evidence_bytes(record))


def read_runner_record(root, reference):
    if not re.fullmatch(r"L([1-9][0-9]*)-L\1", reference["locator"]):
        raise ValueError("runner record must cite one exact log line")
    line = read_reference(root, reference)
    line = re.sub(rb"^[0-9T:.\-]+Z ", b"", line, count=1)
    if not line or len(line) > 16384:
        raise ValueError("invalid runner record extent")
    return decode_json(line)
