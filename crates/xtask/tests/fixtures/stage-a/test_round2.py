# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise candidate selection and the held-run archive contract offline."""

from itertools import product
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import catalog
import collect_a1
import run
from fixtures import FixtureError, Manifest, evidence_json
from records import A1_PR_BASE, digest


HERE = Path(__file__).resolve().parent
GLIBC_IMAGES = {
    "ubuntu-24.04": "docker.io/library/almalinux:8@sha256:974135fa35c47f8406ae9f81e8479fe0c372bdd64244a48770848466ceb694ce",
    "ubuntu-24.04-arm": "docker.io/library/almalinux:8@sha256:34a85f19e05e28243249d45dd3842621741a43b110865ca80575c9b4e083cc29",
}


class CandidateTests(unittest.TestCase):
    def test_workflow_shares_one_pinned_admission_condition_across_all_matrices(self):
        active = (HERE.parents[4] / ".github/workflows/stage-a.yml").read_bytes()
        self.assertEqual(active, (HERE / "a1-measurement.yml").read_bytes())
        self.assertEqual(active.count(A1_PR_BASE.encode()), 1)
        self.assertEqual(active.count(b"environment: stage-a-282"), 5)
        self.assertEqual(active.count(b"if: *measurement"), 4)
        self.assertIn(b"github.run_attempt == '1' &&", active)
        self.assertNotIn(b"&& false", active)
        self.assertNotIn(b"needs:", active)

    def matrix_children(self, workflow):
        from workflow_matrix import workflow_children

        return {(job, tuple(sorted(matrix.items()))) for job, matrix in workflow_children(workflow.encode())}

    def expected_child(self, job, runner, context, entry, variant, *, image=None):
        matrix = {"runner": runner, "context": context, "entry": entry, "git_variant": variant}
        if job == "glibc-2-28":
            matrix["image"] = image or GLIBC_IMAGES[runner]
        return job, tuple(sorted(matrix.items()))

    def test_matrix_has_one_child_per_required_entry_point_and_variant(self):
        workflow = (HERE / "a1-measurement.yml").read_text()
        actual = self.matrix_children(workflow)

        variants = ("global", "xdg", "explicit")
        runners = ("ubuntu-24.04", "ubuntu-24.04-arm", "ubuntu-26.04", "ubuntu-26.04-arm")
        isolated = [f"{name}-{target}" for name, target in product(
            ("restricted-v6", "statvfs", "namespace-v6only-zero", "namespace-v6only-one", "fuse-getattr",
             "fuse-invalid", "fuse-unprivileged"), ("gnu", "musl"))]
        h2 = ("nextest", "rustdoc")
        expected = (set(product(("native",), runners, ("native-gnu", "native-musl"), h2, variants))
                    | set(product(("native-workspace",), runners[:1], ("workspace",), h2, variants))
                    | set(product(("native-isolated",), runners, isolated, h2[:1], variants))
                    | set(product(("core-and-fuzz",), runners[:1], ("core-file-gnu", "core-pipe-gnu", "privileged-gnu"), h2[:1], variants))
                    | set(product(("glibc-2-28",), runners[:2], ("glibc-2-28",), h2, variants))
                    | set(product(("glibc-2-28",), runners[:2], ("glibc-2-28-fuse",), h2[:1], variants)))
        self.assertEqual(actual, {self.expected_child(*child) for child in expected})
        self.assertEqual(len(actual), 249)

    def test_matrix_detects_additional_glibc_include_and_exclude(self):
        workflow = (HERE / "a1-measurement.yml").read_text()
        expected = self.matrix_children(workflow)
        extra_exclude = workflow.replace("        include:\n", "          - context: glibc-2-28\n            entry: rustdoc\n        include:\n")
        removed = self.expected_child("glibc-2-28", "ubuntu-24.04", "glibc-2-28", "rustdoc", "global")
        self.assertIn(removed, expected)
        self.assertNotIn(removed, self.matrix_children(extra_exclude))
        inserted = workflow.replace("        include:\n", "        include:\n          - runner: ubuntu-24.04\n"
                                    "            context: glibc-2-28-fuse\n            entry: rustdoc\n"
                                    "            git_variant: global\n            image: test-image\n")
        added = self.expected_child("glibc-2-28", "ubuntu-24.04", "glibc-2-28-fuse", "rustdoc", "global", image="test-image")
        self.assertIn(added, self.matrix_children(inserted))

    def test_matrix_detects_changed_glibc_include_image_digest(self):
        workflow = (HERE / "a1-measurement.yml").read_text()
        digest = GLIBC_IMAGES["ubuntu-24.04"].split("sha256:")[1]
        self.assertIn(digest, workflow)
        changed = workflow.replace(digest, "0" * 64, 1)
        self.assertNotEqual(self.matrix_children(workflow), self.matrix_children(changed))

    def test_held_admission_rejects_a_quoted_environment_override(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        verify_admission(workflow, A1_PR_BASE)
        changed = workflow.replace(b"    environment: stage-a-282\n",
                                   b'    environment: stage-a-282\n    "environment": unprotected\n', 1)
        with self.assertRaisesRegex(FixtureError, "job property"):
            verify_admission(changed, A1_PR_BASE)

    def test_held_admission_requires_reopened_in_the_trigger_and_condition(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        changes = (
            (b"types: [reopened]", b"types: [opened, synchronize, reopened]", "trigger"),
            (b"github.event.action == 'reopened'",
             b"(github.event.action == 'synchronize' || github.event.action == 'reopened')", "condition"),
        )
        verify_admission(workflow, A1_PR_BASE)
        for original, replacement, reason in changes:
            with self.subTest(reason=reason), self.assertRaisesRegex(FixtureError, reason):
                verify_admission(workflow.replace(original, replacement, 1), A1_PR_BASE)

    def test_held_admission_rejects_noncanonical_trigger_blocks(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        trigger = b"on:\n  pull_request:\n    branches: [main]\n    types: [reopened]\n"
        self.assertIn(trigger, workflow)
        changes = (
            ("blank line", trigger + b"\n  push:\n"),
            ("column-zero comment", trigger + b"# An unrelated note\n  workflow_dispatch:\n"),
            ("pull_request_target", trigger + b"  pull_request_target:\n    types: [reopened]\n"),
            ("extra pull_request setting", trigger + b"    paths: [README.md]\n"),
            ("flow sequence", b"on: [pull_request]\n"),
            ("flow mapping", b"on: {pull_request: {branches: [main], types: [reopened]}}\n"),
            ("duplicate on", trigger + trigger),
            ("quoted on", trigger.replace(b"on:", b"'on':", 1)),
            ("quoted duplicate", trigger + b'"on": [push]\n'),
            ("escaped duplicate", trigger + rb'"\x6fn": [push]' + b"\n"),
            ("explicit duplicate", trigger + b"? on\n: [push]\n"),
        )
        for case, replacement in changes:
            with self.subTest(case=case), self.assertRaisesRegex(FixtureError, "reopened-only.*trigger"):
                verify_admission(workflow.replace(trigger, replacement, 1), A1_PR_BASE)

    def test_held_admission_rejects_unreviewed_or_duplicate_header_keys(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        before = b"permissions: {}\n"
        self.assertIn(before, workflow)
        for header in (
            b"push:\n",
            b"workflow_dispatch:\n",
            b"On: [push]\n",
            b"ON: [push]\n",
            b"true: [push]\n",
            b"True: [push]\n",
            b"TRUE: [push]\n",
            b"yes: [push]\n",
            b"on:\n  pull_request:\n    branches: [main]\n    types: [reopened]\n",
            b"name: Duplicate\n",
            b'"env": {}\n',
            b"run-name: Unreviewed\n",
            b"concurrency: unreviewed\n",
            b"unknown: true\n",
            b"# A note\runknown: true\n",
        ):
            changed = workflow.replace(before, header + before, 1)
            with self.subTest(header=header), self.assertRaisesRegex(FixtureError, "reopened-only.*trigger"):
                verify_admission(changed, A1_PR_BASE)

    def test_held_admission_rejects_indented_keys_outside_header_blocks(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        changes = (
            (b"name: Stage A measurement\n", b"  name: Stage A measurement\n"),
            (b"name: Stage A measurement\n", b"name: Stage A measurement\n  unknown: true\n"),
            (b"permissions: {}\n", b"permissions: {}\n\tunknown: true\n"),
            (b"\njobs:\n", b" unknown: true\n\njobs:\n"),
        )
        for original, replacement in changes:
            changed = workflow.replace(original, replacement, 1)
            with self.subTest(replacement=replacement), self.assertRaisesRegex(FixtureError, "reopened-only.*trigger"):
                verify_admission(changed, A1_PR_BASE)

    def test_held_admission_allows_blank_and_full_line_comments_inside_the_trigger(self):
        from workflow_matrix import verify_admission

        workflow = (HERE / "a1-measurement.yml").read_bytes()
        changed = workflow.replace(b"    branches: [main]\n",
                                   b"    branches: [main]\n\n# A branch note\n    # An event note\n", 1)
        verify_admission(changed, A1_PR_BASE)

    def test_candidates_reproduce_exact_manifest_bytes_for_distinct_phases(self):
        slots = [("native-workspace", "ubuntu-24.04", "workspace", "rustdoc", "xdg"),
                 ("glibc-2-28", "ubuntu-24.04-arm", "glibc-2-28-fuse", "nextest", "explicit")]
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            first = catalog.write_candidates(root / "first", slots)
            second = catalog.write_candidates(root / "second", reversed(slots))
            self.assertEqual(first, second)
            self.assertEqual(first["status"], "unreviewed")
            self.assertEqual(len(first["manifests"]), 6)
            seen = set()
            for row in first["manifests"]:
                relative = row["path"]
                left, right = root / "first" / relative, root / "second" / relative
                self.assertEqual(left.read_bytes(), right.read_bytes())
                fixture = Manifest.read(left)
                self.assertEqual(fixture.sha256, row["manifest_sha256"])
                self.assertEqual(fixture.phase, row["phase"])
                self.assertEqual(bool(fixture.protected), fixture.phase == "reachable")
                self.assertNotIn(fixture.run, seen)
                seen.add(fixture.run)

    def test_pinned_input_rejects_same_shape_with_different_bytes(self):
        with TemporaryDirectory() as scratch:
            pin = Path(scratch) / "inventory.json"
            original = evidence_json({"contexts": []})
            pin.write_bytes(original)
            self.assertEqual(catalog.pinned_inventory(pin, digest(original)), {"contexts": []})
            pin.write_bytes(original + b"\n")
            with self.assertRaises(FixtureError):
                catalog.pinned_inventory(pin, digest(original))


class OwnerTextTests(unittest.TestCase):
    def test_each_packet_template_accepts_case_whitespace_and_a_trailing_period(self):
        from owner_text import approves_packet

        sha = "abcd0123" * 8
        for form in ("approve dispatch packet", "i approve dispatch packet",
                     "approve the dispatch packet", "i approve the dispatch packet"):
            plain = f"{form} {sha}"
            variant = " \n" + "\t \u00a0".join(plain.upper().split()) + ".  \n"
            with self.subTest(form=form):
                self.assertTrue(approves_packet(plain, sha))
                self.assertTrue(approves_packet(variant, sha))

    def test_packet_rejects_negation_attribution_urls_markup_and_extra_words(self):
        from owner_text import approves_packet

        sha = "a" * 64
        for text in (f"I approve the release, not the dispatch packet {sha}",
                     f"The packet is approved by the reviewer {sha}",
                     f"Approve dispatch packet https://example.org/({sha})",
                     f"Approve dispatch packet [{sha}]",
                     f"Approve dispatch packet `{sha}`",
                     f"Approve dispatch packet {sha} immediately",
                     f"Approve dispatch packet {sha}..",
                     f"Approve dispatch packet {sha[:-1]}",
                     f"Approve dispatch packet a{sha}",
                     f"Approve dispatch packet {'b' * 64}"):
            with self.subTest(text=text):
                self.assertFalse(approves_packet(text, sha))

    def test_each_release_template_accepts_case_whitespace_and_a_trailing_period(self):
        from owner_text import authorizes_release

        sha = "abcd0123" * 8
        fields = f"release example/ironafs pull/308 run 15 attempt 1 stage-a-282 environment 64 sequence 1 receipt {sha}"
        required = ("example/ironafs", 308, 15, 1, "stage-a-282", 64, 1, sha)
        for form in ("approve", "i approve", "authorize", "i authorize"):
            plain = f"{form} {fields}"
            variant = "\t " + " \n\t".join(plain.upper().split()) + ". \n"
            with self.subTest(form=form):
                self.assertTrue(authorizes_release(plain, *required))
                self.assertTrue(authorizes_release(variant, *required))

    def test_release_normalizes_unicode_to_nfc(self):
        from owner_text import authorizes_release

        sha = "a" * 64
        body = f"Authorize release example/cafe\u0301 pull/308 run 15 attempt 1 stage-a-282 environment 64 sequence 1 receipt {sha}"
        self.assertTrue(authorizes_release(body, "example/caf\u00e9", 308, 15, 1, "stage-a-282", 64, 1, sha))

    def test_release_rejects_negation_urls_wrong_digest_and_extra_words(self):
        from owner_text import authorizes_release

        sha = "a" * 64
        fields = "example/ironafs pull/308 run 15 attempt 1 stage-a-282 environment 64 sequence 1 receipt"
        required = ("example/ironafs", 308, 15, 1, "stage-a-282", 64, 1, sha)
        for text in (f"I authorize the deployment, not the release {fields} {sha}",
                     f"Authorize release {fields} https://example.org/({sha})",
                     f"Authorize release {fields} [{sha}]",
                     f"Authorize release {fields} {'b' * 64}",
                     f"Authorize release {fields} {sha} please",
                     f"Authorize release {fields.replace('run 15', 'run 16')} {sha}"):
            with self.subTest(text=text):
                self.assertFalse(authorizes_release(text, *required))


class HeldEvidenceTests(unittest.TestCase):
    def test_pre_fixture_capture_keeps_original_event_bytes_and_rejects_wrong_phase(self):
        job = ("native-workspace", "ubuntu-24.04", "workspace", "rustdoc", "global")
        with TemporaryDirectory() as scratch:
            repo = Path(scratch)
            root = repo / run.A1_DRIVER_PATH
            catalog.write_candidates(root, [job])
            capture = repo / "runner-temp"
            capture.mkdir()
            output = repo / "github-output"
            raw = b'{"number":308,"action":"reopened"}\n'
            env = {"IRONAFS_STAGE_A_RUNNER": job[1], "IRONAFS_STAGE_A_CONTEXT": job[2], "IRONAFS_STAGE_A_ENTRY": job[3],
                   "IRONAFS_STAGE_A_GIT_VARIANT": job[4], "RUNNER_TEMP": str(capture), "GITHUB_OUTPUT": str(output)}
            with (patch.dict("run.os.environ", env, clear=True),
                  patch("run.hosted_checkout", return_value=({"github_sha": "1" * 40}, raw)),
                  patch("run.emit_evidence") as emit):
                self.assertEqual(run.capture_event(repo), 0)
                self.assertEqual((capture / "stage-a-event.json").read_bytes(), raw)
                self.assertEqual(output.read_text(), f"event_path={capture / 'stage-a-event.json'}\n")
                self.assertEqual(emit.call_args.args[0]["event_sha256"], digest(raw))
                self.assertEqual(emit.call_args.args[0]["matrix"]["entry"], "rustdoc")
                selected = root / "selected/ubuntu-24.04/workspace.global/rustdoc"
                (selected / "omitted.json").write_bytes((selected / "reachable.json").read_bytes())
                with self.assertRaisesRegex(FixtureError, "triplet does not match"):
                    run.capture_event(repo)
                emit.assert_called_once()

    def test_observation_timestamp_reference_uses_the_bound_emission_location(self):
        common = {"path": "job.zip", "member": "probe.json", "sha256": "a" * 64}
        for locator, expected in (("", "/observed_utc"), ("/observation", "/observation/observed_utc"),
                                  ("L15-L15", "L15-L15")):
            with self.subTest(locator=locator):
                self.assertEqual(collect_a1.timestamp_source({**common, "locator": locator}),
                                 {**common, "locator": expected})
        with self.assertRaises(FixtureError):
            collect_a1.timestamp_source({**common, "locator": "some-other-field"})

    def test_a1_packets_reject_miri_only_fields(self):
        packet = {"workflow": "a1"}
        collect_a1.checked_a1_packet(packet)
        for fields in ({"miri_evidence_mode": None}, {"miri_evidence_mode": "earlier-stop-measurement"},
                       {"miri_qualification": None}):
            with self.subTest(fields=fields), self.assertRaises(FixtureError):
                collect_a1.checked_a1_packet({**packet, **fields})

    def test_skipped_slot_needs_an_unambiguous_actual_job(self):
        plan = {"identity": {"kind": "baseline", "key": ["ubuntu-24.04", "workspace", "rustdoc", "global", "home"]},
                "phase": "deciding", "subrun_id": "a" * 20}
        name = "native-workspace (ubuntu-24.04, workspace, rustdoc, global)"
        job = {"name": name, "steps": [{"name": "Run reviewed manifests for this runner and context", "conclusion": "skipped"}]}
        source = {"path": "jobs.json", "locator": "/jobs/0", "member": None, "sha256": "a" * 64}
        self.assertEqual(collect_a1.skipped_job_source(plan, {1: job}, {1: source}), source)
        self.assertIsNone(collect_a1.skipped_job_source(plan, {1: job, 2: job}, {1: source}))
        self.assertIsNone(collect_a1.skipped_job_source(plan, {1: {"name": name, "steps": []}}, {1: source}))

    def test_authorization_readback_binds_comment_and_timestamp(self):
        comment = {"path": "comment.json", "member": "", "locator": "", "sha256": "b" * 64}
        timestamp = "2026-12-06T18:40:34.001Z"
        with patch("collect_a1.utc_now", return_value=timestamp):
            self.assertEqual(collect_a1.authorization_readback(comment, {"id": 31}), {
                "schema_version": 1, "kind": "held_authorization_readback", "observed_utc": timestamp,
                "comment_id": 31, "comment": comment,
            })
        with self.assertRaises(FixtureError):
            collect_a1.authorization_readback({**comment, "locator": "/body"}, {"id": 31})


if __name__ == "__main__":
    unittest.main()
