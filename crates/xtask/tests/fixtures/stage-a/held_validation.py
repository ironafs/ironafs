# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Verify original sources before assembling #308 held-run evidence."""

from datetime import datetime
from fractions import Fraction
import hashlib
import re

from collect_a1 import WORKFLOW, archive_path, checked_record, closed, id_value, original_event_fields, planned_key
from fixtures import FixtureError, match, stable_json
from owner_text import approves_packet, authorizes_release, matches_deployment_review
from records import COMMIT, SHA, digest, utc_key
from workflow_matrix import job_blocks, verify_admission, workflow_children

OWNER_ID = 48739539
ENVIRONMENT = "stage-a-282"
SETTINGS_SECTIONS = {
    "access_evidence": {"repository_id", "operator_user_id", "operator_repository_role",
                        "operator_can_administer", "operator_can_review"},
    "app_permissions_evidence": {"collector_installation_id", "collector_can_administer", "collector_can_review",
                                 "collector_repository_permissions"},
    "webhook_evidence": {"webhook_id"},
    "environment_evidence": {"environment_id", "environment_name", "required_reviewer_user_ids",
                             "allowed_deployment_refs", "prevent_self_review", "allow_admin_bypass",
                             "environment_secret_count", "environment_variable_count"},
}
SETTINGS_FIELDS = {"recorded_utc", "run_id", "attempt", "owner_user_id", "single_release_rehearsal"}
for section, fields in SETTINGS_SECTIONS.items():
    SETTINGS_FIELDS.update(fields, (section,))
CLOCK_FIELDS = {"run_id", "attempt", "source", "continuity_start_utc", "continuity_end_utc", "max_utc_error_us",
                "bound_evidence", "continuity_evidence"}
RECEIPT_FIELDS = {"run", "packet", "approval_receipt", "trigger_evidence", "event_id", "event_sequence",
                  "dispatch_step_id", "event_source", "run_api", "created_utc", "recorded_utc",
                  "held_merge_sha", "held_merge_object"}
LOG_FIELDS = {"sequence", "previous_entry_sha256", "event_id", "dispatch_step_id", "event_source",
              "run", "packet_sha256", "dispatch_receipt", "recorded_utc", "append_source", "held_merge_sha", "created_utc"}
REHEARSAL_STEP_NAME = r"name: [A-Za-z0-9][A-Za-z0-9 ._()-]*\n"
REHEARSAL_JOB_PROPERTIES = {
    "name": r" [A-Za-z0-9][A-Za-z0-9 ._,()${}-]*\n",
    "if": r"(?: \*measurement\n| (?:&measurement )?>-\n(?:      [^\n]+\n)+)",
    "environment": r" stage-a-282\n",
    "strategy": r"\n(?:      fail-fast: false\n)?      matrix:\n(?:        [^\n]+\n)+",
    "runs-on": r" (?:ubuntu-[0-9]+\.[0-9]+(?:-arm)?|\$\{\{ matrix\.runner \}\})\n",
    "steps": rf"\n(?:      - (?:{REHEARSAL_STEP_NAME}        run: true\n|run: true\n        {REHEARSAL_STEP_NAME}))+",
}


def require(condition, error):
    if not condition:
        raise FixtureError(error)


def whole_file(archive, ref):
    require(ref["member"] == "" and ref["locator"] == "", "expected an original whole-file record")
    return archive.bytes(ref)


def record(archive, ref, kind, fields):
    whole_file(archive, ref)
    try:
        return checked_record(archive.json(ref, whole=True), kind, fields)
    except FixtureError as error:
        raise FixtureError(f"invalid {kind} fields") from error


def refs(values):
    require(isinstance(values, list) and values, "missing original evidence references")
    return values


def original_request(archive, response, endpoint, query):
    require(response["locator"] == "", "expected a complete original response")
    source = archive.source(response)
    request = archive.json(source["request"], whole=True)
    endpoints = (endpoint,) if isinstance(endpoint, str) else endpoint
    require(request.get("endpoint") in endpoints and request.get("query") == query
            and request.get("response") == response, "original request endpoint, query or response differs")
    return request


def api_response(archive, ref, endpoint):
    original_request(archive, ref, endpoint, {})
    return archive.json(ref, whole=True)


def pages(archive, page_refs, endpoint, query, collection=None):
    numbered = {}
    for entry in refs(page_refs):
        closed(entry, {"page", "response"})
        number = id_value(entry["page"])
        require(number not in numbered, "duplicate pagination page")
        numbered[number] = entry["response"]
    require(set(numbered) == set(range(1, len(numbered) + 1)), "pagination must start at page 1 without gaps")
    rows, totals = {}, set()
    for number, ref in sorted(numbered.items()):
        request = original_request(archive, ref, endpoint, {**query, "page": number})
        successor = number + 1 if number < len(numbered) else None
        require("next_page" in request and request["next_page"] == successor
                and (successor is None or type(request["next_page"]) is int), "incomplete original pagination chain")
        document = archive.json(ref, whole=True)
        if collection:
            count = document["total_count"]
            require(type(count) is int and count >= 0, "invalid pagination total")
            totals.add(count)
            document = document[collection]
        require(isinstance(document, list), "invalid paginated response")
        for row in document:
            identifier = id_value(row["id"])
            require(identifier not in rows, "duplicate result across pagination pages")
            rows[identifier] = row
    require(not collection or totals == {len(rows)}, "pagination total differs from verified rows")
    return rows


def interval(stamp, error_us=0):
    seconds, _ = utc_key(stamp)
    elapsed = seconds - datetime(1970, 1, 1)
    whole = elapsed.days * 86400 + elapsed.seconds
    _, dot, digits = stamp[:-1].partition(".")
    unit = Fraction(1, 10 ** len(digits))
    start = whole + (int(digits) * unit if dot else 0)
    error = Fraction(error_us, 1_000_000)
    return start - error, start + unit + error


def before(left, right, left_error=0, right_error=0, *, inclusive=False):
    end = interval(left, left_error)[1]
    start = interval(right, right_error)[0]
    return end <= start if inclusive else end < start


def same_named_id(response, expected, name):
    return (isinstance(response, dict) and type(response.get("id")) is int and response["id"] == id_value(expected["id"])
            and isinstance(response.get(name), str) and response[name] == expected[name])


def same_run_identity(response, api):
    return (id_value(response["id"]) == id_value(api["id"])
            and id_value(response["workflow_id"]) == id_value(api["workflow_id"])
            and same_named_id(response.get("repository"), api["repository"], "full_name")
            and id_value(response["actor"]["id"]) == id_value(api["actor"]["id"])
            and all(response.get(field) == api[field] for field in ("path", "event", "head_sha"))
            and utc_key(response["created_at"]) == utc_key(api["created_at"]))


def same_run(response, api, attempt):
    return id_value(response["run_attempt"]) == attempt and same_run_identity(response, api)


def pending_observation(archive, snapshot, api, endpoint, environment):
    fields = {"run_api", "pending_deployments", "observed_utc"}
    closed(snapshot, {*fields, "observed_utc_source"})
    stamp = snapshot["observed_utc"]
    utc_key(stamp)
    run = api_response(archive, snapshot["run_api"], (endpoint, f"{endpoint}/attempts/1"))
    deployments = api_response(archive, snapshot["pending_deployments"], f"{endpoint}/pending_deployments")
    capture = archive.json(snapshot["observed_utc_source"])
    require(same_run(run, api, 1) and run.get("status") == "waiting"
            and isinstance(deployments, list) and len(deployments) == 1
            and same_named_id(deployments[0].get("environment"), environment, "name")
            and isinstance(capture, dict) and all(capture.get(field) == snapshot[field] for field in fields),
            "pending response, capture timestamp or waiting environment does not bind the held attempt")
    return stamp


def verify_settings(archive, ref, run, api, trigger):
    config = record(archive, ref, "dispatch_settings", SETTINGS_FIELDS)
    for field in ("run_id", "attempt", "repository_id", "owner_user_id", "operator_user_id",
                  "collector_installation_id", "webhook_id", "environment_id"):
        id_value(config[field])
    utc_key(config["recorded_utc"])
    permissive = ("operator_can_administer", "operator_can_review", "collector_can_administer",
                  "collector_can_review", "allow_admin_bypass")
    grants = config["collector_repository_permissions"]
    branches = config["allowed_deployment_refs"]
    reviewer_ids = config["required_reviewer_user_ids"]
    require(config["owner_user_id"] == OWNER_ID and reviewer_ids == [OWNER_ID]
            and type(reviewer_ids[0]) is int and config["operator_user_id"] != OWNER_ID
            and config["operator_user_id"] == trigger["operator_user_id"] == api["actor"]["id"]
            and config["webhook_id"] == trigger["webhook_id"]
            and (config["repository_id"], config["run_id"], config["attempt"])
                == (api["repository"]["id"], run["run_id"], 1)
            and config["environment_name"] == ENVIRONMENT and config["operator_repository_role"] == "write"
            and all(config[field] is False for field in permissive) and config["prevent_self_review"] is True
            and all(type(config[field]) is int and config[field] == 0
                    for field in ("environment_secret_count", "environment_variable_count"))
            and isinstance(branches, list) and len(branches) == 2
            and sorted(branches) == ["refs/pull/308/merge", "refs/pull/311/merge"]
            and isinstance(grants, dict) and grants.get("webhooks") == grants.get("actions") == "read"
            and all(name and permission == "read" for name, permission in grants.items()),
            "dispatch settings do not establish the configured run, least privilege and sole owner review")
    for section, fields in SETTINGS_SECTIONS.items():
        seen = set()
        for citation in refs(config[section]):
            original = archive.json(citation)
            require(original.get("observer_user_id") == OWNER_ID, f"dispatch settings {section} is not owner-observed")
            for field in fields & original.keys():
                require(type(original[field]) is type(config[field]) and original[field] == config[field],
                        f"dispatch settings {section} contradicts its read-back")
                seen.add(field)
        require(seen == fields, f"dispatch settings {section} is incomplete")
    return config


def verify_clock(archive, ref, run):
    clock = record(archive, ref, "dispatch_clock", CLOCK_FIELDS)
    lo, hi = (utc_key(clock[field]) for field in ("continuity_start_utc", "continuity_end_utc"))
    error = clock["max_utc_error_us"]
    require(id_value(clock["run_id"]) == run["run_id"] and id_value(clock["attempt"]) == 1
            and isinstance(clock["source"], str) and clock["source"].strip() and lo < hi
            and type(error) is int and error >= 0, "invalid dispatch clock scope or error bound")
    for field in ("bound_evidence", "continuity_evidence"):
        for citation in refs(clock[field]):
            sample = archive.json(citation)
            sample_error = sample.get("max_utc_error_us")
            require(sample.get("source") == clock["source"] and sample.get("synchronized") is True
                    and sample.get("clock_step") is False and type(sample_error) is int and 0 <= sample_error <= error
                    and utc_key(sample["start_utc"]) <= lo < hi <= utc_key(sample["end_utc"]),
                    "dispatch clock source does not prove error bound and continuous synchronization")
    return clock


def verify_inert_workflow(workflow):
    # Consume the whole literal YAML subset, including the workflow header,
    # so defaults cannot change how an otherwise safe step executes.
    error = "rehearsal must use the literal no-op workflow form"
    require(re.fullmatch(rb"[\x20-\x7e\n]*", workflow), error)
    lines = [line for line in workflow.decode("ascii").split("\n") if line.strip() and not line.lstrip().startswith("#")]
    text = "\n".join(lines) + "\n"
    header, separator, _ = text.partition("\njobs:\n")
    require(separator and re.fullmatch(
        r"(?:name: [A-Za-z0-9][A-Za-z0-9 ._()-]*\n)?"
        r"(?:on:\n  pull_request:\n    branches: \[main\]\n    types: \[opened, synchronize, reopened\]\n)?"
        r"(?:permissions: \{\}\n)?", header + "\n"), error)
    for block in job_blocks(text.encode("ascii")).values():
        properties = re.findall(r"^    ([a-z][a-z-]*):([^\n]*\n(?:      [^\n]*\n)*)", block, re.M)
        require("".join(f"    {key}:{value}" for key, value in properties) == block.removeprefix("\n"), error)
        require(REHEARSAL_JOB_PROPERTIES.keys() - {"name"} <= {key for key, _ in properties}, error)
        for key, value in properties:
            require(key in REHEARSAL_JOB_PROPERTIES and re.fullmatch(REHEARSAL_JOB_PROPERTIES[key], value), error)


def check_rehearsal(archive, settings, workflow, base, production_run):
    ref = settings["single_release_rehearsal"]
    fields = {"repository_id", "run_id", "attempt", "reviewed_workflow", "rehearsal_workflow", "eligible_jobs",
              "waiting_evidence", "release_evidence", "attempt_jobs_evidence"}
    rehearsal = record(archive, ref, "single_release_rehearsal", fields)
    run_id = id_value(rehearsal["run_id"])
    require(id_value(rehearsal["attempt"]) == 1 and id_value(rehearsal["repository_id"]) == settings["repository_id"]
            and run_id != production_run and re.search(rf"(?:^|/)rehearsals/{run_id}/single-release\.json$", ref["path"]),
            "invalid rehearsal run, repository or archive location")
    reviewed = whole_file(archive, rehearsal["reviewed_workflow"])
    inert = whole_file(archive, rehearsal["rehearsal_workflow"])
    verify_inert_workflow(inert)
    actual = workflow_children(reviewed)
    require(reviewed == workflow and reviewed != inert
            and sorted((job, sorted(matrix.items())) for job, matrix in actual)
                == sorted((job, sorted(matrix.items())) for job, matrix in workflow_children(inert)),
            "rehearsal has different reviewed bytes or matrix children")
    verify_admission(inert, base)
    expected = {}
    for entry in refs(rehearsal["eligible_jobs"]):
        closed(entry, {"job_key", "job_id", "matrix"})
        job_id = id_value(entry["job_id"])
        require(job_id not in expected and isinstance(entry["matrix"], dict), "ambiguous rehearsal job")
        expected[job_id] = (entry["job_key"], sorted(entry["matrix"].items()))
    require(sorted(expected.values()) == sorted((job, sorted(matrix.items())) for job, matrix in actual),
            "rehearsal eligible jobs do not cover the reviewed matrix")
    for field, state in (("waiting_evidence", "waiting"), ("attempt_jobs_evidence", "started")):
        proven = {}
        for citation in refs(rehearsal[field]):
            row = archive.json(citation)
            job_id = id_value(row["job_id"])
            require(job_id not in proven and row.get("run_id") == run_id and row.get("attempt") == 1
                    and row.get("state") == state, "ambiguous rehearsal wait or start")
            proven[job_id] = (row["job_key"], sorted(row["matrix"].items()))
        require(proven == expected, "rehearsal did not verify every job's wait and start")
    release, = refs(rehearsal["release_evidence"])
    row = archive.json(release)
    ids = row["job_ids"]
    require(row.get("run_id") == run_id and row.get("attempt") == 1 and row.get("owner_user_id") == OWNER_ID
            and row.get("state") == "approved" and len(ids) == len(expected)
            and {id_value(job) for job in ids} == set(expected), "rehearsal did not prove one owner release for all jobs")


def commit_object(archive, ref):
    raw = whole_file(archive, ref)
    header, separator, _ = raw.partition(b"\n\n")
    lines = header.splitlines()
    require(separator and lines and re.fullmatch(rb"tree [0-9a-f]{40}", lines[0]), "invalid held Git commit body")
    parents = [line[7:].decode("ascii") for line in lines if line.startswith(b"parent ")]
    require(all(match(parent, COMMIT) for parent in parents)
            and lines[1:1 + len(parents)] == [f"parent {parent}".encode() for parent in parents]
            and sum(line.startswith(b"tree ") for line in lines) == 1, "invalid held Git parent headers")
    oid = hashlib.sha1(f"commit {len(raw)}\0".encode("ascii") + raw).hexdigest()
    return oid, lines[0][5:].decode("ascii"), parents


def validate_preapproval(archive, packet, expected, api, base):
    repository = api["repository"]["full_name"]
    head = api["head_sha"]
    require(packet["repository"] == repository and expected["event"] == "pull_request"
            and expected["action"] in ("synchronize", "reopened") and id_value(expected["pull_request"]) == 308
            and expected["workflow_id"] == api["workflow_id"] and expected["workflow_path"] == api["path"] == WORKFLOW
            and expected["pr_head"] == head and expected["expected_event_base"] == base
            and expected["head_ref"] == "measure/282-stage-a" and expected["base_ref"] == "main",
            "held expected trigger differs from the approved run")
    original = api_response(archive, expected["preapproval_pr"], f"/repos/{repository}/pulls/308")
    branch, main = original["head"], original["base"]
    oid, tree, parents = commit_object(archive, expected["preapproval_merge_object"])
    require(original["state"] == "open" and id_value(original["number"]) == 308
            and branch["repo"]["full_name"] == main["repo"]["full_name"] == repository
            and branch["ref"] == expected["head_ref"] and main["ref"] == expected["base_ref"]
            and main["sha"] == base and oid == original["merge_commit_sha"] and parents == [base, branch["sha"]],
            "unverified preapproval PR or test merge")
    alternate = expected["reviewed_merge_object"]
    if branch["sha"] == head:
        require(alternate is None, "unexpected alternate reviewed merge")
    else:
        _, tree, parents = commit_object(archive, alternate)
    require(tree == packet["expected_checkout_tree"] and parents == packet["expected_checkout_parents"] == [base, head],
            "preapproval merge does not prove the approved tree and parents")
    ancestry = expected["reviewed_head_ancestry"]
    require(isinstance(ancestry, list) and ancestry == sorted(ancestry, key=lambda ref: (
        ref["path"], ref["member"] or "", ref["locator"], ref["sha256"],
    )), "held ancestry references are out of canonical order")
    graph = {}
    for ref in ancestry:
        oid, _, ancestors = commit_object(archive, ref)
        require(oid not in graph, "duplicate reviewed head ancestry object")
        graph[oid] = ancestors
    pending, visited = [head], set()
    while pending:
        oid = pending.pop()
        if oid == base:
            return
        if oid not in visited:
            visited.add(oid)
            pending.extend(graph.get(oid, ()))
    raise FixtureError("reviewed head ancestry does not reach the event base")


def delivery_event(archive, observed, expected, api, endpoint):
    delivery_id = id_value(observed["delivery_id"])
    listing = pages(archive, observed["delivery_pages"], endpoint, {})
    possible = [row for row in listing.values() if row.get("event") == "pull_request"
                and row.get("action") == expected["action"]]
    require(len(possible) == 1 and possible[0]["id"] == delivery_id, "ambiguous authorized webhook delivery")
    delivered = api_response(archive, observed["delivery"], f"{endpoint}/{delivery_id}")
    payload = delivered["request"]["payload"]
    event = original_event_fields(payload, api["repository"]["full_name"])
    require(delivered["id"] == delivery_id and delivered["event"] == "pull_request"
            and delivered["action"] == event["action"] == expected["action"]
            and payload["repository"]["id"] == api["repository"]["id"]
            and payload["sender"]["id"] == observed["operator_user_id"]
            and (event["pull_request"], event["pr_head"], event["event_base"], event["head_ref"], event["base_ref"])
            == (308, expected["pr_head"], expected["expected_event_base"], expected["head_ref"], expected["base_ref"]),
            "original delivered event differs from the approved trigger")
    return event, observed["operator_user_id"]


def packet_approval(archive, receipt):
    approval = record(archive, receipt["approval_receipt"], "approval_receipt",
                      {"packet", "owner_message", "verbatim_approval", "owner_message_utc", "recorded_utc"})
    message = record(archive, approval["owner_message"], "owner_message",
                     {"message_id", "author_id", "owner_identity", "message_source", "text", "sent_utc", "packet_sha256"})
    identity = record(archive, message["owner_identity"], "owner_identity",
                      {"channel", "author_id", "identity_source", "recorded_utc", "recorded_utc_source"})
    identity_ref = message["owner_identity"]
    original = archive.json(message["message_source"])
    principal = archive.json(identity["identity_source"])
    established = archive.json(identity["recorded_utc_source"])
    source_meta = archive.metadata[archive_path(identity_ref["path"])]
    author = identity["author_id"]
    sha = receipt["packet"]["sha256"]
    require(source_meta.get("pin") == "owner_identity"
            and (type(author) is int and author > 0 or isinstance(author, str) and author.strip())
            and message["author_id"] == principal.get("author_id") == established.get("author_id") == author
            and (author == OWNER_ID or principal.get("owner_user_id") == OWNER_ID)
            and principal.get("channel") == established.get("channel") == original.get("channel") == identity["channel"]
            and principal.get("role") == "owner" and established.get("recorded_utc") == identity["recorded_utc"]
            and approval["packet"] == receipt["packet"] and message["packet_sha256"] == receipt["packet"]["sha256"]
            and all(original.get(field) == message[field] for field in ("message_id", "author_id", "sent_utc", "text"))
            and message["text"] == approval["verbatim_approval"]
            and approves_packet(message["text"], sha)
            and utc_key(message["sent_utc"]) == utc_key(approval["owner_message_utc"])
            and before(identity["recorded_utc"], message["sent_utc"])
            and before(message["sent_utc"], approval["recorded_utc"], inclusive=True)
            and before(approval["recorded_utc"], receipt["created_utc"]),
            "verified owner approval of the exact held packet is missing or late")
    return message["sent_utc"]


def verify_dispatch(archive, receipt_ref, receipt, journal_ref, run, initial):
    checked_record(receipt, "dispatch_receipt", RECEIPT_FIELDS)
    whole_file(archive, receipt_ref)
    journal = record(archive, journal_ref, "dispatch_log_entry", LOG_FIELDS)
    sequence = id_value(receipt["event_sequence"])
    common = ("event_id", "dispatch_step_id", "event_source", "run", "created_utc", "held_merge_sha")
    require(receipt["run"] == run and journal["dispatch_receipt"] == receipt_ref
            and id_value(journal["sequence"]) == sequence and all(journal[field] == receipt[field] for field in common)
            and journal["packet_sha256"] == receipt["packet"]["sha256"]
            and initial["run_api"] == receipt["run_api"], "held dispatch journal or original run response does not bind the receipt")
    source = archive.json(receipt["event_source"])
    require(all(isinstance(receipt[field], str) and receipt[field] and source.get(field) == receipt[field]
                for field in ("event_id", "dispatch_step_id"))
            and source.get("event_sequence") == sequence and source.get("run") == run,
            "held dispatch step lacks a bound original event")
    append = archive.json(journal["append_source"])
    require(append.get("initial_pending_source") == initial["observed_utc_source"]
            and append.get("receipt_durable_before_append") is True and append.get("dispatch_receipt") == receipt_ref
            and append.get("sequence") == sequence and append.get("recorded_utc") == journal["recorded_utc"]
            and all(append.get(field) == journal[field] for field in ("event_id", "dispatch_step_id", "run"))
            and (receipt["recorded_utc"] is None or append.get("receipt_recorded_utc") == receipt["recorded_utc"]),
            "held dispatch append evidence does not establish the durable write")
    previous = journal["previous_entry_sha256"]
    while sequence > 1:
        require(match(previous, SHA), "held dispatch journal prefix has a gap")
        paths = [path for path, (sha, _) in archive.files.items() if sha == previous]
        require(len(paths) == 1, "held dispatch journal prefix is missing or ambiguous")
        previous_ref = {"path": paths[0].as_posix(), "member": "", "locator": "", "sha256": previous}
        prior = record(archive, previous_ref, "dispatch_log_entry", LOG_FIELDS)
        sequence -= 1
        require(id_value(prior["sequence"]) == sequence and utc_key(prior["recorded_utc"]) <= utc_key(journal["recorded_utc"]),
                "held dispatch journal prefix order differs")
        journal, previous = prior, prior["previous_entry_sha256"]
    require(previous is None, "first held dispatch journal entry has a predecessor")
    return append["recorded_utc"]


def verify_authorization(archive, inputs, receipt, receipt_ref, run, stop, env, endpoint):
    authorization = closed(inputs["authorization"], {"comment", "readback"})
    readback = closed(authorization["readback"], {"observed_utc", "source"})
    capture = record(archive, readback["source"], "held_authorization_readback", {"observed_utc", "comment_id", "comment"})
    comment_id = id_value(capture["comment_id"])
    comment = api_response(archive, authorization["comment"], f"/repos/{run['repository']}/issues/comments/{comment_id}")
    body = comment["body"]
    authorized = comment["created_at"]
    require(capture["comment"] == authorization["comment"] and id_value(comment["id"]) == comment_id
            and capture["observed_utc"] == readback["observed_utc"] and comment["user"]["id"] == OWNER_ID
            and utc_key(authorized) == utc_key(comment["updated_at"])
            and authorizes_release(body, run["repository"], 308, run["run_id"], 1, env["name"], env["id"],
                                   receipt["event_sequence"], receipt_ref["sha256"])
            and comment["issue_url"] == f"https://api.github.com/repos/{run['repository']}/issues/308",
            "held authorization read-back, PR, owner or exact receipt binding differs")
    deployment = closed(inputs["deployment_review"], {"history", "approval"})
    history = api_response(archive, deployment["history"], f"{endpoint}/approvals")
    require(isinstance(history, list) and len(history) == 1 and deployment["approval"] == "/0",
            "held deployment review does not locate one complete approval")
    row = history[0]
    environments = row["environments"]
    require(row["user"]["id"] == OWNER_ID and row["state"] == "approved"
            and isinstance(environments, list) and len(environments) == 1 and same_named_id(environments[0], env, "name")
            and matches_deployment_review(row["comment"], comment_id, digest(body.encode("utf-8"))),
            "held deployment review does not bind owner authorization")
    released = row.get("submitted_at")
    if released is not None:
        require(before(released, stop, inclusive=True), "held release is not proved before the first actual start")
    return authorized, capture["observed_utc"], released


def verify_timeline(api, receipt, initial, append, fresh, authorization, readback, release, start, settings, clock, approved):
    skew = clock["max_utc_error_us"]
    write = receipt["recorded_utc"]
    lower = interval(clock["continuity_start_utc"])[0]
    upper = interval(clock["continuity_end_utc"])[0]
    controller = [initial, append, fresh, readback, settings["recorded_utc"]]
    if write is not None:
        controller.append(write)
    require(all(lower <= interval(stamp, skew)[0] and interval(stamp, skew)[1] <= upper for stamp in controller),
            "dispatch clock continuity does not cover all controller evidence")
    require(before(approved, api["created_at"]) and before(api["created_at"], initial, 0, skew)
            and before(initial, append, skew, skew) and before(append, authorization, skew)
            and before(authorization, readback, 0, skew, inclusive=True)
            and before(authorization, fresh, 0, skew)
            and before(fresh, release or start, skew)
            and before(settings["recorded_utc"], release or fresh, skew, 0 if release else skew)
            and (before(readback, fresh, skew, skew) or release is not None and before(readback, release, skew)),
            "held pending, durable writes, authorization and release intervals do not establish their required order")
    if write is not None:
        require(before(initial, write, skew, skew) and before(write, append, skew, skew, inclusive=True)
                and before(write, authorization, skew), "held receipt write is not proved within the dispatch window")


def verify_runs(archive, inputs, api, endpoint, repo, approved, upper):
    listing = pages(archive, inputs["workflow_run_pages"], f"/repos/{repo}/actions/workflows/{api['workflow_id']}/runs",
                    {"event": "pull_request", "created": f"{approved}..{upper}"}, "workflow_runs")
    candidates = []
    for row in listing.values():
        require(same_named_id(row.get("repository"), api["repository"], "full_name") and row.get("event") == "pull_request"
                and row.get("path") == api["path"] and row.get("workflow_id") == api["workflow_id"]
                and utc_key(approved) <= utc_key(row["created_at"]) <= utc_key(upper),
                "workflow listing contains an unrelated run or an out-of-window creation")
        if row.get("head_sha") == api["head_sha"]:
            candidates.append(row)
    latest = api_response(archive, inputs["latest_run"], endpoint)
    count = id_value(latest["run_attempt"])
    require(len(candidates) == 1 and same_run_identity(candidates[0], latest)
            and id_value(candidates[0]["run_attempt"]) <= count and same_run(latest, api, count)
            and latest["status"] == "completed",
            "workflow listing does not identify one unique completed bound run")
    expected = set(range(2, count + 1))
    for entry in inputs["later_attempts"]:
        closed(entry, {"attempt", "run_api", "jobs_pages", "pending_deployments", "review_history"})
        attempt = id_value(entry["attempt"])
        require(attempt in expected, "duplicate or unexpected later attempt")
        expected.remove(attempt)
        route = f"{endpoint}/attempts/{attempt}"
        response = api_response(archive, entry["run_api"], route)
        jobs = pages(archive, entry["jobs_pages"], f"{route}/jobs", {}, "jobs")
        for field in ("pending_deployments", "review_history"):
            context = archive.source(entry[field])
            require(type(context.get("attempt")) is int and context["attempt"] == attempt
                    and context.get("run_api") == entry["run_api"],
                    "later attempt deployment or review response lacks an attempt binding")
        pending = api_response(archive, entry["pending_deployments"], f"{endpoint}/pending_deployments")
        reviews = api_response(archive, entry["review_history"], f"{endpoint}/approvals")
        require(same_run(response, api, attempt) and response["status"] == "completed" and pending == reviews == []
                and all(job.get("run_id") == api["id"] and type(job.get("run_attempt")) is int
                        and job["run_attempt"] == attempt and job.get("status") == "completed" and job.get("conclusion") == "skipped"
                        and job.get("steps", []) == [] and job.get("started_at") is None for job in jobs.values()),
                "later attempt reached the environment or executed a job")
    require(not expected, "held evidence omits a later attempt")


def payload_expectations(archive, packet, workflow):
    payload = record(archive, packet["payload_manifest"], "payload_manifest", {"method", "inputs"})
    whole_file(archive, payload["method"])
    source_digests = {}
    for row in refs(payload["inputs"]):
        closed(row, {"name", "source"})
        name = archive_path(row["name"]).as_posix()
        require(name not in source_digests, "duplicate payload input")
        source_digests[name] = digest(whole_file(archive, row["source"]))
    require(source_digests.get(WORKFLOW) == digest(workflow), "payload manifest does not bind the reviewed workflow")
    payload_digest = digest(stable_json(source_digests))
    expected = {}
    for row in refs(packet["payload_expectations"]):
        closed(row, {"planned_phase_key", "payload_sha256"})
        planned_key(row["planned_phase_key"])
        phase = stable_json(row["planned_phase_key"])
        require(phase not in expected and row["payload_sha256"] == payload_digest,
                "packet phase does not bind the exact reviewed payload")
        expected[phase] = payload_digest
    selected = archive.json(packet["selection_index"], whole=True)["selections"]
    require(set(expected) == {stable_json(row["planned_phase_key"]) for row in selected},
            "packet payload expectations do not cover its selected phases")
    return expected


def verified_held_sources(archive, inputs, run, api, api_ref, receipt, receipt_ref, packet, workflow_ref,
                          job_pages, jobs, base):
    endpoint = f"/repos/{run['repository']}/actions/runs/{run['run_id']}"
    require(same_run(api_response(archive, api_ref, (endpoint, f"{endpoint}/attempts/1")), api, 1)
            and api["status"] == "completed",
            "attempt-one API snapshot does not establish the completed run")
    listing = pages(archive, [{"page": number, "response": ref} for number, ref in enumerate(job_pages, 1)],
                    f"{endpoint}/attempts/1/jobs", {}, "jobs")
    require(listing.keys() == jobs.keys() and all(
        all(listing[job_id][key] == job[key] for key in ("run_id", "run_attempt", "name"))
        for job_id, job in jobs.items()
    ), "attempt-one pagination does not match the deciding jobs")
    starts = []
    for job in jobs.values():
        if job.get("conclusion") != "skipped":
            starts.append(job.get("started_at"))
    require(starts and all(stamp is not None for stamp in starts), "first actual job start is unproved")
    first = min(starts, key=utc_key)
    checked_record(packet, "dispatch_packet", {"repository", "workflow", "workflow_file", "trigger_evidence",
                   "expected_checkout_sha", "expected_checkout_tree", "expected_checkout_parents", "selection_index",
                   "frozen_manifest", "payload_manifest", "payload_expectations", "ci_equivalence"})
    expected = record(archive, packet["trigger_evidence"], "held_trigger_expected", {"event", "action", "pull_request", "pr_head",
                      "expected_event_base", "head_ref", "base_ref", "workflow_id", "workflow_path", "preapproval_pr",
                      "preapproval_merge_object", "reviewed_merge_object", "reviewed_head_ancestry"})
    observed = record(archive, receipt["trigger_evidence"], "held_trigger_observed", {"run", "webhook_id", "delivery_id",
                      "operator_user_id", "delivery_pages", "delivery", "initial_pending"})
    require(observed["run"] == run and id_value(observed["webhook_id"]) > 0, "held delivery belongs to a different run")
    validate_preapproval(archive, packet, expected, api, base)
    workflow = whole_file(archive, packet["workflow_file"])
    require(workflow == whole_file(archive, workflow_ref), "reviewed and run-head workflow bytes differ")
    verify_admission(workflow, base)
    expected_payload = payload_expectations(archive, packet, workflow)
    settings = verify_settings(archive, inputs["settings"], run, api, observed)
    check_rehearsal(archive, settings, workflow, base, run["run_id"])
    clock = verify_clock(archive, inputs["clock"], run)
    env = {"name": settings["environment_name"], "id": settings["environment_id"]}
    webhook = f"/repos/{run['repository']}/hooks/{settings['webhook_id']}/deliveries"
    event = delivery_event(archive, observed, expected, api, webhook)
    approved = packet_approval(archive, receipt)
    initial = pending_observation(archive, observed["initial_pending"], api, endpoint, env)
    fresh = pending_observation(archive, inputs["fresh_pending"], api, endpoint, env)
    append = verify_dispatch(archive, receipt_ref, receipt, inputs["dispatch_log_entry"], run, observed["initial_pending"])
    authorization, readback, release = verify_authorization(archive, inputs, receipt, receipt_ref, run, first, env, endpoint)
    verify_timeline(api, receipt, initial, append, fresh, authorization, readback, release, first, settings, clock, approved)
    verify_runs(archive, inputs, api, endpoint, run["repository"], approved, release or first)
    return event, expected_payload
