// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! APT update capacity probes using local synthetic package indexes.

use super::*;

const LIMITS: &str = r#"awk -v path="$1" '$5 == path {print $3, $6, $(NF-2), $NF}' /proc/self/mountinfo
stat -f -c '%S %b %c' "$1"
"#;

pub(super) fn rooted_limits() -> String {
    format!("{LIMITS}stat -c '%u %g %a' \"$1\"\n")
}

// Two indexes are individually below the file ceiling. copy: forces real list writes
// even though the fixture repositories are local to this networkless container.
const APT_FIXTURE: &str = r#"set -eu
work=$1
rows=$2
pressure=$3
count=${4:-2}
mkdir -p "$work"/lists "$work"/archives "$work"/tmp "$work"/log
mkdir -p /run/ironafs-quota/a /run/ironafs-quota/b
fixture=/run/ironafs-quota
for repo in a $(if [ "$count" = 2 ]; then printf b; fi); do
    awk -v rows="$rows" -v repo="$repo" 'BEGIN {
        for (n=0; n<rows; n++) {
            printf "Package: measure-%s-%04d\nVersion: 1\nArchitecture: all\nFilename: pool/unused.deb\nSize: 1\nDescription: local aggregate quota measurement fixture %04d\n\n", repo, n, n
        }
    }' > "$fixture/$repo/Packages"
    test "$(stat -c %s "$fixture/$repo/Packages")" -lt 131072
    printf 'deb [trusted=yes] copy:%s/%s ./\n' "$fixture" "$repo"
done > "$work/sources.list"
wc -c < "$fixture/a/Packages"
if [ "$count" = 2 ]; then wc -c < "$fixture/b/Packages"; else printf '0\n'; fi
: > "$work/auth.conf"
: > "$work/extended_states"
mkdir "$work/conf.d" "$work/empty" "$work/pressure"
cat > "$work/apt.conf" <<CONF
Dir::Etc "$work";
Dir::Etc::main "/dev/null";
Dir::Etc::parts "$work/conf.d";
Dir::Etc::sourcelist "$work/sources.list";
Dir::Etc::sourceparts "$work/empty";
Dir::Etc::netrc "$work/auth.conf";
Dir::Etc::netrcparts "$work/empty";
Dir::State "$work";
Dir::State::status "/var/lib/dpkg/status";
Dir::State::lists "$work/lists";
Dir::State::extended_states "$work/extended_states";
Dir::Cache "$work";
Dir::Cache::archives "$work/archives";
Dir::Cache::pkgcache "";
Dir::Cache::srcpkgcache "";
Dir::Log "$work/log";
Acquire::Retries "0";
Acquire::Languages "none";
Acquire::GzipIndexes "false";
Acquire::PDiffs "false";
APT::Update::Error-Mode "any";
CONF
case "$pressure" in
bytes)
    dd if=/dev/zero of="$work/pressure/first" bs=4096 count=20 status=none
    if error=$(dd if=/dev/zero of="$work/pressure/second" bs=4096 count=20 status=none 2>&1); then
        printf 'boundary=fail-open\n'
        exit 1
    fi
    case "$error" in *'No space left on device'*) ;; *) exit 1;; esac
    test "$(stat -f -c %f "$work")" = 0
    test "$(stat -f -c %d "$work")" -gt 0
    rm "$work/pressure/first" "$work/pressure/second"
    printf 'boundary=bytes\n'
    ;;
inodes)
    i=0
    mkdir "$work/lists/partial" "$work/lists/auxfiles"
    touch "$work/lists/lock"
    while [ "$i" -lt 128 ] && [ "$(stat -f -c %d "$work")" -gt 1 ]; do
        touch "$work/pressure/$i"
        i=$((i+1))
    done
    touch "$work/pressure/last"
    if error=$(touch "$work/pressure/refused" 2>&1); then
        printf 'boundary=fail-open\n'
        exit 1
    fi
    case "$error" in *'No space left on device'*) ;; *) exit 1;; esac
    test "$(stat -f -c %d "$work")" = 0
    test "$(stat -f -c %f "$work")" -gt 0
    rm "$work/pressure/last"
    printf 'boundary=inodes\n'
    ;;
none) printf 'boundary=none\n';;
esac
ambient() {
    find / -xdev -path "$work" -prune -o -printf '%p %y %s %T@\n' | sort | sha256sum
}
before=$(ambient)
status=0
export TMPDIR="$work/tmp"
export APT_CONFIG="$work/apt.conf"
prlimit --fsize=131072 apt-get update >&2 || status=$?
printf 'apt=%s\n' "$status"
if [ "$before" = "$(ambient)" ]; then printf 'spill=no\n'; else printf 'spill=yes\n'; fi
stat -f -c 'free_blocks=%f free_inodes=%d' "$work"
exit "$status"
"#;

struct Mount<'a> {
    device: &'a str,
    flags: &'a str,
    options: &'a str,
    block_size: &'a str,
    capacity: Option<u64>,
    inodes: Option<u32>,
    root: Option<[&'a str; 3]>,
}

fn read_mount(text: &str) -> Result<Mount<'_>, &'static str> {
    let fields: Vec<_> = text.split_ascii_whitespace().collect();
    let [
        device,
        flags,
        "tmpfs",
        options,
        block_size,
        blocks,
        inodes,
        root @ ..,
    ] = fields.as_slice()
    else {
        return Err("malformed");
    };
    let capacity = block_size
        .parse::<u64>()
        .ok()
        .zip(blocks.parse::<u64>().ok())
        .and_then(|(size, blocks)| size.checked_mul(blocks));
    if !device
        .split_once(':')
        .is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())
        || !flags.split(',').any(|flag| flag == "rw")
        || options.split(',').any(|flag| {
            !flag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"=_-".contains(&b))
        })
    {
        return Err("malformed");
    }
    Ok(Mount {
        device,
        flags,
        options,
        block_size,
        capacity,
        inodes: inodes.parse().ok(),
        root: match root {
            [uid, gid, mode] => Some([uid, gid, mode]),
            _ => None,
        },
    })
}

pub(super) fn mount_fields(text: &str, kib: u32, inodes: u32) -> Result<String, &'static str> {
    let mount = read_mount(text)?;
    if mount.capacity != Some(u64::from(kib) * 1024)
        || mount.inodes != Some(inodes)
        || mount.root != Some(["0", "0", "755"])
        || ["nosuid", "nodev", "noexec"]
            .iter()
            .any(|expected| !mount.flags.split(',').any(|flag| flag == *expected))
    {
        return Err("malformed");
    }
    let swap = if mount.options.split(',').any(|flag| flag == "noswap") {
        "disabled"
    } else {
        "unverified"
    };
    Ok(format!(
        "device={} options={} block_size={} size_kib={kib} inodes={inodes} uid=0 gid=0 mode=0755 swap={swap}",
        mount.device, mount.options, mount.block_size
    ))
}

fn capacity_mount_arg(kib: u32, inodes: u32) -> String {
    format!("{WORK}:rw,nosuid,nodev,noexec,size={kib}k,nr_inodes={inodes}")
}

pub(super) fn mount_arg(kib: u32, inodes: u32) -> String {
    format!("{},uid=0,gid=0,mode=0755", capacity_mount_arg(kib, inodes))
}

struct Quota {
    case: &'static str,
    kib: u32,
    inodes: u32,
    rows: &'static str,
    pressure: &'static str,
}

impl Quota {
    fn observe<R: Run>(
        &self,
        run: &mut Trace<R>,
        dir: &RunDir,
        state: &mut State<files::Disk>,
        base: &str,
        policy_label: Option<&str>,
    ) -> Result<Observation, Failure> {
        let name = format!("ironafs-cell-{}-quota-{}", dir.id, self.case);
        let (mount, limits) = if policy_label.is_some() {
            (mount_arg(self.kib, self.inodes), rooted_limits())
        } else {
            (capacity_mount_arg(self.kib, self.inodes), LIMITS.to_owned())
        };
        state.record(dir, Object::Container(name.clone()))?;
        run_step(
            run,
            &Step::new(
                "launch quota fixture",
                [
                    "run",
                    "-d",
                    "--name",
                    &name,
                    "--pull=never",
                    "--network=none",
                    "--tmpfs",
                    &mount,
                    base,
                    "sleep",
                    "infinity",
                ],
            ),
        )?;
        let output = run_step(
            run,
            &exec(
                &name,
                "inspect effective tmpfs",
                &["sh", "-c", &limits, "sh", WORK],
            ),
        )?;
        let checked =
            read_mount(&output).map_err(|_| missing("tmpfs mount identity and limits"))?;
        let Mount {
            capacity,
            inodes,
            device,
            options,
            ..
        } = checked;
        run.note("tmpfs_limits", format_args!(
            "{} size_kib={} nr_inodes={} effective_bytes={capacity:?} effective_inodes={inodes:?} device={device} options={options}",
            self.case, self.kib, self.inodes,
        ))?;
        if capacity != Some(u64::from(self.kib) * 1024) || inodes != Some(self.inodes) {
            return Ok(Observation::Reject);
        }

        let count = if let Some(label) = policy_label {
            let mount = mount_fields(&output, self.kib, self.inodes);
            run.note(
                "tmpfs_policy",
                format_args!(
                    "{label} case=one_index {}",
                    super::identity::field_text(mount.as_deref().map_err(|&error| error))
                ),
            )?;
            if mount.is_err() {
                return Ok(Observation::Missing);
            }
            "1"
        } else {
            "2"
        };
        let step = exec(
            &name,
            "measure real apt update",
            &[
                "sh",
                "-c",
                APT_FIXTURE,
                "sh",
                WORK,
                self.rows,
                self.pressure,
                count,
            ],
        );
        let ran = run.run(&step)?;
        let (result, fields) = quota_result(&ran, self.pressure);
        let result = if count == "1" {
            one_index_result(&ran)
        } else {
            result
        };
        if let Some(fields) = fields {
            run.note("tmpfs_update", format_args!("{} {fields}", self.case))?;
        }
        Ok(result)
    }
}

pub(super) fn quota_result(ran: &Ran, boundary: &str) -> (Observation, Option<String>) {
    let Some(code) = ran.code else {
        return (Observation::Missing, None);
    };
    let output = String::from_utf8_lossy(&ran.stdout);
    let mut lines = output.lines();
    let [Some(a), Some(b)] =
        [lines.next(), lines.next()].map(|line| line.and_then(|s| s.trim().parse::<u32>().ok()))
    else {
        return (Observation::Missing, None);
    };
    match lines.next().and_then(|line| line.strip_prefix("boundary=")) {
        Some("fail-open") if boundary != "none" => {
            return (
                Observation::Reject,
                Some(format!("boundary={boundary} write_refused=false")),
            );
        }
        Some(observed) if observed == boundary => {}
        _ => return (Observation::Missing, None),
    }
    let exhausted = boundary != "none";
    let status = lines
        .next()
        .and_then(|line| line.strip_prefix("apt="))
        .and_then(|s| s.parse::<i32>().ok());
    let Some(spill @ ("spill=yes" | "spill=no")) = lines.next() else {
        return (Observation::Missing, None);
    };
    let Some(free) = lines.next() else {
        return (Observation::Missing, None);
    };
    let free_ok = free.split_once(' ').is_some_and(|(blocks, inodes)| {
        [
            blocks.strip_prefix("free_blocks="),
            inodes.strip_prefix("free_inodes="),
        ]
        .into_iter()
        .all(|item| item.is_some_and(|value| value.parse::<u64>().is_ok()))
    });
    if status != Some(code) || a >= 131_072 || b >= 131_072 || !free_ok || lines.next().is_some() {
        return (Observation::Missing, None);
    }
    let enospc = String::from_utf8_lossy(&ran.stderr).contains("No space left on device");
    let observation = match (spill, exhausted, ran.success, enospc) {
        ("spill=yes", ..) | (_, false, true, true) | (_, true, true, _) => Observation::Reject,
        (_, false, true, false) | (_, true, false, true) => Observation::Pass,
        _ => Observation::Missing,
    };
    (
        observation,
        Some(format!(
            "index_bytes={a},{b} apt_exit={code} {spill} {free} boundary={boundary} apt_enospc={enospc} compared=unmounted_rootfs"
        )),
    )
}

pub(super) fn measure<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    base: &str,
) -> Result<Observation, Failure> {
    let cases = [
        Quota {
            case: "proposed",
            kib: 512 * 1024,
            inodes: 8192,
            rows: "12",
            pressure: "none",
        },
        Quota {
            case: "bytes_control",
            kib: 128,
            inodes: 128,
            rows: "12",
            pressure: "none",
        },
        Quota {
            case: "bytes",
            kib: 128,
            inodes: 128,
            rows: "650",
            pressure: "bytes",
        },
        Quota {
            case: "inodes_control",
            kib: 1024,
            inodes: 64,
            rows: "12",
            pressure: "none",
        },
        Quota {
            case: "inodes",
            kib: 1024,
            inodes: 64,
            rows: "12",
            pressure: "inodes",
        },
    ];
    let mut observed = Vec::new();
    for case in cases {
        let result = case.observe(run, dir, state, base, None);
        run.result(case.case, result)?;
        if let Some(value) = run.observations.last() {
            observed.push(*value);
        }
    }
    Ok(match classify(&observed) {
        Decision::Qualify => Observation::Pass,
        Decision::Reject => Observation::Reject,
        Decision::Inconclusive => Observation::Missing,
    })
}
pub(super) fn one_index_result(ran: &Ran) -> Observation {
    if ran.stdout.starts_with(b"96200\n0\n") {
        quota_result(ran, "none").0
    } else {
        Observation::Missing
    }
}

pub(super) fn one_index<R: Run>(
    run: &mut Trace<R>,
    dir: &RunDir,
    state: &mut State<files::Disk>,
    base: &str,
    label: &str,
) -> Result<Observation, Failure> {
    Quota {
        case: "one_index",
        kib: 128,
        inodes: 128,
        rows: "650",
        pressure: "none",
    }
    .observe(run, dir, state, base, Some(label))
}

pub(super) fn file_limit_result(ran: &Ran) -> Observation {
    if !ran.success {
        return Observation::Missing;
    }
    match std::str::from_utf8(&ran.stdout).map(str::trim) {
        Ok("131072 153 131072") => Observation::Pass,
        Ok(row) if row.starts_with("131072 0 ") => Observation::Reject,
        _ => Observation::Missing,
    }
}

pub(super) fn measure_file_limit<R: Run>(
    run: &mut Trace<R>,
    name: &str,
    label: &str,
) -> Result<(), Failure> {
    let step = exec(
        name,
        "measure single file quota ceiling",
        &[
            "sh",
            "-c",
            r#"set -eu
file="$1/tmp/individual-file"
trap 'rm -f -- "$file"' EXIT
dd if=/dev/zero of="$file" bs=131072 count=1 status=none
test "$(stat -c %s "$file")" -eq 131072
status=0
prlimit --fsize=131072 dd if=/dev/zero of="$file" bs=1 count=1 oflag=append conv=notrunc status=none || status=$?
printf '131072 %s %s\n' "$status" "$(stat -c %s "$file")"
"#,
            "sh",
            WORK,
        ],
    );
    let result = run.run(&step);
    let found = result
        .as_ref()
        .map_or(Observation::Missing, file_limit_result);
    let row = result
        .as_ref()
        .ok()
        .and_then(|ran| std::str::from_utf8(&ran.stdout).ok())
        .map(str::trim)
        .filter(|row| {
            let fields: Vec<_> = row.split_ascii_whitespace().collect();
            fields.len() == 3 && fields.iter().all(|field| field.parse::<u64>().is_ok())
        })
        .unwrap_or("missing");
    run.note(
        "tmpfs_boundary",
        format_args!("{label} axis=individual_file limit_status_retained={row:?} result={found:?}"),
    )
}
