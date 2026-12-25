// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for what a run in a scratch directory returns when it and the
//! directory both fail.

use std::io::ErrorKind;

use super::settle;
use crate::Error;

const CHECK: &str = "check-example";

#[test]
fn settle_puts_the_error_of_the_run_before_that_of_the_scratch_directory() {
    let stays = || {
        Err(Error::io("remove scratch")(
            ErrorKind::PermissionDenied.into(),
        ))
    };
    let shown = |ended, scratch| {
        let error = settle(CHECK, ended, scratch).unwrap_err();
        (error.exit_code(), error.to_string())
    };
    settle(CHECK, Some(Ok(())), Ok(())).unwrap();
    for found in [
        || Error::unverified(CHECK, &["no fixture"]),
        || Error::rule(CHECK, "survived"),
        || Error::self_test(CHECK, "a case", Vec::new()),
    ] {
        let own = (found().exit_code(), found().to_string());
        for scratch in [Ok(()), stays()] {
            assert_eq!(shown(Some(Err(found())), scratch), own);
        }
    }
    assert_eq!(
        shown(Some(Ok(())), stays()),
        (1, "remove scratch: permission denied".to_owned())
    );
    for (scratch, reason) in [
        (stays(), "remove scratch: permission denied"),
        (Ok(()), "the run did not start"),
    ] {
        let nothing = format!("check-example verified nothing, for 1 reasons:\n  {reason}");
        assert_eq!(shown(None, scratch), (2, nothing));
    }
}
