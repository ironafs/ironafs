#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
shopt -s nullglob
evidence=$1
known_pid=$2
ordinary_pid=$3

group_in_sample() {
    awk -v pid="$2" '$1=="sample" && $3=="pid="pid {getline; if ($0 ~ /^0::/) print; exit}' "$1"
}

known_group="$(awk -v pid="$known_pid" '$0=="known_pid="pid {getline; print; exit}' "$evidence/controller.log")"
test -n "$known_group"
declare -a task_pids=() task_groups=() task_labels=()
for sample in "$evidence"/*.sample; do
    [[ "${sample##*/}" == overlap.sample ]] && continue
    IFS=$'\t' read -r _ kind pid _ _ _ < "$sample"
    record="$evidence/requester.$pid.record"
    test -s "$record"
    before="$(sed -n 's/^admin_before_start_ticks=//p' "$sample")"
    after="$(sed -n 's/^admin_after_start_ticks=//p' "$sample")"
    admin="$(awk '/^admin_before_start_ticks=/ {getline; if ($0 ~ /^0::/) print; exit}' "$sample")"
    group="$(group_in_sample "$sample" "$pid")"
    if [[ -z "$before" || "$before" != "$after" || -z "$admin" ||
          "$group" != "$admin" || "$(group_in_sample "$sample" "$known_pid")" != "$known_group" ]] ||
        ! grep -qx 'observer_exit=0' "$sample"; then
        printf 'sample_failure kind=%s pid=%s\n' "$kind" "$pid"
        continue
    fi
    printf 'stable_sample kind=%s pid=%s group=%s\n' "$kind" "$pid" "$group"
    if [[ "$kind" == task ]]; then
        job="$(sed -n 's/.* intended=job_\([0-9]*\) .*/\1/p' "$record")"
        [[ -n "$job" && "$group" == *"/job_$job/"* ]] || continue
        read -r submitted label < "$evidence/submission.$job.record"
        [[ "$submitted" == "$job" ]] || exit 1
        task_pids+=("$pid")
        task_groups+=("$group")
        task_labels+=("$label")
    fi
done
test "${#task_pids[@]}" = 2
[[ "${task_labels[*]}" == 'm2h-a m2h-b' || "${task_labels[*]}" == 'm2h-b m2h-a' ]]
test "${task_groups[0]}" != "${task_groups[1]}"
for idx in 0 1; do
    test "$(group_in_sample "$evidence/overlap.sample" "${task_pids[$idx]}")" = "${task_groups[$idx]}"
done
for pid in "${task_pids[@]}" "$ordinary_pid"; do
    before="$(awk -v pid="$pid" '$1=="snapshot" && $2=="before" && $3==pid {print $4,$5}' "$evidence/overlap.sample")"
    after="$(awk -v pid="$pid" '$1=="snapshot" && $2=="after" && $3==pid {print $4,$5}' "$evidence/overlap.sample")"
    ticks=${before%% *}
    group=${before#* }
    [[ "$ticks" =~ ^[0-9]+$ && "$before" == "$after" && "$group" == 0::* ]]
    test "$(group_in_sample "$evidence/overlap.sample" "$pid")" = "$group"
done
ordinary_group="$(group_in_sample "$evidence/overlap.sample" "$ordinary_pid")"
[[ -n "$ordinary_group" && ! "$ordinary_group" =~ /job_[0-9]+/ ]]
test "$(group_in_sample "$evidence/overlap.sample" "$known_pid")" = "$known_group"
printf 'controls=stable-two-jobs-and-ordinary-overlap,known-group\n'
