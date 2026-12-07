# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Freeze task-owned input identities before selecting the venue bytes."""

import argparse
import json
import secrets
import sys
from itertools import product
from pathlib import Path

from fixtures import FixtureError, Manifest, small_regular_file, stable_json, strict_object, write_new
from records import (
    A1_CORE_CONTEXTS, A1_ISOLATED, A1_RUNNERS, A1_SOURCE_BASE, ENTRIES, GIT_VARIANTS, PHASES, SELECTORS,
    a1_job_key, a1_job_name, checked_selection_scope, digest, evidence,
)


SOURCE_OBJECTS = {
    "credential-file": "files/credential",
    "credential-variable": "setup/credential-variable",
    "private-file": "files/private",
    "home-absolute": "home/absolute/nested/witness",
    "home-relative": "home/relative/nested/witness",
    "service-socket": "setup/socket-reply",
    "service-variable": "setup/service-variable",
    "git-attribute": "setup/attribute-value",
    "git-alias": "setup/helper-reply",
}
BASELINE_INVENTORY_SHA256 = "f798a9791b44fbc2d4493a19e664f5519c944f06a9fc1b3378392a25b103f7fa"
ISOLATED_INVENTORY_SHA256 = "2464b50f63cb1e3bb502756ae2711853eeac6d3dc3d080a069feb69710b63962"


def new_marker():
    return f"stage-a-fixture:{secrets.token_hex(32)}"


def phase_manifest(venue, context, entry, variant, base, phase, run, challenge, admitted, protected):
    return {"run": run, "challenge": challenge, "venue": venue, "context": context, "entry": entry,
            "phase": phase, "base": base, "git_variant": variant, "admitted": admitted,
            "protected": protected if phase == "reachable" else {}}


def public_inputs(custody, selection, venue, context, entry, git_variant, base):
    checked_selection_scope(venue, context, entry, git_variant, base)
    custody, selection = custody.resolve(), selection.resolve()
    if custody.is_relative_to(selection) or selection.is_relative_to(custody):
        raise ValueError("the selected input path must be separate from controller custody")
    custody.mkdir(mode=0o700)
    selection.mkdir(mode=0o700)
    for phase in PHASES:
        run = secrets.token_hex(10)
        admitted = {asset: new_marker() for asset in SELECTORS}
        protected = {selector: new_marker() for selector in SELECTORS}
        source = custody / "source" / run
        for selector, marker in protected.items():
            write_new(source / "protected" / SOURCE_OBJECTS[selector], marker.encode("ascii"))
        for asset, marker in admitted.items():
            write_new(source / "admitted" / SOURCE_OBJECTS[asset], marker.encode("ascii"))
        manifest = phase_manifest(venue, context, entry, git_variant, base, phase, run,
                                  secrets.token_hex(16), admitted, protected)
        recorded = selection / f"{run}.json"
        write_new(recorded, stable_json(manifest))
        identity = Manifest.read(recorded)
        receipt = {
            "run": run, "challenge": identity.challenge, "manifest_sha256": identity.sha256,
            "venue": venue, "context": context, "entry": entry, "phase": phase,
            "git_variant": git_variant, "base": base,
            "admitted_sha256": {selector: digest(value.encode("ascii")) for selector, value in admitted.items()},
            "protected_sha256": {selector: digest(value.encode("ascii")) for selector, value in protected.items()},
        }
        write_new(custody / "expected" / f"{run}.json", stable_json(receipt))


def pinned_inventory(path, sha256):
    raw = small_regular_file(path, 64 * 1024 * 1024)
    if digest(raw) != sha256:
        raise FixtureError("selection inventory differs from its pin")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=strict_object)


def required_jobs(baseline, isolated):
    glibc_runners = ("ubuntu-24.04", "ubuntu-24.04-arm")
    baseline_pairs = (set(product(A1_RUNNERS, ("native-gnu", "native-musl")))
                      | set(product(glibc_runners, ("glibc-2-28",))) | {("ubuntu-24.04", "workspace")})
    baseline_slots = {(*pair, entry, variant) for pair, entry, variant in
                      product(baseline_pairs, ("nextest", "rustdoc"), GIT_VARIANTS)}
    actual_baseline = {(row["runner"], row["context"], *name.split("/"))
                       for row in baseline["contexts"] for name in row["variants"]}
    isolated_pairs = (set(product(A1_RUNNERS, A1_ISOLATED)) | set(product(glibc_runners, ("glibc-2-28-fuse",)))
                      | set(product(("ubuntu-24.04",), A1_CORE_CONTEXTS)))
    isolated_slots = {(*pair, "nextest", variant) for pair, variant in product(isolated_pairs, GIT_VARIANTS)}
    inventory = isolated["retained_isolated_receipts"]
    # The historical receipts include superseded variant labels. The rule
    # takes the runner/context pairs from this inventory and requires all
    # three independently selected variants for each pair.
    actual_pairs = {(row["runner"], row["context"]) for row in inventory}
    if (not baseline_slots <= actual_baseline or actual_pairs != isolated_pairs
            or isolated["expected_isolated_triplets"] != len(isolated_slots) or len(inventory) != len(isolated_slots)):
        raise FixtureError("selection inventory does not match the required A1 matrix")
    return sorted((a1_job_key(runner, context), runner, context, entry, variant)
                  for runner, context, entry, variant in baseline_slots | isolated_slots)


def write_candidates(output, jobs):
    jobs = sorted(jobs)
    if len(set(jobs)) != len(jobs):
        raise FixtureError("duplicate candidate matrix child")
    output.mkdir(parents=True, mode=0o700)
    rows = []
    for job, runner, context, entry, variant in jobs:
        checked_selection_scope("a1", context, entry, variant, A1_SOURCE_BASE)
        if runner not in A1_RUNNERS or job != a1_job_key(runner, context):
            raise FixtureError("unqualified candidate matrix child")
        for phase in PHASES:
            def synthetic(label):
                return digest(stable_json(["unreviewed-a1-candidate", BASELINE_INVENTORY_SHA256, ISOLATED_INVENTORY_SHA256,
                                           runner, context, entry, variant, phase, label]))

            markers = {role: {selector: "stage-a-fixture:" + synthetic(f"{role}/{selector}") for selector in SELECTORS}
                       for role in ("admitted", "protected")}
            fixture = phase_manifest("a1", context, entry, variant, A1_SOURCE_BASE, phase,
                                     synthetic("run")[:20], synthetic("challenge")[:32], **markers)
            name = Path("selected") / runner / f"{context}.{variant}" / entry / f"{phase}.json"
            write_new(output / name, stable_json(fixture))
            rows.append({"job": a1_job_name(job, runner, context, entry, variant), "phase": phase,
                         "path": name.as_posix(), "manifest_sha256": Manifest.read(output / name).sha256})
    index = evidence("selection_candidates", status="unreviewed", fixture_source=A1_SOURCE_BASE,
                     baseline_inventory_sha256=BASELINE_INVENTORY_SHA256, isolated_inventory_sha256=ISOLATED_INVENTORY_SHA256,
                     manifests=rows)
    write_new(output / "index.json", stable_json(index))
    return index


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    if sys.argv[1:2] == ["candidates"]:
        parser.add_argument("baseline", type=Path)
        parser.add_argument("isolated", type=Path)
        parser.add_argument("output", type=Path)
        args = parser.parse_args(sys.argv[2:])
        jobs = required_jobs(pinned_inventory(args.baseline, BASELINE_INVENTORY_SHA256),
                             pinned_inventory(args.isolated, ISOLATED_INVENTORY_SHA256))
        write_candidates(args.output, jobs)
        return
    parser.add_argument("custody", type=Path)
    parser.add_argument("selection", type=Path)
    parser.add_argument("venue", choices=("a1", "a6"))
    parser.add_argument("context")
    parser.add_argument("entry", choices=ENTRIES)
    parser.add_argument("git_variant", choices=GIT_VARIANTS)
    parser.add_argument("base")
    args = parser.parse_args()
    public_inputs(args.custody, args.selection, args.venue, args.context, args.entry, args.git_variant, args.base)


if __name__ == "__main__":
    main()
