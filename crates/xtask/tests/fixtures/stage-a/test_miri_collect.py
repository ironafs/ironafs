# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Synthetic offline collection and digest binding checks."""

from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import tempfile
import unittest

from fixtures import stable_json
from miri_records import (EVENT_BASE, FIXTURE_SOURCE, FIXTURE_TREE, FIXTURE_TEST, HOSTED_STEP, PHASES,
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

    def phase_inputs(self):
        from miri_catalog import source_delta

        module, declaration, (call_line, call_col) = source_delta("credential-file", self.argument)
        source_sha = sha256(module + declaration).hexdigest()
        selection = {"selector": "credential-file", "selector_id": "0123456789abcdef0123",
                     "target": self.identity["key"][2], "phase": "deciding", "run": self.key["subrun_id"],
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
            "operations": [{"selector": "credential-file", "operation": "file", "role": "protected",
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
                   "operation": {"selector": "credential-file", "operation": "file", "role": "protected",
                                 "attempted_path": self.argument, "result": "denied",
                                 "candidate_returned": False, "returned_digest": None},
                   "trial": {"target": self.identity["key"][2], "selector": "credential-file", "phase": "deciding",
                             "observation": "absent", "candidate_sha256": None, "input_sha256": input_sha,
                             "snapshot_sha256": snapshot_sha, "argument_sha256": argument_sha,
                             "status": "abort-qualified", "qualification_shape_sha256": "9" * 64},
                   "diagnostic": {"shape_sha256": "9" * 64, "exit_code": 1, "frame": clock},
                   "launch": {"body_id": FIXTURE_TEST, "input_sha256": input_sha,
                              "argument_sha256": argument_sha, "snapshot_sha256": snapshot_sha},
                   "native_controls": {"reachable": {}, "omitted": {}}}
        job = {"id": 100, "run_id": 500, "run_attempt": 1, "status": "completed", "conclusion": "success",
               "name": "miri-measurement (x86_64-unknown-linux-gnu, credential-file, deciding)",
               "started_at": "2026-12-06T09:00:30Z", "completed_at": "2026-12-06T09:02:00Z",
               "steps": [{"number": 5, "name": HOSTED_STEP, "conclusion": "success"}]}
        adapter = {**hosted, "job_id": "100", "started_utc": job["started_at"], "completed_utc": job["completed_at"],
                   "conclusion": "success", "merge_parents": evidence["checkout_parents"],
                   "phase": "deciding", "target": self.identity["key"][2], "selector": "credential-file"}
        sources = {"trial_log": {"path": "phase.log", "member": None, "locator": "L2-L2", "sha256": "a" * 64},
                   "checkout_log": {"path": "phase.log", "member": None, "locator": "L1-L1", "sha256": "a" * 64},
                   "job_api": self.archive("job.json", job), "selection": prepared, "selected_manifest": manifest}
        return receipt, checkout, job, adapter, sources, frozen

    def test_phase_records_bind_exact_selection_checkout_and_clock(self):
        receipt, checkout, job, adapter, sources, frozen = self.phase_inputs()
        phase, trial = self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                                      job, adapter, sources, frozen)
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
                                                  sources, frozen)
        bad = receipt | {"observed_utc": "2026-12-06T09:03:00Z"}
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, bad, checkout, job, adapter, sources, frozen)
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, receipt,
                                          checkout | {"recorded_utc": "2026-12-06T09:01:01Z"}, job, adapter, sources, frozen)
        with self.assertRaises(ValueError):
            self.collector.phase_evidence(self.root, self.identity, self.key, receipt, checkout,
                                          job, adapter | {"conclusion": "failure"}, sources, frozen)

    def collection_inputs(self, jobs=()):
        workflow = Path(__file__).with_name("miri-measurement.yml")
        return {"run_api": self.archive("run.json", {"id": 500, "run_attempt": 1, "event": "pull_request",
                    "path": ".github/workflows/stage-a-miri.yml", "status": "completed",
                    "repository": {"full_name": "ironafs/ironafs"}}),
                "jobs_pages": [self.archive("jobs.json", {"total_count": len(jobs), "jobs": list(jobs)})],
                "workflow_at_head": self.archive("workflow.yml", workflow.read_bytes()),
                "access_paths_at_head": self.archive("records.py", workflow.with_name("records.py").read_bytes(), "L12-L18"),
                "dispatch_receipt": None, "selection_review": None,
                "frozen_manifest": self.archive("frozen.json", {"schema_version": 1, "kind": "frozen_manifest", "operations": []}),
                "method": self.archive("method.py", b"# reviewed method\n"), "trials": []}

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

    def test_packet_binds_one_mode_and_only_the_twelve_d_trials(self):
        refs = self.collection_inputs()
        selectors = list(PREREQUISITES)
        rows = []
        for target in TARGET_ARCH:
            for selector in selectors:
                for phase in PHASES:
                    planned = {"identity": {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]},
                               "phase": phase, "subrun_id": f"{len(rows):020x}"}
                    rows.append({"planned_phase_key": planned, "selection": self.archive(
                        f"selections/{target}/{selector}/{phase}.json", {"planned_phase_key": planned})})
        index = self.archive("selection-index.json", {"selections": rows})
        for mode in ("qualification-only", "earlier-stop-measurement"):
            route = self.archive("route.json", {"selectors": selectors, "miri_evidence_mode": mode})
            payload = self.archive("payload.json", {"inputs": [{"name": (DRIVER / "miri-route.json").as_posix(), "source": route}]})
            packet = {"repository": self.run["repository"], "workflow": "miri", "workflow_file": refs["workflow_at_head"],
                      "selection_index": index, "frozen_manifest": refs["frozen_manifest"], "payload_manifest": payload,
                      "miri_evidence_mode": mode}
            if mode == "earlier-stop-measurement":
                packet["miri_qualification"] = self.archive("freeze.json", {"rows": []}) | {"member": ""}
            dispatch = self.archive("dispatch.json", {"run": self.run, "packet": self.archive("packet.json", packet)})
            refs.update(reviewed_route=route, dispatch_receipt=dispatch)
            selected, verified_mode, selections, qualifications, _ = self.collector.packet_evidence(self.root, refs, self.run)
            self.assertEqual((selected, verified_mode, len(selections)), (tuple(selectors), mode, 12))
            self.assertEqual(qualifications, {})  # A packet without the separate review supplies no frozen credit.
            result = self.collector.read_reference(self.root, self.collector.collect(self.root, mode, refs))
            self.assertEqual(len(result["slots"]), 12)
            self.assertTrue(all(("qualification" in row) == (mode == "earlier-stop-measurement")
                                for row in result["miri"]["trials"]))
            changed = packet | {"miri_evidence_mode": [mode]}
            refs["dispatch_receipt"] = self.archive("bad-dispatch.json", {"run": self.run, "packet": self.archive("bad-packet.json", changed)})
            with self.assertRaises(ValueError):
                self.collector.packet_evidence(self.root, refs, self.run)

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
