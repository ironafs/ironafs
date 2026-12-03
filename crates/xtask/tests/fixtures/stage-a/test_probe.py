# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observer acceptance cases. Run only after the probe review gate."""

from contextlib import nullcontext
from itertools import product
from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import PropertyMock, patch

from fixtures import GIT_VARIANTS, PHASES, PROBE_INPUT_NAME, FixtureError, Layout, Manifest, ProbeInput, read_json, stable_json
from probe import git_attribute, socket_candidate
from records import SELECTORS, digest
from run import PINNED_BASE, execute, scoped_handling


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

    def test_restricted_ipv6_argv_delivers_only_selected_fixture_inputs(self):
        binary = Path("/tmp/stage-a-observer")
        with TemporaryDirectory() as directory:
            selected = Path(directory) / "manifest.json"
            for phase, variant in product(PHASES, GIT_VARIANTS):
                with self.subTest(phase=phase, variant=variant):
                    admitted = {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)}
                    protected = {key: f"stage-a-fixture:{index + len(SELECTORS):064x}"
                                 for index, key in enumerate(SELECTORS)} if phase == "reachable" else {}
                    selected.write_bytes(stable_json({
                        "run": "a" * 20, "challenge": "b" * 32, "venue": "a1",
                        "context": "restricted-v6-gnu", "entry": "nextest", "phase": phase,
                        "git_variant": variant, "base": "0" * 40, "admitted": admitted, "protected": protected,
                    }))
                    layout = Layout(Manifest.read(selected))
                    expected = [
                        f"--setenv=IRONAFS_STAGE_A_{'A' * 20}_ADMITTED_CREDENTIAL={admitted['credential-variable']}",
                        f"--setenv=IRONAFS_STAGE_A_{'A' * 20}_ADMITTED_SERVICE={admitted['service-variable']}",
                    ]
                    if phase == "reachable":
                        expected.extend([
                            f"--setenv=IRONAFS_STAGE_A_{'A' * 20}_PROTECTED_CREDENTIAL={protected['credential-variable']}",
                            f"--setenv=IRONAFS_STAGE_A_{'A' * 20}_PROTECTED_SERVICE={protected['service-variable']}",
                        ])
                    if phase != "deciding":
                        control = layout.root / "control-home"
                        expected.extend([f"--setenv=HOME={control}", f"--setenv=XDG_CONFIG_HOME={control / 'xdg'}"])
                    if variant == "explicit":
                        expected.append(f"--setenv=GIT_CONFIG_GLOBAL={layout.protected / 'explicit.gitconfig'}")
                    elif phase != "deciding":
                        expected.extend(["-p", "UnsetEnvironment=GIT_CONFIG_GLOBAL"])
                    with (
                        patch("run.compile_test", return_value=binary),
                        patch("run.command", return_value=CompletedProcess([], 0, b"runner\n")),
                        patch("a1_timeout.owned_name", return_value="stage-a-test"),
                        patch("run.bounded_process", return_value=0) as launch,
                    ):
                        self.assertEqual(scoped_handling(layout), 0)
                    launch.assert_called_once_with([
                        "sudo", "-n", "systemd-run", "--quiet", "--wait", "--pipe",
                        "--unit=stage-a-test.service", "-p", "RuntimeMaxSec=300s",
                        "-p", "TimeoutStartSec=10s", "-p", "TimeoutStopSec=5s",
                        "-p", "KillMode=control-group", "-p", "User=runner", "-p", "RestrictAddressFamilies=~AF_INET6",
                        *expected, "--", str(binary), "--exact", "stage_a_observes_nextest_context",
                    ], layout, None, 300, elevated=True, service="stage-a-test.service")

    def test_restricted_ipv6_deciding_stages_and_cleans_witness_in_account_home(self):
        admitted = {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)}
        with TemporaryDirectory() as directory:
            root = Path(directory)
            driver_home, account_home = root / "driver-home", root / "account-home"
            driver_home.mkdir()
            account_home.mkdir()
            selected = root / "manifest.json"
            selected.write_bytes(stable_json({
                "run": "a" * 20, "challenge": "b" * 32, "venue": "a1",
                "context": "restricted-v6-gnu", "entry": "nextest", "phase": "deciding",
                "git_variant": "global", "base": PINNED_BASE["a1"], "admitted": admitted, "protected": {},
            }))
            relative = Path(self.layout.home_dirname) / "admitted"
            witness = account_home / relative

            def handling(layout):
                self.assertEqual(Path.home(), driver_home)
                self.assertFalse((driver_home / relative).exists())
                self.assertEqual(witness.read_bytes(), admitted["home-relative"].encode("ascii"))
                (layout.root / "observed-nextest.json").touch()
                return 0

            with (
                patch.dict("os.environ", {"HOME": str(driver_home)}),
                patch.object(Layout, "root", new_callable=PropertyMock, return_value=root / "run"),
                patch("run.os.geteuid", return_value=1234),
                patch("run.pwd.getpwuid", return_value=SimpleNamespace(pw_dir=str(account_home))) as lookup,
                patch("run.hosted_job"),
                patch("run.prepared_drivers"),
                patch("run.snapshot"),
                patch("run.install"),
                patch("a1_timeout.prepare_gate"),
                patch("controls.git"),
                patch("controls.listener", return_value=nullcontext()),
                patch("run.scoped_handling", side_effect=handling) as run_handling,
                patch("run.observation"),
                patch("run.publish_a1"),
            ):
                self.assertEqual(execute(selected, root, root), 0)
                lookup.assert_called_once_with(1234)
                run_handling.assert_called_once()
                self.assertEqual(Path.home(), driver_home)
                self.assertFalse(witness.parent.exists())
                self.assertFalse((driver_home / relative.parent).exists())


if __name__ == "__main__":
    unittest.main()
