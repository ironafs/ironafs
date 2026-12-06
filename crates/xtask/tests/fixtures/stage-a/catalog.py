# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Freeze task-owned input identities before selecting the venue bytes."""

import argparse
import secrets
from pathlib import Path

from fixtures import Manifest, stable_json, write_new
from records import ENTRIES, GIT_VARIANTS, PHASES, SELECTORS, checked_selection_scope, digest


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


def new_marker():
    return f"stage-a-fixture:{secrets.token_hex(32)}"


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
        manifest = {
            "run": run, "challenge": secrets.token_hex(16), "venue": venue,
            "context": context, "entry": entry, "phase": phase, "base": base,
            "git_variant": git_variant, "admitted": admitted,
            "protected": protected if phase == "reachable" else {},
        }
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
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
