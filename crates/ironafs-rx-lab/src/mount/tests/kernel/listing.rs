// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare the kernel's listing requests on fresh synthetic mounts.

use std::io::Write as _;

use super::{
    acceptance::{assert_success, boot, client, shutdown, wait_for_releases},
    *,
};
use crate::mount::tests::listing_results::Summary;
use crate::mount::tests::listing_wire::{DO_PLUS, PLUS_AUTO};

mod device;

pub(super) use device::ListingDevice;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Arm {
    Baseline,
    Known,
    Plus,
    Adaptive,
    Lifetime,
}

impl Arm {
    fn label(self) -> &'static str {
        match self {
            Self::Baseline => "0",
            Self::Known => "K",
            Self::Plus => "P",
            Self::Adaptive => "PA",
            Self::Lifetime => "PL",
        }
    }

    pub(super) fn from_action(action: &str) -> Option<Self> {
        match action.strip_prefix("model-listing-")?.split('-').next()? {
            "0" => Some(Self::Baseline),
            "K" => Some(Self::Known),
            "P" => Some(Self::Plus),
            "PA" => Some(Self::Adaptive),
            "PL" => Some(Self::Lifetime),
            _ => None,
        }
    }

    fn plus_flags(self) -> u32 {
        match self {
            Self::Baseline | Self::Known => 0,
            Self::Plus | Self::Lifetime => DO_PLUS,
            Self::Adaptive => DO_PLUS | PLUS_AUTO,
        }
    }

    fn lifetime(self) -> u64 {
        if self == Self::Lifetime { 60 } else { 0 }
    }
}

const NAMES: usize = 128;

pub(super) fn fixture_names() -> Vec<String> {
    (0..NAMES)
        .map(|index| format!("entry-{index:04}-abcdefghijklmnopqrstuvwxyz"))
        .collect()
}

#[derive(Clone, Copy)]
enum Probe {
    Ls,
    LongAbsolute,
    LongInside,
    FindFiles,
    LsThenLstat,
}

const COMMANDS: [Probe; 5] = [
    Probe::Ls,
    Probe::LongAbsolute,
    Probe::LongInside,
    Probe::FindFiles,
    Probe::LsThenLstat,
];

impl Probe {
    fn label(self) -> &'static str {
        match self {
            Self::Ls => "ls",
            Self::LongAbsolute => "ls_long_absolute",
            Self::LongInside => "ls_long_inside",
            Self::FindFiles => "find_type_f",
            Self::LsThenLstat => "ls_then_lstat",
        }
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listing_baseline() {
    probes(Arm::Baseline);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listing_known_types() {
    probes(Arm::Known);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listing_plus() {
    probes(Arm::Plus);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listing_plus_adaptive() {
    probes(Arm::Adaptive);
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn listing_plus_lifetime_control() {
    probes(Arm::Lifetime);
}

fn version(program: &str, flag: &str) -> String {
    let output = client(program, &[OsStr::new(flag)]);
    assert_success(&output);
    str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_owned()
}

fn probes(arm: Arm) {
    let fixture = Fixture::new();
    let kernel = version("/usr/bin/uname", "-r");
    let ls = version("/usr/bin/ls", "--version");
    let mut log = File::create(fixture.signals.join("probes.log")).unwrap();
    let expected = fixture_names();
    let mut valid = true;
    for probe in COMMANDS {
        let command = probe.label();
        let action = format!("model-listing-{}-{command}", arm.label());
        let parent = boot(&fixture, &action);
        if arm.plus_flags() != 0 {
            let seed = fixture.mount.join("one");
            assert_success(&client("/usr/bin/stat", &[seed.as_os_str()]));
        }
        let start = trace_end(&fixture, &action);
        let rpc_start = trace(&fixture, &action, "payloads").len();
        let output = run_command(&fixture, probe);
        let listing = fs::read_to_string(fixture.signals.join("listed")).unwrap();
        let mut names: Vec<_> = listing
            .lines()
            .filter(|line| !line.starts_with("total "))
            .map(|line| line.split_ascii_whitespace().last().unwrap_or(""))
            .map(|name| name.rsplit('/').next().unwrap())
            .collect();
        names.sort_unstable();
        let complete = names == expected;
        wait_for_releases(&fixture, &action);
        let end = trace_end(&fixture, &action);
        let rpc = trace(&fixture, &action, "payloads");
        shutdown(&fixture, parent, &action);
        fs::remove_file(fixture.signals.join("mounted")).unwrap();
        let events = trace(&fixture, &action, "listing");
        let success = output.status.success() && output.stderr.is_empty();
        let mut result = Summary::new(&events, start..end, rpc.get(rpc_start..).unwrap());
        result.command_status(success, names.len(), complete);
        writeln!(log, "{}", result.json(arm.label(), command, &kernel, &ls)).unwrap();
        if !success || !complete || !result.valid() {
            eprintln!(
                "{} {command}: status {:?}, stderr {:?}, {} names, complete={complete}, valid_trace={}",
                arm.label(),
                output.status,
                String::from_utf8_lossy(&output.stderr),
                names.len(),
                result.valid()
            );
            valid = false;
        }
    }
    assert!(valid, "see probes.log for invalid listing probes");
}

fn trace_end(fixture: &Fixture, action: &str) -> usize {
    // A background FORGET can be in the middle of writing its event.
    trace(fixture, action, "listing")
        .rfind('\n')
        .map_or(0, |end| end + 1)
}

fn run_command(fixture: &Fixture, probe: Probe) -> Output {
    let directory = fixture.mount.join("many");
    let mut command = user_command(UID, GID);
    match probe {
        Probe::Ls => command.arg("/usr/bin/ls").arg(&directory),
        Probe::LongAbsolute => command.args(["/usr/bin/ls", "-l"]).arg(&directory),
        Probe::LongInside => command.args([
            "/usr/bin/python3", "-c",
            "import os, sys; os.chdir(sys.argv[1]); os.execv('/usr/bin/ls', ['ls', '-l'])",
        ]).arg(&directory),
        Probe::FindFiles => command.arg("/usr/bin/find").arg(&directory).args(["-type", "f"]),
        Probe::LsThenLstat => command.args([
            "/usr/bin/python3", "-c",
            "import os, subprocess, sys; p = sys.argv[1]; names = subprocess.check_output(['/usr/bin/ls', p]); sys.stdout.buffer.write(names); os.lstat(os.path.join(os.fsencode(p), names.splitlines()[0]))",
        ]).arg(&directory),
    };
    request_output(
        command
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::from(
                File::create(fixture.signals.join("listed")).unwrap(),
            ))
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}
