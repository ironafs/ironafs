#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
shopt -s nullglob
export LC_ALL=C
umask 077

root=/run/m2h
test "$(id -u)" = 0
test -f /run/m2h-disposable-node
test "$(cat /proc/1/comm)" = systemd
test "$(stat -fc %T /sys/fs/cgroup)" = cgroup2fs
test "$(sed -n 's/^VERSION_ID="\(.*\)"$/\1/p' /etc/os-release)" = 26.04
[[ "$(uname -r)" == *-azure ]]

here="$(cd -- "$(dirname -- "$0")" && pwd)"
observe() {
    timeout 3 systemd-run --wait --pipe --quiet -p User=m2h-observer \
        -p NoNewPrivileges=yes -p CapabilityBoundingSet= -p PrivateMounts=yes \
        -p ProtectSystem=strict -p InaccessiblePaths=/afs "$root/bin/observer.sh" "$@"
}

if [[ "${1:-}" == prepare ]]; then
    dpkg-query -W slurmd slurmctld slurm-client slurm-wlm-basic-plugins munge
    test "$(systemctl show munge.service --property=LoadState --value)" = loaded
    install -d -m 0755 "$root" "$root/bin" "$root/cases" "$root/jobs" /afs
    useradd --no-create-home --shell /usr/sbin/nologin m2h-submitter
    useradd --no-create-home --shell /usr/sbin/nologin m2h-observer
    install -m 0755 "$here"/{event,observer,check-membership}.sh "$root/bin"
    for event in prolog epilog task-prolog batch task ordinary; do
        ln -s event.sh "$root/bin/$event"
    done
    install -d -m 0755 /var/spool/m2h-controller /var/spool/m2h-node /etc/slurm
    printf '%s\n' 'CgroupPlugin=cgroup/v2' 'ConstrainCores=yes' > /etc/slurm/cgroup.conf
    chmod 0644 /etc/slurm/cgroup.conf
    observe > "$root/observer-preflight"
    grep -Eq '^NoNewPrivs:[[:space:]]+1$' "$root/observer-preflight"
    for capability in CapInh CapPrm CapEff CapBnd CapAmb; do
        grep -Eq "^${capability}:[[:space:]]+0+$" "$root/observer-preflight"
    done
    grep -q "^uid=$(id -u m2h-observer) " "$root/observer-preflight"
    observer_mount_ns="$(sed -n '1s/.* mount_ns=\([^ ]*\).*/\1/p' "$root/observer-preflight")"
    test -n "$observer_mount_ns"
    test "$observer_mount_ns" != "$(readlink /proc/self/ns/mnt)"
    cat "$root/observer-preflight"
    uname -srmo
    systemctl --version | sed -n '1p'
    cat /sys/fs/cgroup/{cgroup.controllers,cgroup.subtree_control}
    for page in slurm.conf.5 cgroup.conf.5 srun.1 scontrol.1 sbatch.1; do
        manual="$(find /usr/share/man -name "$page.gz" -print -quit)"
        test -n "$manual"
        sha256sum "$manual"
    done
    sha256sum "$here"/{README.md,event.sh,observer.sh,run.sh,check-membership.sh}
    exit
fi

mode="${1:-}"
case "$mode" in
    membership|baseline|healthy|slow-prolog|timeout-prolog|fail-prolog|fail-task-prolog|fail-epilog|unavailable-prolog|slow-task-prolog|fail-step-task-prolog|unavailable-task-prolog|timeout-epilog) ;;
    *) exit 2 ;;
esac

case_dir=$root/cases/$mode
mkdir -m 0755 "$case_dir"
install -d -m 0700 "$case_dir/admin-events" "$case_dir/evidence"
install -d -m 0700 -o m2h-submitter -g m2h-submitter "$case_dir/user-events"
exec > "$case_dir/evidence/controller.log" 2>&1
node="$(hostname -s)"
printf 'case=%s utc=%s mode=stock-R4\n' "$mode" "$(date -u +%FT%TZ)"
node_hardware="$(slurmd -C | awk '/^NodeName=/ {for(i=1;i<=NF;i++) if($i ~ /^(CPUs|Boards|SocketsPerBoard|CoresPerSocket|ThreadsPerCore)=/) printf "%s ",$i; exit}')"
[[ "$node_hardware" == CPUs=* ]]
# Use a fresh controller and spool for each case on this disposable node.
if systemctl is-active --quiet slurmctld; then
    previous_state="$(timeout 5 sinfo -h -N -o '%T')"
    printf 'previous_node_state=%s\n' "$previous_state"
    previous_jobs="$(timeout 5 squeue -h -o '%i')"
    test -z "$previous_jobs"
fi
timeout 15 systemctl stop slurmd slurmctld
install -d -o slurm -g slurm -m 0750 "/var/spool/m2h-controller/$mode"
install -d -m 0755 "/var/spool/m2h-node/$mode"
cat > /etc/slurm/slurm.conf <<CONF
ClusterName=m2h
SlurmctldHost=$node(127.0.0.1)
SlurmUser=slurm
StateSaveLocation=/var/spool/m2h-controller/$mode
SlurmdSpoolDir=/var/spool/m2h-node/$mode
AuthType=auth/munge
SchedulerType=sched/backfill
SchedulerParameters=bf_interval=1
SelectType=select/cons_tres
ProctrackType=proctrack/cgroup
TaskPlugin=task/cgroup
PrologFlags=Contain
PrologEpilogTimeout=6
PrologTimeout=6
EpilogTimeout=6
MinJobAge=300
NodeName=$node NodeAddr=127.0.0.1 ${node_hardware} RealMemory=2048 State=UNKNOWN
PartitionName=m2h Nodes=$node Default=YES MaxTime=INFINITE State=UP
CONF
if [[ "$mode" != baseline ]]; then
    cat >> /etc/slurm/slurm.conf <<CONF
Prolog=$root/bin/prolog
TaskProlog=$root/bin/task-prolog
Epilog=$root/bin/epilog
CONF
fi
chmod 0644 /etc/slurm/slurm.conf
case "$mode" in
    unavailable-prolog|unavailable-task-prolog)
        hook="${mode#unavailable-}"
        mv "$root/bin/$hook" "$root/bin/$mode"
        trap 'mv "$root/bin/$mode" "$root/bin/$hook"' EXIT
        ;;
esac
sha256sum /etc/slurm/{slurm,cgroup}.conf
systemctl start munge
systemctl start slurmctld slurmd
systemctl show slurmd -p Delegate -p ControlGroup -p NoNewPrivileges
timeout 10 scontrol ping
timeout 10 srun --version
timeout 10 scontrol --version
timeout 10 scontrol show config |
    awk '$1 ~ /^(SchedulerType|SchedulerParameters|SelectType|ProctrackType|TaskPlugin|Prolog|TaskProlog|Epilog|PrologFlags|PrologEpilogTimeout|PrologTimeout|EpilogTimeout)$/'
timeout 10 sinfo -h -N -o '%T'
for ((readiness=0; readiness<20; readiness++)); do
    [[ "$(timeout 3 sinfo -h -N -o '%T')" == idle ]] && break
    sleep 0.5
done
test "$(timeout 3 sinfo -h -N -o '%T')" = idle

evidence=$case_dir/evidence
declare -a job_ids=() job_labels=()
submitter_uid="$(id -u m2h-submitter)"
submit() {
    local label=$1 start job
    read -r start _ < /proc/uptime
    job="$(timeout 20 runuser -u m2h-submitter -- sbatch --parsable --hold --chdir="$case_dir/user-events" \
        --output="$case_dir/user-events/job-%j.out" --job-name="$label" --nodes=1 --ntasks=1 --mem=256M \
        --time=2 --wrap="$root/bin/batch && srun --ntasks=1 $root/bin/task")"
    [[ "$job" =~ ^[1-9][0-9]*$ ]]
    printf '%s\n' "$mode" > "$root/jobs/$job"
    chmod 0644 "$root/jobs/$job"
    job_ids+=("$job")
    job_labels+=("$label")
    printf 'submission time=%s label=%s job=%s\n' "$start" "$label" "$job"
}
samples=40
submit m2h-a
if [[ "$mode" == membership ]]; then
    samples=160
    systemd-run --unit=m2h-known --quiet -p User=m2h-observer /usr/bin/sleep 150
    trap 'systemctl stop m2h-known' EXIT
    known_pid="$(systemctl show m2h-known -P MainPID)"
    [[ "$known_pid" =~ ^[1-9][0-9]*$ ]]
    printf 'known_pid=%s\n' "$known_pid"
    cat "/proc/$known_pid/cgroup"
    submit m2h-b
    systemd-run --unit=m2h-ordinary --quiet -p User=m2h-submitter "$root/bin/ordinary"
    ordinary_pid="$(systemctl show m2h-ordinary -P MainPID)"
    [[ "$ordinary_pid" =~ ^[1-9][0-9]*$ ]]
    printf 'ordinary_pid=%s\n' "$ordinary_pid"
    trap 'systemctl stop m2h-known m2h-ordinary' EXIT
fi
for idx in "${!job_ids[@]}"; do
    job=${job_ids[$idx]}
    label=${job_labels[$idx]}
    timeout 3 scontrol show job "$job" -o |
        awk -v id="$job" -v name="$label" -v uid="$submitter_uid" '
            { for (i=1;i<=NF;i++) {
                if ($i=="JobId="id) job=1
                if ($i=="JobName="name) label=1
                if ($i ~ ("^UserId=[^(]+[(]"uid"[)]$")) issuer=1
                if ($i=="JobState=PENDING") held=1
            } }
            END { if (job && label && issuer && held) print id, name; else exit 1 }
        ' > "$evidence/submission.$job.record"
    read -r stamp _ < /proc/uptime
    printf 'release time=%s job=%s\n' "$stamp" "$job"
    timeout 5 scontrol release "$job"
done

declare -A seen=() phase_seen=() task_pids=()

start_ticks() {
    awk '{sub(/^.*\) /,""); print $20}' "/proc/$1/stat"
}

snapshot() {
    local phase=$1 pid ticks group
    shift
    for pid in "$@"; do
        ticks="$(start_ticks "$pid")" || return 1
        group="$(cat "/proc/$pid/cgroup")" || return 1
        [[ "$ticks" =~ ^[0-9]+$ && "$group" == 0::* ]] || return 1
        printf 'snapshot %s %s %s %s\n' "$phase" "$pid" "$ticks" "$group"
    done
}

record_phase() {
    local job=$1 phase=$2 marker target marker_job expected actual
    printf 'phase_snapshot time=%s job=%s phase=%s\n' "$stamp" "$job" "$phase"
    timeout 3 find /sys/fs/cgroup -type d -name "job_$job" -print
    for marker in "$case_dir"/{admin-events,user-events}/*.start; do
        IFS=$'\t' read -r _ _ target _ marker_job _ < "$marker" || continue
        [[ "$marker_job" == "$job" && "$target" =~ ^[1-9][0-9]*$ ]] || continue
        read -r expected < "${marker%.start}.ticks" || continue
        actual="$(start_ticks "$target" 2>/dev/null)" || actual=unavailable
        if [[ "$actual" != "$expected" ]]; then
            printf 'fixture_process pid=%s expected_ticks=%s observed_ticks=%s\n' "$target" "$expected" "$actual"
            continue
        fi
        ps -p "$target" -o pid=,ppid=,euid=,comm= || true
        ps --ppid "$target" -o pid=,ppid=,euid=,comm= || true
    done
}

for ((sample=0; sample<samples; sample++)); do
    read -r stamp _ < /proc/uptime
    printf '%s\n' "scheduler_sample=$stamp"
    timeout 3 squeue -h -j "$(IFS=,; echo "${job_ids[*]}")" -o '%i %j %t %r' || true
    for job in "${job_ids[@]}"; do
        record="$(timeout 3 scontrol show job "$job" -o |
            awk '{for(i=1;i<=NF;i++) if ($i ~ /^(JobId|JobName|JobState|Reason|ExitCode|StartTime|EndTime|BatchHost|NodeList)=/) printf "%s ",$i; print ""}')" || record=
        printf '%s\n' "$record"
        phase=
        case "$record" in
            *launch_failed_requeued_held*) phase=HELD ;;
            *JobState=COMPLETING*) phase=COMPLETING ;;
            *JobState=COMPLETED*|*JobState=FAILED*|*JobState=CANCELLED*) phase=TERMINAL ;;
            *JobState=RUNNING*) phase=RUNNING ;;
        esac
        if [[ -n "$phase" && -z "${phase_seen[$job:$phase]:-}" ]]; then
            phase_seen[$job:$phase]=1
            record_phase "$job" "$phase"
        fi
    done
    if [[ "$mode" == membership ]]; then
        for marker in "$case_dir"/{admin-events,user-events}/*.start; do
            [[ -z "${seen[$marker]:-}" && -s "$marker" ]] || continue
            seen[$marker]=1
            IFS=$'\t' read -r _ kind pid parent _ _ < "$marker" || continue
            [[ "$kind" == batch ]] && continue
            [[ "$pid" =~ ^[1-9][0-9]*$ && "$parent" =~ ^[1-9][0-9]*$ ]] || exit 2
            tables="$evidence/$kind.$pid.scheduler"
            for job in "${job_ids[@]}"; do
                printf 'independent_job=%s\n' "$job"
                timeout 2 scontrol listpids "$job" || true
            done > "$tables" 2>&1
            read -r observed_parent issuer comm < <(ps -p "$pid" -o ppid=,euid=,comm=) || continue
            comm=${comm##*/}
            [[ "$kind" == "$comm" && "$parent" == "$observed_parent" ]] || continue
            case "$comm" in
                prolog|epilog) [[ "$parent" == "$(systemctl show slurmd -P MainPID)" ]] || continue ;;
                task|task-prolog)
                    parent_comm="$(ps -p "$parent" -o comm=)" || continue
                    [[ "${parent_comm##*/}" == slurmstepd ]] || continue
                    ;;
            esac
            binding="$(awk -v pid="$pid" -v role="$comm" '
                $1==pid && $2 ~ /^[0-9]+$/ &&
                ((role=="task" && $3=="0" && $4=="0") || (role=="task-prolog" && $4=="-")) {
                    print $2
                }
            ' "$tables")"
            intended=unavailable
            if [[ "$pid" == "$ordinary_pid" && "$comm" == ordinary && "$issuer" == "$submitter_uid" ]]; then
                intended=ordinary
            elif [[ "$binding" =~ ^[1-9][0-9]*$ && "$issuer" == "$submitter_uid" &&
                    -s "$evidence/submission.$binding.record" ]]; then
                intended="job_$binding"
            fi
            printf 'issuer=%s thread=%s intended=%s order=%s\n' "$issuer" "$pid" "$intended" "$stamp" \
                > "$evidence/requester.$pid.record"
            (
                set +e
                cat "$marker"
                ps -p "$pid,$parent" -o pid=,ppid=,euid=,comm=
                printf 'admin_before_start_ticks=%s\n' "$(start_ticks "$pid")"
                cat "/proc/$pid/cgroup"
                observe "$pid" "$known_pid"
                printf 'observer_exit=%s\n' "$?"
                printf 'admin_after_start_ticks=%s\n' "$(start_ticks "$pid")"
            ) > "$evidence/$kind.$pid.sample" 2>&1 || true
            if [[ "$comm" == task && "$intended" == job_* ]]; then
                task_pids[$binding]=$pid
            fi
        done
        if [[ -z "${seen[overlap]:-}" && "${#task_pids[@]}" == 2 ]]; then
            pids=("${task_pids[${job_ids[0]}]}" "${task_pids[${job_ids[1]}]}" "$ordinary_pid")
            if (snapshot before "${pids[@]}" &&
                observe "${pids[@]}" "$known_pid" &&
                snapshot after "${pids[@]}") > "$evidence/overlap.sample"; then
                seen[overlap]=1
            fi
        fi
    fi
    sleep 0.3
done

for job in "${job_ids[@]}"; do
    read -r stamp _ < /proc/uptime
    record_phase "$job" BEFORE_CANCEL
    timeout 5 scontrol show job "$job" -o |
        awk '{for(i=1;i<=NF;i++) if ($i ~ /^(JobId|JobState|Reason|ExitCode)=/) printf "%s ",$i; print ""}' || true
    timeout 5 scancel "$job" || true
done
for ((cleanup=0; cleanup<30; cleanup++)); do
    active="$(timeout 3 squeue -h -j "$(IFS=,; echo "${job_ids[*]}")" -o '%i %t')"
    [[ -z "$active" ]] && break
    sleep 0.3
done
test -z "$active"
for job in "${job_ids[@]}"; do
    surviving="$(timeout 5 find /sys/fs/cgroup -type d -name "job_$job" -print)"
    printf 'cleanup_after_cancel job=%s remaining=%s\n' "$job" "$surviving"
    test -z "$surviving"
done
timeout 5 sinfo -h -N -o '%T'
if [[ "$mode" == membership ]]; then
    "$root/bin/check-membership.sh" "$evidence" "$known_pid" "$ordinary_pid"
fi
