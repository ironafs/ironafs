# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Raw and normalized sources for the offline held-run collector tests."""

from fixtures import EVIDENCE_PREFIX, stable_json
from records import digest, evidence

OWNER = 48739539
OPERATOR = 71
REPOSITORY_ID = 91
WORKFLOW_ID = 43
ENV = {"id": 64, "name": "stage-a-282"}
WORKFLOW_PATH = ".github/workflows/stage-a.yml"
CHECKOUT = "Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
CAPTURE = "Capture original event and pre-fixture checkout"
MEASURE = "Run reviewed manifests for this runner and context"
CREATED = "2026-12-06T20:53:59.570Z"
APPROVED = "2026-12-06T20:53:50Z"
FIRST = "2026-12-06T22:34:00Z"
JOB_NAME = "native-workspace (ubuntu-24.04, workspace, rustdoc, global)"


def timestamp(clock):
    return f"2026-12-06T20:{clock}Z"


def workflow(base, inert=False):
    step = "true\n        name: Rehearsal step" if inert else "bash run-a1.sh python3"
    return (f"""name: Stage A
on:
  pull_request:
    branches: [main]
    types: [reopened]
jobs:
  native-workspace:
    if: >-
      github.run_attempt == '1' &&
      github.event.number == 308 &&
      github.event.action == 'reopened' &&
      github.event.pull_request.head.repo.full_name == github.repository &&
      github.event.pull_request.base.repo.full_name == github.repository &&
      github.event.pull_request.base.sha == '{base}' &&
      github.event.pull_request.head.ref == 'measure/282-stage-a'
    environment: stage-a-282
    strategy:
      matrix:
        runner: [ubuntu-24.04]
        context: [workspace]
        entry: [rustdoc]
        git_variant: [global]
    runs-on: ubuntu-24.04
    steps:
      - run: {step}
""").encode()


def api(repo, run_id, head, *, attempt=1, status="completed"):
    repository = {"full_name": repo, "id": REPOSITORY_ID, "name": repo.split("/")[1], "node_id": "R_fixture",
                  "url": f"https://api.github.com/repos/{repo}", "private": False}
    actor = {"id": OPERATOR, "login": "dispatch-operator", "node_id": "U_fixture", "type": "User"}
    return {"id": run_id, "run_attempt": attempt, "repository": repository,
            "event": "pull_request", "path": WORKFLOW_PATH, "workflow_id": WORKFLOW_ID, "head_sha": head,
            "created_at": CREATED, "status": status, "actor": actor}


def requested(io, name, data, endpoint, query=None, *, source=None, next_page=None):
    response = io.archive(name, data)
    metadata = io.files[-1].setdefault("source", {})
    capture = {"endpoint": endpoint, "query": query or {}, "response": response, "next_page": next_page}
    metadata.update(source or {}, request=io.archive(name + ".request.json", capture))
    return response


def stage_input(io, inputs, repo, run_id, head, base, tree, merge, commit, ancestry,
                mutation=None, pinned=False):
    run = {"repository": repo, "workflow": "a1", "run_id": run_id, "attempt": 1}
    prefix = f"/repos/{repo}/actions/runs/{run_id}"
    holder = api(repo, run_id, head, status="waiting")
    original_event = {
        "action": "reopened", "number": 308, "repository": holder["repository"], "sender": {"id": OPERATOR},
        "pull_request": {"number": 308, "base": {"sha": base, "ref": "main", "repo": holder["repository"]},
                         "head": {"sha": head, "ref": "measure/282-stage-a", "repo": holder["repository"]}},
    }

    def pending(label, stamp, *, wrong_run=False):
        current = api(repo, run_id + wrong_run, head, status="waiting")
        if mutation == "api_extras":
            current["repository"]["description"] = "Description at pending capture"
            current["actor"]["avatar_url"] = "https://example.org/avatar-at-pending"
        snapshot = requested(io, f"{label}-run.json", current, f"{prefix}/attempts/1")
        environment = {**ENV, "url": f"https://api.github.com/repos/{repo}/environments/{ENV['name']}"}
        deployments = requested(io, f"{label}-deployments.json", [{"environment": environment}], f"{prefix}/pending_deployments")
        binding = {"run_api": snapshot, "pending_deployments": deployments, "observed_utc": stamp}
        return {**binding, "observed_utc_source": io.archive(f"{label}-capture.json", binding)}

    initial = pending("initial", timestamp("54:22"))
    merge_ref = io.archive("merge.object", commit)
    preapproval_pr = requested(io, "preapproval-pr.json", {
        **original_event["pull_request"], "state": "open", "merge_commit_sha": merge,
    }, f"/repos/{repo}/pulls/308")
    workflow_ref = inputs["workflow_at_head"]
    expected_action = "synchronize" if mutation == "synchronize_dispatch" else "reopened"
    expected = io.archive("expected.json", evidence(
        "held_trigger_expected", event="pull_request", action=expected_action, pull_request=308, pr_head=head,
        expected_event_base=base, head_ref="measure/282-stage-a", base_ref="main", workflow_id=WORKFLOW_ID,
        workflow_path=WORKFLOW_PATH, preapproval_pr=preapproval_pr, preapproval_merge_object=merge_ref,
        reviewed_merge_object=None, reviewed_head_ancestry=[io.archive("head.object", ancestry)],
    ))
    webhook = f"/repos/{repo}/hooks/45/deliveries"
    listing_row = {"id": 52, "event": "pull_request", "action": "reopened"}
    delivery_list = requested(io, "deliveries.json", [listing_row], webhook, {"page": 1})
    delivery = requested(io, "delivery.json", {**listing_row, "request": {"payload": original_event}}, f"{webhook}/52")
    observed = io.archive("observed.json", evidence(
        "held_trigger_observed", run=run, webhook_id=45, delivery_id=52, operator_user_id=OPERATOR,
        delivery_pages=[{"page": 1, "response": delivery_list}], delivery=delivery, initial_pending=initial,
    ))
    ci = io.archive("ci-at-base.yml", b"fixture CI bytes\n")
    recheck = io.archive("equivalent.md", b"fixture recheck\n")
    reviews = [io.archive(f"{name}.json", {"reviewer": name}) for name in ("gl", "ds")]

    def citation(ref):
        return {"citation": ref["path"], "sha256": ref["sha256"]}

    registry = io.archive("equivalent-revisions-r3.json", {"equivalent_revisions": [{
        "base_commit": base, "ci_yml_sha256": ci["sha256"], "recheck": citation(recheck),
        "receipts": [citation(ref) for ref in reviews],
    }]})
    packet = io.archive("packet.json", evidence(
        "dispatch_packet", repository=repo, workflow="a1", workflow_file=workflow_ref, trigger_evidence=expected,
        selection_index=inputs["selection_index"], frozen_manifest=inputs["frozen_manifest"],
        payload_manifest=io.archive("payload.json", evidence("payload_manifest", method=inputs["method"], inputs=[
            {"name": WORKFLOW_PATH, "source": workflow_ref}])),
        payload_expectations=[{"planned_phase_key": row["planned_phase_key"], "payload_sha256": digest(stable_json({WORKFLOW_PATH: workflow_ref["sha256"]}))}
                              for row in io.output(inputs["selection_index"])["selections"]],
        expected_checkout_sha=None, expected_checkout_tree=tree, expected_checkout_parents=[base, head],
        ci_equivalence=None if pinned else {"recheck": recheck, "family_review_approvals": reviews},
    ))
    approved_text = f"Approve dispatch packet {packet['sha256']}"
    if mutation == "approval_wording":
        approved_text = f" \nI APPROVE\tTHE DISPATCH PACKET {packet['sha256'].upper()}. \n"
    elif mutation == "approval_url":
        approved_text = f"I approve dispatch packet [archive](example.org/{packet['sha256']})."
    elif mutation == "approval_visible_link":
        approved_text = f"Approved dispatch packet [`{packet['sha256']}`](example.org/artifact)."
    message = {"channel": "controller", "message_id": "approval-1", "author_id": OWNER,
               "text": approved_text, "sent_utc": APPROVED}
    identity = io.archive("owner-identity.json", evidence(
        "owner_identity", channel="controller", author_id=OWNER, recorded_utc=timestamp("53:00"),
        identity_source=io.archive("owner-source.json", {"channel": "controller", "author_id": OWNER, "role": "owner"}),
        recorded_utc_source=io.archive("owner-time.json", {"channel": "controller", "author_id": OWNER,
                                                          "recorded_utc": timestamp("53:00")}),
    ))
    io.files[-1]["pin"] = "owner_identity"
    owner_msg = io.archive("owner-msg.json", evidence("owner_message", **{k: v for k, v in message.items() if k != "channel"},
                                                     packet_sha256=packet["sha256"], owner_identity=identity,
                                                     message_source=io.archive("owner-original.json", message)))
    approval = io.archive("approval.json", evidence("approval_receipt", packet=packet, owner_message=owner_msg,
                                                    verbatim_approval=approved_text, owner_message_utc=APPROVED,
                                                    recorded_utc=timestamp("53:54")))
    event_binding = {"run": run, "event_id": "dispatch-1", "dispatch_step_id": "reopen-1"}
    source = io.archive("dispatch-event.json", {**event_binding, "event_sequence": 1})
    written, appended = timestamp("54:27"), timestamp("54:30")
    dispatch = io.archive("dispatch.json", evidence(
        "dispatch_receipt", **event_binding, packet=packet, approval_receipt=approval, trigger_evidence=observed,
        event_sequence=1, event_source=source, run_api=initial["run_api"], created_utc=CREATED, recorded_utc=written,
        held_merge_sha=merge, held_merge_object=merge_ref,
    ))
    append_source = io.archive("append.json", {"initial_pending_source": initial["observed_utc_source"],
        "receipt_durable_before_append": True, "receipt_recorded_utc": written, "recorded_utc": appended,
        "dispatch_receipt": dispatch, "sequence": 1, **event_binding})
    journal = io.archive("journal.json", evidence("dispatch_log_entry", **event_binding, sequence=1,
        previous_entry_sha256=None, event_source=source, packet_sha256=packet["sha256"], dispatch_receipt=dispatch,
        recorded_utc=appended, append_source=append_source, held_merge_sha=merge, created_utc=CREATED))

    chosen = {"job_id": 29, "job_key": "native-workspace", "matrix": {
        "runner": "ubuntu-24.04", "context": "workspace", "entry": "rustdoc", "git_variant": "global"}}
    rehearsal_run = {"run_id": 27, "attempt": 1}
    rehearsal = io.archive("archive/rehearsals/27/single-release.json", evidence(
        "single_release_rehearsal", **rehearsal_run, repository_id=REPOSITORY_ID, reviewed_workflow=workflow_ref,
        rehearsal_workflow=io.archive("rehearsal.yml", workflow(base, inert=True)), eligible_jobs=[chosen],
        waiting_evidence=[io.archive("rehearsal-waiting.json", {**rehearsal_run, **chosen, "state": "waiting"})],
        release_evidence=[io.archive("rehearsal-release.json", {**rehearsal_run, "owner_user_id": OWNER,
                                                              "state": "approved", "job_ids": [29]})],
        attempt_jobs_evidence=[io.archive("rehearsal-started.json", {**rehearsal_run, **chosen, "state": "started"})],
    ))
    sections = {
        "access_evidence": {"repository_id": REPOSITORY_ID, "operator_user_id": OPERATOR, "operator_repository_role": "write",
                            "operator_can_administer": False, "operator_can_review": False},
        "app_permissions_evidence": {"collector_installation_id": 72, "collector_can_administer": False,
            "collector_can_review": False, "collector_repository_permissions": {"webhooks": "read", "actions": "read"}},
        "webhook_evidence": {"webhook_id": 45},
        "environment_evidence": {"environment_id": ENV["id"], "environment_name": ENV["name"], "required_reviewer_user_ids": [OWNER],
            "allowed_deployment_refs": ["refs/pull/308/merge", "refs/pull/311/merge"], "prevent_self_review": True,
            "allow_admin_bypass": False, "environment_secret_count": 0, "environment_variable_count": 0},
    }
    settings = evidence("dispatch_settings", run_id=run_id, attempt=1, recorded_utc=timestamp("54:33"),
                        owner_user_id=OWNER, single_release_rehearsal=rehearsal)
    for field, fields in sections.items():
        settings.update(fields)
        settings[field] = [io.archive(f"{field}.json", {"observer_user_id": OWNER, **fields})]
    if mutation == "settings":
        settings["operator_can_review"] = True
    if mutation == "skeleton":
        settings = evidence("dispatch_settings", run_id=run_id, attempt=1)
    sample = {"source": "controller-utc-service", "synchronized": True, "clock_step": mutation == "clock",
              "start_utc": timestamp("54:16"), "end_utc": timestamp("57:00"), "max_utc_error_us": 30}
    clock = io.archive("clock.json", evidence("dispatch_clock", run_id=run_id, attempt=1, source=sample["source"],
        continuity_start_utc=timestamp("54:16"), continuity_end_utc=timestamp("57:00"), max_utc_error_us=50,
        bound_evidence=[io.archive("clock-measurement.json", sample)],
        continuity_evidence=[io.archive("clock-continuity.json", sample)]))

    owner_text = (f"Authorize release {repo} pull/308 run {run_id} attempt 1 {ENV['name']} environment {ENV['id']} "
                  f"sequence 1 receipt {dispatch['sha256']}")
    if mutation == "authorization_wording":
        owner_text = " \nI " + owner_text.upper().replace(" ATTEMPT ", "\t\nATTEMPT ") + ". \n"
    elif mutation == "authorization_conflict":
        owner_text += ". Run ID: 99"
    elif mutation == "authorization_url":
        owner_text = owner_text.replace(dispatch["sha256"], f"https://example.org/({dispatch['sha256']})")
    comment = requested(io, "comment.json", {"id": 31, "user": {"id": OWNER}, "body": owner_text,
        "created_at": timestamp("55:00"), "updated_at": timestamp("55:00"), "issue_url": f"https://api.github.com/repos/{repo}/issues/308"},
        f"/repos/{repo}/issues/comments/31")
    readback = io.archive("readback.json", evidence("held_authorization_readback", comment=comment, comment_id=31,
                                                  observed_utc=timestamp("55:04")))
    fresh = pending("fresh", timestamp("54:50" if mutation == "early_fresh" else "55:10"),
                    wrong_run=mutation == "fresh_run")
    if mutation in ("fresh_source", "skeleton"):
        fresh["observed_utc_source"] = readback
    reviewed_environment = {**ENV, "node_id": "EN_fixture", "created_at": timestamp("53:00"),
                            "protection_rules": [{"type": "required_reviewers"}]}
    if mutation == "wrong_review_environment":
        reviewed_environment = {**ENV, "id": ENV["id"] + 1}
    review_digest = digest(owner_text.encode("utf-8"))
    review_comment = f"31 {review_digest}"
    if mutation in ("authorization_wording", "review_wording"):
        review_comment = f" \n31\t{review_digest.upper()}. \n"
    elif mutation == "review_wrong_digest":
        review_comment = "31 " + "0" * 64
    elif mutation == "review_extra_text":
        review_comment += " approved"
    history = requested(io, "history.json", [{"state": "approved", "user": {"id": OWNER}, "environments": [reviewed_environment],
        "comment": review_comment}], f"{prefix}/approvals")

    listed_row = {**api(repo, run_id, head, status="waiting"), "updated_at": timestamp("55:10"), "conclusion": None}
    latest_row = {**api(repo, run_id, head, attempt=2), "updated_at": "2026-12-06T22:52:00Z", "conclusion": "skipped"}
    if mutation == "api_extras":
        listed_row["repository"]["description"] = "Description at workflow listing"
        latest_row["actor"]["avatar_url"] = "https://example.org/avatar"
    if mutation == "wrong_listing_id":
        listed_row["id"] = run_id + 2
    latest = requested(io, "latest.json", latest_row, prefix)
    old_run = {**latest_row, "id": run_id + 1, "head_sha": "b" * 40, "created_at": timestamp("54:40")}
    endpoint = f"/repos/{repo}/actions/workflows/{WORKFLOW_ID}/runs"
    run_query = {"event": "pull_request", "created": f"{APPROVED}..{FIRST}"}
    if mutation == "wrong_run_query":
        run_query["created"] = f"{CREATED}..{FIRST}"
    listing = [
        {"page": 1, "response": requested(io, "runs-1.json", {"total_count": 2, "workflow_runs": [old_run]},
                                          endpoint, {**run_query, "page": 1}, next_page=2)},
        {"page": 2, "response": requested(io, "runs-2.json", {"total_count": 2, "workflow_runs": [listed_row]},
                                          endpoint, {**run_query, "page": 2})},
    ]
    if mutation == "truncated_listing":
        listing.pop()
    retry = requested(io, "retry.json", latest_row, f"{prefix}/attempts/2")
    retry_job = {"id": 26, "run_id": run_id, "run_attempt": 2, "status": "completed", "conclusion": "skipped",
                 "started_at": None, "steps": []}
    if mutation in ("skipped_without_steps", "api_extras"):
        del retry_job["steps"]
    if mutation == "skipped_without_start":
        del retry_job["started_at"]
    if mutation == "retry_executed":
        retry_job.update(conclusion="success", started_at="2026-12-06T22:50:00Z",
                         steps=[{"status": "completed", "conclusion": "success"}])
    jobs2 = requested(io, "jobs2.json", {"total_count": 1, "jobs": [retry_job]},
                      f"{prefix}/attempts/2/jobs", {"page": 1})
    scope = {"attempt": 2, "run_api": retry}
    pending_retry = requested(io, "retry-pending.json", [], f"{prefix}/pending_deployments", source=scope)
    review_retry = requested(io, "retry-review.json", [], f"{prefix}/approvals", source=scope)

    payload = io.archive("event.json", original_event)
    raw = next(row for row in io.log if row["kind"] == "checkout")
    driver = evidence("driver_checkout", **{k: v for k, v in raw.items() if k not in ("kind", "schema_version", "phase", "subrun_id")},
                      event_sha256=payload["sha256"], matrix=chosen["matrix"])
    checkout_start = f"2026-12-06T22:34:05Z ##[group]{CHECKOUT}\n".encode()
    fetch = f"2026-12-06T22:34:10Z /usr/bin/git fetch origin +{merge}:refs/remotes/pull/308/merge\n".encode()
    capture_start = f"2026-12-06T22:34:19Z ##[group]{CAPTURE}\n".encode()
    capture_stamp = b"2026-12-06T22:34:20Z " if mutation != "capture_outside_step" else b"2026-12-06T22:35:20Z "
    capture = capture_stamp + EVIDENCE_PREFIX.encode() + stable_json(driver)
    measurement = b"".join(b"2026-12-06T22:35:02Z " + EVIDENCE_PREFIX.encode() + stable_json(row) for row in io.log)
    complete_log = checkout_start + fetch + capture_start + capture + measurement
    full = requested(io, "full-job.log", complete_log, f"/repos/{repo}/actions/jobs/25/logs",
                     source={"run_id": run_id, "attempt": 1, "job_id": 25, "steps": [
                         {"number": 2, "locator": "L1-L2"}, {"number": 4, "locator": "L3-L4"},
                         {"number": 5, "locator": f"L5-L{len(io.log) + 4}"}]})
    inputs["jobs"][0]["runner_log"] = {**full, "locator": f"L5-L{len(io.log) + 4}"}
    checkout_log = {**full, "locator": "L2-L2"}
    if mutation == "unrelated_checkout":
        checkout_log = {**io.archive("unrelated.log", fetch), "locator": "L1-L1"}
    inputs["jobs"][0]["held_checkout"] = {"checkout_step_number": 2, "event_payload": payload,
                                          "checkout_log": checkout_log, "driver_checkout": {**full, "locator": "L4-L4"}}
    if not pinned:
        inputs.update(ci_at_base=ci, ci_equivalence_index=registry)
    inputs.update(dispatch_receipt=dispatch, held_run={
        "dispatch_log_entry": journal, "settings": io.archive("settings.json", settings), "clock": clock,
        "workflow_run_pages": listing, "latest_run": latest, "later_attempts": [{"attempt": 2, "run_api": retry,
            "jobs_pages": [{"page": 1, "response": jobs2}], "pending_deployments": pending_retry, "review_history": review_retry}],
        "authorization": {"comment": comment, "readback": {"observed_utc": timestamp("55:04"), "source": readback}},
        "fresh_pending": fresh, "deployment_review": {"history": history, "approval": "/0"},
    })
