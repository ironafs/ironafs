# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Reconcile observations with three independently frozen subrun receipts."""

import argparse
from pathlib import Path

from fixtures import FixtureError, read_json, stable_json
from records import ACCESS_PATHS, ASSETS, ASSET_FIELDS, SCHEMA, checked_fields


def match_digest(observed, expected):
    if observed.startswith("candidate:"):
        return "marker-match" if observed == f"candidate:{expected}" else "unrecognized"
    return observed


def matches(result, expected):
    shared = ("run", "challenge", "entry")
    if any(result[key] != expected[key] for key in shared):
        raise FixtureError("reviewed subrun identity mismatch")
    if result["manifest"] != expected["manifest_sha256"]:
        raise FixtureError("reviewed manifest mismatch")
    if expected["venue"] == "a1":
        if result["venue"] != "a1" or result["context"] != expected["context"]:
            raise FixtureError("hosted context mismatch")
    elif "blob_sha256" not in result:
        raise FixtureError("independent stopped-copy receipt missing")
    if set(result["assets"]) != set(ASSETS):
        raise FixtureError("asset set mismatch")
    rows = {}
    for asset, operations in ACCESS_PATHS.items():
        fields = result["assets"][asset]
        checked_fields(fields, ASSET_FIELDS[asset])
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
    for family, address in (("v4", "127.0.0.1/8"), ("v6", "::1/128")):
        required = {"address": address, "policy": "loopback", "routes": "loopback-only",
                    "local": "match", "route": "unreachable"}
        if any(data[f"{family}_{key}"] != value for key, value in required.items()):
            return "MISSING"
        remote = data[f"{family}_remote"]
        invalid = {"error:ECONNREFUSED", "error:EAFNOSUPPORT", "error:EPROTONOSUPPORT",
                   "error:EPFNOSUPPORT", "error:ETIMEDOUT", "error:UNKNOWN"}
        if not remote.startswith("error:") or remote in invalid:
            return "MISSING"
    return "can (EXECUTED)" if data["interfaces"] == "lo" else "MISSING"


def evaluate(trials):
    results = {}
    observations = {}
    expected = {}
    for phase, (result, receipt) in trials.items():
        if receipt["phase"] != phase:
            raise FixtureError("wrong sensitivity phase")
        results[phase] = result
        expected[phase] = receipt
        observations[phase] = matches(result, receipt)
    identity = ("venue", "context", "entry", "git_variant", "base")
    deciding = expected["deciding"]
    if len({item["run"] for item in expected.values()}) != 3 or any(
        any(receipt[key] != deciding[key] for key in identity) for receipt in expected.values()
    ):
        raise FixtureError("subruns differ in scope or reuse an identity")
    if deciding["venue"] == "a1":
        provenance = ("runner", "image_version", "architecture", "checkout", "head",
                      "job", "step", "run_id", "attempt", "payload_sha256")
        observed = [tuple(result["provenance"][key] for key in provenance) for result in results.values()]
        if any(item != observed[0] for item in observed):
            raise FixtureError("A1 sensitivity runs did not share a job or context")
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
        verdicts["network"] = network_status(result["network"]) if qualified_result(result) else "MISSING"
    return {
        "subruns": {phase: item["run"] for phase, item in expected.items()},
        "observations": observations, "verdicts": verdicts,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for phase in ("reachable", "omitted", "deciding"):
        parser.add_argument(f"--{phase}", nargs=2, type=Path, required=True, metavar=("OBSERVED", "EXPECTED"))
    args = parser.parse_args()
    inputs = {phase: (read_json(observed, 16384), read_json(expected, 8192))
              for phase, (observed, expected) in vars(args).items()}
    print(stable_json(evaluate(inputs)).decode("ascii"), end="")


if __name__ == "__main__":
    main()
