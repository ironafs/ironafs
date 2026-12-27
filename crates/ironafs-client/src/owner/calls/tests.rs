// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent ticket failures that cannot be isolated on the wire.

use core::time::Duration;

use ironafs_rx::{NotSentCause, machine::CallId};
use ironafs_test_support::Flag;
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, Deadline, Stamp, Waited, WallTime, Watch,
};

use super::{PublicationEnd, PublishError, Ticket};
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
    for (proofs, end, wrong_end) in [
        (&tickets[..], PublicationEnd::Data, PublicationEnd::Status),
        (&tickets[..3], PublicationEnd::Status, PublicationEnd::Data),
    ] {
        assert_eq!(
            owner.publish_with(proofs, &cancel, end, |_, _, _, _| true, 5),
            Ok(5)
        );
        assert_eq!(
            owner.publish_with(proofs, &cancel, wrong_end, |_, _, _, _| true, 5),
            Err(PublishError::Stale),
            "wrong end for {} tickets",
            proofs.len(),
        );
        for index in 0..proofs.len() {
            let mut changed = proofs.to_vec();
            changed[index].count += 1;
            assert_eq!(
                owner.publish_with(&changed, &cancel, end, |_, _, _, _| true, 5),
                Err(PublishError::Stale),
                "ticket {index} of {}",
                proofs.len(),
            );
        }
    }

    // An unfinished interior group is stale even if the answer uses status.
    let unfinished = [tickets[0].clone(), tickets[2].clone()];
    assert_eq!(
        owner.publish_with(
            &unfinished,
            &cancel,
            PublicationEnd::Status,
            |_, _, _, _| true,
            5
        ),
        Err(PublishError::Stale),
    );

    let other = open(&mut owner, Server::File);
    let mut wrong_call = tickets[..4].to_vec();
    wrong_call[3].planned_from = Some(tickets[0].call);
    let mut wrong_connection = tickets[..2].to_vec();
    wrong_connection[1].connection = other;
    for (proofs, case) in [
        (&tickets[1..2], "leading data"),
        (&wrong_call, "data planned by an earlier status"),
        (&wrong_connection, "data on another open connection"),
    ] {
        assert_eq!(
            owner.publish_with(proofs, &cancel, PublicationEnd::Data, |_, _, _, _| true, 5),
            Err(PublishError::Stale),
            "{case}",
        );
    }

    // Isolate cancel during the sample in one publication check.
    let clock = CancelOnSample(owner.clock, &cancel);
    owner.clock = &clock;
    assert!(matches!(
        owner.publication(&tickets, &cancel, PublicationEnd::Data),
        Err(PublishError::Refused(NotSentCause::Cancelled)),
    ));
}

struct CancelOnSample<'a>(&'a dyn Clock, &'a Flag);

impl Clock for CancelOnSample<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.0.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.0.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.0.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let now = self.0.sample()?;
        self.1.fire();
        Ok(now)
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.0.wait(signal, deadline, cancel)
    }
}
