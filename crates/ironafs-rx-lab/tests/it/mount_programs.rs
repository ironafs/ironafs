// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial executable has its own invocation contract.

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: verifies invocation of the compiled executable"
)]
type Command = std::process::Command;

#[test]
fn routes_executable_refuses_model_commands() {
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
    for args in [&mount[..], &timed[..], &serve[..], &timed_serve[..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_ironafs-rx-mount-routes"))
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{output:?}");
        let diagnostic = String::from_utf8(output.stderr).unwrap();
        #[cfg(target_os = "linux")]
        assert!(diagnostic.contains("expected mount-lab "), "{diagnostic}");
        #[cfg(not(target_os = "linux"))]
        assert_eq!(diagnostic, "ironafs-rx-mount-routes runs on Linux only\n");
    }
}
