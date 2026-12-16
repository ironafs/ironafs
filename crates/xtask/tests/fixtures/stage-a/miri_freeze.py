# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Build and verify the controller-side Miri qualification freeze."""

import argparse
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from fixtures import read_json
from miri_archive import archive_path, pinned_archive, read_reference, read_runner_record, write_record
from miri_artifacts import envelope
from miri_compare import exact_hex
from miri_custody import utc
from miri_prerequisite import checked_shape, prerequisite_shape, shape_fields, verify_prerequisite_controls
from miri_records import PHASES, PREREQUISITES, TARGET_ARCH

APPROVAL_PREFIX = "Approve Miri qualification freeze and source attribution:"


def is_record(value, kind, fields):
    return (isinstance(value, dict) and value.keys() == {"schema_version", "kind", *fields}
            and type(value["schema_version"]) is int and value["schema_version"] == 1 and value["kind"] == kind)


def whole(ref):
    return isinstance(ref, dict) and ref.get("locator") == "" and ref.get("member") == ""


def time_source(root, reference, value):
    original = read_reference(root, reference)
    if isinstance(original, bytes):
        original = original.decode("utf-8")
    if original != value and (not isinstance(original, dict) or original.get("recorded_utc") != value):
        raise ValueError("recorded time differs from its source")
    return utc(value)


def qualification_diagnostic(root, reference, key, selector):
    if not whole(reference):
        raise ValueError("diagnostic needs its original whole-file reference")
    record = read_reference(root, reference)
    if (not is_record(record, "miri_prerequisite_diagnostic",
                      ("phase_key", "prerequisite", "error", "frames", "site", "terminal",
                       "exit_code", "observed_utc", "sources"))
            or record["phase_key"] != key or record["prerequisite"] != PREREQUISITES[selector]
            or type(record["exit_code"]) is not int or not 1 <= record["exit_code"] <= 123):
        raise ValueError("misbound prerequisite diagnostic")
    site = record["site"]
    if (not isinstance(site, dict) or site.keys() != {"file", "line", "column"}
            or site["file"] != "crates/ironafs-os/src/zzz_stage_a_miri.rs"
            or any(type(site[field]) is not int or site[field] <= 0 for field in ("line", "column"))):
        raise ValueError("invalid prerequisite fixture site")
    checked_shape(shape_fields(record), selector, {"source_path": site["file"], "call_line": site["line"],
                                                   "call_col": site["column"]})
    stamp = utc(record["observed_utc"])
    sources = record["sources"]
    by_locator = {row["source"]["locator"]: row["source"] for row in sources}
    required = {"/phase_key", "/pre_operation", "/baseline", "/source/site", "/process", "/capture_stamp",
                "/diagnostic/error", "/diagnostic/frames", "/diagnostic/terminal"}
    if required != by_locator.keys() or len(sources) != len(required):
        raise ValueError("prerequisite diagnostic lacks capture sources")
    capture_ref = by_locator["/capture_stamp"] | {"locator": ""}
    if any(ref | {"locator": ""} != capture_ref for ref in by_locator.values()):
        raise ValueError("diagnostic evidence comes from different invocations")
    capture = read_reference(root, capture_ref)
    clock, process = capture["capture_stamp"], capture["process"]
    offset = clock["byte_offset"]
    snapshot_root = Path(capture["snapshot_root"])
    transcript = capture["diagnostic_transcript"]
    scope = {"source_path": site["file"], "call_line": site["line"], "call_col": site["column"]}
    pre = capture["pre_operation"]
    line_offsets = []
    next_offset = pre["byte_offset"] + len(pre["line"].encode("ascii")) + 1
    for line in transcript.encode("utf-8").splitlines(keepends=True):
        line_offsets.append(next_offset)
        next_offset += len(line)
    stamps = capture["diagnostic_line_stamps"]
    instants = [utc(row["observed_utc"]) for row in stamps]
    if (capture["kind"] != "miri_prerequisite_capture" or capture["phase_key"] != key
            or capture["diagnostic"] != shape_fields(record) or capture["source"]["site"] != site
            or not snapshot_root.is_absolute() or len(transcript.encode("utf-8")) > 32768
            or prerequisite_shape(transcript.splitlines(), selector, scope, snapshot_root) != shape_fields(record)
            or pre["home_present"] is not False or not pre["line"].endswith("|home-absent")
            or type(pre["byte_offset"]) is not int or pre["byte_offset"] < 0
            or not line_offsets or offset != line_offsets[0] or next_offset > 1024 * 1024
            or line_offsets != [row["byte_offset"] for row in stamps]
            or instants != sorted(instants) or not instants or instants[-1] > utc(process["completed_utc"])
            or record["observed_utc"] != clock["observed_utc"] or clock["frame"] != "diagnostic"
            or type(offset) is not int or not 0 <= offset < 1024 * 1024
            or {"observed_utc": record["observed_utc"], "byte_offset": offset} != stamps[0]
            or process["exit_code"] != record["exit_code"]
            or not utc(process["started_utc"]) <= stamp <= utc(process["completed_utc"])):
        raise ValueError("diagnostic clock or operation differs from its original capture")
    return record, capture


def prior_rows(root, receipt_ref):
    from miri_run import validate_selection

    if not whole(receipt_ref):
        raise ValueError("qualification needs the original receipt")
    receipt = read_reference(root, receipt_ref)
    dispatch = read_reference(root, receipt["dispatch_receipt"])
    packet = read_reference(root, dispatch["packet"])
    approval = read_reference(root, dispatch["approval_receipt"])
    if (receipt["kind"] != "run_receipt" or receipt["run"] != dispatch["run"] or receipt["run"]["attempt"] != 1
            or approval["packet"] != dispatch["packet"]
            or not utc(approval["owner_message_utc"]) < utc(dispatch["created_utc"])
            or "miri_qualification" in packet or packet.get("miri_evidence_mode") != "qualification-only"):
        raise ValueError("freeze must cite a qualification-only run receipt")
    slots = {row["phase_key"]["job_id"]: row for row in receipt["slots"] if row["phase_key"]}
    indexed = read_reference(root, packet["selection_index"])["selections"]
    planned = [row["planned_phase_key"] for row in indexed]
    grouped = {}
    for row in receipt["miri"]["trials"]:
        if not row["planned_phase_key"]:
            continue
        identity = row["planned_phase_key"]["identity"]
        target, selector = identity["key"][2:]
        if selector not in PREREQUISITES:
            continue
        if target not in TARGET_ARCH or identity != {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]}:
            raise ValueError("unknown qualification identity")
        group = grouped.setdefault((target, selector), {})
        phase, key = row["planned_phase_key"]["phase"], row["phase_key"]
        if phase in group:
            raise ValueError("duplicate qualification phase")
        if (not key or row["planned_phase_key"] not in planned or key["phase"] != phase
                or key["subrun_id"] != row["planned_phase_key"]["subrun_id"]
                or any(key[k] != v for k, v in receipt["run"].items())
                or slots[key["job_id"]]["phase_key"] != key or slots[key["job_id"]]["state"] != "emitted"
                or not row["diagnostic"] or "qualification" in row):
            continue
        diagnostic, capture = qualification_diagnostic(root, row["diagnostic"], key, selector)
        trial = read_runner_record(root, row["trial_log"])
        manifest = row["selected_manifest"]
        selected = validate_selection(read_reference(root, manifest, raw_file=True))
        admitted = sha256(selected["admitted_marker"].encode("ascii")).hexdigest()
        if (trial.get("kind") != "miri_trial" or trial.get("miri_evidence_mode") != "qualification-only"
                or trial["run"] != key["subrun_id"] or trial.get("diagnostic") != row["diagnostic"]
                or (selected["run"], selected["selector"], selected["target"], selected["phase"])
                != (key["subrun_id"], selector, target, phase)
                or trial["selected_manifest_sha256"] != manifest["sha256"]
                or trial["trial"]["selector"] != selector or trial["trial"]["target"] != target
                or trial["trial"]["phase"] != phase or trial["trial"]["status"] != "prerequisite-stop"
                or trial["trial"]["qualification_shape_sha256"] is not None or trial["status"] != "success"
                or trial["observed_utc"] != diagnostic["observed_utc"] or trial["observed_utc_source"] != capture["capture_stamp"]
                or not verify_prerequisite_controls(trial, admitted)):
            continue
        binding = {field: trial[field] for field in ("source_snapshot", "toolchain_manifest_sha256", "compiler_sha256",
                                                     "miri_sha256", "baseline_names_sha256")}
        binding["image_version"] = trial["hosted"]["image_version"]
        binding["argument_sha256"] = trial["trial"]["argument_sha256"]
        group[phase] = (row["diagnostic"], diagnostic, binding)
    return receipt, grouped


def agreeing_shapes(group):
    if set(group) != set(PHASES):
        return False
    values = [group[phase] for phase in PHASES]
    records = [diagnostic for _, diagnostic, _ in values]
    return (len({reference["sha256"] for reference, _, _ in values}) == 3
            and len({record["phase_key"]["job_id"] for record in records}) == 3
            and len({record["phase_key"]["subrun_id"] for record in records}) == 3
            and all(shape_fields(record) == shape_fields(records[0]) for record in records)
            and all(binding == values[0][2] for _, _, binding in values))


def freeze(root, receipt_ref, recorded_utc, recorded_source, output):
    recorded = time_source(root, recorded_source, recorded_utc)
    receipt, grouped = prior_rows(root, receipt_ref)
    api = read_reference(root, receipt["run_api"])
    if not utc(api["updated_at"]) <= recorded:
        raise ValueError("qualification freeze precedes completion")
    qualified = [(identity, group) for identity, group in sorted(grouped.items()) if agreeing_shapes(group)]
    if not qualified:
        raise ValueError("no agreeing qualification triplet")
    destination = archive_path(root, output)
    destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with TemporaryDirectory(dir=destination.parent, prefix=".miri-freeze-") as temporary:
        staging = Path(temporary)
        rows = []
        for (target, selector), group in qualified:
            shape = shape_fields(group["deciding"][1])
            reference = write_record(staging, f"{output}/{selector}/{target}.json",
                                     envelope("miri_prerequisite_shape", **shape))
            rows.append({"identity": {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]},
                         "prerequisite": PREREQUISITES[selector], "shape": reference,
                         "qualification_diagnostics": [group[phase][0] for phase in PHASES]})
        receipt_ref_out = write_record(staging, output + "/miri-qualification.json", envelope(
            "miri_qualification", run_receipt=receipt_ref, rows=rows, recorded_utc=recorded_utc,
            sources=[{"field": "/recorded_utc", "source": recorded_source}]))
        if destination.exists() or destination.is_symlink():
            raise FileExistsError("qualification freeze destination already exists")
        (staging / output).rename(destination)
    return receipt_ref_out


def verify_freeze(root, reference, selection_review, packet_reference, approved_utc):
    record = read_reference(root, reference)
    if (not whole(reference) or not is_record(record, "miri_qualification",
                                             ("run_receipt", "rows", "recorded_utc", "sources"))
            or not record["rows"]
            or not is_record(selection_review, "selection_review", ("packet", "reviewed_head", "selection_index",
                            "verdict", "prior_review", "lane_outputs", "recorded_utc", "review_time_source"))
            or selection_review["packet"] != packet_reference or selection_review["verdict"] != "PASS"):
        raise ValueError("qualification is missing its exact preapproval review")
    sources = [row["source"] for row in record["sources"] if row["field"] == "/recorded_utc"]
    if (len(sources) != 1 or not time_source(root, sources[0], record["recorded_utc"])
            <= utc(selection_review["recorded_utc"]) < utc(approved_utc)):
        raise ValueError("qualification freeze and review must precede approval")
    try:
        time_source(root, selection_review["review_time_source"], selection_review["recorded_utc"])
    except (ValueError, OSError, KeyError, TypeError) as error:
        raise ValueError("qualification review time differs from its source") from error
    lane_outputs = selection_review["lane_outputs"]
    if not lane_outputs:
        raise ValueError("missing qualification review lanes")
    for lane in lane_outputs:
        raw = read_reference(root, lane, raw_file=not lane["locator"])
        text = raw.decode("utf-8") if isinstance(raw, bytes) else raw
        if not isinstance(text, str):
            raise ValueError("qualification lane output must resolve to text")
        lines = [line for line in text.splitlines() if line.startswith(APPROVAL_PREFIX)]
        if lines != [f"{APPROVAL_PREFIX} {reference['sha256']}"]:
            raise ValueError("lane did not approve the exact qualification freeze")
    prior, groups = prior_rows(root, record["run_receipt"])
    if utc(read_reference(root, prior["run_api"])["updated_at"]) > utc(record["recorded_utc"]):
        raise ValueError("qualification freeze precedes the prior run")
    rows = {}
    for index, row in enumerate(record["rows"]):
        if row.keys() != {"identity", "prerequisite", "shape", "qualification_diagnostics"}:
            raise ValueError("invalid qualification identity row")
        target, selector = row["identity"]["key"][2:]
        group = groups.get((target, selector), {})
        if ((target, selector) in rows or not whole(row["shape"]) or not agreeing_shapes(group)
                or row["identity"] != {"kind": "miri", "key": ["ubuntu-24.04", "miri", target, selector]}
                or row["prerequisite"] != PREREQUISITES[selector]
                or row["qualification_diagnostics"] != [group[phase][0] for phase in PHASES]):
            raise ValueError("qualification row differs from the prior triplet")
        shape = read_reference(root, row["shape"])
        if (not is_record(shape, "miri_prerequisite_shape", ("error", "frames", "site", "terminal"))
                or shape_fields(shape) != shape_fields(group["deciding"][1])):
            raise ValueError("frozen shape differs from the original qualification diagnostic")
        rows[target, selector] = (reference | {"locator": f"/rows/{index}"}, row["shape"], shape_fields(shape))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output")
    args = parser.parse_args()
    inputs = read_json(args.inputs, 16384)
    with pinned_archive(args.archive, inputs["archive_manifest"]):
        print(freeze(args.archive, inputs["run_receipt"], inputs["recorded_utc"], inputs["recorded_utc_source"],
                     args.output)["path"])


if __name__ == "__main__":
    main()
