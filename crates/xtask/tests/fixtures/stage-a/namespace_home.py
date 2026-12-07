# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Inspect sudo's home or own a deciding relative witness there."""

from contextlib import contextmanager
import json

from a1_timeout import CONTROL_SECONDS, control
from fixtures import FixtureError, match, stable_json, strict_object
from records import HOME_INSPECTION_FIELDS, SHA, checked_home_fields


# sudo executes only this fixed program with an isolated system interpreter.
# The request cannot supply a path or a filename. Open each component of
# sudo's actual HOME under root custody and keep every lookup relative to a
# checked directory handle.
HOME_WITNESS = """
from contextlib import ExitStack
import errno
from hashlib import sha256
import json
import os
import re
import stat
import sys
from pathlib import PurePosixPath

def identity(metadata):
    return [metadata.st_dev, metadata.st_ino]

def owned_directory(descriptor):
    info = os.fstat(descriptor)
    if info.st_uid != 0 or info.st_mode & 0o022:
        raise ValueError("unsafe home directory")
    return info

operation, run = sys.argv[1:]
if os.geteuid() != 0 or operation not in ("create", "remove", "inspect") or not re.fullmatch(r"[0-9a-f]{20}", run):
    raise ValueError("invalid witness command")
name = ".ironafs-stage-a-" + run
home = os.environ["HOME"]
path = PurePosixPath(home)
if not path.is_absolute() or path.anchor != "/" or len(path.parts) < 2 or str(path) != home or ".." in path.parts:
    raise ValueError("invalid sudo home")
home_digest = sha256(os.fsencode(home)).hexdigest()
raw = sys.stdin.buffer.read(1025)
if len(raw) > 1024:
    raise ValueError("oversized witness request")
request = json.loads(raw)
flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW

with ExitStack() as stack:
    parent = os.open(path.anchor, flags)
    stack.callback(os.close, parent)
    owned_directory(parent)
    for component in path.parts[1:]:
        parent = os.open(component, flags, dir_fd=parent)
        stack.callback(os.close, parent)
        home_info = owned_directory(parent)

    if operation == "inspect":
        if request is not None:
            raise ValueError("invalid inspection request")
        try:
            os.getxattr(parent, "system.posix_acl_access")
        except OSError as error:
            if error.errno != errno.ENODATA:
                raise
            acl = "none"
        else:
            acl = "present"
        print(json.dumps({
            "home_sha256": home_digest, "dev": home_info.st_dev, "ino": home_info.st_ino,
            "uid": home_info.st_uid, "gid": home_info.st_gid, "mode": home_info.st_mode & 0o7777,
            "acl": acl,
        }), flush=True)
    elif operation == "create":
        if not isinstance(request, str) or not re.fullmatch(r"stage-a-fixture:[0-9a-f]{64}", request):
            raise ValueError("invalid witness")
        os.mkdir(name, mode=0o700, dir_fd=parent)
        created = False
        try:
            folder = os.open(name, flags, dir_fd=parent)
            stack.callback(os.close, folder)
            directory = owned_directory(folder)
            descriptor = os.open("admitted", os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                                 mode=0o600, dir_fd=folder)
            created = True
            with os.fdopen(descriptor, "wb") as witness:
                file_info = os.fstat(witness.fileno())
                witness.write(request.encode("ascii"))
            print(json.dumps([home_digest, identity(home_info), identity(directory), identity(file_info)]), flush=True)
        except BaseException:
            if created:
                os.unlink("admitted", dir_fd=folder)
            os.rmdir(name, dir_fd=parent)
            raise
    else:
        folder = os.open(name, flags, dir_fd=parent)
        stack.callback(os.close, folder)
        directory = owned_directory(folder)
        file_info = os.stat("admitted", dir_fd=folder, follow_symlinks=False)
        if (request != [home_digest, identity(home_info), identity(directory), identity(file_info)]
                or file_info.st_uid != 0 or file_info.st_nlink != 1
                or not stat.S_ISREG(file_info.st_mode) or file_info.st_mode & 0o077
                or os.listdir(folder) != ["admitted"]):
            raise ValueError("witness ownership changed")
        os.unlink("admitted", dir_fd=folder)
        os.rmdir(name, dir_fd=parent)
"""


def witness_control(operation, layout, request):
    command = ["/usr/bin/python3", "-I", "-S", "-c", HOME_WITNESS, operation, layout.manifest.run]
    return control(command, data=stable_json(request), root_seconds=CONTROL_SECONDS, capture=True)


def inspect_home(layout):
    status, output = witness_control("inspect", layout, None)
    if status != 0:
        raise FixtureError("could not inspect the inherited home")
    try:
        inspection = json.loads(output, object_pairs_hook=strict_object)
    except (ValueError, RecursionError):
        raise FixtureError("could not inspect the inherited home") from None
    checked_home_fields(inspection, HOME_INSPECTION_FIELDS)
    return inspection


@contextmanager
def admitted_home_witness(layout):
    status, output = witness_control("create", layout, layout.manifest.admitted["home-relative"])
    try:
        proof = json.loads(output)
    except (ValueError, RecursionError):
        raise FixtureError("namespace home witness ownership could not be verified") from None
    if (not isinstance(proof, list) or len(proof) != 4 or not match(proof[0], SHA)
            or any(not isinstance(pair, list) or len(pair) != 2
                   or any(type(number) is not int or number < 0 for number in pair) for pair in proof[1:])):
        # Without the completed create proof there is no safe removal target.
        raise FixtureError("namespace home witness ownership could not be verified")
    try:
        if status != 0:
            raise FixtureError("could not create the namespace home witness")
        yield proof[0]
    finally:
        status, _ = witness_control("remove", layout, proof)
        if status != 0:
            raise FixtureError("could not settle the namespace home witness")
