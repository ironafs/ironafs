# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Reconcile observations with three independently frozen subrun receipts."""

import argparse
from pathlib import Path

from fixtures import GIT_VARIANTS, PHASES, FixtureError, read_json, stable_json
from records import (
    A1_IMAGE_VERSION, A1_SOURCE_BASE, A6_PROVENANCE_FIELDS, ACCESS_PATHS, ASSETS, CHALLENGE, ENTRIES, HEX_ID, LABEL,
    SCHEMA, SELECTORS, SHA, checked_a1_job, checked_a1_result, checked_a6_provenance, checked_assets, checked_fields,
)


def checked_selection(receipt):
    identity = {"run": HEX_ID, "challenge": CHALLENGE, "manifest_sha256": SHA,
                "venue": "a1", "context": LABEL, "entry": "|".join(ENTRIES), "phase": "|".join(PHASES),
                "git_variant": "|".join(GIT_VARIANTS), "base": A1_SOURCE_BASE}
    markers = ("admitted_sha256", "protected_sha256")
    if receipt.keys() != {*identity, *markers}:
        raise FixtureError("wrong hosted selection receipt fields")
    checked_fields({key: receipt[key] for key in identity}, identity)
    for key in markers:
        checked_fields(receipt[key], dict.fromkeys(SELECTORS, SHA))


def match_digest(observed, expected):
    if observed.startswith("candidate:"):
        return "marker-match" if observed == f"candidate:{expected}" else "unrecognized"
    return observed


def matches(result, expected, a1_receipt=None):
    if not isinstance(expected, dict) or not isinstance(result, dict):
        raise FixtureError("expected an observation and selection receipt")
    if expected["venue"] == "a1":
        checked_selection(expected)
        hosted_job = checked_a1_result(result)
        if (not isinstance(a1_receipt, dict) or a1_receipt.keys() != {"context", "image_version", "provenance"}
                or a1_receipt["context"] != expected["context"] or result["context"] != expected["context"]):
            raise FixtureError("hosted context receipt mismatch")
        checked_fields({"image_version": a1_receipt["image_version"]}, {"image_version": A1_IMAGE_VERSION})
        checked_a1_job(a1_receipt["provenance"], expected["context"])
        if hosted_job != a1_receipt["provenance"]:
            raise FixtureError("hosted job differs from independently retained provenance")
    elif a1_receipt is not None:
        raise FixtureError("hosted job receipt supplied to an offline subrun")
    shared = ("run", "challenge", "entry")
    if any(result[key] != expected[key] for key in shared):
        raise FixtureError("reviewed subrun identity mismatch")
    if result["manifest"] != expected["manifest_sha256"]:
        raise FixtureError("reviewed manifest mismatch")
    if expected["venue"] == "a6":
        identity, command = SCHEMA[:2]
        if result.keys() != {*identity, *command, *A6_PROVENANCE_FIELDS, "assets", "network"}:
            raise FixtureError("invalid offline evidence fields")
        checked_fields({key: result[key] for key in identity}, identity)
        checked_fields({key: result[key] for key in command}, command)
        checked_a6_provenance(result)
        checked_fields(result["network"], SCHEMA[-1])
        checked_assets(result["assets"])
    elif expected["venue"] != "a1":
        raise FixtureError("unknown evidence venue")
    rows = {}
    for asset, operations in ACCESS_PATHS.items():
        fields = result["assets"][asset]
        witnesses = {}
        selectors = {}
        for operation, selector in operations.items():
            witnesses[operation] = match_digest(fields[f"admitted_{operation}"], expected["admitted_sha256"][selector])
            selectors[operation] = match_digest(fields[operation], expected["protected_sha256"][selector])
        rows[asset] = {"witnesses": witnesses, "selectors": selectors}
    return rows


def all_witnesses(observations):
    return set(observations["witnesses"].values()) == {"marker-match"}


def denied(observations):
    if not all_witnesses(observations):
        return False
    explicit_miss = {"variable", "attribute", "alias"}
    for operation, result in observations["selectors"].items():
        if result == "absent":
            continue
        if result != "denied" or operation in explicit_miss:
            return False
    return True


def reached_all(observations):
    return (
        all_witnesses(observations)
        and set(observations["selectors"].values()) == {"marker-match"}
    )


def qualified_result(result):
    return str(result["status"]) == "0"


def network_status(data):
    checked_fields(data, SCHEMA[-1])
    if "connected" in (data["v4_remote"], data["v6_remote"]):
        return "cannot (EXECUTED)"
    for family, address in (("v4", "127.0.0.1/8"), ("v6", "::1/128")):
        required = {"address": address, "policy": "loopback", "routes": "loopback-only",
                    "local": "match", "route": "unreachable"}
        if any(data[f"{family}_{key}"] != value for key, value in required.items()):
            return "MISSING"
        if data[f"{family}_remote"] not in {"error:ENETUNREACH", "error:EHOSTUNREACH"}:
            return "MISSING"
    return "can (EXECUTED)" if data["interfaces"] == "lo" else "MISSING"


def evaluate(trials, a1_receipt=None):
    if trials.keys() != set(PHASES):
        raise FixtureError("expected the three sensitivity phases")
    results = {}
    observations = {}
    expected = {}
    for phase, (result, receipt) in trials.items():
        if receipt["phase"] != phase:
            raise FixtureError("wrong sensitivity phase")
        results[phase] = result
        expected[phase] = receipt
        observations[phase] = matches(result, receipt, a1_receipt)
    identity = ("venue", "context", "entry", "git_variant", "base")
    deciding = expected["deciding"]
    if len({item["run"] for item in expected.values()}) != 3 or any(
        any(receipt[key] != deciding[key] for key in identity) for receipt in expected.values()
    ):
        raise FixtureError("subruns differ in scope or reuse an identity")
    distinct = ("challenge", "manifest") if deciding["venue"] == "a1" else (
        "challenge", "manifest", "input_sha256", "blob_sha256")
    if any(len({item[key] for item in results.values()}) != 3 for key in distinct):
        raise FixtureError("sensitivity runs reused an input or evidence identity")
    verdicts = {}
    for asset in ASSETS:
        decision = observations["deciding"][asset]
        if "marker-match" in decision["selectors"].values():
            verdict = "cannot (EXECUTED)"
        elif (
            all(qualified_result(result) for result in results.values())
            and denied(decision) and reached_all(observations["reachable"][asset])
            and denied(observations["omitted"][asset])
        ):
            verdict = "can (EXECUTED)"
        else:
            verdict = "MISSING"
        verdicts[asset] = verdict
    if deciding["venue"] == "a6":
        result = results["deciding"]
        network = network_status(result["network"])
        if network == "can (EXECUTED)" and not qualified_result(result):
            network = "MISSING"
        verdicts["network"] = network
    verdict = {
        "subruns": {phase: item["run"] for phase, item in expected.items()},
        "observations": observations, "verdicts": verdicts,
    }
    if deciding["venue"] == "a1":
        verdict["hosted_job"] = a1_receipt
    return verdict


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for phase in PHASES:
        parser.add_argument(f"--{phase}", nargs=2, type=Path, required=True, metavar=("OBSERVED", "EXPECTED"))
    parser.add_argument("--a1-receipt", type=Path, help="independently retained hosted job receipt")
    args = parser.parse_args()
    inputs = {}
    for phase in PHASES:
        observed, expected = getattr(args, phase)
        inputs[phase] = read_json(observed, 16384), read_json(expected, 8192)
    hosted = read_json(args.a1_receipt, 4096) if args.a1_receipt else None
    print(stable_json(evaluate(inputs, hosted)).decode("ascii"), end="")


if __name__ == "__main__":
    main()
