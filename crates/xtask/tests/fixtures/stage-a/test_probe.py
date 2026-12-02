# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observer acceptance cases. Run only after the probe review gate."""

from pathlib import Path
from subprocess import CompletedProcess
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from fixtures import Layout
from probe import git_attribute, socket_candidate
from records import digest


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


if __name__ == "__main__":
    unittest.main()
