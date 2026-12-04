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
    task-prolog|task|ordinary) events=$root/cases/$mode/user-events ;;
    *) exit 2 ;;
esac

read -r stamp _ < /proc/uptime
printf '%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$stamp" "$kind" "$$" "$PPID" "${SLURM_JOB_ID:-none}" "${SLURM_TASK_PID:-none}" \
    > "$events/$kind.$$.start"

status=0
case "$mode:$kind" in
    membership:prolog|membership:task-prolog|membership:epilog) sleep 5 ;;
    membership:task|membership:ordinary) sleep 24 ;;
    slow-prolog:prolog) sleep 1 ;;
    timeout-prolog:prolog) sleep 8 ;;
    fail-prolog:prolog|fail-task-prolog:task-prolog|fail-epilog:epilog) status=1 ;;
esac

read -r stamp _ < /proc/uptime
printf '%s\t%s\n' "$stamp" "$status" > "$events/$kind.$$.end"
exit "$status"
