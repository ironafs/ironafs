# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reduce the probe's lines to one table: python3 -B reduce632.py DIR (one folder for each runner)."""
import collections, json, pathlib, sys
rows = collections.defaultdict(list); n = reached = 0
for path in sorted(pathlib.Path(sys.argv[1]).glob("*/fuse-readiness.jsonl")):
    for line in path.read_text().splitlines():
        r = json.loads(line)
        if "moment" not in r:
            print(path.parent.name, r["machine"], r["kernel"], r["os_release"]); continue
        n += 1; reached += r["reached"]
        others = {k: v["mask"] for k, v in r["poll"]["roles"].items() if k != "fuse"}
        rows[r["moment"]].append((r["mode"], r["poll"]["roles"]["fuse"]["mask"], r["read"].get("name", "a request"),
                                  tuple(sorted(others.items())), r["poll"]["elapsed_ns"], r["companions"], r["poll"]["reported_descriptors"]))
print("rows", n, "reached", reached)
for moment, found in rows.items():
    for mode in ("blocking", "nonblocking"):
        some = [f for f in found if f[0] == mode]
        alone = [f[4] / 1e6 for f in some if f[5] == "alone"]
        print(moment, mode, "n", len(some), "fuse masks", sorted({f[1] for f in some}), "read", sorted({f[2] for f in some}),
              "others", sorted({v for f in some for _, v in f[3]}), "alone ms %.3f to %.3f" % (min(alone), max(alone)),
              "mixed ms max %.3f" % max(f[4] / 1e6 for f in some if f[5] != "alone"))
