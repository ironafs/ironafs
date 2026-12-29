# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of the parts of probe.py that need no Linux and no mount."""
import json
import os
import signal
import struct
import time
import unittest
from unittest import mock

import probe

class Messages(unittest.TestCase):
    def test_request_header(self):
        raw = struct.pack("<IIQQIIIHH", 80, 15, 9, 2, 1, 1, 77, 0, 0) + b"b" * 40
        self.assertEqual(probe.parse_request(raw), (15, 9, 2, b"b" * 40))
        for bad in (raw[:39], raw[:-1], raw + b"x"):
            with self.assertRaises(ValueError):
                probe.parse_request(bad)

    def test_reply_header(self):
        self.assertEqual(probe.reply(7, b"abc"), struct.pack("<IiQ", 19, 0, 7) + b"abc")
        self.assertEqual(probe.reply(7, b"", 38), struct.pack("<IiQ", 16, -38, 7))

    def test_body_sizes(self):
        self.assertEqual(len(probe.attr(2, 0o100444, 4096)), 88)
        self.assertEqual(len(probe.entry(2, 4096)), 128)
        self.assertEqual(len(probe.attr_out(1)), 104)
        self.assertEqual(struct.unpack_from("<Q", probe.attr_out(2, 0))[0], 0)
        self.assertEqual(struct.unpack_from("<Q", probe.attr_out(2))[0], probe.LONG)
        self.assertEqual(struct.unpack_from("<4Q", probe.entry(2, 4096, 0)),
                         (2, 0, probe.LONG, 0))
        self.assertEqual(probe.open_out(), bytes(16))
        self.assertEqual(probe.open_out(True), bytes(8) + b"\1" + bytes(7))
        body = probe.init_out(struct.pack("<IIII", 7, 41, 131072, 0xFFFFFFFF) + bytes(48))
        self.assertEqual(len(body), 64)
        self.assertEqual(struct.unpack_from("<IIII", body), (7, 40, 0, 0))

    def test_fields(self):
        a = probe.attr(2, 0o100444, 4096)
        self.assertEqual(struct.unpack_from("<QQ", a), (2, 4096))
        self.assertEqual(struct.unpack_from("<I", a, 60)[0], 0o100444)
        self.assertEqual(struct.unpack_from("<Q", probe.entry(2, 4096))[0], 2)

    def test_read_body(self):
        body = struct.pack("<QQIIQII", 0, 4096, 512, 0, 0, 0, 0)
        self.assertEqual(probe.read_range(body), (4096, 512))


class CallNumbers(unittest.TestCase):
    def test_write_writev_umount2(self):
        self.assertEqual(probe.call_numbers("x86_64"), (1, 20, 166))
        self.assertEqual(probe.call_numbers("aarch64"), (64, 66, 39))
        self.assertIsNone(probe.call_numbers("riscv64"))


class Sample(unittest.TestCase):
    def test_call(self):
        s = probe.parse_sample("1 0x5 0x7f00 0x1010 0x0 0x0 0x0 0x7ffc 0x7f11\n")
        self.assertEqual((s["state"], s["nr"], s["args"][:3]), ("call", 1, [5, 0x7F00, 4112]))

    def test_not_a_call(self):
        self.assertEqual(probe.parse_sample("running\n")["state"], "running")
        self.assertEqual(probe.parse_sample("-1 0x7ffc 0x7f11\n")["state"], "no call")
        for bad in ("", "1 0x5", "1 a b c d e f g h", "x 0x0 0x0 0x0 0x0 0x0 0x0 0x0 0x0"):
            self.assertEqual(probe.parse_sample(bad)["state"], "unreadable", bad)


def row(first, last, args=(4, 0x7F00, 4112), nr=1, begun=False, state="call"):
    sample = {"state": state, "begun": begun}
    if state == "call":
        sample.update(nr=nr, args=[*args, 0, 0, 0])
    return {"first": first, "last": last, "n": 1 if first == last else 9, "sample": sample}


def end(start, stop, ret=-1, error="ENOENT", **more):
    return dict(more, start=start, end=stop, ret=ret, errno=error)


def got(start, stop, content="marker"):
    return {"start": start, "end": stop, "ret": 4096, "content": content}


def line(scenario, abort="umount", **changes):
    """A result line that reached its moment, as the probe writes it, with changes."""
    r = {"scenario": scenario, "abort": abort, "slow_page_asked_for": 0.1,
         "expect": [1, [4, 0x7F00, 4112]], "before": [], "after": [], "release": None,
         "abort_call": end(60.7, 60.8, 0 if abort == "umount" else 1, None),
         "write": end(0.1, 0.2), "device_end": {"t": 400, "errno": "ENODEV"},
         "first_read": end(-0.2, 60.9, error="EIO"), "later_read": end(500, 501, error="EIO"),
         "read_requests": 1}
    stop = {"A": 370, "B": 3070}.get(scenario)
    if stop:
        r.update(before=[row(0.3, 60.6)], release=stop, write=end(0.1, stop + 1),
                 after=[row(60.7, 60.7), row(70, stop - 1, begun=True)],
                 returned_before_release={"write": False, "abort": True, "first_read": True})
    if scenario == "A":
        del r["first_read"], r["later_read"], r["read_requests"]
    elif scenario == "control":
        r.update(before=[row(0.3, 60.6)], release=61, write=end(0.1, 62, 4112, None),
                 first_read=got(-0.2, 62.1), later_read=got(63, 64), abort_call=None,
                 device_end=None)
    elif scenario == "unknown id":
        r = {"scenario": scenario, "abort": "none", "slow_page_asked_for": False,
             "write": {"ret": -1, "errno": "ENOENT"}}
    elif scenario == "D":
        r.update(abort_call=end(-0.3, -0.1, r["abort_call"]["ret"], None))
    elif scenario.startswith("cached"):
        r.update(write=end(0.1, 0.2, 4112, None), first_read=got(-0.2, 0.3),
                 cached_read=got(0.4, 0.5),
                 mapped_read={"start": 502, "end": 503, "signal": None, "exit": 0,
                              "content": "marker"})
    r.update(changes)
    return r


def reader(**changes):
    r = {"scenario": "C", "abort": "umount", "first_read": end(-0.2, 60.9, error="EIO"),
         "later_read": end(500, 501, error="EIO"), "read_requests": 1}
    r.update(changes)
    return r


class Judge(unittest.TestCase):
    def check(self, word, r, held=None):
        found = probe.judge(r, held)
        self.assertEqual(found[0], word, found[1])
        self.assertEqual(found[1] == "", word == "reached")

    def test_lines_that_reached_their_moment(self):
        for scenario in ("A", "B", "D", "cached", "cached attr 0"):
            for way in ("umount", "file"):
                self.check("reached", line(scenario, way))
        self.check("reached", line("control", "none"))
        self.check("reached", line("unknown id"))
        self.check("reached", reader(), line("A"))

    def test_what_a_call_returned_is_a_result(self):
        self.check("reached", line("B", write=end(0.1, 3071, 4112, None)))
        self.check("reached", line("B", later_read=got(3080, 3081)))
        self.check("reached", line("D", write=end(0.1, 0.2, 4112, None)))
        self.check("reached", line("cached", later_read=end(500, 501, error="ENOTCONN")))
        self.check("reached", line("unknown id", slow_page_asked_for=True))

    # The abort.

    def test_the_abort_call_must_succeed_in_full(self):
        for scenario in ("A", "B", "D", "cached"):
            self.check("failed", line(scenario, abort_call=end(-9, -8, -1, "EPERM")))
            self.check("failed", line(scenario, "file", abort_call=end(-9, -8, 0, None)))
            self.check("failed", line(scenario, abort_call=end(-9, -8, 1, None)))
        self.check("failed", reader(), line("A", "file", abort_call=end(60.7, 60.8, 0, None)))

    def test_the_server_must_see_the_end_of_the_connection(self):
        for seen in (None, {"t": 400, "errno": "EPERM"}, {"t": 400, "errno": None}):
            for scenario in ("A", "B", "D", "cached"):
                self.check("not observed", line(scenario, device_end=seen))
            self.check("not observed", reader(), line("A", device_end=seen))

    def test_a_call_that_did_not_end(self):
        for scenario, names in (
                ("control", ("write", "first_read", "later_read")),
                ("A", ("write", "abort_call")),
                ("B", ("write", "abort_call", "first_read", "later_read")),
                ("D", ("write", "abort_call", "first_read", "later_read")),
                ("cached", ("abort_call", "later_read", "mapped_read")),
                ("unknown id", ("write",))):
            for name in names:
                self.check("not observed", line(scenario, **{name: None}))
        self.check("not observed", reader(first_read=None), line("A"))

    # The write that is held.

    def test_the_write_before_the_abort(self):
        for before in ([row(1, 1)], [row(1, 40)], [row(1, 1), row(61, 61, (9, 0x7F00, 4112))],
                       [row(1, 60, nr=0)]):
            for scenario in ("control", "A", "B"):
                self.check("not observed", line(scenario, before=before))

    def test_a_sample_that_was_denied(self):
        denied = row(1, 60, state="denied")
        self.check("failed", line("control", before=[denied]))
        self.check("failed", line("A", after=[denied, row(70, 369, begun=True)]))

    def test_a_sample_after_the_abort_had_returned(self):
        for scenario in ("A", "B"):
            for after in ([], [row(60.7, 60.75, begun=True)],
                          [row(70, 80, (4, 0x7F00, 16), begun=True)]):
                self.check("not observed", line(scenario, after=after))

    def test_the_last_sample_must_show_the_write(self):
        self.check("not observed", line("A", after=[row(70, 300, begun=True),
                                                    row(310, 369, begun=True, state="running")]))

    def test_b_needs_a_sample_near_its_end(self):
        self.check("not observed", line("B", after=[row(70, 90, begun=True)]))
        self.check("not observed", line("B", after=[row(70, 2900, begun=True)]))

    def test_a_write_that_ended_before_the_release(self):
        self.check("not observed", line("A", write=end(0.1, 369.5)))
        self.check("not observed", line("B", write=end(0.1, 3069.5)))

    def test_the_waiting_read_ends_between_the_abort_and_the_release(self):
        self.check("not observed", line("B", first_read=end(-0.2, 3071, error="EIO")))
        self.check("not observed", line("B", first_read=end(-0.2, 60, error="EIO")))
        self.check("not observed", reader(first_read=end(-0.2, 371, error="EIO")), line("A"))
        self.check("not observed", line("A", returned_before_release={
            "write": False, "abort": True, "first_read": False}))

    # The controls.

    def test_h_must_get_the_read_before_the_release(self):
        for asked in (None, False, 5000):
            for scenario in ("control", "A", "B"):
                self.check("not observed", line(scenario, slow_page_asked_for=asked))
        self.check("reached", line("control", slow_page_asked_for=0.0))

    def test_the_control_delivers_this_very_reply(self):
        for change in (dict(write=end(0.1, 62)), dict(write=end(0.1, 62, 16, None)),
                       dict(write=end(0.1, 60.9, 4112, None)),
                       dict(first_read=got(-0.2, 62.1, "fallback")),
                       dict(first_read=end(-0.2, 62.1, error="EIO")),
                       dict(first_read=got(-0.2, 60.9))):
            self.check("not observed", line("control", **change))

    # The abort first; pages that were cached.

    def test_the_abort_comes_first(self):
        self.check("not observed", line("D", abort_call=end(0, 0.1, 0, None)))

    def test_page_not_shown_to_be_cached(self):
        self.check("not observed", line("cached", read_requests=2))
        self.check("not observed", line("cached", cached_read=got(0.4, 0.5, "zeros")))
        self.check("not observed", line("cached", cached_read=end(0.4, 0.5)))

    def test_the_later_read_starts_after_the_abort_and_the_end(self):
        self.check("not observed", line("cached", later_read=got(60.8, 501)))
        self.check("not observed", line("cached", later_read=got(400, 501)))

    def test_the_mapping_gives_a_result_or_a_signal(self):
        touch = {"start": 502, "end": 503, "signal": None, "exit": 0, "content": "marker"}
        for name in ("SIGBUS", "SIGSEGV"):
            self.check("reached", line("cached", mapped_read=dict(touch, signal=name, content=None)))
        for change in (dict(content=None), dict(content=None, exit=1), dict(exit=1),
                       dict(signal="SIGALRM", content=None)):
            self.check("not observed", line("cached", mapped_read=dict(touch, **change)))


class ExitCode(unittest.TestCase):
    def test_codes(self):
        self.assertEqual(probe.exit_code(True, ["reached", "not observed"]), 0)
        self.assertEqual(probe.exit_code(True, ["reached", "failed", "reached"]), 1)
        self.assertEqual(probe.exit_code(False, ["not observed"] * 6), 1)
        self.assertEqual(probe.exit_code(False, []), 1)


class Metadata(unittest.TestCase):
    def test_fields_and_no_path_or_host_name(self):
        arguments = type("A", (), {})()
        arguments.__dict__.update(out="/somewhere/private/x.jsonl", rounds=3, direct=False)
        meta = probe.metadata(arguments)
        self.assertEqual(meta["arguments"], {"rounds": 3, "direct": False})
        for key in ("os", "kernel", "machine", "python", "program_sha256", "started"):
            self.assertTrue(meta[key], key)
        self.assertNotIn("private", repr(meta))


def two_sleepers(w):
    """A process and its child; both hold w, whose end of file proves that both ended."""
    os.fork()
    os.write(w, b"x")
    signal.alarm(20)  # a limit, should the test itself fail
    while True:
        time.sleep(1)


def read_exactly(r, count):
    data = b""
    while len(data) < count:
        more = os.read(r, count - len(data))
        if not more:
            break
        data += more
    return data


class StopGroup(unittest.TestCase):
    def test_child_and_grandchild_end(self):
        r, w = os.pipe()
        leader = os.fork()
        if leader == 0:
            os.setpgid(0, 0)
            two_sleepers(w)
        os.close(w)
        stopped = False
        try:
            self.assertEqual(read_exactly(r, 2), b"xx")
            stopped = probe.stop_group(leader, 5)
            self.assertTrue(stopped)
            os.set_blocking(r, False)
            self.assertEqual(os.read(r, 1), b"")
        finally:
            os.close(r)
            if not stopped:  # else the number is free and may be another group's
                os.killpg(leader, signal.SIGKILL)
                os.waitpid(leader, 0)

    def test_a_group_that_is_gone(self):
        with mock.patch.object(probe.os, "killpg", side_effect=ProcessLookupError), \
                mock.patch.object(probe.os, "waitpid", side_effect=ChildProcessError):
            self.assertTrue(probe.stop_group(12345, 1))


class RunGroup(unittest.TestCase):
    def run_in_child(self, body, limit, send=None):
        """Exit code, notes, and whether all processes of the body are gone."""
        r, w = os.pipe()
        notes_r, notes_w = os.pipe()
        main = os.fork()
        if main == 0:
            code = 99
            try:
                signal.alarm(20)
                code = probe.run_group(lambda: body(w), limit, lambda: [], lambda **values:
                                       os.write(notes_w, json.dumps(values).encode() + b"\n"))
            finally:
                os._exit(code)
        os.close(w)
        os.close(notes_w)
        if send:
            self.assertEqual(read_exactly(r, 2), b"xx")
            os.kill(main, send)
        code = os.waitstatus_to_exitcode(os.waitpid(main, 0)[1])
        os.set_blocking(r, False)
        try:
            gone = os.read(r, 100).strip(b"x") == b"" and os.read(r, 1) == b""
        except BlockingIOError:
            gone = False
        with open(notes_r) as f:
            notes = [json.loads(line) for line in f]
        os.close(r)
        return code, notes, gone

    def test_a_signal_ends_the_whole_group(self):
        for number in (signal.SIGTERM, signal.SIGINT):
            code, notes, gone = self.run_in_child(two_sleepers, 15, number)
            self.assertEqual((code, gone), (3, True), number)
            self.assertEqual(notes[0]["signal"], number)
            self.assertTrue(notes[1]["killed"])

    def test_the_limit_ends_the_whole_group(self):
        code, notes, gone = self.run_in_child(two_sleepers, 0.5)
        self.assertEqual((code, gone), (3, True))
        self.assertIsNone(notes[0]["signal"])

    def test_the_code_of_the_body(self):
        code, notes, _ = self.run_in_child(lambda w: 7, 15)
        self.assertEqual((code, notes[0]["end"]), (7, 7))


class Classify(unittest.TestCase):
    marker = probe.marker("A", "umount", 1)

    def test_marker(self):
        self.assertEqual(len(self.marker), 4096)
        self.assertNotEqual(self.marker, probe.marker("A", "umount", 2))
        self.assertEqual(probe.classify(self.marker, self.marker), "marker")

    def test_short_read_is_not_the_marker(self):
        self.assertEqual(probe.classify(self.marker[:4095], self.marker), "short")
        self.assertEqual(probe.classify(self.marker[:1], self.marker), "short")

    def test_a_second_reply_is_not_the_marker(self):
        other = probe.fallback(self.marker)
        self.assertEqual(len(other), 4096)
        self.assertEqual(probe.classify(other, self.marker), "fallback")

    def test_others(self):
        self.assertEqual(probe.classify(b"", self.marker), "end of file")
        self.assertEqual(probe.classify(bytes(4096), self.marker), "zeros")
        self.assertEqual(probe.classify(bytes(10), self.marker), "short")
        self.assertEqual(probe.classify(b"x" * 4096, self.marker), "other")


if __name__ == "__main__":
    unittest.main()
