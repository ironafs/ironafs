#!/bin/sh
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

exec /usr/bin/python3 -I -S -B - "$@" <<'PY'
import contextlib
from datetime import datetime, timezone
import errno
import hashlib
import json
import os
import plistlib
import re
import resource
import selectors
import signal
import stat
import subprocess
import sys
import unicodedata
import time
from xml.parsers.expat import ExpatError

STAT = "/usr/bin/stat"
LS = "/bin/ls"
XATTR = "/usr/bin/xattr"
DSCL = "/usr/bin/dscl"
DIRECTORY_SEARCH_NODES = ("/Search", "/Search/Contacts", "/Contact")
LOCAL_SEARCH_POLICY = "dsAttrTypeStandard:NSPSearchPath"
MEMBER = "/usr/bin/dsmemberutil"
FORMAT = "dev=%Ud ino=%Ui uid=%u gid=%g mode=%OMp%03OLp type=%HT"
MARKER = "org.ironafs.probe356"
SECURITY = "com.apple.system.Security"
SYSTEM_PATHS = (
    "/", "/System", "/System/Volumes", "/System/Volumes/Data",
    "/Users", "/System/Volumes/Data/Users", "/System/Volumes/Data/private",
    "/private", "/private/var", "/var", "/tmp", "/private/tmp",
    "/System/Volumes/Data/private/tmp",
)
KNOWN_LINKS = {"private/var", "private/tmp", "/private/var", "/private/tmp"}
MOUNT_FLAGS = {
    "apfs", "local", "sealed", "read-only", "journaled", "nobrowse",
    "protect", "root data", "owners", "noowners", "automounted",
    "nodev", "nosuid", "noexec", "quarantine", "union", "synchronous",
    "asynchronous", "multilabel", "noatime", "dontbrowse", "rootfs",
}
NAME = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_.-]{0,254}")
UUID = re.compile(r"[0-9A-Fa-f]{8}(?:-[0-9A-Fa-f]{4}){3}-[0-9A-Fa-f]{12}")
ACE = re.compile(r"( +[0-9]+: +)(.*?)( +(?:inherited +)?(?:allow|deny) +[a-z_,]+)")
METADATA = re.compile(r"dev=[0-9]+ ino=[0-9]+ uid=[0-9]+ gid=[0-9]+ mode=[0-7]{4} type=[A-Za-z ]+")
STDOUT_LIMIT = 32768
STDERR_LIMIT = 4096
DEADLINE = 10
TRANSCRIPT_LIMIT = 2 * 1024 * 1024
UUID_IN_OUTPUT = re.compile(UUID.pattern.encode("ascii"))
SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
CHANGE_DIRS = ("active", "parked", "original")
ACL_CASES = ("acl-free", "deny", "deny-two-rights", "directory-inherit", "inherited",
             "allow", "ordered-two", "acl-level-flag")
FIXTURE_CHILDREN = ("child", "inherited-child", "unrelated")

transcript = bytearray()
transcript_overflow = False
private_values = set()
numeric_tokens = {}
received_signal = None
cleaning = False
account = None
home = None
fixture = None
everyone_uuid = None


class Incomplete(Exception):
    pass


class Interrupted(Incomplete):
    pass


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def remember_private(value):
    if not value:
        return
    for spelling in {value, unicodedata.normalize("NFC", value), unicodedata.normalize("NFD", value)}:
        private_values.add(spelling.encode("utf-8", "surrogateescape"))
        private_values.add(json.dumps(spelling, ensure_ascii=True)[1:-1].encode("ascii"))


def remember_uuids(raw):
    for match in UUID_IN_OUTPUT.finditer(raw):
        value = match[0].decode("ascii")
        for spelling in (value, value.lower(), value.upper()):
            remember_private(spelling)
            remember_private(spelling.replace("-", ""))


def emit(event, **fields):
    global transcript_overflow
    data = (json.dumps(dict(event=event, **fields), ensure_ascii=True, sort_keys=True) + "\n").encode("ascii")
    if len(transcript) + len(data) > TRANSCRIPT_LIMIT:
        transcript_overflow = True
    elif not transcript_overflow:
        transcript.extend(data)


def publish():
    # No transcript bytes are exposed until all sources and cleanup have
    # finished and the exact bytes to be written have passed this check.
    if transcript_overflow or UUID_IN_OUTPUT.search(transcript) or any(
        value in transcript for value in private_values
    ):
        return "transcript withheld by final check"
    try:
        sys.stdout.buffer.write(transcript)
        sys.stdout.buffer.flush()
        sys.stderr.write(hashlib.sha256(transcript).hexdigest() + "  measure-356.txt\n")
    except OSError:
        return "could not write transcript or checksum"
    return None


def number(kind, value):
    if value is None:
        return None
    tokens = numeric_tokens.setdefault(kind, {})
    if value not in tokens:
        tokens[value] = "<" + kind + "-" + str(len(tokens) + 1) + ">"
    return tokens[value]


def uid_label(value):
    if value == os.geteuid():
        return "<RUN-UID>"
    if value == 0:
        return "<OS-UID>"
    return number("UID", value)


def checkpoint():
    if received_signal is not None and not cleaning:
        raise Interrupted("interrupted by signal " + str(received_signal))


def alternate_home_spellings(path):
    spellings = []
    if path.startswith("/System/Volumes/Data/"):
        spellings.append(path[len("/System/Volumes/Data"):])
    if path.startswith(("/Users/", "/private/")):
        spellings.append("/System/Volumes/Data" + path)
    if path.startswith("/private/var/"):
        spellings.append("/var" + path[len("/private/var"):])
    if path.startswith("/var/"):
        spellings.append("/private" + path)
    return spellings


def public_path(path):
    if fixture and (path == fixture or path.startswith(fixture + "/")):
        suffix = path[len(fixture):]
        names = set(ACL_CASES + CHANGE_DIRS + FIXTURE_CHILDREN + ("sentinel", "renamed", "missing"))
        return "<fixture>" + (suffix if all(part in names for part in suffix.split("/")[1:]) else "/<private-path>")
    if home:
        spellings = [home, "/System/Volumes/Data" + home, *alternate_home_spellings(home)]
        for spelling in spellings:
            if path == spelling:
                return "<home>"
            if path.startswith(spelling + "/"):
                return "<home>/<suffix>"
    if path in SYSTEM_PATHS or path in {"/dev/fd/0", *KNOWN_LINKS}:
        return path
    return "<other-path>"


def public_arg(arg):
    if arg == account:
        return "<RUN-ACCOUNT>"
    if account and arg == "/Users/" + account:
        return "/Users/<RUN-ACCOUNT>"
    if account and arg.startswith("user:" + account + " "):
        return "user:<RUN-ACCOUNT>" + arg[len("user:" + account):]
    if UUID.fullmatch(arg):
        return "<EVERYONE-UUID>" if everyone_uuid and arg.lower() == everyone_uuid.lower() else "<UUID>"
    if arg.startswith("/") and arg not in ("/Local/Default", "/Groups/everyone"):
        return public_path(arg)
    return arg


def public_command(argv):
    args = [argv[0]] + [public_arg(arg) for arg in argv[1:]]
    if argv[0] == DSCL and argv[1] in DIRECTORY_SEARCH_NODES:
        args[1] = argv[1]
    if argv[0] == DSCL and "-search" in argv:
        args[-1] = "<RUN-UID>"
    if argv[0] == XATTR and argv[1:3] == ["-wx", SECURITY]:
        args[3] = "<ACL-BYTES>"
    return args


def principal(value):
    if value in ("everyone", "group:everyone"):
        return value
    if UUID.fullmatch(value):
        return "<EVERYONE-UUID>" if everyone_uuid and value.lower() == everyone_uuid.lower() else "<UUID>"
    prefix, sep, name = value.partition(":")
    subject = name if sep and prefix in {"user", "group"} else value
    if subject not in {"root", "wheel", "staff", "admin"}:
        remember_private(subject)
    if subject == account:
        return "user:<RUN-ACCOUNT>" if sep and prefix == "user" else "<RUN-ACCOUNT>"
    return "<ACCOUNT-OR-GROUP>"


def listing(data):
    records = []
    for index, line_bytes in enumerate(data.splitlines()):
        line = line_bytes.decode("utf-8", "replace")
        if index == 0:
            header = re.match(r"^([bcdlps-][rwxstST-]{9}[+@]?)\s+(\d+)\s+(\S+)\s+(\S+)", line)
            if header:
                mode, links, owner, group = header.groups()
                owner = uid_label(int(owner)) if owner.isascii() and owner.isdecimal() else principal(owner)
                group = number("GID", int(group)) if group.isascii() and group.isdecimal() else principal(group)
                records.append(dict(mode=mode, links=links, owner=owner, group=group))
                continue
        match = ACE.fullmatch(line)
        if match and index:
            prefix, subject, suffix = match.groups()
            records.append(prefix + principal(subject) + suffix)
        else:
            records.append(dict(unrecognized_line_bytes=len(line_bytes)))
    return records


def field_lines(data, allowed):
    result = []
    for raw_line in data.splitlines():
        line = raw_line.decode("utf-8", "replace")
        result.append(line if allowed.fullmatch(line) else dict(unrecognized_line_bytes=len(raw_line)))
    return result


def stat_view(data):
    line = data.decode("ascii", "replace").removesuffix("\n")
    if not METADATA.fullmatch(line):
        return {"unrecognized_bytes": len(data)}
    dev, ino, uid, gid, mode, kind = line.split(" ", 5)
    return dict(dev=number("DEV", int(dev[4:])), ino=number("INO", int(ino[4:])),
                uid=uid_label(int(uid[4:])), gid=number("GID", int(gid[4:])),
                mode=mode[5:], kind=kind[5:])


def attributes(data):
    public_names = {"com.apple.rootless", "com.apple.provenance", SECURITY, MARKER}
    return [line if line in public_names else "<ATTRIBUTE>"
            for line in data.decode("utf-8", "replace").splitlines()]


def mount_rows(data):
    rows = []
    omitted = 0
    for line in data.decode("utf-8", "replace").splitlines():
        match = re.fullmatch(r"(.+?) on (.+) \(([^()]*)\)", line)
        if not match or match[2] not in SYSTEM_PATHS:
            omitted += 1
            continue
        source, point, options = match.groups()
        source = number("MOUNT-SOURCE", source)
        options = [value if value in MOUNT_FLAGS else "<other-flag>" for value in options.split(", ")]
        rows.append(dict(source=source, mountpoint=point, options=options))
    return dict(rows=rows, omitted_rows=omitted)


def df_rows(data):
    rows = []
    for raw_line in data.splitlines()[1:]:
        line = raw_line.decode("utf-8", "replace")
        fields = line.split(maxsplit=5)
        if len(fields) != 6:
            rows.append(dict(unrecognized_line_bytes=len(raw_line)))
            continue
        source, blocks, used, free, capacity, point = fields
        source = number("MOUNT-SOURCE", source)
        if all(re.fullmatch(r"-?[0-9]+", value) for value in (blocks, used, free)) and re.fullmatch(r"[0-9]+%", capacity):
            rows.append(dict(source=source, mountpoint=public_path(point)))
    return rows


def read_plist(data):
    try:
        return plistlib.loads(data)
    except (ValueError, TypeError, OverflowError, plistlib.InvalidFileException, ExpatError):
        return None


def plist_fields(value, kind=None, depth=0):
    allowed = {"UniqueID", "RecordName", "NFSHomeDirectory", "PrimaryGroupID"}
    if depth > 12:
        return "<over-depth>"
    if isinstance(value, dict):
        fields = []
        for key, item in value.items():
            short = key.rsplit(":", 1)[-1]
            if short in allowed and (":" not in key or key.startswith("dsAttrTypeStandard:")):
                fields.append([key, plist_fields(item, short, depth + 1)])
            else:
                remember_private(key)
                fields.append(["<RECORD-KEY>", plist_fields(item, depth=depth + 1)])
        return fields
    if isinstance(value, list):
        if kind == "RecordName":
            for name in value:
                if isinstance(name, str) and name != "everyone":
                    remember_private(name)
            return {"type": "array", "contains_locator": account is not None and account in value,
                    "contains_everyone": "everyone" in value,
                    "string_values": all(isinstance(name, str) for name in value)}
        return [plist_fields(item, kind, depth + 1) for item in value]
    if isinstance(value, str):
        if kind == "UniqueID" and re.fullmatch(r"[0-9]{1,10}", value):
            return uid_label(int(value))
        if kind == "PrimaryGroupID" and re.fullmatch(r"[0-9]{1,10}", value):
            return {"matches_everyone_gid": value == "12"}
        remember_private(value)
        return "<HOME>" if kind == "NFSHomeDirectory" else "<RECORD-VALUE>"
    return {"type": type(value).__name__}


def plist_view(raw):
    data = read_plist(raw)
    if data is None:
        return {"format": "not-a-decodable-plist", "bytes": len(raw)}
    return {"format": "xml-plist" if raw.lstrip().startswith(b"<") else "binary-plist",
            "records": plist_fields(data)}


def account_view(raw):
    value = raw.decode("ascii", "replace").removesuffix("\n")
    if NAME.fullmatch(value):
        remember_private(value)
        return "<RUN-ACCOUNT>"
    return {"unrecognized_bytes": len(raw)}


def hostname_view(raw):
    value = os.fsdecode(raw.removesuffix(b"\n"))
    for spelling in (value, value.rstrip(".").split(".", 1)[0]):
        remember_private(spelling)
    return "<HOSTNAME>" if value else {"present": False}


def group_uuid(raw):
    value = raw.decode("ascii", "replace").removesuffix("\n")
    return value if UUID.fullmatch(value) else None


def group_uuid_view(raw):
    return "<EVERYONE-UUID>" if group_uuid(raw) else {"unrecognized_bytes": len(raw)}


def hex_payload(raw):
    compact = b"".join(raw.split())
    if compact and re.fullmatch(rb"(?:[0-9A-Fa-f]{2})+", compact):
        return bytes.fromhex(compact.decode("ascii"))
    return None


def filesec_layout(value):
    # Diagnostic interpretation of Apple's sys/kauth.h kauth_filesec,
    # selected by magic and exact length. Unknown formats stay opaque.
    magic = 0x012cc16d
    if value is None or len(value) < 44:
        return None
    byte_order = next((order for order in ("big", "little")
                       if int.from_bytes(value[:4], order) == magic), None)
    if byte_order is None:
        return None
    count = int.from_bytes(value[36:40], byte_order)
    if count == 0xffffffff and len(value) == 44:
        return byte_order, None
    if count > 128 or len(value) != 44 + 24 * count:
        return None
    return byte_order, count


def remember_binary_uuid(raw):
    value = raw.hex()
    remember_private(value)
    remember_private(value.upper())
    return value


def security_view(raw):
    value = hex_payload(raw)
    if value is None:
        return {"unrecognized_bytes": len(raw)}
    result = {"hex_bytes": len(value), "blob": number("ACL-BLOB", value)}
    layout = filesec_layout(value)
    if layout is None:
        return result
    order, count = layout
    remember_binary_uuid(value[4:20])
    remember_binary_uuid(value[20:36])
    result.update(encoding=order, acl_flags=int.from_bytes(value[40:44], order),
                  entry_count=count, no_acl_sentinel=count is None)
    entries = []
    for offset in range(44, len(value), 24):
        uuid_value = remember_binary_uuid(value[offset:offset + 16])
        flag_word = int.from_bytes(value[offset + 16:offset + 20], order)
        entries.append(dict(principal="<EVERYONE-UUID>" if everyone_uuid and
                            uuid_value == everyone_uuid.replace("-", "").lower() else "<UUID>",
                            tag=flag_word & 15, entry_flags=flag_word & ~15,
                            rights=int.from_bytes(value[offset + 20:offset + 24], order)))
    result["entries"] = entries
    return result


def marker_view(raw):
    value = hex_payload(raw)
    label = {b"original": "original", b"replacement": "replacement"}.get(value)
    return {"marker": label} if label else {"unrecognized_bytes": len(raw)}


def error_categories(data, xattr=False):
    endings = {
        b"No such file or directory": "ENOENT",
        b"Bad file descriptor": "EBADF",
        b"Not a directory": "ENOTDIR",
        b"Permission denied": "EACCES",
        b"Operation not permitted": "EPERM",
        b"Operation not supported": "ENOTSUP",
        b"Attribute not found": "ENOATTR",
        b"Invalid argument": "EINVAL",
        b"Device busy": "EBUSY",
        b"Too many open files": "EMFILE",
        b"File exists": "EEXIST",
        b"Inappropriate ioctl for device": "ENOTTY",
    }
    classes = []
    for line in data.splitlines():
        if line.endswith(b": No such xattr: " + SECURITY.encode("ascii")) or line.endswith(
            b": No such xattr: " + MARKER.encode("ascii")
        ):
            classes.append("ENOATTR")
            continue
        if xattr:
            numbered = re.match(rb"^(?:xattr: )?\[Errno ([0-9]{1,3})\](?: |$)", line)
            if numbered:
                classes.append(errno.errorcode.get(int(numbered[1]), "UNCLASSIFIED"))
                continue
            if line.startswith(b"xattr: No such file: "):
                classes.append("ENOENT")
                continue
        classes.append(next((name for ending, name in endings.items()
                             if line == ending or line.endswith(b": " + ending)
                             or (xattr and line.startswith(b"xattr: " + ending + b": "))), "UNCLASSIFIED"))
    return classes


def capture(process):
    buffers = {process.stdout: bytearray(), process.stderr: bytearray()}
    limits = {process.stdout: STDOUT_LIMIT, process.stderr: STDERR_LIMIT}
    end = time.monotonic() + DEADLINE
    reason = None
    with selectors.DefaultSelector() as selector:
        for stream in buffers:
            selector.register(stream, selectors.EVENT_READ)
        while selector.get_map():
            checkpoint()
            remaining = end - time.monotonic()
            if remaining <= 0:
                reason = "timeout"
                break
            for key, _ in selector.select(min(remaining, 0.25)):
                stream = key.fileobj
                limit = limits[stream]
                block = os.read(stream.fileno(), min(4096, limit - len(buffers[stream]) + 1))
                if not block:
                    selector.unregister(stream)
                    continue
                if len(buffers[stream]) + len(block) > limit:
                    reason = "stdout-cap" if stream == process.stdout else "stderr-cap"
                    break
                buffers[stream].extend(block)
            if reason:
                break
    if not reason:
        try:
            process.wait(timeout=max(0, end - time.monotonic()))
        except subprocess.TimeoutExpired:
            reason = "timeout"
    if reason:
        process.kill()
        process.wait()
    return bytes(buffers[process.stdout]), bytes(buffers[process.stderr]), reason


def run(section, argv, view=None, fd=None, required=False, allow_missing_dscl_source=False):
    checkpoint()
    started = utc()
    clock_start = time.monotonic()
    command = public_command(argv)
    with contextlib.ExitStack() as stack:
        try:
            process = subprocess.Popen(argv, stdin=subprocess.DEVNULL if fd is None else fd,
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd="/",
                                       env={"LC_ALL": "C", "TZ": "UTC0"})
            stack.enter_context(process.stdout)
            stack.enter_context(process.stderr)
        except OSError as err:
            emit("command", section=section, utc=started, ended_utc=utc(),
                 elapsed_ms=round((time.monotonic() - clock_start) * 1000), argv=command,
                 spawn_errno=err.errno, exit_status=None, stdin="null" if fd is None else "held-dir -> 0")
            if required:
                raise Incomplete("required command could not start")
            return None
        try:
            out, err, restriction = capture(process)
        except BaseException:
            if process.poll() is None:
                process.kill()
                process.wait()
            emit("command", section=section, utc=started, ended_utc=utc(),
                 elapsed_ms=round((time.monotonic() - clock_start) * 1000), argv=command,
                 stdin="null" if fd is None else "held-dir -> 0", exit_status=process.returncode,
                 limit="capture-interrupted")
            raise
    remember_uuids(out)
    remember_uuids(err)
    emit("command", section=section, utc=started, ended_utc=utc(),
         elapsed_ms=round((time.monotonic() - clock_start) * 1000), argv=command,
         stdin="null" if fd is None else "held-dir -> 0", exit_status=process.returncode,
         limit=restriction, stdout_bytes=len(out), stderr_bytes=len(err),
         stdout=view(out) if view and not restriction else None,
         stderr_classes=error_categories(err, xattr=argv[0] == XATTR))
    if allow_missing_dscl_source and restriction is None and process.returncode > 0:
        diagnostic = f"Data source ({argv[1]}) is not valid.\n".encode("ascii")
        if (out, err) in ((diagnostic, b""), (b"", diagnostic)):
            return None
    if restriction or process.returncode or err:
        if required:
            raise Incomplete("required command did not produce clean evidence")
        return None
    return out


def observe(section, operation, action, required=False):
    checkpoint()
    started = utc()
    try:
        value = action()
    except (OSError, NotImplementedError, TypeError, ValueError) as err:
        emit("operation", section=section, utc=started, operation=operation,
             status="unavailable", error=type(err).__name__, errno=getattr(err, "errno", None))
        if required:
            raise Incomplete("required filesystem operation failed") from None
        return None
    emit("operation", section=section, utc=started, operation=operation, status="ok", result=value)
    return value


def typed_stat(info):
    return dict(dev=number("DEV", info.st_dev), ino=number("INO", info.st_ino),
                uid=uid_label(info.st_uid), gid=number("GID", info.st_gid),
                mode=format(stat.S_IMODE(info.st_mode), "04o"), kind=stat.filemode(info.st_mode)[0])


def volume_info(fd):
    info = os.fstatvfs(fd)
    return dict(statvfs_fsid=number("FSID", getattr(info, "f_fsid", None)), statvfs_flag=info.f_flag)


def read_account():
    global account, home, everyone_uuid
    uid = os.geteuid()
    emit("account", section="M2", real_uid_matches_effective=os.getuid() == uid)
    get_uid = run("M2", ["/usr/bin/id", "-u"], lambda b: {"matches_effective_uid": b == (str(uid) + "\n").encode("ascii")})
    name = run("M2", ["/usr/bin/id", "-un"], account_view)
    candidate = name.decode("ascii", "replace").rstrip("\n") if name else ""
    account = candidate if get_uid == (str(uid) + "\n").encode() and NAME.fullmatch(candidate) else None
    search_scope = [DSCL, "-plist", "/Local/Default"]
    run("M2", search_scope + ["-search", "/Users", "UniqueID", str(uid)], plist_view)
    run("M2", search_scope + ["-read", "/Groups/everyone", "PrimaryGroupID", "RecordName"], plist_view)
    group = run("M2", [MEMBER, "getuuid", "-g", "12"], group_uuid_view)
    if group and group_uuid(group):
        everyone_uuid = group_uuid(group)
        run("M2", [MEMBER, "getid", "-X", everyone_uuid],
            lambda b: {"matches_everyone_gid": b == b"gid: 12\n"})
    else:
        emit("gap", section="M2", reason="everyone UUID unavailable or unexpected form")
    if account is None:
        return False

    selected = run("M2", search_scope + [
        "-read", "/Users/" + account, "UniqueID", "RecordName", "NFSHomeDirectory",
    ], plist_view)
    if not selected:
        return False
    record = read_plist(selected)
    if not isinstance(record, dict) or selected.count(b"<key>") != len(record):
        return False

    def field(key):
        candidates = [record[name] for name in (key, "dsAttrTypeStandard:" + key) if name in record]
        return candidates[0] if len(candidates) == 1 else None

    uid_values, names, homes = field("UniqueID"), field("RecordName"), field("NFSHomeDirectory")
    if (uid_values != [str(uid)] or not isinstance(names, list) or account not in names
            or not isinstance(homes, list) or len(homes) != 1 or not isinstance(homes[0], str)):
        return False
    selected_home = homes[0]
    components = selected_home.split("/")[1:]
    if (not selected_home.startswith("/") or any(part in {"", ".", ".."} for part in components)
            or any(ord(ch) < 32 or ord(ch) == 127 for ch in selected_home)
            or len(os.fsencode(selected_home)) > 4096):
        return False
    home = selected_home
    remember_private(home)
    emit("account", section="M2", home="<HOME>", locator_and_uid_match=True)
    return True


def inspect_path(path):
    section = "M3"
    emit("path", section=section, path=public_path(path))
    meta = observe(section, "os.lstat " + public_path(path), lambda: typed_stat(os.lstat(path)))
    run(section, [STAT, "-f", FORMAT, path], stat_view)
    for options in ("-lde", "-lden"):
        run(section, [LS, options, "--", path], listing)
    run(section, [XATTR, "-s", path], attributes)
    run(section, ["/bin/test", "-x", path])
    if meta and meta["kind"] == "l":
        observe(section, "os.readlink " + public_path(path), lambda: public_path(os.readlink(path)))
        run(section, [STAT, "-L", "-f", FORMAT, path], stat_view)
        run("M3:link-parent", ["/bin/df", "-n", "-l", "-P", os.path.dirname(path)], df_rows)
        return
    run(section, ["/bin/df", "-n", "-l", "-P", path], df_rows)
    try:
        fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    except OSError as err:
        emit("operation", section=section, utc=utc(), operation="open directory no-follow",
             path=public_path(path), status="unavailable", errno=err.errno)
        return
    try:
        observe(section, "os.fstat " + public_path(path), lambda: typed_stat(os.fstat(fd)))
        observe(section, "os.fstatvfs " + public_path(path), lambda: volume_info(fd))
    finally:
        os.close(fd)


def compare_alias(left, right):
    def compare():
        with contextlib.ExitStack() as stack:
            results = []
            for path in (left, right):
                # Follow these named system aliases for the read-only comparison.
                fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
                stack.callback(os.close, fd)
                entry = typed_stat(os.fstat(fd))
                entry.update(volume_info(fd))
                results.append(entry)
        first, second = results
        return dict(left=first, right=second,
                    same_dev_ino=(first["dev"], first["ino"]) == (second["dev"], second["ino"]))
    observe("M3", "held fstat/fstatvfs pair " + left + " and " + right, compare)


def path_controls(section, path, with_marker=False):
    observe(section, "os.stat " + public_path(path), lambda: typed_stat(os.stat(path)))
    run(section, [STAT, "-f", FORMAT, path], stat_view)
    for options in ("-lde", "-lden"):
        run(section, [LS, options, "--", path], listing)
    run(section, [XATTR, path], attributes)
    security = run(section, [XATTR, "-px", SECURITY, path], security_view)
    if with_marker:
        run(section, [XATTR, "-px", MARKER, path], marker_view)
    return security


def show_tools(label, path, fd, with_marker=False):
    section = "M5:" + label
    observe(section, "os.fstat held", lambda: typed_stat(os.fstat(fd)))
    observe(section, "os.fstatvfs held", lambda: volume_info(fd))
    security = path_controls(section, path, with_marker)
    run(section, [STAT, "-f", FORMAT], stat_view, fd=fd)
    for input_fd in (fd, None):
        run(section, [STAT, "-L", "-f", FORMAT, "/dev/fd/0"], stat_view, fd=input_fd)
        for options in ("-lde", "-lden", "-Hlde", "-Hlden"):
            run(section, [LS, options, "--", "/dev/fd/0"], listing, fd=input_fd)
        run(section, [XATTR, "/dev/fd/0"], attributes, fd=input_fd)
        run(section, [XATTR, "-px", SECURITY, "/dev/fd/0"], security_view, fd=input_fd)
        if with_marker:
            run(section, [XATTR, "-px", MARKER, "/dev/fd/0"], marker_view, fd=input_fd)
    return security


def acl_flag_control(path, raw):
    section = "M1:acl-level-flag"
    original = hex_payload(raw) if raw is not None else None
    layout = filesec_layout(original)
    if layout is None or layout[1] != 1:
        emit("gap", section=section, reason="flag-only write requires one readable kauth_filesec ACE")
        return
    order, _ = layout
    flags = int.from_bytes(original[40:44], order)
    no_inherit = 1 << 17
    if flags != 0:
        emit("gap", section=section, reason="flag-only write requires a verified zero-flags control")
        return
    if (not everyone_uuid or original[44:60].hex() != everyone_uuid.replace("-", "").lower()
            or int.from_bytes(original[60:64], order) != 2
            or int.from_bytes(original[64:68], order) != 1 << 4):
        emit("gap", section=section, reason="flag-only write requires a verified everyone deny-delete entry")
        return
    # Alter just KAUTH_ACL_NO_INHERIT in a blob read from this disposable
    # directory. Never invent an owner, group or ACE payload.
    changed = original[:40] + no_inherit.to_bytes(4, order) + original[44:]
    result = run(section, [XATTR, "-wx", SECURITY, changed.hex(), path])
    if result is None:
        emit("gap", section=section, reason="Apple xattr rejected flag-only write")
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        after = show_tools("acl-level-flag-after", path, fd)
        actual = hex_payload(after) if after is not None else None
        emit("acl-flag-control", section=section, accepted_write=result is not None,
             isolated_flag_round_trip=actual == changed, readback_available=actual is not None)
    finally:
        os.close(fd)


def tool_path_cases(root):
    cases = {
        "acl-free": [],
        "deny": [("+a", "group:everyone deny delete")],
        "deny-two-rights": [("+a", "group:everyone deny delete,search")],
        "directory-inherit": [("+a", "group:everyone deny delete,directory_inherit")],
        "inherited": [("+ai", "group:everyone deny delete")],
        "allow": [("+a", "group:everyone allow list")],
        "ordered-two": [("+a", "group:everyone deny delete"), ("+a", "user:" + account + " allow list")],
        "acl-level-flag": [("+a", "group:everyone deny delete")],
    }
    complete = True
    for case, entries in cases.items():
        path = os.path.join(root, case)
        section = "M1:" + case
        try:
            run(section, ["/bin/mkdir", "-m", "700", path], required=True)
            run(section, ["/bin/chmod", "-N", path], required=True)
            for mode, entry in entries:
                run(section, ["/bin/chmod", mode, entry, path], required=True)
            fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            try:
                raw = show_tools(case, path, fd)
                if case == "directory-inherit":
                    child_path = os.path.join(path, "inherited-child")
                    run(section, ["/bin/mkdir", "-m", "700", child_path], required=True)
                    child_fd = os.open("inherited-child", os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=fd)
                    try:
                        show_tools("actual-inherited-child", child_path, child_fd)
                    finally:
                        os.close(child_fd)
            finally:
                os.close(fd)
            if case == "acl-level-flag":
                acl_flag_control(path, raw)
        except Interrupted:
            raise
        except (OSError, Incomplete) as err:
            emit("incomplete", section=section, error=type(err).__name__, errno=getattr(err, "errno", None))
            complete = False
    return complete


def search_probes(path, fd):
    section = "M4:search"
    supports_effective = os.access in os.supports_effective_ids
    supports_dir_fd = os.access in os.supports_dir_fd
    emit("capabilities", section=section, access_effective_ids=supports_effective,
         access_dir_fd=supports_dir_fd, nofile=list(resource.getrlimit(resource.RLIMIT_NOFILE)))
    if not (supports_effective and supports_dir_fd):
        emit("gap", section=section, reason="CPython lacks the combined effective-ID and dir_fd access interface")
    for mode in ("0100", "0400", "0700"):
        run(section, ["/bin/chmod", mode, path], required=True)
        run(section, ["/bin/test", "-x", path])
        if supports_effective and supports_dir_fd:
            observe(section, "os.access('.', X_OK, dir_fd=held, effective_ids=True)",
                    lambda: os.access(".", os.X_OK, dir_fd=fd, effective_ids=True))
        observe(section, "open sentinel relative to held",
                lambda: open_marker(fd))


def open_marker(fd):
    child = os.open("sentinel", os.O_RDONLY | os.O_NOFOLLOW, dir_fd=fd)
    try:
        return typed_stat(os.fstat(child))
    finally:
        os.close(child)


def create_marker(fd):
    child = os.open("sentinel", os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=fd)
    os.close(child)


def relative_operations(fd):
    section = "M4:relative"
    observe(section, "open sentinel relative to held", lambda: open_marker(fd), required=True)
    observe(section, "mkdir child relative to held", lambda: os.mkdir("child", 0o700, dir_fd=fd), required=True)
    observe(section, "rename sentinel to renamed within held",
            lambda: os.rename("sentinel", "renamed", src_dir_fd=fd, dst_dir_fd=fd), required=True)
    observe(section, "unlink renamed relative to held", lambda: os.unlink("renamed", dir_fd=fd), required=True)
    observe(section, "rmdir child relative to held", lambda: os.rmdir("child", dir_fd=fd), required=True)


def changed_fixture(root):
    active, parked = (os.path.join(root, leaf) for leaf in ("active", "parked"))
    for path in (active, parked):
        run("M4:setup", ["/bin/mkdir", "-m", "700", path], required=True)
        run("M4:setup", ["/bin/chmod", "-N", path], required=True)
    run("M4:setup", [XATTR, "-w", MARKER, "original", active], required=True)
    run("M4:setup", [XATTR, "-w", MARKER, "replacement", parked], required=True)
    run("M4:setup", ["/bin/chmod", "+a", "group:everyone allow list", parked], required=True)
    fd = os.open(active, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        observe("M4:setup", "create sentinel relative to held", lambda: create_marker(fd), required=True)
        search_probes(active, fd)
        missing = os.path.join(root, "missing")
        for options in ("-lde", "-lden"):
            run("M5:missing", [LS, options, "--", missing], listing)
        run("M5:missing", [XATTR, "-px", SECURITY, missing], security_view)
        show_tools("before", active, fd, with_marker=True)
        run("M4:same-inode", ["/bin/chmod", "+a", "group:everyone deny delete", active], required=True)
        show_tools("after-acl-change", active, fd, with_marker=True)
        original = os.path.join(root, "original")
        # Clear the deny-delete ACE before the rename, then restore it on
        # the original pathname. The held fd stays open throughout.
        run("M4:replace", ["/bin/chmod", "-N", active], required=True)
        observe("M4:replace", "rename active to original by path", lambda: os.rename(active, original), required=True)
        observe("M4:replace", "rename parked to active by path", lambda: os.rename(parked, active), required=True)
        run("M4:replace", ["/bin/chmod", "+a", "group:everyone deny delete", original], required=True)
        show_tools("after-replacement", active, fd, with_marker=True)
        path_controls("M5:original-at-new-path", original, with_marker=True)
        # Reopen the replacement as a known-different descriptor control.
        replacement_fd = os.open(active, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
            show_tools("replacement-held", active, replacement_fd, with_marker=True)
        finally:
            os.close(replacement_fd)
        relative_operations(fd)
        observe("M4:relative", "count replacement entries by path",
                lambda: len(os.listdir(active)), required=True)
    finally:
        os.close(fd)


def cleanup_dir(parent_fd, leaf, path, subdirs):
    try:
        entry = os.stat(leaf, dir_fd=parent_fd, follow_symlinks=False)
    except FileNotFoundError:
        return True
    if not stat.S_ISDIR(entry.st_mode) or entry.st_uid != os.geteuid() or not os.path.samestat(entry, os.lstat(path)):
        emit("cleanup", status="unexpected-type", path=public_path(path))
        return False
    # A directory might still have the 0400 search test mode or an
    # inherited delete denial. Restore access and clear the ACL before removal.
    run("cleanup", ["/bin/chmod", "0700", path])
    run("cleanup", ["/bin/chmod", "-N", path])
    directory_fd = os.open(leaf, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent_fd)
    try:
        complete = True
        for child, grandchildren in subdirs.items():
            try:
                removed = cleanup_dir(directory_fd, child, os.path.join(path, child), grandchildren)
            except OSError as err:
                emit("cleanup", status="unavailable", path=public_path(os.path.join(path, child)), errno=err.errno)
                removed = False
            complete = removed and complete
        for marker in ("sentinel", "renamed"):
            marker_path = os.path.join(path, marker)
            try:
                marker_info = os.stat(marker, dir_fd=directory_fd, follow_symlinks=False)
            except FileNotFoundError:
                continue
            if (not stat.S_ISREG(marker_info.st_mode) or marker_info.st_uid != os.geteuid()
                    or marker_info.st_nlink != 1 or not os.path.samestat(marker_info, os.lstat(marker_path))):
                emit("cleanup", status="unexpected-type", path=public_path(marker_path))
                complete = False
                continue
            run("cleanup", ["/bin/chmod", "-N", marker_path])
            try:
                os.unlink(marker, dir_fd=directory_fd)
                emit("cleanup", status="removed", path=public_path(marker_path))
            except OSError as err:
                emit("cleanup", status="unavailable", path=public_path(marker_path), errno=err.errno)
                complete = False
    finally:
        os.close(directory_fd)
    try:
        os.rmdir(leaf, dir_fd=parent_fd)
    except OSError as err:
        emit("cleanup", path=public_path(path), status="unavailable", errno=err.errno)
        return False
    emit("cleanup", path=public_path(path), status="removed")
    return complete


def scratch_tree():
    children = {name: {} for name in FIXTURE_CHILDREN}
    entries = {name: children for name in ACL_CASES + CHANGE_DIRS}
    return {**entries, **children}


def held_identity(fd):
    info = os.fstat(fd)
    try:
        fsid = getattr(os.fstatvfs(fd), "f_fsid", None)
    except OSError:
        fsid = None
    return fsid, info.st_dev, info.st_ino


def compare_home(home_fd, target_fd):
    section = "M3:home-ancestor"
    parent_fd = os.open("..", os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=target_fd)
    try:
        def compare(left, right):
            one, two = held_identity(left), held_identity(right)
            return dict(same_dev_ino=one[1:] == two[1:],
                        same_statvfs_fsid=one[0] == two[0] if one[0] is not None and two[0] is not None else None,
                        same_reported_tuple=one == two if one[0] is not None and two[0] is not None else None)
        observe(section, "compare OS home with target's held parent", lambda: compare(home_fd, parent_fd))
        observe(section, "compare OS home with target itself", lambda: compare(home_fd, target_fd))
        os.mkdir("unrelated", 0o700, dir_fd=target_fd)
        unrelated_fd = os.open("unrelated", os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=target_fd)
        try:
            observe(section, "compare off-chain directory with target's held parent",
                    lambda: compare(unrelated_fd, parent_fd))
        finally:
            os.close(unrelated_fd)
        for index, spelling in enumerate(alternate_home_spellings(home), 1):
            remember_private(spelling)
            def equivalent():
                alternate_fd = os.open(spelling, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
                try:
                    return compare(alternate_fd, parent_fd)
                finally:
                    os.close(alternate_fd)
            observe(section, "compare held alternate home spelling " + str(index), equivalent)
    finally:
        os.close(parent_fd)


def under_system_tmp(path):
    temporary = set()
    for spelling in ("/tmp", "/private/tmp", "/System/Volumes/Data/private/tmp"):
        try:
            info = os.stat(spelling)
        except FileNotFoundError:
            continue
        temporary.add((info.st_dev, info.st_ino))
    if not temporary:
        raise Incomplete("could not identify system temporary ancestry")
    while path != "/":
        info = os.stat(path)
        if (info.st_dev, info.st_ino) in temporary:
            return True
        path = os.path.dirname(path)
    return False


def inspect_host_names():
    hostname_view(os.fsencode(os.uname().nodename))
    for key in ("HostName", "LocalHostName", "ComputerName"):
        run("privacy", ["/usr/sbin/scutil", "--get", key], hostname_view)


def local_search_form(raw):
    lines = sorted(raw.splitlines(keepends=True))
    if len(lines) != 3:
        return None
    custom, active, policy = lines
    if active != b"SearchPath: /Local/Default\n" or policy != f"SearchPolicy: {LOCAL_SEARCH_POLICY}\n".encode("ascii"):
        return None
    if custom == b"CSPSearchPath: /Local/Default\n":
        return "explicit-local"
    if custom == b"CSPSearchPath:\n":
        return "empty-custom-nsp"
    return None


def directory_snapshot(phase):
    section = "local-directory:" + phase
    present_nodes = []
    for node in DIRECTORY_SEARCH_NODES:
        raw = run(section, [DSCL, node, "-read", "/", "CSPSearchPath", "SearchPath", "SearchPolicy"],
                  lambda data: {"local_only": local_search_form(data) is not None},
                  required=True, allow_missing_dscl_source=node != "/Search")
        if raw is None:
            emit("directory_search", section=section, node=node, available=False)
            continue
        form = local_search_form(raw)
        if form is None:
            raise Incomplete("directory search policy or path is not an accepted local form")
        present_nodes.append((node, form, LOCAL_SEARCH_POLICY))
        emit("directory_search", section=section, node=node, available=True, form=form, search_policy=LOCAL_SEARCH_POLICY,
             custom_path="/Local/Default" if form == "explicit-local" else "", active_path="/Local/Default")
    return tuple(present_nodes)


def measure():
    global fixture, cleaning
    inspect_host_names()
    for option, pattern in [("-productVersion", r"[0-9.]+"), ("-buildVersion", r"[0-9A-Za-z]+")]:
        run("venue", ["/usr/bin/sw_vers", option], lambda b: field_lines(b, re.compile(pattern)), required=True)
    run("venue", ["/usr/bin/uname", "-m"], lambda b: field_lines(b, re.compile(r"arm64|x86_64")), required=True)
    has_home = read_account()
    run("M3", ["/sbin/mount"], mount_rows)
    for path in SYSTEM_PATHS:
        inspect_path(path)
    for left, right in [("/var", "/private/var"), ("/Users", "/System/Volumes/Data/Users"),
                        ("/private", "/System/Volumes/Data/private"), ("/tmp", "/private/tmp"),
                        ("/private/tmp", "/System/Volumes/Data/private/tmp")]:
        compare_alias(left, right)
    if not has_home:
        raise Incomplete("no unambiguous typed local UID and home for disposable fixtures")
    inspect_path(home)

    resolved = os.path.realpath(home)
    remember_private(resolved)
    home_fd = os.open(home, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    created = False
    try:
        info = os.fstat(home_fd)
        if (info.st_uid != os.geteuid() or stat.S_IMODE(info.st_mode) & 0o7022
                or not os.path.samestat(info, os.lstat(resolved))
                or under_system_tmp(resolved)):
            raise Incomplete("home unsuitable for creating private fixtures")
        leaf = ".ironafs-measure-356." + os.urandom(12).hex()
        fixture = os.path.join(resolved, leaf)
        remember_private(fixture)
        remember_private(leaf)
        checkpoint()
        os.mkdir(leaf, 0o700, dir_fd=home_fd)
        created = True
        # The signal handler only latches a signal, so the successful
        # mkdir is registered before the next interrupt checkpoint.
        root_fd = os.open(leaf, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=home_fd)
        try:
            root_info = os.fstat(root_fd)
            emit("fixture", action="exclusive mkdir below the held OS home", path="<fixture>",
                 metadata=typed_stat(root_info))
            if stat.S_IMODE(root_info.st_mode) != 0o700 or root_info.st_uid != os.geteuid():
                raise Incomplete("fixture root has unexpected mode or owner")
            run("fixture", ["/bin/chmod", "-N", fixture], required=True)
            compare_home(home_fd, root_fd)
            cases_complete = tool_path_cases(fixture)
            changed_fixture(fixture)
            if not cases_complete:
                raise Incomplete("one or more required ACL fixtures could not be measured")
        finally:
            os.close(root_fd)
    finally:
        try:
            if created:
                cleaning = True
                if not cleanup_dir(home_fd, leaf, fixture, scratch_tree()):
                    raise Incomplete("fixture cleanup incomplete")
        finally:
            os.close(home_fd)
    if received_signal is not None:
        raise Interrupted("interrupted by signal " + str(received_signal))


def stop(signum, _frame):
    global received_signal
    received_signal = signum


def main():
    for signal_number in SIGNALS:
        signal.signal(signal_number, stop)
    os.umask(0o077)
    emit("begin", utc=utc(), probe="measure-356.sh", invocation="/bin/sh probes/measure-356.sh --local-directory",
         python="/usr/bin/python3 -I -S -B -", child_environment={"LC_ALL": "C", "TZ": "UTC0"},
         child_cwd="/", stdout_limit=STDOUT_LIMIT, stderr_limit=STDERR_LIMIT, deadline_seconds=DEADLINE)
    status = 0
    directory_before = None
    try:
        if sys.argv[1:] != ["--local-directory"]:
            raise Incomplete("expected --local-directory")
        if sys.platform != "darwin" or os.geteuid() == 0:
            raise Incomplete("expected an unprivileged macOS run account")
        directory_before = directory_snapshot("before")
        measure()
    except Incomplete as err:
        emit("incomplete", reason=str(err))
        status = 1
    except BaseException as err:
        # Do not print exception messages or tracebacks containing private data.
        emit("incomplete", error=type(err).__name__, errno=getattr(err, "errno", None))
        status = 1
    if directory_before is not None:
        try:
            directory_matches = directory_snapshot("after") == directory_before
        except BaseException:
            directory_matches = False
        if not directory_matches:
            with contextlib.suppress(OSError):
                sys.stderr.write("measure-356: transcript withheld by final directory check\n")
            return 1
    if received_signal is not None:
        status = 1
    emit("end", utc=utc(), exit_status=status, production_verdict="none")
    publish_error = publish()
    if publish_error:
        with contextlib.suppress(OSError):
            sys.stderr.write("measure-356: " + publish_error + "\n")
        return 1
    return status


sys.exit(main())
PY
