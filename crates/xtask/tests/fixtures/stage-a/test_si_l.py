# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check the held-run evidence at its runner and intake boundaries."""

from copy import deepcopy
from hashlib import sha1
from pathlib import Path
from types import SimpleNamespace
from tempfile import TemporaryDirectory
import json
import subprocess
import sys
import unittest
from unittest.mock import patch

import a1_timeout
import compare
import probe
import run
from fixtures import EVIDENCE_PREFIX, FixtureError, Layout, Manifest, ProbeInput, evidence_json, stable_json
from records import A1_PR_BASE, ASSET_FIELDS, PHASES, digest, evidence


HERE = Path(__file__).resolve().parent
BASE = A1_PR_BASE
HEAD = "1" * 40
TREE = "2" * 40
MERGE = "3" * 40
STAMP = "2026-12-06T19:34:56.123456Z"


class RunnerEvidenceTests(unittest.TestCase):
    def manifest(self):
        return Manifest.read(HERE / "selected/ubuntu-24.04/fuse-unprivileged-gnu.global/omitted.json")

    def test_workflow_pins_attempt_and_environment(self):
        active = (HERE.parents[4] / ".github/workflows/stage-a.yml").read_bytes()
        self.assertEqual(active, (HERE / "a1-measurement.yml").read_bytes())
        self.assertEqual(active.count(BASE.encode()), 1)
        self.assertEqual(active.count(b"github.run_attempt == '1'"), 1)
        self.assertEqual(active.count(b"environment: stage-a-282"), 5)
        self.assertNotIn(b"needs:", active)

    def test_checkout_uses_raw_ordered_parents_and_exact_event_sha(self):
        for parents, event_sha, valid in (
            ([BASE, HEAD], MERGE, True), ([HEAD, BASE], MERGE, False),
            ([BASE, HEAD, "4" * 40], MERGE, False), ([BASE, HEAD], "4" * 40, False),
            ([BASE, HEAD], "bad", False),
        ):
            with self.subTest(parents=parents, github_sha=event_sha):
                raw = f"tree {TREE}\n" + "".join(f"parent {parent}\n" for parent in parents) + "\nmessage\n"
                with (
                    patch("run.head", return_value=MERGE),
                    patch("run.command", return_value=SimpleNamespace(stdout=raw.encode())),
                ):
                    if valid:
                        self.assertEqual(run.checkout_identity(HERE, event_sha, BASE, HEAD), {
                            "github_sha": MERGE, "checkout_sha": MERGE,
                            "checkout_tree": TREE, "checkout_parents": [BASE, HEAD],
                        })
                    else:
                        with self.assertRaises(FixtureError):
                            run.checkout_identity(HERE, event_sha, BASE, HEAD)

    def test_hosted_checkout_requires_reopened(self):
        repo, ref = "example/ironafs", "refs/pull/308/merge"
        event = {"number": 308, "repository": {"full_name": repo}, "pull_request": {
            "number": 308,
            "base": {"sha": BASE, "ref": "main", "repo": {"full_name": repo}},
            "head": {"sha": HEAD, "ref": "measure/282-stage-a", "repo": {"full_name": repo}},
        }}
        checkout = {"github_sha": MERGE, "checkout_sha": MERGE, "checkout_tree": TREE,
                    "checkout_parents": [BASE, HEAD]}
        with TemporaryDirectory() as scratch:
            path = Path(scratch) / "event.json"
            variables = {
                "GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "pull_request", "GITHUB_RUN_ATTEMPT": "1",
                "RUNNER_ENVIRONMENT": "github-hosted", "IRONAFS_STAGE_A_CONTEXT": "workspace",
                "GITHUB_EVENT_PATH": str(path), "GITHUB_REPOSITORY": repo, "GITHUB_REF": ref,
                "GITHUB_WORKFLOW_REF": f"{repo}/{run.A1_WORKFLOW_PATH}@{ref}", "IRONAFS_STAGE_A_HEAD": HEAD,
                "GITHUB_SHA": MERGE, "RUNNER_ARCH": "X64", "IRONAFS_STAGE_A_RUNNER": "ubuntu-24.04",
                "GITHUB_JOB": "native-workspace", "GITHUB_RUN_ID": "15", "GITHUB_TRIGGERING_ACTOR": "owner",
            }
            with (
                patch.dict("run.os.environ", variables, clear=True),
                patch("run.checkout_identity", return_value=checkout),
                patch("run.os.uname", return_value=SimpleNamespace(machine="x86_64")),
            ):
                path.write_bytes(evidence_json({**event, "action": "reopened"}))
                identity, _ = run.hosted_checkout(HERE.parents[4], "workspace")
                self.assertEqual(identity["event"]["action"], "reopened")
                for action in ("synchronize", "opened"):
                    path.write_bytes(evidence_json({**event, "action": action}))
                    with self.subTest(action=action), self.assertRaisesRegex(FixtureError, "hosted pull_request event"):
                        run.hosted_checkout(HERE.parents[4], "workspace")

    def test_hosted_payload_refuses_matching_earlier_workflow_and_template(self):
        old = (HERE / "a1-measurement-earlier.yml").read_bytes()
        read = run.small_regular_file

        def earlier_workflows(path, cap):
            if path.name in ("stage-a.yml", "a1-measurement.yml"):
                return old
            return read(path, cap)

        with patch("run.small_regular_file", side_effect=earlier_workflows):
            with self.assertRaisesRegex(FixtureError, "reopened.*trigger"):
                run.payload_digest(HERE.parents[4])

    def test_probe_records_utc_at_the_end_of_the_observation(self):
        handoff = ProbeInput.from_manifest(self.manifest())
        assets = {asset: dict.fromkeys(fields, "absent") for asset, fields in ASSET_FIELDS.items()}
        with (
            patch("probe.observe_assets", return_value=assets),
            patch("probe.network.hosted_context", return_value={
                "effective_uid": "1001", "network_namespace": "42", "mount_namespace": "mnt:[43]",
                "pid_namespace": "pid:[44]", "sys_admin": "absent",
            }),
            patch("probe.utc_now", return_value=STAMP) as clock,
        ):
            result = probe.observe(handoff, Layout(handoff), "nextest")
            clock.assert_called_once_with()
        self.assertEqual(result["observed_utc"], STAMP)
        with patch("run.read_json", return_value=result):
            self.assertEqual(run.observation(Layout(self.manifest()), "nextest")["observed_utc"], STAMP)
            for invalid in ("2026-12-06", "2026-12-06T19:34:56+01:00", "2026-02-30T19:34:56Z", None):
                result["observed_utc"] = invalid
                with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                    run.observation(Layout(self.manifest()), "nextest")

    def test_selection_binds_exact_manifest_body_and_operations_for_each_asset(self):
        manifest = self.manifest()
        previous = HERE / "selected/ubuntu-24.04/fuse-unprivileged-gnu.global/omitted.json"
        path = previous.parent / "nextest" / previous.name
        with patch("run.small_regular_file", return_value=previous.read_bytes()):
            records = run.selection_used(Layout(manifest), path, "ubuntu-24.04")
        self.assertEqual(len(records), len(ASSET_FIELDS))
        self.assertTrue(all(row["schema_version"] == 1 and row["kind"] == "selection_used" for row in records))
        home = next(row for row in records if row["planned_phase_key"]["identity"]["key"][-1] == "home")
        self.assertEqual(home["planned_phase_key"], {
            "identity": {"kind": "isolated", "key": ["ubuntu-24.04", manifest.context, "nextest", "global", "home"]},
            "phase": "omitted", "subrun_id": manifest.run,
        })
        self.assertTrue(home["body_id"].endswith("the_mount_without_cap_sys_admin_returns_eperm"))
        self.assertEqual(home["selected_inputs"][0]["source"]["sha256"], manifest.sha256)
        relative = next(row for row in home["operations"] if row["selector"] == "home-relative" and row["role"] == "protected")
        self.assertEqual(relative["planned_path"], f"$HOME/{Layout(manifest).home_dirname}/nested/witness")
        for wrong in (HERE / "README.md", path.with_name("reachable.json")):
            with self.subTest(wrong=wrong.name), self.assertRaises(FixtureError):
                run.selection_used(Layout(manifest), wrong, "ubuntu-24.04")

    def test_timeout_wrapper_reports_applied_expired_and_failed_launch(self):
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            manifest = SimpleNamespace(run="a" * 20, phase="deciding", entry="rustdoc")
            layout = SimpleNamespace(root=root, work=root, manifest=manifest)
            for failure, expected in ((None, (True, False)), ("expiry", (True, True)), ("launch", (False, False))):
                with (
                    self.subTest(failure=failure),
                    patch("a1_timeout.emit_evidence") as emit,
                    patch("a1_timeout.subprocess.Popen") as launch,
                    patch("a1_timeout.reap_group"),
                    patch("a1_timeout.os.killpg", side_effect=ProcessLookupError),
                ):
                    (root / "handling.log").unlink(missing_ok=True)
                    launch.return_value.wait.return_value = 0
                    if failure == "expiry":
                        launch.return_value.wait.side_effect = subprocess.TimeoutExpired("rustdoc", 300)
                    if failure == "launch":
                        launch.side_effect = OSError("launch failed")
                    if failure:
                        with self.assertRaises((FixtureError, OSError)):
                            a1_timeout.bounded_hosted(["cargo", "test", "--doc"], layout, None, 300)
                    else:
                        self.assertEqual(a1_timeout.bounded_hosted(["cargo", "test", "--doc"], layout, None, 300), 0)
                    deadline, = [call.args[0] for call in emit.call_args_list if call.args[0]["kind"] == "deadline"]
                    self.assertEqual(deadline["seconds"], 300)
                    self.assertEqual((deadline["applied"], deadline["expired"]), expected)
                    start, = [call.args[0] for call in emit.call_args_list if call.args[0]["kind"] == "phase_start"]
                    completed, = [call.args[0] for call in emit.call_args_list
                                  if call.args[0]["kind"] == "phase_execution"]
                    self.assertEqual(start["started_utc"], completed["started_utc"])
                    self.assertEqual(completed["status"], {None: "success", "expiry": "timeout", "launch": "failure"}[failure])
                    self.assertEqual(completed["exit_code"], 0 if failure is None else None)


class IntakeEvidenceTests(unittest.TestCase):
    def comparison(self, deciding="absent", deciding_digest=None, complete=True, venue=True, clearance=True,
                   observation_pin=None, no_candidates=False):
        run_key = {"repository": "example/ironafs", "workflow": "a1", "run_id": 42, "attempt": 1}
        identity = {"kind": "isolated", "key": ["ubuntu-24.04", "fuse-unprivileged-gnu", "nextest", "global", "git"]}
        source = {"path": "job.log", "member": None, "locator": "L12-L12", "sha256": "2" * 64}
        manifest = {"path": "frozen.json", "member": "", "locator": "", "sha256": "3" * 64}
        phases = {}
        planned_paths = {}
        expected = {}
        for phase in PHASES:
            operations = []
            for operation in ("alias", "attribute"):
                for role in ("protected", "witness"):
                    selector = f"git-{operation}"
                    candidate = "4" * 64
                    result = "candidate" if phase == "reachable" or role == "witness" else "absent"
                    if phase == "deciding" and role == "protected" and operation == "alias":
                        result, candidate = deciding, deciding_digest
                    if no_candidates:
                        result = "absent"
                    path = f"stage-a-{operation}-{role}"
                    key = (phase, selector, operation, role)
                    planned_paths[key] = path
                    expected[key] = ("4" * 64, manifest if clearance else None)
                    operations.append({"selector": selector, "operation": operation, "role": role,
                                       "attempted_path": path, "result": result, "candidate_returned": result == "candidate",
                                       "returned_digest": candidate if result == "candidate" else None, "source": source})
            phases[phase] = {"phase_key": {**run_key, "phase": phase, "job_id": 7, "step_number": 5,
                                           "subrun_id": f"{PHASES.index(phase):020x}"},
                             "job_api": source, "operations": operations}
        observation = {"schema_version": 1, "kind": "observation", "identity": identity, "phases": phases, "sources": []}
        observation_ref = {**manifest, "path": "observation.json", "sha256": observation_pin or digest(evidence_json(observation))}
        return compare.intake_comparison(
            run_key, observation, observation_ref, manifest, manifest, venue, "MISSING" if no_candidates else "can (EXECUTED)",
            expected, planned_paths, complete,
        )

    def test_intake_binds_observation_and_accounts_for_every_candidate(self):
        record = self.comparison()
        self.assertEqual((record["schema_version"], record["kind"], record["verdict"]), (1, "intake_comparison", "can (EXECUTED)"))
        self.assertTrue(record["candidate_inventory_complete"])
        self.assertEqual(len(record["candidates"]), 8)
        self.assertTrue(all(row["disposition"] == "cleared" for row in record["candidates"]))
        changed = self.comparison(deciding="candidate", deciding_digest="4" * 64)
        self.assertNotEqual(changed["observation"]["sha256"], record["observation"]["sha256"])
        self.assertEqual(changed["verdict"], "cannot (EXECUTED)")
        reach, = [row for row in changed["candidates"] if row["disposition"] == "confirmed_reach"]
        self.assertEqual((reach["returned_digest"], reach["expected_digest"]), ("4" * 64, "4" * 64))
        with self.assertRaisesRegex(FixtureError, "exact standalone observation"):
            self.comparison(observation_pin="0" * 64)

    def test_intake_distinguishes_a_verified_empty_candidate_inventory(self):
        record = self.comparison(no_candidates=True)
        self.assertEqual(record["candidates"], [])
        self.assertTrue(record["candidate_inventory_complete"])
        self.assertFalse(self.comparison(no_candidates=True, complete=False)["candidate_inventory_complete"])

    def test_intake_keeps_unverified_candidates_and_refuses_unsourced_clearance(self):
        for changes in ({"deciding": "candidate", "deciding_digest": "5" * 64},
                        {"deciding": "candidate", "deciding_digest": None},
                        {"deciding": "candidate", "deciding_digest": "4" * 64, "venue": False},
                        {"clearance": False}):
            with self.subTest(changes=changes):
                record = self.comparison(**changes)
                self.assertEqual(record["verdict"], "MISSING")
                self.assertIn("unverified", {row["disposition"] for row in record["candidates"]})
        self.assertFalse(self.comparison(complete=False)["candidate_inventory_complete"])

    def test_archive_references_and_phase_time_are_verified(self):
        from collect_a1 import Archive, phase_times

        with TemporaryDirectory() as scratch:
            archive = Path(scratch)
            log = {"schema_version": 1, "kind": "phase_start", "subrun_id": "a" * 20, "phase": "deciding",
                   "started_utc": STAMP}
            raw = b"noise\n2026-12-06T19:35:00Z " + EVIDENCE_PREFIX.encode() + stable_json(log)
            path = archive / "logs/job.log"
            path.parent.mkdir()
            path.write_bytes(raw)
            manifest = stable_json({"files": [{"archive_path": "logs/job.log", "sha256": digest(raw), "size": len(raw)}]})
            (archive / "MANIFEST.json").write_bytes(manifest)
            ref = {"path": "logs/job.log", "member": "", "locator": "", "sha256": digest(raw)}
            reader = Archive(archive, digest(manifest))
            entry, = list(reader.log_records(ref))
            self.assertEqual(entry.value, log)
            self.assertEqual(entry.source["locator"], "L2-L2")
            for altered in ({**ref, "sha256": "0" * 64}, {**ref, "path": "../job.log"}):
                with self.subTest(altered=altered), self.assertRaises(FixtureError):
                    list(reader.log_records(altered))
            path.write_bytes(raw + b"changed\n")
            with self.assertRaises(FixtureError):
                list(reader.log_records(ref))
            finish = "2026-12-06T19:35:00.000000001Z"
            job = {"started_at": "2026-12-06T19:34:00Z", "completed_at": "2026-12-06T19:36:00Z"}
            phase = {"started_utc": STAMP, "completed_utc": finish, "status": "success", "exit_code": 0}
            self.assertEqual(phase_times(phase, job, finish), (True, True))
            self.assertEqual(phase_times(phase, job, "2026-12-06T19:35:00.000000002Z"), (True, False))
            self.assertEqual(phase_times({**phase, "completed_utc": None}, job, STAMP), (False, False))


class CollectionTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.files = []
        self.log = []

    def archive(self, name, value):
        data = value if isinstance(value, bytes) else evidence_json(value)
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        self.files.append({"archive_path": name, "sha256": digest(data), "size": len(data)})
        return {"path": name, "member": "", "locator": "", "sha256": digest(data)}

    def prepare(self, mutate=lambda _log: None, held_run=False, held_mutation=None, pinned=False, *,
                action="reopened", created_at=None, workflow_bytes=None):
        repo = "example/ironafs"
        workflow, run_id, runner = ".github/workflows/stage-a.yml", 15, "ubuntu-24.04"
        context, entry, phase_asset = "workspace", "rustdoc", "private-material"
        identity = {"kind": "baseline", "key": [runner, context, entry, "global", phase_asset]}
        from held_test_fixture import api as held_api, requested, stage_input, workflow as held_workflow

        ancestry = f"tree {TREE}\nparent {BASE}\n\nfixture head\n".encode()
        head = sha1(f"commit {len(ancestry)}\0".encode() + ancestry).hexdigest() if held_run else HEAD
        commit = f"tree {TREE}\nparent {BASE}\nparent {head}\n\nfixture\n".encode()
        merge = sha1(f"commit {len(commit)}\0".encode() + commit).hexdigest() if held_run else MERGE
        endpoint = f"/repos/{repo}/actions/runs/{run_id}/attempts/1"
        run_api = held_api(repo, run_id, head)
        if not held_run:
            run_api["created_at"] = created_at or "2026-12-06T18:38:05Z"
        if held_mutation == "missing_created_at":
            del run_api["created_at"]
        elif held_mutation == "malformed_created_at":
            run_api["created_at"] = "2026-12-06T20:53:59.570"
        api = requested(self, "run.json", run_api, endpoint) if held_run else self.archive("run.json", run_api)
        job_hour = "22" if held_run or created_at else "19"
        job = {"id": 25, "run_id": run_id, "run_attempt": 1, "labels": [runner],
               "name": "native-workspace (ubuntu-24.04, workspace, rustdoc, global)", "started_at": f"2026-12-06T{job_hour}:34:00Z",
               "completed_at": f"2026-12-06T{job_hour}:45:00Z", "steps": [
                   {"number": 2, "conclusion": "success", "started_at": f"2026-12-06T{job_hour}:34:05Z",
                    "completed_at": f"2026-12-06T{job_hour}:34:15Z", "name": "Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"},
                   {"number": 3, "name": "Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"},
                   {"number": 4, "conclusion": "success", "started_at": f"2026-12-06T{job_hour}:34:19Z",
                    "completed_at": f"2026-12-06T{job_hour}:34:24Z", "name": "Capture original event and pre-fixture checkout"},
                   {"number": 5, "started_at": f"2026-12-06T{job_hour}:34:30Z",
                    "completed_at": f"2026-12-06T{job_hour}:36:00Z", "name": "Run reviewed manifests for this runner and context", "conclusion": "success"},
               ]}
        jobs = {"total_count": 1, "jobs": [job]}
        page = requested(self, "jobs.json", jobs, f"{endpoint}/jobs", {"page": 1}) if held_run else self.archive("jobs.json", jobs)
        if workflow_bytes is None:
            workflow_bytes = held_workflow(BASE) if held_run else (HERE / "a1-measurement-earlier.yml").read_bytes()
        payload_sha = digest(stable_json({workflow: digest(workflow_bytes)})) if held_run else "a" * 64
        trusted = {
            "repository": repo, "pull_request": "308", "base": BASE, "head": head, "checkout": merge,
            "runner": runner, "architecture": "x86_64", "job": "native-workspace", "run_id": str(run_id), "attempt": "1",
            "step": "run-reviewed-manifests", "payload_sha256": payload_sha, "initiator": "owner", "operator": "github-actions",
        }
        held = self.archive("hosted.json", {"provenance": trusted, "context": context, "image_version": "20261206.1"})
        plan = self.archive("plan.md", b"synthetic plan fixture\n")
        method = self.archive("compare.py", (HERE / "compare.py").read_bytes())
        workflow_ref = self.archive("stage-a.yml", workflow_bytes)
        selections, markers = [], []
        for index, phase in enumerate(PHASES, start=1):
            subrun = f"{index:020x}"
            key = {"planned_phase_key": {"identity": identity, "phase": phase, "subrun_id": subrun}}
            binding = {"subrun_id": subrun, "phase": phase}
            layout = Layout(ProbeInput(subrun, f"{index:032x}", "a1", context, entry, phase, ""))
            assets = {asset: dict.fromkeys(fields, "absent") for asset, fields in ASSET_FIELDS.items()}
            selection_rows = []
            for role, lookup in (("protected", "protected"), ("witness", "admitted")):
                marker_bytes = f"stage-a-fixture:{index * 2 + (role == 'witness'):064x}".encode()
                source = self.archive(f"{phase}-{role}", marker_bytes)
                outcome = "marker-match" if phase == "reachable" or role == "witness" else "absent"
                selection_rows.append({"selector": "private-file", "operation": "file", "role": role,
                                       "planned_path": layout.selector_path("private-file", lookup)})
                markers.append({**key, "selector": "private-file", "operation": "file", "role": role,
                                "marker_sha256": digest(marker_bytes), "source": source})
                field = "file" if role == "protected" else "admitted_file"
                if outcome == "marker-match":
                    assets[phase_asset][field] = "candidate:" + digest(marker_bytes)
            chosen = self.archive(f"selected-{phase}.json", {"subrun": subrun})
            selected_inputs = [{"role": "manifest", "source": chosen}]
            invocation = {**key, "entry_point": entry, "body_id": "stage_a_observes_rustdoc_context",
                          "selected_inputs": selected_inputs}
            used = evidence("selection_used", **invocation, operations=selection_rows)
            operations = [{**row, "expected_outcomes": ["marker-match"] if phase == "reachable" or row["role"] == "witness"
                           else ["absent", "denied"]} for row in selection_rows]
            selections.append((phase, {**invocation, "plan": plan, "invocation": method, "operations": operations,
                                      "recorded_utc": "2026-12-06T10:00:00Z"}))
            start, stop = f"2026-12-06T{job_hour}:34:56Z", f"2026-12-06T{job_hour}:35:01Z"
            body = {"run": subrun, "challenge": layout.manifest.challenge, "manifest": chosen["sha256"],
                    "venue": "a1", "entry": entry, "context": context, "network": None,
                    "hosted_context": {"effective_uid": "1001", "network_namespace": "42"},
                    "observed_utc": STAMP.replace("T19:", f"T{job_hour}:"), "assets": assets, "attempted_paths": probe.attempted_paths(layout)}
            self.log.extend([
                evidence("checkout", **binding, provenance=trusted, github_sha=merge, checkout_sha=merge,
                         checkout_tree=TREE, checkout_parents=[BASE, head],
                         event={"name": "pull_request", "action": action, "repository": repo, "pull_request": 308,
                                "head_ref": "measure/282-stage-a", "base_ref": "main", "head_repository": repo,
                                "base_repository": repo, "pr_head": head, "event_base": BASE,
                                "workflow_ref": f"{repo}/{workflow}@refs/pull/308/merge"}),
                used,
                evidence("phase_start", **binding, started_utc=start),
                evidence("deadline", **binding, seconds=300, applied=True, expired=False),
                evidence("phase_execution", **binding, started_utc=start, completed_utc=stop, status="success", exit_code=0),
                evidence("probe_emission", **binding, observation=body),
                evidence("runner_result", **binding, result={**deepcopy(body), "status": 0, "provenance": {
                    **trusted, "started_utc": start, "finished_utc": stop,
                }}),
            ])
        frozen = self.archive("frozen.json", evidence("frozen_manifest", operations=markers))
        selected = self.archive("index.json", evidence("selection_index", selections=[{
            "planned_phase_key": record["planned_phase_key"],
            "selection": self.archive(f"selection-{phase}.json", evidence("selection", **record, frozen_manifest=frozen)),
        } for phase, record in selections]))
        mutate(self.log)
        log = self.archive("job.log", b"".join(EVIDENCE_PREFIX.encode() + stable_json(row) for row in self.log))
        inputs = {
            "run_api": api, "jobs_pages": [page], "workflow_at_head": workflow_ref, "dispatch_receipt": None,
            "selection_review": None, "selection_index": selected, "frozen_manifest": frozen, "method": method,
            "jobs": [{"job_api": {**page, "locator": "/jobs/0"}, "runner_log": log, "hosted_job": held, "step_number": 5}],
        }
        if held_run:
            stage_input(self, inputs, repo, run_id, head, BASE, TREE, merge, commit, ancestry, held_mutation, pinned)
        request = self.root / "request.json"
        request.write_bytes(evidence_json(inputs))
        manifest = stable_json({"files": self.files})
        (self.root / "MANIFEST.json").write_bytes(manifest)
        return digest(manifest), request

    def collect(self, prepared, directory="intake"):
        from collect_a1 import collect

        pin, request = prepared
        result = collect(self.root, pin, request, self.root / directory, compare.intake_comparison)
        self.assertEqual(result, json.loads((self.root / directory / "run-receipt.json").read_bytes()))
        return result

    def output(self, reference):
        raw = (self.root / reference["path"]).read_bytes()
        self.assertEqual(digest(raw), reference["sha256"])
        return json.loads(raw)

    def test_collection_writes_digest_bound_attempt_observation_and_intake(self):
        pin, request = self.prepare()
        command = [sys.executable, "-B", str(HERE / "compare.py"), "--si-l", str(self.root), pin,
                   str(request), str(self.root / "intake")]
        invocation = subprocess.run(command, capture_output=True, timeout=10, check=True)
        receipt = json.loads(invocation.stdout)
        self.assertEqual(evidence_json(receipt), (self.root / "intake/run-receipt.json").read_bytes())
        self.assertEqual((receipt["kind"], receipt["schema_version"]), ("run_receipt", 1))
        self.assertEqual([slot["state"] for slot in receipt["slots"]], ["emitted"] * 3)
        item, = receipt["comparisons"]
        observation = self.output(item["observation"])
        deciding = observation["phases"]["deciding"]
        self.assertEqual(deciding["observed_utc"], STAMP)
        self.assertEqual(deciding["observed_utc_source"], deciding["probe_emission"])
        self.assertEqual(deciding["provenance"]["checkout_tree"], TREE)
        self.assertEqual(deciding["status"], "success")
        self.assertTrue(deciding["deadline"]["applied"])
        intake = self.output(item["intake_comparison"])
        self.assertEqual(intake["observation"], item["observation"])
        self.assertEqual(intake["verdict"], "can (EXECUTED)")

    def test_collection_marks_missing_deadline_bad_clock_and_changed_selection(self):
        def corrupt(log):
            for row in log:
                phase = row.get("phase", row.get("planned_phase_key", {}).get("phase"))
                if phase == "reachable" and row["kind"] == "deadline":
                    row["applied"] = False
                if phase == "omitted" and row["kind"] == "selection_used":
                    row["selected_inputs"][0]["source"]["sha256"] = "0" * 64
                if phase == "deciding" and row["kind"] == "probe_emission":
                    row["observation"]["observed_utc"] = "2026-12-06T19:36:00Z"

        item, = self.collect(self.prepare(corrupt))["comparisons"]
        observation = self.output(item["observation"])
        self.assertIsNone(observation["phases"]["deciding"]["observed_utc_source"])
        self.assertFalse(observation["phases"]["reachable"]["deadline"]["applied"])
        self.assertEqual(self.output(item["intake_comparison"])["verdict"], "MISSING")

    def test_collection_preserves_missing_phase_and_rejects_conflicting_bindings(self):
        def omit(log):
            log[:] = [row for row in log if row.get("phase", row.get("planned_phase_key", {}).get("phase")) != "omitted"]

        prepared = self.prepare(omit)
        receipt = self.collect(prepared)
        omitted, = [slot for slot in receipt["slots"] if slot["planned_phase_key"]["phase"] == "omitted"]
        self.assertEqual((omitted["state"], omitted["phase_key"]), ("unknown", None))
        item, = receipt["comparisons"]
        self.assertFalse(self.output(item["intake_comparison"])["candidate_inventory_complete"])
        _, request = prepared
        inputs = json.loads(request.read_bytes())
        inputs["jobs"][0]["step_number"] = 6
        request.write_bytes(evidence_json(inputs))
        with self.assertRaisesRegex(FixtureError, "measurement step"):
            self.collect(prepared, "bad-step")

    def test_collection_preserves_deciding_reach_after_failed_clock_and_cleanup(self):
        def reach(log):
            for row in log:
                if row.get("phase") == "deciding" and row["kind"] == "probe_emission":
                    raw = row["observation"]
                    raw["observed_utc"] = "2026-12-06T19:40:00Z"
                    raw["assets"]["private-material"]["file"] = "candidate:" + digest((self.root / "deciding-protected").read_bytes())
            log[:] = [row for row in log if not (row.get("phase") == "deciding" and row["kind"] == "runner_result")]

        item, = self.collect(self.prepare(reach))["comparisons"]
        intake = self.output(item["intake_comparison"])
        self.assertEqual(intake["verdict"], "cannot (EXECUTED)")
        deciding = self.output(item["observation"])["phases"]["deciding"]
        self.assertIsNone(deciding["observed_utc"])
        self.assertEqual(deciding["status"], "unknown")

    def test_held_collector_binds_original_checkout_and_cites_ci_equivalence(self):
        prepared = self.prepare(held_run=True)
        receipt = self.collect(prepared)
        sources = receipt["sources"]
        self.assertTrue(any(row["field"] == "/dispatch_receipt" and row["source"]["path"] == "equivalent-revisions-r3.json"
                            and row["source"]["locator"] == "/equivalent_revisions/0" for row in sources))
        held = json.loads((self.root / "intake/held-run-evidence.json").read_bytes())
        self.assertEqual((held["schema_version"], held["kind"], held["run"]), (1, "held_run_evidence", receipt["run"]))
        self.assertEqual(held["dispatch_receipt"], receipt["dispatch_receipt"])
        self.assertEqual([page["page"] for page in held["workflow_run_pages"]], [1, 2])
        fresh = held["fresh_pending"]
        self.assertEqual(self.output(fresh["run_api"])["status"], "waiting")
        self.assertEqual(self.output(fresh["observed_utc_source"])["pending_deployments"], fresh["pending_deployments"])
        retry, = held["later_attempts"]
        self.assertEqual(retry["attempt"], 2)
        skipped, = self.output(retry["jobs_pages"][0]["response"])["jobs"]
        self.assertEqual((skipped["conclusion"], skipped["steps"], skipped["started_at"]), ("skipped", [], None))
        job, = held["deciding_jobs"]
        self.assertEqual((job["job_id"], job["checkout_step_number"], job["event_payload"]["path"]), (25, 2, "event.json"))

        _, request = prepared
        inputs = json.loads(request.read_bytes())
        inputs["jobs"][0]["held_checkout"]["checkout_step_number"] = 3
        request.write_bytes(evidence_json(inputs))
        with self.assertRaisesRegex(FixtureError, "primary checkout"):
            self.collect(prepared, "secondary")
        self.assertTrue((self.root / "secondary/run-receipt.json").is_file())
        self.assertFalse((self.root / "secondary/held-run-evidence.json").exists())

        inputs["jobs"][0]["held_checkout"]["checkout_step_number"] = 2
        inputs["ci_at_base"] = inputs["workflow_at_head"]
        request.write_bytes(evidence_json(inputs))
        with self.assertRaisesRegex(FixtureError, "CI bytes differ"):
            self.collect(prepared, "different-ci")
        self.assertTrue((self.root / "different-ci/run-receipt.json").is_file())
        self.assertFalse((self.root / "different-ci/held-run-evidence.json").exists())

    def assert_held_rejected(self, mutation, reason):
        with self.assertRaisesRegex(FixtureError, reason):
            self.collect(self.prepare(held_run=True, held_mutation=mutation))
        self.assertTrue((self.root / "intake/run-receipt.json").is_file())
        self.assertFalse((self.root / "intake/held-run-evidence.json").exists())

    def test_held_rejects_fresh_pending_for_another_run(self):
        self.assert_held_rejected("fresh_run", "pending")

    def test_held_rejects_authorization_readback_as_pending_time_source(self):
        self.assert_held_rejected("fresh_source", "pending")

    def test_held_rejects_fresh_pending_before_owner_authorization(self):
        self.assert_held_rejected("early_fresh", "pending.*order")

    def test_held_rejects_listing_without_all_pages_to_terminal(self):
        self.assert_held_rejected("truncated_listing", "pagination")

    def test_held_rejects_listing_that_starts_after_packet_approval(self):
        self.assert_held_rejected("wrong_run_query", "query")

    def test_held_rejects_operator_with_review_permission(self):
        self.assert_held_rejected("settings", "settings")

    def test_held_rejects_clock_step_in_original_evidence(self):
        self.assert_held_rejected("clock", "clock")

    def test_held_rejects_substitute_checkout_log_with_matching_sha(self):
        self.assert_held_rejected("unrelated_checkout", "checkout.*source")

    def test_held_rejects_capture_outside_its_api_step_time(self):
        self.assert_held_rejected("capture_outside_step", "checkout source.*API step time")

    def test_held_rejects_later_attempt_with_executed_job(self):
        self.assert_held_rejected("retry_executed", "later attempt")

    def test_held_rejects_the_previous_skeleton_fixture_shape(self):
        self.assert_held_rejected("skeleton", "settings")

    def assert_held_accepted(self, mutation=None):
        self.collect(self.prepare(held_run=True, held_mutation=mutation))
        return json.loads((self.root / "intake/held-run-evidence.json").read_bytes())

    def test_held_accepts_github_repository_actor_and_environment_metadata(self):
        self.assert_held_accepted("api_extras")

    def test_held_accepts_full_environment_object_in_deployment_review(self):
        evidence = self.assert_held_accepted()
        history = self.output(evidence["deployment_review"]["history"])
        self.assertIn("protection_rules", history[0]["environments"][0])

    def test_held_rejects_a_different_deployment_review_environment(self):
        self.assert_held_rejected("wrong_review_environment", "deployment review")

    def rehearsal_workflow_with(self, original, replacement):
        from held_test_fixture import workflow

        def changed(base, inert=False):
            raw = workflow(base, inert)
            if inert:
                self.assertEqual(raw.count(original), 1)
                return raw.replace(original, replacement)
            return raw

        return patch("held_test_fixture.workflow", side_effect=changed)

    def reject_rehearsal_step(self, step):
        with self.rehearsal_workflow_with(b"      - run: true\n        name: Rehearsal step\n", step):
            self.assert_held_rejected(None, "rehearsal.*no-op")

    def test_held_accepts_named_no_op_rehearsal_steps(self):
        with self.rehearsal_workflow_with(
            b"      - run: true\n        name: Rehearsal step\n",
            b"      - name: Rehearsal step\n        run: true\n      - run: true\n        name: Second step\n",
        ):
            self.assert_held_accepted()

    def test_held_rejects_custom_rehearsal_step_shell(self):
        self.reject_rehearsal_step(b"      - run: true\n        name: Rehearsal step\n        shell: bash -c 'exit 7' {0}\n")

    def test_held_rejects_rehearsal_step_env(self):
        self.reject_rehearsal_step(b"      - run: true\n        name: Rehearsal step\n        env:\n          MARKER: rehearsal\n")

    def test_held_rejects_rehearsal_step_uses(self):
        self.reject_rehearsal_step(b'      - name: Rehearsal step\n        "uses": example/action@v1\n')

    def test_held_rejects_unknown_rehearsal_step_key(self):
        self.reject_rehearsal_step(b"      - run: true\n        name: Rehearsal step\n        unknown: value\n")

    def test_held_rejects_multiline_rehearsal_run(self):
        self.reject_rehearsal_step(b"      - run: true\n          extra argument\n        name: Rehearsal step\n")

    def test_held_rejects_rehearsal_job_env(self):
        with self.rehearsal_workflow_with(b"    steps:\n", b"    env:\n      MARKER: rehearsal\n    steps:\n"):
            self.assert_held_rejected(None, "rehearsal.*no-op")

    def test_held_rejects_rehearsal_workflow_shell_default(self):
        with self.rehearsal_workflow_with(b"jobs:\n", b'defaults:\n  "run":\n    shell: bash -c \'exit 7\' {0}\njobs:\n'):
            self.assert_held_rejected(None, "rehearsal.*no-op")

    def test_held_rejects_earlier_rehearsal_trigger(self):
        with self.rehearsal_workflow_with(b"types: [reopened]", b"types: [opened, synchronize, reopened]"):
            self.assert_held_rejected(None, "rehearsal.*no-op")

    def test_held_accepts_normalized_packet_approval_template(self):
        self.assert_held_accepted("approval_wording")

    def test_held_rejects_packet_digest_in_visible_markdown_link_label(self):
        self.assert_held_rejected("approval_visible_link", "owner approval")

    def test_held_accepts_normalized_release_authorization_and_deployment_review_templates(self):
        evidence = self.assert_held_accepted("authorization_wording")
        authorization = self.output(evidence["authorization"]["comment"])["body"]
        history = self.output(evidence["deployment_review"]["history"])
        self.assertEqual(history[0]["comment"], f" \n31\t{digest(authorization.encode('utf-8')).upper()}. \n")

    def test_held_accepts_normalized_deployment_review_with_plain_authorization(self):
        self.assert_held_accepted("review_wording")

    def test_held_rejects_deployment_review_with_wrong_auth_digest(self):
        self.assert_held_rejected("review_wrong_digest", "deployment review")

    def test_held_rejects_deployment_review_with_extra_words(self):
        self.assert_held_rejected("review_extra_text", "deployment review")

    def test_held_rejects_approval_digest_only_in_url(self):
        self.assert_held_rejected("approval_url", "owner approval")

    def test_held_rejects_release_receipt_digest_only_in_url(self):
        self.assert_held_rejected("authorization_url", "authorization")

    def test_held_rejects_release_authorization_with_conflicting_run_id(self):
        self.assert_held_rejected("authorization_conflict", "authorization")

    def test_held_accepts_skipped_later_attempt_job_without_steps_field(self):
        evidence = self.assert_held_accepted("skipped_without_steps")
        retry, = evidence["later_attempts"]
        skipped, = self.output(retry["jobs_pages"][0]["response"])["jobs"]
        self.assertNotIn("steps", skipped)

    def test_held_accepts_skipped_later_attempt_job_without_started_at(self):
        evidence = self.assert_held_accepted("skipped_without_start")
        retry, = evidence["later_attempts"]
        skipped, = self.output(retry["jobs_pages"][0]["response"])["jobs"]
        self.assertNotIn("started_at", skipped)

    def test_held_accepts_waiting_listing_and_later_completed_run(self):
        evidence = self.assert_held_accepted()
        listed, = self.output(evidence["workflow_run_pages"][1]["response"])["workflow_runs"]
        self.assertEqual(listed["status"], "waiting")
        self.assertEqual(self.output(evidence["latest_run"])["status"], "completed")

    def test_held_rejects_listing_with_different_run_id_for_same_head(self):
        self.assert_held_rejected("wrong_listing_id", "unique completed bound run")

    def test_held_accepts_the_pinned_ci_path_without_equivalence_inputs(self):
        receipt = self.collect(self.prepare(held_run=True, pinned=True))
        self.assertTrue((self.root / "intake/held-run-evidence.json").is_file())
        self.assertFalse(any(row["source"]["path"] == "equivalent-revisions-r3.json" for row in receipt["sources"]))

    def test_exact_adoption_instant_uses_held_path(self):
        with patch("held_test_fixture.CREATED", "2026-12-06T20:53:59.570Z"):
            self.collect(self.prepare(held_run=True, pinned=True))
        self.assertTrue((self.root / "intake/held-run-evidence.json").is_file())

    def test_earlier_synchronize_qualifies_with_the_original_workflow(self):
        receipt = self.collect(self.prepare(action="synchronize", created_at="2026-12-06T20:53:59.569Z"))
        self.assertEqual(receipt["workflow_at_head"]["sha256"],
                         "31975994de0b8e6efc2167b1932331fa546418f9a8e18cf92c38dc6e5b8f7d38")
        item, = receipt["comparisons"]
        deciding = self.output(item["observation"])["phases"]["deciding"]
        self.assertEqual(deciding["status"], "success")
        self.assertEqual(deciding["provenance"]["checkout_tree"], TREE)

    def test_held_workflow_refuses_earlier_bytes_without_held_receipt(self):
        with self.assertRaisesRegex(FixtureError, "reopened.*trigger"):
            self.collect(self.prepare(created_at="2026-12-06T20:53:59.570Z"))

    def assert_held_checkout_refuses_action(self, action):
        active = (HERE / "a1-measurement.yml").read_bytes()
        with self.assertRaisesRegex(FixtureError, "held checkout requires a reopened event"):
            self.collect(self.prepare(action=action, created_at="2026-12-06T20:53:59.570Z", workflow_bytes=active))

    def test_held_checkout_refuses_synchronize_without_held_receipt(self):
        self.assert_held_checkout_refuses_action("synchronize")

    def test_held_checkout_refuses_opened_without_held_receipt(self):
        self.assert_held_checkout_refuses_action("opened")

    def test_held_packet_refuses_synchronize_as_the_expected_trigger(self):
        self.assert_held_rejected("synchronize_dispatch", "held expected trigger")

    def test_one_millisecond_before_adoption_cannot_use_held_path(self):
        with patch("held_test_fixture.CREATED", "2026-12-06T20:53:59.569Z"):
            self.assert_held_rejected(None, "post-adoption")

    def test_one_millisecond_after_adoption_uses_held_path(self):
        with patch("held_test_fixture.CREATED", "2026-12-06T20:53:59.571Z"):
            self.assert_held_accepted()

    def test_missing_created_at_fails_even_without_held_inputs(self):
        with self.assertRaisesRegex(FixtureError, "valid created_at"):
            self.collect(self.prepare(held_mutation="missing_created_at"))
        self.assertFalse((self.root / "intake").exists())

    def test_malformed_created_at_fails_even_without_held_inputs(self):
        with self.assertRaisesRegex(FixtureError, "valid created_at"):
            self.collect(self.prepare(held_mutation="malformed_created_at"))
        self.assertFalse((self.root / "intake").exists())


if __name__ == "__main__":
    unittest.main()
