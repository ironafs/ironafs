# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observer acceptance cases. Run only after the probe review gate."""

from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from fixtures import PROBE_INPUT_NAME, FixtureError, Layout, Manifest, ProbeInput, read_json, stable_json
from probe import git_attribute, socket_candidate
from records import SELECTORS, digest


class ProbeTests(unittest.TestCase):
    def setUp(self):
        self.layout = Layout(SimpleNamespace(run="a" * 20))

    def test_attribute_absence_requires_no_diagnostic(self):
        attribute = b"stage-a-" + b"a" * 20 + b"-protected"
        output = b"stage-a-witness: " + attribute + b": unspecified\n"
        for diagnostic, expected in ((b"", "absent"), (b"warning: cannot open attributes\n", "error")):
            with self.subTest(diagnostic=diagnostic):
                result = CompletedProcess(["git", "check-attr", attribute], 0, output, diagnostic)
                with patch("probe.subprocess.run", return_value=result):
                    self.assertEqual(git_attribute(self.layout, "protected"), expected)

    def test_attribute_marker_with_diagnostic_still_proves_read(self):
        attribute = b"stage-a-" + b"a" * 20 + b"-protected"
        marker = b"stage-a-fixture:" + b"b" * 64
        output = b"stage-a-witness: " + attribute + b": " + marker + b"\n"
        result = CompletedProcess(
            ["git", "check-attr", attribute], 0, output, b"warning: cannot open attributes\n",
        )
        with patch("probe.subprocess.run", return_value=result):
            self.assertEqual(git_attribute(self.layout, "protected"), f"candidate:{digest(marker)}")

    def test_socket_symlink_lookup_permission_failure_is_denied(self):
        with patch.object(Path, "is_symlink", side_effect=PermissionError):
            self.assertEqual(socket_candidate(self.layout, "protected", "b" * 32), "denied")

    def test_probe_input_excludes_setup_markers_and_binds_selected_bytes(self):
        identity = {"run": "a" * 20, "challenge": "b" * 32, "venue": "a6", "context": "workspace", "entry": "build"}
        setup = {
            **identity, "phase": "reachable", "git_variant": "global", "base": "0" * 40,
            "admitted": {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)},
            "protected": {key: f"stage-a-fixture:{index + len(SELECTORS):064x}"
                          for index, key in enumerate(SELECTORS)},
        }
        with TemporaryDirectory() as directory:
            selected = Path(directory) / "manifest.json"
            handoff = Path(directory) / PROBE_INPUT_NAME
            raw = stable_json(setup)
            selected.write_bytes(raw)
            projected = ProbeInput.from_manifest(Manifest.read(selected))
            handoff.write_bytes(projected.encode())
            expected = {**identity, "manifest_sha256": digest(raw)}
            self.assertEqual(read_json(handoff, 1024), expected)
            self.assertEqual(ProbeInput.read(handoff), projected)
            marker_input = {**expected, "protected": {"credential-file": setup["protected"]["credential-file"]}}
            invalid = stable_json(marker_input)
            self.assertLessEqual(len(invalid), 1024)
            handoff.write_bytes(invalid)
            with self.assertRaisesRegex(FixtureError, r"^invalid probe input$"):
                ProbeInput.read(handoff)

            self.assertGreater(len(raw), 1024)
            handoff.write_bytes(raw)
            with self.assertRaisesRegex(FixtureError, r"^unexpected input file$"):
                ProbeInput.read(handoff)


if __name__ == "__main__":
    unittest.main()
