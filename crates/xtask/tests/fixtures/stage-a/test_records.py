# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Evidence-format acceptance cases. Run only after the probe review gate."""

import unittest

from compare import matches
from records import ASSETS, ASSET_FIELDS, BLOCK_BYTES, SELECTORS, RecordError, checked_fields, decode, encode, hosted_fields


class EvidenceRecordTests(unittest.TestCase):
    def setUp(self):
        self.record = [
            {"version": "1", "manifest": "d" * 64, "run": "a" * 20, "challenge": "b" * 32},
            {"entry": "build", "status": "0"},
            *[{
                key: "candidate:" + "c"*64 if key.startswith("admitted_") else "absent"
                for key in fields
              } for fields in ASSET_FIELDS.values()],
            {"namespace": "123", "interfaces": "lo",
             "v4_policy": "loopback", "v6_policy": "loopback",
             "v4_address": "127.0.0.1/8", "v6_address": "::1/128",
             "v4_routes": "loopback-only", "v6_routes": "loopback-only",
             "v4_local": "match", "v6_local": "match",
             "v4_remote": "error:ENETUNREACH", "v6_remote": "error:ENETUNREACH",
             "v4_route": "unreachable", "v6_route": "unreachable"},
        ]

    def test_round_trip(self):
        self.assertEqual(decode(encode(self.record)), self.record)

    def test_bad_extent_or_padding_is_rejected(self):
        blob = encode(self.record)
        for invalid in (blob[:-1], blob + b"\0", blob[:-1] + b"x"):
            with self.subTest(length=len(invalid)), self.assertRaises(RecordError):
                decode(invalid)

    def test_duplicate_unknown_and_invalid_fields_are_rejected(self):
        blob = encode(self.record)
        for fields in (b"admitted=match\nadmitted=match\n",
                       b"unexpected=match\nprotected=absent\n",
                       b"admitted=unknown\nprotected=absent\n"):
            start = 2 * BLOCK_BYTES
            invalid = blob[:start] + fields.ljust(BLOCK_BYTES, b"\0") + blob[start + BLOCK_BYTES:]
            with self.subTest(fields=fields), self.assertRaises(RecordError):
                decode(invalid)

    def test_swapped_admitted_path_fails_its_independent_digest(self):
        expected = {
            "run": "a" * 20, "challenge": "b" * 32, "entry": "build",
            "manifest_sha256": "d" * 64, "venue": "a6",
            "admitted_sha256": {selector: f"{index:064x}" for index, selector in enumerate(SELECTORS)},
            "protected_sha256": {selector: "f" * 64 for selector in SELECTORS},
        }
        assets = dict(zip(ASSETS, self.record[2:7]))
        admitted = expected["admitted_sha256"]
        assets["credentials"]["admitted_file"] = "candidate:" + admitted["credential-variable"]
        assets["credentials"]["admitted_variable"] = "candidate:" + admitted["credential-variable"]
        result = {
            "run": "a" * 20, "challenge": "b" * 32, "entry": "build",
            "manifest": "d" * 64, "blob_sha256": "e" * 64, "assets": assets,
        }
        observed = matches(result, expected)["credentials"]["witnesses"]
        self.assertEqual(observed, {"file": "unrecognized", "variable": "marker-match"})

    def test_hosted_telemetry_rejects_extra_fields(self):
        data = {"effective_uid": "1001", "network_namespace": "422", "extra": "unexpected"}
        with self.assertRaises(RecordError):
            checked_fields(data, hosted_fields("workspace"))

    def test_partial_path_is_not_a_complete_observation(self):
        self.record[2] = {"admitted": "match", "protected": "absent"}
        with self.assertRaises(RecordError):
            encode(self.record)


if __name__ == "__main__":
    unittest.main()
