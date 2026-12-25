// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for running a command in a workspace, combining a command's
//! result with its teardown's, and the text of the shell scripts the
//! builder runs.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::machine::{Entering, Machine, check, enter};
use super::runtime::tests::{
    FakeRun, SPECIFIED_VARIABLES, SharedRun, args, both, committed, committed_definition, failed,
    never_looked_for, no_such_image, ok, os, passes_alone, script_full_teardown, short_pins,
};
use super::runtime::{Ran, Run};
use super::{
    EngineText, Failure, archive, ca, check_with_environment, dispatch, finish, install,
    pin_command, record, services, smoke_command,
};
use crate::Error;
use crate::args::CellCommand;
use crate::cell::archive::tests::{
    base_image, fixture_definition, script_cold_start, script_trust,
};
use crate::cell::ca::CaError;
use crate::cell::definition::Arch;
use crate::cell::definition::{Definition, parse};
use crate::cell::index::IndexError;
use crate::cell::install::InstallViolation;
use crate::cell::machine::MachineError;
use crate::cell::machine::tests::{BOOT, FakeHost, OTHER_BOOT, boot, checked, machine};
use crate::cell::owned::tests::run_id;
use crate::cell::pin::BindError;
use crate::cell::pin::tests::{AMD64, ARM64, script_pin_on};
use crate::cell::record::tests::{COMMIT, check_out};
use crate::cell::state::{Unknown, down};
use crate::files::Disk;
use crate::files::tests::{Call, Fault, Faults, entries};
use crate::metadata::Workspace;

mod smoke;

fn step_failure(name: &'static str) -> Failure {
    Failure::Step {
        name,
        code: Some(1),
        detail: String::new(),
    }
}

#[test]
fn finish_both_ok_returns_the_value() {
    assert_eq!(finish(Ok(7), Ok(())), Ok(7));
}

#[test]
fn finish_command_failure_is_returned_after_clean_teardown() {
    assert_eq!(
        finish::<()>(Err(step_failure("apt-get update")), Ok(())),
        Err(step_failure("apt-get update"))
    );
}

#[test]
fn finish_teardown_failure_is_reported_after_success() {
    assert_eq!(
        finish(Ok(7), Err(step_failure("remove container"))),
        Err(step_failure("remove container"))
    );
}

#[test]
fn finish_reports_both_failures() {
    assert_eq!(
        finish::<()>(
            Err(step_failure("apt-get update")),
            Err(step_failure("remove container"))
        ),
        Err(Failure::AndTeardown {
            failure: Box::new(step_failure("apt-get update")),
            teardown: Box::new(step_failure("remove container")),
        })
    );
}

#[test]
fn teardown_failure_names_no_command_that_does_not_exist() {
    assert_eq!(
        Failure::Teardown(vec![step_failure("remove container")]).to_string(),
        "teardown left 1 failures; what was not removed stays recorded in the run \
         directory:\n  step remove container failed with exit code 1:\n  | "
    );
}

#[test]
fn deadline_failure_does_not_say_the_step_had_started() {
    assert_eq!(
        Failure::Deadline("pull image").to_string(),
        "the time limit expired at step pull image"
    );
}

#[test]
fn missing_cell_source_is_reported_as_missing() {
    assert_eq!(
        Failure::OtherSources(vec![]).to_string(),
        "the builder lists no apt source, though the cell's own is required at this step"
    );
}

/// Every failure that holds text the engine or a container printed, or a
/// state file holds, holding `text`.
fn failures_with(text: &str) -> Vec<Failure> {
    let (step, text) = ("probe", text.to_owned());
    vec![
        Failure::Step {
            name: step,
            code: Some(1),
            detail: text.clone(),
        },
        Failure::AptReported {
            step,
            line: text.clone(),
        },
        Failure::OtherSources(vec![text.clone()]),
        Failure::AptConfig(text.clone()),
        Failure::NotRegular(vec![text.clone()]),
        Failure::Ca(CaError::Staged {
            files: vec![text.clone()],
        }),
        Failure::Index(IndexError::WrongSuite {
            expected: "trixie".to_owned(),
            found: Some(text.clone()),
        }),
        Failure::Bind(BindError::NoRecord { file: text.clone() }),
        Failure::Stderr {
            step,
            line: text.clone(),
        },
        Failure::WrongPlatform {
            image: "base".to_owned(),
            wanted: "linux/amd64".to_owned(),
            found: text.clone(),
        },
        Failure::OwnerUnknown(text.clone()),
        Failure::NotStopped(text.clone()),
        Failure::Machine(MachineError::NotDocker(text.clone())),
        Failure::Io {
            operation: "read",
            path: PathBuf::from("file"),
            error: text.clone(),
        },
        Failure::Io {
            operation: "read",
            path: PathBuf::from(&text),
            error: "denied".to_owned(),
        },
        Failure::Install(vec![InstallViolation::LeftBehind { path: text }]),
    ]
}

#[test]
fn failures_show_no_control_character_a_step_printed() {
    // Terminal controls, a C1 control, and every bidirectional control.
    let hostile = "\u{1b}[31m\r\u{7}\u{8}\u{7f}\u{9b}\u{61c}\u{200e}\u{200f}\u{202a}\u{202b}\
                   \u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}";
    for failure in failures_with(hostile) {
        let shown = failure.to_string();

        for control in hostile.chars().filter(|ch| !ch.is_ascii_graphic()) {
            assert!(!shown.contains(control), "{control:?} in {shown:?}");
        }
        assert!(shown.contains(r"\u{1b}[31m\r"), "{shown}");
        assert!(shown.contains(r"\u{202e}"), "{shown}");
    }
}

/// The two forms of a line that a hosted runner takes for a command.
#[test]
fn engine_text_holds_no_command_to_the_runner() {
    for (text, shown) in [
        ("::error::x", r"\u{3a}:error::x"),
        ("  ::add-mask::x", r"  \u{3a}:add-mask::x"),
        ("\t::x", r"\t\u{3a}:x"),
        ("##[error]x", r"##\u{5b}error]x"),
        ("a ###[group]b ##[c]", r"a ###\u{5b}group]b ##\u{5b}c]"),
        // Neither form.
        ("Acquire::http::Proxy", "Acquire::http::Proxy"),
        (":a [b] #[c] ##", ":a [b] #[c] ##"),
    ] {
        assert_eq!(EngineText(text).to_string(), shown);
    }

    let path = "::stop-commands::x ##[error]y";
    let left = InstallViolation::LeftBehind {
        path: path.to_owned(),
    };
    let left = Failure::Install(vec![left]).to_string();
    let shown = "\n  \\u{3a}:stop-commands::x ##\\u{5b}error]y";
    assert!(left.contains(shown), "{left}");
    assert_eq!(
        Failure::RunDirInUse(PathBuf::from(format!("a\n{path}"))).to_string(),
        r"the run directory a\n::stop-commands::x ##\u{5b}error]y is in use"
    );
}

#[test]
fn failures_cut_long_text_a_step_printed_and_say_so() {
    // Two bytes a character, so a cut may not fall inside one.
    let long = "\u{e9}".repeat(1 << 20);
    for failure in failures_with(&long) {
        let shown = failure.to_string();

        assert!(shown.len() < 5000, "{} bytes", shown.len());
        assert!(shown.contains(" (cut: the first 409"), "{shown}");
        assert!(shown.contains(" of 2097"), "{shown}");
    }
}

#[test]
fn failed_step_keeps_the_lines_and_quotes_of_its_error_output() {
    let failure = Failure::Step {
        name: "apt-get update",
        code: Some(100),
        detail: "E: couldn't fetch \"a\\b\"\nE: caf\u{e9}".to_owned(),
    };

    assert_eq!(
        failure.to_string(),
        "step apt-get update failed with exit code 100:\n  | E: couldn't fetch \"a\\b\"\n  | E: caf\u{e9}"
    );
}

#[test]
fn install_failure_lists_20_violations_and_says_how_many_there_were() {
    let shown = |count: usize| {
        let violations = (0..count).map(|index| InstallViolation::NotInstalled {
            package: format!("p{index}"),
        });
        Failure::Install(violations.collect()).to_string()
    };

    let all = shown(20);
    assert_eq!(all.lines().count(), 21);
    assert!(all.ends_with("\n  p19 is not installed"), "{all}");
    let cut = shown(25);
    assert!(cut.contains(" in 25 ways:\n"), "{cut}");
    assert!(
        cut.ends_with("\n  p19 is not installed\n  and 5 more"),
        "{cut}"
    );
}

#[test]
fn builder_scripts_keep_their_reviewed_text_byte_for_byte() {
    // Every shell script the cell's modules hold, each beside its text
    // written out in full: an independent copy, never built from the
    // constants and fragments the script is built from, so a change to a
    // shared fragment that changes any script's text fails here.
    for (name, script, reviewed) in [
        (
            "ca::FETCH",
            ca::FETCH,
            r#"set -eu
host=$1
url=$2
sha256=$3
size=$4
rm -rf /var/cache/ironafs-cell-ca
mkdir /var/cache/ironafs-cell-ca
chown _apt /var/cache/ironafs-cell-ca
prlimit --fsize="$size" /usr/lib/apt/apt-helper \
    -o "Acquire::https::$host::Verify-Peer=false" \
    -o "Acquire::https::$host::Verify-Host=false" \
    download-file "$url" /var/cache/ironafs-cell-ca/ca.deb "SHA256:$sha256"
"#,
        ),
        (
            "ca::LIST",
            ca::LIST,
            r"set -eu
set -o pipefail
dpkg-deb --fsys-tarfile /run/ironafs-cell-ca/ca.deb | tar -t --quoting-style=escape -f -
",
        ),
        (
            "ca::BUILD",
            ca::BUILD,
            r#"set -eu
set -o pipefail
umask 022
rm -rf /run/ironafs-cell-trust
mkdir -m 0755 /run/ironafs-cell-trust
for member in "$@"; do
    dpkg-deb --fsys-tarfile /run/ironafs-cell-ca/ca.deb |
        tar -x -O -f - -- "./usr/share/ca-certificates/$member"
done > /run/ironafs-cell-trust/ca.pem
chmod 0644 /run/ironafs-cell-trust/ca.pem
"#,
        ),
        (
            "install::DOWNLOAD",
            install::DOWNLOAD,
            r#"set -eu
limit=$1
shift
rm -rf /var/cache/cell
mkdir /var/cache/cell
chown _apt /var/cache/cell
cd /var/cache/cell
prlimit --fsize="$limit" apt-get download "$@"
"#,
        ),
        (
            "install::INSTALL",
            install::INSTALL,
            r#"set -eu
dpkg -i -- "$@"
rm -rf /run/ironafs-cell-packages
"#,
        ),
        (
            "install::REMOVE_SOURCES",
            install::REMOVE_SOURCES,
            r#"lists=/var/lib/apt/lists
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    rm -rf -- "$path"
done
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "install::LEFT_BEHIND",
            install::LEFT_BEHIND,
            r#"lists=/var/lib/apt/lists
set -eu
for path in "$@" "$lists"/* "$lists"/.[!.]* "$lists"/..?*; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "archive::WRITE_SOURCES",
            archive::WRITE_SOURCES,
            r"set -eu
rm -rf /etc/apt/sources.list /etc/apt/sources.list.d
mkdir /etc/apt/sources.list.d
cat > /etc/apt/sources.list.d/cell.sources
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 0755 /usr/sbin/policy-rc.d
",
        ),
        (
            "archive::LIST_SOURCES",
            archive::LIST_SOURCES,
            r#"etc=/etc/apt
set -eu
cd -- "$etc"
if [ -e sources.list ] || [ -L sources.list ]; then echo sources.list; fi
if [ -e sources.list.d ] || [ -L sources.list.d ]; then ls -A sources.list.d/; fi
"#,
        ),
        (
            "archive::STAGE",
            archive::STAGE,
            r#"set -eu
from=$1
to=$2
for dir in "$from" "$(dirname -- "$to")"; do
    while [ "$dir" != / ]; do
        if [ -L "$dir" ]; then
            printf '%s\n' "$dir"
            exit 0
        fi
        dir=$(dirname -- "$dir")
    done
done
if [ ! -d "$from" ]; then
    printf '%s\n' "$from"
    exit 0
fi
rm -rf -- "$to"
mkdir -m 0700 -- "$to"
refused=0
for path in "$from"/* "$from"/.[!.]* "$from"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    if [ -L "$path" ] || [ ! -f "$path" ]; then
        printf '%s\n' "$path"
        refused=1
    fi
done
[ "$refused" -eq 0 ] || exit 0
for path in "$from"/* "$from"/.[!.]* "$from"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    cp -P -- "$path" "$to"/
done
for path in "$to"/* "$to"/.[!.]* "$to"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    if [ -L "$path" ] || [ ! -f "$path" ]; then
        printf '%s\n' "$path"
    fi
done
"#,
        ),
        (
            "archive::LIST_STAGED",
            archive::LIST_STAGED,
            r#"set -eu
dir=$1
set --
for path in "$dir"/* "$dir"/.[!.]* "$dir"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    set -- "$@" "$path"
done
"#,
        ),
        (
            "archive::MEASURE",
            archive::MEASURE,
            r#"set -eu
for path in "$@"; do
    size=$(stat -c %s -- "$path")
    printf '%s ' "$size"
    sha256sum -- "$path"
done
"#,
        ),
        (
            "archive::VERIFY",
            archive::VERIFY,
            r#"set -eu
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
prlimit --fsize="$3" sqv --keyring "$1" --message --output "$dir/Release" "$2" >&2
cat -- "$dir/Release"
"#,
        ),
        (
            "archive::READ_INDEX",
            archive::READ_INDEX,
            r#"set -eu
set -- "$1"*
[ "$#" -eq 1 ]
exec /usr/lib/apt/apt-helper cat-file "$1"
"#,
        ),
        (
            "services::NAME_CELL",
            services::NAME_CELL,
            r#"set -eu
mkdir -p /etc/openafs/server
for dir in /etc/openafs /etc/openafs/server; do
    rm -f -- "$dir/ThisCell" "$dir/CellServDB"
    printf '%s\n' "$1" > "$dir/ThisCell"
    printf '>%s\n%s #db\n' "$1" "$2" > "$dir/CellServDB"
done
"#,
        ),
        (
            "services::PARTITION",
            services::PARTITION,
            "mkdir -p /vicepa && touch /vicepa/AlwaysAttach",
        ),
        (
            "services::BOSSERVER",
            services::BOSSERVER,
            r#"exec "$0" -noauth -nofork >/tmp/bosserver.console 2>&1"#,
        ),
        (
            "record::LOGS",
            record::LOGS,
            r#"status=0
for log in /tmp/bosserver.console /var/log/openafs/*; do
    [ -f "$log" ] || continue
    printf 'at most the last 16 KiB of %s:\n' "$log"
    tail -c 16384 -- "$log" || status=1
    printf '\n'
done
exit "$status"
"#,
        ),
    ] {
        assert_eq!(script, reviewed, "{name}");
    }
}

/// A workspace under `scratch` whose root and target directory differ,
/// holding `pins` as its pin file if given.
fn workspace(scratch: &Path, pins: Option<&str>) -> Workspace {
    let root = scratch.join("root");
    let target_dir = scratch.join("target");
    check_out(&root, &format!("{COMMIT}\n"));
    let pin_dir = root.join("crates").join("xtask").join("cell");
    fs::create_dir_all(&pin_dir).unwrap();
    fs::create_dir_all(&target_dir).unwrap();
    if let Some(pins) = pins {
        fs::write(pin_dir.join("pins.txt"), pins).unwrap();
    }
    Workspace {
        root,
        target_dir,
        members: Vec::new(),
        packages: Vec::new(),
    }
}

/// The comment that marks the synthetic pin file.
const SYNTHETIC_NOTE: &str = "# A synthetic workspace's pin file, for the dispatch tests.";

/// A pin file no checkout holds: the short one with the fixture
/// snapshot's release, which the scripted engine verifies, and
/// [`SYNTHETIC_NOTE`] before the cell line.
fn synthetic_pins() -> String {
    let release =
        |definition: &Definition| format!("snapshot-release {}", definition.snapshot.release);
    let text = short_pins();
    let committed_release = release(&committed_definition());
    let cell = "\ncell test.ironafs.invalid ";
    assert_eq!(text.matches(&committed_release).count(), 1);
    assert_eq!(text.matches(cell).count(), 1);
    text.replace(&committed_release, &release(&fixture_definition()))
        .replace(cell, &format!("\n{SYNTHETIC_NOTE}{cell}"))
}

/// Every cell command, for what section 3 of the test cell specification
/// asks of each.
const COMMANDS: [CellCommand; 2] = [CellCommand::Pin, CellCommand::Smoke];

/// An engine that a test never starts.
fn never_started(_: &Entering, _: &Path) -> Result<FakeRun, Failure> {
    panic!("started the engine")
}

/// A workspace that a refused command never reads, so it knows no place to
/// write to.
fn never_read() -> Result<Workspace, Error> {
    panic!("read the workspace")
}

/// What Docker is assumed to answer to check 6's version call.
const DOCKER: &[u8] = b"29.1.3 \"Engine\"\n";

/// An engine on which `cell pin` succeeds for `definition`, and removes
/// everything it made. Its two builders report the boot id `boot`.
fn clean_pin(definition: &Definition, boot: &str) -> FakeRun {
    let mut run = FakeRun::strict();
    run.script("engine version", ok(DOCKER));
    script_pin_on(
        &mut run,
        definition,
        boot,
        ok(AMD64.as_bytes()),
        ok(ARM64.as_bytes()),
    );
    script_full_teardown(&mut run);
    run
}

#[test]
fn dispatch_pin_reads_the_pin_file_under_the_workspace_root() {
    let scratch = crate::fixture::test_dir("cell-dispatch-root").unwrap();
    let pins = synthetic_pins();
    let definition = parse(&pins).unwrap();
    // The checkout's pin file would be refused by the engine scripted
    // here, and lacks the note: only the synthetic file can pass.
    assert_ne!(definition, committed_definition());
    assert!(!committed().contains(SYNTHETIC_NOTE));
    let workspace = workspace(&scratch, Some(&pins));
    let run = clean_pin(&definition, BOOT);
    let target_dir = workspace.target_dir.clone();
    let mut output = Vec::new();

    dispatch(
        CellCommand::Pin,
        || Ok(machine(&scratch)),
        || Ok(workspace),
        |_: &Entering, dir: &Path| {
            assert!(dir.starts_with(&target_dir), "{}", dir.display());
            Ok(run)
        },
        &mut output,
    )
    .unwrap();

    assert_eq!(String::from_utf8(output).unwrap(), pins);
    // Teardown removed everything, so the run directory went too.
    assert_eq!(entries(&target_dir.join("xtask-cell")), ["latest"]);
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn dispatch_pin_reports_a_missing_pin_file_at_the_workspace_root() {
    let scratch = crate::fixture::test_dir("cell-dispatch-missing").unwrap();
    let workspace = workspace(&scratch, None);
    let root = workspace.root.clone();

    let result = dispatch(
        CellCommand::Pin,
        || Ok(machine(&scratch)),
        || Ok(workspace),
        never_started,
        &mut Vec::new(),
    );

    let Err(Error::Cell(Failure::Io {
        operation, path, ..
    })) = result
    else {
        panic!("{result:?}");
    };
    assert_eq!(operation, "read the cell pin file");
    assert_eq!(
        path,
        root.join("crates")
            .join("xtask")
            .join("cell")
            .join("pins.txt")
    );
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn dispatch_refuses_each_engine_variable_before_it_writes_or_looks_for_an_engine() {
    for name in SPECIFIED_VARIABLES {
        let scratch = crate::fixture::test_dir(&format!("cell-dispatch-{name}")).unwrap();
        let host = FakeHost::marked(&scratch);
        let before = entries(&scratch);

        for command in COMMANDS {
            let failure = refusal(command, || {
                check(&host, |other| other == name, never_looked_for)
            });

            assert_eq!(failure, Failure::EngineVariables(vec![name]));
            assert_eq!(
                failure.to_string(),
                format!(
                    "the cell uses docker on the local socket and refuses to run with these set: \
                     {name}"
                )
            );
            assert_eq!(entries(&scratch), before);
        }
        fs::remove_dir_all(&scratch).unwrap();
    }
}

/// The test runs itself again as a process of its own, since only a new
/// process can be given a variable.
#[test]
fn dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing() {
    const CHILD: &str = "IRONAFS_CELL_TEST_CHILD";
    if let Ok(name) = std::env::var(CHILD) {
        let scratch = crate::fixture::test_dir(&format!("cell-environment-{name}")).unwrap();
        let host = FakeHost::marked(&scratch);

        for command in COMMANDS {
            let failure = refusal(command, || check_with_environment(&host));

            let Failure::EngineVariables(set) = failure else {
                panic!("{command:?}: {failure:?}");
            };
            assert_eq!(set, [name.as_str()], "{command:?}");
        }
        fs::remove_dir_all(&scratch).unwrap();
        return;
    }

    let test =
        "cell::tests::dispatch_refuses_each_variable_of_its_own_environment_even_set_to_nothing";
    for name in SPECIFIED_VARIABLES {
        passes_alone(test, |child| {
            for other in SPECIFIED_VARIABLES {
                child.env_remove(other);
            }
            child.env(CHILD, name).env(name, "");
        });
    }
}

/// Runs each command on a marked machine that `change` then changed, and
/// requires it to be refused with `expected` before the engine is started,
/// the workspace read or a file written.
#[track_caller]
fn refused(name: &str, change: impl FnOnce(&mut FakeHost), expected: MachineError) {
    refused_with(name, |host| {
        change(host);
        Failure::Machine(expected)
    });
}

/// As [`refused`], with the failure that `change` returns.
#[track_caller]
fn refused_with(name: &str, change: impl FnOnce(&mut FakeHost) -> Failure) {
    let scratch = crate::fixture::test_dir(&format!("cell-machine-{name}")).unwrap();
    let mut host = FakeHost::marked(&scratch);
    let expected = change(&mut host);

    refused_on(&host, &scratch, &expected);

    fs::remove_dir_all(&scratch).unwrap();
}

/// Runs each command on `host`, and requires it to be refused with
/// `expected` before the engine is started or the workspace read, and to
/// leave in `dir` the names that were there.
#[track_caller]
fn refused_on(host: &FakeHost, dir: &Path, expected: &Failure) {
    let before = entries(dir);
    for command in COMMANDS {
        assert_eq!(&refusal(command, || checked(host)), expected, "{command:?}");
        assert_eq!(entries(dir), before, "{command:?}");
    }
}

/// The failure with which `command` is refused by `machine`, its check of
/// the machine, before it reads the workspace or starts the engine.
#[track_caller]
fn refusal(command: CellCommand, machine: impl FnOnce() -> Result<Machine, Failure>) -> Failure {
    let result = dispatch(command, machine, never_read, never_started, &mut Vec::new());
    match result {
        Err(Error::Cell(failure)) => failure,
        result => panic!("{result:?}"),
    }
}

#[test]
fn dispatch_refuses_a_mark_or_boot_id_it_cannot_open() {
    for (name, path, operation) in [
        ("closed-mark", "/run/ironafs-cell-machine", "open the mark"),
        (
            "closed-boot",
            "/proc/sys/kernel/random/boot_id",
            "open the boot id",
        ),
    ] {
        refused_with(name, |host| {
            Failure::io(operation, Path::new(path))(host.deny(path))
        });
    }
}

/// Only on Unix, where a directory can be opened and not read.
#[cfg(unix)]
#[test]
fn dispatch_refuses_a_mark_or_boot_id_it_cannot_read() {
    for (name, path) in [
        ("unread-mark", "/run/ironafs-cell-machine"),
        ("unread-boot", "/proc/sys/kernel/random/boot_id"),
    ] {
        refused_with(name, |host| {
            Failure::io("read a boot id", Path::new(path))(host.garble(path))
        });
    }
}

#[test]
fn dispatch_refuses_a_machine_without_a_mark() {
    refused("unmarked", FakeHost::unmark, MachineError::NoMark);
}

#[test]
fn dispatch_refuses_a_mark_from_an_earlier_boot() {
    refused(
        "earlier",
        |host| host.ids(OTHER_BOOT, BOOT),
        MachineError::OtherBoot,
    );
}

#[test]
fn dispatch_refuses_a_mark_or_boot_id_that_is_no_uuid() {
    let mark = "/run/ironafs-cell-machine";
    let kernel = "/proc/sys/kernel/random/boot_id";
    let long = BOOT.repeat(2);
    let upper = BOOT.to_uppercase();
    for (name, on_mark, boot, place) in [
        ("mark", "yes\n", BOOT, mark),
        ("empty-mark", "", BOOT, mark),
        ("long-mark", &long, BOOT, mark),
        ("upper-mark", &upper, BOOT, mark),
        ("boot", BOOT, "none\n", kernel),
        ("empty-boot", BOOT, "", kernel),
        ("upper-boot", BOOT, &upper, kernel),
        ("both-empty", "", "", mark),
        ("both-alike", "none\n", "none\n", mark),
    ] {
        refused(
            name,
            |host| host.ids(on_mark, boot),
            MachineError::NotAnId(place),
        );
    }
}

#[test]
fn dispatch_refuses_a_mark_not_owned_by_root() {
    refused(
        "owner",
        |host| host.mark_owner(1000),
        MachineError::NotRoots(1000),
    );
}

#[test]
fn dispatch_refuses_a_mark_its_group_or_others_may_write() {
    for mode in [0o664, 0o646, 0o666, 0o620, 0o602] {
        refused(
            &format!("mode-{mode:o}"),
            |host| host.mark_mode(mode),
            MachineError::Writable(mode),
        );
    }
}

#[test]
fn dispatch_refuses_a_mark_that_is_a_link() {
    let link = "a symbolic link";
    refused(
        "link",
        |host| host.mark_is(link),
        MachineError::NotAFile(link),
    );
}

#[test]
fn dispatch_refuses_a_mark_that_is_not_a_regular_file() {
    let other = "a directory or a special file";
    refused(
        "directory",
        |host| host.mark_is(other),
        MachineError::NotAFile(other),
    );
}

#[test]
fn dispatch_refuses_each_container_file_on_its_own() {
    for (name, file) in [("docker", "/.dockerenv"), ("podman", "/run/.containerenv")] {
        refused(
            name,
            |host| host.plant(file),
            MachineError::InContainer(file),
        );
    }
}

#[test]
fn dispatch_refuses_a_build_for_macos() {
    refused(
        "macos",
        |host| host.system = "macos",
        MachineError::NotLinux("macos"),
    );
}

#[test]
fn dispatch_refuses_a_build_for_windows() {
    refused(
        "windows",
        |host| host.system = "windows",
        MachineError::NotLinux("windows"),
    );
}

#[test]
fn dispatch_pin_on_a_marked_machine_runs_to_its_end() {
    let scratch = crate::fixture::test_dir("cell-machine-marked").unwrap();
    let mut host = FakeHost::marked(&scratch);
    // Not the boot id every other passing test has.
    host.ids(OTHER_BOOT, OTHER_BOOT);
    let pins = synthetic_pins();
    let workspace = workspace(&scratch, Some(&pins));
    let run = clean_pin(&parse(&pins).unwrap(), OTHER_BOOT);
    let mut output = Vec::new();

    dispatch(
        CellCommand::Pin,
        || checked(&host),
        || Ok(workspace),
        |_: &Entering, _: &Path| Ok(run),
        &mut output,
    )
    .unwrap();

    assert_eq!(String::from_utf8(output).unwrap(), pins);
    fs::remove_dir_all(&scratch).unwrap();
}

/// Requires that each command is refused on `host` because another run
/// holds the lock, as [`refused_on`] does. Only on Unix, as its users.
#[cfg(unix)]
#[track_caller]
fn refused_in_use(host: &FakeHost, dir: &Path) {
    refused_on(host, dir, &Failure::Machine(MachineError::InUse));
}

/// Only on Unix: on Windows, where no cell command runs, the lock would
/// also keep the second run from reading the mark.
#[cfg(unix)]
#[test]
fn dispatch_pin_second_run_is_refused_at_once_and_the_first_finishes() {
    let scratch = crate::fixture::test_dir("cell-machine-second").unwrap();
    let host = FakeHost::marked(&scratch);
    let pins = synthetic_pins();
    let workspace = workspace(&scratch, Some(&pins));
    let run = clean_pin(&parse(&pins).unwrap(), BOOT);
    let mut output = Vec::new();

    dispatch(
        CellCommand::Pin,
        || checked(&host),
        || Ok(workspace),
        |_: &Entering, dir: &Path| {
            refused_in_use(&host, dir);
            assert!(host.is_locked("/run/ironafs-cell-machine"));
            assert!(!host.is_locked("/proc/sys/kernel/random/boot_id"));
            Ok(run)
        },
        &mut output,
    )
    .unwrap();

    assert_eq!(String::from_utf8(output).unwrap(), pins);
    // The lock lasts as long as the process.
    refused_in_use(&host, &scratch);
    fs::remove_dir_all(&scratch).unwrap();
}

/// Runs `command` for amd64 in `workspace` on a machine whose files are in
/// `scratch`, with the engine `start` starts and no host tool.
fn run_on<R: Run>(
    command: CellCommand,
    workspace: &Workspace,
    scratch: &Path,
    start: impl FnOnce(&Entering, &Path) -> Result<R, Failure>,
) -> Result<(), Failure> {
    let machine = machine(scratch);
    match command {
        CellCommand::Pin => pin_command(workspace, machine, start, Disk).map(drop),
        CellCommand::Smoke => smoke_command(
            workspace,
            machine,
            start,
            FakeRun::strict(),
            Arch::Amd64,
            || Ok(run_id(0)),
            &mut Vec::new(),
        ),
    }
}

/// Starts `command` on an engine that answers the version call with
/// `answer`, or not in time for `None`, after `sabotage` to the run
/// directory. Requires that no other step runs, and returns the result, the
/// run directory and the scratch directory.
#[track_caller]
fn on_server(
    command: CellCommand,
    answer: Option<Ran>,
    sabotage: fn(&Path),
) -> (Result<(), Failure>, PathBuf, PathBuf) {
    let step = "engine version";
    let run = SharedRun::default();
    *run.0.borrow_mut() = FakeRun::strict();
    match answer {
        Some(answer) => run.0.borrow_mut().script(step, answer),
        None => run.0.borrow_mut().stall(step),
    }

    let name = format!("server-{command:?}");
    let ended = run_after(command, &name, sabotage, Ok(run.clone()));

    assert_eq!(run.0.borrow().names(), [step]);
    assert_eq!(
        run.0.borrow().step(step).args,
        os(&[
            "version",
            "--format",
            "{{.Server.Version}} {{json (index .Server.Components 0).Name}}"
        ])
    );
    ended
}

#[test]
fn every_command_refuses_every_reply_but_the_specified_one_before_any_other_step() {
    let step = "engine version";
    let named = |name: &str| Failure::Machine(MachineError::NotDocker(name.to_owned()));
    let unread = || Failure::UnexpectedOutput { step, line: 1 };
    for (answer, expected) in [
        (
            Some(ok(b"5.4.2 \"Podman Engine\"\n")),
            named(r#""Podman Engine""#),
        ),
        (Some(ok(b"29.1.3 \"\"\n")), named(r#""""#)),
        (Some(ok(b"29.1.3 \n")), named("")),
        (Some(ok(b"29.1.3 Engine\n")), named("Engine")),
        (Some(ok(b"29.1.3 \"engine\"\n")), named(r#""engine""#)),
        (Some(ok(b"29.1.3 \"Engine\\n\"\n")), named(r#""Engine\n""#)),
        (Some(ok(b"29.1.3 \"Engine\" 2\n")), named(r#""Engine" 2"#)),
        (Some(ok(b"29.1.3  \"Engine\"\n")), named(r#" "Engine""#)),
        (Some(ok(b"29.1.3 \"Engine\" \n")), named(r#""Engine" "#)),
        (Some(ok(b"29.1.3 \"Engine\"\n\n")), named("\"Engine\"\n")),
        (Some(ok(b" \"Engine\"\n")), unread()),
        (Some(ok(b"\"Engine\"\n")), unread()),
        (Some(ok("29.1\u{e9} \"Engine\"\n".as_bytes())), unread()),
        (Some(ok(b"29.1\t3 \"Engine\"\n")), unread()),
        (Some(ok(b"29.1.3\x7f \"Engine\"\n")), unread()),
        (Some(ok(b"29.1.3 \"Engine\"\r\n")), named("\"Engine\"\r")),
        (Some(ok(b"29.1.3 \"Engine\"\xff\n")), unread()),
        (Some(ok(b"")), unread()),
        (
            Some(Ran {
                stderr: b"a warning\n".to_vec(),
                ..ok(DOCKER)
            }),
            Failure::Stderr {
                step,
                line: "a warning".to_owned(),
            },
        ),
        (
            Some(Ran {
                stderr: b"\n".to_vec(),
                ..ok(DOCKER)
            }),
            Failure::Stderr {
                step,
                line: String::new(),
            },
        ),
        // A call that fails is refused whatever it printed before, and
        // also if it says nothing.
        (
            Some(Ran {
                stdout: DOCKER.to_vec(),
                ..failed(1, b"")
            }),
            Failure::Step {
                name: step,
                code: Some(1),
                detail: String::new(),
            },
        ),
        (
            Some(Ran {
                stdout: DOCKER.to_vec(),
                ..failed(125, b"no components\n")
            }),
            Failure::Step {
                name: step,
                code: Some(125),
                detail: "no components".to_owned(),
            },
        ),
        (None, Failure::Deadline(step)),
    ] {
        let case = format!("{answer:?}");
        for command in COMMANDS {
            let (result, dir, scratch) = on_server(command, answer.clone(), |_| ());

            assert_eq!(result.as_ref(), Err(&expected), "{command:?}: {case}");
            assert_eq!(
                entries(dir.parent().unwrap()),
                Vec::<String>::new(),
                "{command:?}: {case}"
            );
            fs::remove_dir_all(&scratch).unwrap();
        }
    }
}

#[test]
fn refused_server_keeps_a_failed_removal_beside_it() {
    for command in COMMANDS {
        let answer = Some(ok(b"5.4.2 \"Podman Engine\"\n"));
        let (result, dir, scratch) = on_server(command, answer, put_a_file_in_place_of);

        let error = fs::remove_dir_all(&dir).unwrap_err();
        let refusal = Failure::Machine(MachineError::NotDocker(r#""Podman Engine""#.to_owned()));
        let removal = Failure::io("remove the run directory", &dir)(error);
        assert_eq!(result, Err(both(refusal, removal)), "{command:?}");
        fs::remove_dir_all(&scratch).unwrap();
    }
}

#[test]
fn a_refused_engine_shows_the_expected_answer_and_where_its_own_begins_and_ends() {
    for (found, shown) in [
        ("", r#""""#),
        ("Engine", r#""Engine""#),
        ("\"Engine\"\n`", r#""\"Engine\"\n`""#),
    ] {
        let refusal = Failure::Machine(MachineError::NotDocker(found.to_owned()));

        assert_eq!(
            refusal.to_string(),
            format!(
                r#"the engine is not one the cell may run on: expected "\"Engine\"" after its version, got {shown}"#
            )
        );
    }
}

#[test]
fn enter_returns_the_checked_boot_id_the_engine_version_and_the_run_directory() {
    for (answer, version) in [
        (DOCKER, "29.1.3"),
        // No final newline, and the first and last bytes a version may hold.
        (b"29.1.3 \"Engine\"", "29.1.3"),
        (b"!~ \"Engine\"\n", "!~"),
    ] {
        let scratch = crate::fixture::test_dir("cell-enter").unwrap();
        let mut run = FakeRun::strict();
        run.script("engine version", ok(answer));

        let (guard, _) = enter(machine(&scratch), &scratch, |_: &Entering, _: &Path| {
            Ok(run)
        })
        .unwrap();

        assert_eq!((guard.boot, guard.version.as_str()), (boot(), version));
        assert!(guard.dir.root.is_dir());
        fs::remove_dir_all(&scratch).unwrap();
    }
}

#[test]
fn pin_command_builder_with_another_boot_id_is_removed_before_any_fetch() {
    let step = "builder's boot id";
    let other = MachineError::OtherKernel;
    let no_id = || MachineError::NotAnId("the builder");
    for (name, shown, held, expected) in [
        ("held", OTHER_BOOT, true, other),
        ("pulled", OTHER_BOOT, false, MachineError::OtherKernel),
        ("empty", "", true, no_id()),
        ("malformed", "none\n", true, no_id()),
    ] {
        let scratch = crate::fixture::test_dir(&format!("cell-pin-boot-{name}")).unwrap();
        let pins = synthetic_pins();
        let workspace = workspace(&scratch, Some(&pins));
        let definition = parse(&pins).unwrap();
        let run = SharedRun::default();
        {
            let mut fake = run.0.borrow_mut();
            *fake = FakeRun::strict();
            fake.script("engine version", ok(DOCKER));
            if held {
                fake.script("inspect base image", ok(b"linux/amd64\n"));
                fake.script_ok(&["start builder"]);
            } else {
                script_cold_start(&mut fake);
                fake.script_ok(&["remove image"]);
            }
            fake.script(step, ok(shown.as_bytes()));
            fake.script_ok(&["remove container"]);
        }
        let engine = run.clone();

        let result = pin_command(
            &workspace,
            machine(&scratch),
            |_: &Entering, _: &Path| Ok(engine),
            Disk,
        );

        assert_eq!(result, Err(Failure::Machine(expected)));
        let container = pin_container(&first_run(), "amd64");
        let fake = run.0.borrow();
        // The fake is strict: a step that is not scripted, such as a fetch,
        // would have failed the test.
        assert_eq!(fake.unused(), Vec::<&str>::new());
        assert_eq!(fake.step(step).args, boot_id_of(&container));
        let mut removals = vec![rm(container)];
        // `cell pin` still removes a base image that it pulled.
        if !held {
            removals.push(rmi(base_image(&definition, Arch::Amd64)));
        }
        assert_eq!(fake.removals(), removals);
        assert_eq!(
            entries(&workspace.target_dir.join("xtask-cell")),
            ["latest"]
        );
        fs::remove_dir_all(&scratch).unwrap();
    }
}

/// The failure of an engine that does not start, in the cleanup tests.
fn not_started() -> Failure {
    Failure::EngineNotFound("an engine that does not start")
}

/// Runs `cell pin` in a fresh workspace whose engine does not start: it
/// first does `sabotage` to the run directory. Returns the result, the run
/// directory and the scratch directory holding the workspace.
fn pin_with_failed_start(
    name: &str,
    sabotage: fn(&Path),
) -> (Result<(), Failure>, PathBuf, PathBuf) {
    let engine = Err::<FakeRun, _>(not_started());
    run_after(CellCommand::Pin, name, sabotage, engine)
}

/// Runs `command` in a fresh workspace: its engine's start first does
/// `sabotage` to the run directory, then gives `engine`. Returns the result,
/// the run directory and the scratch directory holding the workspace.
fn run_after<R: Run>(
    command: CellCommand,
    name: &str,
    sabotage: fn(&Path),
    engine: Result<R, Failure>,
) -> (Result<(), Failure>, PathBuf, PathBuf) {
    let scratch = crate::fixture::test_dir(&format!("cell-start-{name}")).unwrap();
    let workspace = workspace(&scratch, Some(&committed()));
    let mut started = None;

    let result = run_on(command, &workspace, &scratch, |_: &Entering, dir: &Path| {
        started = Some(dir.to_path_buf());
        sabotage(dir);
        engine
    });

    (result, started.unwrap(), scratch)
}

/// Puts a file where the run directory `dir` was: removing it as a
/// directory fails.
fn put_a_file_in_place_of(dir: &Path) {
    fs::remove_dir_all(dir).unwrap();
    fs::write(dir, b"not a directory").unwrap();
}

#[test]
fn pin_command_engine_start_failure_with_its_run_directory_gone_reports_only_the_start() {
    let (result, dir, scratch) =
        pin_with_failed_start("gone", |dir| fs::remove_dir_all(dir).unwrap());

    assert_eq!(result, Err(not_started()));
    assert!(!dir.exists());
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn pin_command_engine_start_failure_keeps_a_failed_cleanup_beside_it() {
    let (result, dir, scratch) = pin_with_failed_start("blocked", put_a_file_in_place_of);

    let error = fs::remove_dir_all(&dir).unwrap_err().to_string();
    assert_eq!(
        result,
        Err(Failure::AndTeardown {
            failure: Box::new(not_started()),
            teardown: Box::new(Failure::Io {
                operation: "remove the run directory",
                path: dir.clone(),
                error,
            }),
        })
    );
    fs::remove_dir_all(&scratch).unwrap();
}

/// A `cell pin` run in a fresh workspace on a shared fake engine, whose
/// state writes go through `faults`.
struct PinRun {
    scratch: PathBuf,
    workspace: Workspace,
    definition: Definition,
    pins: String,
    run: SharedRun,
    faults: Faults,
    /// The run's id ([`first_run`]).
    id: String,
}

impl PinRun {
    /// Scripts the amd64 builder in full and, for arm64, the base image's
    /// inspection and the steps in `arm64` after it.
    fn new(name: &str, faults: Faults, arm64: &[&'static str]) -> Self {
        let scratch = crate::fixture::test_dir(&format!("cell-pin-record-{name}")).unwrap();
        let pins = synthetic_pins();
        let definition = parse(&pins).unwrap();
        let workspace = workspace(&scratch, Some(&pins));
        let run = SharedRun::default();
        {
            let mut fake = run.0.borrow_mut();
            *fake = FakeRun::strict();
            fake.script("engine version", ok(DOCKER));
            script_cold_start(&mut fake);
            script_trust(&mut fake, &definition, Arch::Amd64);
            fake.script("apt-get print uris", ok(AMD64.as_bytes()));
            fake.script("inspect base image", no_such_image());
            fake.script_ok(arm64);
        }
        Self {
            scratch,
            workspace,
            definition,
            pins,
            run,
            faults,
            id: first_run(),
        }
    }

    /// A run whose second builder reports another boot id, after `teardown`
    /// scripted its clean-up; with what `teardown` returned.
    fn other_boot_on_arm64<T>(name: &str, teardown: impl FnOnce(&mut FakeRun) -> T) -> (Self, T) {
        let pin = Self::new(name, Faults::new(), &["pull image", "start builder"]);
        let mut fake = pin.run.0.borrow_mut();
        fake.script("builder's boot id", ok(OTHER_BOOT.as_bytes()));
        let scripted = teardown(&mut fake);
        drop(fake);
        (pin, scripted)
    }

    /// The run directory `pin_command` creates.
    fn dir(&self) -> PathBuf {
        self.workspace.target_dir.join("xtask-cell").join(&self.id)
    }

    fn container(&self, arch: &str) -> String {
        pin_container(&self.id, arch)
    }

    fn base(&self, arch: Arch) -> String {
        base_image(&self.definition, arch)
    }

    fn pin(&self) -> Result<String, Failure> {
        let engine = self.run.clone();
        pin_command(
            &self.workspace,
            machine(&self.scratch),
            move |_: &Entering, _: &Path| Ok(engine),
            self.faults.clone(),
        )
    }

    /// The run directories left under the target directory.
    fn runs(&self) -> Vec<String> {
        let mut runs: Vec<String> = fs::read_dir(self.workspace.target_dir.join("xtask-cell"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        runs.sort();
        runs
    }

    /// Requires that teardown removed both builders and then both base
    /// images, the last made first, and the run directory, and that every
    /// scripted step ran.
    #[track_caller]
    fn tore_down_both(&self) {
        self.tried_to_remove_both();
        assert_eq!(self.runs(), ["latest"]);
    }

    /// Requires that teardown tried to remove both builders and then both
    /// base images, the last made first, and that every scripted step ran.
    #[track_caller]
    fn tried_to_remove_both(&self) {
        let fake = self.run.0.borrow();
        assert_eq!(
            fake.removals(),
            [
                rm(self.container("arm64")),
                rm(self.container("amd64")),
                rmi(self.base(Arch::Arm64)),
                rmi(self.base(Arch::Amd64)),
            ]
        );
        assert_eq!(fake.unused(), Vec::<&str>::new());
    }

    /// Requires that the run ended with `first` and, beside it, only the
    /// failed removal `kept`; that its record names only `record`; and that
    /// a later teardown then makes only `removal`, with the step `step`.
    #[track_caller]
    fn left_only(
        &self,
        ended: &Result<String, Failure>,
        (first, kept): (Failure, Failure),
        record: &str,
        (step, removal): (&'static str, Vec<OsString>),
    ) {
        assert_eq!(
            ended,
            &Err(Failure::AndTeardown {
                failure: Box::new(first),
                teardown: Box::new(Failure::Teardown(vec![kept])),
            })
        );
        assert_eq!(
            fs::read_to_string(self.dir().join("state.txt")).unwrap(),
            record
        );
        let mut later = FakeRun::strict();
        later.script_ok(&[step]);
        assert_eq!(
            down(&mut later, &self.workspace.target_dir, Unknown::Keep),
            Ok(Some(self.id.clone()))
        );
        assert_eq!(later.removals(), [removal]);
        assert_eq!(later.names(), [step]);
        assert_eq!(self.runs(), ["latest"]);
    }

    fn unpublished(&self) -> Failure {
        Failure::Io {
            operation: "write the cell state file",
            path: self.dir().join("state.txt"),
            error: "planted staging failure".to_owned(),
        }
    }
}

/// The id of this process's first run in a fresh target directory.
fn first_run() -> String {
    format!("{:x}-0", std::process::id())
}

/// The name of the builder that the `cell pin` run `id` makes for `arch`.
fn pin_container(id: &str, arch: &str) -> String {
    format!("ironafs-cell-{id}-pin-{arch}")
}

/// The arguments that ask the builder `container` for its boot id.
fn boot_id_of(container: &str) -> Vec<OsString> {
    os(&["exec", container, "cat", "/proc/sys/kernel/random/boot_id"])
}

fn rm(name: String) -> Vec<OsString> {
    vec!["rm".into(), "-f".into(), name.into()]
}

fn rmi(name: String) -> Vec<OsString> {
    vec!["rmi".into(), name.into()]
}

#[test]
fn pin_command_second_builder_with_another_boot_id_is_removed_before_any_fetch_in_it() {
    let (pin, ()) = PinRun::other_boot_on_arm64("boot-arm64", script_full_teardown);

    let result = pin.pin();

    assert_eq!(result, Err(Failure::Machine(MachineError::OtherKernel)));
    let run = pin.run.0.borrow();
    let asked = run
        .steps
        .iter()
        .filter(|step| step.name == "builder's boot id");
    assert_eq!(
        args(asked),
        ["amd64", "arm64"].map(|arch| boot_id_of(&pin.container(arch)))
    );
    drop(run);
    // The fake is strict: a fetch in the second builder is not scripted.
    pin.tore_down_both();
    fs::remove_dir_all(&pin.scratch).unwrap();
}

#[test]
fn pin_command_builder_with_another_boot_id_that_cannot_be_removed_is_kept_on_record() {
    let (pin, kept) = PinRun::other_boot_on_arm64("boot-kept", |fake| {
        // The second builder, made last, is removed first.
        let kept = fake.script_failure("remove container", "Error: device busy");
        fake.script_ok(&["remove container", "remove image", "remove image"]);
        kept
    });

    let ended = pin.pin();

    pin.tried_to_remove_both();
    let arm64 = pin.container("arm64");
    pin.left_only(
        &ended,
        (Failure::Machine(MachineError::OtherKernel), kept),
        &format!("container {arm64}\n"),
        ("remove container", rm(arm64.clone())),
    );
    fs::remove_dir_all(&pin.scratch).unwrap();
}

#[test]
fn another_boot_id_is_reported_without_saying_where_the_engine_runs() {
    assert_eq!(
        Failure::Machine(MachineError::OtherKernel).to_string(),
        "the builder reports another boot id than this machine, so it cannot be shown to run on \
         this machine"
    );
}

#[test]
fn pin_command_unpublished_arm64_pull_record_tears_down_only_the_amd64_objects() {
    let pin = PinRun::new(
        "unpublished-pull",
        Faults::new().fail(3, Fault::Rename),
        &[],
    );
    {
        let mut fake = pin.run.0.borrow_mut();
        fake.script_ok(&["remove container", "remove image"]);
        fake.read_at("remove container", pin.dir().join("state.txt"));
    }

    let result = pin.pin();

    assert_eq!(result, Err(pin.unpublished()));
    // What teardown received, read before teardown changed the file.
    assert_eq!(
        pin.run.0.borrow().read("remove container"),
        Some(
            format!(
                "pulled {}\ncontainer {}\n",
                pin.base(Arch::Amd64),
                pin.container("amd64")
            )
            .into_bytes()
        )
    );
    assert_eq!(
        pin.run.0.borrow().removals(),
        [rm(pin.container("amd64")), rmi(pin.base(Arch::Amd64))]
    );
    assert_eq!(pin.run.0.borrow().unused(), Vec::<&str>::new());
    assert_eq!(pin.runs(), ["latest"]);
    fs::remove_dir_all(&pin.scratch).unwrap();
}

#[test]
fn pin_command_unpublished_arm64_container_record_tears_down_both_bases_and_the_amd64_builder() {
    let pin = PinRun::new(
        "unpublished-container",
        Faults::new().fail(4, Fault::Rename),
        &["pull image"],
    );
    {
        let mut fake = pin.run.0.borrow_mut();
        fake.script_ok(&["remove container", "remove image", "remove image"]);
        fake.read_at("remove container", pin.dir().join("state.txt"));
    }

    let result = pin.pin();

    assert_eq!(result, Err(pin.unpublished()));
    assert_eq!(
        pin.run.0.borrow().read("remove container"),
        Some(
            format!(
                "pulled {}\ncontainer {}\npulled {}\n",
                pin.base(Arch::Amd64),
                pin.container("amd64"),
                pin.base(Arch::Arm64)
            )
            .into_bytes()
        )
    );
    assert_eq!(
        pin.run.0.borrow().removals(),
        [
            rm(pin.container("amd64")),
            rmi(pin.base(Arch::Arm64)),
            rmi(pin.base(Arch::Amd64)),
        ]
    );
    assert_eq!(pin.run.0.borrow().unused(), Vec::<&str>::new());
    assert_eq!(pin.runs(), ["latest"]);
    fs::remove_dir_all(&pin.scratch).unwrap();
}

#[test]
fn pin_command_unpublished_record_after_a_failed_prior_removal_leaves_only_prior_records_for_down()
{
    let pin = PinRun::new(
        "unpublished-then-down",
        Faults::new().fail(3, Fault::Rename),
        &[],
    );
    pin.run.0.borrow_mut().script_ok(&["remove container"]);
    let kept = pin
        .run
        .0
        .borrow_mut()
        .script_failure("remove image", "Error: image is in use by a container");

    let ended = pin.pin();

    // Only the prior record that was not removed stays, for a later run.
    let base = pin.base(Arch::Amd64);
    pin.left_only(
        &ended,
        (pin.unpublished(), kept),
        &format!("pulled {base}\n"),
        ("remove image", rmi(base.clone())),
    );
    fs::remove_dir_all(&pin.scratch).unwrap();
}

#[test]
fn pin_command_records_make_no_cleanup_call_after_publication_and_pin() {
    let faults = (1..=4).fold(Faults::new(), |faults, nth| {
        faults.fail(nth, Fault::RemoveAfterRename)
    });
    let pin = PinRun::new(
        "published-cleanup",
        faults,
        &["pull image", "start builder"],
    );
    {
        let mut fake = pin.run.0.borrow_mut();
        script_trust(&mut fake, &pin.definition, Arch::Arm64);
        fake.script("apt-get print uris", ok(ARM64.as_bytes()));
        script_full_teardown(&mut fake);
    }

    let result = pin.pin();

    assert_eq!(result, Ok(pin.pins.clone()));
    pin.tore_down_both();
    assert_eq!(
        pin.faults.unused(),
        (1..=4)
            .map(|nth| (nth, Fault::RemoveAfterRename))
            .collect::<Vec<_>>()
    );
    assert!(pin.faults.log().iter().all(|op| op.call != Call::Remove));
    fs::remove_dir_all(&pin.scratch).unwrap();
}
