// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The synthetic reachability fixture and the four fresh installers.

use std::thread;
use std::time::Duration;

use super::*;

#[cfg(all(test, unix))]
mod tests;

const LISTENER: &str = r"
use strict;
use warnings;
use Socket qw(AF_INET SOCK_STREAM SOL_SOCKET SO_REUSEADDR INADDR_ANY pack_sockaddr_in);
$| = 1;
socket(my $server, AF_INET, SOCK_STREAM, 0) or die 'socket';
setsockopt($server, SOL_SOCKET, SO_REUSEADDR, pack('i', 1)) or die 'setsockopt';
bind($server, pack_sockaddr_in($ARGV[0], INADDR_ANY)) or die 'bind';
listen($server, 4) or die 'listen';
print readlink('/proc/self/ns/net'), qq(\n);
while (accept(my $client, $server)) {
    my $marker = '';
    eval {
        local $SIG{ALRM} = sub { die 'timed out' };
        alarm 2;
        while (length($marker) < 10 && sysread($client, my $char, 1) == 1) {
            $marker .= $char;
            last if $char eq qq(\n);
        }
    };
    alarm 0;
    close $client;
    print $marker if $marker =~ /\A(?:pre|isolated|post)\n\z/;
}
";

const POSTINST: &str = r#"#!/bin/bash
set -eu
result=refused
if timeout 3 bash -c 'printf "%s\n" "$1" > "/dev/tcp/$2/$3"' bash \
    "$CELL_PROBE_ID" "$CELL_PROBE_ADDRESS" "$CELL_PROBE_PORT"; then
    result=connected
fi
printf 'probe %s %s %s %s %s %s %s\n' "$CELL_PROBE_ID" "$result" \
    "$(readlink /proc/$$/ns/net)" "$$" "$PPID" \
    "$(cat "/proc/$PPID/comm")" "$(readlink "/proc/$PPID/ns/net")"
"#;

const BUILD_PROBE: &str = r#"set -eu
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
mkdir -m 0755 "$dir/package" "$dir/package/DEBIAN"
cat > "$dir/package/DEBIAN/control" <<'CONTROL'
Package: ironafs-isolation-probe
Version: 1
Architecture: all
Maintainer: IronAFS measurement fixture
Description: Disposable install isolation measurement probe
CONTROL
cat > "$dir/package/DEBIAN/postinst"
chmod 0755 "$dir/package/DEBIAN/postinst"
SOURCE_DATE_EPOCH=0 dpkg-deb --root-owner-group --build "$dir/package" "$dir/probe.deb" >&2
cat "$dir/probe.deb"
"#;

pub(super) fn build_probe<R: Run>(
    run: &mut Trace<R>,
    container: &str,
    handoff: &Path,
) -> Result<Package, Failure> {
    let mut build = Step::new(
        "build synthetic package",
        ["exec", "-i", container, "sh", "-c", BUILD_PROBE],
    );
    build.stdin = Some(POSTINST.as_bytes().to_vec());
    build.limit = 64 * 1024;
    let bytes = run_bytes(run, &build)?;
    let digest = measure_bytes(run, "hash synthetic package", container, &bytes)?;
    let script = measure_bytes(
        run,
        "hash synthetic postinst",
        container,
        POSTINST.as_bytes(),
    )?;
    let len = u64::try_from(bytes.len()).map_err(|_| missing("synthetic package size"))?;
    write_package(handoff, PROBE_DEB, &bytes)?;
    run.note(
        "synthetic_package",
        format_args!("{PROBE_DEB} {len} {digest} postinst={script}"),
    )?;
    Ok(Package {
        name: PROBE_DEB.to_owned(),
        bytes: len,
        digest,
    })
}

fn namespace(text: &str) -> bool {
    text.strip_prefix("net:[")
        .and_then(|text| text.strip_suffix(']'))
        .is_some_and(|id| id.parse::<u64>().is_ok())
}

pub(super) struct Listener {
    id: String,
    start: String,
    namespace: String,
    address: Ipv4Addr,
}

impl Listener {
    pub(super) fn state(run: &mut impl Run, id: &str) -> Result<String, Failure> {
        let output = inspect(
            run,
            "inspect listener identity",
            "container",
            id,
            "{{.Id}}|{{.State.Running}}|{{.RestartCount}}|{{.State.StartedAt}}|{{.State.Pid}}",
        )?;
        // Podman prints StartedAt with spaces, including the time zone.
        let identity = output.strip_suffix('\n').unwrap_or(&output);
        let fields: Vec<_> = identity.split('|').collect();
        match fields.as_slice() {
            [found, "true", "0", start, pid]
                if object_id(found) == Some(id)
                    && start.len() <= 64
                    && start.as_bytes().first().is_some_and(u8::is_ascii_digit)
                    && start
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b" .:+-".contains(&byte))
                    && pid.parse::<u32>().is_ok_and(|pid| pid != 0) =>
            {
                Ok(identity.to_owned())
            }
            _ => Err(missing("listener instance identity")),
        }
    }

    fn start<R: Run>(
        run: &mut Trace<R>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
        base: &str,
        network: &str,
    ) -> Result<Self, Failure> {
        state.record(dir, Object::Network(network.to_owned()))?;
        run_step(
            run,
            &Step::new(
                "create probe network",
                [
                    "network",
                    "create",
                    "--driver",
                    "bridge",
                    "--internal",
                    network,
                ],
            ),
        )?;
        let mode = inspect(
            run,
            "inspect probe network",
            "network",
            network,
            "{{.Driver}} {{.Internal}}",
        )?;
        if mode.trim() != "bridge true" {
            return Err(missing("private probe network"));
        }
        run.note("probe_network", mode.trim())?;
        let name = format!("ironafs-cell-{}-listener", dir.id);
        state.record(dir, Object::Container(name.clone()))?;
        let id = run_step(
            run,
            &Step::new(
                "start probe listener",
                [
                    "run",
                    "-d",
                    "--name",
                    &name,
                    "--pull=never",
                    "--restart=no",
                    "--network",
                    network,
                    "--cap-drop=ALL",
                    "--security-opt=no-new-privileges",
                    base,
                    "perl",
                    "-e",
                    LISTENER,
                    PORT,
                ],
            ),
        )?;
        let id = object_id(&id)
            .ok_or_else(|| missing("listener container id"))?
            .to_owned();
        let start = Self::state(run, &id)?;
        let address = inspect(
            run,
            "inspect listener address",
            "container",
            &id,
            "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}",
        )?;
        let address: Ipv4Addr = address
            .trim()
            .parse()
            .map_err(|_| missing("listener IPv4 address"))?;
        if !address.is_private() || address.is_loopback() {
            return Err(missing("private listener address"));
        }
        for _ in 0..20 {
            let ready = run_step(run, &Step::new("read listener readiness", ["logs", &id]))?;
            let ns = ready.trim();
            if namespace(ns) {
                run.note("listener", format_args!("{start} {ns} {address}:{PORT}"))?;
                return Ok(Self {
                    id,
                    start,
                    namespace: ns.to_owned(),
                    address,
                });
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(missing("listener readiness"))
    }
}

const PREP: &str = r#"set -eu
for path in / /etc /etc/apt /var /var/lib /var/lib/apt /var/cache /usr /usr/sbin /run \
    /etc/apt/sources.list.d /var/lib/apt/lists /var/cache/apt; do
    test -d "$path"
    test ! -L "$path"
    test "$(stat -c %u "$path")" = 0
    test -z "$(find "$path" -maxdepth 0 -perm /022 -print)"
done
for path in /usr/sbin/policy-rc.d /etc/apt/sources.list; do
    test ! -L "$path"
    if test -e "$path"; then
        test -f "$path"
        test "$(stat -c %h:%u "$path")" = 1:0
    fi
done
rm -f /etc/apt/sources.list
for path in /etc/apt/sources.list.d /var/lib/apt/lists /var/cache/apt; do
    find "$path" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} +
done
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
status=0
/usr/sbin/policy-rc.d || status=$?
test "$status" = 101
printf '101\n'
"#;

const SERVICE_PROBE: &str = r#"set -eu
dir=/etc/init.d
path=$dir/ironafs-measure-policy
initd=present
probe_written=no
trap '
    if test "$probe_written" = yes; then rm -f -- "$path"; fi
    if test "$initd" = created; then rmdir -- "$dir" 2>/dev/null || :; fi
' EXIT
if test ! -e "$dir" && test ! -L "$dir"; then
    mkdir -m 0755 -- "$dir"
    initd=created
fi
test -d "$dir"
test ! -L "$dir"
test "$(stat -c %u "$dir")" = 0
test -z "$(find "$dir" -maxdepth 0 -perm /022 -print)"
test ! -e "$path"
test ! -L "$path"
probe_written=yes
printf '#!/bin/sh\nprintf "unexpected start\\n"\nexit 1\n' > "$path"
chmod 0755 "$path"
status=0
invoke-rc.d --disclose-deny ironafs-measure-policy start >&2 || status=$?
printf '%s\n%s\n' "$status" "$initd"
"#;

const MOUNT_PROBE: &str = r#"set -eu
if error=$(touch "$1/.write-attempt" 2>&1); then
    printf 'write succeeded\n'
    rm -- "$1/.write-attempt"
else
    case "$error" in *'Read-only file system'*) printf 'write refused\n';;
        *) printf 'write unknown\n';; esac
fi
if error=$(mv -T -- "$1" "$1-renamed" 2>&1); then
    printf 'rename succeeded\n'
    mv -T -- "$1-renamed" "$1"
else
    case "$error" in *'Device or resource busy'*|*'Read-only file system'*) printf 'rename refused\n';;
        *) printf 'rename unknown\n';; esac
fi
"#;

const MOUNT_VIEW: &str = r#"set -eu
awk -v path="$1" '$5 == path {print $3, $5, $6, $7}
    index($5, path "/") == 1 {print "descendant mount"}' /proc/self/mountinfo
stat -c '%d %i' "$1"
find "$1" -mindepth 1 -maxdepth 1 -printf '%f %y %n\n' | sort
"#;

const NETWORK_VIEW: &str = r#"set -eu
readlink /proc/self/ns/net
readlink /proc/1/ns/net
for iface in /sys/class/net/*; do printf 'interface %s\n' "${iface##*/}"; done
awk 'NR>1 {print "route4", $1, $2, $3, $8}' /proc/net/route
awk '{print "route6", $1, $2, $5, $10}' /proc/net/ipv6_route
awk '/^(CapEff|CapBnd|NoNewPrivs):/ {print $1, $2}' /proc/self/status
"#;

struct NetworkView {
    namespace: String,
    loopback_only: bool,
}

fn network_view<R: Run>(
    run: &mut Trace<R>,
    id: &str,
    case: &str,
    phase: &str,
) -> Result<NetworkView, Failure> {
    let view = run_step(
        run,
        &exec(
            id,
            "observe installer namespace",
            &["sh", "-c", NETWORK_VIEW],
        ),
    )?;
    let mut lines = view.lines();
    let ns = lines
        .next()
        .filter(|text| namespace(text))
        .ok_or_else(|| missing("installer namespace"))?;
    if lines.next() != Some(ns) {
        return Err(missing("installer process namespace membership"));
    }
    let mut loopback_only = true;
    let mut saw_lo = false;
    let mut caps = false;
    let mut bound = false;
    let mut nnp = false;
    for line in lines {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        match fields.as_slice() {
            ["interface", "lo"] => saw_lo = true,
            ["interface", name]
                if name.len() <= 16 && name.bytes().all(|b| b.is_ascii_alphanumeric()) =>
            {
                loopback_only = false;
            }
            ["route4", iface, destination, gateway, mask]
                if [destination, gateway, mask]
                    .iter()
                    .all(|field| hex(field, 8))
                    && (iface == &"lo" || *iface == "eth0") =>
            {
                loopback_only &= *iface == "lo";
            }
            ["route6", destination, prefix, gateway, iface]
                if hex(destination, 32)
                    && hex(prefix, 2)
                    && hex(gateway, 32)
                    && (iface == &"lo" || *iface == "eth0") =>
            {
                loopback_only &= *iface == "lo";
            }
            ["CapEff:", "00000000000000db"] => caps = true,
            ["CapBnd:", "00000000000000db"] => bound = true,
            ["NoNewPrivs:", "1"] => nnp = true,
            _ => return Err(missing("installer interface, route or capability data")),
        }
        run.note(
            "installer_namespace_field",
            format_args!("{case} {phase} {line}"),
        )?;
    }
    if !(saw_lo && caps && bound && nnp) {
        return Err(missing("installer capability enforcement"));
    }
    run.note("installer_namespace", format_args!("{case} {phase} {ns}"))?;
    Ok(NetworkView {
        namespace: ns.to_owned(),
        loopback_only,
    })
}

fn hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn top<R: Run>(run: &mut Trace<R>, id: &str, pid: &str) -> Result<(), Failure> {
    let output = run_step(
        run,
        &Step::new(
            "inspect installer process inventory",
            ["top", id, "-eo", "pid,uid"],
        ),
    )?;
    let fields: Vec<_> = output.split_ascii_whitespace().collect();
    if fields != ["PID", "UID", pid, "0"] {
        return Err(missing("unqualified top PID or UID interpretation"));
    }
    run.note(
        "idle_process",
        format_args!("{id} host_pid={pid} host_uid=0"),
    )
}

fn mount_check<R: Run>(
    run: &mut Trace<R>,
    id: &str,
    handoff: &Path,
    files: &[&Package],
) -> Result<Observation, Failure> {
    let output = inspect(
        run,
        "inspect installer mounts",
        "container",
        id,
        "{{json .Mounts}}",
    )?;
    let value = json::parse(output.trim()).map_err(|_| missing("installer mount JSON"))?;
    let mounts = value
        .as_array()
        .ok_or_else(|| missing("installer mount array"))?;
    for mount in mounts {
        if mount.get("RW") == Some(&json::Value::Bool(true)) {
            return Ok(Observation::Reject);
        }
    }
    let [mount] = mounts else {
        return Ok(Observation::Missing);
    };
    let field = |key| mount.get(key).and_then(json::Value::as_str);
    if field("Type") != Some("bind")
        || field("Destination") != Some(INPUT)
        || field("Source") != handoff.to_str()
        || field("Propagation") != Some("rprivate")
        || mount.get("RW") != Some(&json::Value::Bool(false))
    {
        return Ok(Observation::Missing);
    }
    let view = run_step(
        run,
        &exec(
            id,
            "check installer mount and archive types",
            &["sh", "-c", MOUNT_VIEW, "sh", INPUT],
        ),
    )?;
    let mut lines = view.lines();
    let device = lines.next().ok_or_else(|| missing("installer mountinfo"))?;
    let fields: Vec<_> = device.split_ascii_whitespace().collect();
    let [major_minor, INPUT, flags, "-"] = fields.as_slice() else {
        return Ok(Observation::Missing);
    };
    if flags.split(',').any(|flag| flag == "rw") {
        run.note("installer_mount", format_args!("{id} {INPUT} mountinfo=rw"))?;
        return Ok(Observation::Reject);
    }
    if !major_minor
        .split_once(':')
        .is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())
        || !flags.split(',').any(|flag| flag == "ro")
    {
        return Ok(Observation::Missing);
    }
    let path = handoff
        .to_str()
        .ok_or_else(|| missing("handoff identity path"))?;
    let host_identity = host::host_output("stat", &["-c", "%d %i", "--", path])?;
    let identity: Vec<_> = host_identity.split_ascii_whitespace().collect();
    if identity.len() != 2
        || !identity.iter().all(|value| value.parse::<u64>().is_ok())
        || !lines
            .next()
            .is_some_and(|line| line.split_ascii_whitespace().eq(identity))
    {
        return Ok(Observation::Missing);
    }
    let mut expected: Vec<_> = files
        .iter()
        .map(|file| format!("{} f 1", file.name))
        .collect();
    expected.sort();
    if !lines.eq(expected.iter().map(String::as_str)) {
        return Ok(Observation::Missing);
    }
    run.note(
        "installer_mount",
        format_args!(
            "{id} /ironafs-cell-input bind ro rprivate device={major_minor} backing_inode=matched"
        ),
    )?;
    read_only_attempts(run, id)
}

fn read_only_attempts<R: Run>(run: &mut Trace<R>, id: &str) -> Result<Observation, Failure> {
    let ran = run.run(&exec(
        id,
        "attempt write and mountpoint rename",
        &["sh", "-c", MOUNT_PROBE, "sh", INPUT],
    ))?;
    let text = String::from_utf8_lossy(&ran.stdout);
    let result = match text.as_ref() {
        "write refused\nrename refused\n" if ran.success => Observation::Pass,
        text if text
            .lines()
            .any(|line| matches!(line, "write succeeded" | "rename succeeded")) =>
        {
            Observation::Reject
        }
        _ => Observation::Missing,
    };
    run.note(
        "read_only_write_and_rename",
        format_args!("{id} {result:?}"),
    )?;
    Ok(result)
}

/// Stops the idle container by immutable ID and checks the engine's stopped inventory.
pub(super) fn stop<R: Run>(run: &mut Trace<R>, id: &str) -> Result<Observation, Failure> {
    run_step(
        run,
        &Step::new("stop installer", ["stop", "--time", "5", id]),
    )?;
    let status = inspect(
        run,
        "inspect stopped installer",
        "container",
        id,
        "{{.State.Status}} {{.State.Running}} {{.State.Restarting}} {{.State.Pid}}",
    )?;
    let observation = match status.trim() {
        "exited false false 0" => {
            let ran = run.run(&Step::new(
                "top stopped installer",
                ["top", id, "-eo", "pid,uid"],
            ))?;
            if ran.success {
                let stdout = String::from_utf8_lossy(&ran.stdout);
                match stdout.trim() {
                    "" => Observation::Pass,
                    text if text.split_ascii_whitespace().eq(["PID", "UID"]) => Observation::Pass,
                    _ => Observation::Reject,
                }
            } else {
                let stderr = ran.stderr.strip_suffix(b"\n").unwrap_or(&ran.stderr);
                let stopped = match run.engine {
                    Engine::Docker => {
                        stderr
                            == format!("Error response from daemon: container {id} is not running")
                                .as_bytes()
                    }
                    Engine::Podman => {
                        stderr == b"Error: top can only be used on running containers"
                    }
                };
                if stopped {
                    Observation::Pass
                } else {
                    Observation::Missing
                }
            }
        }
        _ if status.split_ascii_whitespace().nth(1) == Some("true") => Observation::Reject,
        _ => Observation::Missing,
    };
    if status.trim() == "exited false false 0" {
        run.note(
            "stopped_state",
            format_args!("{id} exited false false 0 top={observation:?}"),
        )?;
    }
    Ok(observation)
}

struct Candidate<'a> {
    prepared: &'a Prepared,
    arch: Arch,
    handoff: &'a Path,
    network: &'a str,
    listener: Option<&'a Listener>,
}

impl Candidate<'_> {
    fn launch<R: Run>(
        &self,
        run: &mut Trace<R>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
        case: &str,
        network: &str,
    ) -> Result<String, Failure> {
        let name = format!("ironafs-cell-{}-{case}", dir.id);
        state.record(dir, Object::Container(name.clone()))?;
        let mount = format!(
            "type=bind,source={},target={INPUT},readonly,bind-propagation=rprivate",
            self.handoff.display()
        );
        let network_arg = format!("--network={network}");
        let started = run_step(
            run,
            &Step::new(
                "launch installer",
                [
                    "run",
                    "-d",
                    "--name",
                    &name,
                    "--pull=never",
                    "--restart=no",
                    &network_arg,
                    "--mount",
                    &mount,
                    "--cap-drop=ALL",
                    "--cap-add=CHOWN",
                    "--cap-add=DAC_OVERRIDE",
                    "--cap-add=FOWNER",
                    "--cap-add=FSETID",
                    "--cap-add=SETGID",
                    "--cap-add=SETUID",
                    "--security-opt=no-new-privileges",
                    &self.prepared.base.id,
                    "sleep",
                    "infinity",
                ],
            ),
        )?;
        object_id(&started)
            .map(str::to_owned)
            .ok_or_else(|| missing("installer id"))
    }

    fn install<R: Run>(
        &self,
        run: &mut Trace<R>,
        id: &str,
        case: &str,
        namespace: &str,
    ) -> Result<(bool, Probe), Failure> {
        let clean = case == "clean";
        let ordinary: Vec<_> = self.prepared.packages.iter().collect();
        let mut all = ordinary.clone();
        all.push(&self.prepared.probe);
        let mount_result = mount_check(run, id, self.handoff, &all)?;
        run.observe("handoff_enforcement", mount_result)?;
        if mount_result != Observation::Pass {
            return Err(missing("handoff enforcement"));
        }
        let policy = run_step(
            run,
            &exec(id, "prepare fresh installer", &["sh", "-c", PREP]),
        )?;
        if policy.trim() != "101" {
            return Err(missing("service start suppression"));
        }
        run.note("service_policy_exit", format_args!("{case} 101"))?;
        let denied = run_step(
            run,
            &exec(
                id,
                "probe service start through invoke-rc.d",
                &["sh", "-c", SERVICE_PROBE],
            ),
        )?;
        let Some((status, initd @ ("created" | "present"))) = denied.trim().split_once('\n') else {
            return Err(missing("service start probe output"));
        };
        run.note("service_probe_initd", format_args!("{case} {initd}"))?;
        if status != "101" {
            return Err(missing("service start request was not denied by policy"));
        }
        run.note(
            "service_start_request",
            format_args!("{case} invoke-rc.d exit=101"),
        )?;
        for package in &all {
            package.verify(run, id)?;
        }

        let mut dpkg = exec(id, "install checked archives", &[]);
        if !clean {
            let listener = self
                .listener
                .ok_or_else(|| missing("listener unavailable"))?;
            dpkg.args.extend(
                [
                    format!("CELL_PROBE_ID={case}"),
                    format!("CELL_PROBE_ADDRESS={}", listener.address),
                    format!("CELL_PROBE_PORT={PORT}"),
                ]
                .into_iter()
                .map(OsString::from),
            );
        }
        dpkg.args.extend(["dpkg", "-i", "--"].map(OsString::from));
        let selected = if clean { &ordinary } else { &all };
        dpkg.args.extend(
            selected
                .iter()
                .map(|package| OsString::from(format!("{INPUT}/{}", package.name))),
        );
        let ran = run.run(&dpkg)?;
        let probe = script_probe(run, &ran, case, namespace)?;
        if case == "isolated" && probe == Probe::Connected {
            run.observe("isolated_script_egress", Observation::Reject)?;
        }
        if !ran.success {
            run.observe(
                "package_install",
                if clean {
                    Observation::Reject
                } else {
                    Observation::Missing
                },
            )?;
            return Ok((false, Probe::Missing));
        }
        run.note("package_install", format_args!("{case} successful"))?;
        Ok((true, probe))
    }

    fn case<R: Run>(
        &self,
        run: &mut Trace<R>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
        case: &str,
    ) -> Result<Probe, Failure> {
        let clean = case == "clean";
        let isolated = clean || case == "isolated";
        let network = if isolated { "none" } else { self.network };
        let started = self.launch(run, dir, state, case, network)?;
        let id = started.as_str();
        if clean {
            identity::note_launch(run, "installer", id, Some(&self.prepared.base.id))?;
        }
        let attach = inspect(
            run,
            "inspect installer launch",
            "container",
            id,
            concat!(
                "{{.HostConfig.NetworkMode}} {{.HostConfig.RestartPolicy.Name}} {{.State.Pid}} ",
                "{{range $name, $value := .NetworkSettings.Networks}}{{$name}} {{end}}",
            ),
        )?;
        let fields: Vec<_> = attach.split_ascii_whitespace().collect();
        let [mode, "no", pid, networks @ ..] = fields.as_slice() else {
            return Err(missing("installer launch state"));
        };
        if mode != &network
            || !pid.parse::<u32>().is_ok_and(|pid| pid > 0)
            || (isolated && !(networks.is_empty() || *networks == ["none"]))
            || (!isolated && *networks != [network])
        {
            return Err(missing("installer initial attachment"));
        }
        run.note(
            "installer_attachment",
            format_args!("{case} {id} {mode} {networks:?} restart=no"),
        )?;
        top(run, id, pid)?;
        let initial = network_view(run, id, case, "initial")?;
        if isolated && !initial.loopback_only {
            run.observe("isolated_network_enforcement", Observation::Reject)?;
            return Err(missing("networkless initial namespace"));
        }
        let (installed, probe) = self.install(run, id, case, &initial.namespace)?;
        if !installed {
            return Ok(Probe::Missing);
        }
        let final_view = network_view(run, id, case, "final")?;
        let final_mode = inspect(
            run,
            "inspect installer final attachment",
            "container",
            id,
            "{{.HostConfig.NetworkMode}} {{range $name, $value := .NetworkSettings.Networks}}{{$name}} {{end}}",
        )?;
        if isolated && !final_view.loopback_only {
            run.observe("isolated_network_enforcement", Observation::Reject)?;
            return Err(missing("networkless final namespace"));
        }
        if initial.namespace != final_view.namespace
            || final_mode
                .split_ascii_whitespace()
                .ne(std::iter::once(*mode).chain(networks.iter().copied()))
        {
            return Err(missing("installer final attachment or namespace"));
        }
        top(run, id, pid)?;
        let stopped = stop(run, id)?;
        run.observe("stopped_installer", stopped)?;
        if clean && stopped == Observation::Pass {
            let result = readback::measure(
                run,
                dir,
                state,
                &self.prepared.base,
                id,
                self.arch,
                &self.prepared.definition,
            );
            run.result("clean_readback", result)?;
        }
        Ok(probe)
    }
}

fn script_probe<R: Run>(
    run: &mut Trace<R>,
    ran: &Ran,
    case: &str,
    expected_ns: &str,
) -> Result<Probe, Failure> {
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let mut probes = stdout.lines().filter(|line| line.starts_with("probe "));
    let Some(line) = probes.next() else {
        return Ok(Probe::Missing);
    };
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    match fields.as_slice() {
        [
            "probe",
            marker,
            result @ ("connected" | "refused"),
            ns,
            pid,
            parent,
            "dpkg",
            parent_ns,
        ] if *marker == case
            && *ns == expected_ns
            && ns == parent_ns
            && probes.next().is_none()
            && [pid, parent]
                .iter()
                .all(|pid| pid.parse::<u32>().is_ok_and(|pid| pid > 1)) =>
        {
            run.note("script_connection", line)?;
            Ok(if *result == "connected" {
                Probe::Connected
            } else {
                Probe::Refused
            })
        }
        _ => Ok(Probe::Missing),
    }
}

const DETACH: &str = r#"set -eu
setsid sleep 30 </dev/null >/dev/null 2>&1 &
pid=$!
for i in 1 2 3 4 5 6 7 8 9 10; do
    if test -r "/proc/$pid/stat" && awk -v pid="$pid" \
        '$2 == "(sleep)" && $1 == pid && $5 == pid && $6 == pid {
             print $1, $4, $5, $6; found=1
         }
         END {if (!found) exit 1}' "/proc/$pid/stat"; then
        exit 0
    fi
    sleep .05
done
exit 1
"#;

fn detached_shutdown<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    installer: &Candidate<'_>,
) -> Result<Observation, Failure> {
    let id = installer.launch(run, dir, state, "shutdown-canary", "none")?;
    let view = network_view(run, &id, "shutdown-canary", "initial")?;
    let pid_mode = inspect(
        run,
        "inspect canary pid namespace",
        "container",
        &id,
        "{{.HostConfig.PidMode}}",
    )?;
    if !view.loopback_only || !matches!(pid_mode.trim(), "" | "private") {
        return Err(missing("private canary process namespace"));
    }
    let process = run_step(
        run,
        &exec(&id, "start detached process canary", &["sh", "-c", DETACH]),
    )?;
    let fields: Vec<_> = process.split_ascii_whitespace().collect();
    let [pid, parent, group, session] = fields.as_slice() else {
        return Err(missing("detached process observation"));
    };
    if !pid.parse::<u32>().is_ok_and(|pid| pid > 1)
        || pid != group
        || pid != session
        || !parent.parse::<u32>().is_ok_and(|p| p > 1)
    {
        return Err(missing("detached process identity"));
    }
    let reparented = run_step(
        run,
        &exec(
            &id,
            "confirm detached process before stop",
            &[
                "sh",
                "-c",
                "awk '$2 == \"(sleep)\" {print $1, $4, $5, $6}' \"/proc/$1/stat\"",
                "sh",
                pid,
            ],
        ),
    )?;
    if !reparented
        .split_ascii_whitespace()
        .eq([*pid, "1", *group, *session])
    {
        return Err(missing("detached process no longer present"));
    }
    let processes = run_step(
        run,
        &Step::new(
            "inspect canary process inventory",
            ["top", &id, "-eo", "pid,uid"],
        ),
    )?;
    let rows: Vec<_> = processes.split_ascii_whitespace().collect();
    let ["PID", "UID", first, "0", second, "0"] = rows.as_slice() else {
        return Err(missing("canary process inventory"));
    };
    if first == second
        || ![*first, *second]
            .iter()
            .all(|pid| pid.parse::<u32>().is_ok_and(|p| p > 0))
    {
        return Err(missing("canary process identity"));
    }
    run.note(
        "canary_engine_processes",
        format_args!("{id} host_pids={first},{second} host_uid=0"),
    )?;
    run.note(
        "detached_process",
        format_args!("{id} pid={pid} launcher_parent={parent} group={group} session={session}"),
    )?;
    stop(run, &id)
}

fn paired<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    installer: &Candidate<'_>,
    listener: &Listener,
) -> Result<Observation, Failure> {
    let mut probe = [Probe::Missing; 3];
    for (case, observation) in MARKERS.into_iter().zip(&mut probe) {
        match installer.case(run, dir, state, case) {
            Ok(result) => *observation = result,
            Err(failure) => {
                run.note("missing", failure_kind(&failure))?;
                run.observe("installer_case", Observation::Missing)?;
            }
        }
    }
    let (result, markers) = probe_receipts(run, &listener.id, &listener.namespace, probe)?;
    for marker in markers {
        run.note("listener_receipt", marker)?;
    }
    let continuity = Listener::state(run, &listener.id).is_ok_and(|end| end == listener.start);
    run.note("listener_continuity", continuity)?;
    Ok(if continuity || result == Observation::Reject {
        result
    } else {
        Observation::Missing
    })
}

pub(super) fn measure<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    prepared: &Prepared,
    arch: Arch,
    handoff: &Path,
) -> Result<(), Failure> {
    let network = format!("ironafs-cell-{}-probe-net", dir.id);
    let listener = Listener::start(run, dir, state, &prepared.base.id, &network);
    let installer = Candidate {
        prepared,
        arch,
        handoff,
        network: &network,
        listener: listener.as_ref().ok(),
    };
    let controls = listener
        .as_ref()
        .map_err(|failure| missing(failure_kind(failure)))
        .and_then(|listener| paired(run, dir, state, &installer, listener));
    run.result("paired_controls", controls)?;
    if let Err(failure) = installer.case(run, dir, state, "clean") {
        run.result("clean_install_case", Err(failure))?;
    }
    let detached = detached_shutdown(run, dir, state, &installer);
    run.result("detached_process_shutdown", detached)?;
    Ok(())
}
