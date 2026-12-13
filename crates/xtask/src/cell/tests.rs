// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for running a command in a workspace, combining a command's
//! result with its teardown's, and the text of the shell scripts the
//! builder runs.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::runtime::tests::{FakeRun, SharedRun, committed, committed_definition, failed, ok};
use super::{Failure, archive, ca, dispatch, finish, install, pin_command};
use crate::Error;
use crate::args::CellCommand;
use crate::cell::archive::tests::{
    ARM64_PACKAGES, CHANGED_AMD64_PACKAGES, absent_base, base_image, ca_index_definitions,
    fixture_definition, index_read_count, pin_evidence_cases, script_cold_start, script_trust,
};
use crate::cell::definition::Arch;
use crate::cell::definition::{Definition, parse};
use crate::cell::pin::tests::{AMD64, ARM64, script_pin};
use crate::cell::state::{Unknown, down};
use crate::files::Disk;
use crate::files::tests::{Call, Fault, Faults};
use crate::metadata::Workspace;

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
         directory:\n  step remove container failed with exit code 1:\n"
    );
}

#[test]
fn missing_cell_source_is_reported_as_missing() {
    assert_eq!(
        Failure::OtherSources(vec![]).to_string(),
        "the builder lists no apt source, though the cell's own is required at this step"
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
download='/var/cache/ironafs-cell-ca'
refuse_dir() { printf '%s\n' "$dir" >&2; exit 1; }
for dir in "$download"; do
    case "$dir/" in
        *//*|*/./*|*/../*) refuse_dir ;;
        /?*) ;;
        *) refuse_dir ;;
    esac
    if [ -e "$dir" ] && [ ! -d "$dir" ]; then refuse_dir; fi
    if ! awk '
        BEGIN { path = ARGV[1]; delete ARGV[1] }
        {
            gsub(/\\040/, " ", $5)
            gsub(/\\011/, "\t", $5)
            gsub(/\\012/, "\n", $5)
            gsub(/\\134/, "\\", $5)
            if ($5 == path || index($5, path "/") == 1) exit 1
        }
        END { if (!NR) exit 1 }
    ' "$dir" /proc/self/mountinfo
    then
        refuse_dir
    fi
    while [ -n "$dir" ]; do
        if [ -L "$dir" ]; then refuse_dir; fi
        dir=${dir%/*}
    done
done
rm -rf --one-file-system -- "$download"
mkdir -- "$download"
chown -- _apt "$download"
prlimit --fsize="$size" /usr/lib/apt/apt-helper \
    -o "Acquire::https::$host::Verify-Peer=false" \
    -o "Acquire::https::$host::Verify-Host=false" \
    download-file "$url" "$download/ca.deb" "SHA256:$sha256"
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
download='/var/cache/cell'
refuse_dir() { printf '%s\n' "$dir" >&2; exit 1; }
for dir in "$download"; do
    case "$dir/" in
        *//*|*/./*|*/../*) refuse_dir ;;
        /?*) ;;
        *) refuse_dir ;;
    esac
    if [ -e "$dir" ] && [ ! -d "$dir" ]; then refuse_dir; fi
    if ! awk '
        BEGIN { path = ARGV[1]; delete ARGV[1] }
        {
            gsub(/\\040/, " ", $5)
            gsub(/\\011/, "\t", $5)
            gsub(/\\012/, "\n", $5)
            gsub(/\\134/, "\\", $5)
            if ($5 == path || index($5, path "/") == 1) exit 1
        }
        END { if (!NR) exit 1 }
    ' "$dir" /proc/self/mountinfo
    then
        refuse_dir
    fi
    while [ -n "$dir" ]; do
        if [ -L "$dir" ]; then refuse_dir; fi
        dir=${dir%/*}
    done
done
rm -rf --one-file-system -- "$download"
mkdir -- "$download"
chown -- _apt "$download"
cd -- "$download"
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
refuse_dir() { printf '%s\n' "$dir"; exit 0; }
for dir in "$from" "$to"; do
    case "$dir/" in
        *//*|*/./*|*/../*) refuse_dir ;;
        /?*) ;;
        *) refuse_dir ;;
    esac
    if [ -e "$dir" ] && [ ! -d "$dir" ]; then refuse_dir; fi
    if ! awk '
        BEGIN { path = ARGV[1]; delete ARGV[1] }
        {
            gsub(/\\040/, " ", $5)
            gsub(/\\011/, "\t", $5)
            gsub(/\\012/, "\n", $5)
            gsub(/\\134/, "\\", $5)
            if ($5 == path || index($5, path "/") == 1) exit 1
        }
        END { if (!NR) exit 1 }
    ' "$dir" /proc/self/mountinfo
    then
        refuse_dir
    fi
    while [ -n "$dir" ]; do
        if [ -L "$dir" ]; then refuse_dir; fi
        dir=${dir%/*}
    done
done
if [ ! -d "$from" ]; then
    printf '%s\n' "$from"
    exit 0
fi
check_entries() {
    dir=$1
    refused=0
    for path in "$dir"/* "$dir"/.[!.]* "$dir"/..?*; do
        [ -e "$path" ] || [ -L "$path" ] || continue
        regular=$(find "$path" -prune -type f -links 1 -print)
        if [ -z "$regular" ]; then
            printf '%s\n' "$path"
            refused=1
        fi
    done
    [ "$refused" -eq 0 ] || exit 0
}
check_entries "$from"
rm -rf --one-file-system -- "$to"
mkdir -m 0700 -- "$to"
for path in "$from"/* "$from"/.[!.]* "$from"/..?*; do
    [ -e "$path" ] || [ -L "$path" ] || continue
    perl -Mstrict -MFcntl=:DEFAULT,:mode -e '
        my ($source, $target) = @ARGV;
        sysopen(my $in, $source, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or die $!;
        my @info = stat($in) or die $!;
        unless (S_ISREG($info[2]) && $info[3] == 1) {
            print "$source\n" or die $!;
            exit;
        }
        sysopen(my $out, $target, O_WRONLY | O_CREAT | O_EXCL, 0600) or die $!;
        my $left = $info[7];
        while ($left) {
            my $n = sysread($in, my $bytes, $left < 65536 ? $left : 65536) or die "short read\n";
            print $out $bytes or die $!;
            $left -= $n;
        }
        close($out) or die $!;
    ' "$path" "$to/${path##*/}"
done
check_entries "$to"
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
    ] {
        assert_eq!(script, reviewed, "{name}");
    }
}

/// A workspace under `scratch` whose root and target directory differ,
/// holding `pins` as its pin file if given.
fn workspace(scratch: &Path, pins: Option<&str>) -> Workspace {
    let root = scratch.join("root");
    let target_dir = scratch.join("target");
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

/// A pin file no checkout holds: the committed one with the fixture
/// snapshot's release, which the scripted engine verifies, and
/// [`SYNTHETIC_NOTE`] before the cell line.
fn synthetic_pins() -> String {
    synthetic_pins_with(&fixture_definition())
}

fn synthetic_pins_with(definition: &Definition) -> String {
    let release =
        |definition: &Definition| format!("snapshot-release {}", definition.snapshot.release);
    let text = committed();
    let committed_release = release(&committed_definition());
    let cell = "\ncell test.ironafs.invalid ";
    assert_eq!(text.matches(&committed_release).count(), 1);
    assert_eq!(text.matches(cell).count(), 1);
    text.replace(&committed_release, &release(definition))
        .replace(cell, &format!("\n{SYNTHETIC_NOTE}{cell}"))
}

/// How a test starts its fake engine in a run directory.
type StartFake = fn(&Path) -> Result<FakeRun, Failure>;

/// An engine choice for a test whose engine is never started.
fn never_chosen() -> Result<StartFake, Failure> {
    Err(Failure::EngineNotFound("an engine the test never chooses"))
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
    let mut run = FakeRun::strict();
    script_pin(
        &mut run,
        &definition,
        ok(AMD64.as_bytes()),
        ok(ARM64.as_bytes()),
    );
    run.script_ok(&[
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ]);
    let target_dir = workspace.target_dir.clone();
    let mut output = Vec::new();

    dispatch(
        CellCommand::Pin,
        &workspace,
        || {
            Ok(move |dir: &Path| {
                assert!(dir.starts_with(&target_dir), "{}", dir.display());
                Ok(run)
            })
        },
        &mut output,
    )
    .unwrap();

    assert_eq!(String::from_utf8(output).unwrap(), pins);
    // Teardown removed everything, so the run directory went too.
    let runs: Vec<_> = fs::read_dir(workspace.target_dir.join("xtask-cell"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(runs, ["latest"]);
    fs::remove_dir_all(&scratch).unwrap();
}

fn dispatch_with_script(
    scratch_name: &str,
    pins: &str,
    run: FakeRun,
) -> (Result<(), Error>, Vec<u8>, SharedRun) {
    let scratch = crate::fixture::test_dir(scratch_name).unwrap();
    let workspace = workspace(&scratch, Some(pins));
    let run = SharedRun(std::rc::Rc::new(std::cell::RefCell::new(run)));
    let mut output = Vec::new();
    let result = dispatch(
        CellCommand::Pin,
        &workspace,
        || Ok(|_: &Path| Ok(run.clone())),
        &mut output,
    );
    fs::remove_dir_all(&scratch).unwrap();
    (result, output, run)
}

#[test]
fn dispatch_pin_refuses_unavailable_verifier_and_changed_index_before_emitting() {
    let scratch_name = "cell-dispatch-pin-evidence";
    let pins = synthetic_pins();
    let definition = fixture_definition();
    let teardown = [
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ];
    for case in pin_evidence_cases() {
        let mut run = FakeRun::strict();
        script_cold_start(&mut run, &base_image(&definition, Arch::Amd64));
        case.script(&mut run);
        run.script("apt-get print uris", ok(AMD64.as_bytes()));
        script_cold_start(&mut run, &base_image(&definition, Arch::Arm64));
        script_trust(&mut run, &definition, Arch::Arm64);
        run.script("apt-get print uris", ok(ARM64.as_bytes()));
        run.script_ok(&teardown);

        let (result, output, run) = dispatch_with_script(scratch_name, &pins, run);

        assert!(
            output.is_empty(),
            "invalid verifier or index evidence emitted pin bytes"
        );
        let Err(Error::Cell(failure)) = result else {
            panic!("expected a cell failure, got {result:?}");
        };
        assert_eq!(failure, case.failure);
        assert!(!run.0.borrow().names().contains(&"apt-get print uris"));
    }

    let mut run = FakeRun::strict();
    script_pin(
        &mut run,
        &definition,
        ok(AMD64.as_bytes()),
        ok(ARM64.as_bytes()),
    );
    run.script("reopen index", ok(CHANGED_AMD64_PACKAGES));
    run.script("reopen index", ok(ARM64_PACKAGES.as_bytes()));
    run.script_ok(&teardown);

    let (result, output, run) = dispatch_with_script(scratch_name, &pins, run);

    result.unwrap();
    assert_eq!(
        index_read_count(&run.0.borrow(), Arch::Amd64),
        1,
        "the signed index must be read once"
    );
    assert_eq!(output, pins.as_bytes());
}

fn dispatch_case(
    name: &str,
    definition: &Definition,
    arm64: &str,
) -> (String, Result<(), Error>, Vec<u8>, SharedRun) {
    let pins = synthetic_pins_with(definition);
    let mut run = FakeRun::strict();
    script_pin(
        &mut run,
        definition,
        ok(AMD64.as_bytes()),
        ok(arm64.as_bytes()),
    );
    run.script_ok(&[
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ]);
    let (result, output, run) = dispatch_with_script(name, &pins, run);
    (pins, result, output, run)
}

#[test]
fn dispatch_pin_changed_resolution_after_index_check_emits_no_pins() {
    let definition = fixture_definition();
    // The first architecture has already resolved when APT reports a
    // different digest for the same file in the second one.
    let changed = ARM64.replacen("SHA256:81", "SHA256:91", 1);
    assert_ne!(changed, ARM64);
    let name = "cell-dispatch-changed-resolution";
    let (_, result, output, run) = dispatch_case(name, &definition, &changed);

    assert!(output.is_empty(), "changed resolution emitted pin bytes");
    let Err(Error::Cell(failure)) = result else {
        panic!("expected a cell failure, got {result:?}");
    };
    assert_eq!(
        failure,
        Failure::Bind(super::pin::BindError::HashDiffers {
            file: "krb5-admin-server_1.21.3-5+deb13u1_arm64.deb".to_owned(),
            algorithm: "SHA-256",
        })
    );
    assert_eq!(index_read_count(&run.0.borrow(), Arch::Arm64), 1);

    let (pins, result, output, _) = dispatch_case(name, &definition, ARM64);
    result.unwrap();
    assert_eq!(output, pins.as_bytes());
}

#[test]
fn dispatch_pin_refuses_ca_bootstrap_pin_missing_from_signed_index() {
    let name = "cell-dispatch-ca-index";
    for (change, definition) in ca_index_definitions() {
        let (_, result, output, run) = dispatch_case(name, &definition, ARM64);

        assert!(
            output.is_empty(),
            "CA index {change} mismatch emitted pin bytes"
        );
        let Err(Error::Cell(failure)) = result else {
            panic!("expected a cell failure, got {result:?}");
        };
        assert_eq!(
            failure,
            Failure::Ca(ca::CaError::NotInIndex),
            "CA index {change}"
        );
        assert!(
            !run.0.borrow().names().contains(&"apt-get print uris"),
            "CA index {change}"
        );
    }

    let (pins, result, output, _) = dispatch_case(name, &fixture_definition(), ARM64);

    result.unwrap();
    assert_eq!(output, pins.as_bytes());
}

#[test]
fn dispatch_pin_reports_a_missing_pin_file_at_the_workspace_root() {
    let scratch = crate::fixture::test_dir("cell-dispatch-missing").unwrap();
    let workspace = workspace(&scratch, None);

    let result = dispatch(CellCommand::Pin, &workspace, never_chosen, &mut Vec::new());

    let Err(Error::Cell(Failure::Io {
        operation, path, ..
    })) = result
    else {
        panic!("{result:?}");
    };
    assert_eq!(operation, "read the cell pin file");
    assert_eq!(
        path,
        workspace
            .root
            .join("crates")
            .join("xtask")
            .join("cell")
            .join("pins.txt")
    );
    fs::remove_dir_all(&scratch).unwrap();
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
) -> (Result<String, Failure>, PathBuf, PathBuf) {
    let scratch = crate::fixture::test_dir(&format!("cell-pin-start-{name}")).unwrap();
    let workspace = workspace(&scratch, Some(&committed()));
    let mut started = None;

    let result = pin_command(
        &workspace,
        || {
            Ok(|dir: &Path| -> Result<FakeRun, Failure> {
                started = Some(dir.to_path_buf());
                sabotage(dir);
                Err(not_started())
            })
        },
        Disk,
    );

    (result, started.unwrap(), scratch)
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
    // A file where the run directory was: removing it as a directory fails.
    let (result, dir, scratch) = pin_with_failed_start("blocked", |dir| {
        fs::remove_dir_all(dir).unwrap();
        fs::write(dir, b"not a directory").unwrap();
    });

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
    /// The run's id: the first for this process in a fresh target
    /// directory.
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
            script_cold_start(&mut fake, &base_image(&definition, Arch::Amd64));
            script_trust(&mut fake, &definition, Arch::Amd64);
            fake.script("apt-get print uris", ok(AMD64.as_bytes()));
            fake.script(
                "inspect base image",
                absent_base(&base_image(&definition, Arch::Arm64)),
            );
            fake.script_ok(arm64);
        }
        Self {
            scratch,
            workspace,
            definition,
            pins,
            run,
            faults,
            id: format!("{:x}-0", std::process::id()),
        }
    }

    /// The run directory `pin_command` creates.
    fn dir(&self) -> PathBuf {
        self.workspace.target_dir.join("xtask-cell").join(&self.id)
    }

    fn container(&self, arch: &str) -> String {
        format!("ironafs-cell-{}-pin-{arch}", self.id)
    }

    fn base(&self, arch: Arch) -> String {
        base_image(&self.definition, arch)
    }

    fn pin(&self) -> Result<String, Failure> {
        let engine = self.run.clone();
        pin_command(
            &self.workspace,
            || Ok(move |_: &Path| Ok(engine)),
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

    fn unpublished(&self) -> Failure {
        Failure::Io {
            operation: "write the cell state file",
            path: self.dir().join("state.txt"),
            error: "planted staging failure".to_owned(),
        }
    }
}

fn rm(name: String) -> Vec<OsString> {
    vec!["rm".into(), "-f".into(), name.into()]
}

fn rmi(name: String) -> Vec<OsString> {
    vec!["rmi".into(), name.into()]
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
    pin.run.0.borrow_mut().script(
        "remove image",
        failed(1, b"Error: image is in use by a container\n"),
    );

    let result = pin.pin();

    assert_eq!(
        result,
        Err(Failure::AndTeardown {
            failure: Box::new(pin.unpublished()),
            teardown: Box::new(Failure::Teardown(vec![Failure::Step {
                name: "remove image",
                code: Some(1),
                detail: "Error: image is in use by a container".to_owned(),
            }])),
        })
    );
    // Only the prior record that was not removed stays, for a later run.
    assert_eq!(
        fs::read_to_string(pin.dir().join("state.txt")).unwrap(),
        format!("pulled {}\n", pin.base(Arch::Amd64))
    );
    let mut later = FakeRun::strict();
    later.script_ok(&["remove image"]);
    assert_eq!(
        down(&mut later, &pin.workspace.target_dir, Unknown::Keep),
        Ok(Some(pin.id.clone()))
    );
    assert_eq!(later.removals(), [rmi(pin.base(Arch::Amd64))]);
    assert_eq!(later.names(), ["remove image"]);
    assert_eq!(pin.runs(), ["latest"]);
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
        fake.script_ok(&[
            "remove container",
            "remove container",
            "remove image",
            "remove image",
        ]);
    }

    let result = pin.pin();

    assert_eq!(result, Ok(pin.pins.clone()));
    assert_eq!(
        pin.run.0.borrow().removals(),
        [
            rm(pin.container("arm64")),
            rm(pin.container("amd64")),
            rmi(pin.base(Arch::Arm64)),
            rmi(pin.base(Arch::Amd64)),
        ]
    );
    assert_eq!(pin.run.0.borrow().unused(), Vec::<&str>::new());
    assert_eq!(
        pin.faults.unused(),
        (1..=4)
            .map(|nth| (nth, Fault::RemoveAfterRename))
            .collect::<Vec<_>>()
    );
    assert!(pin.faults.log().iter().all(|op| op.call != Call::Remove));
    assert_eq!(pin.runs(), ["latest"]);
    fs::remove_dir_all(&pin.scratch).unwrap();
}
