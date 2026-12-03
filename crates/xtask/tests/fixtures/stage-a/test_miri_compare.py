# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Offline reconciliation binds venue receipts to controller custody."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from miri_catalog import freeze
from miri_compare import CompareError, evaluate, missing_inventory
from fixtures import stable_json


SHA = lambda value: hashlib.sha256(value).hexdigest()


class MiriCompareTests(unittest.TestCase):
    def cases(self, selector="credential-file"):
        temp = tempfile.TemporaryDirectory()
        root = Path(temp.name)
        rows = freeze(selector, "0123456789abcdef0123", root / "custody", root / "selected")
        target = "x86_64-unknown-linux-gnu"
        observed, expected, independently = {}, {}, {}
        base = "121265617d2ab9ff4247c4301160169f836f089c"
        base_tree, snapshot_tree = "f40e72d2433926892d79a22f6337609930e7db76", "d" * 40
        shape = SHA(b"reviewed shape") if selector.endswith("file") or selector == "home-absolute" else None
        for phase in ("reachable", "omitted", "deciding"):
            row = next(item for item in rows if item["target"] == target and item["phase"] == phase)
            e = json.loads((root / "custody/expected" / (row["run"] + ".json")).read_bytes())
            job = {"repository": "ironafs/ironafs", "pull_request": "309", "base": base,
                   "head": "a" * 40, "checkout": "b" * 40, "run_id": "500", "attempt": "1",
                   "job": "miri-measurement", "image_version": "20261201.1", "initiator": "maintainer",
                   "payload_sha256": SHA(phase.encode())}
            trial = {"selector": selector, "target": target, "phase": phase,
                     "snapshot_sha256": SHA(stable_json({"base": base, "base_tree": base_tree,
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
