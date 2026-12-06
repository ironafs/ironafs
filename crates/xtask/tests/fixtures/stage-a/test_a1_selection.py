# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise manifest selection at the hosted launcher boundary."""

from itertools import product
from os import environ
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest


LAUNCHER = Path(__file__).with_name("run-a1.sh").resolve()
RUNNERS = ("ubuntu-24.04", "ubuntu-24.04-arm", "ubuntu-26.04", "ubuntu-26.04-arm")
CONTEXTS = ("fuse-unprivileged-gnu", "fuse-unprivileged-musl")
VARIANTS = ("global", "xdg", "explicit")
TRIPLET = ("reachable.json", "omitted.json", "deciding.json")


def install_recorder(driver):
    # Record the launcher's inputs in place of executing the hosted workload.
    (driver / "run.py").write_text(
        "from pathlib import Path\n"
        "import sys\n"
        "print(Path(sys.argv[1]).relative_to(Path(__file__).parent / 'selected'))\n"
    )


def launch_selection(driver, runner, context, variant=None):
    variables = {
        "PATH": environ["PATH"],
        "GITHUB_ACTIONS": "true",
        "STAGE_A_DRIVER": str(driver),
        "IRONAFS_STAGE_A_RUNNER": runner,
        "IRONAFS_STAGE_A_CONTEXT": context,
    }
    if variant is not None:
        variables["IRONAFS_STAGE_A_GIT_VARIANT"] = variant
    return subprocess.run(
        ["bash", str(LAUNCHER), "python3"], cwd=driver, env=variables,
        capture_output=True, text=True, timeout=10,
    )


class HostedSelectionTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.driver = Path(scratch.name)
        install_recorder(self.driver)

    def add_manifests(self, runner, context, names):
        selected = self.driver / "selected" / runner / context
        selected.mkdir(parents=True, exist_ok=True)
        for name in names:
            (selected / name).touch()

    def test_matrix_rows_select_three_manifests_and_legacy_row_keeps_its_selection(self):
        legacy_runner = RUNNERS[0]
        self.add_manifests(legacy_runner, "workspace", ("old-a.json", "old-b.json"))
        result = launch_selection(self.driver, legacy_runner, "workspace")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertCountEqual(result.stdout.splitlines(), [
            f"{legacy_runner}/workspace/old-a.json", f"{legacy_runner}/workspace/old-b.json",
        ])

        for runner, context, variant in product(RUNNERS, CONTEXTS, VARIANTS):
            self.add_manifests(runner, f"{context}.{variant}", TRIPLET)
        for runner, context, variant in product(RUNNERS, CONTEXTS, VARIANTS):
            with self.subTest(runner=runner, context=context, variant=variant):
                result = launch_selection(self.driver, runner, context, variant)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertCountEqual(result.stdout.splitlines(), [
                    f"{runner}/{context}.{variant}/{name}" for name in TRIPLET
                ])

    def test_missing_or_unknown_variant_fails_before_starting_a_manifest(self):
        runner, context = RUNNERS[0], CONTEXTS[0]
        self.add_manifests(runner, context, ("legacy.json",))
        self.add_manifests(runner, f"{context}.global", TRIPLET)
        self.add_manifests(runner, f"{context}.unknown", TRIPLET)
        for variant in (None, "", "unknown"):
            with self.subTest(variant=variant):
                result = launch_selection(self.driver, runner, context, variant)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")

    def test_partial_oversized_or_wrong_phase_triplet_fails_before_starting(self):
        runner, context = RUNNERS[0], CONTEXTS[0]
        self.add_manifests(runner, context, ("legacy.json",))
        for variant, names in (
            ("global", ("reachable.json", "omitted.json")),
            ("xdg", (*TRIPLET, "extra.json")),
            ("explicit", ("reachable.json", "omitted.json", "other.json")),
        ):
            with self.subTest(variant=variant):
                self.add_manifests(runner, f"{context}.{variant}", names)
                result = launch_selection(self.driver, runner, context, variant)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")
