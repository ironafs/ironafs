// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! APT update capacity probes using local synthetic package indexes.

use super::*;

const LIMITS: &str = r#"awk -v path="$1" '$5 == path {print $3, $6, $(NF-2), $NF}' /proc/self/mountinfo
stat -f -c '%S %b %c' "$1"
"#;

// Two indexes are individually below the file ceiling. copy: forces real list writes
// even though the fixture repositories are local to this networkless container.
const APT_FIXTURE: &str = r#"set -eu
work=$1
rows=$2
pressure=$3
mkdir -p "$work"/lists "$work"/archives "$work"/tmp "$work"/log
mkdir -p /run/ironafs-quota/a /run/ironafs-quota/b
fixture=/run/ironafs-quota
for repo in a b; do
    awk -v rows="$rows" -v repo="$repo" 'BEGIN {
        for (n=0; n<rows; n++) {
            printf "Package: measure-%s-%04d\nVersion: 1\nArchitecture: all\nFilename: pool/unused.deb\nSize: 1\nDescription: local aggregate quota measurement fixture %04d\n\n", repo, n, n
        }
    }' > "$fixture/$repo/Packages"
    test "$(stat -c %s "$fixture/$repo/Packages")" -lt 131072
    printf 'deb [trusted=yes] copy:%s/%s ./\n' "$fixture" "$repo"
done > "$work/sources.list"
wc -c < "$fixture/a/Packages"
wc -c < "$fixture/b/Packages"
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
    ) -> Result<Observation, Failure> {
        let name = format!("ironafs-cell-{}-quota-{}", dir.id, self.case);
        let mount = format!(
            "{WORK}:rw,nosuid,nodev,noexec,size={}k,nr_inodes={}",
            self.kib, self.inodes
        );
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
                &["sh", "-c", LIMITS, "sh", WORK],
            ),
        )?;
        let fields: Vec<_> = output.split_ascii_whitespace().collect();
        let [device, flags, "tmpfs", options, block_size, blocks, inodes] = fields.as_slice()
        else {
            return Err(missing("tmpfs mount identity and limits"));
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
            return Err(missing("tmpfs mount flags"));
        }
        run.note("tmpfs_limits", format_args!(
            "{} size_kib={} nr_inodes={} effective_bytes={capacity:?} effective_inodes={:?} device={device} options={options}",
            self.case, self.kib, self.inodes, inodes.parse::<u32>().ok(),
        ))?;
        if capacity != Some(u64::from(self.kib) * 1024)
            || inodes.parse::<u32>().ok() != Some(self.inodes)
        {
            return Ok(Observation::Reject);
        }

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
            ],
        );
        let ran = run.run(&step)?;
        let (result, fields) = quota_result(&ran, self.pressure);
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
        let result = case.observe(run, dir, state, base);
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
