// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Required page authority and its guarded image borrow.

use super::{
    CacheKey, Datagram, FileId, HandleId, LiveRoute, Owner, Store, Trial, directory_key, refused,
};
use ironafs_cache::{
    directory::{ImageView, LiveProofs},
    routes::RouteSerial,
};
use ironafs_time::{BootDeadline, Watch};
use ironafs_vfs::{Cookie, VfsError};

/// The exact required dependency held until settlement or discard.
pub(super) struct RequiredPage {
    pub(super) handle: HandleId,
    pub(super) key: CacheKey,
    serial: Option<RouteSerial>,
    pub(super) cookie: Cookie,
    pub(super) revalidating: bool,
    pub(super) ended: bool,
    pub(super) right: Option<HandleId>,
    pub(super) end: BootDeadline,
    pub(super) lost: bool,
}

impl<D: Datagram> Owner<'_, D> {
    pub(crate) fn kept_page_active(&self) -> bool {
        self.trial.as_ref().is_some_and(|trial| {
            trial
                .kept_page
                .as_ref()
                .is_some_and(|page| !page.revalidating)
        })
    }

    pub(crate) fn page_evidence<'t>(
        &self,
        tickets: &'t [super::Ticket],
    ) -> crate::owner::PageEvidence<'t> {
        use crate::owner::PageEvidence;
        self.trial
            .as_ref()
            .and_then(|trial| {
                let page = trial.kept_page.as_ref()?;
                (!page.revalidating).then_some(PageEvidence::Local(page.handle, page.serial?))
            })
            .unwrap_or(PageEvidence::Server(tickets))
    }

    pub(in crate::owner) fn local_kind_volume(
        &self,
        handle: HandleId,
        serial: RouteSerial,
    ) -> Option<ironafs_proto::VolumeId> {
        let page = self.trial.as_ref()?.kept_page.as_ref()?;
        (page.handle == handle && page.serial == Some(serial) && !page.revalidating)
            .then_some(page.key.file.volume)
    }

    /// Reserves a Start only after the cache acquires its retained borrow.
    pub(crate) fn select_kept_start(
        &mut self,
        file: FileId,
        handle: HandleId,
        right: Option<HandleId>,
        cancel: &dyn Watch,
    ) -> Result<bool, crate::ListingError> {
        if !self.combined_trial() {
            return Ok(false);
        }
        let at = self.kept_page_snapshot(cancel)?;
        let socket_fresh = at.sample.is_some_and(|now| self.ready_at(now));
        if !socket_fresh {
            return Ok(false);
        }
        let key = directory_key(file, &at);
        let trial = self
            .trial
            .as_mut()
            .ok_or(VfsError::Stale)
            .map_err(refused)?;
        let deadline = trial.deadline.ok_or(VfsError::Stale).map_err(refused)?;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return Ok(false);
        };
        if !directories
            .directories()
            .begin_page_reuse(handle, key, right == Some(handle), routes, &at, deadline)
            .map_err(refused)?
        {
            return Ok(false);
        }
        let serial = routes
            .request()
            .map_err(refused)?
            .borrowed_serial()
            .ok_or(VfsError::Stale)
            .map_err(refused)?;
        trial.kept_page = Some(RequiredPage {
            handle,
            key,
            serial: Some(serial),
            cookie: Cookie::START,
            revalidating: false,
            ended: false,
            right,
            end: deadline,
            lost: false,
        });
        trial.check_page(&at, right).map_err(refused)?;
        Ok(true)
    }

    /// Selects the admitted pin without reserving or replacing a snapshot.
    pub(crate) fn select_kept_continuation(
        &mut self,
        file: FileId,
        handle: HandleId,
        right: Option<HandleId>,
        cookie: Cookie,
        cancel: &dyn Watch,
    ) -> Result<bool, crate::ListingError> {
        let at = self.kept_page_snapshot(cancel)?;
        let fresh = at.sample.is_some_and(|now| self.ready_at(now));
        let key = directory_key(file, &at);
        let trial = self
            .trial
            .as_mut()
            .ok_or(VfsError::Stale)
            .map_err(refused)?;
        let deadline = trial.deadline.ok_or(VfsError::Stale).map_err(refused)?;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return Err(crate::PublishError::Stale.into());
        };
        if right != Some(handle) {
            return Err(crate::PublishError::Rights.into());
        }
        if !directories.directories().has_pin(handle) {
            return Err(crate::PublishError::Stale.into());
        }
        let local = if fresh {
            match directories
                .directories()
                .local_page(handle, key, right == Some(handle), routes, &at, deadline)
                .map_err(refused)?
            {
                ironafs_cache::directory::LocalPage::Page(_) => true,
                ironafs_cache::directory::LocalPage::Revalidate => false,
                ironafs_cache::directory::LocalPage::Stale => {
                    return Err(crate::PublishError::Stale.into());
                }
            }
        } else {
            false
        };
        trial.kept_page = Some(RequiredPage {
            handle,
            key,
            cookie,
            revalidating: !local,
            ended: false,
            serial: routes.request().map_err(refused)?.borrowed_serial(),
            right,
            end: deadline,
            lost: false,
        });
        if local {
            trial.check_page(&at, right).map_err(refused)?;
        }
        Ok(local)
    }

    pub(in crate::owner::listing::crossing) fn claim_page_origin(
        &mut self,
        ledger: &super::super::Ledger,
        claim: &super::super::CrossingClaim,
        evidence: (Option<&LiveRoute>, Option<HandleId>),
    ) -> Result<(), crate::PublishError> {
        use super::super::{CrossingOperation, proof::Origin};
        if self
            .trial
            .as_ref()
            .is_some_and(|trial| trial.kind_veto == Some(true))
        {
            return Err(crate::PublishError::Stale);
        }
        let decision = &claim.decision;
        let (live, right) = evidence;
        if let Origin::KeptStart(handle) | Origin::KeptPage(handle) = ledger.origin {
            let cookie = match decision.operation {
                CrossingOperation::ReadDirectory(None) => Cookie::START,
                CrossingOperation::KeptDirectory(cookie) => cookie,
                _ => return Err(crate::PublishError::Stale),
            };
            self.claim_kept_page(live, right, (handle, decision.file), cookie)?;
        }
        self.claim_revalidation(right, decision)
    }

    pub(crate) fn revalidation_ended(&self) -> bool {
        self.trial
            .as_ref()
            .and_then(|trial| trial.kept_page.as_ref())
            .is_some_and(|page| page.revalidating && page.ended)
    }

    pub(in crate::owner::listing) fn claim_revalidation(
        &mut self,
        right: Option<HandleId>,
        decision: &super::super::CrossingDecision,
    ) -> Result<(), crate::PublishError> {
        let Some(trial) = &mut self.trial else {
            return Ok(());
        };
        let Some(page) = trial.kept_page.as_ref().filter(|page| page.revalidating) else {
            return Ok(());
        };
        if decision.operation != super::super::CrossingOperation::KeptDirectory(page.cookie)
            || decision.file != page.key.file
        {
            return Err(crate::PublishError::Stale);
        }
        if right != Some(page.handle) {
            return Err(crate::PublishError::Rights);
        }
        let Some(Store::Combined { directories, .. }) = &mut trial.store else {
            return Err(crate::PublishError::Stale);
        };
        if decision.outcome.is_ok()
            && (page.ended || !directories.directories().has_pin(page.handle))
        {
            return Err(crate::PublishError::Stale);
        }
        Ok(())
    }

    /// Checks the live right before lending bytes to a builder that performs no I/O.
    pub(crate) fn with_kept_page<T>(
        &mut self,
        right: Option<HandleId>,
        cancel: &dyn Watch,
        build: impl FnOnce(ImageView<'_>, FileId) -> T,
    ) -> Result<T, crate::PublishError> {
        let at = self.kept_page_snapshot(cancel)?;
        let trial = self.trial.as_mut().ok_or(crate::PublishError::Stale)?;
        let live = trial.checked_page(&at, right)?;
        let key = live.key;
        let page = trial.kept_page.as_ref().ok_or(crate::PublishError::Stale)?;
        let deadline = trial.deadline.ok_or(crate::PublishError::Stale)?;
        let view = page
            .view(&mut trial.store, &live, &at, deadline)
            .map_err(refused)?
            .ok_or(crate::PublishError::Stale)?;
        Ok(build(view, key.file))
    }

    fn kept_page_snapshot(&mut self, cancel: &dyn Watch) -> Result<LiveRoute, crate::PublishError> {
        let at = self.snapshot()?;
        self.guard_kept_file(cancel, at.sample)?;
        Ok(at)
    }

    /// Rechecks the required dependency after construction, under checked authority.
    pub(crate) fn guard_kept_page(
        &mut self,
        right: Option<HandleId>,
        cancel: &dyn Watch,
    ) -> Result<(), crate::PublishError> {
        let at = self.snapshot()?;
        self.crossing_at(&[], cancel, at.sample)?;
        self.trial
            .as_mut()
            .ok_or(crate::PublishError::Stale)?
            .check_page(&at, right)
            .map_err(refused)?;
        Ok(())
    }

    /// Claims only the original handle and file at the supplied final stamp.
    pub(in crate::owner::listing) fn claim_kept_page(
        &mut self,
        at: Option<&LiveRoute>,
        right: Option<HandleId>,
        identity: (HandleId, FileId),
        cookie: Cookie,
    ) -> Result<(), crate::PublishError> {
        let at = at.ok_or(crate::PublishError::Stale)?;
        self.check_kept_file_claim(at)?;
        let trial = self.trial.as_mut().ok_or(crate::PublishError::Stale)?;
        if trial
            .kept_page
            .as_ref()
            .is_none_or(|page| (page.handle, page.key.file) != identity || page.cookie != cookie)
        {
            return Err(crate::PublishError::Stale);
        }
        let live = trial.checked_page(at, right)?;
        let Some(Store::Combined { directories, .. }) = &mut trial.store else {
            return Err(crate::PublishError::Stale);
        };
        if cookie == Cookie::START && !directories.directories().check_fill(&live) {
            return Err(crate::PublishError::Stale);
        }
        Ok(())
    }
}

impl Trial<'_> {
    fn checked_page(
        &mut self,
        at: &LiveRoute,
        right: Option<HandleId>,
    ) -> Result<LiveProofs, crate::PublishError> {
        if self
            .kept_page
            .as_ref()
            .is_none_or(|page| right != Some(page.handle))
        {
            return Err(crate::PublishError::Rights);
        }
        self.check_page(at, right)
            .map_err(refused)?
            .ok_or(crate::PublishError::Stale)
    }

    /// Checks the exact serial and both original proofs without renewing either.
    pub(super) fn check_page(
        &mut self,
        at: &LiveRoute,
        right: Option<HandleId>,
    ) -> Result<Option<LiveProofs>, VfsError> {
        let Some(page) = &mut self.kept_page else {
            return Ok(None);
        };
        if right != Some(page.handle) {
            return Err(VfsError::Access);
        }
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
        if page.revalidating {
            return if page.ended || directories.directories().has_pin(page.handle) {
                Ok(None)
            } else {
                Err(VfsError::Stale)
            };
        }
        let mut request = routes.request()?;
        let route = request
            .retained_route(page.serial.ok_or(VfsError::Stale)?, at, deadline)
            .inspect_err(|_| page.lost = true)?;
        let live = at
            .live_proofs(page.key, right == Some(page.handle), Some(route))
            .ok_or(VfsError::Stale)?;
        if page.lost {
            return Err(VfsError::Stale);
        }
        let view = page.view(&mut self.store, &live, at, deadline)?;
        let Some(view) = view else {
            page.lost = true;
            return Err(VfsError::Stale);
        };
        page.end = page.end.min(view.end());
        page.right = right;
        Ok(Some(live))
    }
}

impl RequiredPage {
    fn view<'a>(
        &self,
        store: &'a mut Option<Store<'_>>,
        live: &LiveProofs,
        at: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Option<ImageView<'a>>, VfsError> {
        let Some(Store::Combined {
            directories,
            routes,
        }) = store
        else {
            return Err(VfsError::Stale);
        };
        if self.cookie == Cookie::START {
            return Ok(directories.directories().staged_page(live));
        }
        Ok(
            match directories.directories().local_page(
                self.handle,
                live.key,
                live.open_right,
                routes,
                at,
                deadline,
            )? {
                ironafs_cache::directory::LocalPage::Page(view) => Some(view),
                _ => None,
            },
        )
    }

    pub(super) fn observe(
        &mut self,
        directories: &mut ironafs_cache::directory::CombinedDirectories<'_>,
        routes: &mut super::Routes<'_, '_, 1>,
        checked: super::CheckedDirectoryStatus,
        fence: super::Fence,
        bytes: Option<&[u8]>,
    ) -> super::ObservationUse {
        let result = directories.revalidate_page(self.handle, checked, routes, fence, bytes);
        self.ended |= !directories.has_pin(self.handle);
        result
    }
}

#[cfg(test)]
impl<D> Owner<'_, D> {
    pub(crate) fn test_replace_page_cookie(&mut self, cookie: Cookie) -> bool {
        self.trial
            .as_mut()
            .and_then(|trial| trial.kept_page.as_mut())
            .is_some_and(|page| {
                page.cookie = cookie;
                true
            })
    }

    pub(crate) fn test_replace_start_serial(&mut self, serial: Option<RouteSerial>) -> bool {
        if let Some(page) = self
            .trial
            .as_mut()
            .and_then(|trial| trial.kept_page.as_mut())
        {
            if let Some(serial) = serial {
                page.serial = Some(serial);
            }
            true
        } else {
            false
        }
    }

    pub(crate) fn test_begin_start_error(
        &mut self,
        mut toggle: impl FnMut(&mut super::Routes<'_, '_, 1>, bool),
    ) -> Result<bool, crate::ListingError>
    where
        D: Datagram,
    {
        let page = self
            .trial
            .as_mut()
            .and_then(|trial| trial.kept_page.take())
            .ok_or(crate::ListingError::Publish(crate::PublishError::Stale))?;
        self.test_with_combined_store(|_, routes, _, _, _| toggle(routes, false))
            .unwrap();
        let result = self.select_kept_start(
            page.key.file,
            page.handle,
            page.right,
            &ironafs_test_support::Flag::default(),
        );
        self.test_with_combined_store(|_, routes, _, _, _| toggle(routes, true))
            .unwrap();
        self.trial.as_mut().unwrap().kept_page = Some(page);
        result
    }
}
