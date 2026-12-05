#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
umask 077
root=/run/m2h
kind=${0##*/}
if [[ "$kind" == ordinary ]]; then
    mode=membership
else
    job_id="${SLURM_JOB_ID:-}"
    [[ "$job_id" =~ ^[1-9][0-9]*$ ]] || exit 2
    IFS= read -r mode < "$root/jobs/$job_id"
fi

case "$kind" in
    prolog|epilog) events=$root/cases/$mode/admin-events ;;
    task-prolog|batch|task|ordinary) events=$root/cases/$mode/user-events ;;
    *) exit 2 ;;
esac

ticks="$(awk '{sub(/^.*\) /,""); print $20}' "/proc/$$/stat")"
[[ "$ticks" =~ ^[0-9]+$ ]]
printf '%s\n' "$ticks" > "$events/$kind.$$.ticks"
read -r stamp _ < /proc/uptime
printf '%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$stamp" "$kind" "$$" "$PPID" "${SLURM_JOB_ID:-none}" "${SLURM_TASK_PID:-none}" \
    > "$events/$kind.$$.start"

status=0
case "$mode:$kind" in
    membership:prolog|membership:task-prolog|membership:epilog) sleep 5 ;;
    membership:task) sleep 24 ;;
    membership:ordinary) sleep 60 ;;
    slow-prolog:prolog|slow-task-prolog:task-prolog) sleep 1 ;;
    timeout-prolog:prolog|timeout-epilog:epilog) exec /usr/bin/sleep 8 ;;
    fail-prolog:prolog|fail-task-prolog:task-prolog|fail-epilog:epilog) status=1 ;;
    fail-step-task-prolog:task-prolog)
        printf '%s\n' "${SLURM_STEP_ID:-unavailable}" > "$events/$kind.$$.step"
        if [[ "${SLURM_STEP_ID:-}" == 0 ]]; then status=1; fi
        ;;
esac

read -r stamp _ < /proc/uptime
printf '%s\t%s\n' "$stamp" "$status" > "$events/$kind.$$.end"
exit "$status"
