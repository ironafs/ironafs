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

NS = 1_000_000


def call(t_ms, nr=1, fd=5, buf=0x7F00, count=4112, begun=False):
    args = [fd, buf, count, 0, 0, 0]
    return {"t": t_ms * NS, "state": "call", "nr": nr, "args": args, "begun": begun}


EXPECT = {"nr": 1, "args": [5, 0x7F00, 4112]}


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


class Verdict(unittest.TestCase):
    before = [call(100), call(151)]

    def v(self, before=None, after=None):
        return probe.held_verdict(EXPECT, before or self.before, after if after is not None
                                  else [call(160, begun=True)])[0]

    def test_reached(self):
        self.assertEqual(self.v(), "reached")

    def test_no_sample_after_the_abort(self):
        self.assertEqual(self.v(after=[]), "not observed")

    def test_sample_before_the_abort_call_was_seen_does_not_count(self):
        self.assertEqual(self.v(after=[call(160, begun=False)]), "not observed")

    def test_other_write_after(self):
        for other in (call(160, fd=6, begun=True), call(160, count=16, begun=True),
                      call(160, nr=0, begun=True),
                      {"t": 160 * NS, "state": "running", "begun": True}):
            self.assertEqual(self.v(after=[other]), "not observed")

    def test_before(self):
        self.assertEqual(self.v(before=[call(100)]), "not observed")
        self.assertEqual(self.v(before=[call(100), call(120)]), "not observed")
        self.assertEqual(self.v(before=[call(100), call(151, fd=9)]), "not observed")

    def test_denied(self):
        denied = {"t": 1, "state": "denied", "errno": "EPERM", "begun": True}
        self.assertEqual(self.v(after=[denied, call(160, begun=True)]), "failed")
        self.assertEqual(self.v(before=[denied, call(151)]), "failed")


DONE = {"start": 1, "end": 2, "ret": 0, "errno": None}
REACHED = ("reached", "")


class FinalVerdict(unittest.TestCase):
    def test_all_ended(self):
        events = {"abort call": DONE, "write": dict(DONE, ret=-1, errno="ENOENT"),
                  "first read": dict(DONE, ret=-1, errno="ENOTCONN"), "later read": DONE}
        self.assertEqual(probe.final_verdict(REACHED, events), REACHED)

    def test_failed_abort_call(self):
        bad = {"abort call": dict(DONE, ret=-1, errno="EPERM"), "write": DONE}
        for verdict in (REACHED, ("not observed", "x")):
            found = probe.final_verdict(verdict, bad)
            self.assertEqual(found[0], "failed")
            self.assertIn("EPERM", found[1])

    def test_a_call_that_did_not_end(self):
        for name in ("abort call", "write", "first read", "later read"):
            events = {"abort call": DONE, "write": DONE, "first read": DONE, "later read": DONE}
            events[name] = None
            found = probe.final_verdict(REACHED, events)
            self.assertEqual(found[0], "not observed", name)
            self.assertIn(name, found[1])

    def test_a_mapping_touch_that_did_not_end(self):
        for touch in (None, dict(DONE, signal="SIGALRM", content=None)):
            found = probe.final_verdict(REACHED, {"mapped read": touch})
            self.assertEqual(found[0], "not observed")
            self.assertIn("mapped read", found[1])

    def test_a_refused_mapping_touch_is_a_result(self):
        for name in ("SIGBUS", "SIGSEGV", None):
            touch = dict(DONE, signal=name)
            self.assertEqual(probe.final_verdict(REACHED, {"mapped read": touch}), REACHED)

    def test_an_earlier_reason_stays(self):
        self.assertEqual(probe.final_verdict(("not observed", "x"), {"write": None}),
                         ("not observed", "x"))


class AbortFirst(unittest.TestCase):
    def test_order(self):
        early, late = dict(DONE), dict(DONE, start=3, end=4)
        self.assertEqual(probe.abort_first_verdict(early, late)[0], "reached")
        self.assertEqual(probe.abort_first_verdict(late, early)[0], "not observed")

    def test_missing_events_do_not_break_the_round(self):
        self.assertEqual(probe.abort_first_verdict(DONE, None)[0], "not observed")
        self.assertEqual(probe.abort_first_verdict(None, DONE)[0], "not observed")


class Cached(unittest.TestCase):
    hit = {"start": 1, "end": 2, "ret": 4096, "content": "marker"}
    later = {"start": 5, "end": 6, "ret": -1, "errno": "ENOTCONN"}
    abort = {"start": 3, "end": 4, "ret": 0, "errno": None}
    seen = {"t": 4.5, "errno": "ENODEV"}

    def v(self, cached=None, requests=1, abort=None, later=None, seen=seen):
        return probe.cached_verdict(cached or self.hit, requests, abort or self.abort,
                                    seen, later or self.later)[0]

    def test_reached_whatever_the_later_read_gave(self):
        self.assertEqual(self.v(), "reached")
        self.assertEqual(self.v(later=dict(self.hit, start=5, end=6)), "reached")

    def test_page_not_shown_to_be_cached(self):
        self.assertEqual(self.v(requests=2), "not observed")
        self.assertEqual(self.v(cached=dict(self.hit, content="zeros")), "not observed")
        self.assertEqual(self.v(cached=self.later), "not observed")

    def test_read_not_after_the_abort(self):
        self.assertEqual(self.v(later=dict(self.later, start=3)), "not observed")

    def test_read_before_the_server_saw_the_end(self):
        self.assertEqual(self.v(seen=dict(self.seen, t=5)), "not observed")
        self.assertEqual(self.v(seen=dict(self.seen, t=5.5)), "not observed")
        self.assertEqual(self.v(seen=None), "not observed")

    def test_another_error_at_the_device_is_not_the_end(self):
        self.assertEqual(self.v(seen=dict(self.seen, errno="EPERM")), "not observed")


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

    def test_others(self):
        self.assertEqual(probe.classify(b"", self.marker), "end of file")
        self.assertEqual(probe.classify(bytes(4096), self.marker), "zeros")
        self.assertEqual(probe.classify(bytes(10), self.marker), "short")
        self.assertEqual(probe.classify(b"x" * 4096, self.marker), "other")


if __name__ == "__main__":
    unittest.main()
