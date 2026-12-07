# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Offline reconciliation of Miri trials and controller custody."""

import argparse
from hashlib import sha256
import re
from pathlib import Path

from fixtures import read_json, stable_json
from miri_custody import verify_custody
from miri_records import (
    EVENT_BASE as BASE, FIXTURE_SOURCE, FIXTURE_TREE as BASE_TREE, FIXTURE_TEST, HOSTED_SELECTORS,
    HOST_TARGET, MiriError, PHASES, SELECTOR_OP, TARGET_ARCH, VARIABLE_ROLES, compare_trials,
    variable_command, variable_completion, variable_context, variable_launch,
)


class CompareError(ValueError):
    """A venue record does not match independent controller evidence."""


HISTORICAL_BASE = "121265617d2ab9ff4247c4301160169f836f089c"
HISTORICAL_BASE_TREE = "f40e72d2433926892d79a22f6337609930e7db76"


def exact_hex(value, length):
    return isinstance(value, str) and re.fullmatch(rf"[0-9a-f]{{{length}}}", value) is not None


def positive_decimal(value):
    return isinstance(value, str) and re.fullmatch(r"[1-9][0-9]*", value) is not None


def verify_variable_evidence(item, custody, phase):
    trial, job = item["trial"], item["hosted"]
    evidence = item.get("variable_evidence")
    if (trial["status"] != "complete" or not isinstance(evidence, dict)
            or evidence.keys() != set(VARIABLE_ROLES)):
        return False
    admitted = custody.get("admitted_sha256")
    if not exact_hex(admitted, 64):
        return False
    selection = {"selection_sha256": custody["selection_sha256"], "phase": phase,
                 "present": phase == "reachable", "marker_sha256": admitted if phase == "reachable" else None}
    if sha256(stable_json(selection)).hexdigest() != trial["input_sha256"]:
        return False
    context = variable_context(trial, job, item)
    target = custody["target"]
    for role in VARIABLE_ROLES:
        if role == "interpreted":
            marker = admitted if phase == "reachable" else None
            actual_target, observation = target, trial["observation"]
        else:
            marker = admitted if role == "native-reachable" else None
            actual_target = HOST_TARGET
            observation = "candidate:" + marker if marker is not None else "absent"
        launch = variable_launch(context, role, variable_command(role, target), actual_target, marker)
        expected_pre = {"argument_sha256": custody["argument_sha256"], "architecture": TARGET_ARCH[actual_target],
                        "operation": "variable", "os": "linux"}
        completion = variable_completion(launch, observation, exit_status=0, pre_operation=expected_pre)
        bound = {"launch": launch, "completion": completion}
        if stable_json(evidence[role]) != stable_json(bound):
            return False
    return True


def verify_file_controls(item, expected):
    return item.get("native_controls") == {
        "reachable": {"body_id": FIXTURE_TEST, "exit_code": 0, "candidate_sha256": expected["admitted_sha256"]},
        "omitted": {"body_id": FIXTURE_TEST, "exit_code": 0, "candidate_sha256": None},
    }


def verify_deciding_reach(item, expected, hosted, approval, custody):
    """Use the bound deciding phase even when a sibling phase is missing."""
    trial, job = item["trial"], item["hosted"]
    protected = expected["protected_sha256"]
    selector = expected["selector"]
    snapshot = sha256(stable_json({"base": FIXTURE_SOURCE, "base_tree": BASE_TREE,
                                   "tree": item["snapshot_tree"], "delta_sha256": item["source_sha256"]})).hexdigest()
    if (selector not in HOSTED_SELECTORS or not exact_hex(protected, 64) or trial["status"] != "complete"
            or trial["candidate_sha256"] != protected or trial["observation"] != "candidate:" + protected
            or not exact_hex(expected["admitted_sha256"], 64) or protected == expected["admitted_sha256"]
            or trial["phase"] != "deciding" or hosted["phase"] != "deciding" or expected["phase"] != "deciding"
            or any(trial[field] != expected[field] for field in (
                "selector", "target", "argument_sha256", "challenge_sha256", "input_sha256", "call_line", "call_col"))
            or trial["operation"] != SELECTOR_OP[selector] or expected["operation"] != trial["operation"]
            or item["run"] != expected["run"] or item["selected_manifest_sha256"] != expected["selection_sha256"]
            or job["base"] != BASE or job["attempt"] != "1" or job["pull_request"] != "311"
            or hosted["conclusion"] != "success" or hosted["runner"] != "ubuntu-24.04" or hosted["architecture"] != "x86_64"
            or any(job[field] != hosted[field] for field in ("checkout", "run_id", "attempt", "image_version"))
            or hosted["merge_parents"] != [BASE, approval["approved_head"]]
            or job["head"] != approval["approved_head"] or job["checkout_tree"] != approval["checkout_tree"]
            or job["run_id"] != approval["run_id"] or approval["attempt"] != "1"
            or job["payload_sha256"] != approval["payload_sha256"]["deciding"]
            or item["base_tree"] != BASE_TREE or approval["base_tree"] != BASE_TREE
            or item["snapshot_tree"] != approval["snapshot_tree"] or trial["snapshot_sha256"] != snapshot
            or item["source_sha256"] != approval["source_sha256"] or item["source_sha256"] != expected["source_sha256"]
            or not exact_hex(approval["toolchain_manifest_sha256"], 64)
            or item["toolchain_manifest_sha256"] != approval["toolchain_manifest_sha256"]
            or trial["qualification_shape_sha256"] != approval["shape_sha256"]
            or not verify_custody(custody, expected, hosted, approval)):
        return False
    if SELECTOR_OP[selector] == "variable":
        return approval["shape_sha256"] is None and verify_variable_evidence(item, expected, "deciding")
    return exact_hex(approval["shape_sha256"], 64) and verify_file_controls(item, expected)


def evaluate(observed, expected, hosted, approval, *, deciding_custody=None):
    if any(not isinstance(group, dict) or group.keys() != set(PHASES) for group in (observed, expected, hosted)):
        raise CompareError("incomplete independent Miri phase set")
    if not isinstance(approval, dict):
        raise CompareError("unqualified controller approval")
    current = approval.get("base_tree") == BASE_TREE
    held = current and isinstance(hosted["deciding"], dict) and hosted["deciding"].get("base") == BASE
    source_base = FIXTURE_SOURCE if current else HISTORICAL_BASE
    base, base_tree = (BASE if held else source_base), (BASE_TREE if current else HISTORICAL_BASE_TREE)
    file_selector = (isinstance(expected["deciding"], dict)
                     and expected["deciding"].get("selector") in ("credential-file", "private-file"))
    fields = {
            "approved_head", "base_tree", "snapshot_tree", "source_sha256", "payload_sha256",
            "shape_sha256", "toolchain_manifest_sha256", "run_id", "attempt"}
    if current:
        fields |= {"checkout_tree", "custody_open_sha256"}
    if (approval.keys() != fields
            or not exact_hex(approval["approved_head"], 40) or approval["base_tree"] != base_tree
            or not exact_hex(approval["snapshot_tree"], 40) or approval["snapshot_tree"] == base_tree
            or not exact_hex(approval["source_sha256"], 64)
            or not isinstance(approval["payload_sha256"], dict)
            or approval["payload_sha256"].keys() != set(PHASES)
            or any(not exact_hex(value, 64) for value in approval["payload_sha256"].values())
            or approval["shape_sha256"] is not None and not exact_hex(approval["shape_sha256"], 64)
            or approval["toolchain_manifest_sha256"] is not None
            and not exact_hex(approval["toolchain_manifest_sha256"], 64)
            or not positive_decimal(approval["run_id"]) or not positive_decimal(approval["attempt"])
            or held and (approval["attempt"] != "1" or (approval["shape_sha256"] is not None) != file_selector)
            or current and (not exact_hex(approval["checkout_tree"], 40)
                            or not held and approval["shape_sha256"] is not None
                            or approval["custody_open_sha256"] is not None
                            and not exact_hex(approval["custody_open_sha256"], 64))):
        raise CompareError("unqualified controller approval")
    bound = {}
    for phase in PHASES:
        item, custody, independent = observed[phase], expected[phase], hosted[phase]
        if (not isinstance(item, dict) or not isinstance(custody, dict) or not isinstance(independent, dict)
                or independent.get("runner") != "ubuntu-24.04" or independent.get("architecture") != "x86_64"
                or independent.get("conclusion") != "success"
                or not positive_decimal(independent.get("job_id"))
                or independent.get("merge_parents") != [base, approval["approved_head"]]):
            raise CompareError("hosted job differs from independent API receipt")
        job, trial = item.get("hosted"), item.get("trial")
        if not isinstance(trial, dict) or not isinstance(job, dict):
            raise CompareError("missing interpreted trial")
        if (job.get("base") != base or job.get("head") != approval["approved_head"]
                or job.get("job") != "miri-measurement" or job.get("repository") != "ironafs/ironafs"
                or not positive_decimal(job.get("pull_request"))
                or job.get("run_id") != approval["run_id"] or job.get("attempt") != approval["attempt"]
                or not isinstance(job.get("image_version"), str)
                or not re.fullmatch(r"[0-9][0-9.-]{0,63}", job["image_version"])
                or not exact_hex(job.get("checkout"), 40)
                or job.get("payload_sha256") != approval["payload_sha256"][phase]
                or current and (job.get("checkout_tree") != approval["checkout_tree"]
                                or independent.get("checkout_tree") != approval["checkout_tree"])):
            raise CompareError("unqualified hosted provenance")
        if held and (job["pull_request"] != "311" or job.get("checkout_evidence") != {
            "checkout_sha": job["checkout"], "event_checkout_sha": job["checkout"],
            "checkout_tree": approval["checkout_tree"], "checkout_parents": [base, approval["approved_head"]],
        }):
            raise CompareError("runner checkout differs from the held merge identity")
        if (any(job.get(key) != independent.get(key) for key in (
                "repository", "pull_request", "base", "head", "checkout", "run_id", "attempt", "image_version"))
                or independent.get("selector") != custody.get("selector")
                or independent.get("target") != custody.get("target")
                or independent.get("phase") != phase):
            raise CompareError("matrix leg differs from independent API receipt")
        if (item.get("base_tree") != base_tree or item.get("snapshot_tree") != approval["snapshot_tree"]
                or item.get("source_sha256") != approval["source_sha256"]
                or custody.get("source_sha256") != approval["source_sha256"]):
            raise CompareError("source snapshot differs from controller approval")
        snapshot_sha = sha256(stable_json({"base": source_base, "base_tree": base_tree,
                                          "tree": approval["snapshot_tree"],
                                          "delta_sha256": approval["source_sha256"]})).hexdigest()
        if trial.get("snapshot_sha256") != snapshot_sha:
            raise CompareError("trial snapshot digest differs from source tree")
        if (not exact_hex(trial.get("baseline_sha256"), 64)
                or trial.get("qualification_shape_sha256") != approval["shape_sha256"]):
            raise CompareError("baseline or qualification shape differs from controller approval")
        status, observation, candidate = (trial.get("status"), trial.get("observation"),
                                          trial.get("candidate_sha256"))
        if (not isinstance(status, str) or status not in {"complete", "abort-qualified", "qualification-only"}
                or not isinstance(observation, str)
                or observation not in {"absent", "unrecognized", "error"}
                and not (observation.startswith("candidate:") and exact_hex(observation[10:], 64))
                or candidate is not None and not exact_hex(candidate, 64)
                or observation.startswith("candidate:") and candidate != observation[10:]
                or not observation.startswith("candidate:") and candidate is not None
                or status == "abort-qualified" and (observation != "absent" or approval["shape_sha256"] is None)
                or status == "qualification-only" and approval["shape_sha256"] is not None):
            raise CompareError("unqualified interpreted outcome")
        checks = {"run": (item.get("run"), custody.get("run")),
                  "selection": (item.get("selected_manifest_sha256"), custody.get("selection_sha256")),
                  "source": (item.get("source_sha256"), custody.get("source_sha256")),
                  "selector": (trial.get("selector"), custody.get("selector")),
                  "target": (trial.get("target"), custody.get("target")),
                  "phase": (trial.get("phase"), phase),
                  "custody_phase": (custody.get("phase"), phase),
                  "argument": (trial.get("argument_sha256"), custody.get("argument_sha256")),
                  "challenge": (trial.get("challenge_sha256"), custody.get("challenge_sha256")),
                  "input": (trial.get("input_sha256"), custody.get("input_sha256")),
                  "operation": (trial.get("operation"), custody.get("operation")),
                  "call_line": (trial.get("call_line"), custody.get("call_line")),
                  "call_col": (trial.get("call_col"), custody.get("call_col")),
                  "image": (trial.get("image_version"), job.get("image_version")),
                  "checkout": (trial.get("checkout"), job.get("checkout")),
                  "run_id": (trial.get("run_id"), job.get("run_id")),
                  "attempt": (trial.get("attempt"), job.get("attempt")),
                  "shape": (trial.get("qualification_shape_sha256"), approval["shape_sha256"]),
                  "native_reachable": (item.get("native_reachable"), custody.get("admitted_sha256")),
                  "native_omitted": (item.get("native_omitted"), "absent")}
        if any(left != right for left, right in checks.values()):
            raise CompareError("trial differs from controller selection or hosted job")
        if (trial.get("source_path") != "crates/ironafs-os/src/zzz_stage_a_miri.rs"
                or not isinstance(custody.get("selector"), str) or custody["selector"] not in SELECTOR_OP
                or not isinstance(custody.get("target"), str) or custody["target"] not in TARGET_ARCH
                or trial.get("operation") != SELECTOR_OP[custody["selector"]]
                or current and not held and trial.get("operation") != "variable"
                or held and custody["selector"] not in HOSTED_SELECTORS):
            raise CompareError("unqualified selector or call site")
        if (not exact_hex(custody.get("run"), 20)
                or not all(exact_hex(custody.get(key), 64) for key in (
                    "selection_sha256", "source_sha256", "argument_sha256", "challenge_sha256", "input_sha256"))
                or not all(exact_hex(item.get(key), 64) for key in (
                    "source_sha256", "compiler_sha256", "miri_sha256", "baseline_names_sha256"))):
            raise CompareError("unqualified source, toolchain or baseline digest")
        if (not exact_hex(item.get("toolchain_manifest_sha256"), 64)
                or approval["toolchain_manifest_sha256"] is not None
                and item["toolchain_manifest_sha256"] != approval["toolchain_manifest_sha256"]):
            raise CompareError("installed toolchain manifest differs from pinned nightly")
        bound[phase] = {**trial, "native_reachable": item["native_reachable"],
                        "native_omitted": item["native_omitted"]}
    same_job = ("base", "head", "checkout", "run_id", "attempt", "image_version")
    if (any(len({observed[phase]["hosted"].get(field) for phase in PHASES}) != 1 for field in same_job)
            or len({hosted[phase]["job_id"] for phase in PHASES}) != 3
            or any(len({observed[phase].get(field) for phase in PHASES}) != 1 for field in (
                "base_tree", "snapshot_tree", "source_sha256", "compiler_sha256", "miri_sha256",
                "toolchain_manifest_sha256", "baseline_names_sha256"))
            or any(not exact_hex(expected[phase].get("admitted_sha256"), 64)
                   or not exact_hex(expected[phase].get("protected_sha256"), 64) for phase in PHASES)
            or len({expected[phase]["admitted_sha256"] for phase in PHASES}) != 3
            or len({expected[phase]["protected_sha256"] for phase in PHASES}) != 3):
        raise CompareError("phase image, source, toolchain or fixture identity differs")
    variable_receipts = None
    file_receipts = True
    if current:
        admitted = {expected[phase]["admitted_sha256"] for phase in PHASES}
        protected = {expected[phase]["protected_sha256"] for phase in PHASES}
        custody_verified = (
            not (admitted & protected)
            and len({expected[phase]["run"] for phase in PHASES}) == 3
            and verify_custody(deciding_custody, expected["deciding"], hosted["deciding"], approval))
        if held and file_selector:
            file_receipts = custody_verified and all(verify_file_controls(observed[phase], expected[phase])
                                                     for phase in PHASES)
        else:
            variable_receipts = custody_verified and all(
                verify_variable_evidence(observed[phase], expected[phase], phase) for phase in PHASES)
    try:
        verdict = compare_trials(bound, {phase: expected[phase]["admitted_sha256"] for phase in PHASES},
                                 expected["deciding"]["protected_sha256"], variable_receipts=variable_receipts)
    except MiriError as error:
        raise CompareError(str(error)) from error
    if approval["toolchain_manifest_sha256"] is None or not file_receipts:
        verdict = "MISSING"
    return {"selector": expected["deciding"]["selector"], "target": expected["deciding"]["target"],
            "runs": {phase: expected[phase]["run"] for phase in PHASES}, "verdict": verdict,
            "observed_toolchain_manifest_sha256": observed["deciding"]["toolchain_manifest_sha256"],
            "snapshot_sha256": bound["deciding"]["snapshot_sha256"],
            "hosted_jobs": {phase: hosted[phase]["job_id"] for phase in PHASES},
            "missing_inventory": missing_inventory()}


def missing_inventory():
    targets = tuple(TARGET_ARCH)
    unresolved = {"home-relative": ("ordinary",), "service-socket": ("ordinary",),
                  "git-attribute": ("global", "xdg", "explicit"),
                  "git-alias": ("global", "xdg", "explicit")}
    return [{"target": target, "selector": selector, "variant": variant, "verdict": "MISSING"}
            for target in targets for selector, variants in unresolved.items() for variant in variants]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--approval", type=Path, required=True)
    parser.add_argument("--deciding-custody", type=Path)
    for phase in PHASES:
        parser.add_argument(f"--{phase}", nargs=3, type=Path, required=True,
                            metavar=("OBSERVED", "EXPECTED", "HOSTED"))
    args = parser.parse_args()
    observed, expected, hosted = {}, {}, {}
    for phase in PHASES:
        observation, custody, independent = getattr(args, phase)
        observed[phase] = read_json(observation, 16384)
        expected[phase] = read_json(custody, 4096)
        hosted[phase] = read_json(independent, 4096)
    approval = read_json(args.approval, 4096)
    deciding = read_json(args.deciding_custody, 4096) if args.deciding_custody else None
    print(stable_json(evaluate(observed, expected, hosted, approval, deciding_custody=deciding)).decode("ascii"), end="")


if __name__ == "__main__":
    main()
