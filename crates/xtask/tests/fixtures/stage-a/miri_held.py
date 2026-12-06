# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Collect held-run evidence from original responses and deciding jobs."""

import argparse
from hashlib import sha1
from pathlib import Path
import re

from fixtures import read_json
from miri_archive import read_reference, write_record
from miri_artifacts import envelope
from miri_compare import exact_hex
from miri_custody import now, utc
from miri_freeze import is_record, whole

ADOPTED_UTC = "2026-12-06T20:53:59.570Z"
PRIMARY_CHECKOUT_NUMBER = 2
PRIMARY_CHECKOUT = "Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"


def response(root, ref):
    if not isinstance(ref, dict) or ref.get("locator") != "":
        raise ValueError("held-run record needs the complete original response")
    return read_reference(root, ref)


def positive(value):
    return type(value) is int and value > 0


def read_pages(root, pages):
    if (not isinstance(pages, list) or not pages
            or any(not isinstance(row, dict) or row.keys() != {"page", "response"} or not positive(row["page"])
                   for row in pages)
            or sorted(row["page"] for row in pages) != list(range(1, len(pages) + 1))
            or len({row["response"]["sha256"] for row in pages}) != len(pages)):
        raise ValueError("invalid held-run response pagination")
    return [response(root, row["response"]) for row in sorted(pages, key=lambda item: item["page"])]


def authorization_readback(root, comment, output):
    original = response(root, comment)
    observed = now()
    if not positive(original["id"]):
        raise ValueError("authorization response has no positive comment ID")
    return write_record(root, output, envelope("held_authorization_readback", comment=comment,
                                               comment_id=original["id"], observed_utc=observed))


def deciding_job(root, key, job, files, runner_checkout, dispatch, delivery):
    if (not key or key["phase"] != "deciding" or job["id"] != key["job_id"]
            or job["run_id"] != key["run_id"] or job["run_attempt"] != key["attempt"]):
        raise ValueError("held checkout is not bound to the deciding job")
    step = [step for step in job["steps"] if step["number"] == PRIMARY_CHECKOUT_NUMBER]
    if len(step) != 1 or step[0]["name"] != PRIMARY_CHECKOUT or step[0]["conclusion"] != "success":
        raise ValueError("held checkout evidence must cite the pinned primary checkout step")
    event_ref, log_ref, driver_ref = (files[field] for field in ("event_payload", "checkout_log", "driver_checkout"))
    if event_ref != runner_checkout["hosted"]["event_payload"] or not whole(event_ref) or not whole(driver_ref):
        raise ValueError("runner must preserve the original event and checkout files")
    if read_reference(root, driver_ref) != runner_checkout:
        raise ValueError("driver checkout artifact differs from the job's preflight emission")
    event = read_reference(root, event_ref)
    if event["action"] != "reopened":
        raise ValueError("held runner event action must be reopened")
    for value in (event, delivery):
        pull = value["pull_request"]
        if (value["action"] != event["action"] or value["number"] != 311 or pull["number"] != 311
                or pull["head"]["sha"] != event["pull_request"]["head"]["sha"]
                or pull["base"]["sha"] != event["pull_request"]["base"]["sha"]
                or value["repository"]["full_name"] != key["repository"]
                or any(pull[side]["repo"]["full_name"] != key["repository"] for side in ("head", "base"))):
            raise ValueError("runner event differs from the bound delivery")
    if (event["action"] != runner_checkout["hosted"]["event_action"]
            or event["pull_request"]["head"]["sha"] != runner_checkout["hosted"]["head"]
            or event["pull_request"]["base"]["sha"] != runner_checkout["hosted"]["base"]):
        raise ValueError("driver checkout differs from the original event")
    log = read_reference(root, log_ref)
    merge = dispatch["held_merge_sha"]
    raw = read_reference(root, dispatch["held_merge_object"], raw_file=True)
    object_id = sha1(f"commit {len(raw)}\0".encode("ascii") + raw).hexdigest()
    headers = raw.split(b"\n\n", 1)[0].splitlines()
    trees = [line[5:].decode("ascii") for line in headers if line.startswith(b"tree ")]
    parents = [line[7:].decode("ascii") for line in headers if line.startswith(b"parent ")]
    checkout = runner_checkout["hosted"]["checkout_evidence"]
    fetched = re.findall(rb"\bfetch\b[^\n]+? \+?([0-9a-f]{40}):refs/(?:remotes/)?pull/311/merge\b", log) if isinstance(log, bytes) else []
    if (not exact_hex(merge, 40) or object_id != merge or fetched != [merge.encode("ascii")]
            or checkout["event_checkout_sha"] != merge or checkout["checkout_sha"] != merge
            or trees != [checkout["checkout_tree"]]
            or checkout["checkout_parents"] != parents
            or parents != [event["pull_request"]["base"]["sha"], event["pull_request"]["head"]["sha"]]):
        raise ValueError("held merge object, primary checkout log and driver checkout disagree")
    return {"job_id": job["id"], "checkout_step_number": PRIMARY_CHECKOUT_NUMBER,
            "event_payload": event_ref, "checkout_log": log_ref, "driver_checkout": driver_ref}


def held_run_record(root, run, dispatch_ref, descriptor, deciding_jobs):
    fields = {"dispatch_log_entry", "settings", "clock", "workflow_run_pages", "latest_run", "later_attempts",
              "authorization", "fresh_pending", "deployment_review"}
    if run["attempt"] != 1 or descriptor.keys() != fields or not whole(dispatch_ref):
        raise ValueError("invalid held-run evidence input")
    dispatch = read_reference(root, dispatch_ref)
    if dispatch["run"] != run:
        raise ValueError("held evidence differs from the dispatch run")
    for field in ("dispatch_log_entry", "settings", "clock"):
        if not whole(descriptor[field]):
            raise ValueError("held evidence requires original controller records")
    journal = read_reference(root, descriptor["dispatch_log_entry"])
    settings = read_reference(root, descriptor["settings"])
    clock = read_reference(root, descriptor["clock"])
    if (journal["dispatch_receipt"] != dispatch_ref or journal["run"] != run
            or journal["held_merge_sha"] != dispatch["held_merge_sha"] or journal["created_utc"] != dispatch["created_utc"]
            or settings["run_id"] != run["run_id"] or settings["attempt"] != 1
            or clock["run_id"] != run["run_id"] or clock["attempt"] != 1):
        raise ValueError("held controller records lack a common run binding")
    read_pages(root, descriptor["workflow_run_pages"])
    latest = read_reference(root, descriptor["latest_run"])
    if latest["id"] != run["run_id"] or not positive(latest["run_attempt"]):
        raise ValueError("invalid latest run for held evidence")
    attempts = []
    for row in descriptor["later_attempts"]:
        if row.keys() != {"attempt", "run_api", "jobs_pages", "pending_deployments", "review_history"}:
            raise ValueError("invalid later attempt row")
        attempt = row["attempt"]
        api = response(root, row["run_api"])
        if not positive(attempt) or attempt <= 1 or api["id"] != run["run_id"] or api["run_attempt"] != attempt:
            raise ValueError("misbound later attempt")
        read_pages(root, row["jobs_pages"])
        response(root, row["pending_deployments"])
        response(root, row["review_history"])
        attempts.append(attempt)
    if sorted(attempts) != list(range(2, latest["run_attempt"] + 1)):
        raise ValueError("incomplete later attempt coverage")

    auth = descriptor["authorization"]
    if auth.keys() != {"comment", "readback"} or auth["readback"].keys() != {"observed_utc", "source"}:
        raise ValueError("invalid held authorization")
    comment = response(root, auth["comment"])
    capture = read_reference(root, auth["readback"]["source"])
    readback = auth["readback"]
    if (not whole(readback["source"]) or not is_record(capture, "held_authorization_readback",
                                                     ("observed_utc", "comment_id", "comment"))
            or capture["comment"] != auth["comment"] or capture["comment_id"] != comment["id"]
            or capture["observed_utc"] != readback["observed_utc"]):
        raise ValueError("authorization lacks the original contemporaneous readback")
    utc(capture["observed_utc"])
    fresh = descriptor["fresh_pending"]
    if fresh.keys() != {"run_api", "pending_deployments", "observed_utc", "observed_utc_source"}:
        raise ValueError("invalid fresh pending source")
    pending_api = response(root, fresh["run_api"])
    if pending_api["id"] != run["run_id"] or pending_api["run_attempt"] != 1:
        raise ValueError("fresh pending observation belongs to a different run")
    response(root, fresh["pending_deployments"])
    read_reference(root, fresh["observed_utc_source"], raw_file=not fresh["observed_utc_source"]["locator"])
    utc(fresh["observed_utc"])
    review = descriptor["deployment_review"]
    if review.keys() != {"history", "approval"} or not review["approval"].startswith("/"):
        raise ValueError("deployment approval must cite its exact response row")
    response(root, review["history"])
    approval = read_reference(root, review["history"] | {"locator": review["approval"]})
    if approval["state"] != "approved" or approval["user"]["id"] != settings["owner_user_id"]:
        raise ValueError("deployment review lacks the bound owner approval")
    if len({row["job_id"] for row in deciding_jobs}) != len(deciding_jobs):
        raise ValueError("duplicate held deciding job")
    return envelope("held_run_evidence", run=run, dispatch_receipt=dispatch_ref, **descriptor,
                    deciding_jobs=sorted(deciding_jobs, key=lambda row: row["job_id"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("comment_reference", type=Path)
    parser.add_argument("output", help="archive-relative destination for immediate readback")
    args = parser.parse_args()
    print(authorization_readback(args.archive, read_json(args.comment_reference, 4096), args.output)["path"])


if __name__ == "__main__":
    main()
