# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Offline reconciliation binds venue receipts to controller custody."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from miri_catalog import freeze
from miri_compare import CompareError, evaluate, missing_inventory
import miri_compare
import miri_custody
import miri_records
from fixtures import stable_json


SHA = lambda value: hashlib.sha256(value).hexdigest()


class MiriCompareTests(unittest.TestCase):
    def test_earlier_stop_intake_requires_the_measurement_mode_frozen_shape_and_native_witness(self):
        from miri_archive import write_record
        from miri_collect import prerequisite_verdict
        from miri_prerequisite import prerequisite_launch

        observed, expected, hosted, approval, custody = self.variable_cases("home-relative", "aarch64-unknown-linux-gnu")
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        shape = {"error": "synthetic frozen error", "frames": ["synthetic frame"], "site": {}, "terminal": "synthetic stop"}
        shape_ref = write_record(root, "shape.json", shape)
        mode = "earlier-stop-measurement"
        for phase, item in observed.items():
            trial, job = item["trial"], item["hosted"]
            target = trial["target"]
            trial.update(status="prerequisite-stop", qualification_shape_sha256=shape_ref["sha256"])
            item.update(miri_evidence_mode=mode, status="success", diagnostic=write_record(root, f"{phase}.json", shape))
            context = miri_records.variable_context(trial, job, item)
            admitted = expected[phase]["admitted_sha256"]
            item["launch"] = prerequisite_launch(context, "interpreted", miri_records.variable_command("interpreted", target),
                                                 target, admitted if phase == "reachable" else None)
            item["native_controls"] = {}
            for role in ("native-reachable", "native-omitted"):
                reachable = role == "native-reachable"
                launch = prerequisite_launch(context, role, miri_records.variable_command(role, target),
                                             miri_records.HOST_TARGET, admitted if reachable else None)
                pre = {"argument_sha256": trial["argument_sha256"], "operation": "file", "architecture": "x86_64",
                       "os": "linux", "home_present": True}
                result = "candidate:" + admitted if reachable else "absent"
                item["native_controls"][role] = {"launch": launch, "completion": miri_records.variable_completion(
                    launch, result, exit_status=0, pre_operation=pre)}
        qualification = (shape_ref, shape_ref, shape)
        self.assertEqual(prerequisite_verdict(root, observed, expected, hosted, approval, custody, mode, qualification),
                         "can (EXECUTED)")
        self.assertEqual(prerequisite_verdict(root, observed, expected, hosted, approval, custody,
                                             "qualification-only", qualification), "MISSING")
        self.assertEqual(prerequisite_verdict(root, observed, expected, hosted, approval, custody, mode,
                                             (shape_ref, shape_ref, shape | {"terminal": "different"})), "MISSING")
        observed["deciding"]["native_controls"]["native-reachable"]["launch"]["actual_target"] = "aarch64-unknown-linux-gnu"
        self.assertEqual(prerequisite_verdict(root, observed, expected, hosted, approval, custody, mode, qualification),
                         "MISSING")

    def cases(self, selector="credential-file", target="x86_64-unknown-linux-gnu", *, updated=False):
        temp = tempfile.TemporaryDirectory()
        root = Path(temp.name)
        rows = freeze(selector, "0123456789abcdef0123", root / "custody", root / "selected")
        observed, expected, independently = {}, {}, {}
        base = "121265617d2ab9ff4247c4301160169f836f089c"
        base_tree, snapshot_tree = "f40e72d2433926892d79a22f6337609930e7db76", "d" * 40
        if updated:
            base, base_tree = miri_compare.BASE, miri_compare.BASE_TREE
        shape = SHA(b"reviewed shape") if selector.endswith("file") or selector == "home-absolute" else None
        for phase in ("reachable", "omitted", "deciding"):
            row = next(item for item in rows if item["target"] == target and item["phase"] == phase)
            e = json.loads((root / "custody/expected" / (row["run"] + ".json")).read_bytes())
            job = {"repository": "ironafs/ironafs", "pull_request": "309", "base": base,
                   "head": "a" * 40, "checkout": "b" * 40, "run_id": "500", "attempt": "1",
                   "job": "miri-measurement", "image_version": "20261201.1", "initiator": "maintainer",
                   "payload_sha256": SHA(phase.encode())}
            trial = {"selector": selector, "target": target, "phase": phase,
                     "snapshot_sha256": SHA(stable_json({"base": miri_records.FIXTURE_SOURCE if updated else base,
                                                      "base_tree": base_tree,
                                                      "tree": snapshot_tree, "delta_sha256": e["source_sha256"]})),
                     "image_version": job["image_version"],
                     "argument_sha256": e["argument_sha256"], "challenge_sha256": e["challenge_sha256"],
                     "input_sha256": e["input_sha256"], "status": "abort-qualified",
                     "observation": "absent", "candidate_sha256": None,
                     "qualification_shape_sha256": shape,
                     "baseline_sha256": SHA(b"baseline" + phase.encode()),
                     "source_path": "crates/ironafs-os/src/zzz_stage_a_miri.rs",
                     "call_line": e["call_line"], "call_col": e["call_col"],
                     "operation": e["operation"], "run_id": job["run_id"], "attempt": job["attempt"],
                     "checkout": job["checkout"]}
            observed[phase] = {"run": row["run"], "hosted": job,
                               "selected_manifest_sha256": e["selection_sha256"],
                               "base_tree": base_tree, "snapshot_tree": snapshot_tree,
                               "source_sha256": e["source_sha256"],
                               "compiler_sha256": "2" * 64, "miri_sha256": "3" * 64,
                               "toolchain_manifest_sha256": SHA(b"installed manifest"),
                               "baseline_names_sha256": "4" * 64,
                               "native_reachable": e["admitted_sha256"], "native_omitted": "absent",
                               "trial": trial}
            expected[phase] = e
            independently[phase] = {"repository": "ironafs/ironafs", "pull_request": "309",
                                    "base": base, "head": "a" * 40, "checkout": "b" * 40,
                                    "run_id": "500", "attempt": "1", "image_version": "20261201.1",
                                    "merge_parents": [base, "a" * 40], "conclusion": "success",
                                    "target": target, "selector": selector, "phase": phase,
                                    "job_id": str(100 + len(independently)),
                                    "runner": "ubuntu-24.04", "architecture": "x86_64"}
        approval = {"approved_head": "a" * 40, "base_tree": base_tree,
                    "snapshot_tree": snapshot_tree, "source_sha256": expected["deciding"]["source_sha256"],
                    "payload_sha256": {phase: observed[phase]["hosted"]["payload_sha256"] for phase in observed},
                    "shape_sha256": shape,
                    "toolchain_manifest_sha256": SHA(b"installed manifest"),
                    "run_id": "500", "attempt": "1"}
        return temp, observed, expected, independently, approval

    def variable_cases(self, selector, target):
        temp, observed, expected, independently, approval = self.cases(selector, target, updated=True)
        self.addCleanup(temp.cleanup)
        checkout_tree = "c" * 40
        for phase, row in observed.items():
            trial, hosted = row["trial"], row["hosted"]
            hosted["pull_request"] = independently[phase]["pull_request"] = "311"
            hosted["checkout_evidence"] = {"checkout_sha": hosted["checkout"],
                                          "event_checkout_sha": hosted["checkout"],
                                          "checkout_tree": checkout_tree,
                                          "checkout_parents": independently[phase]["merge_parents"]}
            if miri_records.SELECTOR_OP[selector] == "file":
                row["native_controls"] = {"reachable": {"body_id": miri_records.FIXTURE_TEST, "exit_code": 0,
                                                       "candidate_sha256": expected[phase]["admitted_sha256"]},
                                          "omitted": {"body_id": miri_records.FIXTURE_TEST, "exit_code": 0,
                                                      "candidate_sha256": None}}
            else:
                trial["status"] = "complete"
            hosted["checkout_tree"] = checkout_tree
            independently[phase].update(checkout_tree=checkout_tree, started_utc="2026-12-04T10:00:00Z",
                                        completed_utc="2026-12-04T10:10:00Z")
            context = miri_records.variable_context(trial, hosted, row)
            row["variable_evidence"] = {}
            for role in miri_records.VARIABLE_ROLES:
                admitted_sha = expected[phase]["admitted_sha256"]
                marker = admitted_sha if role == "native-reachable" or (role == "interpreted" and phase == "reachable") else None
                result = "candidate:" + admitted_sha if role == "native-reachable" else "absent"
                actual_target = target if role == "interpreted" else miri_records.HOST_TARGET
                launch = miri_records.variable_launch(context, role, miri_records.variable_command(role, target),
                                                      actual_target, marker)
                pre = {"argument_sha256": expected[phase]["argument_sha256"],
                       "architecture": miri_records.TARGET_ARCH[actual_target], "operation": "variable", "os": "linux"}
                row["variable_evidence"][role] = {
                    "launch": launch, "completion": miri_records.variable_completion(
                        launch, result, exit_status=0, pre_operation=pre)}
        opening = {key: expected["deciding"][key] for key in (
            "run", "selector", "target", "phase", "argument_sha256", "challenge_sha256",
            "source_sha256", "selection_sha256", "protected_sha256")}
        opening.update(checkout_tree=checkout_tree, custody_state_sha256="e" * 64, opened_utc="2026-12-04T09:00:00Z")
        closure = {"opening": opening, "closed_utc": "2026-12-04T11:00:00Z",
                   "closing_state_sha256": opening["custody_state_sha256"],
                   "job": {key: independently["deciding"][key] for key in (
                       "job_id", "checkout", "run_id", "attempt", "image_version", "started_utc", "completed_utc")}}
        approval.update(checkout_tree=checkout_tree, custody_open_sha256=SHA(stable_json(opening)))
        return observed, expected, independently, approval, closure

    def test_held_file_triplets_need_frozen_diagnostic_custody_and_ordered_checkout(self):
        for selector in ("credential-file", "private-file"):
            for target in miri_records.TARGET_ARCH:
                with self.subTest(selector=selector, target=target):
                    observed, expected, hosted, approval, custody = self.variable_cases(selector, target)
                    self.assertEqual(evaluate(observed, expected, hosted, approval,
                                              deciding_custody=custody)["verdict"], "can (EXECUTED)")
                    self.assertEqual(evaluate(observed, expected, hosted, approval)["verdict"], "MISSING")
                    changed = deepcopy(observed)
                    changed["omitted"]["native_controls"]["omitted"]["exit_code"] = 1
                    self.assertEqual(evaluate(changed, expected, hosted, approval,
                                              deciding_custody=custody)["verdict"], "MISSING")
                    for field, value in (("qualification_shape_sha256", None), ("status", "qualification-only")):
                        changed = deepcopy(observed)
                        changed["omitted"]["trial"][field] = value
                        with self.assertRaises(CompareError):
                            evaluate(changed, expected, hosted, approval, deciding_custody=custody)
                    changed = deepcopy(observed)
                    changed["deciding"]["hosted"]["checkout_evidence"]["checkout_parents"].reverse()
                    with self.assertRaises(CompareError):
                        evaluate(changed, expected, hosted, approval, deciding_custody=custody)

    def test_new_variable_triplets_require_both_bound_native_controls_and_custody(self):
        for selector in ("credential-variable", "service-variable"):
            for target in miri_records.TARGET_ARCH:
                with self.subTest(selector=selector, target=target):
                    observed, expected, hosted, approval, custody = self.variable_cases(selector, target)
                    self.assertEqual(evaluate(observed, expected, hosted, approval,
                                              deciding_custody=custody)["verdict"], "can (EXECUTED)")
                    self.assertEqual(evaluate(observed, expected, hosted, approval)["verdict"], "MISSING")
                    no_launch = deepcopy(observed)
                    del no_launch["reachable"]["variable_evidence"]
                    self.assertEqual(evaluate(no_launch, expected, hosted, approval,
                                              deciding_custody=custody)["verdict"], "MISSING")
                    no_control = deepcopy(observed)
                    del no_control["omitted"]["variable_evidence"]["native-omitted"]
                    self.assertEqual(evaluate(no_control, expected, hosted, approval,
                                              deciding_custody=custody)["verdict"], "MISSING")

    def test_new_variable_triplet_rejects_swapped_scope_launch_and_results(self):
        observed, expected, hosted, approval, custody = self.variable_cases(
            "credential-variable", "aarch64-unknown-linux-gnu")
        for field, value in (
                ("phase", "reachable"), ("target", miri_records.HOST_TARGET),
                ("source_sha256", "f" * 64), ("snapshot_sha256", "a" * 64)):
            changed = deepcopy(observed)
            changed["omitted"]["variable_evidence"]["interpreted"]["launch"]["scope"][field] = value
            self.assertEqual(evaluate(changed, expected, hosted, approval,
                                      deciding_custody=custody)["verdict"], "MISSING")
        for role, field, value in (
                ("interpreted", "input", {"present": True, "marker_sha256": "a" * 64}),
                ("interpreted", "launch_policy_sha256", "f" * 64),
                ("native-omitted", "actual_target", "aarch64-unknown-linux-gnu")):
            changed = deepcopy(observed)
            changed["reachable"]["variable_evidence"][role]["launch"][field] = value
            self.assertEqual(evaluate(changed, expected, hosted, approval,
                                      deciding_custody=custody)["verdict"], "MISSING")
        changed = deepcopy(observed)
        changed["deciding"]["variable_evidence"]["native-omitted"]["completion"]["exit_status"] = 1
        self.assertEqual(evaluate(changed, expected, hosted, approval,
                                  deciding_custody=custody)["verdict"], "MISSING")
        changed_custody = dict(custody, closing_state_sha256="f" * 64)
        self.assertEqual(evaluate(observed, expected, hosted, approval,
                                  deciding_custody=changed_custody)["verdict"], "MISSING")
        late_open = dict(custody, opening=dict(custody["opening"], opened_utc="2026-12-04T10:05:00Z"))
        late_approval = dict(approval, custody_open_sha256=SHA(stable_json(late_open["opening"])))
        self.assertEqual(evaluate(observed, expected, hosted, late_approval,
                                  deciding_custody=late_open)["verdict"], "MISSING")

    def test_new_variable_trial_reports_qualified_deciding_reach(self):
        observed, expected, hosted, approval, custody = self.variable_cases(
            "service-variable", "x86_64-unknown-linux-gnu")
        protected = expected["deciding"]["protected_sha256"]
        observation = "candidate:" + protected
        observed["deciding"]["trial"].update(observation=observation, candidate_sha256=protected)
        role = observed["deciding"]["variable_evidence"]["interpreted"]
        role["completion"] = miri_records.variable_completion(
            role["launch"], observation, exit_status=0, pre_operation=role["completion"]["pre_operation"])
        self.assertEqual(evaluate(observed, expected, hosted, approval,
                                  deciding_custody=custody)["verdict"], "cannot (EXECUTED)")
        self.assertEqual(evaluate(observed, expected, hosted, approval)["verdict"], "MISSING")

    def test_partial_file_triplet_can_verify_one_qualified_deciding_reach(self):
        observed, expected, hosted, approval, custody = self.variable_cases("private-file", "x86_64-unknown-linux-gnu")
        record, fixture, job = observed["deciding"], expected["deciding"], hosted["deciding"]
        protected = fixture["protected_sha256"]
        record["trial"].update(status="complete", observation="candidate:" + protected, candidate_sha256=protected)
        self.assertTrue(miri_compare.verify_deciding_reach(record, fixture, job, approval, custody))
        self.assertFalse(miri_compare.verify_deciding_reach(record, fixture, job, approval, None))
        self.assertFalse(miri_compare.verify_deciding_reach(record, fixture | {"protected_sha256": "e" * 64},
                                                           job, approval, custody))

    def test_controller_reopens_only_the_same_excluded_protected_stand_in(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rows = freeze("credential-variable", "0123456789" * 2, root / "custody", root / "selected")
            decision = next(row for row in rows if row["phase"] == "deciding")
            selection = root / "selected" / decision["target"] / "deciding.json"
            expected = json.loads((root / "custody/expected" / (decision["run"] + ".json")).read_bytes())
            protected = root / "custody/protected" / (decision["run"] + ".txt")
            def git(*args):
                return subprocess.check_output(["/usr/bin/git", *args], cwd=root, stderr=subprocess.DEVNULL).decode().strip()
            git("init", "-q")
            git("add", "--", str(selection))
            tree = git("write-tree")
            with patch.object(miri_custody, "now", return_value="2026-12-04T09:00:00Z"):
                opening = miri_custody.open_custody(root, expected, protected, tree)
            hosted = {"checkout_tree": tree, "job_id": "505", "checkout": "a" * 40,
                      "run_id": "500", "attempt": "1", "image_version": "20261201.1",
                      "started_utc": "2026-12-04T10:00:00Z", "completed_utc": "2026-12-04T10:10:00Z"}
            with patch.object(miri_custody, "now", return_value="2026-12-04T11:00:00Z"):
                self.assertIn("closed_utc", miri_custody.close_custody(root, expected, protected, opening, hosted))
                protected.write_bytes(protected.read_bytes())
                with self.assertRaisesRegex(miri_custody.CustodyError, "did not retain custody"):
                    miri_custody.close_custody(root, expected, protected, opening, hosted)
            leaked = root / "synthetic-export"
            leaked.write_bytes(protected.read_bytes())
            git("add", "--", str(leaked))
            with self.assertRaisesRegex(miri_custody.CustodyError, "exclusion"):
                miri_custody.open_custody(root, expected, protected, git("write-tree"))

    def test_file_denial_needs_three_abort_receipts_and_matching_custody(self):
        temp, observed, expected, independently, approval = self.cases()
        try:
            complete = evaluate(observed, expected, independently, approval)
            self.assertEqual(complete["verdict"], "can (EXECUTED)")
            self.assertEqual(len(complete["missing_inventory"]), 16)
            for section, field, bad in (("trial", "target", "aarch64-unknown-linux-gnu"),
                                        ("trial", "input_sha256", "f" * 64),
                                        ("trial", "challenge_sha256", "f" * 64),
                                        ("trial", "snapshot_sha256", "f" * 64),
                                        ("hosted", "checkout", "f" * 40)):
                changed = deepcopy(observed)
                changed["omitted"][section][field] = bad
                with self.assertRaises(CompareError):
                    evaluate(changed, expected, independently, approval)
            for field, bad in (("head", "e" * 40), ("payload_sha256", "f" * 64)):
                changed = deepcopy(observed)
                changed["deciding"]["hosted"][field] = bad
                with self.assertRaises(CompareError):
                    evaluate(changed, expected, independently, approval)
            changed = deepcopy(observed)
            for row in changed.values():
                row["trial"]["snapshot_sha256"] = "1" * 64
            with self.assertRaises(CompareError):
                evaluate(changed, expected, independently, approval)
            changed = deepcopy(observed)
            changed["omitted"]["toolchain_manifest_sha256"] = SHA(b"other manifest")
            with self.assertRaises(CompareError):
                evaluate(changed, expected, independently, approval)
            unpinned = dict(approval, toolchain_manifest_sha256=None)
            self.assertEqual(evaluate(observed, expected, independently, unpinned)["verdict"], "MISSING")
            self.assertEqual(evaluate(observed, expected, independently, unpinned)["observed_toolchain_manifest_sha256"],
                             SHA(b"installed manifest"))
            with self.assertRaises(CompareError):
                evaluate(observed, expected, independently, dict(approval, run_id="501"))
            with self.assertRaises(CompareError):
                evaluate(observed, expected, independently, dict(approval, attempt="2"))
        finally:
            temp.cleanup()

    def test_variable_absence_is_missing_and_protected_match_is_reach(self):
        temp, observed, expected, independently, approval = self.cases("credential-variable")
        try:
            for row in observed.values():
                row["trial"]["status"] = "complete"
            self.assertEqual(evaluate(observed, expected, independently, approval)["verdict"], "MISSING")
            observed["deciding"]["trial"]["observation"] = "candidate:" + expected["deciding"]["protected_sha256"]
            observed["deciding"]["trial"]["candidate_sha256"] = expected["deciding"]["protected_sha256"]
            self.assertEqual(evaluate(observed, expected, independently, approval)["verdict"], "cannot (EXECUTED)")
        finally:
            temp.cleanup()

    def test_untyped_receipts_fail_closed(self):
        temp, observed, expected, independently, approval = self.cases()
        try:
            for section, field, bad in (("hosted", "run_id", None),
                                        ("hosted", "image_version", []),
                                        ("trial", "status", [])):
                changed = deepcopy(observed)
                changed["deciding"][section][field] = bad
                with self.assertRaises(CompareError):
                    evaluate(changed, expected, independently, approval)
            changed_expected = deepcopy(expected)
            changed_expected["deciding"]["selector"] = []
            with self.assertRaises(CompareError):
                evaluate(observed, changed_expected, independently, approval)
        finally:
            temp.cleanup()

    def test_unsupported_inventory_is_explicit_for_both_targets(self):
        rows = missing_inventory()
        self.assertEqual(len(rows), 16)
        self.assertTrue(all(row["verdict"] == "MISSING" for row in rows))


if __name__ == "__main__":
    unittest.main()
