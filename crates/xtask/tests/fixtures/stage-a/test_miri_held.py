# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Closed held-run collector records."""

from hashlib import sha1
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from miri_archive import read_reference, write_record
from miri_artifacts import write_evidence


class HeldRecordTests(unittest.TestCase):
    def test_utc_comparison_preserves_submicrosecond_order(self):
        from miri_custody import utc
        self.assertLess(utc("2026-12-06T18:39:02.123456001Z"), utc("2026-12-06T18:39:02.123456002Z"))
        self.assertEqual(utc("2026-12-06T18:39:02.123456000Z"), utc("2026-12-06T18:39:02.123456Z"))

    def test_authorization_readback_records_the_original_response_and_capture_time(self):
        from miri_held import authorization_readback
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            comment = write_record(root, "comment.json", {"id": 123, "body": "synthetic authorization"})
            with patch("miri_held.now", return_value="2026-12-06T18:39:02.123456Z"):
                ref = authorization_readback(root, comment, "readback.json")
            self.assertEqual(read_reference(root, ref), {
                "schema_version": 1, "kind": "held_authorization_readback", "comment": comment, "comment_id": 123,
                "observed_utc": "2026-12-06T18:39:02.123456Z"})
            with self.assertRaises(ValueError):
                authorization_readback(root, comment | {"locator": "/body"}, "bad.json")

    def test_paginated_responses_require_a_complete_distinct_page_sequence(self):
        from miri_held import read_pages
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ref = write_record(root, "page.json", {"runs": []})
            self.assertEqual(read_pages(root, [{"page": 1, "response": ref}]), [{"runs": []}])
            for bad in ([], [{"page": 2, "response": ref}],
                        [{"page": 1, "response": ref}, {"page": 1, "response": ref}]):
                with self.assertRaises(ValueError):
                    read_pages(root, bad)

    def test_deciding_job_binds_the_original_event_and_primary_checkout(self):
        from miri_held import PRIMARY_CHECKOUT, deciding_job
        from miri_records import EVENT_BASE
        repository, reviewed_head, tree = "ironafs/ironafs", "a" * 40, "b" * 40
        key = {"run_id": 99, "attempt": 1, "job_id": 102, "phase": "deciding", "repository": repository}
        event = {"number": 311, "action": "reopened", "repository": {"full_name": repository},
                 "pull_request": {"number": 311, "head": {"sha": reviewed_head, "repo": {"full_name": repository}},
                                  "base": {"sha": EVENT_BASE, "repo": {"full_name": repository}}}}
        raw = f"tree {tree}\nparent {EVENT_BASE}\nparent {reviewed_head}\n\nreviewed synthetic merge\n".encode()
        commit = sha1(f"commit {len(raw)}\0".encode() + raw).hexdigest()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            event_ref = write_record(root, "event.json", event)
            runner = {"hosted": {"event_payload": event_ref, "event_action": "reopened", "head": reviewed_head,
                                 "base": EVENT_BASE, "checkout_evidence": {"checkout_sha": commit,
                                     "event_checkout_sha": commit, "checkout_tree": tree,
                                     "checkout_parents": [EVENT_BASE, reviewed_head]}}}
            files = {"event_payload": event_ref, "driver_checkout": write_record(root, "driver.json", runner),
                     "checkout_log": write_evidence(root, "checkout.log", (
                         f"[command]/usr/bin/git fetch origin +{commit}:refs/remotes/pull/311/merge\n").encode()) | {"locator": "L1-L1"}}
            job = {"id": 102, "run_id": 99, "run_attempt": 1,
                   "steps": [{"number": 2, "name": PRIMARY_CHECKOUT, "conclusion": "success"}]}
            dispatch = {"held_merge_sha": commit, "held_merge_object": write_evidence(root, "merge.commit", raw)}
            self.assertEqual(deciding_job(root, key, job, files, runner, dispatch, event),
                             {"job_id": 102, "checkout_step_number": 2} | files)
            with self.assertRaises(ValueError):
                deciding_job(root, key, job, files, runner, dispatch | {"held_merge_sha": reviewed_head}, event)
            for action in ("synchronize", "opened"):
                with self.subTest(action=action):
                    wrong_event = event | {"action": action}
                    with self.assertRaises(ValueError):
                        deciding_job(root, key, job, files, runner, dispatch, wrong_event)
                    wrong_ref = write_record(root, f"{action}-event.json", wrong_event)
                    wrong_runner = {"hosted": runner["hosted"] | {"event_action": action, "event_payload": wrong_ref}}
                    wrong_files = files | {"event_payload": wrong_ref,
                                           "driver_checkout": write_record(root, f"{action}-driver.json", wrong_runner)}
                    with self.assertRaises(ValueError):
                        deciding_job(root, key, job, wrong_files, wrong_runner, dispatch, wrong_event)

    def test_held_record_cites_the_bound_journal_original_review_and_later_attempts(self):
        from miri_held import authorization_readback, held_run_record
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            run = {"repository": "ironafs/ironafs", "workflow": "miri", "run_id": 500, "attempt": 1}
            run_api = write_record(root, "run.json", {"id": 500, "run_attempt": 1})
            created = "2026-12-06T18:41:01Z"
            receipt = write_record(root, "dispatch.json", {"run": run, "held_merge_sha": "a" * 40, "created_utc": created})
            comment = write_record(root, "comment.json", {"id": 10})
            at = "2026-12-06T18:41:05.123456777Z"
            with patch("miri_held.now", return_value=at):
                readback = authorization_readback(root, comment, "readback.json")
            descriptor = {
                "dispatch_log_entry": write_record(root, "journal.json", {"dispatch_receipt": receipt, "run": run,
                                                                        "held_merge_sha": "a" * 40, "created_utc": created}),
                "settings": write_record(root, "settings.json", {"run_id": 500, "attempt": 1, "owner_user_id": 11}),
                "clock": write_record(root, "clock.json", {"run_id": 500, "attempt": 1}),
                "workflow_run_pages": [{"page": 1, "response": write_record(root, "runs.json", {"workflow_runs": []})}],
                "latest_run": run_api, "later_attempts": [],
                "authorization": {"comment": comment, "readback": {"observed_utc": at, "source": readback}},
                "fresh_pending": {"run_api": run_api, "observed_utc": at, "observed_utc_source": readback,
                                  "pending_deployments": write_record(root, "pending.json", [])},
                "deployment_review": {"history": write_record(root, "review.json", [{"state": "approved", "user": {"id": 11}}]),
                                      "approval": "/0"},
            }
            result = held_run_record(root, run, receipt, descriptor, [])
            self.assertEqual(result, {"schema_version": 1, "kind": "held_run_evidence", "run": run,
                                      "dispatch_receipt": receipt, "deciding_jobs": []} | descriptor)
            latest = write_record(root, "latest.json", {"id": 500, "run_attempt": 2})
            with self.assertRaises(ValueError):
                held_run_record(root, run, receipt, descriptor | {"latest_run": latest}, [])
