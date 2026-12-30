# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

import contextlib
import errno
import io
import json
from pathlib import Path
import select
import struct
import tempfile
import unittest
from unittest.mock import patch

import probe
from probe import base_record, decode_request, describe_events, init_reply, reply


def frame(opcode, body):
    return struct.pack("=IIQQIIII", 40 + len(body), opcode, 123, 1, 0, 0, 2, 0) + body


class ProbeParts(unittest.TestCase):
    def test_init_is_a_correlated_7_23_reply_to_both_offer_sizes(self):
        offer = struct.pack("=IIII", 7, 40, 4096, 0)
        for body in (offer, offer + bytes(48)):
            with self.subTest(size=len(body)):
                encoded = init_reply(frame(26, body))
                self.assertEqual(struct.unpack_from("=IiQ", encoded), (80, 0, 123))
                self.assertEqual(struct.unpack_from("=II", encoded, 16), (7, 23))
                self.assertEqual(len(encoded), 80)

    def test_rejects_bad_init_offers(self):
        for opcode, major, minor, extra in ((1, 7, 40, 0), (26, 8, 40, 0),
                                            (26, 7, 22, 0), (26, 7, 40, 1)):
            with self.subTest(opcode=opcode, major=major, minor=minor, extra=extra):
                body = struct.pack("=IIII", major, minor, 0, 0) + bytes(extra)
                with self.assertRaises(ValueError):
                    init_reply(frame(opcode, body))

    def test_request_framing_and_negative_reply_errno(self):
        lookup = frame(1, b"name\0")
        self.assertEqual(decode_request(lookup), (1, 123, b"name\0"))
        for invalid in (lookup[:39], lookup[:-1], lookup + b"x"):
            with self.assertRaises(ValueError):
                decode_request(invalid)
        self.assertEqual(reply(123, errno.ENOENT), struct.pack("=IiQ", 16, -errno.ENOENT, 123))

    def test_mixed_flags_and_unreported_roles_preserve_identity(self):
        mixed = select.POLLIN | select.POLLHUP | 0x4000
        roles = {"fuse": 9, "udp": 4, "pipe": 6}
        self.assertEqual(describe_events(roles, [(4, select.POLLIN), (9, mixed)]), {
            "fuse": {"mask": mixed, "flags": ["POLLIN", "POLLHUP"]},
            "udp": {"mask": select.POLLIN, "flags": ["POLLIN"]},
            "pipe": {"mask": 0, "flags": []},
        })

    def test_new_result_does_not_claim_ground_truth(self):
        record = base_record("blocking", "both", "withdrawn")
        self.assertFalse(record["reached"])
        self.assertEqual(record["moment"], "withdrawn")

    def test_runner_metadata_uses_platform_and_reports_unreadable_release(self):
        with patch("probe.platform.freedesktop_os_release",
                   return_value={"PRETTY_NAME": "Test Linux"}):
            self.assertEqual(probe.runner_metadata()["os_release"], "Test Linux")
        with patch("probe.platform.freedesktop_os_release", side_effect=OSError("missing")):
            record = probe.runner_metadata()
        self.assertIsNone(record["os_release"])
        self.assertEqual(record["os_release_error"], "missing")
        self.assertTrue(record["kernel"])

    def test_late_companion_failure_leaves_case_unreached(self):
        def mount(kind, path, *_):
            if kind == b"fuse":
                (path.parent / "controls" / "123").mkdir()

        with (
            tempfile.TemporaryDirectory() as directory,
            patch("probe.guard"),
            patch("probe.Mounts") as mounts,
            patch("probe.os.open", return_value=90),
            patch("probe.os.close"),
            patch("probe.os.get_blocking", return_value=True),
            patch("probe.initialize"),
            patch("probe.waiting", return_value=0),
            patch("probe.companions", return_value=contextlib.nullcontext({"udp": 91})),
            patch("probe.read_now", return_value=(None, {"errno": errno.EAGAIN})),
            patch("probe.observe") as observe,
        ):
            mounts.return_value.mount.side_effect = mount
            observe.side_effect = [
                {"roles": {"udp": {"mask": select.POLLIN}}},
                {"roles": {"fuse": {"mask": 0}, "udp": {"mask": 0}}},
            ]
            record = probe.run_case(Path(directory), "blocking", "udp", "idle")
        self.assertIn("poll", record)
        self.assertFalse(record["reached"])
        self.assertIn("mixed call did not report readable udp", record["error"])

    def test_busy_runner_refuses_before_open_and_stops_matrix(self):
        def mount(kind, path, *_):
            if kind == b"fusectl":
                (path / "456").mkdir()

        with (
            tempfile.TemporaryDirectory() as directory,
            patch("probe.guard"),
            patch("probe.Mounts") as mounts,
            patch("probe.os.open") as open_device,
        ):
            mounts.return_value.mount.side_effect = mount
            record = probe.run_case(Path(directory), "blocking", "alone", "idle")
        open_device.assert_not_called()
        self.assertFalse(record["reached"])
        self.assertTrue(record["runner_refused"])
        self.assertIn("another FUSE connection exists", record["error"])

        def worker(*_, stdout, **__):
            json.dump(record, stdout)
            return child

        transcript = io.StringIO()
        with (
            patch("probe.guard"),
            patch("probe.runner_metadata", return_value={"machine": "test"}),
            patch("probe.subprocess.Popen", side_effect=worker) as spawn,
            contextlib.redirect_stdout(transcript),
        ):
            child = spawn.return_value
            child.wait.return_value = 0
            self.assertEqual(probe.run_matrix(), 1)
        spawn.assert_called_once()
        self.assertEqual(len(transcript.getvalue().splitlines()), 2)
        self.assertIn(record["error"], transcript.getvalue())


if __name__ == "__main__":
    unittest.main()
