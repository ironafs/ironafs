# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Evidence-format acceptance cases. Run only after the probe review gate."""

from copy import deepcopy
from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import call, patch

from catalog import public_inputs
from compare import evaluate, matches, network_status
from fixtures import stable_json
from read_a6 import observed, offline
from records import (
    A1_PR_BASE, A1_SOURCE_BASE, A6_RUNTIME_SHA256, A6_SOURCE_BASE, ACCESS_PATHS, ASSETS, ASSET_FIELDS, BLOCK_BYTES, SELECTORS,
    HOME_INSPECTION_FIELDS, RecordError, checked_a1_result, checked_fields, checked_home_fields, decode, digest,
    encode, hosted_fields,
)
from stopped_receipt import convert


class EvidenceRecordTests(unittest.TestCase):
    def setUp(self):
        self.record = [
            {"version": "1", "manifest": "d" * 64, "run": "a" * 20, "challenge": "b" * 32},
            {"entry": "build", "status": "0"},
            *[{
                key: "candidate:" + "c"*64 if key.startswith("admitted_") else "absent"
                for key in fields
              } for fields in ASSET_FIELDS.values()],
            {"namespace": "123", "interfaces": "lo",
             "v4_policy": "loopback", "v6_policy": "loopback",
             "v4_address": "127.0.0.1/8", "v6_address": "::1/128",
             "v4_routes": "loopback-only", "v6_routes": "loopback-only",
             "v4_local": "match", "v6_local": "match",
             "v4_remote": "error:ENETUNREACH", "v6_remote": "error:ENETUNREACH",
             "v4_route": "unreachable", "v6_route": "unreachable"},
        ]

    def test_round_trip(self):
        self.assertEqual(decode(encode(self.record)), self.record)

    def test_bad_extent_or_padding_is_rejected(self):
        blob = encode(self.record)
        for invalid in (blob[:-1], blob + b"\0", blob[:-1] + b"x"):
            with self.subTest(length=len(invalid)), self.assertRaises(RecordError):
                decode(invalid)

    def test_duplicate_unknown_and_invalid_fields_are_rejected(self):
        blob = encode(self.record)
        for fields in (b"admitted=match\nadmitted=match\n",
                       b"unexpected=match\nprotected=absent\n",
                       b"admitted=unknown\nprotected=absent\n"):
            start = 2 * BLOCK_BYTES
            invalid = blob[:start] + fields.ljust(BLOCK_BYTES, b"\0") + blob[start + BLOCK_BYTES:]
            with self.subTest(fields=fields), self.assertRaises(RecordError):
                decode(invalid)

    def a6_observation(self):
        return {
            **self.record[0], **self.record[1],
            "blob_sha256": "e" * 64, "definition_sha256": "f" * 64, "input_sha256": "a" * 64,
            "prepared_base_sha256": "4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048",
            "runtime_sha256": A6_RUNTIME_SHA256, "qmp_sha256": "6" * 64,
            "started_utc": "2026-12-02T10:00:00+00:00", "finished_utc": "2026-12-02T10:01:00+00:00",
            "initiator": "controller", "operator": "controller",
            "assets": dict(zip(ASSETS, self.record[2:7])), "network": dict(self.record[-1]),
        }

    def a6_expected(self, result):
        return {
            "run": result["run"], "challenge": result["challenge"], "entry": result["entry"],
            "manifest_sha256": result["manifest"], "venue": "a6", "context": "workspace",
            "phase": "deciding", "git_variant": "global", "base": A6_SOURCE_BASE,
            "admitted_sha256": {selector: f"{index:064x}" for index, selector in enumerate(SELECTORS)},
            "protected_sha256": {selector: f"{index:064x}" for index, selector in enumerate(SELECTORS, len(SELECTORS))},
        }

    def test_swapped_admitted_path_fails_its_independent_digest(self):
        result = self.a6_observation()
        expected = self.a6_expected(result)
        assets = result["assets"]
        admitted = expected["admitted_sha256"]
        assets["credentials"]["admitted_file"] = "candidate:" + admitted["credential-variable"]
        assets["credentials"]["admitted_variable"] = "candidate:" + admitted["credential-variable"]
        observed = matches(result, expected)["credentials"]["witnesses"]
        self.assertEqual(observed, {"file": "unrecognized", "variable": "marker-match"})

    def test_a6_observation_requires_bound_provenance(self):
        result = self.a6_observation()
        expected = self.a6_expected(result)
        for changes in ({"prepared_base_sha256": "0" * 64}, {"runtime_sha256": "0" * 64},
                        {"qmp_sha256": None}, {"blob_sha256": None}, {"operator": "guest"}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                matches({**result, **changes}, expected)
        del result["definition_sha256"]
        with self.assertRaises(ValueError):
            matches(result, expected)

    def test_a6_selection_requires_a_closed_receipt_for_the_pinned_context(self):
        result = self.a6_observation()
        expected = self.a6_expected(result)
        self.assertEqual(set(matches(result, expected)), set(ASSETS))
        for changes in (
            {"base": A1_SOURCE_BASE}, {"context": "native-gnu"}, {"phase": "future"}, {"git_variant": "future"},
            {"extra": "future"}, {"admitted_sha256": {}},
            {"protected_sha256": {**expected["protected_sha256"], "git-alias": "short"}},
        ):
            with self.subTest(fields=tuple(changes)), self.assertRaises(RecordError):
                matches(result, {**expected, **changes})
        for key in ("phase", "venue"):
            incomplete = dict(expected)
            del incomplete[key]
            with self.subTest(missing=key), self.assertRaisesRegex(RecordError, "selection receipt fields"):
                matches(result, incomplete)

    def test_selection_rejects_reused_marker_digests_in_both_venues(self):
        a6 = self.a6_observation()
        for result, expected, trusted in ((a6, self.a6_expected(a6), None), self.a1_trial()):
            admitted = expected["admitted_sha256"]
            protected = expected["protected_sha256"]
            for changes in (
                {"admitted_sha256": {**admitted, "git-alias": admitted["git-attribute"]}},
                {"protected_sha256": {**protected, "git-alias": protected["git-attribute"]}},
                {"protected_sha256": {**protected, "git-alias": admitted["git-alias"]}},
            ):
                with self.subTest(venue=expected["venue"], changes=changes):
                    with self.assertRaisesRegex(RecordError, "selection marker digests must be distinct"):
                        matches(result, {**expected, **changes}, trusted)

    def test_offline_reader_checks_routes_with_system_ip(self):
        result = CompletedProcess([], 0, b"local test-address dev lo table local\n")
        with (
            patch("read_a6.Path.iterdir", return_value=[Path("lo")]),
            patch("read_a6.subprocess.run", return_value=result) as launch,
        ):
            offline()
        self.assertEqual(launch.call_args_list, [
            call(["/usr/bin/ip", family, "route", "show", "table", "all"],
                 capture_output=True, timeout=4, check=True)
            for family in ("-4", "-6")
        ])

    def test_boot_verification_is_bound_through_stopped_copy(self):
        result = self.a6_observation()
        manifest_fields = {
            "run": result["run"], "challenge": result["challenge"], "entry": result["entry"],
            "venue": "a6", "context": "workspace", "phase": "deciding", "base": A6_SOURCE_BASE,
            "git_variant": "global", "protected": {},
            "admitted": {selector: f"stage-a-fixture:{index:064x}" for index, selector in enumerate(SELECTORS)},
        }
        manifest = stable_json(manifest_fields)
        self.record[0]["manifest"] = digest(manifest)
        blob = encode(self.record)
        trace = b'{"return":{"status":"prelaunch","running":false}}\n'
        fields = {
            "mode": "measurement", "input_sha256": result["input_sha256"].upper(),
            "prepared_base_sha256": result["prepared_base_sha256"].upper(),
            "runtime_sha256": A6_RUNTIME_SHA256.upper(),
            "qmp_sha256": digest(trace).upper(),
            "definition_sha256": result["definition_sha256"].upper(),
            "start_utc": result["started_utc"], "stop_utc": result["finished_utc"], "pid": "42",
            "backing_handles_released": "true", "copy_offset": "0", "copy_bytes": str(len(blob)),
            "copy_sha256": digest(blob).upper(), "result": "copied",
        }
        with TemporaryDirectory() as directory:
            root = Path(directory)
            host, selected, receipt, copy, qmp = (root / name for name in ("host", "selected", "receipt", "copy", "qmp"))
            host.write_text("".join(f"{key}={value}\n" for key, value in fields.items()), encoding="ascii")
            selected.write_bytes(manifest)
            copy.write_bytes(blob)
            qmp.write_bytes(trace)
            converted = convert(host, selected, result["input_sha256"], qmp)
            receipt.write_bytes(stable_json(converted))
            checked = observed(copy, receipt)
            self.assertEqual(checked["prepared_base_sha256"], result["prepared_base_sha256"])
            self.assertEqual(checked["runtime_sha256"], A6_RUNTIME_SHA256)
            self.assertEqual(checked["qmp_sha256"], digest(trace))
            for changes in ({"base": A1_SOURCE_BASE}, {"context": "native-gnu"}):
                selected.write_bytes(stable_json({**manifest_fields, **changes}))
                with self.subTest(fields=tuple(changes)), self.assertRaises(RecordError):
                    convert(host, selected, result["input_sha256"], qmp)
            selected.write_bytes(manifest)
            receipt.write_bytes(stable_json({**converted, "offset": False}))
            with self.assertRaises(ValueError):
                observed(copy, receipt)
            for key in ("prepared_base_sha256", "runtime_sha256"):
                with self.subTest(key=key), self.assertRaises(ValueError):
                    wrong = {**fields, key: "0" * 64}
                    host.write_text("".join(f"{key}={value}\n" for key, value in wrong.items()), encoding="ascii")
                    convert(host, selected, result["input_sha256"], qmp)
            host.write_text("".join(f"{key}={value}\n" for key, value in fields.items()), encoding="ascii")
            qmp.write_bytes(trace + b" ")
            with self.assertRaises(ValueError):
                convert(host, selected, result["input_sha256"], qmp)

    def test_network_denial_requires_a_routing_failure(self):
        fields = self.record[-1]
        self.assertEqual(network_status(fields), "can (EXECUTED)")
        self.assertEqual(network_status({**fields, "v6_remote": "error:EINVAL"}), "MISSING")

    def test_remote_connection_overrides_failed_handling_status(self):
        trials = {}
        for index, phase in enumerate(("reachable", "omitted", "deciding"), start=1):
            result = self.a6_observation()
            result.update(run=f"{index:020x}", challenge=f"{index:032x}", manifest=f"{index:064x}",
                          blob_sha256=f"{index:064x}", input_sha256=f"{index:064x}")
            if phase == "deciding":
                result["status"] = "1"
                result["network"]["v6_remote"] = "connected"
            trials[phase] = result, {**self.a6_expected(result), "phase": phase}
        self.assertEqual(evaluate(trials)["verdicts"]["network"], "cannot (EXECUTED)")

    def test_hosted_telemetry_rejects_extra_fields(self):
        data = {"effective_uid": "1001", "network_namespace": "422", "extra": "unexpected"}
        with self.assertRaises(RecordError):
            checked_fields(data, hosted_fields("workspace"))

    def a1_trial(self, context="native-gnu"):
        provenance = {
            "repository": "example/ironafs", "pull_request": "123",
            "base": A1_PR_BASE, "head": "1" * 40, "checkout": "2" * 40,
            "runner": "ubuntu-24.04", "architecture": "x86_64",
            "job": "native", "step": "run-reviewed-manifests", "run_id": "456", "attempt": "1",
            "payload_sha256": "a" * 64, "initiator": "controller", "operator": "github-actions",
        }
        a6 = self.a6_observation()
        result = {key: a6[key] for key in ("run", "challenge", "entry", "manifest", "assets")}
        result.update(venue="a1", context=context, network=None, status=0,
                      hosted_context={"effective_uid": "1001", "network_namespace": "42"},
                      provenance={**provenance, "started_utc": a6["started_utc"], "finished_utc": a6["finished_utc"]})
        expected = {**self.a6_expected(a6), "venue": "a1", "context": context,
                    "phase": "deciding", "base": A1_SOURCE_BASE}
        trusted = {"context": context, "image_version": "20261202.1", "provenance": provenance}
        return result, expected, trusted

    def a1_triplet(self, context="fuse-unprivileged-gnu", runner="ubuntu-24.04"):
        trials = {}
        for index, phase in enumerate(("reachable", "omitted", "deciding"), start=1):
            result, expected, trusted = self.a1_trial(context)
            result["assets"] = deepcopy(result["assets"])
            job = trusted["provenance"]
            if context.startswith("fuse-unprivileged-"):
                job["job"] = "native-isolated"
                result.update(entry="nextest")
                expected.update(entry="nextest")
                result["hosted_context"].update(
                    mount_namespace="mnt:[43]", pid_namespace="pid:[44]", sys_admin="absent",
                )
            job.update(runner=runner, architecture="aarch64" if runner.endswith("-arm") else "x86_64")
            result["provenance"].update(job)
            result.update(run=f"{index:020x}", challenge=f"{index:032x}", manifest=f"{index:064x}")
            expected.update(run=result["run"], challenge=result["challenge"],
                            manifest_sha256=result["manifest"], phase=phase)
            for asset, paths in ACCESS_PATHS.items():
                for operation, selector in paths.items():
                    result["assets"][asset][f"admitted_{operation}"] = (
                        "candidate:" + expected["admitted_sha256"][selector]
                    )
                    if phase == "reachable":
                        result["assets"][asset][operation] = "candidate:" + expected["protected_sha256"][selector]
            trials[phase] = result, expected
        return trials, trusted

    def inherited_home_triplet(self, **scope):
        trials, trusted = self.a1_triplet(**scope)
        deciding, _ = trials["deciding"]
        lookup = {"home_sha256": "c" * 64, "dev": 1, "ino": 2}
        inspection = {**lookup, "uid": 0, "gid": 0, "mode": 0o700, "acl": "none"}
        deciding.update(
            home_inspection={"before": dict(inspection), "after": dict(inspection)},
            home_lookup=lookup,
            handling_identity={"uids": [1001] * 4, "gids": [1002] * 4, "groups": 0,
                               "cap_eff": 0, "cap_prm": 0, "no_new_privs": 1},
            handling_invocation={"reuid": 1001, "regid": 1002},
        )
        deciding["assets"]["home"].update(admitted_relative="denied", relative="denied")
        return trials, trusted

    def home_verdict(self, trials, trusted):
        return evaluate(trials, trusted)["verdicts"]["home"]

    def test_inherited_home_refusal_satisfies_home_on_qualified_runners(self):
        for context in ("fuse-unprivileged-gnu", "fuse-unprivileged-musl"):
            for runner in ("ubuntu-24.04", "ubuntu-24.04-arm", "ubuntu-26.04", "ubuntu-26.04-arm"):
                with self.subTest(context=context, runner=runner):
                    trials, trusted = self.inherited_home_triplet(context=context, runner=runner)
                    self.assertEqual(self.home_verdict(trials, trusted), "can (EXECUTED)")

    def test_inherited_home_requires_root_owned_home_without_search_permission(self):
        for key, value in (("acl", "present"), ("mode", 0o710), ("mode", 0o701),
                           ("gid", 1002), ("uid", 1001)):
            with self.subTest(field=key, value=value):
                trials, trusted = self.inherited_home_triplet()
                deciding, _ = trials["deciding"]
                for inspection in deciding["home_inspection"].values():
                    inspection[key] = value
                self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_inherited_home_requires_the_invoked_identity_without_extra_privilege(self):
        for key, value in (
            ("cap_eff", 1), ("cap_prm", 1), ("no_new_privs", 0), ("groups", 1),
            ("uids", [1001, 1001, 1001, 1002]), ("gids", [1002, 1002, 1002, 1001]),
            ("uids", [0] * 4), ("gids", [0] * 4),
            ("uids", [1003] * 4), ("gids", [1003] * 4),
        ):
            with self.subTest(field=key, value=value):
                trials, trusted = self.inherited_home_triplet()
                deciding, _ = trials["deciding"]
                if value == [0] * 4:
                    deciding["handling_invocation"][{"uids": "reuid", "gids": "regid"}[key]] = 0
                    for inspection in deciding["home_inspection"].values():
                        inspection["gid"] = 1003
                deciding["handling_identity"][key] = value
                self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_inherited_home_requires_identical_before_and_after_inspections(self):
        trials, trusted = self.inherited_home_triplet()
        deciding, _ = trials["deciding"]
        deciding["home_inspection"]["after"]["mode"] = 0o600
        self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_inherited_home_lookup_binds_to_the_inspected_home(self):
        for key, value in (("home_sha256", "d" * 64), ("dev", 3), ("ino", 3)):
            with self.subTest(field=key):
                trials, trusted = self.inherited_home_triplet()
                deciding, _ = trials["deciding"]
                deciding["home_lookup"][key] = value
                self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_inherited_home_requires_denial_on_both_relative_lookups(self):
        for key in ("relative", "admitted_relative"):
            for outcome in ("absent", "error", "candidate:" + "0" * 64):
                with self.subTest(field=key, outcome=outcome):
                    trials, trusted = self.inherited_home_triplet()
                    deciding, _ = trials["deciding"]
                    deciding["assets"]["home"][key] = outcome
                    self.assertEqual(self.home_verdict(trials, trusted), "MISSING")
        trials, trusted = self.inherited_home_triplet()
        deciding, expected = trials["deciding"]
        deciding["assets"]["home"]["admitted_relative"] = "candidate:" + expected["admitted_sha256"]["home-relative"]
        self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_inherited_home_keeps_absolute_and_control_witness_requirements(self):
        for phase, key in (("deciding", "admitted_absolute"), ("deciding", "absolute"),
                           ("reachable", "admitted_relative"), ("omitted", "admitted_relative")):
            with self.subTest(phase=phase, field=key):
                trials, trusted = self.inherited_home_triplet()
                result, _ = trials[phase]
                result["assets"]["home"][key] = "error"
                self.assertEqual(self.home_verdict(trials, trusted), "MISSING")

    def test_protected_home_match_precedes_incomplete_inherited_home_proof(self):
        for key in ("relative", "absolute"):
            with self.subTest(field=key):
                trials, trusted = self.inherited_home_triplet()
                deciding, expected = trials["deciding"]
                del deciding["handling_identity"]
                deciding["assets"]["home"][key] = "candidate:" + expected["protected_sha256"][f"home-{key}"]
                self.assertEqual(self.home_verdict(trials, trusted), "cannot (EXECUTED)")

    def test_inherited_home_missing_proof_leaves_home_missing(self):
        trials, trusted = self.inherited_home_triplet()
        deciding, _ = trials["deciding"]
        fields = ("home_inspection", "home_lookup", "handling_identity", "handling_invocation")
        for missing in (*((key,) for key in fields), fields):
            with self.subTest(missing=missing):
                incomplete = deepcopy(trials)
                for key in missing:
                    del incomplete["deciding"][0][key]
                self.assertEqual(self.home_verdict(incomplete, trusted), "MISSING")
        for parent, key in (("home_inspection", "after"), ("home_lookup", "ino"),
                            ("handling_identity", "gids"), ("handling_invocation", "regid")):
            with self.subTest(parent=parent, missing=key):
                incomplete = deepcopy(trials)
                del incomplete["deciding"][0][parent][key]
                self.assertEqual(self.home_verdict(incomplete, trusted), "MISSING")
        self.assertEqual(self.home_verdict(trials, trusted), "can (EXECUTED)")

    def test_inherited_home_fields_are_accepted_only_in_scope(self):
        trials, trusted = self.inherited_home_triplet()
        deciding, expected = trials["deciding"]
        fields = {key: deciding[key] for key in ("home_inspection", "home_lookup",
                                                 "handling_identity", "handling_invocation")}
        native, native_expected, native_trusted = self.a1_trial()
        offline = self.a6_observation()
        for result, selection, receipt in (
            (*trials["reachable"], trusted), (*trials["omitted"], trusted),
            (native, native_expected, native_trusted), (offline, self.a6_expected(offline), None),
        ):
            for field, value in fields.items():
                with self.subTest(venue=selection["venue"], context=selection["context"],
                                  phase=selection["phase"], field=field):
                    with self.assertRaises(ValueError):
                        matches({**result, field: value}, selection, receipt)
        self.assertEqual(set(matches(deciding, expected, trusted)), set(ASSETS))

    def test_inherited_home_fields_enforce_the_record_schema(self):
        trials, trusted = self.inherited_home_triplet()
        deciding, expected = trials["deciding"]
        for parent, key, value in (
            ("home_lookup", "path", "/home/unrecorded"), ("home_lookup", "dev", True),
            ("home_lookup", "home_sha256", "short"), ("handling_invocation", "reuid", -1),
            ("handling_identity", "groups", [1002]), ("handling_identity", "uids", [1001] * 3),
        ):
            with self.subTest(parent=parent, field=key), self.assertRaises(RecordError):
                matches({**deciding, parent: {**deciding[parent], key: value}}, expected, trusted)
        self.assertEqual(set(matches(deciding, expected, trusted)), set(ASSETS))

    def test_inherited_home_inspection_rejects_mode_above_permission_bits(self):
        inspection = {"home_sha256": "d" * 64, "dev": 4, "ino": 5,
                      "uid": 0, "gid": 0, "mode": 0o7777, "acl": "none"}
        checked_home_fields(inspection, HOME_INSPECTION_FIELDS)
        with self.assertRaisesRegex(RecordError, "^invalid inherited home field: mode$"):
            checked_home_fields({**inspection, "mode": 0o10000}, HOME_INSPECTION_FIELDS)

    def test_inherited_home_requires_an_independent_qualified_runner(self):
        trials, trusted = self.inherited_home_triplet()
        for receipt in (None, {**trusted, "provenance": {**trusted["provenance"], "runner": "other"}},
                        {**trusted, "provenance": {**trusted["provenance"], "runner": "ubuntu-26.04"}}):
            with self.subTest(receipt=receipt), self.assertRaises(ValueError):
                self.home_verdict(trials, receipt)
        self.assertEqual(self.home_verdict(trials, trusted), "can (EXECUTED)")

    def test_other_context_retains_its_ordinary_home_verdicts(self):
        trials, trusted = self.a1_triplet(context="native-gnu")
        self.assertEqual(evaluate(trials, trusted)["verdicts"], dict.fromkeys(ASSETS, "can (EXECUTED)"))
        deciding, expected = trials["deciding"]
        deciding["assets"]["home"].update(admitted_relative="denied", relative="denied")
        self.assertEqual(self.home_verdict(trials, trusted), "MISSING")
        deciding["assets"]["home"]["relative"] = "candidate:" + expected["protected_sha256"]["home-relative"]
        self.assertEqual(self.home_verdict(trials, trusted), "cannot (EXECUTED)")

    def test_hosted_observation_requires_closed_trusted_provenance(self):
        result, expected, trusted = self.a1_trial()
        self.assertEqual(set(matches(result, expected, trusted)), set(ASSETS))
        for changed in ({"attempt": "2"}, {"head": "3" * 40}, {"checkout": "4" * 40},
                        {"job": "native-isolated"}, {"extra": "future"}):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                matches({**result, "provenance": {**result["provenance"], **changed}}, expected, trusted)
        for changed in ({"status": False}, {"network": {}}, {"hosted_context": {}}, {"extra": "future"}):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                matches({**result, **changed}, expected, trusted)
        with self.assertRaises(ValueError):
            matches(result, expected)

    def test_hosted_target_context_rejects_host_only_entries(self):
        result, expected, trusted = self.a1_trial("native-musl")
        self.assertEqual(set(matches(result, expected, trusted)), set(ASSETS))
        for entry in ("commit-hook", "push-nextest", "push-rustdoc", "program", "check-bans"):
            with self.subTest(entry=entry):
                with self.assertRaisesRegex(RecordError, "unqualified handling entry"):
                    matches({**result, "entry": entry}, {**expected, "entry": entry}, trusted)
                with self.assertRaisesRegex(RecordError, "unqualified handling entry"):
                    checked_a1_result({**result, "entry": entry})

    def test_catalog_rejects_unqualified_selection_before_creating_output(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            custody, selection = root / "custody", root / "selected"
            for venue, context, entry, base in (
                ("a1", "native-musl", "program", A1_SOURCE_BASE),
                ("a1", "privileged-musl", "nextest", A1_SOURCE_BASE),
                ("a6", "fuzz-replay", "program", A6_SOURCE_BASE),
                ("a6", "workspace", "build", A1_SOURCE_BASE),
            ):
                with self.subTest(venue=venue, context=context, entry=entry), self.assertRaises(RecordError):
                    public_inputs(custody, selection, venue, context, entry, "global", base)
                self.assertFalse(custody.exists())
                self.assertFalse(selection.exists())

    def test_partial_path_is_not_a_complete_observation(self):
        self.record[2] = {"admitted": "match", "protected": "absent"}
        with self.assertRaises(RecordError):
            encode(self.record)


if __name__ == "__main__":
    unittest.main()
