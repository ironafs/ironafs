# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check the static matrix against the route frozen in the reviewed head."""

import os
from pathlib import Path

from fixtures import read_json
from miri_prerequisite import ROUTES, route_selection
from miri_records import MiriError

LABELS = {"stage-a-282-miri-d": "earlier-stop", "stage-a-282-miri-file": "file",
          "stage-a-282-miri-variable": "variable"}
ROUTE_FILE = Path(__file__).with_name("miri-route.json")


def checked_route(event, route, selector):
    event_labels = event["pull_request"]["labels"]
    if not isinstance(event_labels, list) or any(
            not isinstance(item, dict) or not isinstance(item.get("name"), str) for item in event_labels):
        raise MiriError("invalid PR matrix labels")
    labels = [LABELS[item["name"]] for item in event_labels if item["name"] in LABELS]
    selected, mode = route_selection(route)
    if len(labels) > 1 or selected != ROUTES[labels[0] if labels else "ordinary"] or selector not in selected:
        raise MiriError("PR matrix labels differ from the reviewed Miri route")
    return mode


if __name__ == "__main__":
    try:
        checked_route(read_json(Path(os.environ["GITHUB_EVENT_PATH"]), 1048576), read_json(ROUTE_FILE, 4096),
                      os.environ["IRONAFS_STAGE_A_MIRI_SELECTOR"])
    except (ValueError, KeyError, OSError, TypeError):
        raise SystemExit("STAGE_A_MISSING=miri-matrix-route") from None
