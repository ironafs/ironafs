// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Promise evidence supplied only by the assembled owner model.

use core::time::Duration;

use ironafs_cache::proof::{Observation, QualifiedPromise};
use ironafs_proto::{DataVersion, FileId, Operation};
use ironafs_time::BootInstant;

use super::Owner;

#[derive(Clone, Copy)]
pub(crate) struct Reply {
    pub(crate) call: u64,
    pub(crate) handed: BootInstant,
    pub(crate) file: FileId,
    pub(crate) version: DataVersion,
    pub(crate) operation: Operation,
    pub(crate) data: bool,
    pub(crate) span: Duration,
}

pub(super) struct Script {
    factory: fn(Duration) -> Option<QualifiedPromise>,
    replies: Vec<Reply>,
}

impl Script {
    pub(super) fn take(
        &mut self,
        observation: Observation,
        file: FileId,
        version: DataVersion,
        operation: Operation,
        data: bool,
    ) -> Option<(QualifiedPromise, Duration)> {
        let position = self.replies.iter().position(|reply| {
            reply.call == observation.ticket.call && reply.operation == operation
        })?;
        let reply = self.replies.remove(position);
        let remaining = self.replies.len();
        self.replies
            .retain(|other| other.call != reply.call || other.operation != operation);
        if self.replies.len() != remaining
            || (reply.handed, reply.file, reply.version, reply.data)
                != (observation.first_sent, file, version, data)
        {
            return None;
        }
        Some(((self.factory)(reply.span)?, reply.span))
    }
}

impl<D> Owner<'_, D> {
    pub(crate) fn test_supply_promises(
        &mut self,
        factory: fn(Duration) -> Option<QualifiedPromise>,
        mut replies: Vec<Reply>,
    ) {
        for reply in &mut replies {
            reply.call = self.sequence.checked_add(reply.call).unwrap();
        }
        self.model_promises = Some(Script { factory, replies });
    }
}

#[cfg(test)]
mod tests;
