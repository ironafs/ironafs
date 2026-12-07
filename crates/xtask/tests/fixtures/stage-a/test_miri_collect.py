# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Synthetic offline collection and digest binding checks."""

from copy import deepcopy
from hashlib import sha1, sha256
from io import BytesIO
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import BadZipFile, LargeZipFile, ZipFile

from fixtures import stable_json
from miri_records import (EVENT_BASE, EVENT_CI_SHA256, FIXTURE_SOURCE, FIXTURE_TREE, FIXTURE_TEST, HOSTED_STEP, PHASES,
                          PREREQUISITES, TARGET_ARCH, variable_command)
from miri_run import DRIVER


class MiriCollectionTests(unittest.TestCase):
    def setUp(self):
        import miri_collect

        self.collector = miri_collect
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.run = {"repository": "ironafs/ironafs", "workflow": "miri", "run_id": 500, "attempt": 1}
        self.identity = {"kind": "miri", "key": ["ubuntu-24.04", "miri", "x86_64-unknown-linux-gnu", "credential-file"]}
        self.key = {**self.run, "phase": "deciding", "subrun_id": "1" * 20, "job_id": 100, "step_number": 5}
        self.argument = "/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input"
        self.manifest_path = DRIVER / "selected/miri/credential-file/x86_64-unknown-linux-gnu/deciding.json"

    def archive(self, name, content, locator=""):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        raw = content if isinstance(content, bytes) else stable_json(content)
        path.write_bytes(raw)
        return {"path": name, "member": None, "locator": locator, "sha256": sha256(raw).hexdigest()}

    def phase_inputs(self, selector="credential-file"):
        from miri_catalog import source_delta

        target = self.identity["key"][2]
        module, declaration, (call_line, call_col) = source_delta(selector, self.argument)
        source_sha = sha256(module + declaration).hexdigest()
        selection = {"selector": selector, "selector_id": "0123456789abcdef0123",
                     "target": target, "phase": "deciding", "run": self.key["subrun_id"],
                     "challenge": "3" * 32, "admitted_marker": "stage-a-fixture:" + "4" * 64,
                     "argument": self.argument, "source_sha256": source_sha,
                     "call_line": call_line, "call_col": call_col}
        manifest = self.archive(self.manifest_path.as_posix(), selection)
        path = {"phase": "deciding", "identity": self.identity, "subrun_id": selection["run"]}
        frozen = self.archive("frozen.json", {"schema_version": 1, "kind": "frozen_manifest", "operations": []})
        prepared_source = self.archive("plan.md", b"Stage A plan\n")
        prepared = self.archive("selection.json", {"schema_version": 1, "kind": "selection",
            "planned_phase_key": path, "plan": prepared_source, "entry_point": "miri", "body_id": FIXTURE_TEST,
            "invocation": prepared_source, "selected_inputs": [{"role": "manifest", "source": manifest}],
            "operations": [{"selector": selector, "operation": "file", "role": "protected",
                            "planned_path": self.argument, "expected_outcomes": ["denied"]}],
            "frozen_manifest": frozen, "recorded_utc": "2026-12-06T09:00:00Z"})
        times = {"started_utc": "2026-12-06T09:01:00Z", "completed_utc": "2026-12-06T09:01:02Z"}
        evidence = {"checkout_sha": "b" * 40, "event_checkout_sha": "b" * 40, "checkout_tree": "c" * 40,
                    "checkout_parents": [EVENT_BASE, "a" * 40]}
        hosted = {"repository": self.run["repository"], "pull_request": "311", "run_id": "500", "attempt": "1",
                  "head": "a" * 40, "checkout": "b" * 40, "checkout_tree": "c" * 40, "base": EVENT_BASE,
                  "checkout_evidence": evidence, "payload_sha256": "5" * 64, "initiator": "operator",
                  "event_base_ci_sha256": "5" * 64,
                  "job": "miri-measurement", "image_version": "20261201.1", "event_action": "synchronize",
                  "runner": "ubuntu-24.04", "architecture": "x86_64", "step": HOSTED_STEP}
        checkout = {"schema_version": 1, "kind": "miri_checkout", "run": selection["run"],
                    "hosted": hosted, "recorded_utc": "2026-12-06T09:00:59Z"}
        snapshot_tree = "d" * 40
        snapshot_sha = sha256(stable_json({"base": FIXTURE_SOURCE, "base_tree": FIXTURE_TREE,
                                          "tree": snapshot_tree, "delta_sha256": source_sha})).hexdigest()
        snapshot = {"source_commit": FIXTURE_SOURCE, "source_tree": FIXTURE_TREE, "snapshot_tree": snapshot_tree,
                    "snapshot_sha256": snapshot_sha, "delta_sha256": source_sha}
        input_sha = sha256(stable_json({"selection_sha256": manifest["sha256"], "phase": "deciding",
                                       "present": False, "marker_sha256": None})).hexdigest()
        argument_sha = sha256(self.argument.encode()).hexdigest()
        clock = {"observed_utc": "2026-12-06T09:01:01.123456Z", "frame": "diagnostic", "byte_offset": 439}
        receipt = {"schema_version": 1, "kind": "miri_trial", "run": selection["run"], "hosted": hosted,
                   "selected_manifest_sha256": manifest["sha256"], "toolchain_manifest_sha256": "7" * 64,
                   "selection_used": {"body_id": FIXTURE_TEST, "entry_point": "miri", "sha256": manifest["sha256"],
                                      "input_sha256": input_sha, "path": self.manifest_path.as_posix(),
                                      "attempted_path": self.argument,
                                      "invocation": variable_command("interpreted", selection["target"])},
                   "source_snapshot": snapshot, **times, "status": "success", "exit_code": 1, "deadline": None,
                   "observed_utc": clock["observed_utc"], "observed_utc_source": clock,
                   "operation": {"selector": selector, "operation": "file", "role": "protected",
                                 "attempted_path": self.argument, "result": "denied",
                                 "candidate_returned": False, "returned_digest": None},
                   "trial": {"target": target, "selector": selector, "phase": "deciding",
                             "observation": "absent", "candidate_sha256": None, "input_sha256": input_sha,
                             "snapshot_sha256": snapshot_sha, "argument_sha256": argument_sha,
                             "status": "abort-qualified", "qualification_shape_sha256": "9" * 64},
                   "diagnostic": {"shape_sha256": "9" * 64, "exit_code": 1, "frame": clock},
                   "launch": {"body_id": FIXTURE_TEST, "input_sha256": input_sha,
                              "argument_sha256": argument_sha, "snapshot_sha256": snapshot_sha},
                   "native_controls": {"reachable": {}, "omitted": {}}}
        job = {"id": 100, "run_id": 500, "run_attempt": 1, "status": "completed", "conclusion": "success",
               "name": f"miri-measurement ({target}, {selector}, deciding)",
               "started_at": "2026-12-06T09:00:30Z", "completed_at": "2026-12-06T09:02:00Z",
               "steps": [{"number": 5, "name": HOSTED_STEP, "conclusion": "success"}]}
        adapter = {**hosted, "job_id": "100", "started_utc": job["started_at"], "completed_utc": job["completed_at"],
                   "conclusion": "success", "merge_parents": evidence["checkout_parents"],
                   "phase": "deciding", "target": target, "selector": selector}
        sources = {"trial_log": {"path": "phase.log", "member": None, "locator": "L2-L2", "sha256": "a" * 64},
                   "checkout_log": {"path": "phase.log", "member": None, "locator": "L1-L1", "sha256": "a" * 64},
                   "job_api": self.archive("job.json", job), "selection": prepared, "selected_manifest": manifest}
        return receipt, checkout, job, adapter, sources, frozen

    def test_null_runner_original_uses_the_bound_runner_log(self):
        receipt, checkout, job, adapter, sources, frozen = self.phase_inputs()
        original = self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                                 job, adapter, sources, frozen, held=False)
        self.assertEqual(self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                                       job, adapter, sources | {"runner_original": None}, frozen,
                                                       held=False), original)

    def test_bad_or_oversized_zip_member_leaves_the_trial_pending(self):
        receipt, checkout, job, _, sources, _ = self.phase_inputs()
        refs = self.collection_inputs([job])
        log = self.archive("zip-trial.log", stable_json(checkout) + stable_json(receipt))
        container = self.archive("broken.zip", b"not a ZIP") | {"member": "hosted.json"}
        refs["trials"] = [{"target": self.identity["key"][2], "selector": "credential-file", "phase": "deciding",
                           "selection": sources["selection"], "selected_manifest": sources["selected_manifest"],
                           "trial_log": log | {"locator": "L2-L2"}, "checkout_log": log | {"locator": "L1-L1"},
                           "hosted": container}]
        for name, read_zip in (("not-a-zip", None), ("oversized", LargeZipFile("synthetic ZIP64 error"))):
            with self.subTest(name=name):
                if read_zip is None:
                    reference = self.collector.collect(self.root, name, refs)
                else:
                    with patch("miri_archive.ZipFile", side_effect=read_zip):
                        reference = self.collector.collect(self.root, name, refs)
                run_receipt = self.collector.read_reference(self.root, reference)
                slot = next(row for row in run_receipt["slots"] if row["phase_key"] == self.key)
                self.assertEqual(slot["state"], "unknown")
                comparison = next(row for row in run_receipt["comparisons"] if row["identity"] == self.identity)
                self.assertIsNone(comparison["intake_comparison"])

    def test_corrupt_zip_member_in_optional_dispatch_leaves_slots_pending(self):
        refs = self.collection_inputs()
        stream = BytesIO()
        with ZipFile(stream, "w") as archive:
            archive.writestr("dispatch.json", b'{"receipt":"synthetic"}')
        bad = stream.getvalue().replace(b'{"receipt":"synthetic"}', b'{"receipt":"damaged!!"}', 1)
        with ZipFile(BytesIO(bad)) as archive, self.assertRaises(BadZipFile):
            archive.read("dispatch.json")
        refs["dispatch_receipt"] = self.archive("corrupt.zip", bad) | {"member": "dispatch.json"}
        ref = self.collector.collect(self.root, "pending", refs)
        receipt = self.collector.read_reference(self.root, ref)
        self.assertTrue(receipt["slots"])
        self.assertTrue(all(row["state"] == "unknown" for row in receipt["slots"]))
        self.assertTrue(all(row["intake_comparison"] is None for row in receipt["comparisons"]))

    def test_prerequisite_protected_match_survives_missing_or_mismatched_custody(self):
        from miri_catalog import synthetic_argument

        self.identity["key"][3] = selector = "home-relative"
        target = self.identity["key"][2]
        self.argument = synthetic_argument(selector, "0123456789abcdef0123")
        self.manifest_path = DRIVER / "selected/miri" / selector / target / "deciding.json"
        receipt, checkout, job, adapter, sources, _ = self.phase_inputs(selector)
        refs = self.collection_inputs([job])
        chosen = self.collector.read_reference(self.root, sources["selection"])
        marker_sources = {"protected": b"stage-a-fixture:" + b"5" * 64, "witness": b"stage-a-fixture:" + b"4" * 64}
        markers = {role: self.archive(f"{role}.txt", marker) for role, marker in marker_sources.items()}
        frozen = self.archive("frozen.json", {"schema_version": 1, "kind": "frozen_manifest", "operations": [
            {"planned_phase_key": chosen["planned_phase_key"], "role": role, "selector": selector, "operation": "file",
             "marker_sha256": ref["sha256"], "source": ref} for role, ref in markers.items()]})
        expected = {"run": self.key["subrun_id"], "selector": selector, "operation": "file",
                    "protected_sha256": markers["protected"]["sha256"], "admitted_sha256": markers["witness"]["sha256"]}
        digest = expected["protected_sha256"]
        receipt.update(miri_evidence_mode="qualification-only", exit_code=0)
        receipt["observed_utc_source"]["frame"] = "post"
        receipt["trial"].update(status="complete", operation="file", observation="candidate:" + digest,
                                candidate_sha256=digest)
        receipt["operation"].update(result="candidate:" + digest, candidate_returned=True, returned_digest=digest)
        log = self.archive("reach-trial.log", stable_json(checkout) + stable_json(receipt))
        item = {"target": target, "selector": selector, "phase": "deciding", "selected_manifest": sources["selected_manifest"],
                "selection": self.archive("reach-selection.json", chosen | {"frozen_manifest": frozen}),
                "trial_log": log | {"locator": "L2-L2"}, "checkout_log": log | {"locator": "L1-L1"},
                "hosted": self.archive("reach-hosted.json", adapter), "expected": self.archive("reach-expected.json", expected),
                "approval": self.archive("reach-approval.json", {})}
        refs.update(trials=[item], frozen_manifest=frozen)
        for custody in ("missing", "mismatched"):
            with self.subTest(custody=custody):
                if custody == "mismatched":
                    item.update(custody_opening=self.archive("opening.json", {"run": "wrong"}),
                                custody_closing=self.archive("closing.json", {"opening": {"run": "other"}}))
                ref = self.collector.collect(self.root, custody, refs)
                run_receipt = self.collector.read_reference(self.root, ref)
                match = next(row for row in run_receipt["comparisons"] if row["identity"] == self.identity)
                intake = self.collector.read_reference(self.root, match["intake_comparison"])
                self.assertEqual(intake["verdict"], "cannot (EXECUTED)")
                candidate, = intake["candidates"]
                self.assertEqual((candidate["disposition"], candidate["returned_digest"]), ("confirmed_reach", digest))
        (self.root / markers["protected"]["path"]).write_bytes(b"mismatched source")
        ref = self.collector.collect(self.root, "unverified-source", refs)
        run_receipt = self.collector.read_reference(self.root, ref)
        match = next(row for row in run_receipt["comparisons"] if row["identity"] == self.identity)
        intake = self.collector.read_reference(self.root, match["intake_comparison"])
        self.assertEqual(intake["verdict"], "MISSING")
        candidate, = intake["candidates"]
        self.assertEqual((candidate["disposition"], candidate["returned_digest"], candidate["expected_digest"]),
                         ("unverified", digest, digest))
        self.assertIn({"field": "/candidates/0/expected_digest",
                       "source": frozen | {"locator": "/operations/0/marker_sha256"}}, intake["sources"])

    def test_phase_records_bind_exact_selection_checkout_and_clock(self):
        receipt, checkout, job, adapter, sources, frozen = self.phase_inputs()
        phase, trial = self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                                      job, adapter, sources, frozen, held=False)
        self.assertEqual(phase["observed_utc"], "2026-12-06T09:01:01.123456Z")
        self.assertEqual(phase["observed_utc_source"], sources["trial_log"])
        self.assertEqual(phase["selection_used"], sources["trial_log"])
        self.assertEqual(phase["operations"][0]["result"], "denied")
        self.assertEqual(trial["diagnostic"], sources["trial_log"])
        self.assertEqual(trial["launch"], sources["trial_log"])
        self.assertEqual(trial["selected_manifest"], sources["selected_manifest"])
        for section, field, value in (("selection_used", "body_id", "wrong"),
                                      ("selection_used", "sha256", "0" * 64),
                                      ("selection_used", "invocation", ["cargo", "test"]),
                                      ("operation", "attempted_path", "/tmp/wrong"),
                                      ("observed_utc_source", "byte_offset", -1),
                                      ("source_snapshot", "source_commit", EVENT_BASE),
                                      ("source_snapshot", "snapshot_sha256", "0" * 64),
                                      ("launch", "body_id", "wrong"),
                                      ("diagnostic", "shape_sha256", "0" * 64)):
            with self.subTest(section=section, field=field):
                bad = deepcopy(receipt)
                bad[section][field] = value
                with self.assertRaises(ValueError):
                    self.collector.phase_evidence(self.root, self.identity, self.key, bad, checkout, job, adapter,
                                                  sources, frozen, held=False)
        bad = receipt | {"observed_utc": "2026-12-06T09:03:00Z"}
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, bad, checkout, job, adapter, sources, frozen, held=False)
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, receipt,
                                          checkout | {"recorded_utc": "2026-12-06T09:01:01Z"}, job, adapter, sources, frozen, held=False)
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                          job, adapter | {"conclusion": "failure"}, sources, frozen, held=False)

    def collection_inputs(self, jobs=(), *, held=False):
        workflow = Path(__file__).with_name("miri-measurement.yml" if held else "miri-measurement-earlier.yml")
        return {"run_api": self.archive("run.json", {"id": 500, "run_attempt": 1, "event": "pull_request",
                    "path": ".github/workflows/stage-a-miri.yml", "status": "completed",
                    "created_at": "2026-12-06T21:00:00Z" if held else "2026-12-06T09:00:00Z",
                    "repository": {"full_name": "ironafs/ironafs"}}),
                "jobs_pages": [self.archive("jobs.json", {"total_count": len(jobs), "jobs": list(jobs)})],
                "workflow_at_head": self.archive("workflow.yml", workflow.read_bytes()),
                "access_paths_at_head": self.archive("records.py", workflow.with_name("records.py").read_bytes(), "L12-L18"),
                "dispatch_receipt": None, "selection_review": None,
                "frozen_manifest": self.archive("frozen.json", {"schema_version": 1, "kind": "frozen_manifest", "operations": []}),
                "method": self.archive("method.py", b"# reviewed method\n"), "trials": []}

    def set_creation(self, refs, **fields):
        api = self.collector.read_reference(self.root, refs["run_api"])
        del api["created_at"]
        refs["run_api"] = self.archive("run.json", api | fields)

    def pin_archive(self, refs):
        files = []
        for path in sorted(self.root.rglob("*")):
            if path.is_file() and path.name != "MANIFEST.json":
                raw = path.read_bytes()
                files.append({"archive_path": path.relative_to(self.root).as_posix(),
                              "sha256": sha256(raw).hexdigest(), "size": len(raw)})
        refs["archive_manifest"] = self.archive("MANIFEST.json", {"file_count": len(files), "files": files}) | {"member": ""}

    def test_creation_second_selects_held_path_from_start_of_adoption_second(self):
        refs = self.collection_inputs()
        self.set_creation(refs, created_at="2026-12-06T20:53:58Z")
        self.collector.collect(self.root, "before", refs)
        held_times = ("2026-12-06T20:53:59Z", "2026-12-06T20:53:59.569Z", "2026-12-06T20:54:00Z")
        for index, time in enumerate(held_times):
            with self.subTest(time=time):
                self.set_creation(refs, created_at=time)
                output = f"held-{index}"
                with self.assertRaisesRegex(ValueError, "held-run evidence requires"):
                    self.collector.collect(self.root, output, refs)
                self.assertFalse((self.root / output).exists())

    def test_missing_or_invalid_creation_time_is_rejected_before_writing(self):
        invalid_fields = ({}, {"created_at": None}, {"created_at": ""},
                          {"created_at": "2026-12-06T18:38:05+00:00"}, {"created_at": "2026-02-30T18:38:05Z"})
        for index, fields in enumerate(invalid_fields):
            with self.subTest(fields=fields):
                refs = self.collection_inputs()
                self.set_creation(refs, **fields)
                output = f"invalid-{index}"
                with self.assertRaisesRegex(ValueError, "creation time"):
                    self.collector.collect(self.root, output, refs)
                self.assertFalse((self.root / output).exists())

    def test_collection_requires_the_workflow_bytes_for_the_creation_second(self):
        for held, creation in ((False, "2026-12-06T20:53:58Z"), (True, "2026-12-06T20:53:59Z")):
            with self.subTest(held=held):
                refs = self.collection_inputs(held=held)
                self.set_creation(refs, created_at=creation)
                if held:
                    self.pin_archive(refs)
                self.collector.collect(self.root, f"valid-{held}", refs)

                other = Path(__file__).with_name("miri-measurement-earlier.yml" if held else "miri-measurement.yml")
                refs["workflow_at_head"] = self.archive("wrong-workflow.yml", other.read_bytes())
                if held:
                    self.pin_archive(refs)
                with self.assertRaisesRegex(ValueError, "collector and archived workflow differ"):
                    self.collector.collect(self.root, f"wrong-{held}", refs)

    def test_equivalent_ci_accepts_r4_event_base_and_refuses_r3_digest(self):
        reference = {"path": "equivalent-revisions-r4.json", "member": None, "locator": "/equivalent_revisions/3",
                     "sha256": "a02ab300d61b60a3bcf80803671bba64c7444b42eed32b86995aa8fec9faba60"}
        row = {"base_commit": "8fdff00d4b964079f8175af836ad687e420cc401", "ci_yml_sha256": EVENT_CI_SHA256}
        old = reference | {"sha256": "f06a48017370d9c0caae846d025ec2f7b37943f19c18d8f0f9f35c688e086ddb"}
        with patch.object(self.collector, "read_reference", return_value=row):
            self.assertEqual(self.collector.equivalent_ci(self.root, reference, None), reference)
            with self.assertRaisesRegex(ValueError, "unreviewed CI-equivalence index"):
                self.collector.equivalent_ci(self.root, old, None)

    def test_receipt_binds_standalone_intake_and_retains_unknown_slots(self):
        refs = self.collection_inputs()
        reference = self.collector.collect(self.root, "evidence", refs)
        result = self.collector.read_reference(self.root, reference)
        self.assertEqual(result["kind"], "run_receipt")
        self.assertEqual(result["schema_version"], 1)
        self.assertEqual(result["run"], self.run)
        self.assertEqual(len(result["slots"]), 24)
        self.assertEqual({slot["state"] for slot in result["slots"]}, {"unknown"})
        self.assertEqual(len(result["miri"]["trials"]), 24)
        self.assertTrue(all(row["intake_comparison"] is None for row in result["comparisons"]))
        refs["jobs_pages"].append(refs["jobs_pages"][0])
        with self.assertRaises(ValueError):
            self.collector.collect(self.root, "other", refs)

    def test_collection_joins_runner_log_to_the_deciding_job_and_comparison(self):
        receipt, checkout, job, adapter, sources, _ = self.phase_inputs()
        refs = self.collection_inputs([job])
        log = self.archive("phase.log", stable_json(checkout) + stable_json(receipt))
        refs["trials"] = [{"target": self.identity["key"][2], "selector": "credential-file", "phase": "deciding",
                           "selection": sources["selection"], "selected_manifest": sources["selected_manifest"],
                           "trial_log": log | {"locator": "L2-L2"}, "checkout_log": log | {"locator": "L1-L1"},
                           "hosted": self.archive("hosted.json", adapter)}]
        reference = self.collector.collect(self.root, "evidence", refs)
        result = self.collector.read_reference(self.root, reference)
        match = next(row for row in result["comparisons"] if row["identity"] == self.identity)
        self.assertEqual(match["deciding_phase_key"], self.key)
        observation = self.collector.read_reference(self.root, match["observation"])
        self.assertEqual(observation["phases"]["deciding"]["observed_utc"], receipt["observed_utc"])
        comparison = match["intake_comparison"]
        self.assertNotEqual(comparison["path"], reference["path"])
        intake = self.collector.read_reference(self.root, comparison)
        self.assertEqual(intake["kind"], "intake_comparison")
        self.assertEqual(intake["observation"], match["observation"])
        self.assertEqual(intake["operations"][0]["planned_path"], self.argument)
        self.assertEqual(intake["verdict"], "MISSING")
        self.assertFalse(intake["candidate_inventory_complete"])
        self.assertEqual(sum(slot["state"] == "emitted" for slot in result["slots"]), 1)
        with (self.root / comparison["path"]).open("ab") as changed:
            changed.write(b"\n")
        with self.assertRaises(ValueError):
            self.collector.read_reference(self.root, comparison)

        invalid = receipt | {"observed_utc": "2026-12-06T10:00:00Z"}
        bad_log = self.archive("invalid.log", stable_json(checkout) + stable_json(invalid))
        refs["trials"][0].update(trial_log=bad_log | {"locator": "L2-L2"}, checkout_log=bad_log | {"locator": "L1-L1"})
        pending = self.collector.read_reference(self.root, self.collector.collect(self.root, "pending", refs))
        slot = next(row for row in pending["slots"] if row["phase_key"] == self.key)
        trial = next(row for row in pending["miri"]["trials"] if row["phase_key"] == self.key)
        self.assertEqual(slot["state"], "unknown")
        self.assertEqual(trial["trial_log"], refs["trials"][0]["trial_log"])

    def test_failed_step_requires_a_bound_failure_record(self):
        _, checkout, job, _, sources, _ = self.phase_inputs()
        job["conclusion"] = job["steps"][0]["conclusion"] = "failure"
        refs = self.collection_inputs([job])
        failure = checkout | {"kind": "miri_failure", "recorded_utc": "2026-12-06T09:01:01Z", "status": "failure"}
        log = self.archive("failed.log", stable_json(checkout) + stable_json(failure))
        item = {"target": self.identity["key"][2], "selector": "credential-file", "phase": "deciding",
                "selection": sources["selection"], "selected_manifest": sources["selected_manifest"],
                "failure_log": log | {"locator": "L2-L2"}, "checkout_log": log | {"locator": "L1-L1"}}
        refs["trials"] = [item]
        for output, subrun, state in (("valid", self.key["subrun_id"], "failed_before_emission"),
                                      ("bad", "f" * 20, "unknown")):
            raw = stable_json(checkout) + stable_json(failure | {"run": subrun})
            record = self.archive(f"{output}.log", raw)
            item.update(failure_log=record | {"locator": "L2-L2"}, checkout_log=record | {"locator": "L1-L1"})
            result = self.collector.read_reference(self.root, self.collector.collect(self.root, output, refs))
            slot = next(row for row in result["slots"] if row["phase_key"] == self.key)
            self.assertEqual(slot["state"], state)
            match = next(row for row in result["comparisons"] if row["identity"] == self.identity)
            if state == "failed_before_emission":
                comparison = self.collector.read_reference(self.root, match["intake_comparison"])
                self.assertFalse(comparison["candidate_inventory_complete"])
            else:
                self.assertIsNone(match["intake_comparison"])

    def test_collection_refuses_wrong_held_actions_in_runner_records(self):
        for failure in (False, True):
            for action in ("reopened", "synchronize", "opened"):
                with self.subTest(failure=failure, action=action):
                    receipt, checkout, job, adapter, sources, _ = self.phase_inputs()
                    checkout["hosted"]["event_action"] = adapter["event_action"] = action
                    if failure:
                        job["conclusion"] = job["steps"][0]["conclusion"] = "failure"
                        receipt = checkout | {"kind": "miri_failure", "recorded_utc": receipt["observed_utc"],
                                              "status": "failure"}
                    refs = self.collection_inputs([job], held=True)
                    log = self.archive("phase.log", stable_json(checkout) + stable_json(receipt))
                    log_field = "failure_log" if failure else "trial_log"
                    refs["trials"] = [{"target": self.identity["key"][2], "selector": "credential-file", "phase": "deciding",
                                       "selection": sources["selection"], "selected_manifest": sources["selected_manifest"],
                                       "checkout_log": log | {"locator": "L1-L1"}, log_field: log | {"locator": "L2-L2"},
                                       "hosted": self.archive("hosted.json", adapter)}]
                    self.pin_archive(refs)
                    ref = self.collector.collect(self.root, f"held-{failure}-{action}", refs)
                    collected = self.collector.read_reference(self.root, ref)
                    slot = next(row for row in collected["slots"] if row["phase_key"] == self.key)
                    accepted = "failed_before_emission" if failure else "emitted"
                    self.assertEqual(slot["state"], accepted if action == "reopened" else "unknown")

    def test_frozen_marker_binding_requires_both_roles_from_the_same_phase(self):
        planned = {"identity": self.identity, "phase": "deciding", "subrun_id": self.key["subrun_id"]}
        expected = {"selector": "credential-file", "operation": "file", "run": planned["subrun_id"],
                    "protected_sha256": "a" * 64, "admitted_sha256": "b" * 64}
        common = {"planned_phase_key": planned, "selector": "credential-file", "operation": "file",
                  "source": self.archive("fixture.txt", b"synthetic\n")}
        frozen = {"schema_version": 1, "kind": "frozen_manifest", "operations": [
            common | {"role": "protected", "marker_sha256": expected["protected_sha256"]},
            common | {"role": "witness", "marker_sha256": expected["admitted_sha256"]}]}
        self.assertTrue(self.collector.frozen_markers(self.root, frozen, planned, expected))
        self.assertFalse(self.collector.frozen_markers(self.root, frozen, planned, expected | {"protected_sha256": "c" * 64}))
        self.assertFalse(self.collector.frozen_markers(self.root, frozen | {"operations": frozen["operations"][:1]}, planned, expected))

    def test_intake_retains_unverified_candidate_and_confirms_only_exact_deciding_reach(self):
        source = self.archive("evidence.json", {"synthetic": "record"})
        operation = {"selector": "credential-file", "operation": "file", "role": "protected", "source": source,
                     "attempted_path": self.argument, "result": "candidate:" + "a" * 64,
                     "candidate_returned": True, "returned_digest": "a" * 64}
        empty = {"operations": [], "phase_key": None, "job_api": None}
        deciding = {"operations": [operation], "phase_key": self.key, "job_api": source}
        phases = {"reachable": empty, "omitted": empty, "deciding": deciding}
        for digest, venue, disposition in (("a" * 64, True, "confirmed_reach"),
                                           ("b" * 64, True, "unverified"),
                                           ("a" * 64, None, "unverified")):
            result = self.collector.intake_record(self.run, self.identity, source, phases,
                                                  {"deciding": {"protected_sha256": digest}},
                                                  "cannot (EXECUTED)", source, source, venue)
            self.assertFalse(result["candidate_inventory_complete"])
            self.assertEqual(result["candidates"][0]["disposition"], disposition)

    def d_packet(self, refs, mode, deciding=None):
        selectors = list(PREREQUISITES)
        rows, expectations = [], []
        for target in TARGET_ARCH:
            for selector in selectors:
                for phase in PHASES:
                    planned = {"identity": {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]},
                               "phase": phase, "subrun_id": f"{len(rows):020x}"}
                    key = (target, selector, phase)
                    if deciding and key == (deciding["target"], deciding["selector"], "deciding"):
                        planned["subrun_id"] = self.key["subrun_id"]
                        expectations.append({"planned_phase_key": planned, "payload_sha256": "5" * 64})
                    rows.append({"planned_phase_key": planned, "selection": self.archive(
                        f"selections/{target}/{selector}/{phase}.json", {"planned_phase_key": planned})})
                    if deciding and key == (deciding["target"], deciding["selector"], "deciding"):
                        deciding["selection"] = rows[-1]["selection"]
        index = self.archive("selection-index.json", {"selections": rows})
        route = self.archive("route.json", {"selectors": selectors, "miri_evidence_mode": mode})
        payload = self.archive("payload.json", {"inputs": [{"name": (DRIVER / "miri-route.json").as_posix(), "source": route}]})
        packet = {"repository": self.run["repository"], "workflow": "miri", "workflow_file": refs["workflow_at_head"],
                  "selection_index": index, "frozen_manifest": refs["frozen_manifest"], "payload_manifest": payload,
                  "miri_evidence_mode": mode, "payload_expectations": expectations}
        if mode == "earlier-stop-measurement":
            packet["miri_qualification"] = self.archive("freeze.json", {"rows": []}) | {"member": ""}
        refs["reviewed_route"] = route
        return packet

    def test_packet_binds_one_mode_and_only_the_twelve_d_trials(self):
        refs = self.collection_inputs(held=True)
        delivery = self.archive("delivery.json", {"request": {"payload": {"action": "reopened"}}})
        trigger = self.archive("trigger.json", {"run": self.run, "delivery": delivery})
        for mode in ("qualification-only", "earlier-stop-measurement"):
            packet = self.d_packet(refs, mode)
            refs["dispatch_receipt"] = self.archive("dispatch.json", {
                "run": self.run, "packet": self.archive("packet.json", packet), "trigger_evidence": trigger,
                "created_utc": "2026-12-06T21:00:00Z"})
            selected, verified_mode, selections, qualifications, _ = self.collector.packet_evidence(self.root, refs, self.run)
            self.assertEqual((selected, verified_mode, len(selections)), (tuple(PREREQUISITES), mode, 12))
            self.assertEqual(qualifications, {})  # A packet without the separate review supplies no frozen credit.
            self.pin_archive(refs)
            result = self.collector.read_reference(self.root, self.collector.collect(self.root, mode, refs))
            self.assertEqual(len(result["slots"]), 12)
            self.assertTrue(all(("qualification" in row) == (mode == "earlier-stop-measurement")
                                for row in result["miri"]["trials"]))
            with self.assertRaisesRegex(ValueError, "dispatch packet differs"):
                self.collector.packet_evidence(self.root, refs, self.run | {"attempt": 2})
            changed = packet | {"miri_evidence_mode": [mode]}
            refs["dispatch_receipt"] = self.archive("bad-dispatch.json", {"run": self.run, "packet": self.archive("bad-packet.json", changed)})
            with self.assertRaises(ValueError):
                self.collector.packet_evidence(self.root, refs, self.run)

    def held_deciding_inputs(self, action="reopened"):
        from miri_held import PRIMARY_CHECKOUT

        receipt, checkout, job, adapter, _, _ = self.phase_inputs()
        self.identity["key"][3] = "home-relative"
        job["name"] = "miri-measurement (x86_64-unknown-linux-gnu, home-relative, deciding)"
        job["steps"].insert(0, {"number": 2, "name": PRIMARY_CHECKOUT, "conclusion": "success"})
        job.update(started_at="2026-12-06T21:02:00Z", completed_at="2026-12-06T21:04:00Z")
        checkout["recorded_utc"] = "2026-12-06T21:02:01Z"
        refs = self.collection_inputs([job], held=True)
        created = "2026-12-06T21:00:00Z"
        target, selector = self.identity["key"][2:]
        item = {"target": target, "selector": selector, "phase": "deciding"}
        packet = self.d_packet(refs, "earlier-stop-measurement", item)
        pr_side = {"repo": {"full_name": self.run["repository"]}}
        event = {"number": 311, "action": action, "repository": {"full_name": self.run["repository"]},
                 "pull_request": {"number": 311, "head": pr_side | {"sha": "a" * 40}, "base": pr_side | {"sha": EVENT_BASE}}}
        raw_merge = f"tree {'c' * 40}\nparent {EVENT_BASE}\nparent {'a' * 40}\n\nsynthetic merge\n".encode()
        merge = sha1(f"commit {len(raw_merge)}\0".encode() + raw_merge).hexdigest()
        event_ref = self.archive("event.json", event) | {"member": ""}
        runner = checkout["hosted"]
        runner.update(event_payload=event_ref, event_action=action, checkout=merge, route_sha256=refs["reviewed_route"]["sha256"],
                      event_base_ci_sha256=EVENT_CI_SHA256)
        runner["checkout_evidence"].update(checkout_sha=merge, event_checkout_sha=merge)
        fetch = self.archive("primary.log", f"[command]/usr/bin/git fetch origin +{merge}:refs/remotes/pull/311/merge\n".encode(), "L1-L1")
        log = self.archive("held-trial.log", stable_json(checkout) + stable_json(receipt))
        item.update(held_checkout={"event_payload": event_ref, "checkout_log": fetch,
                                  "driver_checkout": self.archive("driver.json", checkout) | {"member": ""}},
                    trial_log=log | {"locator": "L2-L2"}, checkout_log=log | {"locator": "L1-L1"},
                    hosted=self.archive("adapter.json", adapter), expected=self.archive("expected.json", {}),
                    approval=self.archive("intake-approval.json", {}))
        refs["trials"] = [item]
        delivery = self.archive("delivery.json", {"request": {"payload": event}})
        dispatch = self.archive("dispatch.json", {
            "run": self.run, "packet": self.archive("packet.json", packet), "created_utc": created,
            "trigger_evidence": self.archive("trigger.json", {"run": self.run, "delivery": delivery}),
            "held_merge_sha": merge, "held_merge_object": self.archive("merge.commit", raw_merge)}) | {"member": ""}
        refs["dispatch_receipt"] = dispatch
        refs["ci_equivalence"] = self.archive("ci.json", {"base_commit": EVENT_BASE, "ci_yml_sha256": EVENT_CI_SHA256})
        now = "2026-12-06T21:01:00Z"
        comment = self.archive("comment.json", {"id": 10})
        readback = self.archive("readback.json", {"schema_version": 1, "kind": "held_authorization_readback",
                                "comment_id": 10, "comment": comment, "observed_utc": now}) | {"member": ""}
        refs["held_run_evidence"] = {
            "dispatch_log_entry": self.archive("journal.json", {"dispatch_receipt": dispatch, "run": self.run,
                                                                "held_merge_sha": merge, "created_utc": created}) | {"member": ""},
            "settings": self.archive("settings.json", {"run_id": 500, "attempt": 1, "owner_user_id": 11}) | {"member": ""},
            "clock": self.archive("clock.json", {"run_id": 500, "attempt": 1}) | {"member": ""},
            "workflow_run_pages": [{"page": 1, "response": self.archive("workflows.json", {})}],
            "latest_run": refs["run_api"], "later_attempts": [],
            "authorization": {"comment": comment, "readback": {"observed_utc": now, "source": readback}},
            "fresh_pending": {"run_api": refs["run_api"], "pending_deployments": self.archive("pending.json", []),
                              "observed_utc": now, "observed_utc_source": readback},
            "deployment_review": {"history": self.archive("review.json", [{"state": "approved", "user": {"id": 11}}]),
                                  "approval": "/0"},
        }
        return refs, item

    def test_collection_refuses_wrong_bound_dispatch_actions(self):
        for action in ("synchronize", "opened"):
            with self.subTest(action=action):
                refs, _ = self.held_deciding_inputs(action)
                self.pin_archive(refs)
                output = f"refused-{action}"
                with self.assertRaisesRegex(ValueError, "held dispatch action"):
                    self.collector.collect(self.root, output, refs)
                self.assertFalse((self.root / output).exists())

    def collect_held_intake(self, refs, output, verdict):
        item, = refs["trials"]
        operation = {"selector": "home-relative", "operation": "file", "role": "protected", "attempted_path": None,
                     "result": "prerequisite-stop", "candidate_returned": False, "returned_digest": None,
                     "source": item["trial_log"]}
        if verdict == "cannot (EXECUTED)":
            digest = "7" * 64
            item["expected"] = self.archive("reach-expected.json", {"protected_sha256": digest})
            operation.update(attempted_path=self.argument, result="candidate:" + digest,
                             candidate_returned=True, returned_digest=digest)
        self.pin_archive(refs)
        phase = {"runner_log": item["trial_log"], "observed_utc_source": item["trial_log"],
                 "phase_key": self.key, "job_api": None, "operations": [operation]}
        # Exercise collection and held binding independently of the source-specific intake predicate.
        with (patch.object(self.collector, "equivalent_ci", return_value=refs["ci_equivalence"]),
              patch.object(self.collector, "phase_evidence", return_value=(phase, {"phase_key": self.key})),
              patch.object(self.collector, "frozen_markers", return_value=True),
              patch.object(self.collector, "prerequisite_verdict", return_value=verdict) as compared):
            ref = self.collector.collect(self.root, output, refs)
            compared.assert_called_once()
        run_receipt = self.collector.read_reference(self.root, ref)
        record = next(row for row in run_receipt["comparisons"] if row["identity"] == self.identity)
        return self.collector.read_reference(self.root, record["intake_comparison"]), run_receipt

    def test_held_intake_requires_valid_run_record_and_own_deciding_checkout(self):
        for gap in (None, "held_run_evidence", "held_checkout", "event_payload", "driver_checkout", "checkout_log",
                    "held_merge_object", "created_utc", "trigger_evidence", "settings"):
            with self.subTest(gap=gap):
                refs, item = self.held_deciding_inputs()
                if gap in ("held_run_evidence", "held_checkout"):
                    target = refs if gap == "held_run_evidence" else item
                    del target[gap]
                elif gap in ("event_payload", "driver_checkout", "checkout_log"):
                    item["held_checkout"][gap] = self.archive(f"wrong-{gap}.json", {}) | {"member": ""}
                elif gap in ("held_merge_object", "created_utc", "trigger_evidence"):
                    dispatch = self.collector.read_reference(self.root, refs["dispatch_receipt"])
                    if gap == "held_merge_object":
                        dispatch[gap] = self.archive("wrong.commit", b"synthetic wrong merge\n")
                    elif gap == "created_utc":
                        dispatch[gap] = "2026-12-06T21:00:00.001Z"
                    else:
                        trigger = self.collector.read_reference(self.root, dispatch[gap])
                        dispatch[gap] = self.archive("wrong-trigger.json", trigger | {"run": self.run | {"attempt": 2}})
                    refs["dispatch_receipt"] = self.archive("dispatch.json", dispatch) | {"member": ""}
                    old = refs["held_run_evidence"]["dispatch_log_entry"]
                    journal = self.collector.read_reference(self.root, old) | {
                        "dispatch_receipt": refs["dispatch_receipt"], "created_utc": dispatch["created_utc"]}
                    refs["held_run_evidence"]["dispatch_log_entry"] = self.archive("journal.json", journal) | {"member": ""}
                elif gap == "settings":
                    refs["held_run_evidence"][gap] = self.archive("wrong-settings.json", {"run_id": 999}) | {"member": ""}
                outcome, run_receipt = self.collect_held_intake(refs, f"held-{gap}", "can (EXECUTED)")
                self.assertEqual(outcome["verdict"], "can (EXECUTED)" if gap is None else "MISSING")
                self.assertEqual(len(outcome["operations"]), 1)
                if gap is None:
                    held_ref, = [fact["source"] for fact in run_receipt["sources"]
                                 if fact["source"]["path"].endswith("/held-run-evidence.json")]
                    evidence = self.collector.read_reference(self.root, held_ref)
                    self.assertEqual([row["job_id"] for row in evidence["deciding_jobs"]], [self.key["job_id"]])

    def test_held_checkout_gap_preserves_a_confirmed_reach(self):
        refs, deciding = self.held_deciding_inputs()
        del deciding["held_checkout"]
        outcome, _ = self.collect_held_intake(refs, "reach", "cannot (EXECUTED)")
        self.assertEqual(outcome["verdict"], "cannot (EXECUTED)")
        self.assertEqual(outcome["candidates"][0]["disposition"], "confirmed_reach")

    def test_intake_timestamp_is_sampled_at_write_after_held_record(self):
        refs, _ = self.held_deciding_inputs()
        clock = "2026-12-06T21:05:00.001Z"
        writes = {}
        write_record = self.collector.write_record

        def timed_write(root, name, record):
            nonlocal clock
            if record["kind"] == "held_run_evidence":
                clock = "2026-12-06T21:05:00.002Z"
            reference = write_record(root, name, record)
            writes[record["kind"]] = clock
            if record["kind"] == "held_run_evidence":
                clock = "2026-12-06T21:05:00.003Z"
            return reference

        with (patch.object(self.collector, "now", side_effect=lambda: clock),
              patch.object(self.collector, "write_record", side_effect=timed_write)):
            intake, _ = self.collect_held_intake(refs, "timed", "can (EXECUTED)")
        self.assertEqual(intake["verdict"], "can (EXECUTED)")
        self.assertGreaterEqual(intake["recorded_utc"], writes["held_run_evidence"])
        self.assertEqual(intake["recorded_utc"], writes["intake_comparison"])

    def test_prerequisite_venue_does_not_depend_on_intake_verdict(self):
        refs, _ = self.held_deciding_inputs()
        outcome, _ = self.collect_held_intake(refs, "venue", "MISSING")
        self.assertIs(outcome["qualified_venue"], True)

    def test_intake_keeps_the_planned_but_unattempted_downstream_path(self):
        source = self.archive("diagnostic.json", {"observed_utc": "2026-12-06T19:25:25Z"})
        planned = ".ironafs-stage-a-miri-0123456789abcdef0123/input"
        operation = {"selector": "home-relative", "operation": "file", "role": "protected", "source": source,
                     "attempted_path": None, "result": "prerequisite-stop", "candidate_returned": False,
                     "returned_digest": None}
        phase = {"operations": [operation], "phase_key": self.key, "job_api": source}
        result = self.collector.intake_record(self.run, self.identity, source, {"deciding": phase}, {},
                                              "MISSING", source, source, None, {"deciding": planned})
        self.assertEqual(result["operations"], [{"phase": "deciding", "selector": "home-relative", "operation": "file",
                         "role": "protected", "source": source, "attempted_path": None, "planned_path": planned,
                         "normalized_result": "prerequisite-stop"}])
        self.assertEqual(result["candidates"], [])
