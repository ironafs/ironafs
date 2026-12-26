// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Failure and abort diagnostics.

use super::{Aborted, ErrorKind, Procedure};

#[test]
fn abort_code_is_preserved_only_in_evidence() {
    let abort = Aborted::matched(Procedure::FetchStatus, u32::MAX);
    assert_eq!(abort.code(), u32::MAX);
    assert_eq!(
        abort.failure(),
        Aborted::matched(Procedure::FetchStatus, 103).failure()
    );
    assert_eq!(abort.failure().kind, ErrorKind::Aborted);
    assert_eq!(
        alloc::format!("{}", abort.failure()),
        "call aborted (fs.fetch_status, outcome)"
    );
}
