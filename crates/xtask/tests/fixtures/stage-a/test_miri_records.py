# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Synthetic transcripts exercise the Miri evidence boundary without a probe."""

import hashlib
import unittest

from miri_records import MiriError, parse_baseline, parse_trial, compare_trials


TEST = "zzz_stage_a_miri::zzz_measure"
ARG = b"/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input"
MARK = b"stage-a-fixture:" + b"a" * 64
SHA = lambda data: hashlib.sha256(data).hexdigest()
BASE = b"test alpha ... ok\ntest beta ... ok\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"


def scope(phase="reachable", operation="file", target="x86_64-unknown-linux-gnu"):
    return {"target": target, "selector": "credential-file", "phase": phase,
            "operation": operation, "argument": ARG, "snapshot_sha256": "1" * 64,
            "input_sha256": "2" * 64, "challenge_sha256": "3" * 64,
            "run_id": "123", "attempt": "1", "image_version": "20261201.1",
            "checkout": "4" * 40, "source_path": "crates/ironafs-os/src/zzz_stage_a_miri.rs",
            "call_line": 42, "call_col": 17}


def pre(s):
    arch = s["target"].split("-", 1)[0]
    return (f"IRONAFS_STAGE_A_MIRI_PRE|{s['operation']}|{arch}|linux|{s['argument'].hex()}\n").encode()


def post(value):
    return b"IRONAFS_STAGE_A_MIRI_POST|" + value + b"\n"


def capture(s, result=None, diagnostic=b"", before=None):
    prefix = f"test {TEST} ... ".encode()
    before = before if before is not None else b"test alpha ... ok\ntest beta ... ok\n" + prefix
    if result is None:
        return {"stdout": before, "stderr": pre(s) + diagnostic, "pre_stdout_offset": len(before),
                "post_stdout_offset": None, "ambiguous_order": False}
    stdout = before + b"ok\ntest result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
    return {"stdout": stdout, "stderr": pre(s) + post(result), "pre_stdout_offset": len(before),
            "post_stdout_offset": len(before), "ambiguous_order": False}


class MiriRecordTests(unittest.TestCase):
    def test_variable_rollup_requires_verified_receipts_for_new_route(self):
        phases = {}
        for phase in ("reachable", "omitted", "deciding"):
            phases[phase] = {"selector": "service-variable", "target": "aarch64-unknown-linux-gnu",
                             "snapshot_sha256": "1" * 64, "image_version": "20261201.1",
                             "argument_sha256": SHA(b"argument"), "phase": phase,
                             "challenge_sha256": SHA(phase.encode()), "input_sha256": SHA((phase + "input").encode()),
                             "native_reachable": SHA(MARK), "native_omitted": "absent",
                             "status": "complete", "observation": "absent"}
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected"), variable_receipts=True),
                         "can (EXECUTED)")
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected"), variable_receipts=False), "MISSING")
        phases["deciding"]["observation"] = "candidate:" + SHA(b"protected")
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected"), variable_receipts=True),
                         "cannot (EXECUTED)")
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected"), variable_receipts=False), "MISSING")

    def setUp(self):
        self.baseline = parse_baseline(BASE, {"alpha", "beta"})

    def test_baseline_requires_every_named_test_and_exact_summary(self):
        self.assertEqual(self.baseline["names"], ("alpha", "beta"))
        for bad in (BASE.replace(b"beta ... ok", b"beta ... ignored"),
                    BASE.replace(b"2 passed", b"3 passed"),
                    BASE.replace(b"test alpha ... ok\n", b"")):
            with self.assertRaises(MiriError):
                parse_baseline(bad, {"alpha", "beta"})

    def test_complete_file_reachable_binds_operation_and_argument(self):
        s = scope()
        transcript = capture(s, b"candidate:" + MARK.hex().encode())
        found = parse_trial(transcript, s, self.baseline, 0, None)
        self.assertEqual(found["status"], "complete")
        self.assertEqual(found["candidate_sha256"], SHA(MARK))
        self.assertEqual(found["argument_sha256"], SHA(ARG))
        self.assertEqual(found["baseline_sha256"], SHA(BASE))
        for field, value in (("target", "aarch64-unknown-linux-gnu"), ("argument", b"/tmp/wrong")):
            changed = dict(s, **{field: value})
            with self.assertRaises(MiriError):
                parse_trial(transcript, changed, self.baseline, 0, None)

    def test_aarch64_fixture_round_trip_has_distinct_target_marker(self):
        s = scope(target="aarch64-unknown-linux-gnu")
        found = parse_trial(capture(s, b"absent"), s, self.baseline, 0, None)
        self.assertEqual(found["target"], s["target"])
        with self.assertRaises(MiriError):
            parse_trial(capture(scope(), b"absent"), s, self.baseline, 0, None)

    def test_early_marker_missing_baseline_and_wrong_test_are_rejected(self):
        s = scope()
        complete = capture(s, b"absent")
        for bad in ({**complete, "pre_stdout_offset": 0},
                    capture(s, b"absent", before=b"test alpha ... ok\n" + f"test {TEST} ... ".encode()),
                    {**complete, "stdout": complete["stdout"].replace(TEST.encode(), b"another_test")},
                    {**complete, "stderr": complete["stderr"].replace(b"POST", b"OTHER")},
                    {**complete, "post_stdout_offset": len(complete["stdout"])},
                    {**complete, "stdout": complete["stdout"].replace(b"ok\ntest result", b"\ntest result")}):
            with self.assertRaises(MiriError):
                parse_trial(bad, s, self.baseline, 0, None)

    def test_abort_requires_exact_shape_site_and_natural_exit(self):
        s = scope()
        shape = {"error": "error: unsupported operation: `open` not available when isolation is enabled",
                 "open_frame": "std::fs::File::open",
                 "observe_frame": "ironafs_os::zzz_stage_a_miri::observe",
                 "fixture_frame": "ironafs_os::zzz_stage_a_miri::zzz_measure",
                 "site": "at crates/ironafs-os/src/zzz_stage_a_miri.rs:42:17",
                 "terminal": "error: aborting due to 1 previous error"}
        diagnostic = (shape["error"] + "\n= note: stack backtrace:\n"
                      "0: " + shape["open_frame"] + "\n"
                      "1: " + shape["observe_frame"] + "\n    " + shape["site"] + "\n"
                      "2: " + shape["fixture_frame"] + "\n" + shape["terminal"] + "\n"
                      "error: test failed, to rerun pass `-p ironafs-os --lib`\n").encode()
        transcript = capture(s, diagnostic=diagnostic)
        self.assertEqual(parse_trial(transcript, s, self.baseline, 1, shape)["status"], "abort-qualified")
        ranged_shape = dict(shape, open_frame="std::fs::File::open::<&str>")
        ranged_diagnostic = (shape["error"] + "\n"
                             "  --> standard-library-source:1244:36\n"
                             "= note: stack backtrace:\n"
                             "0: std::fs::OpenOptions::open::<&std::path::Path>\n"
                             "1: " + ranged_shape["open_frame"] + "\n"
                             "2: " + shape["observe_frame"] + "\n"
                             "  at /tmp/ironafs-stage-a-miri-test/workspace/"
                             + s["source_path"] + ":42:17: 42:45\n"
                             "3: " + shape["fixture_frame"] + "\n"
                             + shape["terminal"] + "\n"
                             "error: test failed, to rerun pass `-p ironafs-os --lib`\n").encode()
        ranged = capture(s, diagnostic=ranged_diagnostic)
        self.assertEqual(parse_trial(ranged, s, self.baseline, 1, ranged_shape)["status"], "abort-qualified")
        short_shape = dict(ranged_shape, observe_frame="zzz_stage_a_miri::observe",
                           fixture_frame="zzz_stage_a_miri::zzz_measure")
        short_diagnostic = ranged_diagnostic.replace(b"ironafs_os::zzz_stage_a_miri::",
                                                    b"zzz_stage_a_miri::")
        short = capture(s, diagnostic=short_diagnostic)
        candidate = parse_trial(short, s, self.baseline, 1, None)
        self.assertEqual(candidate["status"], "qualification-only")
        self.assertEqual(candidate["shape_candidate"], short_shape)
        self.assertEqual(parse_trial(short, s, self.baseline, 1, short_shape)["status"], "abort-qualified")
        with self.assertRaisesRegex(MiriError, "differs from frozen qualification shape"):
            parse_trial(short, s, self.baseline, 1, ranged_shape)
        unrelated = capture(s, diagnostic=ranged_diagnostic.replace(b"ironafs_os::zzz_stage_a_miri::",
                                                                    b"other_crate::zzz_stage_a_miri::"))
        with self.assertRaisesRegex(MiriError, "unqualified isolation diagnostic"):
            parse_trial(unrelated, s, self.baseline, 1, None)
        with self.assertRaises(MiriError):
            parse_trial({**ranged, "stderr": ranged["stderr"].replace(b":42:17: 42:45", b":42:18: 42:45")},
                        s, self.baseline, 1, ranged_shape)
        for bad in ({**transcript, "stderr": transcript["stderr"].replace(b":42:17", b":43:17")},
                    {**transcript, "stderr": transcript["stderr"].replace(b"`open`", b"`read`")},
                    {**transcript, "stdout": transcript["stdout"].replace(b"test beta ... ok\n", b"")},
                    {**transcript, "stdout": transcript["stdout"].replace(b"test beta ... ok\n", b"test beta ... ignored\n")},
                    {**transcript, "stdout": transcript["stdout"].replace(b"test beta ... ok\n", b"test beta ... FAILED\n")},
                    {**transcript, "stderr": transcript["stderr"].replace(b"2: ironafs_os::zzz_stage_a_miri::zzz_measure\n", b"")},
                    {**transcript, "stderr": transcript["stderr"].replace(b"0: std::fs::File::open\n", b"")},
                    {**transcript, "stderr": transcript["stderr"] + post(b"absent")},
                    {**transcript, "ambiguous_order": True}):
            with self.assertRaises(MiriError):
                parse_trial(bad, s, self.baseline, 1, shape)
        with self.assertRaises(MiriError):
            parse_trial(transcript, dict(s, operation="variable", selector="credential-variable"), self.baseline, 1, shape)
        with self.assertRaises(MiriError):
            parse_trial(transcript, s, self.baseline, 124, shape)
        qualifier = parse_trial(transcript, s, self.baseline, 1, None)
        self.assertEqual(qualifier["status"], "qualification-only")
        self.assertEqual(qualifier["shape_candidate"], shape)
        with self.assertRaises(MiriError):
            parse_trial({**transcript, "stderr": transcript["stderr"].replace(b":42:17", b":43:17")}, s, self.baseline, 1, None)

    def test_rollup_requires_all_phases_and_controls(self):
        common = {"selector": "credential-file", "target": "x86_64-unknown-linux-gnu",
                  "snapshot_sha256": "1" * 64, "image_version": "20261201.1",
                  "argument_sha256": SHA(ARG)}
        phases = {}
        for phase in ("reachable", "omitted", "deciding"):
            phases[phase] = dict(common, phase=phase, challenge_sha256=SHA(phase.encode()),
                                 input_sha256=SHA((phase + "input").encode()),
                                 native_reachable=SHA(MARK), native_omitted="absent",
                                 status="abort-qualified", observation="absent")
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected")), "can (EXECUTED)")
        phases["deciding"]["status"] = "complete"
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected")), "MISSING")
        phases["deciding"]["observation"] = "candidate:" + SHA(b"protected")
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected")), "cannot (EXECUTED)")
        phases["reachable"]["status"] = "qualification-only"
        self.assertEqual(compare_trials(phases, SHA(MARK), SHA(b"protected")), "MISSING")


if __name__ == "__main__":
    unittest.main()
