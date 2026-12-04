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
test "$(sed -n 's/^VERSION_ID="\(.*\)"$/\1/p' /etc/os-release)" = 24.04
[[ "$(uname -r)" == *-azure ]]

here="$(cd -- "$(dirname -- "$0")" && pwd)"
observe() {
    timeout 3 systemd-run --wait --pipe --quiet -p User=m2h-observer \
        -p NoNewPrivileges=yes -p CapabilityBoundingSet= -p PrivateMounts=yes \
        -p ProtectSystem=strict -p InaccessiblePaths=/afs "$root/bin/observer.sh" "$@"
}

if [[ "${1:-}" == prepare ]]; then
    install -d -m 0755 "$root" "$root/bin" "$root/cases" "$root/jobs" /afs
    useradd --no-create-home --shell /usr/sbin/nologin m2h-submitter
    useradd --no-create-home --shell /usr/sbin/nologin m2h-observer
    install -m 0755 "$here"/{event,observer,check-membership}.sh "$root/bin"
    for event in prolog epilog task-prolog batch task ordinary; do
        ln -s event.sh "$root/bin/$event"
    done
    install -d -o slurm -g slurm -m 0750 /var/spool/m2h-controller
    install -d -m 0755 /var/spool/m2h-node /etc/slurm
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
    dpkg-query -W slurmd slurmctld slurm-client slurm-wlm-basic-plugins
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
# Single-use compute node and controller. The controller state survives case changes.
cat > /etc/slurm/slurm.conf <<CONF
ClusterName=m2h
SlurmctldHost=$node(127.0.0.1)
SlurmUser=slurm
StateSaveLocation=/var/spool/m2h-controller
SlurmdSpoolDir=/var/spool/m2h-node
AuthType=auth/munge
SchedulerType=sched/backfill
SchedulerParameters=bf_interval=1
SelectType=select/cons_tres
ProctrackType=proctrack/cgroup
TaskPlugin=task/cgroup
PrologFlags=Contain
PrologEpilogTimeout=6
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
systemctl restart slurmctld slurmd
systemctl show slurmd -p Delegate -p ControlGroup -p NoNewPrivileges
timeout 10 scontrol ping
timeout 10 srun --version
timeout 10 scontrol --version
timeout 10 scontrol show config |
    awk '$1 ~ /^(SchedulerType|SchedulerParameters|SelectType|ProctrackType|TaskPlugin|Prolog|TaskProlog|Epilog|PrologFlags|PrologEpilogTimeout)$/'
node_state="$(timeout 10 sinfo -h -N -o '%T')"
printf 'node_before_reset=%s\n' "$node_state"
case "$node_state" in
    drain|drain\*|drained|drained\*|draining|draining\*) timeout 10 scontrol update "NodeName=$node" State=RESUME ;;
esac
timeout 10 sinfo -h -N -o '%T'
for ((readiness=0; readiness<20; readiness++)); do
    [[ "$(timeout 3 sinfo -h -N -o '%T')" == idle ]] && break
    sleep 0.5
done
test "$(timeout 3 sinfo -h -N -o '%T')" = idle

declare -a job_ids=()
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
for job in "${job_ids[@]}"; do
    timeout 3 scontrol show job "$job" -o |
        awk '{for(i=1;i<=NF;i++) if ($i ~ /^(JobId|JobName|UserId|JobState)=/) printf "%s ",$i; print ""}'
    read -r stamp _ < /proc/uptime
    printf 'release time=%s job=%s\n' "$stamp" "$job"
    timeout 5 scontrol release "$job"
done

evidence=$case_dir/evidence
declare -A seen=() terminal_seen=()
submitter_uid="$(id -u m2h-submitter)"

for ((sample=0; sample<samples; sample++)); do
    read -r stamp _ < /proc/uptime
    printf '%s\n' "scheduler_sample=$stamp"
    timeout 3 squeue -h -j "$(IFS=,; echo "${job_ids[*]}")" -o '%i %j %t %r' || true
    for job in "${job_ids[@]}"; do
        record="$(timeout 3 scontrol show job "$job" -o |
            awk '{for(i=1;i<=NF;i++) if ($i ~ /^(JobId|JobName|JobState|Reason|ExitCode|StartTime|EndTime|BatchHost|NodeList)=/) printf "%s ",$i; print ""}')" || record=
        printf '%s\n' "$record"
        case "$record" in
            *JobState=COMPLETING*|*JobState=COMPLETED*|*JobState=FAILED*|*launch_failed_requeued_held*)
                if [[ -z "${terminal_seen[$job]:-}" ]]; then
                    terminal_seen[$job]=1
                    printf 'first_terminal_observation time=%s job=%s\n' "$stamp" "$job"
                    timeout 3 find /sys/fs/cgroup -type d -name "job_$job" -print
                    for marker in "$case_dir"/{admin-events,user-events}/*.start; do
                        IFS=$'\t' read -r _ _ target _ marker_job _ < "$marker" || continue
                        [[ "$marker_job" == "$job" && "$target" =~ ^[1-9][0-9]*$ ]] || continue
                        ps -p "$target" -o pid=,ppid=,euid=,comm= || true
                        ps --ppid "$target" -o pid=,ppid=,euid=,comm= || true
                    done
                fi
                ;;
        esac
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
            binding="$(awk -v pid="$pid" '$1==pid && $2 ~ /^[0-9]+$/ {print $2; exit}' "$tables")"
            if [[ "$pid" == "$ordinary_pid" && "$kind" == ordinary ]]; then
                intended=ordinary
                issuer="$submitter_uid"
            elif [[ "$binding" =~ ^[1-9][0-9]*$ ]]; then
                intended="job_$binding"
                issuer="$submitter_uid"
            else
                intended=unavailable
                issuer="$(ps -p "$pid" -o euid= | tr -d ' ' || true)"
            fi
            printf 'issuer=%s thread=%s intended=%s order=%s\n' "$issuer" "$pid" "$intended" "$stamp" \
                > "$evidence/requester.$pid.record"
            (
                set +e
                cat "$marker"
                ps -p "$pid,$parent" -o pid=,ppid=,euid=,comm=
                awk '{print "admin_before_start_ticks=" $22}' "/proc/$pid/stat"
                cat "/proc/$pid/cgroup"
                observe "$pid" "$known_pid"
                printf 'observer_exit=%s\n' "$?"
                awk '{print "admin_after_start_ticks=" $22}' "/proc/$pid/stat"
            ) > "$evidence/$kind.$pid.sample" 2>&1 || true
            if [[ "$kind" == task && -z "${seen[overlap]:-}" ]]; then
                for peer in "$case_dir"/user-events/task.*.start; do
                    [[ "$peer" != "$marker" ]] || continue
                    IFS=$'\t' read -r _ _ peer_pid _ _ _ < "$peer"
                    [[ "$peer_pid" =~ ^[1-9][0-9]*$ ]] || continue
                    observe "$pid" "$peer_pid" "$ordinary_pid" "$known_pid" > "$evidence/overlap.sample"
                    seen[overlap]=1
                    break
                done
            fi
        done
    fi
    sleep 0.3
done

for job in "${job_ids[@]}"; do
    printf 'cleanup_before_cancel job=%s\n' "$job"
    timeout 5 find /sys/fs/cgroup -type d -name "job_$job" -print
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
