#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
# Step A: the abort probe. Root, in a machine that is thrown away.
# usage: step-a.sh OUT VENUE IMAGE_OS IMAGE_VERSION
# Raw rounds go to OUT, everything to read to OUT/summary.txt. Ends 0 if the
# tests passed, every run ended with 0 and every round reached its moment.
set -u
here=$(cd "$(dirname "$0")" && pwd)
probe=$here/../docs/reviews/evidence/554
out=$1 venue=$2 failed=0
mkdir -p "$out"
exec > "$out/summary.txt" 2>&1 < /dev/null
# shellcheck source=measure-554/facts.sh
. "$here/facts.sh"
facts "$3" "$4"
modprobe fuse 2> /dev/null || echo "modprobe fuse: not run or failed (it may be built in)"
left_behind probe.py
if ! /usr/bin/python3 -B "$probe/test_probe.py"; then
  echo "the probe's own tests failed: nothing was measured"
  exit 1
fi
touch /etc/ironafs-throwaway-machine

# usage: run NAME ARGUMENT...
run() {
  local name=$1 code=0
  shift
  # The probe ends itself after 300 s; this is for a probe that cannot.
  timeout --kill-after=10s 330s /usr/bin/python3 -B "$probe/probe.py" --out "$out/$name.jsonl" \
    --rounds 3 --wait 20 --limit 300 "$@" || code=$?
  echo "$name: exit $code after ${SECONDS} s in all"
  if [ "$code" -ne 0 ]; then failed=1; fi
}
run main
run extra-writev --arrangement writev
run extra-direct --direct
left_behind probe.py
/usr/bin/python3 -B "$probe/reduce.py" "$venue=$out" > "$out/rounds.tsv" || failed=1
grep -v '^#' "$out/rounds.tsv"
rows=$(grep -c "^$venue" "$out/rounds.tsv")
reached=$(awk -F '\t' '$8 == "reached"' "$out/rounds.tsv" | wc -l)
echo "rows: $rows of 114, reached: $reached"
if [ "$rows" -ne 114 ] || [ "$reached" -ne 114 ]; then failed=1; fi
echo "step A ends with $failed"
exit "$failed"
