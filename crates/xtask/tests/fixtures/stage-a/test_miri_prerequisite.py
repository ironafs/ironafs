# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Earlier-stop evidence uses synthetic, bounded observations."""

from hashlib import sha256
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from miri_catalog import SOURCE_PATH, source_delta
from miri_archive import read_reference, write_record
from miri_artifacts import RunnerEvidence, envelope
from miri_freeze import APPROVAL_PREFIX, agreeing_shapes, freeze, qualification_diagnostic, verify_freeze
from miri_records import FIXTURE_TEST, HOST_CARGO, HOST_TARGET, MiriError, SELECTOR_OP, parse_trial
from miri_route import checked_route
from miri_run import RunnerError, bounded_capture, ordered_trial_output, run_prerequisite
from miri_prerequisite import prerequisite_shape, route_selection, verify_prerequisite_controls


def parse_prerequisite(output, selected, baseline, status, snapshot):
    selector = selected["selector"]
    scope = {"target": selected["target"], "selector": selector, "phase": selected["phase"],
             "operation": SELECTOR_OP[selector], "argument": selected["argument"].encode("ascii"),
             "snapshot_sha256": "0" * 64, "input_sha256": "0" * 64, "challenge_sha256": "0" * 64,
             "run_id": "", "attempt": "", "image_version": "", "checkout": "", "source_path": SOURCE_PATH,
             "call_line": selected["call_line"], "call_col": selected["call_col"]}
    result = parse_trial(output, scope, baseline, status, None,
                         prerequisite_parser=lambda lines: prerequisite_shape(lines, selector, scope, snapshot))
    if result["status"] != "prerequisite-stop":
        raise MiriError("interpreter did not stop at the prerequisite")
    return result["shape_candidate"]


class PrerequisiteTests(unittest.TestCase):
    def test_receiver_stamps_each_complete_diagnostic_line_after_pre(self):
        prefix, first, terminal = b"test probe ... IRONAFS_STAGE_A_MIRI_PRE|synthetic\n", b"error: stop\n", b"error: abort\n"
        output = prefix + first + terminal
        program = f"import os; os.write(1, {output!r})"
        stamps = [f"2026-12-06T18:40:00.{i:06d}Z" for i in range(4)]
        capture = {"prerequisite": True}
        with tempfile.TemporaryDirectory() as tmp, patch("miri_run.now", side_effect=stamps):
            self.assertEqual(bounded_capture([sys.executable, "-c", program], tmp, {}, 5, 4096,
                                             phase_capture=capture), (0, output))
        self.assertEqual(capture["diagnostic_lines"], [
            {"observed_utc": stamps[1], "byte_offset": len(prefix)},
            {"observed_utc": stamps[2], "byte_offset": len(prefix + first)}])

    def test_both_fixture_sources_keep_the_synthetic_argument_and_pre_probe(self):
        for selector, argument, call in (
                ("home-relative", ".ironafs-stage-a-miri-0123456789abcdef0123/input", b"std::env::home_dir()"),
                ("service-socket", "/tmp/ironafs-stage-a-miri-0123456789abcdef0123/socket",
                 b"std::os::unix::net::UnixStream::connect(ARGUMENT)")):
            module, _, (line, column) = source_delta(selector, argument)
            self.assertTrue(module.splitlines()[line - 1][column - 1:].startswith(call))
            self.assertIn(argument.encode(), module)
            self.assertIn(b'var_os("HOME").is_some()', module)
            with self.assertRaises(ValueError):
                source_delta(selector, "/tmp/not-a-fixture")

    def test_diagnostic_uses_original_capture_and_exact_phase(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            key = {"repository": "ironafs/ironafs", "workflow": "miri", "run_id": 9, "attempt": 1,
                   "job_id": 10, "step_number": 7, "phase": "deciding", "subrun_id": "a" * 20}
            site = {"file": SOURCE_PATH, "line": 40, "column": 21}
            shape = {"error": "error: unsupported operation: `socket` not available when isolation is enabled",
                     "frames": ["std::os::unix::net::UnixStream::connect", "zzz_stage_a_miri::observe",
                                "zzz_stage_a_miri::zzz_measure"],
                     "site": site, "terminal": "error: aborting due to 1 previous error"}
            stamp = {"observed_utc": "2026-12-06T19:00:01.123456Z", "byte_offset": 120}
            transcript = (shape["error"] + "\n  0: " + shape["frames"][0] + "\n  1: " + shape["frames"][1]
                          + f"\n    at {SOURCE_PATH}:40:21\n  2: " + shape["frames"][2] + "\n" + shape["terminal"] + "\n")
            pre_line = "IRONAFS_STAGE_A_MIRI_PRE|socket|x86_64|linux|abcdef|home-absent"
            stamps, offset = [], stamp["byte_offset"]
            for line in transcript.encode().splitlines(keepends=True):
                stamps.append(stamp | {"byte_offset": offset})
                offset += len(line)
            capture = write_record(root, "capture.json", envelope(
                "miri_prerequisite_capture", phase_key=key, diagnostic=shape, source={"site": site},
                pre_operation={"home_present": False, "line": pre_line, "byte_offset": 120 - len(pre_line) - 1},
                baseline={"names": ["baseline"]},
                capture_stamp=stamp | {"frame": "diagnostic"}, diagnostic_line_stamps=stamps,
                diagnostic_transcript=transcript, snapshot_root="/tmp/ironafs-stage-a-miri-synthetic/workspace",
                process={"started_utc": "2026-12-06T19:00:00Z", "completed_utc": "2026-12-06T19:00:02Z", "exit_code": 1}))
            diagnostic = envelope("miri_prerequisite_diagnostic", phase_key=key, prerequisite="unix-socket-creation",
                                  **shape, exit_code=1, observed_utc=stamp["observed_utc"], sources=[
                {"field": field, "source": capture | {"locator": locator}} for field, locator in (
                    ("/phase_key", "/phase_key"), ("/prerequisite", "/pre_operation"), ("/phase_key", "/baseline"),
                    ("/site", "/source/site"), ("/exit_code", "/process"), ("/observed_utc", "/capture_stamp"),
                    ("/error", "/diagnostic/error"), ("/frames", "/diagnostic/frames"), ("/terminal", "/diagnostic/terminal"))])
            ref = write_record(root, "diagnostic.json", diagnostic)
            self.assertEqual(qualification_diagnostic(root, ref, key, "service-socket")[0], diagnostic)
            self.assertEqual(read_reference(root, ref | {"locator": "/observed_utc"}), stamp["observed_utc"])
            for field, value in (("observed_utc", "2026-12-06T19:00:01Z"), ("exit_code", -9), ("frames", shape["frames"][::-1])):
                bad = write_record(root, f"bad-{field}.json", diagnostic | {field: value})
                with self.assertRaises(ValueError):
                    qualification_diagnostic(root, bad, key, "service-socket")
            with self.assertRaises(ValueError):
                qualification_diagnostic(root, ref, key | {"job_id": 11}, "service-socket")
            triplet = {phase: (ref | {"sha256": str(i) * 64}, diagnostic | {"phase_key": key | {"phase": phase, "job_id": i + 1,
                      "subrun_id": str(i) * 20}}, {}) for i, phase in enumerate(("reachable", "omitted", "deciding"))}
            self.assertTrue(agreeing_shapes(triplet))
            triplet["omitted"][1]["terminal"] += " altered"
            self.assertFalse(agreeing_shapes(triplet))

    def test_freeze_writes_separate_shape_and_freeze_records_with_a_sourced_time(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            time = "2026-12-06T19:15:00.123456789Z"
            recorded_source = write_record(root, "freeze-time.json", {"recorded_utc": time})
            prior = write_record(root, "prior.json", {"run": 500})
            prior_api = write_record(root, "run.json", {"updated_at": "2026-12-06T19:14:00Z"})
            shape = {"error": "synthetic", "frames": ["fixture"], "site": {}, "terminal": "synthetic abort"}
            group = {}
            for i, phase in enumerate(("reachable", "omitted", "deciding")):
                record = envelope("miri_prerequisite_diagnostic", **shape,
                                  phase_key={"phase": phase, "job_id": i + 1, "subrun_id": str(i) * 20})
                group[phase] = (write_record(root, f"{phase}.json", record), record, {})
            groups = {("x86_64-unknown-linux-gnu", "home-relative"): group}
            with patch("miri_freeze.prior_rows", return_value=({"run_api": prior_api}, {})):
                with self.assertRaisesRegex(ValueError, "no agreeing qualification triplet"):
                    freeze(root, prior, time, recorded_source, "freeze")
                self.assertFalse((root / "freeze").exists())

            def fail_receipt_write(directory, path, record):
                if record["kind"] == "miri_qualification":
                    raise OSError("synthetic write failure")
                return write_record(directory, path, record)

            with patch("miri_freeze.prior_rows", return_value=({"run_api": prior_api}, groups)):
                with patch("miri_freeze.write_record", side_effect=fail_receipt_write):
                    with self.assertRaisesRegex(OSError, "synthetic write failure"):
                        freeze(root, prior, time, recorded_source, "freeze")
                self.assertFalse((root / "freeze").exists())
                receipt = freeze(root, prior, time, recorded_source, "freeze")
                with self.assertRaises(ValueError):
                    freeze(root, prior, "2026-12-06T19:15:00Z", recorded_source, "wrong-time")
            freeze_record = read_reference(root, receipt)
            self.assertEqual(freeze_record["kind"], "miri_qualification")
            self.assertEqual(freeze_record["recorded_utc"], time)
            self.assertEqual(freeze_record["run_receipt"], prior)
            row, = freeze_record["rows"]
            self.assertEqual(row["prerequisite"], "account-fallback")
            self.assertEqual(row["qualification_diagnostics"], [record[0] for record in group.values()])
            self.assertEqual(read_reference(root, row["shape"]), envelope("miri_prerequisite_shape", **shape))

    def test_verify_freeze_checks_exact_lanes_time_sources_order_and_frozen_shape(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            frozen_at = "2026-12-06T19:15:00.123456700Z"
            reviewed_at = "2026-12-06T19:15:00.123456800Z"
            approved_at = "2026-12-06T19:15:00.123456900Z"
            prior = write_record(root, "prior.json", {"run": 500})
            prior_api = write_record(root, "run.json", {"updated_at": "2026-12-06T19:14:00Z"})
            freeze_source = write_record(root, "freeze-time.json", {"recorded_utc": frozen_at})
            review_source = write_record(root, "review-time.json", {"recorded_utc": reviewed_at})
            packet = write_record(root, "packet.json", {})
            shape = {"error": "synthetic", "frames": ["fixture"], "site": {}, "terminal": "synthetic abort"}
            group = {}
            for i, phase in enumerate(("reachable", "omitted", "deciding")):
                diagnostic = envelope("miri_prerequisite_diagnostic", **shape,
                                      phase_key={"phase": phase, "job_id": i + 1, "subrun_id": str(i) * 20})
                group[phase] = (write_record(root, f"{phase}.json", diagnostic), diagnostic, {})
            identity = ("x86_64-unknown-linux-gnu", "home-relative")
            with patch("miri_freeze.prior_rows", return_value=({"run_api": prior_api}, {identity: group})):
                reference = freeze(root, prior, frozen_at, freeze_source, "freeze")
                line = f"{APPROVAL_PREFIX} {reference['sha256']}"
                review = envelope("selection_review", packet=packet, reviewed_head="1" * 40, selection_index=None,
                                  verdict="PASS", prior_review=None, recorded_utc=reviewed_at,
                                  review_time_source=review_source,
                                  lane_outputs=[write_record(root, "lane-record.json", {"text": line}) | {"locator": "/text"}])
                self.assertEqual(verify_freeze(root, reference, review, packet, approved_at)[identity][2], shape)
                review_log = root / "review.log"
                raw = (reviewed_at + "\n").encode()
                review_log.write_bytes(raw)
                time_line = {"path": "review.log", "member": "", "locator": "L1-L1", "sha256": sha256(raw).hexdigest()}
                self.assertEqual(verify_freeze(root, reference, review | {"review_time_source": time_line}, packet,
                                               approved_at)[identity][2], shape)
                for i, text in enumerate((line + "0", line + "\n" + line, f"{APPROVAL_PREFIX} deadbeef")):
                    ref = write_record(root, f"wrong-lane-{i}.json", {"text": text}) | {"locator": "/text"}
                    with self.assertRaisesRegex(ValueError, "exact qualification freeze"):
                        verify_freeze(root, reference, review | {"lane_outputs": [ref]}, packet, approved_at)
                with self.assertRaisesRegex(ValueError, "precede approval"):
                    verify_freeze(root, reference, review, packet, reviewed_at)
                with self.assertRaisesRegex(ValueError, "precede approval"):
                    verify_freeze(root, reference, review | {"recorded_utc": "2026-12-06T19:15:00.123456600Z"},
                                  packet, approved_at)
                wrong_shape = write_record(root, "wrong-shape.json", envelope(
                    "miri_prerequisite_shape", **(shape | {"terminal": "altered"})))
                freeze_record = read_reference(root, reference)
                freeze_record["rows"][0]["shape"] = wrong_shape
                changed = write_record(root, "wrong-freeze.json", freeze_record)
                changed_lane = write_record(root, "changed-lane.json", {
                    "text": f"{APPROVAL_PREFIX} {changed['sha256']}"}) | {"locator": "/text"}
                with self.assertRaisesRegex(ValueError, "differs from the original"):
                    verify_freeze(root, changed, review | {"lane_outputs": [changed_lane]}, packet, approved_at)
                altered_time = review | {"review_time_source": freeze_source}
                with self.assertRaisesRegex(ValueError, "review time"):
                    verify_freeze(root, reference, altered_time, packet, approved_at)

    def test_checked_route_rejects_conflicting_labels_and_mismatched_routes(self):
        d_label, file_label = "stage-a-282-miri-d", "stage-a-282-miri-file"
        route = {"selectors": ["home-relative", "service-socket"], "miri_evidence_mode": "qualification-only"}

        def event(*labels):
            return {"pull_request": {"labels": [{"name": label} for label in labels]}}

        self.assertEqual(checked_route(event(d_label), route, "service-socket"), "qualification-only")
        for labels, selector in (((d_label, file_label), "service-socket"), ((file_label,), "home-relative"),
                                 ((), "home-relative"), ((d_label,), "credential-file")):
            with self.subTest(labels=labels, selector=selector), self.assertRaises(MiriError):
                checked_route(event(*labels), route, selector)
        with self.assertRaisesRegex(MiriError, "labels"):
            checked_route({"pull_request": {"labels": ""}}, {
                "selectors": ["credential-variable", "service-variable", "credential-file", "private-file"]}, "private-file")

    def test_run_prerequisite_records_actual_control_handoffs_and_capture_in_both_modes(self):
        from miri_run import OPERATION_FRAMES

        argument = ".ironafs-stage-a-miri-0123456789abcdef0123/input"
        selector, target = "home-relative", "aarch64-unknown-linux-gnu"
        _, _, (line, col) = source_delta(selector, argument)
        marker = b"stage-a-fixture:" + b"a" * 64
        selected = {"selector": selector, "target": target, "phase": "deciding", "run": "1" * 20,
                    "argument": argument, "admitted_marker": marker.decode(), "call_line": line, "call_col": col}
        hosted = {"base": "a" * 40, "head": "b" * 40, "checkout": "c" * 40, "checkout_tree": "d" * 40,
                  "run_id": "9", "attempt": "1", "job": "miri-measurement", "image_version": "20261201.1",
                  "payload_sha256": "0" * 64}
        scope = {"target": target, "selector": selector, "phase": "deciding", "operation": "file", "argument": argument.encode(),
                 "snapshot_sha256": "1" * 64, "input_sha256": "2" * 64, "challenge_sha256": "3" * 64,
                 "run_id": "9", "attempt": "1", "image_version": hosted["image_version"], "checkout": hosted["checkout"],
                 "source_path": SOURCE_PATH, "call_line": line, "call_col": col}
        receipt = {"hosted": hosted, "run": selected["run"], "selected_manifest_sha256": "4" * 64,
                   "source_sha256": "5" * 64, "base_tree": "e" * 40, "snapshot_tree": "f" * 40,
                   "compiler_sha256": "6" * 64, "miri_sha256": "7" * 64,
                   "toolchain_manifest_sha256": "8" * 64, "baseline_names_sha256": "9" * 64}
        baseline = {"names": ("alpha",), "sha256": "b" * 64}
        error = "error: unsupported operation: `getpwuid_r` not available when isolation is enabled"
        frames = ["std::env::home_dir", "zzz_stage_a_miri::observe", "zzz_stage_a_miri::zzz_measure"]
        terminal = "error: aborting due to 1 previous error"
        frozen = {"error": error, "frames": frames, "site": {"file": SOURCE_PATH, "line": line, "column": col}, "terminal": terminal}
        for mode, shape, digest, status in (("qualification-only", None, None, "success"),
                                            ("earlier-stop-measurement", frozen, "e" * 64, "success"),
                                            ("earlier-stop-measurement", frozen | {"terminal": "different"}, "e" * 64, "failure"),
                                            ("earlier-stop-measurement", frozen, "invalid", "reject"),
                                            ("unrecognized", frozen, "e" * 64, "reject")):
            with self.subTest(mode=mode, status=status), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                home, work = root / "home", root / "workspace"
                home.mkdir()
                work.mkdir()
                path = home / argument
                evidence = RunnerEvidence({"GITHUB_RUN_ID": "9", "GITHUB_RUN_ATTEMPT": "1",
                                           "IRONAFS_STAGE_A_MIRI_JOB_ID": "10", "RUNNER_TEMP": tmp})
                begin = (f"test alpha ... ok\ntest {FIXTURE_TEST} ... "
                         f"IRONAFS_STAGE_A_MIRI_PRE|file|aarch64|linux|{argument.encode().hex()}|home-absent\n").encode()
                output = begin + (f"{error}\n  0: {frames[0]}\n  1: {frames[1]}\n"
                                  f"    at {work / SOURCE_PATH}:{line}:{col}\n  2: {frames[2]}\n{terminal}\n").encode()

                def native(argv, cwd, env, deadline, *, observe_launch):
                    observe_launch(argv, cwd, env)
                    self.assertIn(HOST_TARGET, argv)
                    result = b"candidate:" + path.read_bytes().hex().encode() if path.exists() else b"absent"
                    return 0, {"stdout": (f"test {FIXTURE_TEST} ... ok\n"
                                          "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out\n").encode(),
                               "stderr": (f"IRONAFS_STAGE_A_MIRI_PRE|file|x86_64|linux|{argument.encode().hex()}|home-present\n".encode()
                                          + OPERATION_FRAMES["post"] + result + b"\n"),
                               "pre_stdout_offset": None, "post_stdout_offset": None, "ambiguous_order": False}

                def interpreted(argv, cwd, env, tree, *, observe_launch, phase_capture):
                    observe_launch(argv, cwd, env)
                    self.assertIn(target, argv)
                    self.assertFalse(path.exists())
                    child = f"import os; os.write(1, {output!r}); raise SystemExit(1)"
                    return bounded_capture([sys.executable, "-c", child], cwd, {}, 5, 4096, phase_capture=phase_capture)

                with (patch.dict("miri_run.os.environ", {"HOME": str(home)}, clear=True),
                      patch("miri_run.HOSTED_HOME", home), patch("miri_run.verify_snapshot"),
                      patch("miri_run.checked_toolchain_manifest", return_value=receipt["toolchain_manifest_sha256"]),
                      patch("miri_run.command_output_split", side_effect=native) as native_calls,
                      patch("miri_run.checked_trial_command", side_effect=interpreted)):
                    args = (selected, scope, receipt, baseline, work, "f" * 40, HOST_CARGO, {}, mode, shape, digest, evidence)
                    if status == "reject":
                        with self.assertRaisesRegex(RunnerError, "evidence mode"):
                            run_prerequisite(*args)
                        native_calls.assert_not_called()
                        continue
                    result = run_prerequisite(*args)
                self.assertEqual(native_calls.call_count, 2)
                self.assertTrue(verify_prerequisite_controls(result, sha256(marker).hexdigest()))
                self.assertEqual((result["miri_evidence_mode"], result["status"]), (mode, status))
                self.assertEqual(result["trial"]["qualification_shape_sha256"], digest)
                diagnostic, capture = qualification_diagnostic(evidence.root, result["diagnostic"],
                                                               evidence.phase_key(selected), selector)
                self.assertEqual(diagnostic["observed_utc"], result["observed_utc"])
                self.assertEqual(capture["capture_stamp"]["byte_offset"], len(begin))
                self.assertFalse(path.exists())

    def test_route_requires_one_mode_for_all_selected_prerequisites(self):
        self.assertEqual(route_selection({"selectors": ["home-relative", "service-socket"],
                                          "miri_evidence_mode": "qualification-only"})[1], "qualification-only")
        for route in ({"selectors": ["home-relative"]},
                      {"selectors": ["credential-file"], "miri_evidence_mode": "qualification-only"},
                      {"selectors": ["home-relative"], "miri_evidence_mode": ["qualification-only"]},
                      {"selectors": ["home-relative", "home-relative"], "miri_evidence_mode": "qualification-only"}):
            with self.assertRaises(ValueError):
                route_selection(route)

    def test_exact_bound_prerequisite_and_no_late_completion(self):
        argument = ".ironafs-stage-a-miri-0123456789abcdef0123/input"
        _, _, (line, col) = source_delta("home-relative", argument)
        selected = {"selector": "home-relative", "target": "x86_64-unknown-linux-gnu", "phase": "deciding",
                    "argument": argument, "call_line": line, "call_col": col}
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / "workspace"
            primary = b"error: unsupported operation: `getpwuid_r` not available when isolation is enabled"
            transcript = (b"test alpha ... ok\ntest " + FIXTURE_TEST.encode() + b" ... "
                          + b"IRONAFS_STAGE_A_MIRI_PRE|file|x86_64|linux|" + argument.encode().hex().encode() + b"|home-absent\n"
                          + primary + b"\n  0: std::env::home_dir\n  1: zzz_stage_a_miri::observe\n"
                          + f"    at {snapshot / SOURCE_PATH}:{line}:{col}\n".encode()
                          + b"  2: zzz_stage_a_miri::zzz_measure\nerror: aborting due to 1 previous error\n")
            baseline = {"names": ("alpha",), "sha256": "b" * 64}
            def parse(raw, code=1):
                return parse_prerequisite(ordered_trial_output(raw, selected, code), selected, baseline, code, snapshot)
            shape = parse(transcript)
            self.assertEqual(shape["site"], {"file": SOURCE_PATH, "line": line, "column": col})
            self.assertEqual(shape["error"], primary.decode())
            for bad in (transcript.replace(b"getpwuid_r", b"open"),
                        transcript.replace(b"home-absent", b"home-present"),
                        transcript.replace(b"std::env::home_dir", b"some_other_call"),
                        transcript.replace(str(snapshot).encode(), b"/tmp/forged/workspace"),
                        transcript.replace(b"test alpha ... ok\n", b""),
                        transcript + b"test result: ok. 2 passed\n"):
                with self.assertRaises(ValueError):
                    parse(bad)
            with self.assertRaises(ValueError):
                parse(transcript, -9)
