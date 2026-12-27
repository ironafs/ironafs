// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Detach supervision of a harmless single process on a seeded clock.

use std::io::{BufRead as _, BufReader, Read as _};

use ironafs_test_support::SeededClock;

use super::*;

#[test]
fn detach_attempt_kills_and_reaps_at_attempt_or_run_deadline() {
    for crossed_end in [false, true] {
        let clock = SeededClock::from_seed(7);
        let (input, keep_open) = io::pipe().unwrap();
        let (output, writer) = io::pipe().unwrap();
        let mut command = Command::new("/usr/bin/bash");
        command
            .args([
                "-c",
                r#"printf '%s\n' "$$"; read -r -t 5 || printf 'survived\n'"#,
            ])
            .stdin(Stdio::from(input))
            .stdout(Stdio::from(writer));
        let end = BootDeadline::after(clock.boot().unwrap(), 2 * STEP).unwrap();
        let mut output = BufReader::new(output);
        let mut pid = String::new();
        let timely = detach_attempt(
            &clock,
            end,
            STEP,
            &mut command,
            Path::new("/"),
            &[],
            |step| {
                if pid.is_empty() {
                    assert_eq!(step, STEP);
                    output.read_line(&mut pid).unwrap();
                    assert!(pid.trim().parse::<u32>().is_ok());
                    if crossed_end {
                        clock.suspend(2 * STEP).unwrap();
                    } else {
                        clock.advance(step).unwrap();
                    }
                } else {
                    OsTime.sleep(step);
                }
            },
        );
        drop(command);
        assert_eq!(timely, !crossed_end);
        assert_eq!(
            std::fs::metadata(format!("/proc/{}", pid.trim()))
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound,
            "detach returned without reaping the command",
        );
        let mut rest = String::new();
        output.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "", "detach did not kill the command");
        drop(keep_open);
    }
}
