// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional authority from an OPENDIR status through reply settlement.

use ironafs_cache::proof::GrantEvidence;
use ironafs_time::BootDeadline;

use super::{
    CacheKey, CheckedDirectoryStatus, Fence, HandleId, LiveRoute, ObservationUse, Operation, Owner,
    RouteSerial, Store, Trial,
};

pub(super) struct ProvisionalOpen {
    handle: HandleId,
    key: CacheKey,
    serial: RouteSerial,
    claimed: bool,
}

impl Trial<'_> {
    pub(super) fn admit_open(
        &mut self,
        handle: HandleId,
        checked: CheckedDirectoryStatus,
        fence: Fence,
        at: &LiveRoute,
        grant: Option<(GrantEvidence, BootDeadline)>,
    ) -> ObservationUse {
        let serial = self.binding_serial();
        let [binding, _] = self.keys;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut self.store
        else {
            return ObservationUse::FreshOnly;
        };
        let key = checked.status.key;
        let offer =
            serial
                .zip(self.deadline)
                .zip(grant)
                .map(|((serial, deadline), (status, mark))| {
                    (
                        binding,
                        serial,
                        deadline,
                        super::fill::file_proof(key, Operation::ReadDirectory, status, None, mark),
                    )
                });
        let result = directories
            .directories()
            .admit_open(handle, checked, routes, fence, at, offer);
        if let (ObservationUse::Proceed, Some(serial)) = (result, serial) {
            self.provisional_open = Some(ProvisionalOpen {
                handle,
                key,
                serial,
                claimed: false,
            });
        }
        result
    }
}

impl<D> Owner<'_, D> {
    #[cfg(test)]
    pub(crate) fn test_claim_open_right(&mut self, right: Option<HandleId>)
    where
        D: super::Datagram,
    {
        let live = self.snapshot().ok();
        if self.has_start_fill() {
            self.claim_directory_fill(live.as_ref(), right);
        } else {
            self.claim_provisional_open(live.as_ref(), right);
        }
    }

    pub(in crate::owner::listing) fn claim_provisional_open(
        &mut self,
        at: Option<&LiveRoute>,
        right: Option<HandleId>,
    ) {
        if let Some(trial) = &mut self.trial
            && let (
                Some(at),
                Some(deadline),
                Some(open),
                Some(Store::Combined {
                    directories,
                    routes,
                }),
            ) = (
                at,
                trial.deadline,
                &mut trial.provisional_open,
                &mut trial.store,
            )
        {
            let [binding, _] = trial.keys;
            open.claimed = directories.directories().check_offered_open(
                open.handle,
                routes,
                (binding, open.serial, open.key),
                at,
                deadline,
                right,
            );
            if open.claimed {
                return;
            }
        }
        self.finish_provisional_open(false);
    }

    pub(crate) fn finish_provisional_open(&mut self, accepted: bool) {
        if let Some(open) = self
            .trial
            .as_mut()
            .and_then(|trial| trial.provisional_open.take())
            && !(accepted && open.claimed)
        {
            self.release_directory_open(open.handle);
        }
    }

    pub(crate) fn release_directory_open(&mut self, handle: HandleId) {
        if let Some(Store::Combined { directories, .. }) =
            self.trial.as_mut().and_then(|trial| trial.store.as_mut())
        {
            directories.directories().release_handle(handle);
        }
    }
}
