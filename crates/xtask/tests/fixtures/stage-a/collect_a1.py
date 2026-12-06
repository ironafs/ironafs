# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bind A1 runner evidence to retained archive inputs without contacting the runner."""

from dataclasses import dataclass
from datetime import timedelta
import hashlib
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
from zipfile import BadZipFile, ZipFile

from compare import denied, evidence_order, inherited_home_denied, match_digest, reached_all
from fixtures import (
    EVIDENCE_PREFIX, FixtureError, Layout, RunIdentity, evidence_json, match, read_json, small_regular_file, stable_json,
    strict_object, write_new,
)
from records import (
    A1_IMAGE_VERSION, A1_PR_BASE, A1_STEP, ACCESS_PATHS, ASSETS, CHALLENGE, COMMIT, ENTRIES, GIT_VARIANTS, HEX_ID, PHASES, SHA,
    a1_job_key, a1_job_name,
    checked_a1_job, checked_a1_result, checked_fields, digest, evidence, hosted_fields, inherited_home_scope, utc_key, utc_now,
)

ARCHIVE_LIMIT = 64 * 1024 * 1024
WORKFLOW = ".github/workflows/stage-a.yml"
HELD_ADOPTED_UTC = "2026-12-06T18:38:15Z"
CHECKOUT_ACTION = "Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
CAPTURE_STEP = "Capture original event and pre-fixture checkout"
MEASUREMENT_STEPS = {"Run reviewed manifests for this runner and context", "Run reviewed manifests in the legacy C runtime"}
REFERENCE_FIELDS = {"path", "member", "locator", "sha256"}
HEADERS = {
    "checkout": {"github_sha", "checkout_sha", "checkout_tree", "checkout_parents", "event", "provenance"},
    "phase_start": {"started_utc"},
    "phase_execution": {"started_utc", "completed_utc", "status", "exit_code"},
    "deadline": {"seconds", "applied", "expired"},
    "probe_emission": {"observation"},
    "runner_result": {"result"},
}


def closed(value, fields):
    if not isinstance(value, dict) or value.keys() != set(fields):
        raise FixtureError("unexpected evidence fields")
    return value


def checked_record(value, kind, fields):
    closed(value, {"schema_version", "kind", *fields})
    if type(value["schema_version"]) is not int or value["schema_version"] != 1 or value["kind"] != kind:
        raise FixtureError("unexpected evidence kind or version")
    return value


def archive_path(value):
    if not isinstance(value, str) or "\\" in value or "\0" in value:
        raise FixtureError("invalid archive path")
    path = PurePosixPath(value)
    if not path.parts or path.is_absolute() or ".." in path.parts or path.as_posix() != value:
        raise FixtureError("invalid archive path")
    return path


def id_value(value):
    if type(value) is not int or value <= 0:
        raise FixtureError("expected a positive numeric ID")
    return value


def at(reference, locator):
    return {**reference, "locator": locator, "member": reference["member"] or None}


def timestamp_source(emission):
    locator = emission["locator"]
    if match(locator, r"L[1-9][0-9]*-L[1-9][0-9]*"):
        return emission
    if locator == "" or isinstance(locator, str) and locator.startswith("/") and not re.search(r"~(?:[^01]|$)", locator):
        return {**emission, "locator": locator + "/observed_utc"}
    raise FixtureError("invalid probe emission locator")


def checked_a1_packet(packet):
    if packet["workflow"] != "a1" or {"miri_evidence_mode", "miri_qualification"} & packet.keys():
        raise FixtureError("Miri-only evidence fields cannot appear in an A1 packet")


def authorization_readback(comment, response):
    closed(comment, REFERENCE_FIELDS)
    if comment["locator"] != "":
        raise FixtureError("authorization capture must bind the complete response")
    return evidence("held_authorization_readback", observed_utc=utc_now(), comment_id=id_value(response["id"]),
                    comment=comment)


@dataclass(frozen=True)
class LogRecord:
    value: dict
    source: dict
    line: int


class Archive:
    def __init__(self, root, expected_sha256):
        self.root = root.resolve(strict=True)
        raw = small_regular_file(self.root / "MANIFEST.json", ARCHIVE_LIMIT)
        if digest(raw) != expected_sha256:
            raise FixtureError("archive manifest digest mismatch")
        self.files = {}
        for row in json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object)["files"]:
            name = archive_path(row["archive_path"])
            if (name in self.files or not match(row["sha256"], SHA) or type(row["size"]) is not int
                    or row["size"] < 0):
                raise FixtureError("invalid archive manifest entry")
            self.files[name] = row["sha256"], row["size"]

    def bytes(self, reference):
        closed(reference, REFERENCE_FIELDS)
        name = archive_path(reference["path"])
        expected, size = self.files[name]
        path = self.root / name
        if reference["sha256"] != expected or path.resolve(strict=True) != path or size > ARCHIVE_LIMIT:
            raise FixtureError("archive source is not pinned")
        raw = small_regular_file(path, size)
        if len(raw) != size or digest(raw) != expected:
            raise FixtureError("archive source digest mismatch")
        member = reference["member"]
        if member in (None, ""):
            return raw
        archive_path(member)
        try:
            with ZipFile(BytesIO(raw)) as entries:
                matches = [entry for entry in entries.infolist() if entry.filename == member]
                if len(matches) != 1 or matches[0].is_dir() or matches[0].file_size > ARCHIVE_LIMIT:
                    raise FixtureError("missing, oversized or ambiguous archive member")
                with entries.open(matches[0]) as source:
                    result = source.read(ARCHIVE_LIMIT + 1)
                if len(result) != matches[0].file_size:
                    raise FixtureError("archive member length mismatch")
                return result
        except (BadZipFile, RuntimeError, NotImplementedError) as error:
            raise FixtureError("invalid archive member") from error

    def json(self, reference, *, whole=False):
        raw = self.bytes(reference)
        locator = reference["locator"]
        value = json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object)
        if locator == "":
            return value
        if whole or not isinstance(locator, str) or not locator.startswith("/"):
            raise FixtureError("unexpected JSON locator")
        for token in locator[1:].split("/"):
            if re.search(r"~(?:[^01]|$)", token):
                raise FixtureError("invalid JSON pointer escape")
            field = token.replace("~1", "/").replace("~0", "~")
            if isinstance(value, list) and re.fullmatch(r"0|[1-9][0-9]{0,8}", field):
                if int(field) >= len(value):
                    raise FixtureError("unresolved JSON pointer")
                value = value[int(field)]
            elif isinstance(value, dict) and field in value:
                value = value[field]
            else:
                raise FixtureError("unresolved JSON pointer")
        return value

    def log_records(self, reference):
        for index, line in self.text_lines(reference):
            prefix = EVIDENCE_PREFIX.encode("ascii")
            if line.startswith(prefix):
                body = line[len(prefix):]
            else:
                stamp, separator, rest = line.partition(b" ")
                if not separator or not rest.startswith(prefix):
                    continue
                utc_key(stamp.decode("ascii"))
                body = rest[len(prefix):]
            if len(body) > 16384:
                raise FixtureError("oversized runner record")
            value = json.loads(body.decode("ascii"), object_pairs_hook=strict_object)
            yield LogRecord(value, at(reference, f"L{index}-L{index}"), index)

    def text_lines(self, reference):
        lines = self.bytes(reference).split(b"\n")
        first, last = 1, len(lines)
        if reference["locator"] != "":
            match_range = re.fullmatch(r"L([1-9][0-9]{0,8})-L([1-9][0-9]{0,8})", reference["locator"])
            if not match_range:
                raise FixtureError("invalid job log line range")
            first, last = map(int, match_range.groups())
            if not first <= last <= len(lines):
                raise FixtureError("job log locator outside source")
        for index in range(first, last + 1):
            yield index, lines[index - 1].rstrip(b"\r")


def phase_times(execution, job, observed):
    try:
        start = utc_key(execution["started_utc"])
        stop = utc_key(execution["completed_utc"])
        valid = utc_key(job["started_at"]) <= start <= stop <= utc_key(job["completed_at"])
    except (ValueError, KeyError):
        return False, False
    try:
        in_phase = valid and start <= utc_key(observed) <= stop
    except ValueError:
        in_phase = False
    return valid, in_phase


def phase_deadline(deadline, execution, required):
    if not required or deadline is None:
        return None, not required and deadline is None
    raw = deadline.value
    result = {key: raw[key] for key in ("seconds", "applied", "expired")}
    if (type(result["seconds"]) is not int or result["seconds"] != 300
            or type(result["applied"]) is not bool or type(result["expired"]) is not bool
            or result["expired"] and not result["applied"]):
        return None, False
    result["source"] = deadline.source
    try:
        second, fraction = utc_key(execution["started_utc"])
        completed = utc_key(execution["completed_utc"])
    except (ValueError, KeyError):
        return result, False
    return result, result["applied"] and not result["expired"] and completed <= (second + timedelta(seconds=300), fraction)


def planned_key(value):
    closed(value, {"identity", "phase", "subrun_id"})
    identity = closed(value["identity"], {"kind", "key"})
    key = identity["key"]
    if (identity["kind"] not in ("baseline", "isolated") or not isinstance(key, list) or len(key) != 5
            or not all(isinstance(part, str) and part for part in key) or key[2] not in ENTRIES
            or key[3] not in GIT_VARIANTS or key[4] not in ASSETS or value["phase"] not in PHASES
            or not match(value["subrun_id"], HEX_ID)):
        raise FixtureError("invalid A1 planned phase key")
    return tuple(key)


def operation_key(row):
    return row["selector"], row["operation"], row["role"]


def indexed_markers(archive, reference):
    record = checked_record(archive.json(reference, whole=True), "frozen_manifest", {"operations"})
    expected = {}
    for index, row in enumerate(record["operations"]):
        closed(row, {"planned_phase_key", "selector", "operation", "role", "marker_sha256", "source"})
        planned_key(row["planned_phase_key"])
        key = stable_json(row["planned_phase_key"]), operation_key(row)
        if key in expected or not match(row["marker_sha256"], SHA):
            raise FixtureError("invalid frozen marker binding")
        # Validate the archived fixture reference without copying its contents into intake.
        archive.bytes(row["source"])
        expected[key] = row["marker_sha256"], at(reference, f"/operations/{index}/marker_sha256")
    return expected


def index_selections(archive, reference, frozen_manifest):
    selections = {}
    record = checked_record(archive.json(reference, whole=True), "selection_index", {"selections"})
    for slot in record["selections"]:
        closed(slot, {"planned_phase_key", "selection"})
        phase = slot["planned_phase_key"]
        identity = planned_key(phase)
        key = stable_json(phase)
        ref = slot["selection"]
        selected = checked_record(archive.json(ref, whole=True), "selection", {
            "planned_phase_key", "plan", "entry_point", "body_id", "invocation", "selected_inputs",
            "operations", "frozen_manifest", "recorded_utc",
        })
        if (selected["planned_phase_key"] != phase or selected["entry_point"] != identity[2] or key in selections
                or not isinstance(selected["body_id"], str) or not selected["body_id"]
                or selected["frozen_manifest"] != frozen_manifest or not selected["selected_inputs"]):
            raise FixtureError("selection is not bound to the planned phase")
        utc_key(selected["recorded_utc"])
        for source in (selected["plan"], selected["invocation"]):
            archive.bytes(source)
        for entry in selected["selected_inputs"]:
            closed(entry, {"role", "source"})
            archive.bytes(entry["source"])
        for row in selected["operations"]:
            closed(row, {"selector", "operation", "role", "planned_path", "expected_outcomes"})
            outcomes = row["expected_outcomes"]
            if not isinstance(outcomes, list) or not outcomes or any(
                outcome not in ("absent", "denied", "marker-match") for outcome in outcomes
            ):
                raise FixtureError("selection outcomes must name the expected results")
        if len({operation_key(op) for op in selected["operations"]}) != len(selected["operations"]):
            raise FixtureError("conflicting planned operations")
        selections[key] = selected, ref
    return selections


def phase_groups(archive, binding, jobs, run):
    closed(binding, {"job_api", "runner_log", "hosted_job", "step_number"} | ({"held_checkout"} & binding.keys()))
    job = archive.json(binding["job_api"])
    job_id = id_value(job["id"])
    step_number = id_value(binding["step_number"])
    if jobs.get(job_id) != job or len([step for step in job["steps"] if step["number"] == step_number
                                      and step["name"] in MEASUREMENT_STEPS]) != 1:
        raise FixtureError("runner log doesn't cite the attempt's measurement step")
    hosted = closed(archive.json(binding["hosted_job"], whole=True), {"context", "image_version", "provenance"})
    trusted = hosted["provenance"]
    checked_a1_job(trusted, hosted["context"])
    checked_fields({"image_version": hosted["image_version"]}, {"image_version": A1_IMAGE_VERSION})
    if (trusted["repository"] != run["repository"] or int(trusted["run_id"]) != run["run_id"]
            or int(trusted["attempt"]) != run["attempt"] or trusted["pull_request"] != "308"
            or trusted["runner"] not in job["labels"]):
        raise FixtureError("hosted provenance differs from run and job")
    groups = {}
    for logged in archive.log_records(binding["runner_log"]):
        record = logged.value
        kind = record["kind"]
        if kind == "selection_used":
            checked_record(record, kind, {"planned_phase_key", "entry_point", "body_id", "selected_inputs", "operations"})
            identity = planned_key(record["planned_phase_key"])
            phase = record["planned_phase_key"]
            subrun, name, asset = phase["subrun_id"], phase["phase"], identity[-1]
            if identity[:2] != (trusted["runner"], hosted["context"]):
                raise FixtureError("selection does not belong to the measurement job")
            if job.get("name") != a1_job_name(trusted["job"], *identity[:4]):
                raise FixtureError("selection does not belong to the matrix child")
            slot = (kind, asset)
        elif kind in HEADERS:
            checked_record(record, kind, {"subrun_id", "phase", *HEADERS[kind]})
            subrun, name = record["subrun_id"], record["phase"]
            if not match(subrun, HEX_ID) or name not in PHASES:
                raise FixtureError("invalid logged phase identity")
            slot = kind
        else:
            raise FixtureError("unknown runner evidence")
        group = groups.setdefault((subrun, name), {})
        if slot in group:
            raise FixtureError("conflicting runner records for one phase")
        group[slot] = logged
    for (subrun, name), logs in groups.items():
        yield ({**run, "subrun_id": subrun, "phase": name, "job_id": job_id, "step_number": step_number},
               logs, binding, job, hosted)


def checkout_provenance(record, hosted, key):
    trusted = hosted["provenance"]
    event = closed(record["event"], {"name", "action", "repository", "pull_request", "head_ref", "base_ref",
                                     "head_repository", "base_repository", "pr_head", "event_base", "workflow_ref"})
    name, base, head, checkout = (trusted[field] for field in ("repository", "base", "head", "checkout"))
    if (record["provenance"] != trusted or not match(record["checkout_tree"], COMMIT)
            or record["checkout_parents"] != [base, head] or record["github_sha"] != checkout
            or record["checkout_sha"] != checkout or event["action"] not in ("synchronize", "reopened")
            or event != {"name": "pull_request", "action": event["action"], "repository": name, "pull_request": 308,
                         "head_ref": "measure/282-stage-a", "base_ref": "main", "head_repository": name,
                         "base_repository": name, "pr_head": head, "event_base": base,
                         "workflow_ref": f"{name}/{WORKFLOW}@refs/pull/308/merge"}):
        return None
    return {
        "measurement_context": hosted["context"], "runner": trusted["runner"], "image_build": hosted["image_version"],
        "architecture": trusted["architecture"], "job_id": key["job_id"], "job": trusted["job"], "step": A1_STEP,
        "pr_head": head, "checkout_sha": checkout, "checkout_tree": record["checkout_tree"],
        "payload_sha256": trusted["payload_sha256"], "base": base,
        "run": {"run_id": key["run_id"], "attempt": key["attempt"]}, "repository": name, "pull_request": 308,
        "operator": trusted["operator"], "initiator": trusted["initiator"], "target": None, "additional_plan_fields": [],
    }


def locator_rows(plan):
    _, context, entry, _, asset = planned_key(plan)
    layout = Layout(RunIdentity(plan["subrun_id"], "", "a1", context, entry))
    return {
        (selector, operation, role): layout.selector_path(selector, lookup)
        for operation, selector in ACCESS_PATHS[asset].items()
        for role, lookup in (("protected", "protected"), ("witness", "admitted"))
    }


def selection_matches(used, selected, plan, paths, probe):
    if used is None or selected is None:
        return False
    raw = used.value
    if raw["planned_phase_key"] != plan or raw["entry_point"] != selected["entry_point"] or raw["body_id"] != selected["body_id"]:
        return False
    for row in raw["operations"]:
        closed(row, {"selector", "operation", "role", "planned_path"})
    if (len(raw["operations"]) != len(paths) or {operation_key(row): row["planned_path"] for row in raw["operations"]} != paths
            or {operation_key(row): row["planned_path"] for row in selected["operations"]} != paths):
        return False
    for row in raw["selected_inputs"]:
        closed(row, {"role", "source"})
        closed(row["source"], REFERENCE_FIELDS)
    observed = [(row["role"], row["source"]["sha256"]) for row in raw["selected_inputs"]]
    expected = [(row["role"], row["source"]["sha256"]) for row in selected["selected_inputs"]]
    return (len(observed) == len(expected) == 1 and observed == expected
            and observed[0] == ("manifest", probe.get("manifest")))


def operation_rows(probe, asset, paths, source):
    results, attempts = probe.get("assets", {}), probe.get("attempted_paths", {})
    fields, locators = results.get(asset, {}), attempts.get(asset, {})
    operations = []
    for selector, operation, role in paths:
        field = f"admitted_{operation}" if role == "witness" else operation
        raw, path = fields.get(field), locators.get(field)
        known = raw in ("absent", "denied")
        candidate = isinstance(raw, str) and raw.startswith("candidate:")
        reported = raw.removeprefix("candidate:") if candidate else None
        # Preserve bounded malformed digests for audit, without passing arbitrary output through.
        returned = reported if match(reported, r"[A-Za-z0-9]{1,64}") else None
        operations.append({
            "selector": selector, "operation": operation, "role": role,
            "attempted_path": path if path in paths.values() else None,
            "result": "candidate" if candidate else raw if known else "error",
            "candidate_returned": True if candidate else False if known else None,
            "returned_digest": returned, "source": source,
        })
    return evidence_order(operations)


def empty_phase(selection):
    return dict.fromkeys(("phase_key", "selection", "selection_used", "job_api", "runner_log", "probe_emission",
                          "provenance", "started_utc", "completed_utc", "status", "exit_code", "deadline",
                          "observed_utc", "observed_utc_source")) | {"selection": selection, "operations": []}


def normalize_phase(plan, selected, group):
    selection, selection_ref = selected
    data = empty_phase(selection_ref)
    if group is None:
        return data, {}, False, False, []
    key, logs, binding, job, hosted = group
    _, context, entry, _, asset = planned_key(plan)
    used, checkout = logs.get(("selection_used", asset)), logs.get("checkout")
    launch, finish, emission = (logs.get(name) for name in ("phase_start", "phase_execution", "probe_emission"))
    result = logs.get("runner_result")
    runner_result = result.value["result"] if result else {}
    body = emission.value["observation"] if emission else {}
    paths = locator_rows(plan)
    data.update(phase_key=key, job_api=binding["job_api"], runner_log=binding["runner_log"],
                selection_used=used.source if used else None)
    sourced = {"phase_key": binding["job_api"], "runner_log": binding["runner_log"]}
    if selection_ref:
        sourced["selection"] = selection_ref
    if used:
        sourced["selection_used"] = used.source
    provenance = checkout_provenance(checkout.value, hosted, key) if checkout else None
    if provenance and (launch is None or checkout.line < launch.line):
        data["provenance"] = provenance
        for field in provenance.keys() - {"job_id", "image_build"}:
            sourced[f"provenance/{field}"] = checkout.source
        sourced.update({"provenance/job_id": binding["job_api"],
                        "provenance/image_build": binding["hosted_job"]})
    clock = finish.value if finish else {}
    timeline, observed = phase_times(clock, job, body.get("observed_utc"))
    if launch:
        try:
            if utc_key(job["started_at"]) <= utc_key(launch.value["started_utc"]) <= utc_key(job["completed_at"]):
                data["started_utc"] = launch.value["started_utc"]
                sourced["started_utc"] = launch.source
        except ValueError:
            pass
    state = clock.get("status")
    exit_code = clock.get("exit_code")
    if (finish and launch and launch.line < finish.line and data["started_utc"] == clock.get("started_utc")
            and state in ("success", "failure", "timeout", "cancelled", "unknown")
            and (exit_code is None or type(exit_code) is int and 0 <= exit_code <= 255)
            and (state != "success" or exit_code == 0)):
        data.update(status=state, exit_code=exit_code)
        sourced.update(status=finish.source, exit_code=finish.source)
        if timeline:
            data["completed_utc"] = clock["completed_utc"]
            sourced["completed_utc"] = finish.source
    deadline, deadline_ok = phase_deadline(logs.get("deadline"), clock, entry == "rustdoc")
    if deadline and launch and finish and launch.line < logs["deadline"].line < finish.line:
        data["deadline"] = deadline
        sourced["deadline"] = deadline["source"]
    elif entry == "rustdoc":
        deadline_ok = False
    selected_input = (used is not None and launch is not None and checkout is not None
                      and checkout.line < used.line < launch.line and selection_matches(used, selection, plan, paths, body))
    identified = (emission is not None and body.get("run") == plan["subrun_id"] and body.get("venue") == "a1"
                  and body.get("context") == context and body.get("entry") == entry
                  and match(body.get("challenge"), CHALLENGE) and match(body.get("manifest"), SHA))
    probe_bound = identified and provenance is not None and checkout.line < emission.line
    if identified:
        data.update(probe_emission=emission.source, operations=operation_rows(body, asset, paths, emission.source))
        sourced["probe_emission"] = emission.source
        if probe_bound and observed and data["completed_utc"]:
            source = timestamp_source(emission.source)
            data.update(observed_utc=body["observed_utc"], observed_utc_source=source)
            sourced["observed_utc"] = source
    qualified_result = False
    if probe_bound and result and finish and emission.line < result.line and finish.line < result.line:
        try:
            trusted = checked_a1_result(runner_result, key["phase"])
            qualified_result = (trusted == hosted["provenance"] and runner_result["status"] == exit_code
                                and runner_result["assets"] == body["assets"]
                                and all(runner_result.get(field) == value for field, value in body.items()))
        except (ValueError, KeyError, TypeError):
            pass
    if state == "success" and not (qualified_result and data["completed_utc"]):
        data["status"] = "unknown"
    passed = (data["status"] == "success" and selected_input and data["observed_utc"] is not None
              and deadline_ok and qualified_result)
    complete = identified and bool(data["operations"]) and all(
        row["candidate_returned"] is not None and row["attempted_path"] is not None for row in data["operations"])
    venue = None
    if emission is not None:
        try:
            checked_fields(body["hosted_context"], hosted_fields(context))
            venue = probe_bound
        except (ValueError, KeyError, TypeError):
            venue = False
    return data, runner_result, passed and venue is True, complete, list(sourced.items())


def base_verdict(identity, phases, results, passed, expected, permitted):
    if not all(passed.values()) or len({row[0] for row in expected.values()}) != len(expected):
        return "MISSING"
    summaries = {}
    for phase in PHASES:
        summary = {"selectors": {}, "witnesses": {}}
        for row in phases[phase]["operations"]:
            selector, operation, role = operation_key(row)
            expected_marker = expected.get((phase, selector, operation, role))
            if expected_marker is None:
                return "MISSING"
            normalized = row["result"]
            if row["candidate_returned"]:
                normalized = match_digest(f"candidate:{row['returned_digest']}", expected_marker[0])
            if normalized not in permitted.get((phase, selector, operation, role), ()):
                return "MISSING"
            category = "witnesses" if role == "witness" else "selectors"
            summary[category][operation] = normalized
        summaries[phase] = summary
    context, asset = identity["key"][1], identity["key"][-1]
    deciding = summaries["deciding"]
    if asset == "home" and inherited_home_scope("a1", "deciding", context):
        decision = inherited_home_denied(results["deciding"], deciding)
    else:
        decision = denied(deciding)
    return "can (EXECUTED)" if decision and reached_all(summaries["reachable"]) and denied(summaries["omitted"]) else "MISSING"


def jobs_for_attempt(archive, pages, run):
    jobs, references, total = {}, {}, None
    if not pages:
        raise FixtureError("missing attempt-specific jobs listing")
    for page in pages:
        document = archive.json(page, whole=True)
        count = document["total_count"]
        if type(count) is not int or count < 0 or total not in (None, count):
            raise FixtureError("conflicting jobs listing totals")
        total = count
        for index, job in enumerate(document["jobs"]):
            job_id = id_value(job["id"])
            if (job_id in jobs or job["run_id"] != run["run_id"] or job["run_attempt"] != run["attempt"]):
                raise FixtureError("job listing is not bound to the attempt")
            jobs[job_id] = job
            references[job_id] = at(page, f"/jobs/{index}")
    if len(jobs) != total:
        raise FixtureError("incomplete attempt-specific jobs listing")
    return jobs, references


def page_responses(archive, pages):
    if not isinstance(pages, list) or not pages:
        raise FixtureError("missing held-run response pages")
    ordered = {}
    for row in pages:
        closed(row, {"page", "response"})
        number = id_value(row["page"])
        if number in ordered:
            raise FixtureError("duplicate held-run response page")
        archive.json(row["response"], whole=True)
        ordered[number] = row["response"]
    if set(ordered) != set(range(1, len(pages) + 1)):
        raise FixtureError("held-run response pages contain a gap")
    return [ordered[number] for number in sorted(ordered)]


def merge_evidence(archive, receipt, packet):
    ref = receipt["held_merge_object"]
    if ref["locator"] != "":
        raise FixtureError("expected the whole held merge body")
    raw = archive.bytes(ref)
    merge = hashlib.sha1(f"commit {len(raw)}\0".encode("ascii") + raw).hexdigest()
    headers = raw.split(b"\n\n", 1)[0].splitlines()
    trees = [line[5:].decode("ascii") for line in headers if line.startswith(b"tree ")]
    parents = [line[7:].decode("ascii") for line in headers if line.startswith(b"parent ")]
    if (merge != receipt["held_merge_sha"] or trees != [packet["expected_checkout_tree"]]
            or len(parents) != 2 or parents != packet["expected_checkout_parents"]
            or not all(match(value, COMMIT) for value in (*trees, *parents)) or parents[0] != A1_PR_BASE):
        raise FixtureError("held merge does not match the approved tree and ordered parents")
    return merge, trees[0], parents


def pending_observation(archive, value):
    closed(value, {"run_api", "pending_deployments", "observed_utc", "observed_utc_source"})
    utc_key(value["observed_utc"])
    archive.json(value["run_api"], whole=True)
    archive.json(value["pending_deployments"], whole=True)
    archive.bytes(value["observed_utc_source"])


def original_event_fields(event, repository):
    pull = event["pull_request"]
    base, head = pull["base"], pull["head"]
    if event["number"] != pull["number"] or event["repository"]["full_name"] != repository:
        raise FixtureError("runner event repository or PR mismatch")
    return {"name": "pull_request", "action": event["action"], "repository": repository,
            "pull_request": event["number"], "head_ref": head["ref"], "base_ref": base["ref"],
            "head_repository": head["repo"]["full_name"], "base_repository": base["repo"]["full_name"],
            "pr_head": head["sha"], "event_base": base["sha"],
            "workflow_ref": f"{repository}/{WORKFLOW}@refs/pull/308/merge"}


def deciding_checkout(archive, group, expected):
    key, logs, binding, job, hosted = group
    row = closed(binding["held_checkout"], {"checkout_step_number", "event_payload", "checkout_log", "driver_checkout"})
    primary = min(step["number"] for step in job["steps"] if step["name"] == CHECKOUT_ACTION)
    capture = min(step["number"] for step in job["steps"] if step["name"] == CAPTURE_STEP)
    if id_value(row["checkout_step_number"]) != primary or not primary < capture < key["step_number"]:
        raise FixtureError("evidence does not identify the primary checkout and pre-fixture capture")
    for field in ("checkout_log", "driver_checkout"):
        if not match(row[field]["locator"], r"L[1-9][0-9]*-L[1-9][0-9]*"):
            raise FixtureError("checkout source must locate the original log lines")
    merge, tree, parents = expected
    fetched = [m.group(1).decode("ascii") for _, line in archive.text_lines(row["checkout_log"])
               if b" fetch " in line
               for m in re.finditer(rb"\+([0-9a-f]{40}):refs/remotes/pull/308/merge(?:\s|$)", line)]
    if fetched != [merge]:
        raise FixtureError("primary checkout log does not establish the held merge SHA")
    records = list(archive.log_records(row["driver_checkout"]))
    if len(records) != 1:
        raise FixtureError("expected exactly one pre-fixture driver record")
    driver = checked_record(records[0].value, "driver_checkout", {*HEADERS["checkout"], "event_sha256", "matrix"})
    matrix = closed(driver["matrix"], {"runner", "context", "entry", "git_variant"})
    event_bytes = archive.bytes(row["event_payload"])
    event = archive.json(row["event_payload"], whole=True)
    phase = logs.get("checkout")
    if (driver["event_sha256"] != digest(event_bytes)
            or original_event_fields(event, key["repository"]) != driver["event"]
            or [driver["github_sha"], driver["checkout_sha"], driver["checkout_tree"], driver["checkout_parents"]]
               != [merge, merge, tree, parents]
            or phase is None or any(driver[field] != phase.value[field] for field in HEADERS["checkout"])
            or checkout_provenance(driver, hosted, key) is None
            or job["name"] != a1_job_name(driver["provenance"]["job"], matrix["runner"], matrix["context"],
                                         matrix["entry"], matrix["git_variant"])):
        raise FixtureError("pre-fixture evidence does not corroborate the deciding checkout")
    return {"job_id": key["job_id"], **row}


def held_run_evidence(archive, run, api, receipt_ref, receipt, packet, inputs, groups):
    closed(inputs, {"dispatch_log_entry", "settings", "clock", "workflow_run_pages", "latest_run", "later_attempts",
                    "authorization", "fresh_pending", "deployment_review"})
    if run["attempt"] != 1 or utc_key(api["created_at"]) < utc_key(HELD_ADOPTED_UTC) or receipt is None:
        raise FixtureError("held evidence requires a post-adoption attempt-one dispatch receipt")
    if utc_key(receipt["created_utc"]) != utc_key(api["created_at"]):
        raise FixtureError("held receipt creation time differs from the archived API run")
    expected = merge_evidence(archive, receipt, packet)
    journal = archive.json(inputs["dispatch_log_entry"], whole=True)
    if (journal["kind"] != "dispatch_log_entry" or journal["run"] != run or journal["dispatch_receipt"] != receipt_ref
            or journal["held_merge_sha"] != expected[0] or journal["created_utc"] != receipt["created_utc"]):
        raise FixtureError("held journal does not bind the same immutable receipt and merge")
    for field, kind in (("settings", "dispatch_settings"), ("clock", "dispatch_clock")):
        value = archive.json(inputs[field], whole=True)
        if value["kind"] != kind or value["run_id"] != run["run_id"] or value["attempt"] != 1:
            raise FixtureError("held settings or clock evidence belongs to another attempt")
    page_responses(archive, inputs["workflow_run_pages"])
    latest = archive.json(inputs["latest_run"], whole=True)
    if latest["id"] != run["run_id"]:
        raise FixtureError("latest-run response belongs to another run")
    seen = set()
    for later in inputs["later_attempts"]:
        closed(later, {"attempt", "run_api", "jobs_pages", "pending_deployments", "review_history"})
        attempt = id_value(later["attempt"])
        response = archive.json(later["run_api"], whole=True)
        if attempt <= 1 or attempt in seen or response["id"] != run["run_id"] or response["run_attempt"] != attempt:
            raise FixtureError("ambiguous later-attempt evidence")
        seen.add(attempt)
        jobs_for_attempt(archive, page_responses(archive, later["jobs_pages"]), {**run, "attempt": attempt})
        archive.json(later["pending_deployments"], whole=True)
        archive.json(later["review_history"], whole=True)
    latest_attempt = id_value(latest["run_attempt"])
    if len(seen) != latest_attempt - 1 or any(attempt > latest_attempt for attempt in seen):
        raise FixtureError("held evidence does not account for all later attempts")
    authorization = closed(inputs["authorization"], {"comment", "readback"})
    readback = closed(authorization["readback"], {"observed_utc", "source"})
    capture = checked_record(archive.json(readback["source"], whole=True), "held_authorization_readback",
                             {"observed_utc", "comment_id", "comment"})
    comment = archive.json(authorization["comment"], whole=True)
    utc_key(capture["observed_utc"])
    if (capture["comment"] != authorization["comment"] or capture["comment_id"] != id_value(comment["id"])
            or capture["observed_utc"] != readback["observed_utc"]):
        raise FixtureError("authorization source does not establish the read-back")
    pending_observation(archive, inputs["fresh_pending"])
    review = closed(inputs["deployment_review"], {"history", "approval"})
    if not review["approval"].startswith("/") or review["history"]["locator"] != "":
        raise FixtureError("owner approval must select a row in the original review history")
    archive.json({**review["history"], "locator": review["approval"]})
    deciding = {}
    for group in groups.values():
        phase_key, logs = group[:2]
        if phase_key["phase"] == "deciding" and "checkout" in logs:
            job_id = phase_key["job_id"]
            if job_id in deciding:
                raise FixtureError("one matrix child has conflicting deciding phases")
            deciding[job_id] = deciding_checkout(archive, group, expected)
    ordered = {**inputs, "later_attempts": evidence_order(inputs["later_attempts"]),
               "workflow_run_pages": evidence_order(inputs["workflow_run_pages"])}
    return evidence("held_run_evidence", run=run, dispatch_receipt=receipt_ref, **ordered,
                    deciding_jobs=evidence_order(deciding.values()))


def ci_equivalence_sources(archive, packet, registry, ci_at_base):
    entries = archive.json(registry, whole=True)["equivalent_revisions"]
    matches = [(index, row) for index, row in enumerate(entries) if row["base_commit"] == A1_PR_BASE]
    if len(matches) != 1:
        raise FixtureError("no unique CI-equivalence citation for the event base")
    index, row = matches[0]
    if ci_at_base["locator"] != "" or digest(archive.bytes(ci_at_base)) != row["ci_yml_sha256"]:
        raise FixtureError("event-base CI bytes differ from the reviewed equivalence entry")
    equivalent = closed(packet["ci_equivalence"], {"recheck", "family_review_approvals"})
    refs = [equivalent["recheck"], *equivalent["family_review_approvals"]]
    pinned = [row["recheck"], *row["receipts"]]
    if (len(refs) != 3 or len(pinned) != 3 or {ref["sha256"] for ref in refs} != {item["sha256"] for item in pinned}):
        raise FixtureError("packet does not bind the re-check and both review receipts")
    for ref in refs:
        item = next(entry for entry in pinned if entry["sha256"] == ref["sha256"])
        expected_path = archive_path(item["citation"]).parts
        if ref["locator"] != "" or archive_path(ref["path"]).parts[-len(expected_path):] != expected_path:
            raise FixtureError("CI-equivalence reference does not name the reviewed bytes")
        archive.bytes(ref)
    return [at(registry, f"/equivalent_revisions/{index}"), ci_at_base, *refs]


def write_record(archive, output, name, record):
    path = output / name
    encoded = evidence_json(record)
    write_new(path, encoded)
    return {"path": path.relative_to(archive.root).as_posix(), "member": "", "locator": "", "sha256": digest(encoded)}


def skipped_job_source(plan, jobs, job_refs):
    runner, context, entry, variant, _ = planned_key(plan)
    name = a1_job_name(a1_job_key(runner, context), runner, context, entry, variant)
    matching = [job_id for job_id, job in jobs.items() if job.get("name") == name]
    if len(matching) != 1:
        return None
    job_id, = matching
    job = jobs[job_id]
    if job.get("conclusion") == "skipped" or any(step["name"] in MEASUREMENT_STEPS and step.get("conclusion") == "skipped"
                                                 for step in job.get("steps", [])):
        return job_refs[job_id]
    return None


def collect(root, manifest_sha256, request_path, output, compare):
    archive = Archive(root, manifest_sha256)
    request = read_json(request_path, 1048576)
    optional = {"held_run", "ci_at_base", "ci_equivalence_index"} & request.keys()
    closed(request, {
        "run_api", "jobs_pages", "workflow_at_head", "dispatch_receipt", "selection_review",
        "selection_index", "frozen_manifest", "method", "jobs", *optional,
    })
    api = archive.json(request["run_api"], whole=True)
    if api["event"] != "pull_request" or api["path"].split("@", 1)[0] != WORKFLOW:
        raise FixtureError("not the Stage A measurement workflow")
    run = {"repository": api["repository"]["full_name"], "workflow": "a1",
           "run_id": id_value(api["id"]), "attempt": id_value(api["run_attempt"])}
    for field in ("workflow_at_head", "method"):
        if request[field]["locator"] != "":
            raise FixtureError("expected a whole-file source")
        archive.bytes(request[field])
    method_bytes = small_regular_file(Path(__file__).with_name("compare.py"), ARCHIVE_LIMIT)
    if digest(method_bytes) != digest(archive.bytes(request["method"])):
        raise FixtureError("archive cites a different intake method")
    dispatch, packet, ci_sources, ci_error = None, None, [], None
    if request["dispatch_receipt"] is not None:
        dispatch = archive.json(request["dispatch_receipt"], whole=True)
        if dispatch["kind"] != "dispatch_receipt" or dispatch["run"] != run:
            raise FixtureError("dispatch receipt belongs to a different attempt")
        packet = archive.json(dispatch["packet"], whole=True)
        checked_a1_packet(packet)
        for field in ("selection_index", "frozen_manifest"):
            if packet[field] != request[field]:
                raise FixtureError("archive input differs from the dispatch packet")
        if {"ci_equivalence_index", "ci_at_base"} & optional:
            try:
                ci_sources = ci_equivalence_sources(archive, packet, request["ci_equivalence_index"], request["ci_at_base"])
            except (ValueError, KeyError, TypeError, OSError) as error:
                ci_error = error
    if request["selection_review"] is not None:
        review = archive.json(request["selection_review"], whole=True)
        if review["kind"] != "selection_review" or review["selection_index"] != request["selection_index"]:
            raise FixtureError("selection review does not cover the supplied index")
    jobs, job_refs = jobs_for_attempt(archive, request["jobs_pages"], run)
    selected = index_selections(archive, request["selection_index"], request["frozen_manifest"])
    markers = indexed_markers(archive, request["frozen_manifest"])
    groups, collected_jobs = {}, set()
    planned = {key: item[0]["planned_phase_key"] for key, item in selected.items()}
    for binding in request["jobs"]:
        job_id = archive.json(binding["job_api"])["id"]
        if job_id in collected_jobs or job_id not in job_refs:
            raise FixtureError("ambiguous measurement log binding")
        job_ref = job_refs[job_id]
        if (binding["job_api"]["member"] or None) != job_ref["member"] or any(
            binding["job_api"][field] != job_ref[field] for field in ("path", "locator", "sha256")
        ):
            raise FixtureError("job reference must name its actual API listing row")
        collected_jobs.add(job_id)
        for group in phase_groups(archive, binding, jobs, run):
            key, logs = group[:2]
            subrun = key["subrun_id"], key["phase"]
            if subrun in groups:
                raise FixtureError("one subrun has conflicting hosted job evidence")
            groups[subrun] = group
            for name, record in logs.items():
                if isinstance(name, tuple) and name[0] == "selection_used":
                    phase = record.value["planned_phase_key"]
                    planned[stable_json(phase)] = phase

    output = output.resolve()
    if output == archive.root or not output.is_relative_to(archive.root):
        raise FixtureError("collection output must be a new directory inside the archive")
    output.mkdir()
    slots, comparisons, by_identity, accounted = [], [], {}, set()
    for job_id in jobs.keys() - collected_jobs:
        if any(step["name"] in MEASUREMENT_STEPS and step.get("started_at") and step.get("conclusion") != "skipped"
               for step in jobs[job_id].get("steps", [])):
            slots.append({"planned_phase_key": None, "phase_key": None, "state": "unknown",
                          "sources": [{"field": "/state", "source": job_refs[job_id]}]})
    for phase in planned.values():
        subrun = phase["subrun_id"], phase["phase"]
        group = groups.get(subrun)
        accounted.add(subrun)
        identity = stable_json(phase["identity"])
        by_identity.setdefault(identity, {}).setdefault(phase["phase"], []).append((phase, group))
    for subrun in groups.keys() - accounted:
        key, logs, binding = groups[subrun][:3]
        slots.append({"planned_phase_key": None, "phase_key": key, "state": "unknown",
                      "sources": [{"field": "/phase_key", "source": binding["job_api"]},
                                  {"field": "/state", "source": binding["runner_log"]}]})

    for index, (identity_key, triplet) in enumerate(sorted(by_identity.items()), start=1):
        identity = json.loads(identity_key)
        phases, results, passed = {}, {}, {}
        sources, expected, paths, permitted = [], {}, {}, {}
        complete = True
        for phase in PHASES:
            candidates = triplet.get(phase, [])
            for plan, group in candidates:
                selection = selected.get(stable_json(plan), (None, None))
                data, result, passed_phase, complete_phase, provenance = normalize_phase(plan, selection, group)
                state = "unknown"
                if group:
                    if "probe_emission" in group[1]:
                        state = "emitted"
                    elif data["status"] in ("failure", "timeout", "cancelled"):
                        state = "failed_before_emission"
                slot_sources = []
                if selection[1]:
                    slot_sources.append({"field": "/planned_phase_key", "source": selection[1]})
                if group:
                    slot_sources.extend(({"field": "/phase_key", "source": data["job_api"]},
                                         {"field": "/state", "source": data["runner_log"]}))
                elif selection[0]:
                    skipped = skipped_job_source(plan, jobs, job_refs)
                    if skipped:
                        state = "not_started"
                        slot_sources.append({"field": "/state", "source": skipped})
                slots.append({"planned_phase_key": plan if selection[0] else None, "phase_key": data["phase_key"],
                              "state": state, "sources": evidence_order(slot_sources)})
                if len(candidates) == 1:
                    phases[phase], results[phase], passed[phase] = data, result, passed_phase
                    complete = complete and complete_phase
                    sources.extend({"field": f"/phases/{phase}/{field}", "source": source} for field, source in provenance)
                    selected_operations = {operation_key(row): row for row in selection[0]["operations"]} if selection[0] else {}
                    for operation, path in locator_rows(plan).items():
                        planned_operation = selected_operations.get(operation, {})
                        paths[(phase, *operation)] = path if selection[0] is None else planned_operation.get("planned_path")
                        permitted[(phase, *operation)] = planned_operation.get("expected_outcomes", ())
                        marker = markers.get((stable_json(plan), operation))
                        if marker is not None:
                            expected[(phase, *operation)] = marker
            if len(candidates) != 1:
                phases[phase], passed[phase] = empty_phase(None), False
                complete = False
        if not any(phase["phase_key"] for phase in phases.values()):
            comparisons.append({"identity": identity, "deciding_phase_key": None, "observation": None,
                                "intake_comparison": None})
            continue
        observation = evidence("observation", identity=identity, phases=phases, sources=evidence_order(sources))
        observation_ref = write_record(archive, output, f"observation-{index}.json", observation)
        deciding = phases["deciding"]
        qualified = None
        if deciding["probe_emission"] is not None:
            plan, group = triplet["deciding"][0]
            body = group[1]["probe_emission"].value["observation"]
            try:
                checked_fields(body["hosted_context"], hosted_fields(plan["identity"]["key"][1]))
                qualified = deciding["provenance"] is not None
            except (ValueError, KeyError):
                qualified = False
        verdict = base_verdict(identity, phases, results, passed, expected, permitted)
        comparison = compare(run, observation, observation_ref, request["frozen_manifest"], request["method"], qualified,
                             verdict, expected, paths, complete)
        comparison_ref = write_record(archive, output, f"intake-comparison-{index}.json", comparison)
        comparisons.append({"identity": identity, "deciding_phase_key": deciding["phase_key"],
                            "observation": observation_ref, "intake_comparison": comparison_ref})

    bindings = {field: request[field] for field in ("run_api", "workflow_at_head", "dispatch_receipt", "selection_review")}
    sources = [{"field": f"/{field}", "source": source} for field, source in bindings.items() if source]
    sources.extend({"field": "/dispatch_receipt", "source": source} for source in ci_sources)
    sources.extend({"field": f"/jobs_pages/{index}", "source": source}
                   for index, source in enumerate(evidence_order(request["jobs_pages"])))
    receipt = evidence("run_receipt", run=run, **bindings, jobs_pages=evidence_order(request["jobs_pages"]),
                       slots=evidence_order(slots), comparisons=evidence_order(comparisons), recorded_utc=utc_now(),
                       sources=evidence_order(sources))
    write_record(archive, output, "run-receipt.json", receipt)
    if ci_error is not None:
        raise ci_error
    if request.get("held_run") is not None:
        if not ci_sources:
            raise FixtureError("held run requires the reviewed event-base CI-equivalence citation")
        held = held_run_evidence(archive, run, api, request["dispatch_receipt"], dispatch, packet, request["held_run"], groups)
        write_record(archive, output, "held-run-evidence.json", held)
    return receipt


def capture_authorization(root, response, output):
    root = root.resolve(strict=True)
    source = root / archive_path(response)
    if source.resolve(strict=True) != source:
        raise FixtureError("authorization response must name the retained source file")
    raw = small_regular_file(source, ARCHIVE_LIMIT)
    reference = {"path": response, "member": "", "locator": "", "sha256": digest(raw)}
    record = authorization_readback(reference, json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object))
    write_new(output, evidence_json(record))
