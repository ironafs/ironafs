// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional directory installation from fresh planning and data replies.

use core::time::Duration;

use ironafs_cache::{
    directory::{FillInput, IndexRecord},
    proof::{FileProofInput, GrantEvidence, Observation, QualifiedPromise},
};
use ironafs_proto::{Decision, directory::Directory};

use crate::owner::listing::decode_directory;
use ironafs_rx::machine::CallId;
use ironafs_time::BootDeadline;

use super::{
    CacheKey, CheckedDirectoryStatus, DIRECTORY_LIMITS, Datagram, Fence, FileObservation,
    ListingError, LiveRoute, ObservationUse, Operation, Owner, RouteSerial, Source, Store, Ticket,
    Trial, VolumeSlot, volume_root,
};

pub(in crate::owner::listing) type LookupDecoder<'a> =
    &'a mut Option<Result<Directory, ListingError>>;
pub(in crate::owner::listing) type WholeFetch<'a, 'b> = (&'a [u8], Option<LookupDecoder<'b>>);

pub(super) enum LookupFill {
    Planning {
        call: CallId,
        serial: RouteSerial,
        grants: Grants,
    },
    Staged {
        key: CacheKey,
        serial: RouteSerial,
        eligible: bool,
        page_end: Option<BootDeadline>,
    },
    Claimed,
}

pub(super) struct Grants {
    lookup: GrantEvidence,
    listing: Option<GrantEvidence>,
    mark: BootDeadline,
}

pub(super) fn file_proof(
    key: CacheKey,
    operation: Operation,
    status: GrantEvidence,
    data: Option<GrantEvidence>,
    mark: BootDeadline,
) -> FileProofInput {
    FileProofInput {
        key,
        operation,
        status,
        data,
        run_end: Some(mark),
        first_send_cap: DIRECTORY_LIMITS.first_send,
    }
}

fn companion(operation: Operation) -> Operation {
    if operation == Operation::Lookup {
        Operation::ReadDirectory
    } else {
        Operation::Lookup
    }
}

impl<D: Datagram> Owner<'_, D> {
    pub(in crate::owner::listing) fn has_start_fill(&self) -> bool {
        self.trial
            .as_ref()
            .is_some_and(|trial| trial.combined() && trial.page_handle.is_some())
    }

    pub(crate) fn has_page_pin(&mut self, handle: ironafs_vfs::HandleId) -> bool {
        match self.trial.as_mut().and_then(|trial| trial.store.as_mut()) {
            Some(Store::Combined { directories, .. }) => directories.directories().has_pin(handle),
            _ => false,
        }
    }

    pub(crate) fn start_is_kept(&self) -> bool {
        self.trial.as_ref().is_some_and(|trial| {
            trial.page_handle.is_some()
                && (self.kept_page_active()
                    || matches!(trial.lookup_fill, Some(LookupFill::Claimed)))
        })
    }

    pub(in crate::owner::listing) fn claim_directory_fill(
        &mut self,
        at: Option<&LiveRoute>,
        right: Option<ironafs_vfs::HandleId>,
    ) {
        let claimed = at.is_some_and(|at| {
            self.trial
                .as_mut()
                .is_some_and(|trial| trial.check_lookup_fill(at, true, right))
        });
        if !claimed {
            self.discard_directory_work();
        }
    }

    /// Production has no source of qualified file promises.
    fn directory_promise(
        owner: &mut Self,
        ticket: &Ticket,
        at: Observation,
        file: &FileObservation,
        checked: CheckedDirectoryStatus,
        operation: Operation,
    ) -> Option<(QualifiedPromise, Duration)> {
        #[cfg(test)]
        if ticket.accepted_first_send {
            return owner.model_promises.as_mut()?.take(
                at,
                file.fid,
                checked.status.version,
                operation,
                file.data.is_some(),
            );
        }
        let _ = (owner, ticket, at, file, checked, operation);
        None
    }

    pub(super) fn lookup_grants(
        &mut self,
        ticket: &Ticket,
        file: &FileObservation,
        checked: CheckedDirectoryStatus,
        live: &LiveRoute,
        operation: Operation,
    ) -> Option<Grants> {
        let mark = BootDeadline::at(self.send_limit.as_ref()?.mark);
        Some(Grants {
            lookup: self.directory_grant(ticket, file, checked, live, operation)?,
            listing: self.directory_grant(ticket, file, checked, live, companion(operation)),
            mark,
        })
    }

    pub(super) fn directory_grant(
        &mut self,
        ticket: &Ticket,
        file: &FileObservation,
        checked: CheckedDirectoryStatus,
        live: &LiveRoute,
        operation: Operation,
    ) -> Option<GrantEvidence> {
        let decision = file.listing_decision(operation);
        if decision != Decision::Granted {
            return None;
        }
        let observation = ticket.observation(live)?;
        let now = live.sample?.boot;
        let (promise, span) =
            Self::directory_promise(self, ticket, observation, file, checked, operation)?;
        let grant_end = BootDeadline::after(observation.first_sent, span)?;
        (!grant_end.has_passed(now)).then_some(GrantEvidence {
            observation,
            incarnation: checked.status.incarnation,
            version: checked.status.version,
            decision,
            promise,
            grant_end,
        })
    }

    pub(crate) fn discard_directory_work(&mut self) {
        self.finish_provisional_open(false);
        if let Some(trial) = &mut self.trial
            && (trial.lookup_fill.take().is_some()
                | trial.kept.take().is_some()
                | trial.kept_page.take().is_some())
            && let Some(Store::Combined { directories, .. }) = &mut trial.store
        {
            directories.directories().discard_fill();
        }
    }

    pub(crate) fn settle_directory_fill(&mut self, page: bool) -> bool {
        let Some(trial) = &mut self.trial else {
            return true;
        };
        if (matches!(trial.lookup_fill, Some(LookupFill::Claimed))
            || page
                && trial
                    .kept_page
                    .take()
                    .is_some_and(|page| page.cookie == ironafs_vfs::Cookie::START))
            && let Some(Store::Combined { directories, .. }) = &mut trial.store
        {
            trial.lookup_fill = None;
            return directories.directories().settle_fill(true);
        }
        if let (Some(handle), Some(Store::Combined { directories, .. })) =
            (trial.page_handle.filter(|_| page), &mut trial.store)
        {
            directories.directories().end_snapshot(handle);
        }
        self.discard_directory_work();
        true
    }
}

impl Trial<'_> {
    pub(super) fn binding_serial(&self) -> Option<RouteSerial> {
        match VolumeSlot::Binding.get(&self.choices).as_ref()?.source {
            Source::Borrowed(Ok(pick)) => Some(pick.serial),
            Source::Fresh(_) => self.serial,
            Source::Borrowed(Err(_)) => None,
        }
    }

    pub(super) fn begin_lookup(
        &mut self,
        checked: CheckedDirectoryStatus,
        at: &LiveRoute,
        grants: Option<Grants>,
    ) {
        let Some(grants) = grants else { return };
        let serial = self.binding_serial();
        let [binding, _] = self.keys;
        let (
            Some(serial),
            Some(live),
            Some(Store::Combined {
                directories,
                routes,
            }),
        ) = (
            serial,
            at.live_proofs(checked.status.key, false, None),
            &mut self.store,
        )
        else {
            return;
        };
        let begun = if let Some(handle) = self.page_handle {
            self.deadline.is_some_and(|deadline| {
                directories.directories().begin_offered_page_fill(
                    handle,
                    routes,
                    (binding, serial, checked.status.key),
                    at,
                    deadline,
                    self.page_handle,
                )
            })
        } else {
            directories
                .directories()
                .begin_lookup_fill(checked.status, &live)
        };
        if begun {
            self.lookup_fill = Some(LookupFill::Planning {
                call: CallId(grants.lookup.observation.ticket.call),
                serial,
                grants,
            });
        }
    }

    pub(super) fn stage_lookup(
        &mut self,
        checked: CheckedDirectoryStatus,
        (fence, at): (Fence, &LiveRoute),
        bytes: &[u8],
        decoder: LookupDecoder<'_>,
        grants: Option<Grants>,
        planned_from: Option<CallId>,
    ) -> ObservationUse {
        let key = checked.status.key;
        let [binding, _] = self.keys;
        let operation = if self.page_handle.is_some() {
            Operation::ReadDirectory
        } else {
            Operation::Lookup
        };
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut self.store
        else {
            return ObservationUse::FreshOnly;
        };
        let directories = directories.directories();
        if let (
            Some(LookupFill::Planning {
                call,
                serial,
                grants: planning,
            }),
            Some(data),
            Some(deadline),
        ) = (self.lookup_fill.take(), grants, self.deadline)
            && planned_from == Some(call)
            && let Some(buffer) = directories.fresh_bytes().get_mut(..bytes.len())
        {
            buffer.copy_from_slice(bytes);
            let lookup = file_proof(
                key,
                operation,
                planning.lookup,
                Some(data.lookup),
                data.mark,
            );
            let other = planning.listing.zip(data.listing).map(|(status, reply)| {
                file_proof(key, companion(operation), status, Some(reply), data.mark)
            });
            let reply = FillInput {
                checked,
                op: operation,
                bytes,
                open_right: self.page_handle.is_some(),
                offer: (binding, serial, deadline, lookup),
                other,
            };
            let result = directories.stage_fill_from(routes, reply, fence, at, move || {
                *decoder = Some(decode_directory(
                    bytes,
                    key.file,
                    key.file == volume_root(key.file.volume),
                ));
                let directory = decoder.as_ref()?.as_ref().ok()?;
                Some((directory.entry_count(), index(directory, bytes)))
            });
            if result == ObservationUse::Proceed {
                self.lookup_fill = Some(LookupFill::Staged {
                    key,
                    serial,
                    eligible: true,
                    page_end: None,
                });
            }
            return result;
        }
        let result = directories.observe_fetch(routes, checked, operation, fence, bytes);
        directories.discard_fill();
        result
    }

    pub(super) fn optional_page_end(&self) -> Option<BootDeadline> {
        match self.lookup_fill {
            Some(LookupFill::Staged {
                eligible: true,
                page_end,
                ..
            }) => page_end,
            _ => None,
        }
    }

    pub(super) fn check_lookup_fill(
        &mut self,
        at: &LiveRoute,
        claim: bool,
        right: Option<ironafs_vfs::HandleId>,
    ) -> bool {
        if let Some(LookupFill::Planning { grants, .. }) = &mut self.lookup_fill {
            let live = |grant: GrantEvidence| {
                grant.observation.fence == at.fence
                    && at.sample.is_some_and(|now| {
                        !grant.grant_end.has_passed(now.boot)
                            && !grant.observation.permit_end.has_passed(now.boot)
                    })
            };
            if live(grants.lookup) {
                grants.listing = grants.listing.filter(|grant| live(*grant));
            } else {
                self.lookup_fill = None;
            }
            return false;
        }
        let (
            Some(LookupFill::Staged {
                key,
                serial,
                eligible,
                page_end,
            }),
            Some(deadline),
            Some(Store::Combined {
                directories,
                routes,
            }),
        ) = (&mut self.lookup_fill, self.deadline, &mut self.store)
        else {
            return false;
        };
        if !*eligible {
            return false;
        }
        let [binding, _] = self.keys;
        if let Some(handle) = self.page_handle {
            *page_end = directories.directories().check_offered_page(
                routes,
                (binding, *serial, *key),
                at,
                deadline,
                right.filter(|right| *right == handle),
                claim,
            );
            *eligible = page_end.is_some();
        } else {
            *eligible = directories.directories().check_offered_fill(
                routes,
                (binding, *serial, *key),
                at,
                deadline,
                claim,
            );
        }
        if claim && *eligible {
            self.lookup_fill = Some(LookupFill::Claimed);
            return true;
        }
        *eligible
    }
}

fn index<'a>(
    directory: &'a Directory,
    bytes: &'a [u8],
) -> impl Iterator<Item = Option<IndexRecord>> + 'a {
    directory.indexed_entries().map(|item| {
        let (entry, offset) = item.ok()?;
        let record = IndexRecord {
            offset,
            length: u16::try_from(entry.name.len()).ok()?,
            vnode: entry.id.vnode,
            uniquifier: entry.id.uniquifier,
        };
        (record.entry(bytes, entry.id.volume)?.name == entry.name).then_some(record)
    })
}
