// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The program's count report and exit status.

use std::{io::BufWriter, process::ExitCode};

use ironafs_rx_lab::{Counts, RunError};

use super::{PORT, finish};

#[test]
fn the_program_uses_the_conventional_callback_port() {
    assert_eq!(PORT, 7001);
}

#[test]
fn a_run_reports_its_counts_and_only_a_failed_one_its_cause() {
    let counts = Counts {
        suspect: 9,
        hints: 2,
        refused: 3,
        request_retransmits: 4,
    };
    let mut stderr = Vec::new();
    assert_eq!(finish(counts, &Ok(()), &mut stderr), ExitCode::SUCCESS);
    assert_eq!(
        stderr,
        b"suspect=9 hints=2 refused=3 request_retransmits=4\n"
    );

    stderr.clear();
    let failed = Err(RunError::Random.into());
    assert_eq!(finish(counts, &failed, &mut stderr), ExitCode::FAILURE);
    assert_eq!(
        stderr,
        b"failed: the random source failed\nsuspect=9 hints=2 refused=3 request_retransmits=4\n"
    );
}

#[test]
fn a_listing_without_its_report_is_no_success() {
    let mut full = [0; 4];
    let code = finish(Counts::default(), &Ok(()), &mut full.as_mut_slice());
    assert_eq!(code, ExitCode::FAILURE);

    let mut late = BufWriter::new(full.as_mut_slice());
    let code = finish(Counts::default(), &Ok(()), &mut late);
    assert_eq!(code, ExitCode::FAILURE, "refused at the flush");
    // What is left was already refused.
    drop(late.into_parts());
}
