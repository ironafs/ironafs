# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Freeze synthetic Miri selectors before venue selection."""

import json
import stat
import sys
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from miri_catalog import freeze, main, source_delta, SelectionError


class MiriCatalogTests(unittest.TestCase):
    def test_catalog_roots_are_private(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            custody, selected = root / "custody-parent/custody", root / "selected-parent/selected"
            with patch.object(sys, "argv", ["miri_catalog.py", str(custody), str(selected)]):
                main()
            for directory in (custody.parent, custody, selected.parent, selected):
                self.assertEqual(stat.S_IMODE(directory.stat().st_mode), 0o700)

    def test_catalog_rejects_nested_roots(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            custody, selected = root / "custody", root / "custody/selected"
            with patch.object(sys, "argv", ["miri_catalog.py", str(custody), str(selected)]):
                with self.assertRaises(SelectionError):
                    main()
            self.assertFalse(custody.exists())

    def test_one_selector_has_identical_source_on_both_targets_and_all_phases(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rows = freeze("credential-file", "0123456789abcdef0123", root / "custody", root / "selected")
            self.assertEqual(len(rows), 6)
            self.assertEqual({row["source_sha256"] for row in rows}, {rows[0]["source_sha256"]})
            self.assertEqual({row["argument"] for row in rows}, {rows[0]["argument"]})
            self.assertEqual({row["target"] for row in rows}, {
                "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"})
            for row in rows:
                selected_path = root / "selected" / row["target"] / (row["phase"] + ".json")
                selected = json.loads(selected_path.read_bytes())
                self.assertEqual(selected["phase"], row["phase"])
                self.assertNotIn("protected", selected)
                private = json.loads((root / "custody" / "expected" / (row["run"] + ".json")).read_bytes())
                self.assertIn("protected_sha256", private)
                protected = (root / "custody" / "protected" / (row["run"] + ".txt")).read_bytes()
                selected_raw = selected_path.read_bytes()
                self.assertNotIn(protected, selected_raw)
                self.assertNotIn(protected.hex().encode("ascii"), selected_raw)
                self.assertNotIn(b"".join(f"\\u{byte:04x}".encode("ascii") for byte in protected), selected_raw)
                self.assertNotIn(private["protected_sha256"].encode("ascii"), selected_raw)
            self.assertEqual(len({row["run"] for row in rows}), 6)
            self.assertEqual(len({row["challenge_sha256"] for row in rows}), 6)
            inputs = [json.loads((root / "custody" / "expected" / (row["run"] + ".json")).read_bytes())["input_sha256"]
                      for row in rows]
            self.assertEqual(len(set(inputs)), 6)
            with self.assertRaises(SelectionError):
                freeze("credential-file", "0123456789abcdef0123", root / "custody", root / "fresh")

    def test_source_delta_has_direct_safe_operation_and_no_target_branches(self):
        module, declaration, site = source_delta("credential-file", "/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input")
        text = module.decode("ascii")
        self.assertIn("std::fs::File::open(ARGUMENT)", text)
        self.assertIn("std::io::stderr().lock()", text)
        self.assertIn("std::env::consts::ARCH", text)
        self.assertNotIn("unsafe", text)
        self.assertNotIn("cfg!", text)
        self.assertNotIn("#[cfg", text)
        self.assertEqual(text.splitlines()[site[0] - 1][site[1] - 1:], "std::fs::File::open(ARGUMENT) {")
        self.assertEqual(declaration, b"\n#[cfg(test)]\nmod zzz_stage_a_miri;\n")

    def test_non_synthetic_argument_is_rejected(self):
        for bad in ("/etc/passwd", "../../secret", "IRONAFS_STAGE_A_MIRI_WRONG"):
            with self.assertRaises(SelectionError):
                source_delta("credential-file", bad)
        with self.assertRaises(SelectionError):
            source_delta("git-alias", "/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input")


if __name__ == "__main__":
    unittest.main()
