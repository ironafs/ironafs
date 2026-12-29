# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of reduce.py, and of the parts of probe.py that need no Linux and no mount."""
import io
import json
import os
import signal
import struct
import tempfile
import time
import unittest
from unittest import mock

import probe
import reduce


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


def row(first, last, args=(4, 0x7F00, 4112), nr=1, begun=False, state="call", **changes):
    sample = {"state": state, "begun": begun}
    if state == "call":
        sample.update(nr=nr, args=[*args, 0, 0, 0])
    return dict({"first_from": first - 0.1, "first": first, "last_from": last - 0.1,
                 "last": last, "n": 1 if first == last else 9, "sample": sample}, **changes)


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
         "read_requests": 1, "slow_reply_errors": [], "ended_early": []}
    stop = {"A": 370, "B": 3070}.get(scenario)
    if stop:
        r.update(before=[row(0.3, 60.6)], release=stop, write=end(0.1, stop + 1),
                 after=[row(60.7, 60.7), row(70, stop - 1, begun=True)],
                 returned_before_release={"write": False, "abort": True, "first_read": True})
    if scenario == "B":
        r.update(later_read=end(3500, 3501, error="EIO"))
    if scenario == "A":
        del r["first_read"], r["later_read"], r["read_requests"]
    elif scenario == "control":
        r.update(before=[row(0.3, 60.6)], release=61, write=end(0.1, 62, 4112, None),
                 first_read=got(-0.2, 62.1), later_read=got(63, 64), abort_call=None,
                 device_end=None)
    elif scenario == "unknown id":
        r = {"scenario": scenario, "abort": "none", "slow_page_asked_for": False,
             "write": {"ret": -1, "errno": "ENOENT"}, "ended_early": []}
    elif scenario == "D":
        r.update(abort_call=end(-0.3, -0.1, r["abort_call"]["ret"], None))
    elif scenario.startswith("cached"):
        r.update(write=end(0.1, 0.2, 4112, None), first_read=got(-0.2, 0.3),
                 cached_read=got(0.4, 0.5), stat_call={"start": -2, "end": -1},
                 attr_requests=[{"t": -1.5}] if scenario == "cached attr 0" else [],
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
                ("cached", ("abort_call", "first_read", "cached_read", "later_read",
                            "mapped_read")),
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

    def test_a_sample_must_begin_after_the_abort_had_returned(self):
        for scenario, stop in (("A", 370), ("B", 3070)):
            for begin in (60, 60.8, 100, 60.8 + probe.HELD_FOR[scenario]):
                late = row(stop - 1, stop - 1, begun=True, last_from=begin)
                self.check("not observed", line(scenario, after=[late]))

    def test_a_is_watched_for_almost_its_whole_time(self):
        self.check("not observed", line("A", after=[row(62, 63, begun=True)], release=64))
        self.check("not observed", reader(), line("A", after=[row(70, 350, begun=True)]))

    def test_a_sample_before_the_abort_must_end_before_it(self):
        for scenario in ("control", "A", "B"):
            self.check("not observed", line(scenario, before=[row(0.3, 61.5, last_from=60.5)]))
        self.check("reached", line("control", before=[row(0.3, 61)]))  # equal by rounding
        self.check("not observed", line("A", before=[row(0.3, 50.5, last_from=50.2)]))
        self.check("not observed", line("A", after=[row(70, 370.5, last_from=369, begun=True)]))

    # A process of the probe that failed.

    def test_a_process_that_ended_early_or_could_not_be_ended(self):
        for scenario in ("control", "unknown id", "A", "B", "D", "cached"):
            self.check("failed", line(scenario, ended_early=["serve"]))
            self.check("failed", line(scenario, stuck=[{"pid": 7}]))
        self.check("failed", reader(), line("A", ended_early=["serve"]))

    def test_h_must_be_able_to_give_the_page(self):
        for scenario in ("control", "A", "B"):
            for opcode, word in ((probe.READ, "not observed"), (probe.RELEASE, "reached")):
                self.check(word, line(scenario, slow_reply_errors=[
                    {"opcode": opcode, "errno": "ENOENT"}]))

    # A line of an earlier probe.

    def test_an_older_line_is_never_reached(self):
        def older(r):
            del r["ended_early"]
            for each in r.get("before", []) + r.get("after", []):
                del each["first_from"], each["last_from"]
            return r

        for scenario in ("control", "unknown id", "A", "B", "D", "cached"):
            self.check("older", older(line(scenario)))
        self.check("older", reader(), older(line("A")))
        # 9 samples were at least 80 ms apart: the last one began at 80 or later.
        for first, word in ((0, "older"), (-30, "not observed")):
            self.check(word, older(line("A", after=[row(first, 369, begun=True)])))

    def test_one_older_sample_proves_no_time(self):
        r = line("A", after=[row(369, 369, begun=True)])
        del r["ended_early"], r["after"][0]["first_from"], r["after"][0]["last_from"]
        self.check("not observed", r)

    def test_a_line_of_this_probe_needs_both_times(self):
        for name in ("before", "after"):
            for time_ in ("first_from", "last_from"):
                r = line("A")
                del r[name][0][time_]
                self.check("failed", r)
        r = line("cached")
        del r["mapped_read"]
        self.check("not observed", r)

    # The controls.

    def test_h_must_get_the_read_before_the_release(self):
        for asked in (None, False, 5000):
            for scenario in ("control", "A", "B"):
                self.check("not observed", line(scenario, slow_page_asked_for=asked))
        self.check("reached", line("control", slow_page_asked_for=0.0))
        for scenario in ("A", "B"):  # after the abort is too late
            self.check("not observed", line(scenario, slow_page_asked_for=65))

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
        self.check("not observed", line("D", first_read=end(-9, -0.4, error="EIO")))
        self.check("not observed", line("cached", cached_read=got(0.4, 60.75)))

    def test_what_follows_the_abort(self):
        for scenario in ("A", "B", "D", "cached"):
            early = {"t": -5, "errno": "ENODEV"}
            self.check("not observed", line(scenario, device_end=early))
        for scenario in ("B", "D"):
            self.check("not observed", line(scenario, later_read=end(-0.2, 501, error="EIO")))
        self.check("not observed", reader(later_read=end(60, 501, error="EIO")), line("A"))
        # The write that is judged must have ended before the later read.
        self.check("not observed", line("B", later_read=end(3070.5, 3501, error="EIO")))
        self.check("not observed", reader(later_read=end(370.5, 501, error="EIO")), line("A"))
        self.check("not observed", line("D", write=end(0.1, 500.5)))
        for start in (399, 500.5):
            touch = {"start": start, "end": 503, "signal": None, "exit": 0, "content": "marker"}
            self.check("not observed", line("cached", mapped_read=touch))

    def test_attributes_of_0_s_are_asked_for_again(self):
        for asked in ([], [{"t": -0.5}]):
            self.check("not observed", line("cached attr 0", attr_requests=asked))
            self.check("reached", line("cached", attr_requests=asked))

    def test_page_not_shown_to_be_cached(self):
        self.check("not observed", line("cached", read_requests=2))
        self.check("not observed", line("cached", cached_read=got(0.4, 0.5, "zeros")))
        self.check("not observed", line("cached", cached_read=end(0.4, 0.5)))
        self.check("not observed", line("cached", first_read=end(-0.2, 0.3, error="EIO")))
        self.check("not observed", line("cached", first_read=got(-0.2, 0.3, "fallback")))
        self.check("not observed", line("cached", first_read=got(-0.2, 0.45)))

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


class Watch(unittest.TestCase):
    def sampled(self, returned_after, hold, limit):
        begin = time.monotonic_ns()

        def since():
            return (time.monotonic_ns() - begin) / 1e9
        found = probe.watch(lambda: {"from": time.monotonic_ns()},
                            lambda: since() > returned_after, hold, limit)
        return (found[-1]["from"] - begin) / 1e9

    def test_a_late_return_does_not_shorten_the_time(self):
        self.assertGreater(self.sampled(0.15, 0.1, 0.2), 0.25)

    def test_an_abort_that_never_returns(self):
        self.assertGreater(self.sampled(30, 0.1, 0.05), 0.05)

    def test_the_time_before_a_sample_is_read(self):
        def slow(*_):
            time.sleep(0.02)
            raise OSError(5, "")
        child = object.__new__(probe.Child)
        child.pid = 1
        with mock.patch("builtins.open", slow):
            sample = child.sample()
        self.assertGreaterEqual(sample["t"] - sample["from"], 20e6)

    def test_rows_keep_both_times(self):
        def at(begin, t, state):
            return {"from": begin * 1e6, "t": t * 1e6, "state": state}
        self.assertEqual(
            probe.squeeze([at(1, 2, "x"), at(3, 4, "x"), at(5, 6, "x"), at(7, 8, "y")], 0),
            [{"first_from": 1, "first": 2, "last_from": 5, "last": 6, "n": 3,
              "sample": {"state": "x"}},
             {"first_from": 7, "first": 8, "last_from": 7, "last": 8, "n": 1,
              "sample": {"state": "y"}}])


@unittest.skipUnless(hasattr(os, "waitid"), "no waitid here")
class EndedEarly(unittest.TestCase):
    def ended(self, body):
        child = probe.Child(body)
        try:
            limit = time.monotonic() + 5
            while not child.ended_early() and time.monotonic() < limit:
                time.sleep(0.01)
                if body is probe.Child.command:
                    break
            return child.ended_early()
        finally:
            probe.end_all([child])

    def test_a_child_that_waits_and_two_that_ended(self):
        self.assertFalse(self.ended(probe.Child.command))
        self.assertTrue(self.ended(lambda child: None))
        self.assertTrue(self.ended(lambda child: 1 / 0))


class Reduce(unittest.TestCase):
    def table(self, *lines):
        """The rows for one file with these lines; the two others hold none."""
        lines = [dict({"arrangement": "write", "direct_io": False, "round": 1,
                       "verdict": "reached", "reason": ""}, **r) for r in lines]
        meta = json.dumps({"meta": {"kernel": "k", "machine": "m"}})
        with tempfile.TemporaryDirectory() as folder:
            for name in reduce.RUNS:
                with open("%s/%s.jsonl" % (folder, name), "w") as f:
                    f.write("\n".join([meta] + [json.dumps(r) for r in lines]) + "\n")
                lines = []
            with mock.patch("sys.stdout", io.StringIO()) as out, \
                    mock.patch("sys.stderr", io.StringIO()):
                reduce.main(["v=" + folder])
        head, *rows = [x.split("\t") for x in out.getvalue().splitlines() if x[:1] != "#"]
        return [dict(zip(head, r)) for r in rows]

    def test_c_belongs_to_its_own_round(self):
        first, second = line("A"), line("A", release=371, write=end(0.1, 372), round=2)
        rows = self.table(first, second, reader(), reader(round=2))
        self.assertEqual([r["release"] for r in rows], ["370", "371", "370", "371"])
        self.assertEqual({r["verdict"] for r in rows}, {"reached"})

    def test_a_partner_that_is_missing_or_there_twice(self):
        for change in ({"round": 2}, {"abort": "file"}, {"direct_io": True},
                       {"arrangement": "writev"}):
            with self.assertRaises(SystemExit):
                self.table(line("A"), reader(**change))
        for lines in ([reader()], [line("A")], [line("A"), line("A"), reader()],
                      [line("A"), reader(), reader()]):
            with self.assertRaises(SystemExit):
                self.table(*lines)

    def test_a_round_that_broke_off_has_no_reader(self):
        broken = {"scenario": "A", "abort": "umount", "verdict": "failed", "reason": "x"}
        self.assertEqual(self.table(broken)[0]["verdict"], "failed")

    def test_the_page_was_asked_for_at_once(self):
        for asked, word in ((0.0, "yes"), (False, "no"), (None, "no")):
            self.assertEqual(self.table(line("D", slow_page_asked_for=asked))[0]
                             ["slow_page_asked"], word)

    def test_an_abort_that_did_not_end(self):
        found = self.table(line("B", abort_call=None))[0]
        self.assertEqual((found["verdict"], found["last_seen_held"], found["held_at_least"]),
                         ("not observed", "-", "-"))

    def test_the_time_that_is_certain(self):
        self.assertEqual(self.table(line("B"))[0]["held_at_least"], "3008.1")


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
