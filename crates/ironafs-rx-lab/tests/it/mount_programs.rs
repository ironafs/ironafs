// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial executable has its own invocation contract.

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: verifies invocation of the compiled executable"
)]
type Command = std::process::Command;

#[test]
fn fixed_trials_refuse_model_commands() {
    let mount = ["mount", "/missing", "not-a-namespace", "65534", "65534"];
    let timed = [
        "mount-cutoff-models",
        "/missing",
        "not-a-namespace",
        "65534",
        "65534",
    ];
    let serve = ["serve", "65534", "65534"];
    let timed_serve = ["serve-cutoff-models", "65534", "65534", "0", "1", "2"];
    for (program, name) in [
        (
            env!("CARGO_BIN_EXE_ironafs-rx-mount-routes"),
            "ironafs-rx-mount-routes",
        ),
        (
            env!("CARGO_BIN_EXE_ironafs-rx-mount-combined"),
            "ironafs-rx-mount-combined",
        ),
    ] {
        for args in [&mount[..], &timed[..], &serve[..], &timed_serve[..]] {
            let output = run(program, args);
            let diagnostic = String::from_utf8(output.stderr).unwrap();
            #[cfg(target_os = "linux")]
            assert!(
                diagnostic.contains("mount-lab MOUNTPOINT"),
                "{name} {diagnostic}"
            );
            #[cfg(not(target_os = "linux"))]
            assert_eq!(diagnostic, format!("{name} runs on Linux only\n"));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn combined_program_refuses_two_names_before_parent_or_child_io() {
    let lab = [
        "test.invalid",
        "vol.only1",
        "vol.only2",
        "127.0.0.2:17003",
        "127.0.0.3:17000",
    ];
    let program = env!("CARGO_BIN_EXE_ironafs-rx-mount-combined");
    for (prefix, suffix) in [
        (
            &["mount-lab", "/missing", "/missing", "65534", "65534"][..],
            &[][..],
        ),
        (&["serve-lab", "65534", "65534"][..], &["0", "1", "2"][..]),
    ] {
        let command = [prefix, &lab, suffix].concat();
        let output = run(program, &command);
        let diagnostic = String::from_utf8(output.stderr).unwrap();
        assert!(
            diagnostic
                .contains("missing or bad argument: CELL VOLUME LOCATION-IP:PORT FILE-IP:PORT"),
            "{diagnostic}"
        );
    }
}

fn run(program: &str, args: &[&str]) -> std::process::Output {
    let output = Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success(), "{output:?}");
    output
}
