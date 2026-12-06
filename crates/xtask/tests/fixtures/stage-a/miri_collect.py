# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Normalize archived Miri jobs and write standalone SI-L evidence offline."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
from zipfile import ZipFile

from fixtures import read_json, small_regular_file, stable_json, strict_object, write_new
from miri_compare import evaluate, exact_hex, verify_deciding_reach
from miri_custody import now, utc
from miri_records import (
    EVENT_BASE, FIXTURE_SOURCE, FIXTURE_TREE, FIXTURE_TEST, HOSTED_SELECTORS, HOSTED_STEP,
    PHASES, SELECTOR_OP, TARGET_ARCH, variable_command,
)
from miri_run import CAPTURE_CAP, DRIVER, WORKFLOW, validate_selection

REPOSITORY = "ironafs/ironafs"
MAX_ARCHIVE_BYTES = 64 * 1024 * 1024
ACCESS_PATHS_SHA256 = "6b325f9e5707de75c460e17b06a2dfd5ee41643aae2d19a15529f1cdd582e05d"
EVIDENCE_FIELDS = ("trial_log", "selected_manifest", "source_snapshot", "toolchain_manifest",
                   "custody_opening", "custody_closing", "launch", "completion", "diagnostic", "native_controls")
PHASE_FIELDS = ("phase_key", "selection", "selection_used", "job_api", "runner_log", "probe_emission",
                "provenance", "started_utc", "completed_utc", "status", "exit_code", "deadline",
                "observed_utc", "observed_utc_source", "operations")


def envelope(kind, **fields):
    return {"schema_version": 1, "kind": kind, **fields}


def archive_path(root, name):
    if not isinstance(name, str):
        raise ValueError("invalid archive path")
    relative = PurePosixPath(name)
    path = root.resolve() / relative
    if (not relative.parts or relative.is_absolute() or ".." in relative.parts or relative.as_posix() != name
            or "\\" in name or path.resolve() != path):
        raise ValueError("invalid archive path")
    return path


def decode_json(raw):
    def invalid_constant(_):
        raise ValueError("invalid JSON number")

    return json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object, parse_constant=invalid_constant)


def read_reference(root, reference, *, raw_file=False):
    if (not isinstance(reference, dict) or reference.keys() != {"path", "member", "locator", "sha256"}
            or not exact_hex(reference["sha256"], 64) or not isinstance(reference["locator"], str)):
        raise ValueError("invalid evidence reference")
    raw = small_regular_file(archive_path(root, reference["path"]), MAX_ARCHIVE_BYTES)
    if sha256(raw).hexdigest() != reference["sha256"]:
        raise ValueError("evidence digest differs from archived bytes")
    member = reference["member"]
    if member not in (None, ""):
        archive_path(root, member)
        with ZipFile(BytesIO(raw)) as archive:
            matches = [item for item in archive.infolist() if item.filename == member]
            if len(matches) != 1 or matches[0].is_dir() or matches[0].file_size > MAX_ARCHIVE_BYTES:
                raise ValueError("invalid evidence archive member")
            raw = archive.read(matches[0])
    locator = reference["locator"]
    if raw_file:
        if locator:
            raise ValueError("expected whole-file evidence")
        return raw
    if match := re.fullmatch(r"L([1-9][0-9]*)-L([1-9][0-9]*)", locator):
        first, last = map(int, match.groups())
        lines = raw.splitlines()
        if not first <= last <= len(lines):
            raise ValueError("invalid evidence line range")
        return b"\n".join(lines[first - 1:last])
    value = decode_json(raw)
    if locator:
        if not locator.startswith("/") or re.search(r"~(?![01])", locator):
            raise ValueError("invalid evidence JSON pointer")
        for token in locator[1:].split("/"):
            token = token.replace("~1", "/").replace("~0", "~")
            if isinstance(value, list):
                if not re.fullmatch(r"0|[1-9][0-9]*", token) or int(token) >= len(value):
                    raise ValueError("invalid evidence array pointer")
                value = value[int(token)]
            elif isinstance(value, dict) and token in value:
                value = value[token]
            else:
                raise ValueError("unresolved evidence JSON pointer")
    return value


def write_record(root, name, record):
    raw = (json.dumps(record, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False) + "\n").encode("utf-8")
    write_new(archive_path(root, name), raw)
    return {"path": name, "member": "", "locator": "", "sha256": sha256(raw).hexdigest()}


def runner_record(root, reference):
    if not re.fullmatch(r"L([1-9][0-9]*)-L\1", reference["locator"]):
        raise ValueError("runner record must cite one exact log line")
    line = read_reference(root, reference)
    line = re.sub(rb"^[0-9T:.\-]+Z ", b"", line, count=1)
    if not line or len(line) > 16384:
        raise ValueError("invalid runner record extent")
    return decode_json(line)


def paired_records(root, preflight_ref, result_ref):
    preflight, result = runner_record(root, preflight_ref), runner_record(root, result_ref)
    if (any(preflight_ref[field] != result_ref[field] for field in ("path", "member", "sha256"))
            or int(preflight_ref["locator"].split("-")[0][1:]) >= int(result_ref["locator"].split("-")[0][1:])):
        raise ValueError("Miri preflight must precede the result in one step log")
    return preflight, result


def failure_evidence(root, run, key, job, item):
    preflight, failure = paired_records(root, item["checkout_log"], item["failure_log"])
    runner = preflight["hosted"]
    if (type(preflight.get("schema_version")) is not int or preflight["schema_version"] != 1
            or type(failure.get("schema_version")) is not int or failure["schema_version"] != 1
            or preflight["kind"] != "miri_checkout" or failure["kind"] != "miri_failure"
            or preflight["run"] != key["subrun_id"] or failure["run"] != key["subrun_id"]
            or runner != failure["hosted"] or runner["repository"] != run["repository"]
            or runner["run_id"] != str(run["run_id"]) or runner["attempt"] != str(run["attempt"])
            or runner["base"] != EVENT_BASE or runner["pull_request"] != "311"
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


def phase_evidence(root, identity, key, receipt, checkout, job, hosted, sources, frozen):
    target, selector = identity["key"][2:]
    trial, runner = receipt["trial"], receipt["hosted"]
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
            or runner["event_action"] not in {"synchronize", "reopened"}
            or any(runner[field] != hosted[field] for field in ("repository", "pull_request", "run_id", "attempt",
                   "head", "base", "checkout", "checkout_tree", "runner", "architecture", "image_version"))
            or runner["runner"] != "ubuntu-24.04" or runner["architecture"] != "x86_64"
            or not any(step["number"] == key["step_number"] and step["name"] == HOSTED_STEP
                       and step["conclusion"] == "success"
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
    if SELECTOR_OP[selector] == "file" and receipt.get("launch") != {
            "body_id": FIXTURE_TEST, "input_sha256": trial["input_sha256"], "argument_sha256": argument_digest,
            "snapshot_sha256": snapshot_digest}:
        raise ValueError("Miri file launch does not bind the selected operation")
    start, end = utc(receipt["started_utc"]), utc(receipt["completed_utc"])
    if (hosted["started_utc"] != job["started_at"] or hosted["completed_utc"] != job["completed_at"]
            or not utc(job["started_at"]) <= utc(checkout["recorded_utc"]) <= start <= end <= utc(job["completed_at"])):
        raise ValueError("Miri phase is outside the preflight and job timeline")
    frame = receipt["observed_utc_source"]
    qualified_abort = trial["status"] == "abort-qualified"
    expected_frame = "diagnostic" if qualified_abort else "post"
    if (trial["status"] not in {"abort-qualified", "complete"} or receipt["status"] != "success"
            or not isinstance(frame, dict) or frame.keys() != {"observed_utc", "frame", "byte_offset"}
            or frame["frame"] != expected_frame or type(frame["byte_offset"]) is not int
            or not 0 <= frame["byte_offset"] < CAPTURE_CAP or receipt["observed_utc"] != frame["observed_utc"]
            or not start <= utc(frame["observed_utc"]) <= end or receipt["deadline"] is not None
            or type(receipt["exit_code"]) is not int or (receipt["exit_code"] == 0) == qualified_abort):
        raise ValueError("Miri phase lacks a qualified, in-phase receiver emission")
    log = sources["trial_log"]
    if qualified_abort:
        if (SELECTOR_OP[selector] != "file" or not 1 <= receipt["exit_code"] <= 123
                or not exact_hex(trial["qualification_shape_sha256"], 64)
                or receipt.get("diagnostic") != {"shape_sha256": trial["qualification_shape_sha256"],
                                                 "exit_code": receipt["exit_code"], "frame": frame}):
            raise ValueError("Miri file abort lacks its frozen diagnostic")
    result = trial["observation"]
    operation = receipt["operation"]
    expected_candidate = (True if result == "unrecognized" or result.startswith("candidate:")
                          else False if result == "absent" else None)
    if (operation != {"selector": selector, "operation": SELECTOR_OP[selector], "role": "protected",
                      "attempted_path": selected["argument"], "result": "denied" if qualified_abort else result,
                      "candidate_returned": expected_candidate, "returned_digest": trial["candidate_sha256"]}
            or operation["candidate_returned"] is not expected_candidate or qualified_abort and result != "absent"
            or not (result in {"absent", "error", "unrecognized"} and trial["candidate_sha256"] is None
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
    phase = {"phase_key": key, "selection": sources["selection"], "selection_used": log,
             "job_api": api, "runner_log": log, "probe_emission": log, "provenance": provenance,
             **{k: receipt[k] for k in ("started_utc", "completed_utc", "status", "exit_code", "deadline", "observed_utc")},
             "observed_utc_source": log, "operations": [operation | {"source": log}]}
    planned_key = {"identity": identity, "phase": key["phase"], "subrun_id": key["subrun_id"]}
    miri = {"planned_phase_key": planned_key, "phase_key": key, "trial_log": log,
            "selected_manifest": sources["selected_manifest"], "source_snapshot": log, "toolchain_manifest": log,
            "custody_opening": sources.get("custody_opening"), "custody_closing": sources.get("custody_closing"),
            "launch": log if receipt.get("launch") or receipt.get("variable_evidence") else None,
            "completion": log if trial["status"] == "complete" else None, "diagnostic": log if qualified_abort else None,
            "native_controls": log if receipt.get("native_controls") or receipt.get("variable_evidence") else None}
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


def intake_record(run, identity, observation, phases, expected, verdict, frozen, method, venue):
    keys, jobs, operations, candidates = {}, {}, [], []
    complete = True
    for name, phase in phases.items():
        keys[name], jobs[name] = phase["phase_key"], phase["job_api"]
        if not phase["operations"]:
            complete = False
        for row in phase["operations"]:
            path = row["attempted_path"]  # phase_evidence verified it against the frozen selection.
            operations.append({"phase": name, **{k: row[k] for k in ("selector", "operation", "role", "source")},
                               "planned_path": path, "attempted_path": path, "normalized_result": row["result"]})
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
                    candidate_inventory_complete=complete, recorded_utc=now(),
                    sources=[{"field": f"/{field}/{i}", "source": row["source"]}
                             for field, rows in (("operations", operations), ("candidates", candidates))
                             for i, row in enumerate(rows)])


def trial_sources(phase, item, job_ref, run_api):
    return [{"field": f"/phases/{phase}/{field}", "source": source}
            for source, fields in (
                (item["trial_log"], ("selection_used", "probe_emission", "started_utc", "completed_utc",
                                     "status", "exit_code", "observed_utc", "observed_utc_source", "operations/0",
                                     "provenance/payload_sha256", "provenance/target")),
                (item["checkout_log"], ("provenance/pr_head", "provenance/base", "provenance/checkout_sha",
                                        "provenance/checkout_tree")),
                (item["hosted"], ("provenance/runner", "provenance/architecture", "provenance/image_build")),
                (job_ref, ("phase_key/job_id", "phase_key/step_number", "provenance/job_id")),
                (run_api, ("provenance/operator", "provenance/run")))
            for field in fields]


def collect(root, output, inputs):
    root = root.resolve(strict=True)
    api = read_reference(root, inputs["run_api"])
    if (type(api["id"]) is not int or api["id"] <= 0 or type(api["run_attempt"]) is not int
            or api["run_attempt"] <= 0 or api["repository"]["full_name"] != REPOSITORY
            or api["event"] != "pull_request" or api["path"] != WORKFLOW or api["status"] != "completed"):
        raise ValueError("run API does not identify a completed Miri attempt")
    run = {"repository": REPOSITORY, "workflow": "miri", "run_id": api["id"], "attempt": api["run_attempt"]}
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
    if workflow != Path(__file__).with_name("miri-measurement.yml").read_bytes():
        raise ValueError("collector and archived workflow differ")
    access_table = read_reference(root, inputs["access_paths_at_head"])
    if not isinstance(access_table, bytes) or sha256(access_table + b"\n").hexdigest() != ACCESS_PATHS_SHA256:
        raise ValueError("Miri receipt needs the archived ACCESS_PATHS table")
    for field in ("dispatch_receipt", "selection_review", "method"):
        if (ref := inputs[field]) is not None:
            read_reference(root, ref, raw_file=not ref["locator"])
    frozen = read_reference(root, inputs["frozen_manifest"])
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
    slots, trials, comparisons, used_jobs = [], [], [], set()
    for target in TARGET_ARCH:
        for selector in HOSTED_SELECTORS:
            identity = {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]}
            phases, observed, expected, hosted = {}, {}, {}, {}
            fact_sources = []
            deciding = supplied.get((target, selector, "deciding"), {})
            for phase in PHASES:
                item = supplied.get((target, selector, phase), {})
                planned = None
                if selection := item.get("selection"):
                    planned = read_reference(root, selection)["planned_phase_key"]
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
                miri.update({field: item.get(field) for field in
                             ("selected_manifest", "custody_opening", "custody_closing", "trial_log")})
                sources = [{"field": "/state", "source": job_ref}] if job_ref else []
                state = "unknown"
                normalized = dict.fromkeys(PHASE_FIELDS) | {"phase_key": key, "selection": selection,
                                                            "job_api": job_ref, "operations": []}
                if job and (job["conclusion"] == "skipped" or step and step["conclusion"] == "skipped"):
                    state = "not_started"
                if item.get("failure_log") and key and step["conclusion"] == "failure" and run["attempt"] == 1:
                    miri["trial_log"] = item["failure_log"]
                    try:
                        failed = failure_evidence(root, run, key, job, item)
                    except (ValueError, OSError, KeyError, TypeError):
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
                        binding = read_reference(root, item["hosted"]) | {
                            "operator": api.get("triggering_actor", {}).get("login")}
                        normalized, miri = phase_evidence(
                            root, identity, key, runner, preflight, job, binding, item | {"job_api": job_ref},
                            inputs["frozen_manifest"])
                    except (ValueError, OSError, KeyError, TypeError):
                        state = "unknown"
                    else:
                        observed[phase], hosted[phase] = runner, binding
                        state = "emitted"
                        fact_sources.extend(trial_sources(phase, item, job_ref, inputs["run_api"]))
                        if item.get("expected"):
                            expected_marker = read_reference(root, item["expected"])
                            if frozen_markers(root, frozen, planned, expected_marker):
                                expected[phase] = expected_marker
                slots.append({"planned_phase_key": planned, "phase_key": key, "state": state, "sources": sources})
                trials.append(miri)
                phases[phase] = normalized

            stem = f"{output}/{target}-{selector}"
            observation = (write_record(root, stem + "-observation.json",
                                        envelope("observation", identity=identity, phases=phases, sources=fact_sources))
                           if any(phase["runner_log"] for phase in phases.values()) else None)
            venue, verdict = None, "MISSING"
            if "deciding" in observed and "deciding" in expected and deciding.get("approval"):
                approval = read_reference(root, deciding["approval"])
                custody = None
                if deciding.get("custody_opening") and deciding.get("custody_closing"):
                    opening = read_reference(root, deciding["custody_opening"])
                    closing = read_reference(root, deciding["custody_closing"])
                    if isinstance(closing, dict) and closing.get("opening") == opening:
                        custody = closing
                try:
                    if observed.keys() == expected.keys() == set(PHASES):
                        verdict = evaluate(observed, expected, hosted, approval, deciding_custody=custody)["verdict"]
                        venue = True
                except (ValueError, KeyError, TypeError):
                    venue = False
                try:
                    if verdict == "MISSING" and verify_deciding_reach(
                            observed["deciding"], expected["deciding"], hosted["deciding"], approval, custody):
                        verdict, venue = "cannot (EXECUTED)", True
                except (ValueError, KeyError, TypeError):
                    pass  # Preserve the candidate for independent clearance.
            comparison = (write_record(root, stem + "-intake-comparison.json",
                                       intake_record(run, identity, observation, phases, expected, verdict,
                                                     inputs["frozen_manifest"], inputs["method"], venue))
                          if observation else None)
            comparisons.append({"identity": identity, "deciding_phase_key": phases["deciding"]["phase_key"],
                                "observation": observation, "intake_comparison": comparison})
    for job_id, (_, reference) in jobs.items():
        if job_id not in used_jobs:
            slots.append({"planned_phase_key": None, "phase_key": None, "state": "unknown",
                          "sources": [{"field": "/state", "source": reference}]})
    receipt = envelope("run_receipt", run=run, slots=slots, comparisons=comparisons, recorded_utc=now(),
                       sources=[{"field": "/run", "source": inputs["run_api"]}],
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
