// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parent dependency of a kept name and the child's independent reply.

use ironafs_cache::{directory::NameAnswer, routes::RouteValues};
use ironafs_vfs::{MAX_NAME_BYTES, Name};

use super::{
    CacheKey, CheckedDirectoryStatus, Datagram, FileId, ListingError, LiveRoute, ObservationUse,
    Owner, RouteSerial, Stamp, Store, Ticket, Trial, VfsError, directory_key, refused,
};

pub(super) struct KeptName {
    name: [u8; MAX_NAME_BYTES],
    length: usize,
    key: CacheKey,
    pub(super) child: Option<FileId>,
    pub(super) serial: RouteSerial,
    incarnation: u64,
    pub(super) end: super::BootDeadline,
    lost: bool,
}

impl<D: Datagram> Owner<'_, D> {
    pub(super) fn guard_kept_file(
        &mut self,
        cancel: &dyn ironafs_time::Watch,
        sample: Option<Stamp>,
    ) -> Result<(), crate::PublishError> {
        self.crossing_at(&[], cancel, sample)?;
        self.check(super::Server::File, None, true)
            .map_err(crate::PublishError::Refused)
    }

    pub(super) fn check_kept_file_claim(&self, at: &LiveRoute) -> Result<(), crate::PublishError> {
        self.check(super::Server::File, None, true)
            .map_err(crate::PublishError::Refused)?;
        at.sample
            .filter(|now| self.ready_at(*now))
            .map(|_| ())
            .ok_or(crate::PublishError::Stale)
    }

    pub(in crate::owner::listing) fn select_kept_name(
        &mut self,
        file: FileId,
        name: &Name,
        cancel: &dyn ironafs_time::Watch,
    ) -> Result<Option<(Option<FileId>, RouteValues)>, ListingError> {
        let at = self.snapshot()?;
        let now = at.sample.ok_or(ListingError::VolumeMismatch)?;
        self.guard_kept_file(cancel, Some(now))?;
        if !self.ready_at(now) {
            return Ok(None);
        }
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        trial.select_name(file, name, &at)
    }

    pub(in crate::owner::listing) fn claim_kept_name(
        &mut self,
        at: &LiveRoute,
        (file, component): (FileId, Option<&Name>),
        child: Option<FileId>,
        require_child: bool,
    ) -> Result<(), crate::PublishError> {
        at.sample.ok_or(crate::PublishError::Stale)?;
        self.check_kept_file_claim(at)?;
        let trial = self.trial.as_mut().ok_or(crate::PublishError::Stale)?;
        let kept = trial.kept.as_ref().ok_or(crate::PublishError::Stale)?;
        let component = component.ok_or(crate::PublishError::Stale)?;
        if file != kept.key.file
            || Some(component.as_bytes()) != kept.name.get(..kept.length)
            || child != kept.child
        {
            return Err(crate::PublishError::Stale);
        }
        if trial.finding.is_none() {
            trial
                .check_kept(at, require_child.then_some(component))
                .map_err(refused)?;
        }
        Ok(())
    }

    pub(in crate::owner::listing) fn retry_kept_name(
        &mut self,
        deadline: ironafs_time::Deadline,
        cancel: &dyn ironafs_time::Watch,
    ) -> Result<bool, ListingError> {
        if self.trial.as_ref().is_none_or(|trial| {
            trial.finding.is_some()
                || trial.kept.as_ref().is_none_or(|kept| !kept.lost)
                    && trial.kept_page.as_ref().is_none_or(|page| !page.lost)
        }) {
            return Ok(false);
        }
        self.pending_read = None;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        trial.kept = None;
        if trial
            .kept_page
            .as_ref()
            .is_some_and(|page| page.cookie != ironafs_vfs::Cookie::START)
        {
            let page = trial
                .kept_page
                .as_mut()
                .ok_or(ListingError::VolumeMismatch)?;
            page.revalidating = true;
            page.lost = false;
            page.end = trial.deadline.ok_or(ListingError::VolumeMismatch)?;
        } else {
            trial.kept_page = None;
        }
        trial.choices = [None; 2];
        trial.veto = None;
        trial.cancel_candidate();
        if let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        {
            routes.request().map_err(refused)?.release_retained();
            directories.directories().discard_fill();
        }
        self.drain(&[], cancel, Some(deadline))?;
        Ok(true)
    }
}

impl Trial<'_> {
    fn select_name(
        &mut self,
        file: FileId,
        name: &Name,
        at: &LiveRoute,
    ) -> Result<Option<(Option<FileId>, RouteValues)>, ListingError> {
        let key = directory_key(file, at);
        let deadline = self.deadline.ok_or(ListingError::VolumeMismatch)?;
        let incarnation = self.incarnation.ok_or(ListingError::VolumeMismatch)?;
        let [binding, _] = self.keys;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut self.store
        else {
            return Err(ListingError::VolumeMismatch);
        };
        let (child, end) = match directories
            .directories()
            .kept_name(incarnation, name, key, routes, at, deadline)
            .map_err(refused)?
        {
            NameAnswer::AskFresh => return Ok(None),
            NameAnswer::Found(child, end) => (Some(child), end),
            NameAnswer::Absent(_, end) => (None, end),
        };
        let mut request = routes.request().map_err(refused)?;
        let serial = request
            .borrowed_serial()
            .ok_or(ListingError::VolumeMismatch)?;
        let values = request
            .pair(binding, serial, at, deadline)
            .map_err(refused)?
            .values();
        let mut bytes = [0; MAX_NAME_BYTES];
        let length = name.as_bytes().len();
        bytes
            .get_mut(..length)
            .ok_or(ListingError::VolumeMismatch)?
            .copy_from_slice(name.as_bytes());
        self.kept = Some(KeptName {
            name: bytes,
            length,
            key,
            child,
            serial,
            incarnation,
            end,
            lost: false,
        });
        Ok(Some((child, values)))
    }

    pub(in crate::owner) fn veto_kept_margin(&mut self, now: Stamp, margin: core::time::Duration) {
        if let Some(kept) = &mut self.kept
            && kept.end.remaining(now.boot) < margin
            && self.end.is_none_or(|end| end.remaining(now.boot) >= margin)
        {
            kept.lost = true;
        }
        if let Some(page) = &mut self.kept_page
            && page.end.remaining(now.boot) < margin
            && self.end.is_none_or(|end| end.remaining(now.boot) >= margin)
        {
            page.lost = true;
        }
    }

    pub(super) fn name_end(&self) -> Option<super::BootDeadline> {
        self.kept
            .as_ref()
            .map(|name| name.end)
            .into_iter()
            .chain(self.kept_page.as_ref().map(|page| page.end))
            .min()
    }

    pub(super) fn check_kept(
        &mut self,
        at: &LiveRoute,
        claim: Option<&Name>,
    ) -> Result<(), VfsError> {
        let Some(kept) = &mut self.kept else {
            return Ok(());
        };
        let (
            Some(deadline),
            Some(Store::Combined {
                directories,
                routes,
            }),
        ) = (self.deadline, &mut self.store)
        else {
            return Err(VfsError::Stale);
        };
        let mut request = routes.request()?;
        let route = request.retained_route(kept.serial, at, deadline);
        let directories = directories.directories();
        let live = route
            .ok()
            .and_then(|route| at.live_proofs(kept.key, false, Some(route)));
        let name = kept.name.get(..kept.length).ok_or(VfsError::Stale)?;
        if kept.lost
            || live.as_ref().is_none_or(|live| {
                !directories.check_selection_bytes(kept.incarnation, name, live, kept.child)
            })
        {
            kept.lost = true;
            return Err(VfsError::Stale);
        }
        if let Some(live) = live {
            if let Some(route) = live.current.route {
                kept.end = kept.end.min(route.end());
            }
            if let Some(name) = claim {
                directories.claim_name(kept.incarnation, name, &live, deadline, false)?;
            }
        }
        Ok(())
    }

    pub(super) fn observe_child(
        &mut self,
        at: &LiveRoute,
        checked: CheckedDirectoryStatus,
        tickets: &[Ticket],
    ) -> ObservationUse {
        let Some(kept) = &self.kept else {
            return ObservationUse::Reject(VfsError::Stale);
        };
        let [prefix @ .., status] = tickets else {
            return ObservationUse::Reject(VfsError::Stale);
        };
        let location = match prefix {
            [] => Some(None),
            [entry, address] if address.planned_from == Some(entry.call) => entry
                .observation(at)
                .zip(address.observation(at))
                .map(|(entry, address)| Some([entry, address])),
            _ => None,
        };
        let (
            Some(status),
            Some(location),
            Some(deadline),
            Some(Store::Combined {
                directories,
                routes,
            }),
        ) = (
            status.observation(at),
            location,
            self.deadline,
            &mut self.store,
        )
        else {
            return ObservationUse::Reject(VfsError::Stale);
        };
        let live = routes
            .request()
            .ok()
            .and_then(|mut request| request.retained_route(kept.serial, at, deadline).ok())
            .and_then(|route| at.live_proofs(kept.key, false, Some(route)));
        live.as_ref()
            .map_or(ObservationUse::Reject(VfsError::Stale), |live| {
                directories
                    .directories()
                    .record_child(routes, checked, status, location, live)
            })
    }
}

#[cfg(test)]
impl<D> Owner<'_, D> {
    pub(crate) fn test_kept_parent_vetoed(&self) -> bool {
        self.trial
            .as_ref()
            .and_then(|trial| trial.kept.as_ref())
            .is_some_and(|kept| kept.lost)
    }
}

#[cfg(test)]
mod tests;
