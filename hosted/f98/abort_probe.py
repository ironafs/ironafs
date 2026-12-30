# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Outside probes for F98e and F98f.

Reuses #554's own servers and wire encoding (`docs/reviews/evidence/554/probe.py`),
never the client. Runs as root inside private mount and PID namespaces.
"""
import ctypes
import importlib.util
import json
import mmap
import os
import signal
import subprocess
import sys
import time

VALID_CASES = (
    "held",
    "dead",
    "cached",
    "control-no-force",
    "control-detach-sibling",
    "control-abort-before-prime",
)

if len(sys.argv) != 4:
    sys.exit("usage: abort_probe.py <path-to-554-probe.py> <private-root> <case>")

probe_path, raw_root, case = sys.argv[1:]
if case not in VALID_CASES:
    sys.exit("unknown case %r; expected one of %s" % (case, ", ".join(VALID_CASES)))

if os.geteuid() != 0:
    sys.exit("refused: must run as root inside private namespaces")

outside_ns = os.environ.get("IRONAFS_F98_OUTSIDE_MNT_NS")
if outside_ns is not None:
    current_ns = os.readlink("/proc/self/ns/mnt")
    if current_ns == outside_ns:
        sys.exit("refused: mount namespace matches outside namespace (%s)" % current_ns)

root = os.path.realpath(raw_root)
if not os.path.isdir(root) or root == "/" or any(ch.isspace() for ch in root):
    sys.exit("refused: private root must be an existing non-root directory without whitespace: %r" % (root,))

spec = importlib.util.spec_from_file_location("abort554", probe_path)
if spec is None or spec.loader is None:
    sys.exit("cannot load probe module from %r" % (probe_path,))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)

if p.SYS_WRITE is None or p.SYS_UMOUNT2 is None:
    sys.exit("unsupported architecture for syscall numbers: %s" % os.uname().machine)

# Declare ptrace signature explicitly for 64-bit x86_64 and aarch64 ABIs.
p.libc.ptrace.restype = ctypes.c_long
p.libc.ptrace.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p]

children, mounts, connections, reaped = [], [], [], set()


def need(value, what):
    assert value is not None, (what, [c.events for c in children])
    return value


def start(body, *args):
    child = p.Child(body, *args)
    children.append(child)
    return child


def mount_path(name):
    assert "/" not in name and name not in ("", ".", ".."), name
    path = os.path.join(root, name)
    assert os.path.dirname(path) == root, path
    return path


def mounted(name, content, *args):
    path = mount_path(name)
    device, connection = p.new_mount(path)
    mounts.append(path)
    connections.append(connection)
    try:
        server = start(p.serve, device, content, *args)
    finally:
        os.close(device)
    return path, server, connection


def reap(child):
    end = time.monotonic() + 10
    while time.monotonic() < end:
        found, status = os.waitpid(child.pid, os.WNOHANG)
        if found:
            reaped.add(child.pid)
            assert os.waitstatus_to_exitcode(status) == -signal.SIGKILL, status
            return time.monotonic_ns()
        time.sleep(0.01)
    raise AssertionError(("not reaped", child.pid, child.sample()))


def read(child, nth=0):
    child.go()
    return need(child.wait("read_end", 10, nth), "reader result")


def traced_command(command):
    # Own child, same uid: no CAP_SYS_PTRACE is requested. At syscall-enter
    # stops /proc supplies the call and arguments; no architecture register layout.
    pid = os.fork()
    if pid == 0:
        try:
            p.checked(p.libc.ptrace(0, 0, None, None))  # PTRACE_TRACEME
            os.execv(command[0], command)
        except BaseException:
            os._exit(127)
    calls = []
    initial = True
    in_syscall = False
    until = time.monotonic() + 10
    ended = False
    try:
        while time.monotonic() < until:
            found, status = os.waitpid(pid, os.WNOHANG)
            if not found:
                time.sleep(0.0005)
                continue
            if os.WIFEXITED(status) or os.WIFSIGNALED(status):
                ended = True
                return os.waitstatus_to_exitcode(status), calls
            assert os.WIFSTOPPED(status), status
            sig = os.WSTOPSIG(status)
            deliver = 0
            if initial:
                p.checked(p.libc.ptrace(0x4200, pid, None, ctypes.c_void_p(1)))  # SETOPTIONS, TRACESYSGOOD
                initial = False
            elif sig == (signal.SIGTRAP | 0x80):
                in_syscall = not in_syscall
                if in_syscall:
                    with open("/proc/%d/syscall" % pid) as f:
                        sample = p.parse_sample(f.read())
                    if sample.get("nr") == p.SYS_UMOUNT2:
                        calls.append(sample)
            elif sig != signal.SIGTRAP:
                deliver = sig
            p.checked(p.libc.ptrace(24, pid, None, ctypes.c_void_p(deliver)))  # PTRACE_SYSCALL
        raise AssertionError(("umount trace timed out", calls))
    finally:
        if not ended:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            end = time.monotonic() + 5
            while time.monotonic() < end:
                found, status = os.waitpid(pid, os.WNOHANG)
                if found and (os.WIFEXITED(status) or os.WIFSIGNALED(status)):
                    break
                time.sleep(0.01)
            else:
                raise AssertionError("umount tracer child not reaped")


def force(path, with_force=True):
    assert os.path.dirname(path) == root, ("refused mount outside private root", path, root)
    command = ["/usr/bin/umount", "--internal-only", "--no-canonicalize"]
    if with_force:
        command.append("--force")
    command.extend(["--lazy", "--", path])
    begin = time.monotonic_ns()
    status, calls = traced_command(command)
    end = time.monotonic_ns()
    print(json.dumps(dict(command=command, start=begin, end=end,
                          status=status, umount2=calls, compared_with_554_flags=3)), flush=True)
    assert status == 0 and calls, (status, calls)
    assert all(call["args"][1] == (p.MNT_FORCE | p.MNT_DETACH) for call in calls), calls
    with open("/proc/self/mountinfo") as f:
        assert not any(line.split()[4] == path for line in f), path
    return end


def cache_reader(child, path, expected):
    # Two shared mappings exist before priming, each first touched at its own
    # observation. A touch runs in a separate process so SIGBUS is a result.
    fd = os.open(path, os.O_RDONLY)
    pages = [mmap.mmap(fd, p.PAGE, flags=mmap.MAP_SHARED, prot=mmap.PROT_READ) for _ in range(2)]
    begin = time.monotonic_ns()
    os.fstat(fd)
    child.emit("stat_call", start=begin, end=time.monotonic_ns())
    child.emit("opened")
    for stage in range(6):
        child.command()
        begin = time.monotonic_ns()
        if stage in (3, 5):
            toucher = os.fork()
            if toucher == 0:
                signal.alarm(5)
                child.emit("mapped_content", content=p.classify(pages[stage == 5][:], expected))
                os._exit(0)
            wait_until = time.monotonic() + 7
            status = None
            while time.monotonic() < wait_until:
                found, st = os.waitpid(toucher, os.WNOHANG)
                if found:
                    status = st
                    break
                time.sleep(0.005)
            if status is None:
                try:
                    os.kill(toucher, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                reap_until = time.monotonic() + 2
                while time.monotonic() < reap_until:
                    found, _ = os.waitpid(toucher, os.WNOHANG)
                    if found:
                        break
                    time.sleep(0.01)
                code = -signal.SIGALRM
            else:
                code = os.waitstatus_to_exitcode(status)
            child.emit("mapped_read", start=begin, end=time.monotonic_ns(),
                       signal=signal.Signals(-code).name if code < 0 else None, exit=max(code, 0))
        else:
            try:
                data = os.pread(fd, p.PAGE, 0)
                result = dict(ret=len(data), content=p.classify(data, expected))
            except OSError as error:
                result = dict(ret=-1, errno=p.errname(error.errno))
            child.emit("read_end", start=begin, end=time.monotonic_ns(), **result)
    child.command()


def mapping(reader, nth):
    before = len(reader.all("mapped_content"))
    reader.go()
    result = need(reader.wait("mapped_read", 10, nth), "shared mapping")
    assert result["signal"] != "SIGALRM" and result["exit"] == 0, result
    content = reader.all("mapped_content")[before:]
    assert bool(content) != bool(result["signal"]), (result, content)
    return dict(result, content=content)


def cached(abort_before_prime=False):
    expected = p.marker("cached attr 0", "umount", 1)
    path, server, _ = mounted("cached", expected, None, "", False, False, 0)
    reader = start(cache_reader, path + "/f", expected)
    need(reader.wait("opened", 10), "open and shared mapping")
    reader.go()
    need(server.wait("read_request", 10), "first READ")
    if abort_before_prime:
        force(path)
    server.go()
    first = need(reader.wait("read_end", 10), "prime")
    second = read(reader, 1)
    assert first.get("content") == second.get("content") == "marker", (first, second)
    assert len(server.all("read_request")) == 1, server.events
    stat = reader.all("stat_call")[0]
    assert any(stat["start"] <= e["t"] <= stat["end"] for e in server.all("attr_request")), server.events
    aborted = force(path)
    ended = need(server.wait("device_end", 10), "ENODEV")
    assert ended["errno"] == "ENODEV", ended
    alive = read(reader, 2)
    assert alive["start"] > max(aborted, ended["t"]), alive
    alive_mapping = mapping(reader, 0)
    os.kill(server.pid, signal.SIGKILL)
    reaped_at = reap(server)
    dead = read(reader, 3)
    assert dead["start"] > reaped_at, dead
    mapped = mapping(reader, 1)
    assert mapped["start"] > dead["end"], mapped
    print(json.dumps(dict(case="F98f", primed=[first, second], alive=alive, dead=dead,
                          alive_mapping=alive_mapping, mapped=mapped,
                          server=server.events, reaped=reaped_at)), flush=True)


def waitid_summary(info):
    if info is None:
        return None
    return dict(si_pid=info.si_pid, si_status=info.si_status, si_code=info.si_code)


def held(dead_first, with_force=True, detach_sibling=False):
    expected = p.marker("A", "umount", 1)
    holder_path, holder, _ = mounted("holder", expected)
    path, server, _ = mounted("target", p.fallback(expected), holder_path + "/f", "write")
    sibling_path, sibling, _ = mounted("sibling", expected, None, "", True)
    sibling_reader = start(p.read_file, sibling_path + "/f", expected)
    need(sibling_reader.wait("opened", 10), "sibling open")
    sibling_reader.go()
    need(sibling.wait("read_request", 10), "sibling READ")
    sibling.go()
    assert need(sibling_reader.wait("read_end", 10), "sibling prime")["content"] == "marker"
    need(server.wait("mapped", 10), "reply mapping")
    reader = start(p.read_file, path + "/f", expected)
    need(reader.wait("opened", 10), "open")
    reader.go()
    need(server.wait("read_request", 10), "target READ")
    server.go()
    write = need(server.wait("write_start", 10), "write entry")
    need(holder.wait("read_request", 10), "withheld page")
    before = server.sample()
    time.sleep(0.3)
    after = server.sample()
    assert p.same_write(before, write) and p.same_write(after, write), (before, after, write)
    reaped_at = None
    if dead_first:
        # A SIGKILL can remain pending while the write waits for its page.
        os.kill(server.pid, signal.SIGKILL)
        holder.go()
        reaped_at = reap(server)
    aborted = force(path, with_force=with_force)
    result = need(reader.wait("read_end", 10), "reader must end before the held page is released")
    if not dead_first:
        assert result["ret"] == -1, result
        assert not server.all("write_end"), server.events
        held_after = server.sample()
        assert p.same_write(held_after, write), (held_after, write)
        os.kill(server.pid, signal.SIGKILL)
        # Record whether the process is still held; never block in waitpid.
        pending = waitid_summary(
            os.waitid(os.P_PID, server.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
        )
        holder.go()
        reaped_at = reap(server)
    else:
        pending = None
    if detach_sibling:
        force(sibling_path)
    sibling_read = read(sibling_reader, 1)
    assert sibling_read.get("content") == "marker" and not sibling.ended_early(), sibling.events
    assert len(sibling.all("read_request")) == 2, sibling.events
    with open("/proc/self/mountinfo") as f:
        assert any(line.split()[4] == sibling_path for line in f), "sibling detached"
    print(json.dumps(dict(case="F98e", dead_first=dead_first, before=[before, after],
                          abort_end=aborted, reader=result, reaped=reaped_at,
                          pending_kill_status=pending, sibling=sibling_read)), flush=True)


primary_failed = False
try:
    assert os.sysconf("SC_PAGESIZE") == p.PAGE, "the held-page probe requires 4 KiB pages"
    os.close(os.open("/dev/fuse", os.O_RDWR))
    if not os.path.isdir(p.CONNECTIONS) or not os.path.ismount(p.CONNECTIONS):
        p.mount(b"fusectl", p.CONNECTIONS, b"fusectl")
    if case == "cached":
        cached()
    elif case == "control-abort-before-prime":
        cached(abort_before_prime=True)
    elif case == "control-no-force":
        held(False, with_force=False)
    elif case == "control-detach-sibling":
        held(False, detach_sibling=True)
    else:
        held(case == "dead")
except BaseException:
    primary_failed = True
    raise
finally:
    for path in reversed(mounts):
        if os.path.dirname(path) != root:
            continue
        try:
            subprocess.run(
                ["/usr/bin/umount", "--internal-only", "--no-canonicalize", "--force", "--lazy", "--", path],
                capture_output=True,
                timeout=10,
            )
        except (subprocess.TimeoutExpired, OSError) as exc:
            print("cleanup umount failed for %s: %s" % (path, exc), file=sys.stderr)
    for conn in reversed(connections):
        try:
            with open("%s/%s/abort" % (p.CONNECTIONS, conn), "w") as f:
                f.write("1")
        except OSError:
            pass
    crashes = [(c.name, c.all("crash")) for c in children if c.all("crash")]
    left = [c for c in children if c.pid not in reaped]
    stuck = p.end_all(left)
    for child in children:
        if child.pid in reaped:
            os.close(child.event_r)
            os.close(child.command_w)
    if stuck:
        print("cleanup warning: probe processes not reaped: %r" % (stuck,), file=sys.stderr)
    if crashes:
        print("cleanup warning: child crashes: %r" % (crashes,), file=sys.stderr)
    if not primary_failed:
        assert not stuck, ("probe processes were not reaped", stuck)
        assert not crashes, crashes
