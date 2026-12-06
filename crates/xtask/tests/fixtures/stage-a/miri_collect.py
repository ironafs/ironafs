# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Normalize archived Miri jobs and write standalone SI-L evidence offline."""

import argparse
from hashlib import sha256
from pathlib import Path
from zipfile import BadZipFile, LargeZipFile

from fixtures import read_json, stable_json
from miri_archive import pinned_archive, read_reference, read_runner_record, write_record
from miri_artifacts import envelope
from miri_compare import evaluate, exact_hex, verify_deciding_reach
from miri_custody import now, utc, verify_custody
from miri_freeze import qualification_diagnostic, verify_freeze, whole
from miri_held import ADOPTED_UTC, deciding_job, held_run_record
from miri_prerequisite import MODES, route_selection, shape_fields, verify_prerequisite_controls
from miri_records import (
    EVENT_BASE, EVENT_CI_SHA256, FIXTURE_SOURCE, FIXTURE_TREE, FIXTURE_TEST, HOSTED_SELECTORS, HOSTED_STEP,
    ORDINARY_SELECTORS, PHASES, PREREQUISITES, SELECTOR_OP, TARGET_ARCH, variable_command,
)
from miri_run import CAPTURE_CAP, DRIVER, WORKFLOW, validate_selection

REPOSITORY = "ironafs/ironafs"
ACCESS_PATHS_SHA256 = "6b325f9e5707de75c460e17b06a2dfd5ee41643aae2d19a15529f1cdd582e05d"
CI_EQUIVALENCE_SHA256 = "f06a48017370d9c0caae846d025ec2f7b37943f19c18d8f0f9f35c688e086ddb"
ZIP_ERRORS = (BadZipFile, LargeZipFile)
EVIDENCE_ERRORS = (ValueError, OSError, KeyError, TypeError) + ZIP_ERRORS
EVIDENCE_FIELDS = ("trial_log", "selected_manifest", "source_snapshot", "toolchain_manifest",
                   "custody_opening", "custody_closing", "launch", "completion", "diagnostic", "native_controls")
PHASE_FIELDS = ("phase_key", "selection", "selection_used", "job_api", "runner_log", "probe_emission",
                "provenance", "started_utc", "completed_utc", "status", "exit_code", "deadline",
                "observed_utc", "observed_utc_source", "operations")


def paired_records(root, preflight_ref, result_ref):
    preflight, result = read_runner_record(root, preflight_ref), read_runner_record(root, result_ref)
    if (any(preflight_ref[field] != result_ref[field] for field in ("path", "member", "sha256"))
            or int(preflight_ref["locator"].split("-")[0][1:]) >= int(result_ref["locator"].split("-")[0][1:])):
        raise ValueError("Miri preflight must precede the result in one step log")
    return preflight, result


def failure_evidence(root, run, key, job, item, *, held):
    preflight, failure = paired_records(root, item["checkout_log"], item["failure_log"])
    runner = preflight["hosted"]
    if (type(preflight.get("schema_version")) is not int or preflight["schema_version"] != 1
            or type(failure.get("schema_version")) is not int or failure["schema_version"] != 1
            or preflight["kind"] != "miri_checkout" or failure["kind"] != "miri_failure"
            or preflight["run"] != key["subrun_id"] or failure["run"] != key["subrun_id"]
            or runner != failure["hosted"] or runner["repository"] != run["repository"]
            or runner["run_id"] != str(run["run_id"]) or runner["attempt"] != str(run["attempt"])
            or runner["base"] != EVENT_BASE or runner["pull_request"] != "311"
            or held and runner.get("event_action") != "reopened"
            or failure["status"] not in {"failure", "timeout"}):
        raise ValueError("failed runner record differs from the Miri slot")
    start = utc(preflight["recorded_utc"])
    end = utc(failure["recorded_utc"])
    if not utc(job["started_at"]) <= start <= end <= utc(job["completed_at"]):
        raise ValueError("Miri failure is outside the job timeline")
    timing = {field: failure.get(field) for field in ("started_utc", "completed_utc", "exit_code")}
    phase_start, phase_end = timing["started_utc"], timing["completed_utc"]
    if (phase_start is not None and not start <= utc(phase_start) <= end
            or phase_end is not None and (phase_start is None or not utc(phase_start) <= utc(phase_end) <= end)
            or timing["exit_code"] is not None and (phase_end is None or type(timing["exit_code"]) is not int)):
        raise ValueError("failed Miri phase has inconsistent invocation timing")
    return timing | {"status": failure["status"], "runner_log": item["failure_log"]}


def check_selection(root, identity, key, receipt, sources, frozen):
    target, selector = identity["key"][2:]
    manifest = sources["selected_manifest"]
    raw = read_reference(root, manifest, raw_file=True)
    selected = validate_selection(raw)
    planned = read_reference(root, sources["selection"])
    planned_key = {"identity": identity, "phase": key["phase"], "subrun_id": key["subrun_id"]}
    used = receipt["selection_used"]
    relative = (DRIVER / "selected/miri" / selector / target / (key["phase"] + ".json")).as_posix()
    present = key["phase"] == "reachable"
    admission = {"selection_sha256": manifest["sha256"], "phase": key["phase"], "present": present,
                 "marker_sha256": sha256(selected["admitted_marker"].encode("ascii")).hexdigest() if present else None}
    input_digest = sha256(stable_json(admission)).hexdigest()
    if (type(planned.get("schema_version")) is not int or planned["schema_version"] != 1
            or planned.get("kind") != "selection" or planned.get("planned_phase_key") != planned_key
            or planned.get("entry_point") != "miri" or planned.get("body_id") != FIXTURE_TEST
            or planned.get("frozen_manifest") != frozen or not planned.get("selected_inputs")
            or not any(item["source"] == manifest for item in planned["selected_inputs"])
            or (selected["selector"], selected["target"], selected["phase"], selected["run"])
            != (selector, target, key["phase"], key["subrun_id"])
            or used["sha256"] != manifest["sha256"] or receipt["selected_manifest_sha256"] != manifest["sha256"]
            or used["path"] != relative or used["body_id"] != FIXTURE_TEST or used["entry_point"] != "miri"
            or used["input_sha256"] != input_digest or receipt["trial"]["input_sha256"] != input_digest
            or used["invocation"] != variable_command("interpreted", target)
            or used["attempted_path"] != selected["argument"]):
        raise ValueError("planned, selected and used Miri inputs differ")
    read_reference(root, planned["plan"], raw_file=not planned["plan"]["locator"])
    read_reference(root, planned["invocation"], raw_file=not planned["invocation"]["locator"])
    for item in planned["selected_inputs"]:
        ref = item["source"]
        read_reference(root, ref, raw_file=not ref["locator"])
    operations = [item for item in planned["operations"] if item["role"] == "protected"]
    if (len(operations) != 1 or operations[0]["selector"] != selector
            or operations[0]["operation"] != SELECTOR_OP[selector]
            or operations[0]["planned_path"] != selected["argument"]):
        raise ValueError("reviewed selector differs from the exact synthetic path")
    return selected


def phase_evidence(root, identity, key, receipt, checkout, job, hosted, sources, frozen, *, held):
    target, selector = identity["key"][2:]
    trial, runner = receipt["trial"], receipt["hosted"]
    actions = {"reopened"} if held else {"synchronize", "reopened"}
    if (type(receipt.get("schema_version")) is not int or receipt["schema_version"] != 1 or receipt["kind"] != "miri_trial"
            or type(checkout.get("schema_version")) is not int or checkout["schema_version"] != 1
            or checkout["kind"] != "miri_checkout" or checkout["run"] != receipt["run"]
            or checkout["hosted"] != runner or receipt["run"] != key["subrun_id"]
            or (trial["selector"], trial["target"], trial["phase"]) != (selector, target, key["phase"])
            or (hosted["selector"], hosted["target"], hosted["phase"]) != (selector, target, key["phase"])
            or int(hosted["job_id"]) != key["job_id"] or job["id"] != key["job_id"]
            or job["run_id"] != key["run_id"] or job["run_attempt"] != key["attempt"]
            or hosted["conclusion"] != job["conclusion"]
            or runner["run_id"] != str(key["run_id"]) or runner["attempt"] != str(key["attempt"])
            or runner["repository"] != key["repository"] or runner["pull_request"] != "311"
            or runner["base"] != EVENT_BASE or runner["job"] != "miri-measurement" or runner["step"] != HOSTED_STEP
            or runner["event_action"] not in actions
            or any(runner[field] != hosted[field] for field in ("repository", "pull_request", "run_id", "attempt",
                   "head", "base", "checkout", "checkout_tree", "runner", "architecture", "image_version"))
            or runner["runner"] != "ubuntu-24.04" or runner["architecture"] != "x86_64"
            or not any(step["number"] == key["step_number"] and step["name"] == HOSTED_STEP
                       and step["conclusion"] == receipt["status"]
                       for step in job["steps"])):
        raise ValueError("Miri trial does not match its runner, job and phase")
    checkout_identity = runner["checkout_evidence"]
    if (checkout_identity != {"checkout_sha": hosted["checkout"], "event_checkout_sha": hosted["checkout"],
                              "checkout_tree": hosted["checkout_tree"], "checkout_parents": hosted["merge_parents"]}
            or hosted["merge_parents"] != [EVENT_BASE, hosted["head"]]
            or not all(exact_hex(hosted[field], 40) for field in ("checkout", "checkout_tree", "head"))
            or not exact_hex(runner["payload_sha256"], 64) or not exact_hex(runner["event_base_ci_sha256"], 64)):
        raise ValueError("Miri trial checkout identity differs")
    selected = check_selection(root, identity, key, receipt, sources, frozen)
    snapshot = receipt["source_snapshot"]
    snapshot_digest = sha256(stable_json({"base": FIXTURE_SOURCE, "base_tree": FIXTURE_TREE,
                                          "tree": snapshot["snapshot_tree"],
                                          "delta_sha256": selected["source_sha256"]})).hexdigest()
    argument_digest = sha256(selected["argument"].encode("ascii")).hexdigest()
    if (snapshot["source_commit"] != FIXTURE_SOURCE or snapshot["source_tree"] != FIXTURE_TREE
            or snapshot["delta_sha256"] != selected["source_sha256"]
            or not exact_hex(snapshot["snapshot_tree"], 40)
            or snapshot["snapshot_sha256"] != snapshot_digest or trial["snapshot_sha256"] != snapshot_digest
            or trial["argument_sha256"] != argument_digest
            or not exact_hex(receipt["toolchain_manifest_sha256"], 64)):
        raise ValueError("Miri snapshot or toolchain evidence differs")
    earlier = selector in PREREQUISITES
    if SELECTOR_OP[selector] == "file" and not earlier and receipt.get("launch") != {
            "body_id": FIXTURE_TEST, "input_sha256": trial["input_sha256"], "argument_sha256": argument_digest,
            "snapshot_sha256": snapshot_digest}:
        raise ValueError("Miri file launch does not bind the selected operation")
    start, end = utc(receipt["started_utc"]), utc(receipt["completed_utc"])
    if (hosted["started_utc"] != job["started_at"] or hosted["completed_utc"] != job["completed_at"]
            or not utc(job["started_at"]) <= utc(checkout["recorded_utc"]) <= start <= end <= utc(job["completed_at"])):
        raise ValueError("Miri phase is outside the preflight and job timeline")
    frame = receipt["observed_utc_source"]
    qualified_abort = trial["status"] == "abort-qualified"
    stopped = earlier and trial["status"] == "prerequisite-stop"
    expected_frame = "diagnostic" if qualified_abort or stopped else "post"
    if ((not stopped and trial["status"] not in {"abort-qualified", "complete"})
            or receipt["status"] not in ({"success", "failure"} if stopped else {"success"})
            or not isinstance(frame, dict) or frame.keys() != {"observed_utc", "frame", "byte_offset"}
            or frame["frame"] != expected_frame or type(frame["byte_offset"]) is not int
            or not 0 <= frame["byte_offset"] < CAPTURE_CAP or receipt["observed_utc"] != frame["observed_utc"]
            or not start <= utc(frame["observed_utc"]) <= end or receipt["deadline"] is not None
            or type(receipt["exit_code"]) is not int or (receipt["exit_code"] == 0) == (qualified_abort or stopped)):
        raise ValueError("Miri phase lacks a qualified, in-phase receiver emission")
    log = sources["trial_log"]
    probe_emission = sources.get("runner_original")
    if probe_emission is None:
        probe_emission = log
    if probe_emission != log and (not whole(probe_emission) or read_reference(root, probe_emission) != receipt):
        raise ValueError("original runner artifact differs from the workflow emission")
    diagnostic_ref = None
    observed_ref = log if probe_emission == log else probe_emission | {"locator": "/observed_utc"}
    if earlier:
        if receipt.get("miri_evidence_mode") not in MODES:
            raise ValueError("prerequisite evidence lacks a runner mode")
        if stopped:
            diagnostic_ref = receipt["diagnostic"]
            diagnostic, captured = qualification_diagnostic(root, diagnostic_ref, key, selector)
            if (diagnostic["observed_utc"] != receipt["observed_utc"] or captured["capture_stamp"] != frame
                    or captured["pre_operation"]["argument_sha256"] != argument_digest
                    or captured["pre_operation"]["line"] != (
                        f"IRONAFS_STAGE_A_MIRI_PRE|{SELECTOR_OP[selector]}|{TARGET_ARCH[target]}|linux|"
                        f"{selected['argument'].encode('ascii').hex()}|home-absent")
                    or captured["source"]["snapshot_sha256"] != snapshot_digest
                    or diagnostic["site"] != {"file": trial["source_path"], "line": trial["call_line"],
                                               "column": trial["call_col"]}
                    or captured["baseline"]["sha256"] != trial["baseline_sha256"]
                    or captured["process"] != {"started_utc": receipt["started_utc"],
                                               "completed_utc": receipt["completed_utc"], "exit_code": receipt["exit_code"]}):
                raise ValueError("diagnostic capture differs from the interpreted trial")
            observed_ref = diagnostic_ref | {"locator": "/observed_utc"}
    if qualified_abort:
        if (SELECTOR_OP[selector] != "file" or not 1 <= receipt["exit_code"] <= 123
                or not exact_hex(trial["qualification_shape_sha256"], 64)
                or receipt.get("diagnostic") != {"shape_sha256": trial["qualification_shape_sha256"],
                                                 "exit_code": receipt["exit_code"], "frame": frame}):
            raise ValueError("Miri file abort lacks its frozen diagnostic")
    result = trial["observation"]
    operation = receipt["operation"]
    expected_candidate = (True if result == "unrecognized" or result.startswith("candidate:")
                          else False if result == "absent" or stopped else None)
    if (operation != {"selector": selector, "operation": SELECTOR_OP[selector], "role": "protected",
                      "attempted_path": None if stopped else selected["argument"],
                      "result": "denied" if qualified_abort else result,
                      "candidate_returned": expected_candidate, "returned_digest": trial["candidate_sha256"]}
            or operation["candidate_returned"] is not expected_candidate or qualified_abort and result != "absent"
            or stopped and (result != "prerequisite-stop" or trial["candidate_sha256"] is not None)
            or not ((result in {"absent", "error", "unrecognized"} or stopped and result == "prerequisite-stop")
                    and trial["candidate_sha256"] is None
                    or exact_hex(trial["candidate_sha256"], 64) and result == "candidate:" + trial["candidate_sha256"])):
        raise ValueError("Miri normalized operation differs from its bound emission")
    api = sources["job_api"]
    provenance = {"measurement_context": "miri", "runner": runner["runner"], "image_build": runner["image_version"],
                  "architecture": runner["architecture"], "job_id": key["job_id"], "job": runner["job"],
                  "step": runner["step"], "pr_head": runner["head"], "checkout_sha": runner["checkout"],
                  "checkout_tree": runner["checkout_tree"], "payload_sha256": runner["payload_sha256"],
                  "base": runner["base"], "run": {field: key[field] for field in ("run_id", "attempt")},
                  "repository": runner["repository"], "pull_request": 311,
                  "operator": hosted.get("operator"), "initiator": runner["initiator"], "target": target,
                  "additional_plan_fields": [{"name": "event_base_ci_sha256", "value": runner["event_base_ci_sha256"],
                                              "citations": [sources["checkout_log"]]}]}
    if sources.get("ci_equivalence"):
        provenance["additional_plan_fields"].append({"name": "ci_equivalence", "value": EVENT_BASE,
                                                    "citations": [sources["ci_equivalence"]]})
    phase = {"phase_key": key, "selection": sources["selection"], "selection_used": log,
             "job_api": api, "runner_log": log, "probe_emission": probe_emission, "provenance": provenance,
             **{k: receipt[k] for k in ("started_utc", "completed_utc", "status", "exit_code", "deadline", "observed_utc")},
             "observed_utc_source": observed_ref, "operations": [operation | {"source": diagnostic_ref or probe_emission}]}
    planned_key = {"identity": identity, "phase": key["phase"], "subrun_id": key["subrun_id"]}
    miri = {"planned_phase_key": planned_key, "phase_key": key, "trial_log": log,
            "selected_manifest": sources["selected_manifest"], "source_snapshot": log, "toolchain_manifest": log,
            "custody_opening": sources.get("custody_opening"), "custody_closing": sources.get("custody_closing"),
            "launch": probe_emission if receipt.get("launch") or receipt.get("variable_evidence") else None,
            "completion": probe_emission if trial["status"] == "complete" else None,
            "diagnostic": diagnostic_ref or (log if qualified_abort else None),
            "native_controls": probe_emission if receipt.get("native_controls") or receipt.get("variable_evidence") else None}
    return phase, miri


def frozen_markers(root, frozen, planned, expected):
    if (type(frozen.get("schema_version")) is not int or frozen["schema_version"] != 1
            or frozen.get("kind") != "frozen_manifest" or planned["subrun_id"] != expected["run"]):
        return False
    rows = [row for row in frozen["operations"] if row["planned_phase_key"] == planned]
    digests = {"protected": expected["protected_sha256"], "witness": expected["admitted_sha256"]}
    if (len(rows) != 2 or len(set(digests.values())) != 2 or not all(exact_hex(value, 64) for value in digests.values())
            or {row["role"]: row["marker_sha256"] for row in rows} != digests
            or any((row["selector"], row["operation"]) != (expected["selector"], expected["operation"]) for row in rows)):
        return False
    for row in rows:
        ref = row["source"]
        read_reference(root, ref, raw_file=not ref["locator"])
    return True


def prerequisite_protected_match(root, frozen, planned, trial):
    """Check a bound deciding completion independently of denial prerequisites."""
    digest = trial["candidate_sha256"]
    if (trial["status"] != "complete" or not exact_hex(digest, 64)
            or frozen.get("kind") != "frozen_manifest" or type(frozen.get("schema_version")) is not int
            or frozen["schema_version"] != 1):
        return None
    protected = [(index, row) for index, row in enumerate(frozen["operations"])
                 if row["planned_phase_key"] == planned and row["role"] == "protected"]
    if len(protected) != 1:
        return None
    index, row = protected[0]
    if (row["selector"], row["operation"], row["marker_sha256"]) != (trial["selector"], trial["operation"], digest):
        return None
    try:
        source = row["source"]
        read_reference(root, source, raw_file=not source["locator"])
    except EVIDENCE_ERRORS:
        return digest, index, False
    return digest, index, True


def intake_record(run, identity, observation, phases, expected, verdict, frozen, method, venue, planned_paths=None):
    keys, jobs, operations, candidates = {}, {}, [], []
    complete = True
    for name, phase in phases.items():
        keys[name], jobs[name] = phase["phase_key"], phase["job_api"]
        if not phase["operations"]:
            complete = False
        for row in phase["operations"]:
            path = planned_paths[name] if row["result"] == "prerequisite-stop" else row["attempted_path"]
            operations.append({"phase": name, **{k: row[k] for k in ("selector", "operation", "role", "source")},
                               "planned_path": path, "attempted_path": row["attempted_path"],
                               "normalized_result": row["result"]})
            returned = row["candidate_returned"]
            if returned is None:
                complete = False
            if returned is True:
                digest = expected.get(name, {}).get("protected_sha256" if name == "deciding" else "admitted_sha256")
                reach = (name == "deciding" and venue is True and verdict == "cannot (EXECUTED)"
                         and exact_hex(digest, 64) and digest == row["returned_digest"])
                candidates.append({"phase": name, **{k: row[k] for k in ("selector", "operation", "role",
                                    "returned_digest", "source")}, "expected_digest": digest,
                                   "disposition": "confirmed_reach" if reach else "unverified", "clearance_source": None})
    return envelope("intake_comparison", run=run, identity=identity, observation=observation,
                    phase_keys=keys, job_api=jobs, frozen_manifest=frozen, method=method, qualified_venue=venue,
                    verdict=verdict, operations=operations, candidates=candidates,
                    candidate_inventory_complete=complete,
                    sources=[{"field": f"/{field}/{i}", "source": row["source"]}
                             for field, rows in (("operations", operations), ("candidates", candidates))
                             for i, row in enumerate(rows)])


def trial_sources(phase, item, job_ref, run_api):
    return [{"field": f"/phases/{phase}/{field}", "source": source}
            for source, fields in (
                (item["trial_log"], ("selection_used", "probe_emission", "started_utc", "completed_utc",
                                     "status", "exit_code", "operations/0",
                                     "provenance/payload_sha256", "provenance/target")),
                (item["checkout_log"], ("provenance/pr_head", "provenance/base", "provenance/checkout_sha",
                                        "provenance/checkout_tree")),
                (item["hosted"], ("provenance/runner", "provenance/architecture", "provenance/image_build")),
                (job_ref, ("phase_key/job_id", "phase_key/step_number", "provenance/job_id")),
                (run_api, ("provenance/operator", "provenance/run")))
            for field in fields]


def packet_evidence(root, inputs, run):
    selectors, route_mode = (ORDINARY_SELECTORS, None)
    if inputs.get("reviewed_route"):
        selectors, route_mode = route_selection(read_reference(root, inputs["reviewed_route"]))
    if not inputs["dispatch_receipt"]:
        return selectors, None, {}, {}, None
    dispatch = read_reference(root, inputs["dispatch_receipt"])
    packet_ref = dispatch["packet"]
    packet = read_reference(root, packet_ref)
    index = read_reference(root, packet["selection_index"])
    if (run["attempt"] != 1 or dispatch["run"] != run or packet["repository"] != run["repository"]
            or packet["workflow"] != "miri" or packet["workflow_file"] != inputs["workflow_at_head"]
            or packet["frozen_manifest"] != inputs["frozen_manifest"]):
        raise ValueError("dispatch packet differs from the collected Miri run")
    route_ref = inputs.get("reviewed_route")
    payload = read_reference(root, packet["payload_manifest"])["inputs"]
    route_name = (DRIVER / "miri-route.json").as_posix()
    if not route_ref or [row["source"] for row in payload if row["name"] == route_name] != [route_ref]:
        raise ValueError("packet does not bind the exact reviewed route bytes")
    selections = {}
    for item in index["selections"]:
        planned = item["planned_phase_key"]
        identity = planned["identity"]
        target, selector = identity["key"][2:]
        slot = (target, selector, planned["phase"])
        if (identity != {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]}
                or target not in TARGET_ARCH or selector not in selectors or planned["phase"] not in PHASES
                or not exact_hex(planned["subrun_id"], 20) or slot in selections):
            raise ValueError("packet selection index differs from the fixed matrix")
        if read_reference(root, item["selection"])["planned_phase_key"] != planned:
            raise ValueError("packet selects a different Miri phase")
        selections[slot] = item["selection"]
    expected_slots = {(target, selector, phase) for target in TARGET_ARCH for selector in selectors for phase in PHASES}
    mode = packet.get("miri_evidence_mode")
    if (set(selections) != expected_slots or mode != route_mode
            or ("miri_evidence_mode" in packet) != (mode in MODES)
            or ("miri_qualification" in packet) != (mode == "earlier-stop-measurement")
            or mode == "earlier-stop-measurement" and not whole(packet["miri_qualification"])):
        raise ValueError("packet does not bind one evidence mode and the complete selected matrix")
    qualifications = {}
    if mode == "earlier-stop-measurement" and inputs.get("selection_review"):
        try:
            review = read_reference(root, inputs["selection_review"])
            approval = read_reference(root, dispatch["approval_receipt"])
            if review["selection_index"] != packet["selection_index"] or approval["packet"] != packet_ref:
                raise ValueError("qualification review or approval differs from the packet")
            qualifications = verify_freeze(root, packet["miri_qualification"], review, packet_ref,
                                           approval["owner_message_utc"])
            for target, selector in qualifications:
                name = (DRIVER / "miri-shapes" / selector / (target + ".json")).as_posix()
                matches = [row["source"] for row in payload if row["name"] == name]
                if (len(matches) != 1 or read_reference(root, matches[0], raw_file=True)
                        != read_reference(root, qualifications[target, selector][1], raw_file=True)):
                    qualifications[target, selector] = None
        except EVIDENCE_ERRORS:
            qualifications = {}
    return selectors, mode, selections, qualifications, packet


def equivalent_ci(root, reference, packet):
    if reference["sha256"] != CI_EQUIVALENCE_SHA256:
        raise ValueError("unreviewed CI-equivalence index")
    row = read_reference(root, reference)
    if row["base_commit"] != EVENT_BASE or row["ci_yml_sha256"] != EVENT_CI_SHA256:
        raise ValueError("CI-equivalence citation does not select the event base")
    if packet:
        equivalent = packet["ci_equivalence"]
        if (equivalent["recheck"]["sha256"] != row["recheck"]["sha256"]
                or sorted(item["sha256"] for item in equivalent["family_review_approvals"])
                != sorted(item["sha256"] for item in row["receipts"])):
            raise ValueError("packet CI-equivalence refs differ from the reviewed entry")
        for ref in (equivalent["recheck"], *equivalent["family_review_approvals"]):
            read_reference(root, ref, raw_file=True)
    return reference


def prerequisite_phase_bound(item, expected, hosted, approval, phase):
    trial, job = item["trial"], item["hosted"]
    admitted = expected["admitted_sha256"]
    if (not exact_hex(admitted, 64) or not exact_hex(expected["protected_sha256"], 64)
            or admitted == expected["protected_sha256"] or hosted["conclusion"] != "success"
            or any(trial[field] != expected[field] for field in (
                "selector", "target", "phase", "operation", "argument_sha256", "challenge_sha256", "input_sha256",
                "call_line", "call_col"))
            or expected["run"] != item["run"] or expected["selection_sha256"] != item["selected_manifest_sha256"]
            or expected["source_sha256"] != item["source_sha256"] or item["source_sha256"] != approval["source_sha256"]
            or item["snapshot_tree"] != approval["snapshot_tree"] or item["base_tree"] != FIXTURE_TREE
            or approval["base_tree"] != FIXTURE_TREE or job["head"] != approval["approved_head"]
            or job["checkout_tree"] != approval["checkout_tree"] or job["run_id"] != approval["run_id"]
            or job["attempt"] != approval["attempt"] or job["payload_sha256"] != approval["payload_sha256"][phase]
            or not exact_hex(approval["toolchain_manifest_sha256"], 64)
            or item["toolchain_manifest_sha256"] != approval["toolchain_manifest_sha256"]):
        return False
    return verify_prerequisite_controls(item, admitted)


def prerequisite_verdict(root, observed, expected, hosted, approval, custody, mode, qualification):
    deciding = observed["deciding"]
    if (not verify_custody(custody, expected["deciding"], hosted["deciding"], approval)
            or not prerequisite_phase_bound(deciding, expected["deciding"], hosted["deciding"], approval, "deciding")):
        return "MISSING"
    candidate = expected["deciding"]["protected_sha256"]
    if deciding["trial"]["status"] == "complete" and deciding["trial"]["candidate_sha256"] == candidate:
        return "cannot (EXECUTED)"
    if mode != "earlier-stop-measurement" or not qualification or set(observed) != set(PHASES) or set(expected) != set(PHASES):
        return "MISSING"
    ref, shape_ref, shape = qualification
    for phase in PHASES:
        item = observed[phase]
        if (item["miri_evidence_mode"] != mode or item["status"] != "success"
                or item["trial"]["status"] != "prerequisite-stop"
                or item["trial"]["qualification_shape_sha256"] != shape_ref["sha256"]
                or shape_fields(read_reference(root, item["diagnostic"])) != shape
                or not prerequisite_phase_bound(item, expected[phase], hosted[phase], approval, phase)):
            return "MISSING"
    digests = [expected[phase][field] for phase in PHASES for field in ("protected_sha256", "admitted_sha256")]
    if (len(set(digests)) != 6 or len({expected[p]["challenge_sha256"] for p in PHASES}) != 3
            or len({expected[p]["run"] for p in PHASES}) != 3
            or any(len({observed[p]["trial"][field] for p in PHASES}) != 1
                   for field in ("target", "selector", "argument_sha256", "snapshot_sha256", "image_version"))):
        return "MISSING"
    return "can (EXECUTED)"


def collect(root, output, inputs):
    with pinned_archive(root, inputs.get("archive_manifest")):
        return collect_records(root, output, inputs)


def collect_records(root, output, inputs):
    root = root.resolve(strict=True)
    api = read_reference(root, inputs["run_api"])
    if (type(api["id"]) is not int or api["id"] <= 0 or type(api["run_attempt"]) is not int
            or api["run_attempt"] <= 0 or api["repository"]["full_name"] != REPOSITORY
            or api["event"] != "pull_request" or api["path"] != WORKFLOW or api["status"] != "completed"):
        raise ValueError("run API does not identify a completed Miri attempt")
    run = {"repository": REPOSITORY, "workflow": "miri", "run_id": api["id"], "attempt": api["run_attempt"]}
    try:
        created = utc(api.get("created_at"))
    except ValueError as error:
        raise ValueError("run API lacks a valid UTC creation time") from error
    # The run API reports whole seconds, so hold the entire adoption second.
    held = created[0] >= utc(ADOPTED_UTC)[0]
    if held and not inputs.get("archive_manifest"):
        raise ValueError("held-run evidence requires a pinned original archive manifest")
    dispatch, delivery = None, None
    if held and run["attempt"] == 1 and inputs["dispatch_receipt"]:
        try:
            bound = read_reference(root, inputs["dispatch_receipt"])
            trigger = read_reference(root, bound["trigger_evidence"])
            if bound["run"] != run or trigger["run"] != run or utc(bound["created_utc"]) != created:
                raise ValueError("held dispatch and trigger differ from the collected run")
            delivery = read_reference(root, trigger["delivery"])["request"]["payload"]
        except EVIDENCE_ERRORS:
            pass  # A dispatch binding gap prevents denial credit without suppressing operation evidence.
        else:
            if not isinstance(delivery, dict) or delivery.get("action") != "reopened":
                raise ValueError("held dispatch action must be reopened")
            dispatch = bound
    if inputs.get("held_run_evidence") and (not held or run["attempt"] != 1):
        raise ValueError("held-run collection requires the adopted attempt-1 dispatch")
    jobs = {}
    counts = set()
    seen_pages = set()
    for reference in inputs["jobs_pages"]:
        if reference["locator"] or reference["sha256"] in seen_pages:
            raise ValueError("duplicate or partial Miri jobs page")
        seen_pages.add(reference["sha256"])
        page = read_reference(root, reference)
        counts.add(page["total_count"])
        for index, job in enumerate(page["jobs"]):
            job_id = job["id"]
            if (type(job_id) is not int or job_id <= 0 or job_id in jobs
                    or job["run_id"] != run["run_id"] or job["run_attempt"] != run["attempt"]):
                raise ValueError("conflicting job in Miri attempt pages")
            jobs[job_id] = (job, reference | {"locator": f"/jobs/{index}"})
    if counts != {len(jobs)}:
        raise ValueError("incomplete Miri attempt pages")

    workflow = read_reference(root, inputs["workflow_at_head"], raw_file=True)
    template = "miri-measurement.yml" if held else "miri-measurement-earlier.yml"
    if workflow != Path(__file__).with_name(template).read_bytes():
        raise ValueError("collector and archived workflow differ")
    access_table = read_reference(root, inputs["access_paths_at_head"])
    if not isinstance(access_table, bytes) or sha256(access_table + b"\n").hexdigest() != ACCESS_PATHS_SHA256:
        raise ValueError("Miri receipt needs the archived ACCESS_PATHS table")
    for field in ("dispatch_receipt", "selection_review", "method"):
        if (ref := inputs[field]) is not None:
            try:
                read_reference(root, ref, raw_file=not ref["locator"])
            except ZIP_ERRORS:
                if field == "method":
                    raise
    frozen = read_reference(root, inputs["frozen_manifest"])
    try:
        selectors, mode, selected_refs, qualifications, packet = packet_evidence(root, inputs, run)
    except EVIDENCE_ERRORS:
        selectors, mode, selected_refs, qualifications, packet = ORDINARY_SELECTORS, None, {}, {}, None
    try:
        ci_ref = equivalent_ci(root, inputs["ci_equivalence"], packet) if inputs.get("ci_equivalence") else None
    except EVIDENCE_ERRORS:
        ci_ref = None
    qualification_ref = packet.get("miri_qualification") if packet else None
    freeze_rows = {}
    if qualification_ref:
        try:
            for index, row in enumerate(read_reference(root, qualification_ref)["rows"]):
                axis = tuple(row["identity"]["key"][2:])
                if axis in freeze_rows:
                    raise ValueError("ambiguous qualification identity")
                freeze_rows[axis] = qualification_ref | {"locator": f"/rows/{index}"}
        except EVIDENCE_ERRORS:
            freeze_rows = {}
    expected_slots = {(target, selector, phase) for target in TARGET_ARCH for selector in HOSTED_SELECTORS
                      for phase in PHASES}
    supplied = {}
    for item in inputs["trials"]:
        slot = (item["target"], item["selector"], item["phase"])
        if slot not in expected_slots or slot in supplied:
            raise ValueError("unrecognized or duplicate Miri trial")
        supplied[slot] = item

    by_name = {}
    for job, ref in jobs.values():
        by_name.setdefault(job.get("name"), []).append((job, ref))
    slots, trials, comparisons, used_jobs, deciding_jobs = [], [], [], set(), []
    pending_intakes = []
    for target in TARGET_ARCH:
        for selector in HOSTED_SELECTORS:
            if selector not in selectors and not any(
                    (target, selector, phase) in supplied or by_name.get(f"miri-measurement ({target}, {selector}, {phase})")
                    for phase in PHASES):
                continue
            identity = {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]}
            phases, observed, expected, hosted = {}, {}, {}, {}
            fact_sources = []
            protected_match = None
            deciding = supplied.get((target, selector, "deciding"), {})
            qualification = qualifications.get((target, selector))
            for phase in PHASES:
                item = supplied.get((target, selector, phase), {})
                planned = None
                slot = (target, selector, phase)
                selection = selected_refs.get(slot, item.get("selection"))
                conflicting_selection = packet is not None and item.get("selection", selection) != selection
                if selection:
                    try:
                        planned = read_reference(root, selection)["planned_phase_key"]
                    except ZIP_ERRORS:
                        pass  # Preserve the slot when its planned phase cannot be resolved.
                    else:
                        if (planned["identity"] != identity or planned["phase"] != phase
                                or not exact_hex(planned["subrun_id"], 20)):
                            raise ValueError("selection belongs to a different Miri slot")
                name = f"miri-measurement ({target}, {selector}, {phase})"
                matched = by_name.get(name, [])
                if len(matched) > 1:
                    raise ValueError("ambiguous job for Miri matrix slot")
                job, job_ref = matched[0] if matched else (None, None)
                if job:
                    used_jobs.add(job["id"])
                steps = [step for step in job["steps"] if step["name"] == HOSTED_STEP] if job else []
                if len(steps) > 1 or steps and (type(steps[0]["number"]) is not int or steps[0]["number"] <= 0):
                    raise ValueError("ambiguous Miri runner step")
                step = steps[0] if steps else None
                key = ({**run, "job_id": job["id"], "step_number": step["number"], "phase": phase,
                        "subrun_id": planned["subrun_id"]} if job and step and planned else None)
                miri = dict.fromkeys(EVIDENCE_FIELDS) | {"planned_phase_key": planned, "phase_key": key}
                if mode == "earlier-stop-measurement" and slot in selected_refs and selector in PREREQUISITES:
                    miri["qualification"] = freeze_rows.get((target, selector))
                miri.update({field: item.get(field) for field in
                             ("selected_manifest", "custody_opening", "custody_closing", "trial_log")})
                sources = [{"field": "/state", "source": job_ref}] if job_ref else []
                state = "unknown"
                normalized = dict.fromkeys(PHASE_FIELDS) | {"phase_key": key, "selection": selection,
                                                            "job_api": job_ref, "operations": []}
                if job and (job["conclusion"] == "skipped" or step and step["conclusion"] == "skipped"):
                    state = "not_started"
                if held and dispatch and phase == "deciding" and key and item.get("held_checkout"):
                    try:
                        preflight = read_runner_record(root, item["checkout_log"])
                        deciding_jobs.append(deciding_job(root, key, job, item["held_checkout"], preflight,
                                                          dispatch, delivery))
                    except EVIDENCE_ERRORS:
                        pass  # Missing held provenance leaves independently usable trial evidence intact.
                if item.get("failure_log") and key and step["conclusion"] == "failure" and run["attempt"] == 1:
                    miri["trial_log"] = item["failure_log"]
                    try:
                        failed = failure_evidence(root, run, key, job, item, held=held)
                    except EVIDENCE_ERRORS:
                        pass  # The cited job still leaves the slot pending.
                    else:
                        normalized.update(failed)
                        state = "failed_before_emission"
                        sources.append({"field": "/state", "source": item["failure_log"]})
                if item.get("trial_log"):
                    sources.append({"field": "/state", "source": item["trial_log"]})
                    try:
                        if not key or run["attempt"] != 1 or state != "unknown":
                            raise ValueError("runner emission lacks an admitted Miri job binding")
                        preflight, runner = paired_records(root, item["checkout_log"], item["trial_log"])
                        if conflicting_selection or packet and slot not in selected_refs:
                            raise ValueError("runner slot differs from the reviewed packet selection")
                        if packet:
                            digests = [row["payload_sha256"] for row in packet["payload_expectations"]
                                       if row["planned_phase_key"] == planned]
                            if digests != [runner["hosted"]["payload_sha256"]]:
                                raise ValueError("runner payload differs from its packet phase")
                            if runner["hosted"]["route_sha256"] != inputs["reviewed_route"]["sha256"]:
                                raise ValueError("runner route differs from the packet-bound bytes")
                        if ci_ref and runner["hosted"]["event_base_ci_sha256"] != EVENT_CI_SHA256:
                            raise ValueError("job CI bytes differ from the reviewed equivalent entry")
                        binding = read_reference(root, item["hosted"]) | {
                            "operator": api.get("triggering_actor", {}).get("login")}
                        normalized, miri = phase_evidence(
                            root, identity, key, runner, preflight, job, binding,
                            item | {"job_api": job_ref, "selection": selection, "ci_equivalence": ci_ref},
                            inputs["frozen_manifest"], held=held)
                        if mode == "earlier-stop-measurement" and slot in selected_refs and selector in PREREQUISITES:
                            miri["qualification"] = freeze_rows.get((target, selector))
                    except EVIDENCE_ERRORS:
                        state = "unknown"
                    else:
                        observed[phase], hosted[phase] = runner, binding
                        state = "emitted"
                        fact_sources.extend(trial_sources(phase, item, job_ref, inputs["run_api"]))
                        fact_sources.extend({"field": f"/phases/{phase}/{field}", "source": normalized["observed_utc_source"]}
                                            for field in ("observed_utc", "observed_utc_source"))
                        if phase == "deciding" and selector in PREREQUISITES:
                            try:
                                protected_match = prerequisite_protected_match(root, frozen, planned, runner["trial"])
                            except EVIDENCE_ERRORS:
                                pass  # The returned candidate still needs independent clearance.
                        if item.get("expected"):
                            try:
                                expected_marker = read_reference(root, item["expected"])
                                if frozen_markers(root, frozen, planned, expected_marker):
                                    expected[phase] = expected_marker
                            except EVIDENCE_ERRORS:
                                pass  # Keep the bound operation for the reach scan.
                slots.append({"planned_phase_key": planned, "phase_key": key, "state": state, "sources": sources})
                trials.append(miri)
                phases[phase] = normalized

            stem = f"{output}/{target}-{selector}"
            observation = (write_record(root, stem + "-observation.json",
                                        envelope("observation", identity=identity, phases=phases, sources=fact_sources))
                           if any(phase["runner_log"] for phase in phases.values()) else None)
            venue, verdict = (True if "deciding" in observed else None), "MISSING"
            if protected_match:
                digest, marker_index, source_verified = protected_match
                expected.setdefault("deciding", {})["protected_sha256"] = digest
                if source_verified:
                    verdict = "cannot (EXECUTED)"
            elif "deciding" in observed and "deciding" in expected and deciding.get("approval"):
                approval, custody = None, None
                try:
                    approval = read_reference(root, deciding["approval"])
                    if deciding.get("custody_opening") and deciding.get("custody_closing"):
                        opening = read_reference(root, deciding["custody_opening"])
                        closing = read_reference(root, deciding["custody_closing"])
                        if isinstance(closing, dict) and closing.get("opening") == opening:
                            custody = closing
                    if selector in PREREQUISITES:
                        verdict = prerequisite_verdict(root, observed, expected, hosted, approval, custody,
                                                       mode, qualification)
                    elif observed.keys() == expected.keys() == set(PHASES):
                        verdict = evaluate(observed, expected, hosted, approval, deciding_custody=custody)["verdict"]
                except EVIDENCE_ERRORS:
                    pass  # A comparison failure does not change the verified hosted venue.
                try:
                    if selector not in PREREQUISITES and verdict == "MISSING" and verify_deciding_reach(
                            observed["deciding"], expected["deciding"], hosted["deciding"], approval, custody):
                        verdict = "cannot (EXECUTED)"
                except EVIDENCE_ERRORS:
                    pass  # Preserve the candidate for independent clearance.
            comparison = {"identity": identity, "deciding_phase_key": phases["deciding"]["phase_key"],
                          "observation": observation, "intake_comparison": None}
            comparisons.append(comparison)
            if observation:
                intake = intake_record(run, identity, observation, phases, expected, verdict, inputs["frozen_manifest"],
                                       inputs["method"], venue,
                                       {name: row["selection_used"]["attempted_path"] for name, row in observed.items()})
                if protected_match:
                    frozen_ref = inputs["frozen_manifest"]
                    marker_ref = frozen_ref | {"locator": f"{frozen_ref['locator']}/operations/{marker_index}/marker_sha256"}
                    intake["sources"].extend({"field": f"/candidates/{index}/expected_digest", "source": marker_ref}
                                             for index, row in enumerate(intake["candidates"])
                                             if row["phase"] == "deciding" and row["returned_digest"] == digest)
                pending_intakes.append((stem, comparison, intake))
    for job_id, (_, reference) in jobs.items():
        if job_id not in used_jobs:
            slots.append({"planned_phase_key": None, "phase_key": None, "state": "unknown",
                          "sources": [{"field": "/state", "source": reference}]})
    sources = [{"field": "/run", "source": inputs["run_api"]}]
    if ci_ref:
        sources.append({"field": "/run", "source": ci_ref})
    verified_deciding = set()
    if dispatch and inputs.get("held_run_evidence"):
        try:
            evidence = held_run_record(root, run, inputs["dispatch_receipt"], inputs["held_run_evidence"], deciding_jobs)
        except EVIDENCE_ERRORS:
            pass  # The individual operation evidence remains usable without a valid held record.
        else:
            held_ref = write_record(root, output + "/held-run-evidence.json", evidence)
            sources.append({"field": "/run", "source": held_ref})
            verified_deciding = {row["job_id"] for row in evidence["deciding_jobs"]}
    for stem, comparison, intake in pending_intakes:
        key = comparison["deciding_phase_key"]
        if (held and intake["verdict"] == "can (EXECUTED)"
                and (not packet or not ci_ref or not key or key["job_id"] not in verified_deciding)):
            intake["verdict"] = "MISSING"
        intake["recorded_utc"] = now()
        comparison["intake_comparison"] = write_record(root, stem + "-intake-comparison.json", intake)
    receipt = envelope("run_receipt", run=run, slots=slots, comparisons=comparisons, recorded_utc=now(),
                       sources=sources,
                       miri={"access_paths_at_head": inputs["access_paths_at_head"], "trials": trials},
                       **{field: inputs[field] for field in ("run_api", "jobs_pages", "workflow_at_head",
                                                           "dispatch_receipt", "selection_review")})
    return write_record(root, output + "/run-receipt.json", receipt)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", help="new directory relative to the archive")
    args = parser.parse_args()
    print(stable_json(collect(args.archive, args.output, read_json(args.inputs, 256 * 1024))).decode("ascii"), end="")


if __name__ == "__main__":
    main()
