// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mount's mapping of local send refusals.

use ironafs_proto::Procedure;

use super::*;

#[test]
fn socket_gap_is_stale_without_a_lasting_refusal() {
    for error in [
        ListingError::NotSent(Procedure::FetchStatus, NotSentCause::SocketGap),
        ListingError::Publish(PublishError::Refused(NotSentCause::SocketGap)),
    ] {
        assert_eq!(listing_error(error), VfsError::Stale);
        assert!(!lasting_refusal(error));
    }
}
