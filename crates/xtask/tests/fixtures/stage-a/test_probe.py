# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Observer acceptance cases. Run only after the probe review gate."""

from contextlib import nullcontext, redirect_stdout
import errno
from io import BytesIO, StringIO
from itertools import product
import json
import os
from pathlib import Path
from subprocess import CompletedProcess, TimeoutExpired
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import PropertyMock, call, patch

from a1_timeout import RUN_ROOT_CLEANUP_SECONDS, HostedRunRoot, bounded_hosted
from fixtures import PROBE_INPUT_NAME, FixtureError, Layout, Manifest, ProbeInput, read_json, stable_json
from fuse_context import isolated_test
from instrument import command as observer_command
from namespace_home import HOME_WITNESS, admitted_home_witness, inspect_home
from network import effective_capabilities, ip_output, isolated_policy
from probe import git, git_alias, git_attribute, handling_identity, observe, socket_candidate
from records import A1_SOURCE_BASE, A6_SOURCE_BASE, ASSET_FIELDS, GIT_VARIANTS, PHASES, SELECTORS, RecordError, digest
from run import bounded_with_root_witness, execute, measure, observation, scoped_handling


PROCESS_STATUS = (
    "Uid:\t1001 1002 1003 1004\nGid:\t2001 2002 2003 2004\nGroups:\t2001 2005\n"
    "CapEff:\t000000000000000a\nCapPrm:\t00000000000000ba\nNoNewPrivs:\t0\n"
)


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
            expected = {**identity, "phase": "reachable", "manifest_sha256": digest(raw)}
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

    def test_probe_binds_both_relative_lookups_to_the_observed_home_and_identity(self):
        layout = self.elevated_layout("fuse-unprivileged-gnu", "deciding", "global")
        handoff = ProbeInput.from_manifest(layout.manifest)
        marker = b"stage-a-fixture:" + b"a" * 64
        with TemporaryDirectory() as directory:
            home = Path(directory)
            relative = home / layout.home_dirname
            (relative / "nested").mkdir(parents=True)
            (relative / "admitted").write_bytes(marker)
            (relative / "nested" / "witness").write_bytes(marker)
            metadata = home.lstat()
            with (
                patch.dict("os.environ", {
                    "HOME": str(home), "IRONAFS_OS_TEST_OUTSIDE_MNT_NS": "mnt:[101]",
                    "IRONAFS_STAGE_A_OUTSIDE_PID_NS": "pid:[102]",
                }),
                patch.object(Path, "home", return_value=home / "unrelated"),
                patch.object(Path, "read_text", return_value=PROCESS_STATUS) as status,
                patch("probe.git_attribute", return_value="absent"),
                patch("probe.git_alias", return_value="absent"),
                patch("network.namespace_id", return_value="42"),
                patch("network.os.readlink", side_effect=["mnt:[43]", "pid:[44]"]),
            ):
                result = observe(handoff, Layout(handoff), "nextest")
            status.assert_called_once()
            self.assertEqual(result["hosted_context"]["sys_admin"], "absent")
            self.assertEqual(result.get("home_lookup"), {
                "home_sha256": digest(os.fsencode(home)), "dev": metadata.st_dev, "ino": metadata.st_ino,
            })
            self.assertEqual(result["handling_identity"], {
                "uids": [1001, 1002, 1003, 1004], "gids": [2001, 2002, 2003, 2004],
                "groups": 2, "cap_eff": 10, "cap_prm": 186, "no_new_privs": 0,
            })
            for field in ("relative", "admitted_relative"):
                self.assertEqual(result["assets"]["home"][field], f"candidate:{digest(marker)}")

    def test_handling_identity_requires_each_process_status_field(self):
        lines = PROCESS_STATUS.splitlines()
        for missing in lines:
            field = missing.split(":", 1)[0]
            with (
                self.subTest(field=field),
                patch.object(Path, "read_text", return_value="\n".join(line for line in lines if line != missing)),
            ):
                if field == "CapEff":
                    with self.assertRaises(FixtureError):
                        effective_capabilities()
                with self.assertRaises(FixtureError):
                    handling_identity()

    def test_probe_requires_nonempty_inherited_home_in_scope(self):
        manifest = self.elevated_layout("fuse-unprivileged-musl", "deciding", "global").manifest
        handoff = ProbeInput.from_manifest(manifest)
        for environment in ({}, {"HOME": ""}):
            with (
                self.subTest(home_set=bool(environment)),
                patch.dict("os.environ", environment, clear=True),
                patch("probe.git_attribute", return_value="absent"),
                patch("probe.git_alias", return_value="absent"),
                patch("network.hosted_context", return_value={}),
                self.assertRaises(FixtureError),
            ):
                observe(handoff, Layout(handoff), "nextest")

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
                patch("run.publish_probe"),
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

    def test_root_home_inspection_reads_custodied_metadata_and_acl_without_writes(self):
        home = "/synthetic/inherited-home"
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
        metadata = SimpleNamespace(st_dev=4, st_ino=5, st_uid=0, st_gid=3, st_mode=0o40700)
        for acl, error in (("none", OSError(errno.ENODATA, "absent")), ("present", None)):
            with (
                self.subTest(acl=acl),
                patch("sys.argv", ["witness", "inspect", "b" * 20]),
                patch("sys.stdin", SimpleNamespace(buffer=BytesIO(b"null"))),
                patch.dict("os.environ", {"HOME": home}),
                patch("os.geteuid", return_value=0),
                patch("os.open", side_effect=[10, 11, 12]) as opened,
                patch("os.close") as closed,
                patch("os.fstat", return_value=metadata) as statted,
                patch("os.getxattr", create=True, return_value=b"acl", side_effect=error) as getxattr,
                patch("os.mkdir", side_effect=AssertionError("inspection created a directory")),
                patch("os.unlink", side_effect=AssertionError("inspection removed a file")),
                patch("os.rmdir", side_effect=AssertionError("inspection removed a directory")),
                redirect_stdout(StringIO()) as output,
            ):
                exec(HOME_WITNESS, {})
                self.assertEqual(json.loads(output.getvalue()), {
                    "home_sha256": digest(os.fsencode(home)), "dev": 4, "ino": 5,
                    "uid": 0, "gid": 3, "mode": 0o700, "acl": acl,
                })
                self.assertEqual(opened.call_args_list, [
                    call("/", flags), call("synthetic", flags, dir_fd=10), call("inherited-home", flags, dir_fd=11),
                ])
                self.assertEqual(statted.call_args_list, [call(10), call(11), call(12)])
                getxattr.assert_called_once_with(12, "system.posix_acl_access")
                self.assertEqual(closed.call_args_list, [call(12), call(11), call(10)])

    def test_root_home_inspection_refuses_a_request_and_propagates_acl_errors(self):
        metadata = SimpleNamespace(st_dev=4, st_ino=5, st_uid=0, st_gid=3, st_mode=0o40700)
        acl_error = OSError(errno.EOPNOTSUPP, "ACL read failed")
        for request, error, expected in ((b'"x"', None, ValueError), (b"null", acl_error, OSError)):
            with (
                self.subTest(request=request),
                patch("sys.argv", ["witness", "inspect", "b" * 20]),
                patch("sys.stdin", SimpleNamespace(buffer=BytesIO(request))),
                patch.dict("os.environ", {"HOME": "/synthetic"}),
                patch("os.geteuid", return_value=0),
                patch("os.open", side_effect=[10, 11]),
                patch("os.close"),
                patch("os.fstat", return_value=metadata),
                patch("os.getxattr", create=True, return_value=b"acl", side_effect=error) as getxattr,
                redirect_stdout(StringIO()) as output,
            ):
                with self.assertRaises(expected) as failure:
                    exec(HOME_WITNESS, {})
                self.assertEqual(output.getvalue(), "")
                if error is None:
                    self.assertEqual(str(failure.exception), "invalid inspection request")
                    getxattr.assert_not_called()
                else:
                    self.assertIs(failure.exception, acl_error)

    def test_inspect_home_rejects_failed_status_even_with_valid_output(self):
        inspection = {"home_sha256": "d" * 64, "dev": 4, "ino": 5,
                      "uid": 0, "gid": 0, "mode": 0o700, "acl": "none"}
        for output in (b"", stable_json(inspection)):
            with (
                self.subTest(output=output),
                patch("namespace_home.witness_control", return_value=(1, output)),
                self.assertRaisesRegex(FixtureError, "^could not inspect the inherited home$"),
            ):
                inspect_home(self.layout)

    def test_inspect_home_converts_invalid_json_to_fixture_error(self):
        with (
            patch("namespace_home.witness_control", return_value=(0, b"[")),
            self.assertRaisesRegex(FixtureError, "^could not inspect the inherited home$"),
        ):
            inspect_home(self.layout)

    def test_inspect_home_converts_json_recursion_error_to_fixture_error(self):
        with (
            patch("namespace_home.witness_control", return_value=(0, b"[]")),
            patch("namespace_home.json.loads", side_effect=RecursionError),
            self.assertRaisesRegex(FixtureError, "^could not inspect the inherited home$"),
        ):
            inspect_home(self.layout)

    def test_inspect_home_rejects_duplicate_json_fields(self):
        inspection = {"home_sha256": "d" * 64, "dev": 4, "ino": 5,
                      "uid": 0, "gid": 0, "mode": 0o700, "acl": "none"}
        duplicate = stable_json(inspection).rstrip()[:-1] + b',"mode":448}'
        with (
            patch("namespace_home.witness_control", return_value=(0, duplicate)),
            self.assertRaisesRegex(FixtureError, "^could not inspect the inherited home$"),
        ):
            inspect_home(self.layout)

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
                    with isolated_test(layout) as (argv, invocation):
                        self.assertEqual(
                            invocation, {"reuid": 1001, "regid": 1002} if context.startswith("fuse-unprivileged") else None,
                        )
                        self.assertEqual(bounded_with_root_witness(argv, layout, None, 25), 0)
                launch.assert_called_once_with(argv, layout, None, 25, elevated=True)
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

    def test_deciding_fuse_records_inspections_around_handling_without_staging_relative(self):
        manifest = self.elevated_layout("fuse-unprivileged-gnu", "deciding", "global").manifest
        layout = Layout(manifest)
        with TemporaryDirectory() as directory:
            root = Path(directory)
            home = root / "runner-home"
            home.mkdir()
            events = []
            fields = self.home_probe_fields()
            inspection = {**fields["home_lookup"], "uid": 0, "gid": 0, "mode": 0o700, "acl": "none"}

            def inspect(operation, selected, request):
                self.assertEqual((operation, selected, request), ("inspect", layout, None))
                self.assertFalse((home / layout.home_dirname).exists())
                events.append("inspect")
                return 0, stable_json(inspection)

            def start_handling(argv, selected, environment, deadline):
                # The pending receipt exists only in measure() at this boundary.
                result = sys._getframe(1).f_locals["result"]
                self.assertEqual(
                    (result.get("run"), result.get("challenge"), result.get("handling_invocation")),
                    (manifest.run, manifest.challenge, {"reuid": 1001, "regid": 1002}),
                )
                self.assertEqual(events, ["inspect"])
                return bounded_with_root_witness(argv, selected, environment, deadline)

            def launch(argv, selected, environment, deadline, *, elevated):
                self.assertEqual((selected, environment, deadline, elevated), (layout, None, 25, True))
                self.assertIn("--reuid=1001", argv)
                self.assertIn("--regid=1002", argv)
                self.assertFalse(any(word.startswith("HOME=") for word in argv))
                self.assertFalse((home / layout.home_dirname).exists())
                events.append("handling")
                (root / "observed-nextest.json").write_bytes(stable_json({**self.fuse_observation(manifest), **fields}))
                return 0

            with (
                patch.object(Layout, "root", new_callable=PropertyMock, return_value=root),
                patch.dict("os.environ", {"HOME": str(home)}),
                patch("run.prepared_drivers"), patch("run.snapshot"), patch("run.install"),
                patch("a1_timeout.prepare_gate"), patch("controls.git"),
                patch("controls.listener", return_value=nullcontext()),
                patch("fuse_context.compile_test", return_value=root / "binary"),
                patch("fuse_context.os.readlink", side_effect=["mnt:[101]", "pid:[102]"]),
                patch("fuse_context.os.getuid", return_value=1001),
                patch("fuse_context.os.getgid", return_value=1002),
                patch("namespace_home.witness_control", side_effect=inspect),
                patch("run.bounded_with_root_witness", new=start_handling),
                patch("run.bounded_process", side_effect=launch),
            ):
                data, status, _, _ = measure(layout, root / "unused-manifest", root)
            self.assertEqual(events, ["inspect", "handling", "inspect"])
            self.assertEqual(status, 0)
            self.assertEqual(data["home_inspection"], {"before": inspection, "after": inspection})
            self.assertEqual(data["handling_invocation"], {"reuid": 1001, "regid": 1002})
            for name, value in fields.items():
                self.assertEqual(data[name], value)

    def test_observation_requires_exact_home_fields_in_scope(self):
        layout = self.elevated_layout("fuse-unprivileged-gnu", "deciding", "global")
        fields = self.home_probe_fields()
        with TemporaryDirectory() as directory, patch.object(
            Layout, "root", new_callable=PropertyMock, return_value=Path(directory)
        ):
            valid = {**self.fuse_observation(layout.manifest), **fields}
            path = layout.root / "observed-nextest.json"
            path.write_bytes(stable_json(valid))
            self.assertEqual(observation(layout, "nextest"), valid)
            for name in fields:
                with self.subTest(missing=name):
                    path.write_bytes(stable_json({key: value for key, value in valid.items() if key != name}))
                    with self.assertRaisesRegex(FixtureError, "^observation identity mismatch$"):
                        observation(layout, "nextest")
            path.write_bytes(stable_json({**valid, "handling_invocation": {"reuid": 1001, "regid": 1002}}))
            with self.assertRaisesRegex(FixtureError, "^observation identity mismatch$"):
                observation(layout, "nextest")
            path.write_bytes(stable_json({**valid, "home_lookup": {**fields["home_lookup"], "ino": "5"}}))
            with self.assertRaises(RecordError):
                observation(layout, "nextest")

    def test_observation_refuses_each_home_field_out_of_scope(self):
        fields = self.home_probe_fields()
        fields.update(
            home_inspection={key: {**fields["home_lookup"], "uid": 0, "gid": 0,
                                   "mode": 0o700, "acl": "none"} for key in ("before", "after")},
            handling_invocation={"reuid": 1001, "regid": 1002},
        )
        with TemporaryDirectory() as directory, patch.object(
            Layout, "root", new_callable=PropertyMock, return_value=Path(directory)
        ):
            for context, phase in (("fuse-unprivileged-gnu", "reachable"), ("fuse-unprivileged-musl", "omitted"),
                                   ("fuse-invalid-gnu", "deciding")):
                layout = self.elevated_layout(context, phase, "global")
                base = self.fuse_observation(layout.manifest)
                path = layout.root / "observed-nextest.json"
                path.write_bytes(stable_json(base))
                self.assertEqual(observation(layout, "nextest"), base)
                for name, value in fields.items():
                    with self.subTest(context=context, phase=phase, field=name):
                        path.write_bytes(stable_json({**base, name: value}))
                        with self.assertRaisesRegex(FixtureError, "^observation identity mismatch$"):
                            observation(layout, "nextest")

    def fuse_observation(self, manifest):
        from probe import attempted_paths

        return {
            "run": manifest.run, "challenge": manifest.challenge, "manifest": manifest.sha256,
            "entry": manifest.entry, "venue": manifest.venue, "context": manifest.context,
            "assets": {asset: dict.fromkeys(fields, "absent") for asset, fields in ASSET_FIELDS.items()},
            "attempted_paths": attempted_paths(Layout(manifest)),
            "observed_utc": "2026-12-06T12:00:00Z",
            "network": None, "hosted_context": {
                "effective_uid": "1001", "network_namespace": "42",
                "mount_namespace": "mnt:[43]", "pid_namespace": "pid:[44]",
                "sys_admin": "absent" if manifest.context.startswith("fuse-unprivileged-") else "present",
            },
        }

    def home_probe_fields(self):
        return {
            "home_lookup": {"home_sha256": "d" * 64, "dev": 4, "ino": 5},
            "handling_identity": {"uids": [1001] * 4, "gids": [1002] * 4, "groups": 0,
                                  "cap_eff": 0, "cap_prm": 0, "no_new_privs": 1},
        }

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
                        patch("run.publish_probe"),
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
            manifest = SimpleNamespace(venue="a1", context="workspace", run="a" * 20, phase="deciding")
            result = {"entry": "build"}
            events = []
            with (
                patch.object(Layout, "root", new_callable=PropertyMock, return_value=root / "run"),
                patch("run.Manifest.read", return_value=manifest), patch("run.hosted_job", return_value={}),
                patch("run.measure", return_value=(result, 0, "start", "stop")),
                patch("a1_timeout.HostedRunRoot.remove", side_effect=lambda: events.append("removed")) as remove,
                patch("run.publish_probe", side_effect=lambda *_args: events.append("observed")),
                patch("run.publish_a1", side_effect=lambda *_args: events.append("published")) as publish,
            ):
                self.assertEqual(execute(selected, root, root), 0)
                self.assertEqual(events, ["observed", "removed", "published"])
                publish.assert_called_once_with(result, 0, {}, "start", "stop", "deciding")
                (root / "run").rmdir()
                remove.side_effect = FixtureError("cleanup failed")
                with self.assertRaisesRegex(FixtureError, "cleanup failed"):
                    execute(selected, root, root)
                publish.assert_called_once()
                self.assertEqual(events[-1], "observed")

    def test_ordinary_hosted_handling_rejects_a_surviving_process_group(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            manifest = SimpleNamespace(run="a" * 20, phase="deciding", entry="nextest")
            layout = SimpleNamespace(root=root, work=root, manifest=manifest)
            for signalled, group_error in ((False, None), (False, ProcessLookupError()), (True, None)):
                with self.subTest(signalled=signalled, group_error=group_error):
                    (root / "handling.log").unlink(missing_ok=True)
                    with (
                        patch("a1_timeout.subprocess.Popen") as launch,
                        patch("a1_timeout.emit_evidence"),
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
            manifest = SimpleNamespace(run="a" * 20, phase="deciding", entry="nextest")
            layout = SimpleNamespace(root=root, work=root, manifest=manifest)
            with (patch("a1_timeout.subprocess.Popen") as launch, patch("a1_timeout.reap_group") as reap,
                  patch("a1_timeout.emit_evidence")):
                launch.return_value.wait.side_effect = TimeoutExpired("test", 5)
                with self.assertRaisesRegex(FixtureError, "timeout left workload settlement unverified"):
                    bounded_hosted(["test"], layout, None, 5)
                reap.assert_called_once_with(launch.return_value)


if __name__ == "__main__":
    unittest.main()
