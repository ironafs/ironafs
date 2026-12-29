# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Print one tab-separated row for each result line of the probe's files.

usage: reduce.py VENUE=FOLDER...
Each folder holds main.jsonl, extra-writev.jsonl and extra-direct.jsonl. The verdict is
that of the rules in probe.py beside this file. A line whose own verdict differs is named
on the standard error."""
import hashlib
import json
import sys

import probe

RUNS = {"main": "write", "extra-writev": "writev", "extra-direct": "write, direct I/O"}
COLUMNS = ("venue kernel machine run scenario abort round verdict abort_start abort_end "
           "last_seen_held release write_end write first_read cached_read later_read mapped_read "
           "read_requests attr_requests_in_fstat attr_requests_else device_end first_read_end "
           "slow_page_asked").split()


def result(event):
    """An error, or what a read got, or the number a write returned."""
    if not event:
        return "-"
    return (event.get("signal") or event.get("errno") or event.get("content")
            or str(event.get("ret", "no result")))


def row(r, held):
    """`held` is the line of A in the same round: C, its reader, gets the release from it."""
    call, write = r.get("abort_call") or {}, r.get("write")
    expect = r.get("expect")
    after = [s["last"] for s in r.get("after", []) if probe.shows_write(r, s)
             and s["last"] > call.get("end", 0)]
    out = {k: r[k] for k in ("scenario", "abort", "round")}
    out.update(abort_start=call.get("start"), abort_end=call.get("end"),
               last_seen_held=max(after, default=None),
               release=(held if r["scenario"] == "C" else r).get("release"),
               write_end=(write or {}).get("end"), write=result(write),
               read_requests=r.get("read_requests"),
               device_end=(r.get("device_end") or {}).get("errno"),
               first_read_end=(r.get("first_read") or {}).get("end"))
    if "slow_page_asked_for" in r:
        out["slow_page_asked"] = "no" if r["slow_page_asked_for"] in (None, False) else "yes"
    out.update({k: result(r.get(k)) for k in ("first_read", "cached_read", "later_read",
                                              "mapped_read")})
    if "attr_requests" in r:
        stat = r["stat_call"]
        inside = sum(stat["start"] <= a["t"] <= stat["end"] for a in r["attr_requests"])
        out.update(attr_requests_in_fstat=inside,
                   attr_requests_else=len(r["attr_requests"]) - inside)
    return out


def main(folders):
    rows = []
    with open(__file__) as f:  # the same two licence lines as this file
        print(f.readline() + f.readline(), end="")
    print("# Times in ms from just before the reply write. README.md explains the columns.")
    print("# SHA-256 of the complete files:")
    for venue, folder in (f.split("=", 1) for f in folders):
        for name, run in RUNS.items():
            with open("%s/%s.jsonl" % (folder, name), "rb") as f:
                data = f.read()
            print("# %s  %s, %s" % (hashlib.sha256(data).hexdigest(), venue, run))
            lines = [json.loads(line) for line in data.splitlines()]
            meta = lines[0]["meta"]
            held = None
            for number, r in enumerate(lines, 1):
                if "scenario" not in r:
                    continue
                held = r if r["scenario"] == "A" else held
                broken = "expect" not in r and r["verdict"] == "failed"  # the round broke off
                verdict, reason = (r["verdict"], r["reason"]) if broken else probe.judge(r, held)
                if verdict != r["verdict"]:
                    print("%s, %s, line %d: %s, now %s: %s" % (venue, run, number, r["verdict"],
                                                              verdict, reason), file=sys.stderr)
                rows.append(dict(row(r, held), venue=venue, kernel=meta["kernel"],
                                 machine=meta["machine"], run=run, verdict=verdict))
    print("\t".join(COLUMNS))
    for r in rows:
        print("\t".join("-" if r.get(c) is None else str(r[c]) for c in COLUMNS))


if __name__ == "__main__":
    main(sys.argv[1:])
