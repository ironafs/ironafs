// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent ticket failures that cannot be isolated on the wire.

use core::time::Duration;

use ironafs_rx::machine::CallId;
use ironafs_test_support::Flag;

use super::{PublishError, Ticket};
use crate::{
    Server,
    owner::tests::{Site, open},
};

#[test]
fn publication_checks_every_ticket_including_the_middle() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    let deadline = site
        .read(connection, Server::File, Duration::from_secs(120))
        .deadline;
    // On the wire a suspect count grows for the whole owner, so a crossing
    // of only an interior ticket cannot be constructed by a datagram.
    let tickets = [
        (1, None),
        (2, Some(1)),
        (3, None),
        (4, Some(3)),
        (5, Some(3)),
    ]
    .map(|(call, planned_from)| Ticket {
        owner: owner.identity.clone(),
        connection,
        call: CallId(call),
        planned_from: planned_from.map(CallId),
        count: owner.count,
        period: owner.period,
        deadline,
    });
    let cancel = Flag::default();
    assert_eq!(
        owner.publish_with(&tickets, &cancel, |_, _, _, _| true, 5),
        Ok(5)
    );

    for index in 0..tickets.len() {
        let mut changed = tickets.clone();
        changed[index].count += 1;
        assert_eq!(
            owner.publish_with(&changed, &cancel, |_, _, _, _| true, 5),
            Err(PublishError::Stale),
            "ticket {index}",
        );
    }
}
