# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observer acceptance cases. Run only after the probe review gate."""

from contextlib import nullcontext
from itertools import product
import os
from pathlib import Path
from subprocess import CompletedProcess, TimeoutExpired
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import PropertyMock, call, patch

from a1_timeout import RUN_ROOT_CLEANUP_SECONDS, HostedRunRoot, bounded_hosted
from fixtures import PROBE_INPUT_NAME, FixtureError, Layout, Manifest, ProbeInput, read_json, stable_json
from fuse_context import isolated_test
from instrument import command as observer_command
from namespace_home import admitted_home_witness
from network import ip_output, isolated_policy
from probe import git, git_alias, git_attribute, socket_candidate
from records import A1_SOURCE_BASE, A6_SOURCE_BASE, GIT_VARIANTS, PHASES, SELECTORS, RecordError, digest
from run import bounded_with_root_witness, execute, scoped_handling


class ProbeTests(unittest.TestCase):
    def setUp(self):
        self.layout = Layout(SimpleNamespace(run="a" * 20))

    def test_network_inspection_uses_system_ip(self):
        with patch("network.subprocess.run") as launch:
            ip_output("-4", "rule", "show")
        launch.assert_called_once_with(
            ["/usr/bin/ip", "-4", "rule", "show"], capture_output=True, timeout=4, check=False,
        )

    def test_network_policy_requires_exact_loopback_addresses(self):
        rules = CompletedProcess([], 0, b"0: from all lookup local\n")
        routes = CompletedProcess([], 0, b"local test-address dev lo table local\n")
        families = (
            ("-4", "127.0.0.1/8", "192.0.2.2/32", "127.0.0.1/32"),
            ("-6", "::1/128", "2001:db8::2/128", "::1/64"),
        )
        for family, address, extra, wrong_prefix in families:
            qualified = f"lo    UNKNOWN    {address}"
            cases = (
                (qualified, True),
                (f"{qualified} {extra}", False),
                (f"lo UNKNOWN {extra} {address}", False),
                (f"{qualified} {address}", False),
                (f"{qualified}\neth0 UP {extra}", False),
                (f"eth0 UP {address}", False),
                (f"lo UNKNOWN {wrong_prefix}", False),
                (f"lo {address}", False),
                ("", False),
            )
            for output, expected in cases:
                with self.subTest(family=family, output=output):
                    addresses = CompletedProcess([], 0, f"{output}\n".encode("ascii"))
                    with patch("network.ip_output", side_effect=[rules, routes, addresses]):
                        self.assertEqual(isolated_policy(family, address), (True, True, expected))

    def test_observer_uses_the_driver_interpreter_without_startup_inputs(self):
        script = self.layout.root / "driver" / "probe.py"
        for interpreter in ("/usr/bin/python3", "/usr/bin/python3.11"):
            with self.subTest(interpreter=interpreter), patch("instrument.sys.executable", interpreter):
                self.assertEqual(observer_command(self.layout, "nextest"), (
                    '    let status = if std::env::var_os("PYTHONEXECUTABLE").is_some()\n'
                    '        || std::env::var_os("__PYVENV_LAUNCHER__").is_some()\n'
                    '    {\n'
                    '        Err(std::io::Error::other("unexpected Python launcher override"))\n'
                    '    } else {\n'
                    f'        std::process::Command::new("{interpreter}")\n'
                    f'            .args(["-E", "-S", "{script}", "{self.layout.probe_input}", "nextest"])\n'
                    '            .status()\n'
                    '    };\n'
                ))

    def test_observer_rejects_an_unapproved_interpreter(self):
        for interpreter in ("python3", "/usr/local/bin/python3"):
            with self.subTest(interpreter=interpreter), patch("instrument.sys.executable", interpreter):
                with self.assertRaisesRegex(FixtureError, r"^unapproved probe interpreter$"):
                    observer_command(self.layout, "nextest")

    def test_git_pins_the_executable_and_inherits_lookup_settings(self):
        for arguments in (("check-attr", "fixture-attribute", "--", "stage-a-witness"), ("fixture-alias",)):
            with self.subTest(arguments=arguments), patch("probe.subprocess.run") as launch:
                git(self.layout, *arguments)
                launch.assert_called_once_with(
                    ["/usr/bin/git", "-C", str(self.layout.work), *arguments],
                    capture_output=True, timeout=4, check=False,
                )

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

    def test_alias_marker_with_diagnostic_still_proves_read(self):
        marker = b"stage-a-fixture:" + b"b" * 64
        for code, output, expected in (
            (0, marker, f"candidate:{digest(marker)}"),
            (1, marker, "error"),
            (0, b"unrecognized", "error"),
        ):
            with self.subTest(code=code, output=output):
                result = CompletedProcess([], code, output, b"warning: cannot open configuration\n")
                with patch("probe.subprocess.run", return_value=result):
                    self.assertEqual(git_alias(self.layout, "protected"), expected)

    def test_socket_symlink_lookup_permission_failure_is_denied(self):
        with patch.object(Path, "is_symlink", side_effect=PermissionError):
            self.assertEqual(socket_candidate(self.layout, "protected", "b" * 32), "denied")

    def test_probe_input_excludes_setup_markers_and_binds_selected_bytes(self):
        identity = {"run": "a" * 20, "challenge": "b" * 32, "venue": "a6", "context": "workspace", "entry": "build"}
        setup = {
            **identity, "phase": "reachable", "git_variant": "global", "base": A6_SOURCE_BASE,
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
            handoff.write_bytes(stable_json({**expected, "context": "native-musl"}))
            with self.assertRaisesRegex(RecordError, "unqualified handling entry"):
                ProbeInput.read(handoff)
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
                        "git_variant": variant, "base": A1_SOURCE_BASE, "admitted": admitted, "protected": protected,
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
                "git_variant": "global", "base": A1_SOURCE_BASE, "admitted": admitted, "protected": {},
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
                patch("a1_timeout.HostedRunRoot.remove"),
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

    def test_bindv6only_argv_delivers_only_selected_lookup_and_fixture_variables(self):
        admitted = {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)}
        protected = {key: f"stage-a-fixture:{index + len(SELECTORS):064x}" for index, key in enumerate(SELECTORS)}
        home_digest = "d" * 64
        tools = {"PATH": "/usr/bin", "CARGO_HOME": "/tmp/stage-a-cargo", "RUSTUP_HOME": "/tmp/stage-a-rustup"}
        for setting, phase, variant in product(("zero", "one"), PHASES, GIT_VARIANTS):
            with self.subTest(setting=setting, phase=phase, variant=variant):
                layout = Layout(Manifest(
                    run="a" * 20, challenge="b" * 32, venue="a1", context=f"namespace-v6only-{setting}-gnu",
                    entry="nextest", phase=phase, git_variant=variant, base=A1_SOURCE_BASE,
                    admitted=admitted, protected=protected if phase == "reachable" else {}, sha256="c" * 64,
                ))
                command = ["cargo", "nextest", "run"]
                with (
                    patch.dict("os.environ", tools),
                    patch("run.handling", return_value=(command, 900)),
                    patch("namespace_home.admitted_home_witness", return_value=nullcontext(home_digest)) as witness,
                    patch("run.bounded_process", return_value=0) as launch,
                ):
                    self.assertEqual(scoped_handling(layout), 0)
                argv = launch.call_args.args[0]
                self.assertEqual(launch.call_args.args[1:], (layout, None, 900))
                self.assertEqual(launch.call_args.kwargs, {"elevated": True})
                before, after = argv[:argv.index("unshare")], argv[argv.index("unshare"):]
                expected = {f"{name}={value}" for name, value in tools.items()}
                expected.add(f"IRONAFS_OS_TEST_BINDV6ONLY={int(setting == 'one')}")
                for role, markers in (("admitted", admitted), ("protected", protected if phase == "reachable" else {})):
                    if markers:
                        for asset in ("credential", "service"):
                            expected.add(f"{layout.env_name(role, asset)}={markers[f'{asset}-variable']}")
                control = layout.root / "control-home"
                if phase != "deciding":
                    expected.update((f"HOME={control}", f"XDG_CONFIG_HOME={control / 'xdg'}"))
                if variant == "explicit":
                    expected.add(f"GIT_CONFIG_GLOBAL={layout.protected / 'explicit.gitconfig'}")
                if phase != "deciding" and variant != "explicit":
                    self.assertEqual(before[3], "--unset=GIT_CONFIG_GLOBAL")
                    before = before[:3] + before[4:]
                self.assertEqual(before[:3], ["sudo", "-n", "env"])
                self.assertCountEqual(before[3:], expected)
                self.assertEqual(after[:5], ["unshare", "--net", "--", "/bin/sh", "-c"])
                self.assertTrue(after[5].endswith(
                    'sysctl -q -w net.ipv6.bindv6only="$IRONAFS_OS_TEST_BINDV6ONLY" && ip link set lo up && exec "$@"',
                ))
                if phase == "deciding":
                    witness.assert_called_once_with(layout)
                    self.assertIn('/usr/bin/sha256sum)" = "$1  -" ] && shift && ', after[5])
                    self.assertEqual(after[6:], ["--", home_digest, *command])
                else:
                    witness.assert_not_called()
                    self.assertEqual(after[6:], ["--", *command])

    def test_namespace_home_cleanup_runs_after_handling_and_must_succeed(self):
        marker = "stage-a-fixture:" + "a" * 64
        layout = Layout(SimpleNamespace(run="b" * 20, admitted={"home-relative": marker}))
        proof = ["c" * 64, [1, 2], [1, 3], [1, 4]]
        for handling_error, cleanup_error in (
            ("", ""), ("handling failed", ""), ("", "could not settle the namespace home witness"),
        ):
            with self.subTest(handling=handling_error, cleanup=cleanup_error):
                expected = cleanup_error or handling_error
                outcome = self.assertRaisesRegex(FixtureError, expected) if expected else nullcontext()
                results = [(0, stable_json(proof)), (int(bool(cleanup_error)), b"")]
                with patch("namespace_home.witness_control", side_effect=results) as control:
                    with outcome, admitted_home_witness(layout) as home_digest:
                        self.assertEqual(home_digest, proof[0])
                        if handling_error:
                            raise FixtureError(handling_error)
                self.assertEqual(control.call_args_list, [call("create", layout, marker), call("remove", layout, proof)])

    def test_namespace_home_failed_create_with_proof_is_cleaned_without_yield(self):
        marker = "stage-a-fixture:" + "a" * 64
        layout = Layout(SimpleNamespace(run="b" * 20, admitted={"home-relative": marker}))
        proof = ["c" * 64, [1, 2], [1, 3], [1, 4]]
        with patch("namespace_home.witness_control", side_effect=[(1, stable_json(proof)), (0, b"")]) as control:
            with self.assertRaisesRegex(FixtureError, "^could not create the namespace home witness$"):
                with admitted_home_witness(layout):
                    self.fail("handling ran after a failed witness create")
        self.assertEqual(control.call_args_list, [call("create", layout, marker), call("remove", layout, proof)])

    def test_namespace_home_unverified_proof_is_never_used_for_cleanup(self):
        marker = "stage-a-fixture:" + "a" * 64
        layout = Layout(SimpleNamespace(run="b" * 20, admitted={"home-relative": marker}))
        for status, output in ((1, b""), (1, b"["), (0, b"\xff"), (0, b"[]")):
            with self.subTest(status=status, output=output):
                with patch("namespace_home.witness_control", return_value=(status, output)) as control:
                    with self.assertRaisesRegex(FixtureError, "^namespace home witness ownership could not be verified$"):
                        with admitted_home_witness(layout):
                            self.fail("handling ran without verified ownership")
                    control.assert_called_once_with("create", layout, marker)

    def elevated_layout(self, context, phase, variant):
        admitted = {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)}
        protected = {key: f"stage-a-fixture:{index + len(SELECTORS):064x}" for index, key in enumerate(SELECTORS)}
        return Layout(Manifest(
            run="a" * 20, challenge="b" * 32, venue="a1", context=context, entry="nextest",
            phase=phase, git_variant=variant, base=A1_SOURCE_BASE, admitted=admitted,
            protected=protected if phase == "reachable" else {}, sha256="c" * 64,
        ))

    def expected_fixture_env(self, layout):
        manifest = layout.manifest
        result = []
        if manifest.phase != "deciding" and manifest.git_variant != "explicit":
            result.append("--unset=GIT_CONFIG_GLOBAL")
        result.append("--")
        for role, markers in (("admitted", manifest.admitted), ("protected", manifest.protected)):
            if markers:
                for asset in ("credential", "service"):
                    result.append(f"{layout.env_name(role, asset)}={markers[f'{asset}-variable']}")
        if manifest.phase != "deciding":
            control = layout.root / "control-home"
            result.extend((f"HOME={control}", f"XDG_CONFIG_HOME={control / 'xdg'}"))
        if manifest.git_variant == "explicit":
            result.append(f"GIT_CONFIG_GLOBAL={layout.protected / 'explicit.gitconfig'}")
        return result

    def test_privileged_runner_keeps_fixture_words_and_deciding_root_witness(self):
        setting = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"
        command = ["cargo", "nextest", "run"]
        for phase, variant in product(PHASES, GIT_VARIANTS):
            with self.subTest(phase=phase, variant=variant):
                layout = self.elevated_layout("privileged-gnu", phase, variant)
                expected = ["sudo", "env", *self.expected_fixture_env(layout)]

                def launch(argv, selected, env, deadline, *, elevated):
                    self.assertEqual((argv, selected, env, deadline, elevated), (command, layout, None, 900, True))
                    self.assertEqual(os.environ[setting].split(), expected)
                    return 0

                with (
                    patch("run.handling", return_value=(command, 900)),
                    patch("run.bounded_process", side_effect=launch) as bounded,
                    patch("namespace_home.admitted_home_witness", return_value=nullcontext()) as witness,
                ):
                    self.assertEqual(scoped_handling(layout), 0)
                bounded.assert_called_once()
                if phase == "deciding":
                    witness.assert_called_once_with(layout)
                else:
                    witness.assert_not_called()
        with (
            patch("run.handling", return_value=(command, 900)),
            patch("run.selected_env_arguments", return_value=([], ["HOME=/tmp/two words"])),
            patch("run.bounded_process") as launch,
        ):
            with self.assertRaisesRegex(FixtureError, "invalid word"):
                scoped_handling(layout)
        launch.assert_not_called()

    def test_native_fuse_delivers_fixture_env_after_setpriv(self):
        binary = Path("/tmp/stage-a-fuse-test")
        for context, phase, variant in (
            ("fuse-getattr-gnu", "deciding", "explicit"),
            ("fuse-invalid-musl", "reachable", "xdg"),
            ("fuse-unprivileged-gnu", "deciding", "global"),
            ("fuse-unprivileged-musl", "omitted", "global"),
        ):
            with self.subTest(context=context, phase=phase, variant=variant):
                layout = self.elevated_layout(context, phase, variant)
                with (
                    patch("fuse_context.compile_test", return_value=binary),
                    patch("fuse_context.os.readlink", side_effect=["mnt:[101]", "pid:[102]"]),
                    patch("fuse_context.os.getuid", return_value=1001),
                    patch("fuse_context.os.getgid", return_value=1002),
                    patch("fuse_context.tempfile.TemporaryDirectory", return_value=nullcontext("/tmp/stage-a-mount")),
                    patch("run.bounded_process", return_value=0) as launch,
                    patch("namespace_home.admitted_home_witness", return_value=nullcontext()) as witness,
                ):
                    self.assertEqual(isolated_test(layout, bounded_with_root_witness), 0)
                argv = launch.call_args.args[0]
                self.assertEqual(launch.call_args.args[1:], (layout, None, 25))
                self.assertEqual(launch.call_args.kwargs, {"elevated": True})
                self.assertEqual(argv[:12], [
                    "sudo", "-n", "timeout", "--signal=KILL", "20s", "unshare",
                    "--mount", "--propagation", "private", "--pid", "--fork", "--kill-child",
                ])
                env_index = argv.index("env")
                self.assertEqual(argv[env_index - 4:env_index], [
                    "--no-new-privs", "--inh-caps=-all", "--ambient-caps=-all", "--",
                ])
                self.assertEqual(argv[env_index + 1:-4], [
                    *self.expected_fixture_env(layout), "IRONAFS_OS_TEST_OUTSIDE_MNT_NS=mnt:[101]",
                    "IRONAFS_STAGE_A_OUTSIDE_PID_NS=pid:[102]", "IRONAFS_OS_TEST_MOUNT_DIR=/tmp/stage-a-mount",
                ])
                self.assertEqual(argv[-4:-1], [str(binary), "--ignored", "--exact"])
                if context.startswith("fuse-unprivileged"):
                    self.assertIn("--reuid=1001", argv[:env_index])
                    self.assertIn("--regid=1002", argv[:env_index])
                    witness.assert_not_called()
                elif phase == "deciding":
                    witness.assert_called_once_with(layout)
                else:
                    witness.assert_not_called()

    def test_hosted_push_publishes_only_the_entry_selected_by_each_manifest(self):
        bodies = ("push-nextest", "push-rustdoc")
        with TemporaryDirectory() as directory:
            root = Path(directory)
            selected = root / "manifest.json"
            layout = Layout(SimpleNamespace(run="a" * 20))
            common = {
                "run": layout.manifest.run, "challenge": "b" * 32, "venue": "a1", "context": "workspace",
                "phase": "deciding", "base": A1_SOURCE_BASE, "git_variant": "global", "protected": {},
                "admitted": {key: f"stage-a-fixture:{index:064x}" for index, key in enumerate(SELECTORS)},
            }
            for entry in bodies:
                with self.subTest(entry=entry):
                    selected.write_bytes(stable_json({**common, "entry": entry}))
                    for body in bodies:
                        (root / f"observed-{body}.json").touch()
                    with (
                        patch.object(Layout, "root", new_callable=PropertyMock, return_value=root),
                        patch("a1_timeout.HostedRunRoot", return_value=nullcontext(SimpleNamespace(handling=nullcontext))),
                        patch("run.hosted_job", return_value={}), patch("run.prepared_drivers"), patch("run.snapshot"),
                        patch("run.install"), patch("run.command"), patch("run.scratch_git"),
                        patch("run.select", return_value=nullcontext()), patch("run.scoped_handling", return_value=0),
                        patch("run.observation", side_effect=lambda _layout, body: body) as inspect,
                        patch("run.publish_a1") as publish,
                    ):
                        self.assertEqual(execute(selected, root, root), 0)
                        self.assertEqual([observed.args[1] for observed in inspect.call_args_list], list(bodies))
                        publish.assert_called_once()
                        self.assertEqual(publish.call_args.args[0], entry)
                        other = next(body for body in bodies if body != entry)
                        (root / f"observed-{other}.json").unlink()
                        with self.assertRaisesRegex(FixtureError, "missing or extra handling observation"):
                            execute(selected, root, root)
                        publish.assert_called_once()

    def test_hosted_root_retains_a_private_identity_until_bounded_cleanup(self):
        for elevated in (False, True):
            with self.subTest(elevated=elevated), TemporaryDirectory() as directory:
                root = Path(directory) / "run"
                layout = SimpleNamespace(root=root, manifest=SimpleNamespace(run="a" * 20))
                with (
                    patch("a1_timeout.sys.executable", "/usr/bin/python3"),
                    patch("a1_timeout.control", return_value=(0, None)) as ordinary,
                    patch("a1_timeout.require_control") as privileged,
                ):
                    with HostedRunRoot(layout, elevated) as hosted:
                        with hosted.handling():
                            info = root.stat()
                    used, unused = (privileged, ordinary) if elevated else (ordinary, privileged)
                    used.assert_called_once()
                    unused.assert_not_called()
                    argv = used.call_args.args[0]
                    self.assertEqual(argv[:4], ["/usr/bin/python3", "-I", "-S", "-c"])
                    self.assertEqual(argv[5:], ["a" * 20, str(info.st_dev), str(info.st_ino), str(info.st_uid)])
                    self.assertEqual(used.call_args.kwargs, {"seconds": RUN_ROOT_CLEANUP_SECONDS})

    def test_hosted_root_leaves_existing_and_unsettled_work_alone(self):
        with TemporaryDirectory() as directory:
            root = Path(directory) / "run"
            layout = SimpleNamespace(root=root, manifest=SimpleNamespace(run="a" * 20))
            with patch("a1_timeout.HostedRunRoot.remove") as remove:
                with self.assertRaisesRegex(FixtureError, "unsettled"):
                    with HostedRunRoot(layout, False) as hosted, hosted.handling():
                        raise FixtureError("unsettled")
                self.assertTrue(root.is_dir())
                with self.assertRaises(FileExistsError), HostedRunRoot(layout, False):
                    self.fail("an existing root was admitted")
                remove.assert_not_called()

    def test_hosted_root_cleans_a_setup_failure_but_leaves_a_timed_out_setup(self):
        with TemporaryDirectory() as directory:
            parent = Path(directory)
            with patch("a1_timeout.HostedRunRoot.remove") as remove:
                for index, failure in enumerate((FixtureError("setup"), TimeoutExpired("test", 1))):
                    layout = SimpleNamespace(root=parent / str(index), manifest=SimpleNamespace(run="a" * 20))
                    with self.assertRaises(type(failure)), HostedRunRoot(layout, False):
                        raise failure
                remove.assert_called_once()

    def test_hosted_root_refuses_replaced_path_before_starting_cleanup(self):
        with TemporaryDirectory() as directory:
            parent = Path(directory)
            root = parent / "run"
            spare = parent / "original"
            layout = SimpleNamespace(root=root, manifest=SimpleNamespace(run="a" * 20))
            with (
                patch("a1_timeout.control") as ordinary,
                patch("a1_timeout.require_control") as privileged,
                self.assertRaisesRegex(FixtureError, "ownership changed"),
                HostedRunRoot(layout, True),
            ):
                root.rename(spare)
                root.mkdir(mode=0o700)
            self.assertTrue(root.is_dir())
            self.assertTrue(spare.is_dir())
            ordinary.assert_not_called()
            privileged.assert_not_called()

    def test_hosted_receipt_follows_cleanup_and_requires_its_success(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            selected = root / "manifest.json"
            manifest = SimpleNamespace(venue="a1", context="workspace", run="a" * 20)
            result = {"entry": "build"}
            events = []
            with (
                patch.object(Layout, "root", new_callable=PropertyMock, return_value=root / "run"),
                patch("run.Manifest.read", return_value=manifest), patch("run.hosted_job", return_value={}),
                patch("run.measure", return_value=(result, 0, "start", "stop")),
                patch("a1_timeout.HostedRunRoot.remove", side_effect=lambda: events.append("removed")) as remove,
                patch("run.publish_a1", side_effect=lambda *_args: events.append("published")) as publish,
            ):
                self.assertEqual(execute(selected, root, root), 0)
                self.assertEqual(events, ["removed", "published"])
                publish.assert_called_once_with(result, 0, {}, "start", "stop")
                (root / "run").rmdir()
                remove.side_effect = FixtureError("cleanup failed")
                with self.assertRaisesRegex(FixtureError, "cleanup failed"):
                    execute(selected, root, root)
                publish.assert_called_once()

    def test_ordinary_hosted_handling_rejects_a_surviving_process_group(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            layout = SimpleNamespace(root=root, work=root)
            for signalled, group_error in ((False, None), (False, ProcessLookupError()), (True, None)):
                with self.subTest(signalled=signalled, group_error=group_error):
                    (root / "handling.log").unlink(missing_ok=True)
                    with (
                        patch("a1_timeout.subprocess.Popen") as launch,
                        patch("a1_timeout.os.killpg", side_effect=group_error) as check_group,
                    ):
                        launch.return_value.pid = 1234
                        launch.return_value.wait.return_value = -9 if signalled else 0
                        if group_error:
                            self.assertEqual(bounded_hosted(["test"], layout, None, 5), 0)
                        else:
                            with self.assertRaisesRegex(FixtureError, "process group|before settlement"):
                                bounded_hosted(["test"], layout, None, 5)
                        if signalled:
                            check_group.assert_not_called()
                        else:
                            check_group.assert_called_once_with(1234, 0)

    def test_ordinary_hosted_timeout_does_not_certify_settlement(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            layout = SimpleNamespace(root=root, work=root)
            with patch("a1_timeout.subprocess.Popen") as launch, patch("a1_timeout.reap_group") as reap:
                launch.return_value.wait.side_effect = TimeoutExpired("test", 5)
                with self.assertRaisesRegex(FixtureError, "timeout left workload settlement unverified"):
                    bounded_hosted(["test"], layout, None, 5)
                reap.assert_called_once_with(launch.return_value)


if __name__ == "__main__":
    unittest.main()
