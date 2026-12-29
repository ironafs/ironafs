# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Measure what a FUSE server's reply write does when its connection is aborted
while the write is in progress. Raw values only; README.md explains them.

x86-64 or arm64 Linux, root, in a machine that is thrown away afterwards."""
import argparse
import ctypes
import errno
import hashlib
import json
import os
import select
import signal
import struct
import sys
import time

GUARD = "/etc/ironafs-throwaway-machine"
CONNECTIONS = "/sys/fs/fuse/connections"
PAGE = 4096
LOOKUP, FORGET, GETATTR, OPEN, READ = 1, 2, 3, 14, 15
RELEASE, FLUSH, INIT, INTERRUPT, DESTROY, BATCH_FORGET, STATX = 18, 25, 26, 36, 38, 42, 52


def call_numbers(machine):
    """write, writev, umount2 as /proc/PID/task/TID/syscall shows them, or None."""
    return {"x86_64": (1, 20, 166), "aarch64": (64, 66, 39)}.get(machine)


SYS_WRITE, SYS_WRITEV, SYS_UMOUNT2 = call_numbers(os.uname().machine) or (None,) * 3
MNT_FORCE, MNT_DETACH = 1, 2
LONG = 100_000  # seconds an entry or attribute stays valid
CACHED = {"cached": LONG, "cached attr 0": 0}  # scenario: attr_valid
MS = 1_000_000


# ---- pure parts ----------------------------------------------------------

def parse_request(raw):
    """(opcode, unique, nodeid, body) of one request."""
    if len(raw) < 40:
        raise ValueError("short header")
    length, opcode, unique, nodeid = struct.unpack_from("<IIQQ", raw)
    if length != len(raw):
        raise ValueError("wrong length")
    return opcode, unique, nodeid, raw[40:]


def reply(unique, payload=b"", error=0):
    return struct.pack("<IiQ", 16 + len(payload), -error, unique) + payload


def attr(ino, mode, size):
    return struct.pack("<6Q10I", ino, size, 8, 0, 0, 0, 0, 0, 0, mode, 1, 0, 0, 0, PAGE, 0)


def node_attr(node):
    return attr(1, 0o040555, 0) if node == 1 else attr(node, 0o100444, PAGE)


def attr_out(node, valid=LONG):
    return struct.pack("<QII", valid, 0, 0) + node_attr(node)


def entry(node, size, valid=LONG):
    """`valid` is for the attributes; the name always stays valid."""
    return struct.pack("<4Q2I", node, 0, LONG, valid, 0, 0) + attr(node, 0o100444, size)


def open_out(direct=False):
    """No open flag: reads go through the page cache. Bit 0 asks for direct I/O."""
    return struct.pack("<QII", 0, int(direct), 0)


def init_out(body):
    """No flag is chosen and no read-ahead, so a read of one page is one READ."""
    major, minor = struct.unpack_from("<II", body)
    if major != 7:
        raise ValueError("protocol major %d" % major)
    return struct.pack("<4I2H2I", 7, min(minor, 40), 0, 0, 12, 9, PAGE, 1) + bytes(36)


def read_range(body):
    return struct.unpack_from("<QI", body, 8)


def marker(scenario, abort, number):
    text = ("<%s/%s/%d>" % (scenario, abort, number)).encode()
    return (text * (PAGE // len(text) + 1))[:PAGE]


def fallback(expected):
    """What M's server gives for every READ but the first. So the marker can only come
    from the reply under test, or from a page that this reply filled."""
    return bytes(reversed(expected))


def classify(data, expected):
    if not data:
        return "end of file"
    if len(data) != len(expected):
        return "short"
    if data == expected:
        return "marker"
    if data == fallback(expected):
        return "fallback"
    return "zeros" if data == bytes(len(data)) else "other"


def parse_sample(text):
    """One reading of /proc/PID/task/TID/syscall, as proc(5) describes it."""
    words = text.split()
    if words == ["running"]:
        return {"state": "running"}
    try:
        number, rest = int(words[0]), [int(w, 16) for w in words[1:]]
    except (ValueError, IndexError):
        return {"state": "unreadable"}
    if number == -1 and len(rest) == 2:
        return {"state": "no call"}
    if len(rest) != 8:
        return {"state": "unreadable"}
    return {"state": "call", "nr": number, "args": rest[:6]}


def same_write(sample, expect):
    return (sample["state"] == "call" and sample["nr"] == expect["nr"]
            and sample["args"][:len(expect["args"])] == expect["args"])


# ---- the verdict: from the values of one result line alone ---------------------
#
# Each function gives the reason why the moment under test was not reached, or None.
# A sample has two times: from just before it was read ("from") and from just after. The
# first one must be after the abort's end, the second one before the abort or the release.

ABORTED = {"umount": 0, "file": 1}  # what a complete abort call returns
WATCH = {"A": 0.3, "B": 3}  # s from the abort's received end, then the page is released
HELD_FOR = {"A": 290, "B": 2900}  # ms at least from the abort's end to the last sample
STEP = 0.01  # s of sleep between two samples


def shows_write(r, row):
    return same_write(row["sample"], {"nr": r["expect"][0], "args": r["expect"][1]})


def older(r):
    """Whether an earlier probe made the line."""
    return "ended_early" not in r


def last_from(row):
    """When the reading of a row's last sample began. Older files do not say it. But the
    program slept between two samples, so it was not before the time given here. One
    sample alone gives no such time."""
    if "last_from" in row:
        return row["last_from"]
    return row["first"] + STEP * 1000 * (row["n"] - 1) if row["n"] > 1 else float("-inf")


def held_before(r):
    """Two samples of the same write, 50 ms apart, the later one the last before the abort
    (in the control, before the release)."""
    limit = r["release"] if r["scenario"] == "control" else r["abort_call"]["start"]
    rows = r["before"]
    if sum(row["n"] for row in rows) < 2:
        return "fewer than two samples before the abort"
    pair = rows[-2:] if rows[-1]["n"] == 1 else rows[-1:]
    earlier = pair[0]["last"] if len(pair) == 2 else pair[0]["first"]
    if rows[-1].get("last_from", rows[-1]["last"]) - earlier < 50:
        return "samples less than 50 ms apart"
    if not all(shows_write(r, row) for row in pair):
        return "the write was not in flight before the abort"
    if rows[-1]["last"] > limit:  # one process noted both in order: equal is only rounding
        return "the last sample before the abort came too late"
    asked = r["slow_page_asked_for"]
    if asked is None or asked is False or asked >= limit:
        return "H did not get the READ for the page before the abort"
    if any(e["opcode"] == READ for e in r["slow_reply_errors"]):
        return "H could not give the page"
    return None


def held_after(r):
    """The last sample before the release shows the write, long enough after the abort had
    returned. For an older file, reduce.py gives the time that is certain."""
    if not r["after"] or not shows_write(r, r["after"][-1]):
        return "the last sample before the release does not show the write"
    last = r["after"][-1]
    least = 0 if older(r) else HELD_FOR[r["scenario"]]
    if last_from(last) <= r["abort_call"]["end"] + least:
        return "no sample shows the write long enough after the abort had returned"
    if last["last"] > r["release"]:
        return "the last sample came after the release"
    if r["write"]["end"] <= r["release"]:
        return "the write ended before the release"
    if not r["returned_before_release"]["first_read"]:
        return "the waiting read did not end before the release"
    return None


def waiting_read(r, held):
    """The read waited when the abort began, and ended before the release."""
    if not held["abort_call"]["start"] < r["first_read"]["end"] < held["release"]:
        return "the waiting read did not end between the abort and the release"
    return None


def control(r):
    """The held write then delivered this very reply."""
    if r["write"]["ret"] != 16 + PAGE or r["write"]["end"] <= r["release"]:
        return "the write did not return its whole length after the release"
    if r["first_read"].get("content") != "marker" or r["first_read"]["end"] <= r["release"]:
        return "the first read did not get the marker after the release"
    return None


def abort_first(r):
    if r["abort_call"]["end"] >= r["write"]["start"]:
        return "the write did not start after the abort"
    if r["first_read"]["end"] <= r["abort_call"]["start"]:
        return "the waiting read ended before the abort"
    return None


def in_fstat(r):
    """How many requests for attributes came during the fstat before the first read."""
    stat = r["stat_call"]
    return sum(stat["start"] <= a["t"] <= stat["end"] for a in r["attr_requests"])


def cached(r):
    """The page was in the page cache: two reads, one after the other and both before the
    abort, got the marker, and the server had seen only the one READ that filled the page.
    The later read began when the abort had returned and the server had seen the
    connection's end."""
    first, second = r["first_read"], r["cached_read"]
    if any(read.get("content") != "marker" for read in (first, second)) \
            or r["read_requests"] != 1:
        return "the page was not shown to be cached before the abort"
    if second["start"] < first["end"]:
        return "the cached read did not start after the first read"
    if r["cached_read"]["end"] >= r["abort_call"]["start"]:
        return "the cached read did not end before the abort"
    if r["later_read"]["start"] <= r["device_end"]["t"]:
        return "the later read did not start after the end of the connection"
    if "mapped_read" in r:  # only the first runs had no mapping
        touch = r["mapped_read"]
        if touch["start"] <= max(r["abort_call"]["end"], r["device_end"]["t"]):
            return "the mapping was not touched after the abort"
        if touch["start"] < r["later_read"]["end"]:
            return "the mapping was touched before the later read had ended"
        # SIGALRM is the time limit of the process that touches the mapping.
        if touch["signal"] == "SIGALRM":
            return "the mapped read did not end in time"
        if touch.get("exit") or (touch["content"] is None) == (touch["signal"] is None):
            return "the mapped read left neither a result nor a signal alone"
    if r["scenario"] == "cached attr 0" and not in_fstat(r):
        return "the attributes were not asked for again"
    return None


def judge(r, held=None):
    """(verdict, reason) of one result line. `held` is the line of A that a line of C
    belongs to. `reached` says that the moment under test was reached and that all calls
    ended. What the calls returned is a result, except in the control. `older` is for a
    line of an earlier probe: it passes every rule that it can answer, but does not record
    whether a process of the probe ended early, nor when the reading of a sample began."""
    scenario, source = r["scenario"], held if r["scenario"] == "C" else r
    if source.get("ended_early") or source.get("stuck"):
        return "failed", "a process of the probe ended early, or could not be ended"
    passed = ("older", "the file does not record all that the rules ask for") \
        if older(source) else ("reached", "")
    if scenario == "unknown id":
        return passed if r["write"] else (
            "not observed", "the write did not end while the page was withheld")
    if any(row["sample"]["state"] == "denied" for row in source["before"] + source["after"]):
        return "failed", "a sample was denied"
    if not older(source) and any(not {"first_from", "last_from"} <= set(row)
                                 for row in source["before"] + source["after"]):
        return "failed", "a sample lacks the time from before it was read"
    ends = {"write": source["write"]}
    if scenario != "control":
        ends["abort call"] = end = source["abort_call"]
        if end and end["ret"] != ABORTED[source["abort"]]:
            return "failed", "the abort call returned %d, %s" % (end["ret"], end["errno"])
    if scenario != "A":  # A's reads are judged in the line of C
        ends.update({"first read": r["first_read"], "later read": r["later_read"]})
    if scenario in CACHED:
        ends["cached read"] = r["cached_read"]
    if scenario in CACHED and ("mapped_read" in r or not older(r)):
        ends["mapped read"] = r.get("mapped_read")
    for name, event in ends.items():
        if event is None:
            return "not observed", "the %s did not end in time" % name
    if scenario != "control":
        seen = source["device_end"]
        if not seen or seen["errno"] != "ENODEV" or seen["t"] <= end["start"]:
            return "not observed", "the server did not see the end of the connection"
        if scenario != "A" and r["later_read"]["start"] <= end["end"]:
            return "not observed", "the later read did not start after the abort"
        if scenario != "A" and r["later_read"]["start"] <= source["write"]["end"]:
            return "not observed", "the later read did not start after the write had ended"
    if scenario == "control":
        reason = held_before(r) or control(r)
    elif scenario == "D":
        reason = abort_first(r)
    elif scenario in CACHED:
        reason = cached(r)
    else:
        reason = held_before(source) or held_after(source)
        if scenario != "A":
            reason = reason or waiting_read(r, source)
    return ("not observed", reason) if reason else passed


def exit_code(held, verdicts):
    """0 only if some arrangement passed its control rounds and no round failed."""
    return 0 if held and "failed" not in verdicts else 1


# ---- system calls --------------------------------------------------------

libc = ctypes.CDLL(None, use_errno=True)
libc.mmap.restype = ctypes.c_void_p
libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int,
                      ctypes.c_int, ctypes.c_long]
for _call in (libc.write, libc.writev):
    _call.restype = ctypes.c_ssize_t
libc.write.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t]
libc.writev.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_int]


def errname(number):
    return errno.errorcode.get(number, str(number)) if number else None


def checked(result):
    if result in (-1, ctypes.c_void_p(-1).value):
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))
    return result


def mount(source, target, kind, flags=0, data=None):
    checked(libc.mount(source, target.encode(), kind, ctypes.c_ulong(flags), data))


class Child:
    """A process with a line of commands to it and a line of events from it."""

    def __init__(self, body, *args):
        self.name = body.__name__
        event_r, self.event_w = os.pipe()
        self.command_r, command_w = os.pipe()
        self.pid = os.fork()
        if self.pid == 0:
            try:
                body(self, *args)
            except BaseException as e:  # reported, and the process ends
                self.emit("crash", error=repr(e))
            os._exit(0)
        os.close(self.event_w)
        os.close(self.command_r)
        self.event_r, self.command_w = event_r, command_w
        self.events, self.pending = [], b""

    def emit(self, name, **values):  # in the child
        os.write(self.event_w, json.dumps(dict(values, ev=name)).encode() + b"\n")

    def command(self):  # in the child
        if not os.read(self.command_r, 1):
            os._exit(0)

    def go(self):
        os.write(self.command_w, b"g")

    def poll(self, seconds=0.0):
        if select.select([self.event_r], [], [], seconds)[0]:
            self.pending += os.read(self.event_r, 65536)
            *lines, self.pending = self.pending.split(b"\n")
            self.events += [json.loads(line) for line in lines]

    def all(self, name):
        self.poll()
        return [e for e in self.events if e["ev"] == name]

    def wait(self, name, seconds, nth=0):
        """The nth event of that name, or None when the time is over."""
        end = time.monotonic() + seconds
        while len(self.all(name)) <= nth:
            if self.all("crash") or time.monotonic() > end:
                return None
            self.poll(0.01)
        return self.all(name)[nth]

    def ended_early(self):
        """Every child waits for commands until it is killed. So an end is a fault."""
        return bool(self.all("crash")) or os.waitid(
            os.P_PID, self.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is not None

    def sample(self):
        begin = time.monotonic_ns()
        try:
            with open("/proc/%d/task/%d/syscall" % (self.pid, self.pid)) as f:
                found = parse_sample(f.read())
        except OSError as e:
            found = {"state": "denied", "errno": errname(e.errno)}
        return {**found, "from": begin, "t": time.monotonic_ns()}


def timed_write(child, call, *args):
    begin = time.monotonic_ns()
    got = call(*args)
    code = ctypes.get_errno() if got < 0 else 0
    child.emit("write_end", start=begin, end=time.monotonic_ns(), ret=got, errno=errname(code))


def serve(child, device, content, slow_path=None, arrangement="", direct=False, wrong_id=False,
          attr_valid=LONG):
    """Serve one mount. With slow_path, the payload of the first READ's reply is
    the mapped page of that file, which is on the other mount. With wrong_id, that
    reply names a request that does not exist."""
    if slow_path:
        slow = os.open(slow_path, os.O_RDONLY)
        base = checked(libc.mmap(None, 2 * PAGE, 3, 0x22, -1, 0))
        page = checked(libc.mmap(base + PAGE, PAGE, 1, 0x11, slow, 0))  # shared, fixed
        child.emit("mapped")
    first = True
    while True:
        try:
            raw = os.read(device, 1 << 20)
        except OSError as e:
            if e.errno in (errno.ENOENT, errno.EINTR, errno.EAGAIN):
                continue
            child.emit("device_end", t=time.monotonic_ns(), errno=errname(e.errno))
            while True:  # the descriptor stays open: closing it would be another abort
                child.command()
        opcode, unique, node, body = parse_request(raw)
        if opcode in (FORGET, BATCH_FORGET, INTERRUPT):
            continue
        if opcode in (GETATTR, STATX):
            child.emit("attr_request", t=time.monotonic_ns(), opcode=opcode, node=node)
        if opcode == READ:
            offset, size = read_range(body)
            child.emit("read_request", t=time.monotonic_ns(), offset=offset, size=size)
            if first:
                child.command()
            if first and slow_path:
                first = False
                head = struct.pack("<IiQ", 16 + PAGE, 0, unique + (1 << 40) * wrong_id)
                start = page - 16
                ctypes.memmove(start, head, 16)
                if arrangement == "write":
                    args, number = (device, start, 16 + PAGE), SYS_WRITE
                    function = libc.write
                else:
                    vector = (ctypes.c_uint64 * 4)(start, 16, page, PAGE)
                    args = (device, ctypes.addressof(vector), 2)
                    number, function = SYS_WRITEV, libc.writev
                child.emit("write_start", t=time.monotonic_ns(), nr=number, args=args)
                timed_write(child, function, *args)
                continue
            first = False
            answer = reply(unique, content[offset:offset + size])
        elif opcode == INIT:
            answer = reply(unique, init_out(body))
        elif opcode == LOOKUP:
            answer = reply(unique, entry(2, PAGE, attr_valid)) if body == b"f\0" \
                else reply(unique, error=errno.ENOENT)
        elif opcode == GETATTR:
            answer = reply(unique, attr_out(node, attr_valid))
        elif opcode == OPEN:
            answer = reply(unique, open_out(direct))
        elif opcode in (FLUSH, RELEASE, DESTROY):
            answer = reply(unique)
        else:
            answer = reply(unique, error=errno.ENOSYS)
        try:
            os.write(device, answer)
        except OSError as e:
            child.emit("other_write_error", opcode=opcode, errno=errname(e.errno))


def read_mapping(child, page, expected):
    """Touch the page in a process of its own: a refused page is a signal, not an error."""
    begin = time.monotonic_ns()
    toucher = os.fork()
    if toucher == 0:
        signal.alarm(5)
        content = classify(ctypes.string_at(page, PAGE), expected)
        child.emit("mapped_content", content=content)
        os._exit(0)
    code = os.waitstatus_to_exitcode(os.waitpid(toucher, 0)[1])
    child.emit("mapped_read", start=begin, end=time.monotonic_ns(),
               signal=signal.Signals(-code).name if code < 0 else None, exit=max(code, 0))


def read_file(child, path, expected, mapped_after=0):
    """One read for each command. With mapped_after, the file is mapped before the first
    read, and the command after that many reads touches the mapping for the first time."""
    f = os.open(path, os.O_RDONLY)
    if mapped_after:
        page = checked(libc.mmap(None, PAGE, 1, 1, f, 0))  # to read, shared
        begin = time.monotonic_ns()
        os.fstat(f)  # shows whether a request for attributes would be counted
        child.emit("stat_call", start=begin, end=time.monotonic_ns())
    child.emit("opened")
    done = 0
    while True:
        child.command()
        if mapped_after and done == mapped_after:
            read_mapping(child, page, expected)
            continue
        done += 1
        begin, found = time.monotonic_ns(), {}
        try:
            data = os.pread(f, PAGE, 0)
            found = {"ret": len(data), "content": classify(data, expected)}
        except OSError as e:
            found = {"ret": -1, "errno": errname(e.errno)}
        child.emit("read_end", start=begin, end=time.monotonic_ns(), **found)


def abort(child, way, target, connection):
    f = os.open("%s/%s/abort" % (CONNECTIONS, connection), os.O_WRONLY)
    child.emit("ready", fd=f)
    child.command()
    begin = time.monotonic_ns()
    if way == "umount":
        got = libc.umount2(target.encode(), MNT_FORCE | MNT_DETACH)
    else:
        got = libc.write(f, b"1", 1)
    code = ctypes.get_errno() if got < 0 else 0
    child.emit("abort_end", start=begin, end=time.monotonic_ns(), ret=got, errno=errname(code))
    os.close(f)
    child.command()  # stays until it is killed


# ---- a round -------------------------------------------------------------

def new_mount(target):
    os.makedirs(target)
    known = set(os.listdir(CONNECTIONS))
    device = os.open("/dev/fuse", os.O_RDWR | os.O_CLOEXEC)
    data = b"fd=%d,rootmode=40000,user_id=0,group_id=0" % device
    mount(b"probe", target, b"fuse", 1 | 2 | 4, data)  # read-only, nosuid, nodev
    (connection,) = set(os.listdir(CONNECTIONS)) - known
    return device, connection


def squeeze(samples, origin):
    """Runs of equal samples become one row: the count, and for the first and the last one
    the times just before (`_from`) and just after it was read."""
    rows = []
    for s in samples:
        key = {k: v for k, v in s.items() if k not in ("t", "from")}
        begin, at = (round((s[k] - origin) / MS, 3) for k in ("from", "t"))
        if not rows or rows[-1]["sample"] != key:
            rows.append({"first_from": begin, "first": at, "n": 0, "sample": key})
        rows[-1].update(last_from=begin, last=at, n=rows[-1]["n"] + 1)
    return rows


def watch(sample, returned, hold, limit):
    """Samples until one began `hold` s after the abort's return was seen, however late
    that was. If it never returns: until one began after `limit` s."""
    samples, stop, seen = [], time.monotonic_ns() + limit * 1e9, False
    while not samples or samples[-1]["from"] <= stop:
        if samples:
            time.sleep(STEP)
        if not seen and returned():
            seen, stop = True, time.monotonic_ns() + hold * 1e9
        samples.append(sample())
    return samples


def one_round(where, arrangement, scenario, way, number, wait, direct):
    expected = marker(scenario, way, number)
    h_dir, m_dir = where + "/h", where + "/m"
    children, connections = [], []

    def start(body, *args):
        children.append(Child(body, *args))
        return children[-1]

    def need(value, what):
        if value is None:
            crash = [e for c in children for e in c.all("crash")]
            raise RuntimeError("no %s; %s" % (what, crash))
        return value

    record = {"arrangement": arrangement, "direct_io": direct, "scenario": scenario, "abort": way, "round": number}
    lines = [record]
    try:
        device, conn = new_mount(h_dir)
        connections.append(conn)
        holder = start(serve, device, expected)
        os.close(device)
        device, conn = new_mount(m_dir)
        connections.append(conn)
        server = start(serve, device, fallback(expected), h_dir + "/f", arrangement, direct,
                       scenario == "unknown id", CACHED.get(scenario, LONG))
        os.close(device)
        need(server.wait("mapped", wait), "mapping")
        reader = start(read_file, m_dir + "/f", expected, 3 if scenario in CACHED else 0)
        need(reader.wait("opened", wait), "open")
        aborter = start(abort, way, m_dir, conn)
        abort_fd = need(aborter.wait("ready", wait), "abort process")["fd"]
        reader.go()
        need(server.wait("read_request", wait), "READ")

        before, after, released = [], [], None
        if scenario == "D":
            holder.go()
            aborter.go()
            need(aborter.wait("abort_end", wait), "end of the abort")
            server.go()
            expect = need(server.wait("write_start", wait), "start of the write")
        elif scenario in CACHED:  # the page is read, and read again, before the abort
            holder.go()
            server.go()
            expect = need(server.wait("write_start", wait), "start of the write")
            need(reader.wait("read_end", wait), "end of the first read")
            reader.go()
            cached_read = need(reader.wait("read_end", wait, 1), "end of the cached read")
            aborter.go()
            need(aborter.wait("abort_end", wait), "end of the abort")
            server.wait("device_end", wait)  # the verdict looks at it
        elif scenario == "unknown id":  # returned before the slow page was asked for?
            server.go()
            expect = need(server.wait("write_start", wait), "start of the write")
            ended = server.wait("write_end", 3)
            record.update(slow_page_asked_for=bool(holder.all("read_request")),
                          write=ended and {k: ended[k] for k in ("ret", "errno")})
            return lines
        else:
            server.go()
            expect = need(server.wait("write_start", wait), "start of the write")
            holder.wait("read_request", wait)
            end = time.monotonic() + wait
            first = server.sample()
            while not same_write(first, expect) and not server.all("write_end") \
                    and time.monotonic() < end:
                first = server.sample()
            time.sleep(0.06)
            before = [first, server.sample()]
        if scenario in "AB":
            aborter.go()
            wanted = {"nr": SYS_UMOUNT2, "args": []} if way == "umount" \
                else {"nr": SYS_WRITE, "args": [abort_fd]}

            def returned():
                return bool(aborter.all("abort_end"))

            def sample():
                begun = same_write(aborter.sample(), wanted) or returned()
                return dict(server.sample(), begun=begun)

            after = watch(sample, returned, WATCH[scenario], wait)
            record["returned_before_release"] = {
                "write": bool(server.all("write_end")), "abort": bool(aborter.all("abort_end")),
                "first_read": bool(reader.all("read_end"))}
        if scenario != "D" and scenario not in CACHED:
            released = time.monotonic_ns()
            holder.go()
        write_end = server.wait("write_end", wait)
        first_read = reader.wait("read_end", wait)
        reader.go()
        later_read = reader.wait("read_end", wait, 2 if scenario in CACHED else 1)
        abort_end = device_end = None
        if scenario != "control":
            abort_end = aborter.wait("abort_end", wait)
            device_end = write_end and server.wait("device_end", wait)

        mapped_read = None
        # D and the cached scenarios released the page at once; this says if H was asked.
        asked = next(iter(holder.all("read_request")), None)
        if scenario in CACHED:
            reader.go()
            mapped_read = reader.wait("mapped_read", wait)

        origin = expect["t"]

        def shown(event):
            return event and {k: round((v - origin) / MS, 3) if k in ("start", "end", "t") else v
                              for k, v in event.items() if k != "ev"}

        if scenario in CACHED:
            content = reader.all("mapped_content")
            record.update(attr_valid_s=CACHED[scenario], cached_read=shown(cached_read),
                          stat_call=shown(reader.all("stat_call")[0]),
                          attr_requests=[shown(e) for e in server.all("attr_request")],
                          mapped_read=mapped_read and dict(
                              shown(mapped_read), content=content[0]["content"] if content else None))
        record.update(
            slow_page_asked_for=asked and round((asked["t"] - origin) / MS, 3),
            expect=[expect["nr"], expect["args"]],
            before=squeeze(before, origin), after=squeeze(after, origin),
            abort_call=shown(abort_end), write=shown(write_end),
            release=released and round((released - origin) / MS, 3),
            slow_reply_errors=holder.all("other_write_error"),
            device_end=shown(device_end))
        reads = {"first_read": shown(first_read), "later_read": shown(later_read),
                 "read_requests": len(server.all("read_request"))}
        if scenario == "A":  # C is what the reader saw in the same round
            lines.append(dict({k: record[k] for k in ("arrangement", "direct_io", "abort", "round")},
                              scenario="C", **reads))
        else:
            record.update(reads)
    except (OSError, RuntimeError, ValueError) as e:
        record.update(verdict="failed", reason=repr(e))
    finally:
        record["ended_early"] = [c.name for c in children if c.ended_early()]
        for conn in connections:
            try:
                with open("%s/%s/abort" % (CONNECTIONS, conn), "w") as f:
                    f.write("1")
            except OSError:
                pass  # an unmounted connection has no such file any more
        stuck = end_all(children)
        for target in (m_dir, h_dir):
            libc.umount2(target.encode(), MNT_FORCE | MNT_DETACH)
        if stuck:
            record["stuck"] = stuck
    return lines


def end_all(children):
    for c in children:
        os.kill(c.pid, signal.SIGKILL)
    end, left = time.monotonic() + 5, list(children)
    while left and time.monotonic() < end:
        left = [c for c in left if os.waitpid(c.pid, os.WNOHANG)[0] == 0]
        time.sleep(0.005)
    for c in children:
        os.close(c.event_r)
        os.close(c.command_w)
    return [{"pid": c.pid, "sample": c.sample()} for c in left]


def rounds(out, arguments):
    """The exit code."""
    os.makedirs("/run/ironafs-probe", exist_ok=True)
    mount(b"tmpfs", "/run/ironafs-probe", b"tmpfs")  # gone with this mount namespace

    verdicts, passed = [], False

    def run(arrangement, scenario, way, number):
        where = "/run/ironafs-probe/%s-%s-%s-%d" % (arrangement, scenario, way, number)
        lines = one_round(where, arrangement, scenario, way, number, arguments.wait,
                          arguments.direct)
        for line in lines:
            if "verdict" not in line:  # else the round broke off
                line.update(zip(("verdict", "reason"), judge(line, lines[0])))
            os.write(out, json.dumps(line).encode() + b"\n")
            verdicts.append(line["verdict"])
        return lines[0]["verdict"] == "reached"

    numbers = range(1, arguments.rounds + 1)
    for arrangement in arguments.arrangement.split(","):
        held = [run(arrangement, "control", "none", n) for n in numbers]
        passed = bool(held) and all(held)
        if not passed:
            continue  # the write was not held: the next arrangement
        for n in numbers:
            run(arrangement, "unknown id", "none", n)
        for way in ("umount", "file"):
            # Direct I/O does not fill the page cache, so there is nothing to read again.
            for scenario in ("A", "B", "D") + (() if arguments.direct else tuple(CACHED)):
                for n in numbers:
                    run(arrangement, scenario, way, n)
        break
    return exit_code(passed, verdicts)


def inside(out, arguments):
    """Process 1 of a process namespace of its own, in a mount namespace of its own."""
    mount(b"none", "/", None, 0x4000 | 0x40000)  # recursive, private
    mount(b"proc", "/proc", b"proc")
    os.close(os.open("/dev/fuse", os.O_RDWR))
    if not os.path.isdir(CONNECTIONS) or not os.path.ismount(CONNECTIONS):
        mount(b"fusectl", CONNECTIONS, b"fusectl")
    return rounds(out, arguments)


def still_there():
    """Processes of an inner namespace: number, state and current system call."""
    found = []
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            with open("/proc/%s/status" % pid) as f:
                status = dict(line.split(":\t", 1) for line in f if ":\t" in line)
            if len(status["NSpid"].split()) > 1:
                with open("/proc/%s/syscall" % pid) as f:
                    found.append([int(pid), status["State"].strip(), f.read().strip()])
        except (OSError, KeyError):
            continue
    return found


def stop_group(leader, seconds):
    """Kill the leader's process group and wait, not without end, until it is gone."""
    try:
        os.killpg(leader, signal.SIGKILL)
    except ProcessLookupError:
        pass  # the loop finds it gone
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            os.waitpid(leader, os.WNOHANG)
        except ChildProcessError:
            pass  # reaped before; the rest of the group may still be ending
        try:
            os.killpg(leader, 0)
        except ProcessLookupError:
            return True
        except PermissionError:
            pass  # macOS says so while only a zombie is left
        time.sleep(0.01)
    return False


def run_group(body, limit, list_left, note):
    """Run body in a process group of its own. Its exit code; or 3 when the limit, SIGTERM
    or SIGINT (the group does not get the terminal's) came first and the group was killed."""
    begin, asked = time.monotonic(), []

    def elapsed():
        return round(time.monotonic() - begin, 1)

    old = {n: signal.signal(n, lambda number, _: asked.append(number))
           for n in (signal.SIGTERM, signal.SIGINT)}  # before the fork: no gap
    leader = os.fork()
    if leader == 0:
        os.setpgid(0, 0)  # one group for all processes of the run: all can be ended at once
        for number, handler in old.items():
            signal.signal(number, handler)
        code = 1
        try:
            code = body()
        finally:
            os._exit(code)
    try:
        os.setpgid(leader, leader)  # also here: whichever process comes first
    except OSError:
        pass  # it has done so itself, or is gone
    while time.monotonic() < begin + limit and not asked:
        pid, status = os.waitpid(leader, os.WNOHANG)
        if pid:
            code = os.waitstatus_to_exitcode(status)
            note(end=code, elapsed_s=elapsed())
            return code
        time.sleep(0.1)
    note(hang=list_left(), signal=asked[0] if asked else None, elapsed_s=elapsed())
    gone = stop_group(leader, 10)
    note(killed=gone, left=list_left(), elapsed_s=elapsed())
    return 3


def metadata(arguments):
    """What the results were made with. No host name and no path."""
    system = os.uname()
    name = system.sysname
    try:
        with open("/etc/os-release") as f:
            name = dict(line.rstrip().split("=", 1) for line in f if "=" in line)["PRETTY_NAME"]
    except (OSError, KeyError):
        pass
    with open(__file__, "rb") as f:
        program = hashlib.sha256(f.read()).hexdigest()
    return {"os": name.strip('"'), "kernel": system.release, "version": system.version,
            "machine": system.machine, "cpus": os.cpu_count(),
            "python": sys.version.split()[0], "program_sha256": program,
            "started": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "arguments": {k: v for k, v in vars(arguments).items() if k != "out"}}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--wait", type=float, default=5, help="seconds, for each single wait")
    parser.add_argument("--limit", type=float, default=60, help="seconds, for the whole run")
    parser.add_argument("--arrangement", default="write,writev")
    parser.add_argument("--direct", action="store_true", help="the file asks for direct I/O")
    arguments = parser.parse_args()
    if not os.path.exists(GUARD) or os.geteuid() != 0 or not SYS_WRITE:
        sys.exit("refused: needs %s, root and x86-64 or arm64" % GUARD)
    out = os.open(arguments.out, os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_SYNC, 0o644)

    def note(**values):
        os.write(out, json.dumps(values).encode() + b"\n")

    def namespaces():
        os.unshare(os.CLONE_NEWNS | os.CLONE_NEWPID)
        inner = os.fork()
        if inner == 0:
            code = 1
            try:
                code = inside(out, arguments)
            except BaseException as e:
                note(crash=repr(e))
            os._exit(code)
        return os.waitstatus_to_exitcode(os.waitpid(inner, 0)[1])

    note(meta=metadata(arguments))
    os._exit(run_group(namespaces, arguments.limit, still_there, note))


if __name__ == "__main__":
    main()
