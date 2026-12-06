# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Synthetic runner checks; no hosted probe is launched here."""

import json
import os
import subprocess
import shutil
import sys
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import miri_run
from miri_catalog import freeze
from miri_run import BASE, RunnerError, bounded_capture, bounded_capture_split, checked_cargo_configuration, checked_launch_environment, checked_selection, checked_toolchain_manifest, check_event, file_selection, ordered_trial_output, parse_native, payload_digest, required_ci_names, selected_environment, verify_snapshot


class MiriRunnerTests(unittest.TestCase):
    def test_active_workflow_gates_the_exact_measurement_matrix(self):
        root = Path(__file__).resolve().parents[5]
        active = (root / miri_run.WORKFLOW).read_bytes()
        self.assertEqual(active, Path(__file__).with_name("miri-measurement.yml").read_bytes())
        self.assertIn(b"github.run_attempt == '1' &&", active)
        self.assertIn(b"environment: stage-a-282", active)
        self.assertIn(b"    types: [reopened]", active.splitlines())
        self.assertIn(b"      github.event.action == 'reopened' &&", active.splitlines())
        self.assertIn(f"github.event.pull_request.base.sha == '{BASE}'".encode(), active)
        self.assertIn(b"ref: ${{ github.event.pull_request.base.sha }}", active)
        self.assertIn(f"ref: {miri_run.FIXTURE_SOURCE}".encode(), active)
        for selectors in (b'["home-relative","service-socket"]', b'["credential-file","private-file"]',
                          b'["credential-variable","service-variable"]',
                          b'["credential-variable","service-variable","credential-file","private-file"]'):
            self.assertIn(selectors, active)
        self.assertNotIn(b"needs:", active)

    def test_receiver_stamps_only_the_unique_operation_frame_at_its_byte_offset(self):
        post = b"IRONAFS_STAGE_A_MIRI_POST|absent\n"
        diagnostic = b"error: unsupported operation: `open` not available when isolation is enabled\n"
        for frame, kind in ((post, "post"), (diagnostic, "diagnostic")):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as temp:
                program = ("import os, time; os.write(1, b'prefix\\n' + " + repr(frame[:14])
                           + "); time.sleep(.03); os.write(1, " + repr(frame[14:]) + ")")
                capture = {}
                stamp = "2026-12-06T09:00:00.123456Z"
                with patch.object(miri_run, "now", side_effect=["2026-12-06T09:00:00Z", stamp,
                                                               "2026-12-06T09:00:01Z"]):
                    status, output = bounded_capture([sys.executable, "-c", program], temp, {}, 5, 4096,
                                                     phase_capture=capture)
                trial_status = "complete" if kind == "post" else "abort-qualified"
                self.assertEqual(miri_run.operation_clock(output, capture, trial_status), {
                    "observed_utc": stamp, "byte_offset": 7, "frame": kind})
                self.assertIsNone(miri_run.operation_clock(output, capture, "qualification-only"))
                with self.assertRaises(RunnerError):
                    miri_run.operation_clock(output + frame, capture, trial_status)
                self.assertEqual(status, 0)

    def test_preflight_commit_binds_the_tree_and_ordered_parents(self):
        import hashlib

        tree, head = "c" * 40, "a" * 40
        raw = f"tree {tree}\nparent {BASE}\nparent {head}\n\nsynthetic\n".encode()
        commit = hashlib.sha1(f"commit {len(raw)}\0".encode() + raw).hexdigest()
        with patch.object(miri_run, "git_read", side_effect=[commit.encode(), tree.encode(), raw]):
            self.assertEqual(miri_run.checkout_evidence(Path("."), commit), {
                "checkout_sha": commit, "event_checkout_sha": commit, "checkout_tree": tree,
                "checkout_parents": [BASE, head]})
        for event_sha, reported_tree, body in ((head, tree, raw), (commit, head, raw), (commit, tree, raw + b"x")):
            with patch.object(miri_run, "git_read", side_effect=[commit.encode(), reported_tree.encode(), body]):
                with self.assertRaises(RunnerError):
                    miri_run.checkout_evidence(Path("."), event_sha)

    def test_variable_completion_normalizes_the_captured_pre_marker(self):
        launch = {"observed": True}
        argument = b"synthetic-name"
        output = {"stderr": b"IRONAFS_STAGE_A_MIRI_PRE|variable|aarch64|linux|"
                            + argument.hex().encode("ascii") + b"\n"}
        completed = miri_run.observed_variable_completion(launch, output, "absent", 0)
        self.assertEqual(completed["exit_status"], 0)
        self.assertEqual(completed["pre_operation"], {
            "argument_sha256": miri_run.sha256(argument).hexdigest(),
            "architecture": "aarch64", "operation": "variable", "os": "linux",
        })
        with self.assertRaises(ValueError):
            miri_run.observed_variable_completion(launch, output, "absent", 1)

    def test_native_control_without_trusted_launch_cannot_be_credited(self):
        selected = {"selector": "service-variable", "target": "aarch64-unknown-linux-gnu"}
        with patch.object(miri_run, "verify_snapshot"), \
                patch.object(miri_run, "bounded_capture_split", return_value=(0, {"exit": "completed"})):
            with self.assertRaisesRegex(RunnerError, "lacks a complete launch handoff"):
                miri_run.capture_variable([], Path("."), {}, "pinned", selected, "native-omitted", {})

    def test_variable_launch_rejects_changes_before_process_submission(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rows = freeze("credential-variable", "0123456789" * 2, root / "custody", root / "selected")
            selected = checked_selection(root / "selected" / rows[0]["target"] / "reachable.json")
            argument = selected["argument"]
            marker = selected["admitted_marker"]
            role = "interpreted"
            context = {"toolchain_manifest_sha256": "a" * 64}
            command = ["/home/runner/.cargo/bin/cargo", *miri_run.MIRI_COMMAND[1:], selected["target"]]
            with patch.dict(os.environ, {"HOME": "/home/runner"}, clear=True), \
                    patch.object(miri_run, "checked_launch_environment", return_value=(command[0], "")), \
                    patch.object(miri_run, "checked_toolchain_manifest", return_value="a" * 64):
                environment = selected_environment(selected, True, marker)
                receipt = miri_run.checked_variable_launch(command, root, environment, root, selected, role, context)
                self.assertEqual(receipt["input"], {"present": True,
                                                     "marker_sha256": miri_run.sha256(marker.encode()).hexdigest()})
                wrong_name = {key: value for key, value in environment.items() if key != argument}
                wrong_name[argument + "_OTHER"] = marker
                for changed_command, changed_environment in (
                        (command, dict(environment, **{argument: "stage-a-fixture:" + "f" * 64})),
                        (command, wrong_name), (command, dict(environment, MIRIFLAGS="unexpected-test-setting")),
                        (command + ["--no-default-features"], environment)):
                    with self.subTest(command=changed_command), self.assertRaises(RunnerError):
                        miri_run.checked_variable_launch(changed_command, root, changed_environment, root,
                                                         selected, role, context)
                for receive in (bounded_capture, bounded_capture_split):
                    with (patch.object(subprocess, "Popen") as popen,
                          self.assertRaisesRegex(RunnerError, "variable handoff differs")):
                        receive(command, root, wrong_name, 5, 4096, observe_launch=lambda argv, cwd, env:
                                miri_run.checked_variable_launch(argv, cwd, env, root, selected, role, context))
                    popen.assert_not_called()
                with patch.object(miri_run, "checked_toolchain_manifest", return_value="b" * 64):
                    with self.assertRaisesRegex(RunnerError, "differs from installed toolchain"):
                        miri_run.checked_variable_launch(command, root, environment, root, selected, role, context)

    def test_interpreted_pipe_preserves_marker_order_without_a_scheduling_gap(self):
        selected = {"selector": "credential-file", "target": "x86_64-unknown-linux-gnu",
                    "argument": "/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input"}
        pre = ("IRONAFS_STAGE_A_MIRI_PRE|file|x86_64|linux|"
               + selected["argument"].encode("ascii").hex()).encode("ascii")
        prefix = b"test zzz_stage_a_miri::zzz_measure ... "
        before = b"test alpha ... ok\ntest beta ... ok\n"
        after = b"ok\ntest result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
        merged = before + prefix + pre + b"\nIRONAFS_STAGE_A_MIRI_POST|absent\n" + after
        program = ("import os; os.write(1, " + repr(before + prefix) + "); os.write(2, "
                   + repr(pre + b"\nIRONAFS_STAGE_A_MIRI_POST|absent\n") + "); os.write(1, "
                   + repr(after) + ")")
        with tempfile.TemporaryDirectory() as temp:
            for _ in range(20):
                status, output = bounded_capture([sys.executable, "-c", program], temp,
                                                 os.environ.copy(), 5, 4096)
                self.assertEqual(status, 0)
                self.assertEqual(output, merged)
                normalized = ordered_trial_output(output, selected, status)
                self.assertEqual(normalized["pre_stdout_offset"], len(before + prefix))
                self.assertEqual(normalized["stdout"], before + prefix + after)
        for changed in (merged.replace(prefix + pre, pre + prefix),
                        merged.replace(b"POST|absent", b"OTHER|absent"),
                        merged + b"IRONAFS_STAGE_A_MIRI_POST|absent\n",
                        merged + b"warning: late diagnostic\n"):
            with self.assertRaises(RunnerError):
                ordered_trial_output(changed, selected, 0)
        aborted = before + prefix + pre + b"\nerror: unsupported operation\n"
        normalized = ordered_trial_output(aborted, selected, 1)
        self.assertEqual(normalized["stdout"], before + prefix)
        self.assertEqual(normalized["stderr"], pre + b"\nerror: unsupported operation\n")
        self.assertIsNone(normalized["post_stdout_offset"])
        with self.assertRaises(RunnerError):
            ordered_trial_output(aborted + b"test result: ok. 3 passed\n", selected, 1)
        with self.assertRaises(RunnerError):
            ordered_trial_output(merged, selected, 1)

    def test_payload_digest_covers_executed_a1_helpers(self):
        original = Path(__file__).resolve().parents[5]
        with tempfile.TemporaryDirectory() as temp:
            replica = Path(temp).resolve()
            driver = replica / "crates/xtask/tests/fixtures/stage-a"
            shutil.copytree(original / "crates/xtask/tests/fixtures/stage-a", driver)
            workflow = replica / ".github/workflows/stage-a-miri.yml"
            workflow.parent.mkdir(parents=True)
            shutil.copyfile(original / ".github/workflows/stage-a-miri.yml", workflow)
            selection = (driver / "selected/miri/credential-file/x86_64-unknown-linux-gnu/reachable.json")
            before = payload_digest(replica, selection)
            for name in ("fixtures.py", "run.py"):
                helper = driver / name
                saved = helper.read_bytes()
                helper.write_bytes(saved + b"\n# modified helper\n")
                self.assertNotEqual(payload_digest(replica, selection), before)
                helper.write_bytes(saved)
            selection_data = json.loads(selection.read_bytes())
            shape = driver / "miri-shapes" / selection_data["selector"] / (selection_data["target"] + ".json")
            shape.parent.mkdir(parents=True, exist_ok=True)
            shape.write_text(json.dumps({"error": "e", "open_frame": "o", "observe_frame": "v",
                                         "fixture_frame": "f", "site": "s", "terminal": "t"},
                                        sort_keys=True, separators=(",", ":")) + "\n")
            self.assertNotEqual(payload_digest(replica, selection), before)
            variable = driver / "selected/miri/credential-variable/x86_64-unknown-linux-gnu/reachable.json"
            variable_shape = driver / "miri-shapes/credential-variable/x86_64-unknown-linux-gnu.json"
            variable_shape.parent.mkdir(parents=True)
            variable_shape.write_bytes(shape.read_bytes())
            with self.assertRaises(RunnerError):
                payload_digest(replica, variable)

    def test_required_names_are_taken_from_the_pinned_miri_ci_job(self):
        root = Path(__file__).resolve().parents[5]
        data = subprocess.check_output(["/usr/bin/git", "show", f"{miri_run.FIXTURE_SOURCE}:.github/workflows/ci.yml"], cwd=root)
        with tempfile.TemporaryDirectory() as temp:
            fixture = Path(temp)
            path = fixture / ".github/workflows/ci.yml"
            path.parent.mkdir(parents=True)
            path.write_bytes(data)
            names = required_ci_names(fixture)
            path.write_bytes(data + b"\n")
            with self.assertRaises(RunnerError):
                required_ci_names(fixture)
        self.assertEqual(len(names), 24)
        self.assertIn("mem_wipe::tests::wipe_zeroes_every_byte_of_every_length_from_0_to_257", names)

    def test_selected_manifest_is_exact_and_matches_source(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            rows = freeze("credential-file", "0123456789abcdef0123", root / "custody", root / "selection")
            row = rows[0]
            source = root / "selection" / row["target"] / (row["phase"] + ".json")
            self.assertEqual(checked_selection(source)["run"], row["run"])
            forged = json.loads(source.read_bytes())
            forged["source_sha256"] = "0" * 64
            source.write_text(json.dumps(forged, sort_keys=True, separators=(",", ":")) + "\n")
            with self.assertRaises(RunnerError):
                checked_selection(source)

    def test_merge_gate_rejects_parent_or_branch_substitution(self):
        base, head, merge = BASE, "2" * 40, "3" * 40
        event = {"number": 311, "action": "reopened", "repository": {"full_name": "ironafs/ironafs"},
                 "pull_request": {"number": 311,
                                  "draft": True,
                                  "base": {"sha": base, "ref": "main", "repo": {"full_name": "ironafs/ironafs"}},
                                  "head": {"sha": head, "ref": "measure/282-stage-a-miri",
                                           "repo": {"full_name": "ironafs/ironafs"}}}}
        env = {"GITHUB_REPOSITORY": "ironafs/ironafs", "GITHUB_REF": "refs/pull/311/merge",
               "GITHUB_SHA": merge, "GITHUB_EVENT_NAME": "pull_request", "GITHUB_ACTIONS": "true",
               "RUNNER_ENVIRONMENT": "github-hosted", "IRONAFS_STAGE_A_MIRI_HEAD": head,
               "GITHUB_RUN_ATTEMPT": "1",
               "GITHUB_WORKFLOW_REF": "ironafs/ironafs/.github/workflows/stage-a-miri.yml@refs/pull/311/merge"}
        self.assertTrue(check_event(event, env, merge, (base, head)))
        for action in ("synchronize", "opened", "closed"):
            with self.subTest(action=action), self.assertRaises(RunnerError):
                check_event(dict(event, action=action), env, merge, (base, head))
        with self.assertRaises(RunnerError):
            check_event(event, dict(env, GITHUB_RUN_ATTEMPT="2"), merge, (base, head))
        missing_workflow = dict(env)
        del missing_workflow["GITHUB_WORKFLOW_REF"]
        with self.assertRaises(RunnerError):
            check_event(event, missing_workflow, merge, (base, head))
        event["pull_request"]["draft"] = False
        with self.assertRaises(RunnerError):
            check_event(event, env, merge, (base, head))
        event["pull_request"]["draft"] = True
        with self.assertRaises(RunnerError):
            check_event(event, env, merge, (head, base))
        event["pull_request"]["head"]["ref"] = "unapproved-branch"
        with self.assertRaises(RunnerError):
            check_event(event, env, merge, (base, head))

    def test_bounded_capture_rejects_truncation_and_deadline(self):
        ok = bounded_capture([sys.executable, "-c", "print('ok')"], Path.cwd(), {}, 3, 64)
        self.assertEqual(ok, (0, b"ok\n"))
        with self.assertRaises(RunnerError):
            bounded_capture([sys.executable, "-c", "print('x'*100)"], Path.cwd(), {}, 3, 64)
        with self.assertRaises(RunnerError):
            bounded_capture([sys.executable, "-c", "import time; time.sleep(3)"], Path.cwd(), {}, .05, 64)

    def test_split_capture_keeps_fixture_stderr_apart_from_libtest_stdout(self):
        script = ("import sys,time\n"
                  "sys.stdout.write('test zzz_stage_a_miri::zzz_measure ... '); sys.stdout.flush(); time.sleep(.1)\n"
                  "sys.stderr.write('IRONAFS_STAGE_A_MIRI_PRE|file|x86_64|linux|00\\n'); sys.stderr.flush(); time.sleep(.1)\n"
                  "sys.stderr.write('IRONAFS_STAGE_A_MIRI_POST|absent\\n'); sys.stderr.flush(); time.sleep(.1)\n"
                  "sys.stdout.write('ok\\n'); sys.stdout.flush()\n")
        status, output = bounded_capture_split([sys.executable, "-c", script], Path.cwd(), {}, 3, 1024)
        self.assertEqual(status, 0)
        self.assertEqual(output["pre_stdout_offset"], len(b"test zzz_stage_a_miri::zzz_measure ... "))
        self.assertEqual(output["post_stdout_offset"], output["pre_stdout_offset"])
        self.assertFalse(output["ambiguous_order"])
        self.assertEqual(output["stdout"], b"test zzz_stage_a_miri::zzz_measure ... ok\n")

    def test_snapshot_guard_rejects_changes_after_native_controls(self):
        with tempfile.TemporaryDirectory() as temp:
            repo = Path(temp)
            subprocess.run(["/usr/bin/git", "init", "--quiet"], cwd=repo, check=True)
            file = repo / "fixture.txt"
            file.write_text("source\n")
            subprocess.run(["/usr/bin/git", "add", "fixture.txt"], cwd=repo, check=True)
            tree = subprocess.run(["/usr/bin/git", "write-tree"], cwd=repo, check=True,
                                  capture_output=True).stdout.decode().strip()
            verify_snapshot(repo, tree)
            file.write_text("changed\n")
            with self.assertRaises(RunnerError):
                verify_snapshot(repo, tree)
            file.write_text("source\n")
            (repo / "unexpected.txt").write_text("unexpected\n")
            with self.assertRaises(RunnerError):
                verify_snapshot(repo, tree)
            with tempfile.TemporaryDirectory(dir=repo.parent) as home_temp:
                home = Path(home_temp)
                self.assertFalse(home.is_relative_to(repo))
                ignore = home / "ignore"
                ignore.write_text("unexpected.txt\n")
                (home / ".gitconfig").write_text(f"[core]\n  excludesFile = {ignore}\n")
                raw = subprocess.run(["/usr/bin/git", "ls-files", "--others", "--exclude-standard", "-z"],
                                     cwd=repo, env={"HOME": str(home), "PATH": "/usr/bin:/bin"},
                                     capture_output=True, check=True).stdout
                self.assertEqual(raw, b"")
                with patch.dict(os.environ, {"HOME": str(home)}, clear=True):
                    with self.assertRaises(RunnerError):
                        verify_snapshot(repo, tree)

    def test_launch_override_gate_rejects_tool_and_git_substitution(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            home_pin = patch("miri_run.HOSTED_HOME", root)
            home_pin.start()
            self.addCleanup(home_pin.stop)
            bin_dir = root / ".cargo/bin"
            bin_dir.mkdir(parents=True)
            rustup = bin_dir / "rustup"
            rustup.write_bytes(b"rustup stub")
            rustup.chmod(0o755)
            for name in ("cargo", "rustc"):
                (bin_dir / name).symlink_to("rustup")
            env = {"HOME": str(root), "PATH": str(bin_dir) + ":/usr/bin:/bin"}
            self.assertEqual(checked_launch_environment(env), (str(bin_dir / "cargo"), str(bin_dir / "rustc")))
            for layout in ("hardlink", "absolute-symlink", "copy"):
                for name in ("cargo", "rustc"):
                    proxy = bin_dir / name
                    proxy.unlink()
                    if layout == "hardlink":
                        proxy.hardlink_to(rustup)
                    elif layout == "absolute-symlink":
                        proxy.symlink_to(rustup)
                    else:
                        shutil.copyfile(rustup, proxy)
                        proxy.chmod(0o755)
                self.assertEqual(checked_launch_environment(env), (str(bin_dir / "cargo"), str(bin_dir / "rustc")))
            for name, value in (("RUSTC_WRAPPER", "/tmp/wrapper"), ("RUSTFLAGS", "--cfg injected"),
                                ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER", "/tmp/runner"),
                                ("GIT_INDEX_FILE", "/tmp/index"), ("LD_PRELOAD", "/tmp/loader"),
                                ("LD_LIBRARY_PATH", "/tmp/libraries"), ("MIRI", "/tmp/miri"),
                                ("MIRI_SYSROOT", "/tmp/sysroot")):
                with self.assertRaises(RunnerError, msg=name):
                    checked_launch_environment(env | {name: value})
            with self.assertRaises(RunnerError):
                checked_launch_environment(env | {"PATH": ":" + env["PATH"]})

    def test_launch_gate_rejects_tar_linker_and_home_overrides(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            bin_dir = root / ".cargo/bin"
            bin_dir.mkdir(parents=True)
            rustup = bin_dir / "rustup"
            rustup.write_bytes(b"rustup stub")
            rustup.chmod(0o755)
            for name in ("cargo", "rustc"):
                (bin_dir / name).symlink_to("rustup")
            env = {"HOME": str(root), "PATH": str(bin_dir) + ":/usr/bin:/bin"}
            with patch("miri_run.HOSTED_HOME", root, create=True):
                self.assertEqual(checked_launch_environment(env),
                                 (str(bin_dir / "cargo"), str(bin_dir / "rustc")))
                for name, value in (("TAR_OPTIONS", "--checkpoint-action=exec=/bin/true"),
                                    ("RUSTUP_HOME", str(root / "alternate-rustup")),
                                    ("GCC_EXEC_PREFIX", str(root / "fake-gcc")),
                                    ("COMPILER_PATH", str(root / "fake-gcc")),
                                    ("LIBRARY_PATH", str(root / "fake-gcc"))):
                    with self.assertRaises(RunnerError, msg=name):
                        checked_launch_environment(env | {"CARGO_HOME": str(root / ".cargo"), name: value})
                alternate = root / "alternate-home"
                alternate_bin = alternate / ".cargo/bin"
                alternate_bin.mkdir(parents=True)
                (alternate_bin / "rustup").hardlink_to(rustup)
                for name in ("cargo", "rustc"):
                    (alternate_bin / name).symlink_to("rustup")
                alternate_env = {"HOME": str(alternate),
                                 "PATH": str(alternate_bin) + ":/usr/bin:/bin"}
                with patch("miri_run.HOSTED_HOME", alternate):
                    self.assertEqual(checked_launch_environment(alternate_env),
                                     (str(alternate_bin / "cargo"), str(alternate_bin / "rustc")))
                with self.assertRaises(RunnerError):
                    checked_launch_environment(alternate_env)
                fake = root / "fake-bin"
                fake.mkdir()
                (fake / "cc").write_text("#!/bin/sh\nexit 0\n")
                (fake / "cc").chmod(0o755)
                with self.assertRaises(RunnerError):
                    checked_launch_environment(env | {"PATH": str(fake) + ":" + env["PATH"]})
                (fake / "cc").unlink()
                (fake / "ld").write_text("#!/bin/sh\nexit 0\n")
                (fake / "ld").chmod(0o755)
                with self.assertRaises(RunnerError):
                    checked_launch_environment(env | {"PATH": str(fake) + ":" + env["PATH"]})

    def test_install_script_rejects_toolchain_and_compiler_overrides_before_rustup(self):
        workflow = Path(__file__).with_name("miri-measurement.yml").read_text(encoding="ascii")
        block = workflow.split("      - name: Install the pinned nightly with Miri\n", 1)[1]
        block = block.split("      - name: Run reviewed selector and matched baseline\n", 1)[0]
        script = "\n".join(line[10:] for line in block.splitlines() if line.startswith("          "))
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            bin_dir = root / ".cargo/bin"
            bin_dir.mkdir(parents=True)
            marker = root / "rustup-ran"
            rustup = bin_dir / "rustup"
            rustup.write_text("#!/usr/bin/python3\nfrom pathlib import Path\n"
                              f"Path({str(marker)!r}).write_text('ran')\n")
            rustup.chmod(0o755)
            cargo = bin_dir / "cargo"
            cargo.write_text("#!/bin/sh\nexit 0\n")
            cargo.chmod(0o755)
            env = {"HOME": str(root), "CARGO_HOME": str(root / ".cargo"),
                   "RUSTUP_HOME": str(root / ".rustup"), "PATH": "/usr/bin:/bin"}
            clean = subprocess.run(["/bin/bash", "--noprofile", "--norc", "-e", "-c", script],
                                   env=env, capture_output=True)
            self.assertEqual(clean.returncode, 0, clean.stderr)
            self.assertTrue(marker.exists())
            marker.unlink()
            for name, value in (("RUSTUP_DIST_SERVER", "/tmp/unapproved-rustup"),
                                ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", "/tmp/unapproved-linker"),
                                ("GCC_EXEC_PREFIX", "/tmp/unapproved-gcc")):
                altered = subprocess.run(["/bin/bash", "--noprofile", "--norc", "-e", "-c", script],
                                         env=env | {name: value}, capture_output=True)
                self.assertNotEqual(altered.returncode, 0, name)
                self.assertFalse(marker.exists(), name)

    def test_interpreted_command_rechecks_snapshot_after_child_exits(self):
        with tempfile.TemporaryDirectory() as temp:
            repo = Path(temp)
            subprocess.run(["/usr/bin/git", "init", "--quiet"], cwd=repo, check=True)
            tracked = repo / "fixture.txt"
            tracked.write_text("source\n")
            subprocess.run(["/usr/bin/git", "add", "fixture.txt"], cwd=repo, check=True)
            tree = subprocess.run(["/usr/bin/git", "write-tree"], cwd=repo, check=True,
                                  capture_output=True).stdout.decode().strip()
            clean = [sys.executable, "-c", "print('complete')"]
            status, output = miri_run.checked_trial_command(clean, repo, os.environ.copy(), tree)
            self.assertEqual((status, output), (0, b"complete\n"))
            mutate = [sys.executable, "-c", "from pathlib import Path; Path('fixture.txt').write_text('changed\\n')"]
            with self.assertRaises(RunnerError):
                miri_run.checked_trial_command(mutate, repo, os.environ.copy(), tree)

    def test_installed_manifest_is_validated_and_hashed_as_installed(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            manifest = (root / "toolchains/nightly-2026-11-01-x86_64-unknown-linux-gnu"
                        / "lib/rustlib/multirust-channel-manifest.toml")
            manifest.parent.mkdir(parents=True)
            raw = (b'manifest-version = "2"\ndate = "2026-11-01"\n'
                   b'[pkg.rustc]\nversion = "1.101.0-nightly (f9ceb4a4d 2026-10-31)"\n'
                   b'[pkg.miri-preview]\nversion = "0.1.0-nightly"\n'
                   + b"# published component row\n" * 16000)
            manifest.write_bytes(raw)
            self.assertEqual(checked_toolchain_manifest({"HOME": temp, "RUSTUP_HOME": temp}),
                             __import__("hashlib").sha256(raw).hexdigest())
            manifest.write_bytes(raw.replace(b"2026-11-01", b"2026-11-02", 1))
            with self.assertRaises(RunnerError):
                checked_toolchain_manifest({"HOME": temp, "RUSTUP_HOME": temp})

    def test_cargo_configuration_requires_unmodified_host_ancestors(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            cargo_home = root / "cargo-home"
            cargo_home.mkdir()
            workspace = root / "scratch/workspace"
            checked_cargo_configuration(cargo_home, workspace)
            (cargo_home / "config.toml").write_text("[build]\nrustc-wrapper = '/tmp/wrapper'\n")
            with self.assertRaises(RunnerError):
                checked_cargo_configuration(cargo_home, workspace)
            (cargo_home / "config.toml").unlink()
            (root / ".cargo").mkdir()
            (root / ".cargo/config.toml").write_text("[build]\nrustflags = '--cfg injected'\n")
            with self.assertRaises(RunnerError):
                checked_cargo_configuration(cargo_home, workspace)

    def test_variable_admission_rejects_preexisting_target(self):
        selected = {"selector": "credential-variable", "argument": "IRONAFS_STAGE_A_MIRI_TEST_CREDENTIAL_VARIABLE"}
        previous = os.environ.get(selected["argument"])
        try:
            os.environ[selected["argument"]] = "unexpected"
            with self.assertRaises(RunnerError):
                selected_environment(selected, False)
            with self.assertRaises(RunnerError):
                selected_environment(selected, True, "stage-a-fixture:" + "a" * 64)
        finally:
            if previous is None:
                os.environ.pop(selected["argument"], None)
            else:
                os.environ[selected["argument"]] = previous

    def test_file_admission_rejects_dangling_parent_symlink(self):
        with tempfile.TemporaryDirectory() as temp:
            parent = Path(temp) / "link"
            parent.symlink_to(Path(temp) / "missing")
            selected = {"selector": "credential-file", "argument": str(parent / "input")}
            for present in (False, True):
                with self.assertRaises(RunnerError):
                    file_selection(selected, present, "stage-a-fixture:" + "a" * 64)

    def test_file_admission_cleans_a_failed_readback(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "new" / "input"
            selected = {"selector": "credential-file", "argument": str(path)}
            with patch("miri_run.small_regular_file", side_effect=RunnerError("readback failed")):
                with self.assertRaises(RunnerError):
                    file_selection(selected, True, "stage-a-fixture:" + "a" * 64)
            self.assertFalse(path.exists())
            self.assertFalse(path.parent.exists())

    def test_native_control_requires_named_test_and_bound_argument(self):
        argument = b"/tmp/ironafs-stage-a-miri-0123456789abcdef0123/input"
        pre = b"IRONAFS_STAGE_A_MIRI_PRE|file|x86_64|linux|" + argument.hex().encode() + b"\n"
        mark = b"stage-a-fixture:" + b"a" * 64
        prefix = b"test zzz_stage_a_miri::zzz_measure ... "
        out = {"stdout": prefix + b"ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 103 filtered out\n",
               "stderr": pre + b"IRONAFS_STAGE_A_MIRI_POST|candidate:" + mark.hex().encode() + b"\n",
               "pre_stdout_offset": len(prefix), "post_stdout_offset": len(prefix), "ambiguous_order": False}
        self.assertEqual(parse_native(out, argument, "file", 0), mark)
        self.assertEqual(parse_native({**out, "pre_stdout_offset": len(out["stdout"]),
                                       "post_stdout_offset": len(out["stdout"]),
                                       "ambiguous_order": True}, argument, "file", 0), mark)
        for bad in ({**out, "stderr": out["stderr"].replace(argument.hex().encode(), b"00")},
                    {**out, "stdout": out["stdout"].replace(b"zzz_stage_a_miri::zzz_measure", b"other_test")},
                    {**out, "stdout": out["stdout"].replace(b"1 passed", b"0 passed")},
                    {**out, "stderr": out["stderr"].replace(b"PRE", b"OTHER")}):
            with self.assertRaises(RunnerError):
                parse_native(bad, argument, "file", 0)


if __name__ == "__main__":
    unittest.main()
