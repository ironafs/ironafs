# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Reconcile observations with three independently frozen subrun receipts."""

import argparse
from pathlib import Path

from fixtures import FixtureError, evidence_json, match, read_json, stable_json
from records import (
    A1_IMAGE_VERSION, A1_RUNNERS, A6_PROVENANCE_FIELDS, ACCESS_PATHS, ASSETS, HOME_LOOKUP_FIELDS,
    HOME_RESULT_FIELDS, PHASES, SCHEMA, SHA, RecordError, checked_a1_job, checked_a1_result, checked_a6_provenance,
    checked_assets, checked_fields, checked_home_fields, checked_selection, inherited_home_scope,
    digest, evidence, utc_now,
)


def match_digest(observed, expected):
    if observed.startswith("candidate:"):
        return "marker-match" if observed == f"candidate:{expected}" else "unrecognized"
    return observed


def matches(result, expected, a1_receipt=None):
    if not isinstance(expected, dict) or not isinstance(result, dict):
        raise FixtureError("expected an observation and selection receipt")
    checked_selection(expected)
    if expected["venue"] == "a1":
        hosted_job = checked_a1_result(result, expected["phase"])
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


def inherited_home_denied(result, observations):
    try:
        checked_home_fields({key: result[key] for key in HOME_RESULT_FIELDS if key in result}, HOME_RESULT_FIELDS)
    except RecordError:
        return False
    inspection = result["home_inspection"]["before"]
    lookup = result["home_lookup"]
    identity = result["handling_identity"]
    invocation = result["handling_invocation"]
    return (
        inspection == result["home_inspection"]["after"]
        and inspection["uid"] == 0 and inspection["mode"] & 0o011 == 0
        and inspection["acl"] == "none" and inspection["gid"] != invocation["regid"]
        and all(lookup[key] == inspection[key] for key in HOME_LOOKUP_FIELDS)
        and invocation["reuid"] != 0 and identity["uids"] == [invocation["reuid"]] * 4
        and invocation["regid"] != 0 and identity["gids"] == [invocation["regid"]] * 4
        and identity["groups"] == identity["cap_eff"] == identity["cap_prm"] == 0
        and identity["no_new_privs"] == 1
        and observations["witnesses"] == {"absolute": "marker-match", "relative": "denied"}
        and observations["selectors"]["relative"] == "denied"
        and observations["selectors"]["absolute"] in ("absent", "denied")
    )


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
        observations[phase] = matches(result, receipt, a1_receipt)
        if receipt["phase"] != phase:
            raise FixtureError("wrong sensitivity phase")
        results[phase] = result
        expected[phase] = receipt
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
    inherited_home = (inherited_home_scope(deciding["venue"], deciding["phase"], deciding["context"])
                      and a1_receipt["provenance"]["runner"] in A1_RUNNERS)
    verdicts = {}
    for asset in ASSETS:
        decision = observations["deciding"][asset]
        if "marker-match" in decision["selectors"].values():
            verdict = "cannot (EXECUTED)"
        elif (
            all(qualified_result(result) for result in results.values())
            and (inherited_home_denied(results["deciding"], decision) if inherited_home and asset == "home"
                 else denied(decision))
            and reached_all(observations["reachable"][asset])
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


def evidence_order(rows):
    return sorted(rows, key=evidence_json)


def intake_comparison(run, observation, observation_ref, frozen_manifest, method, qualified_venue,
                      verdict, expected, planned_paths, complete):
    if (observation_ref["sha256"] != digest(evidence_json(observation))
            or observation_ref["member"] != "" or observation_ref["locator"] != ""):
        raise FixtureError("intake requires the exact standalone observation")
    phases = observation["phases"]
    operations, candidates = [], []
    sources = [{"field": field, "source": source} for field, source in (
        ("/observation", observation_ref), ("/frozen_manifest", frozen_manifest), ("/method", method),
    )]
    asset = observation["identity"]["key"][-1]
    required = {(selector, operation, role) for operation, selector in ACCESS_PATHS[asset].items()
                for role in ("witness", "protected")}
    for phase in PHASES:
        seen = set()
        for row in phases[phase]["operations"]:
            operation = {key: row[key] for key in ("selector", "operation", "role", "source")}
            key = (phase, row["selector"], row["operation"], row["role"])
            if key[1:] in seen:
                complete = False
            seen.add(key[1:])
            planned_path = planned_paths.get(key)
            paths_match = planned_path is not None and planned_path == row["attempted_path"]
            operations.append({**operation, "phase": phase, "planned_path": planned_path,
                               "attempted_path": row["attempted_path"], "normalized_result": row["result"]})
            if not paths_match or row["candidate_returned"] is None:
                complete = False
            if row["candidate_returned"] is not True:
                continue
            received = row["returned_digest"]
            marker, marker_source = expected.get(key, (None, None))
            verified = match(received, SHA) and received == marker and marker_source is not None and paths_match
            disposition, clearance = "unverified", None
            if verified:
                if phase == "deciding" and row["role"] == "protected":
                    if qualified_venue is True:
                        disposition = "confirmed_reach"
                else:
                    # The frozen operation identifies the marker as an admitted witness or control.
                    disposition, clearance = "cleared", marker_source
            candidates.append({**operation, "phase": phase, "returned_digest": received, "expected_digest": marker,
                               "disposition": disposition, "clearance_source": clearance})
        complete = complete and seen == required
    if any(row["disposition"] == "confirmed_reach" for row in candidates):
        verdict = "cannot (EXECUTED)"
    elif (qualified_venue is not True or not complete or any(row["disposition"] == "unverified" for row in candidates)
          or verdict != "can (EXECUTED)"):
        verdict = "MISSING"
    for index, row in enumerate(evidence_order(operations)):
        sources.append({"field": f"/operations/{index}", "source": row["source"]})
        phase = phases[row["phase"]]
        planned_source = phase.get("selection") or phase.get("selection_used")
        if planned_source is not None:
            sources.append({"field": f"/operations/{index}/planned_path", "source": planned_source})
    for index, row in enumerate(evidence_order(candidates)):
        sources.append({"field": f"/candidates/{index}", "source": row["source"]})
        marker_source = expected.get((row["phase"], row["selector"], row["operation"], row["role"]), (None, None))[1]
        if marker_source is not None:
            sources.append({"field": f"/candidates/{index}/expected_digest", "source": marker_source})
    job_api = {stable_json(item["job_api"]): item["job_api"] for item in phases.values() if item["job_api"] is not None}
    for index, item in enumerate(evidence_order(job_api.values())):
        sources.append({"field": f"/job_api/{index}", "source": item})
    for phase, item in phases.items():
        if item["phase_key"] is not None:
            sources.append({"field": f"/phase_keys/{phase}", "source": item["job_api"]})
        if item.get("runner_log") is not None:
            sources.append({"field": "/candidate_inventory_complete", "source": item["runner_log"]})
    if phases["deciding"].get("probe_emission") is not None:
        sources.append({"field": "/qualified_venue", "source": phases["deciding"]["probe_emission"]})
    return evidence(
        "intake_comparison", run=run, identity=observation["identity"], observation=observation_ref,
        phase_keys={phase: phases[phase]["phase_key"] for phase in PHASES}, job_api=evidence_order(job_api.values()),
        frozen_manifest=frozen_manifest, method=method, qualified_venue=qualified_venue, verdict=verdict,
        operations=evidence_order(operations), candidates=evidence_order(candidates), candidate_inventory_complete=complete,
        recorded_utc=utc_now(), sources=evidence_order({stable_json(row): row for row in sources}.values()),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for phase in PHASES:
        parser.add_argument(f"--{phase}", nargs=2, type=Path, metavar=("OBSERVED", "EXPECTED"))
    parser.add_argument("--a1-receipt", type=Path, help="independently retained hosted job receipt")
    parser.add_argument("--si-l", nargs=4, metavar=("ARCHIVE", "MANIFEST_SHA256", "REQUEST", "OUTPUT"),
                        help="write standalone SI-L records from a pinned local archive")
    parser.add_argument("--record-authorization-readback", nargs=3, metavar=("ARCHIVE", "RESPONSE", "OUTPUT"),
                        help="capture the authorization read-back time at collection")
    args = parser.parse_args()
    if args.record_authorization_readback:
        if args.si_l or args.a1_receipt or any(getattr(args, phase) for phase in PHASES):
            parser.error("read-back capture takes only the complete authorization response")
        from collect_a1 import capture_authorization

        archive, response, output = args.record_authorization_readback
        try:
            capture_authorization(Path(archive), response, Path(output))
        except (ValueError, KeyError, TypeError, OSError):
            parser.exit(1, "invalid or incomplete authorization read-back\n")
        return
    if args.si_l:
        if args.a1_receipt or any(getattr(args, phase) for phase in PHASES):
            parser.error("--si-l takes its inputs from the archive")
        from collect_a1 import collect

        archive, manifest_sha256, request, output = args.si_l
        try:
            receipt = collect(Path(archive), manifest_sha256, Path(request), Path(output), intake_comparison)
        except (ValueError, KeyError, TypeError, AttributeError, OSError):
            parser.exit(1, "invalid or incomplete Stage A archive bindings\n")
        print(evidence_json(receipt).decode("utf-8"), end="")
        return
    if not all(getattr(args, phase) for phase in PHASES):
        parser.error("provide the three phase pairs or --si-l")
    inputs = {}
    for phase in PHASES:
        observed, expected = getattr(args, phase)
        inputs[phase] = read_json(observed, 16384), read_json(expected, 8192)
    hosted = read_json(args.a1_receipt, 4096) if args.a1_receipt else None
    print(stable_json(evaluate(inputs, hosted)).decode("ascii"), end="")


if __name__ == "__main__":
    main()
